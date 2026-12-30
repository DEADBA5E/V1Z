//! Serve a live H.264 stream to browsers as WebRTC over WHEP, at the URL shape
//! MediaMTX uses:
//!
//! - `GET /live/` is a page that plays the stream full-window
//!   (`?controls=..&muted=..&autoplay=..`).
//! - `POST /live/whep` takes an SDP offer and answers `201` with the SDP answer
//!   and a `Location: /live/whep/<session>`; `DELETE` there ends the session.
//!
//! The host pushes Annex-B access units into a [`Feed`]; every connected viewer
//! gets them from its next keyframe on. LAN only: host candidates on one UDP
//! port, no STUN, no TURN, no mDNS.

pub mod annexb;

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use anyhow::Context;
use axum::extract::connect_info::{ConnectInfo, Connected};
use axum::extract::{Request, State};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{any, get};
use axum::serve::IncomingStream;
use axum::Router;
use bytes::Bytes;
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::{mpsc, OnceCell};
use webrtc::api::interceptor_registry::register_default_interceptors;
use webrtc::api::media_engine::{MediaEngine, MIME_TYPE_H264, MIME_TYPE_VP8};
use webrtc::api::setting_engine::SettingEngine;
use webrtc::api::APIBuilder;
use webrtc::ice::mdns::MulticastDnsMode;
use webrtc::ice::network_type::NetworkType;
use webrtc::ice::udp_mux::{UDPMux, UDPMuxDefault, UDPMuxParams};
use webrtc::ice::udp_network::UDPNetwork;
use webrtc::ice_transport::ice_candidate_type::RTCIceCandidateType;
use webrtc::interceptor::registry::Registry;
use webrtc::media::Sample;
use webrtc::peer_connection::configuration::RTCConfiguration;
use webrtc::peer_connection::peer_connection_state::RTCPeerConnectionState;
use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
use webrtc::peer_connection::RTCPeerConnection;
use webrtc::rtcp::payload_feedbacks::full_intra_request::FullIntraRequest;
use webrtc::rtcp::payload_feedbacks::picture_loss_indication::PictureLossIndication;
use webrtc::rtp_transceiver::rtp_codec::RTCRtpCodecCapability;
use webrtc::rtp_transceiver::rtp_sender::RTCRtpSender;
use webrtc::track::track_local::track_local_static_sample::TrackLocalStaticSample;
use webrtc::track::track_local::TrackLocal;

/// The UDP port MediaMTX carries WebRTC media on; ours by default too.
pub const DEFAULT_UDP_PORT: u16 = 8189;

/// Units a viewer may fall behind before it is cut back to the next keyframe.
const QUEUE: usize = 90;
/// A viewer still waiting for a keyframe after this many units asks again.
const STARVED: u32 = 45;
/// A session that has not connected by then is dropped.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// The fmtp of the H.264 payload we send: packetization-mode 1 (FU-A).
fn h264_fmtp() -> String {
    format!(
        "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id={:06x}",
        H264_LEVEL_ID.load(std::sync::atomic::Ordering::Relaxed)
    )
}
/// The `profile-level-id` answers name: constrained baseline 3.1 until told.
static H264_LEVEL_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x42e01f);
/// The one codec viewers are given: 0 either, 1 H.264, 2 VP8.
static ONLY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Name another H.264 `profile-level-id` in answers, to match what the
/// encoder makes. A viewer that does not offer it gets no session.
pub fn h264_level_id(id: u32) {
    H264_LEVEL_ID.store(id, std::sync::atomic::Ordering::Relaxed);
}

/// Give viewers only this codec (`None`: H.264 when offered, else VP8).
pub fn only(codec: Option<Codec>) {
    let n = match codec {
        None => 0,
        Some(Codec::H264) => 1,
        Some(Codec::Vp8) => 2,
    };
    ONLY.store(n, std::sync::atomic::Ordering::Relaxed);
}

const PLAYER: &str = include_str!("player.html");

/// What a unit is encoded as. H.264 is the stream; VP8 is for the browsers
/// that offer no H.264 (Firefox and its kin without their OpenH264 plugin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Codec {
    #[default]
    H264,
    Vp8,
}

impl Codec {
    pub const ALL: [Codec; 2] = [Codec::H264, Codec::Vp8];

    /// The codec to send a viewer, from what its offer lists.
    fn offered(offer: &str) -> Option<Self> {
        let offer = offer.to_ascii_uppercase();
        let only = ONLY.load(std::sync::atomic::Ordering::Relaxed);
        if only != 2 && offer.contains("H264/90000") {
            Some(Codec::H264)
        } else if only != 1 && offer.contains("VP8/90000") {
            Some(Codec::Vp8)
        } else {
            None
        }
    }
}

/// One encoded frame, as the encoder made it.
pub struct Unit {
    pub codec: Codec,
    /// H.264: one Annex-B access unit. VP8: one frame.
    pub data: Vec<u8>,
    /// It holds a keyframe (H.264: an IDR picture).
    pub keyframe: bool,
    /// How long it is shown: the gap to the next unit's presentation time.
    pub duration: Duration,
}

/// Where the media goes out.
#[derive(Clone, Debug)]
pub struct Options {
    /// The IPv4 address to offer viewers. `None` takes, per session, the local
    /// address of the connection the offer came in on, then the request's
    /// `Host`, then the interfaces the OS lists.
    pub ip: Option<IpAddr>,
    /// The one UDP port all viewers' media shares. 0 lets the OS pick.
    pub udp_port: u16,
    /// How many sessions may run at once; beyond it a WHEP POST is answered
    /// 503.
    pub max_sessions: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            ip: None,
            udp_port: DEFAULT_UDP_PORT,
            max_sessions: 8,
        }
    }
}

/// The handle the encoder holds: push units in, read how many are watching.
#[derive(Clone)]
pub struct Feed {
    inner: Arc<Inner>,
}

struct Inner {
    opts: Options,
    peers: Mutex<HashMap<String, Arc<Peer>>>,
    /// The latest SPS+PPS seen, for a keyframe that arrives without them.
    params: Mutex<Option<Bytes>>,
    keyframe: [AtomicBool; 2],
    mux: OnceCell<(Arc<UDPMuxDefault>, u16)>,
    /// A socket of its own for each address the host asked one for
    /// ([`own_socket`]): a viewer answered on that address is sent to from it.
    own: std::sync::Mutex<std::collections::HashMap<Ipv4Addr, Arc<UDPMuxDefault>>>,
    next_id: AtomicU64,
    /// Sessions running (or being set up) now.
    sessions: AtomicU32,
}

struct Peer {
    codec: Codec,
    pc: Arc<RTCPeerConnection>,
    tx: mpsc::Sender<Sample>,
    connected: AtomicBool,
    /// No unit goes out until a keyframe does.
    waiting: AtomicBool,
    starved: AtomicU32,
}

impl Default for Feed {
    fn default() -> Self {
        Self::new()
    }
}

impl Feed {
    /// A feed with the default [`Options`].
    pub fn new() -> Self {
        Self::with_options(Options::default())
    }

    pub fn with_options(opts: Options) -> Self {
        Self {
            inner: Arc::new(Inner {
                opts,
                peers: Mutex::new(HashMap::new()),
                params: Mutex::new(None),
                keyframe: Default::default(),
                mux: OnceCell::new(),
                own: Default::default(),
                next_id: AtomicU64::new(0),
                sessions: AtomicU32::new(0),
            }),
        }
    }

    /// Hand one access unit to every connected viewer. Never blocks; callable
    /// from any thread. With nobody watching the unit is dropped.
    pub fn push(&self, unit: Unit) {
        let inner = &self.inner;
        let mut cached = None;
        if unit.keyframe && unit.codec == Codec::H264 {
            let mut params = inner.params.lock().unwrap();
            match annexb::parameter_sets(&unit.data) {
                Some(ps) => *params = Some(Bytes::from(ps)),
                // A bare IDR: it will need the cached sets in front of it.
                None => cached = params.clone(),
            }
        }
        let peers = inner.peers.lock().unwrap();
        let mine = |p: &Peer| p.codec == unit.codec && p.connected.load(Ordering::Relaxed);
        if !peers.values().any(|p| mine(p)) {
            return;
        }
        let data = match cached {
            Some(ps) => {
                let mut v = Vec::with_capacity(ps.len() + unit.data.len());
                v.extend_from_slice(&ps);
                v.extend_from_slice(&unit.data);
                Bytes::from(v)
            }
            None => Bytes::from(unit.data),
        };
        for peer in peers.values() {
            if !mine(peer) {
                continue;
            }
            if peer.waiting.load(Ordering::Relaxed) && !unit.keyframe {
                if peer.starved.fetch_add(1, Ordering::Relaxed) + 1 >= STARVED {
                    peer.starved.store(0, Ordering::Relaxed);
                    inner.want_keyframe();
                }
                continue;
            }
            let sample = Sample {
                data: data.clone(),
                duration: unit.duration,
                ..Default::default()
            };
            match peer.tx.try_send(sample) {
                Ok(()) => {
                    peer.waiting.store(false, Ordering::Relaxed);
                    peer.starved.store(0, Ordering::Relaxed);
                }
                // Fell behind (or is closing): resume it at a fresh keyframe.
                Err(_) => {
                    peer.waiting.store(true, Ordering::Relaxed);
                    peer.starved.store(0, Ordering::Relaxed);
                    inner.want_keyframe();
                }
            }
        }
    }

    /// Connected viewers, of every codec.
    pub fn viewers(&self) -> usize {
        Codec::ALL.iter().map(|c| self.viewers_of(*c)).sum()
    }

    /// Connected viewers of one codec. At 0 its encoder can idle.
    pub fn viewers_of(&self, codec: Codec) -> usize {
        let peers = self.inner.peers.lock().unwrap();
        peers
            .values()
            .filter(|p| p.codec == codec && p.connected.load(Ordering::Relaxed))
            .count()
    }

    /// True once after a viewer connects, loses a picture (PLI/FIR) or falls
    /// behind: the encoder should make its next frame an IDR.
    pub fn take_keyframe_request(&self) -> bool {
        self.take_keyframe_request_of(Codec::H264)
    }

    /// The same, for one codec's encoder.
    pub fn take_keyframe_request_of(&self, codec: Codec) -> bool {
        self.inner.keyframe[codec as usize].swap(false, Ordering::Relaxed)
    }

    /// The UDP port media leaves from, once bound.
    pub fn udp_port(&self) -> Option<u16> {
        self.inner.mux.get().map(|(_, port)| *port)
    }
}

impl Inner {
    fn want_keyframe(&self) {
        for k in &self.keyframe {
            k.store(true, Ordering::Relaxed);
        }
    }

    /// The one UDP socket every session shares, bound on first use.
    async fn mux(&self) -> anyhow::Result<Arc<UDPMuxDefault>> {
        let mux = self
            .mux
            .get_or_try_init(|| async {
                let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, self.opts.udp_port));
                let socket =
                    std::net::UdpSocket::bind(addr).with_context(|| format!("bind udp {addr}"))?;
                // The host may have a say in how this socket sends (a phone
                // ties it to the network its viewers are on).
                if let Some(hook) = UDP_HOOK.lock().unwrap().as_ref() {
                    hook(&socket);
                }
                socket.set_nonblocking(true)?;
                let socket = UdpSocket::from_std(socket)?;
                let port = socket.local_addr()?.port();
                anyhow::Ok((UDPMuxDefault::new(UDPMuxParams::new(socket)), port))
            })
            .await?;
        Ok(mux.0.clone())
    }

    /// The socket a session advertised as `how` sends from. The picture is
    /// encoded once and every session is handed the same units; only the
    /// socket differs, so viewers on two networks are served at once.
    async fn mux_for(&self, how: &Advertise) -> anyhow::Result<Arc<UDPMuxDefault>> {
        let Advertise::Only(ip) = how else {
            return self.mux().await;
        };
        let wanted = OWN_SOCKET
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|own| own(*ip));
        if !wanted {
            return self.mux().await;
        }
        if let Some(mux) = self.own.lock().unwrap().get(ip) {
            return Ok(mux.clone());
        }
        // beside the shared port, so both can be bound at once
        let port = self.opts.udp_port.checked_add(1).unwrap_or(0);
        let socket = std::net::UdpSocket::bind(SocketAddr::from((*ip, port)))
            .or_else(|_| std::net::UdpSocket::bind(SocketAddr::from((*ip, 0))))
            .with_context(|| format!("bind udp {ip}"))?;
        if let Some(hook) = UDP_HOOK.lock().unwrap().as_ref() {
            hook(&socket);
        }
        socket.set_nonblocking(true)?;
        let mux = UDPMuxDefault::new(UDPMuxParams::new(UdpSocket::from_std(socket)?));
        Ok(self.own.lock().unwrap().entry(*ip).or_insert(mux).clone())
    }

    fn remove(&self, id: &str) -> bool {
        let peer = self.peers.lock().unwrap().remove(id);
        let Some(peer) = peer else { return false };
        peer.connected.store(false, Ordering::Relaxed);
        self.sessions.fetch_sub(1, Ordering::Relaxed);
        tokio::spawn(async move {
            let _ = peer.pc.close().await;
        });
        true
    }

    /// Take a session slot; `false` once the cap is reached.
    // `fetch_update` is `try_update` on newer toolchains; the gate's has only this name.
    #[allow(deprecated)]
    fn reserve(&self) -> bool {
        let max = self.opts.max_sessions as u32;
        self.sessions
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < max).then_some(n + 1)
            })
            .is_ok()
    }

    fn session_id(&self) -> String {
        use std::hash::{BuildHasher, Hasher};
        let n = self.next_id.fetch_add(1, Ordering::Relaxed);
        let word = || {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(n);
            h.finish()
        };
        format!("{:016x}{:016x}", word(), word())
    }
}

type UdpHook = Arc<dyn Fn(&std::net::UdpSocket) + Send + Sync>;
static UDP_HOOK: std::sync::Mutex<Option<UdpHook>> = std::sync::Mutex::new(None);

/// Have `hook` told of the media's UDP socket when it is made, before any
/// packet leaves it. Call before the first viewer.
pub fn on_udp(hook: impl Fn(&std::net::UdpSocket) + Send + Sync + 'static) {
    *UDP_HOOK.lock().unwrap() = Some(Arc::new(hook));
}

type OwnSocket = Arc<dyn Fn(Ipv4Addr) -> bool + Send + Sync>;
static OWN_SOCKET: std::sync::Mutex<Option<OwnSocket>> = std::sync::Mutex::new(None);

/// Have `own` asked, for each address a viewer is answered on, whether that
/// address needs a media socket of its own, bound to it (a phone's ethernet,
/// which only a socket tied to that network sends by). The [`on_udp`] hook
/// is told of each such socket too.
pub fn own_socket(own: impl Fn(Ipv4Addr) -> bool + Send + Sync + 'static) {
    *OWN_SOCKET.lock().unwrap() = Some(Arc::new(own));
}

/// How a session's host candidate is chosen.
enum Advertise {
    /// Exactly this address.
    Only(Ipv4Addr),
    /// Every interface the OS lists, loopback too (a viewer on this machine).
    AllWithLoopback,
    /// Every non-loopback interface the OS lists.
    Interfaces,
}

fn advertise(opts: &Options, local: Option<IpAddr>, host: Option<IpAddr>) -> Advertise {
    if let Some(IpAddr::V4(ip)) = opts.ip {
        return Advertise::Only(ip);
    }
    // A request passed on by a server on this host arrives from loopback;
    // the address its viewer used is then the one in Host.
    let passed_on = local.is_some_and(|ip| ip.is_loopback())
        && host.is_some_and(|ip| !ip.is_loopback() && !ip.is_unspecified());
    let local = if passed_on { None } else { local };
    for ip in [local, host].into_iter().flatten() {
        let ip = match ip {
            IpAddr::V4(ip) => ip,
            IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
                Some(ip) => ip,
                None if ip.is_loopback() => Ipv4Addr::LOCALHOST,
                None => continue,
            },
        };
        if ip.is_loopback() {
            return Advertise::AllWithLoopback;
        }
        if !ip.is_unspecified() {
            return Advertise::Only(ip);
        }
    }
    Advertise::Interfaces
}

async fn new_peer_connection(
    mux: Arc<UDPMuxDefault>,
    how: Advertise,
) -> anyhow::Result<RTCPeerConnection> {
    let mut media = MediaEngine::default();
    media.register_default_codecs()?;
    let registry = register_default_interceptors(Registry::new(), &mut media)?;

    let mut setting = SettingEngine::default();
    // mDNS wants multicast and interface enumeration Android may not give.
    setting.set_ice_multicast_dns_mode(MulticastDnsMode::Disabled);
    setting.set_network_types(vec![NetworkType::Udp4]);
    setting.set_udp_network(UDPNetwork::Muxed(mux as Arc<dyn UDPMux + Send + Sync>));
    match how {
        Advertise::Only(ip) => {
            // The gatherer makes one candidate per local address it lists. Keep
            // only loopback, which every device has, and offer it as `ip`: the
            // result does not depend on what else enumeration returns.
            setting.set_include_loopback_candidate(true);
            setting.set_ip_filter(Box::new(|ip| ip.is_loopback()));
            setting.set_nat_1to1_ips(vec![ip.to_string()], RTCIceCandidateType::Host);
        }
        Advertise::AllWithLoopback => setting.set_include_loopback_candidate(true),
        Advertise::Interfaces => {}
    }

    let api = APIBuilder::new()
        .with_media_engine(media)
        .with_interceptor_registry(registry)
        .with_setting_engine(setting)
        .build();
    Ok(api.new_peer_connection(RTCConfiguration::default()).await?)
}

/// Answer one WHEP offer: a new session, registered and ready to connect.
async fn open_session(
    inner: &Arc<Inner>,
    offer: String,
    how: Advertise,
) -> anyhow::Result<(String, String)> {
    let codec = Codec::offered(&offer).context("offer")?;
    let offer = RTCSessionDescription::offer(offer).context("offer")?;
    let pc = Arc::new(new_peer_connection(inner.mux_for(&how).await?, how).await?);

    let track = Arc::new(TrackLocalStaticSample::new(
        RTCRtpCodecCapability {
            mime_type: match codec {
                Codec::H264 => MIME_TYPE_H264,
                Codec::Vp8 => MIME_TYPE_VP8,
            }
            .to_owned(),
            clock_rate: 90000,
            sdp_fmtp_line: match codec {
                Codec::H264 => h264_fmtp(),
                Codec::Vp8 => String::new(),
            },
            ..Default::default()
        },
        "video".to_owned(),
        "live".to_owned(),
    ));
    let sender = pc
        .add_track(track.clone() as Arc<dyn TrackLocal + Send + Sync>)
        .await?;

    let answer = async {
        pc.set_remote_description(offer).await.context("offer")?;
        let answer = pc.create_answer(None).await?;
        // Non-trickle: the answer carries every candidate.
        let mut gathered = pc.gathering_complete_promise().await;
        pc.set_local_description(answer).await?;
        let _ = gathered.recv().await;
        let sdp = pc.local_description().await.context("no answer")?.sdp;
        anyhow::ensure!(
            sdp.contains("a=candidate:"),
            "no local address to offer: set Options::ip"
        );
        anyhow::Ok(sdp)
    }
    .await;
    let sdp = match answer {
        Ok(sdp) => sdp,
        Err(err) => {
            let _ = pc.close().await;
            return Err(err);
        }
    };

    let id = inner.session_id();
    let (tx, rx) = mpsc::channel(QUEUE);
    let peer = Arc::new(Peer {
        codec,
        pc: pc.clone(),
        tx,
        connected: AtomicBool::new(false),
        waiting: AtomicBool::new(true),
        starved: AtomicU32::new(0),
    });
    inner.peers.lock().unwrap().insert(id.clone(), peer.clone());

    // The callbacks hold the session by name only, so the connection owns no
    // reference to itself.
    let weak = Arc::downgrade(inner);
    let weak_peer = Arc::downgrade(&peer);
    let session = id.clone();
    pc.on_peer_connection_state_change(Box::new(move |state| {
        match state {
            RTCPeerConnectionState::Connected => {
                if let (Some(inner), Some(peer)) = (weak.upgrade(), weak_peer.upgrade()) {
                    peer.connected.store(true, Ordering::Relaxed);
                    inner.want_keyframe();
                }
            }
            RTCPeerConnectionState::Disconnected
            | RTCPeerConnectionState::Failed
            | RTCPeerConnectionState::Closed => {
                if let Some(inner) = weak.upgrade() {
                    inner.remove(&session);
                }
            }
            _ => {}
        }
        Box::pin(async {})
    }));

    tokio::spawn(write_samples(track, rx));
    tokio::spawn(read_feedback(sender, Arc::downgrade(inner)));

    let weak = Arc::downgrade(inner);
    let weak_peer = Arc::downgrade(&peer);
    let session = id.clone();
    tokio::spawn(async move {
        tokio::time::sleep(CONNECT_TIMEOUT).await;
        if let (Some(inner), Some(peer)) = (weak.upgrade(), weak_peer.upgrade()) {
            if !peer.connected.load(Ordering::Relaxed) {
                inner.remove(&session);
            }
        }
    });

    Ok((id, sdp))
}

/// One viewer's sender: packetize what the feed queues, until the session goes.
async fn write_samples(track: Arc<TrackLocalStaticSample>, mut rx: mpsc::Receiver<Sample>) {
    while let Some(sample) = rx.recv().await {
        if track.write_sample(&sample).await.is_err() {
            break;
        }
    }
}

/// Turn a viewer's PLI and FIR into a keyframe request.
async fn read_feedback(sender: Arc<RTCRtpSender>, inner: Weak<Inner>) {
    while let Ok((packets, _)) = sender.read_rtcp().await {
        let lost = packets.iter().any(|p| {
            let p = p.as_any();
            p.is::<PictureLossIndication>() || p.is::<FullIntraRequest>()
        });
        if lost {
            match inner.upgrade() {
                Some(inner) => inner.want_keyframe(),
                None => break,
            }
        }
    }
}

/// The local address of the TCP connection a request came in on. Serve the
/// router with `into_make_service_with_connect_info::<LocalAddr>()` (as
/// [`serve`] does) and each viewer is offered the address it reached us at.
#[derive(Clone, Copy, Debug)]
pub struct LocalAddr(pub Option<SocketAddr>);

impl Connected<IncomingStream<'_, TcpListener>> for LocalAddr {
    fn connect_info(stream: IncomingStream<'_, TcpListener>) -> Self {
        LocalAddr(stream.io().local_addr().ok())
    }
}

/// The routes. WebRTC is spoken at `/rtc` (WHEP: POST an SDP offer, get the
/// answer; a browser cannot open that by itself, so `/sh0w` is the page that
/// does). `/live/` and `/live/whep` are the same two under the paths
/// MediaMTX gives them, and so is any other word: `/anything/` is the page
/// and `/anything/whep` the endpoint.
pub fn router(feed: Feed) -> Router {
    Router::new()
        .route("/sh0w", get(page))
        .route("/rtc", any(whep))
        .route("/rtc/{id}", any(whep_session))
        .route("/live", get(redirect))
        // any other word works the same way, in case a viewer has one fixed
        .route("/{word}", get(page))
        .route("/{word}/", get(page))
        .route("/{word}/whep", any(whep))
        .route("/{word}/whep/{id}", any(whep_session))
        .layer(axum::middleware::map_response(cors))
        .with_state(feed)
}

/// Serve [`router`] on a bound listener, until it fails.
pub async fn serve(listener: TcpListener, feed: Feed) -> std::io::Result<()> {
    let app = router(feed).into_make_service_with_connect_info::<LocalAddr>();
    axum::serve(listener, app).await
}

/// Serve on `addr` from a background thread with its own runtime, media on
/// UDP [`DEFAULT_UDP_PORT`].
pub fn spawn(addr: SocketAddr) -> anyhow::Result<Feed> {
    spawn_with(addr, Options::default())
}

/// [`spawn`], choosing the offered address and the UDP port.
pub fn spawn_with(addr: SocketAddr, opts: Options) -> anyhow::Result<Feed> {
    Ok(spawn_bound(addr, opts)?.0)
}

/// [`spawn_with`], also returning the TCP address bound (for port 0).
pub fn spawn_bound(addr: SocketAddr, opts: Options) -> anyhow::Result<(Feed, SocketAddr)> {
    let listener = std::net::TcpListener::bind(addr).with_context(|| format!("bind tcp {addr}"))?;
    listener.set_nonblocking(true)?;
    let bound = listener.local_addr()?;
    let feed = Feed::with_options(opts);
    let served = feed.clone();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<anyhow::Result<()>>();
    std::thread::Builder::new()
        .name("whep".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("whep-rt")
                .enable_all()
                .build();
            let rt = match rt {
                Ok(rt) => rt,
                Err(err) => {
                    let _ = ready_tx.send(Err(err.into()));
                    return;
                }
            };
            rt.block_on(async move {
                // Bind both sockets before reporting ready: a taken port is the
                // caller's error, not a viewer's.
                let start = async {
                    served.inner.mux().await?;
                    anyhow::Ok(TcpListener::from_std(listener)?)
                };
                match start.await {
                    Ok(listener) => {
                        let _ = ready_tx.send(Ok(()));
                        let _ = serve(listener, served).await;
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                    }
                }
            });
        })?;
    ready_rx.recv().context("whep thread died")??;
    Ok((feed, bound))
}

async fn cors(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("Location, Link, ETag"),
    );
    res
}

fn preflight() -> Response {
    (
        StatusCode::NO_CONTENT,
        [
            (
                header::ACCESS_CONTROL_ALLOW_METHODS,
                "OPTIONS, GET, POST, PATCH, DELETE",
            ),
            (
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                "Authorization, Content-Type, If-Match",
            ),
            (header::ACCESS_CONTROL_MAX_AGE, "86400"),
        ],
    )
        .into_response()
}

async fn redirect(uri: Uri) -> Response {
    let to = match uri.query() {
        Some(q) => format!("/live/?{q}"),
        None => "/live/".to_owned(),
    };
    (StatusCode::FOUND, [(header::LOCATION, to)]).into_response()
}

async fn page() -> Response {
    ([(header::CACHE_CONTROL, "no-cache")], Html(PLAYER)).into_response()
}

fn host_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    if let Ok(addr) = host.parse::<SocketAddr>() {
        return Some(addr.ip());
    }
    host.trim_matches(['[', ']']).parse().ok()
}

async fn whep(State(feed): State<Feed>, req: Request) -> Response {
    let at = req.uri().path().trim_end_matches('/').to_owned();
    let method = req.method().as_str();
    if method == "OPTIONS" {
        return preflight();
    }
    if method != "POST" {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let local = req
        .extensions()
        .get::<ConnectInfo<LocalAddr>>()
        .and_then(|c| c.0 .0)
        .map(|a| a.ip());
    let how = advertise(&feed.inner.opts, local, host_ip(req.headers()));
    let body = match axum::body::to_bytes(req.into_body(), 1 << 20).await {
        Ok(body) => body,
        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    let Ok(offer) = String::from_utf8(body.to_vec()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // H.264 is the stream, VP8 the fallback: a viewer that offers neither is
    // told so, in words its page can show.
    if offer.contains("m=video") && Codec::offered(&offer).is_none() {
        return (
            StatusCode::NOT_ACCEPTABLE,
            "this browser offered neither H.264 nor VP8",
        )
            .into_response();
    }
    // Each session holds a slot until it ends; beyond the cap, say so.
    if !feed.inner.reserve() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    match open_session(&feed.inner, offer, how).await {
        Ok((id, answer)) => (
            StatusCode::CREATED,
            [
                (header::CONTENT_TYPE, "application/sdp".to_owned()),
                (header::LOCATION, format!("{at}/{id}")),
            ],
            answer,
        )
            .into_response(),
        Err(err) => {
            feed.inner.sessions.fetch_sub(1, Ordering::Relaxed);
            // A bad offer is the client's; anything else is ours.
            let code = if err.to_string() == "offer" {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (code, format!("{err:#}")).into_response()
        }
    }
}

async fn whep_session(State(feed): State<Feed>, req: Request) -> Response {
    let id = req
        .uri()
        .path()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    match req.method().as_str() {
        "OPTIONS" => preflight(),
        // Trickle ICE: nothing to add, the answer was complete.
        "PATCH" => StatusCode::NO_CONTENT.into_response(),
        "DELETE" => {
            if feed.inner.remove(&id) {
                StatusCode::OK.into_response()
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}
