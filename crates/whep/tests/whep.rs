//! End to end without a browser: a real H.264 stream goes in through the
//! [`whep::Feed`], a webrtc-rs peer connects over the WHEP POST, and RTP for
//! an H.264 track comes out the other side.

mod support {
    pub mod pattern;
}

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use support::pattern;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use webrtc::api::media_engine::MediaEngine;
use webrtc::api::setting_engine::SettingEngine;
use webrtc::api::APIBuilder;
use webrtc::peer_connection::configuration::RTCConfiguration;
use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
use webrtc::peer_connection::RTCPeerConnection;
use webrtc::rtp_transceiver::rtp_codec::RTPCodecType;
use webrtc::rtp_transceiver::rtp_transceiver_direction::RTCRtpTransceiverDirection;
use webrtc::rtp_transceiver::RTCRtpTransceiverInit;
use whep::annexb::AccessUnit;
use whep::{Feed, Options};

fn units() -> &'static [AccessUnit] {
    static UNITS: OnceLock<Vec<AccessUnit>> = OnceLock::new();
    UNITS.get_or_init(|| pattern::encode("1280x720", 4, "4M"))
}

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// One HTTP/1.1 request on its own connection.
async fn http(addr: SocketAddr, method: &str, path: &str, body: &str) -> Reply {
    let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/sdp\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    tcp.write_all(req.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    tcp.read_to_end(&mut raw).await.unwrap();
    let raw = String::from_utf8(raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    let mut lines = head.lines();
    let status = lines.next().unwrap().split(' ').nth(1).unwrap();
    let headers = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    Reply {
        status: status.parse().unwrap(),
        headers,
        body: body.to_owned(),
    }
}

/// What the viewer saw arrive.
#[derive(Default)]
struct Seen {
    packets: AtomicU32,
    h264: AtomicBool,
    /// The NAL type of the very first packet (24 is a STAP-A).
    first: AtomicU8,
    sps: AtomicBool,
    idr: AtomicBool,
    delta: AtomicBool,
}

impl Seen {
    /// Depacketize just enough (RFC 6184) to name the NALs in a payload.
    fn packet(&self, payload: &[u8]) {
        let Some(&head) = payload.first() else { return };
        if self.packets.fetch_add(1, Ordering::Relaxed) == 0 {
            self.first.store(head & 0x1f, Ordering::Relaxed);
        }
        match head & 0x1f {
            // STAP-A: 16-bit length before each NAL.
            24 => {
                let mut rest = &payload[1..];
                while rest.len() > 2 {
                    let len = u16::from_be_bytes([rest[0], rest[1]]) as usize;
                    self.nal(rest[2] & 0x1f);
                    rest = &rest[(2 + len).min(rest.len())..];
                }
            }
            // FU-A: the NAL type rides in the fragment header; count its start.
            28 if payload.len() > 1 && payload[1] & 0x80 != 0 => self.nal(payload[1] & 0x1f),
            28 => {}
            t => self.nal(t),
        }
    }

    fn nal(&self, t: u8) {
        match t {
            1 => self.delta.store(true, Ordering::Relaxed),
            5 => {
                // The gate: no delta frame reaches a viewer before its first IDR.
                assert!(!self.delta.load(Ordering::Relaxed) || self.idr.load(Ordering::Relaxed));
                self.idr.store(true, Ordering::Relaxed)
            }
            7 => self.sps.store(true, Ordering::Relaxed),
            _ => {}
        }
    }
}

/// A receive-only viewer, connected through `POST /live/whep`.
async fn view(addr: SocketAddr) -> (Arc<RTCPeerConnection>, Arc<Seen>, Reply) {
    let mut media = MediaEngine::default();
    media.register_default_codecs().unwrap();
    let mut setting = SettingEngine::default();
    setting.set_include_loopback_candidate(true);
    let api = APIBuilder::new()
        .with_media_engine(media)
        .with_setting_engine(setting)
        .build();
    let pc = Arc::new(
        api.new_peer_connection(RTCConfiguration::default())
            .await
            .unwrap(),
    );
    pc.add_transceiver_from_kind(
        RTPCodecType::Video,
        Some(RTCRtpTransceiverInit {
            direction: RTCRtpTransceiverDirection::Recvonly,
            send_encodings: vec![],
        }),
    )
    .await
    .unwrap();

    let seen = Arc::new(Seen::default());
    let sink = seen.clone();
    pc.on_track(Box::new(move |track, _, _| {
        let sink = sink.clone();
        Box::pin(async move {
            let mime = track.codec().capability.mime_type.to_lowercase();
            sink.h264.store(mime == "video/h264", Ordering::Relaxed);
            tokio::spawn(async move {
                while let Ok((packet, _)) = track.read_rtp().await {
                    sink.packet(&packet.payload);
                }
            });
        })
    }));

    let offer = pc.create_offer(None).await.unwrap();
    let mut gathered = pc.gathering_complete_promise().await;
    pc.set_local_description(offer).await.unwrap();
    let _ = gathered.recv().await;
    let offer = pc.local_description().await.unwrap().sdp;

    let reply = http(addr, "POST", "/live/whep", &offer).await;
    assert_eq!(reply.status, 201, "{}", reply.body);
    assert_eq!(reply.header("content-type"), Some("application/sdp"));
    assert_eq!(reply.header("access-control-allow-origin"), Some("*"));
    let answer = RTCSessionDescription::answer(reply.body.clone()).unwrap();
    pc.set_remote_description(answer).await.unwrap();
    (pc, seen, reply)
}

async fn until(what: &str, secs: u64, cond: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    while !cond() {
        assert!(tokio::time::Instant::now() < deadline, "timed out: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Start a server on ephemeral ports with the test pattern playing into it.
fn serve(ip: Option<IpAddr>) -> (Feed, SocketAddr, Arc<AtomicBool>) {
    let opts = Options {
        ip,
        udp_port: 0,
        max_sessions: 8,
    };
    let (feed, addr) = whep::spawn_bound("127.0.0.1:0".parse().unwrap(), opts).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let (player, stopped) = (feed.clone(), stop.clone());
    let units = units();
    std::thread::spawn(move || {
        pattern::play(&player, units, || stopped.load(Ordering::Relaxed));
    });
    (feed, addr, stop)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_viewer_receives_h264_over_whep() {
    let (feed, addr, stop) = serve(None);
    assert_eq!(feed.viewers(), 0);
    assert!(!feed.take_keyframe_request());

    let (pc, seen, reply) = view(addr).await;
    let location = reply.header("location").unwrap().to_owned();
    assert!(location.starts_with("/live/whep/"), "{location}");
    assert!(reply.body.contains("a=sendonly"), "{}", reply.body);
    assert!(!reply.body.contains(".local"), "no mDNS candidates");

    until("connected", 15, || feed.viewers() == 1).await;
    assert!(feed.take_keyframe_request(), "a new viewer asks for an IDR");
    assert!(!feed.take_keyframe_request(), "once");

    until("several hundred packets and an IDR", 20, || {
        seen.packets.load(Ordering::Relaxed) >= 400
            && seen.idr.load(Ordering::Relaxed)
            && seen.delta.load(Ordering::Relaxed)
    })
    .await;
    assert!(seen.h264.load(Ordering::Relaxed), "an H264 track");
    assert!(seen.sps.load(Ordering::Relaxed), "parameter sets in band");
    assert_eq!(
        seen.first.load(Ordering::Relaxed),
        24,
        "the first packet is the STAP-A carrying SPS+PPS"
    );

    // A second viewer joins mid-stream and also starts on a keyframe.
    let (pc2, seen2, _) = view(addr).await;
    until("two viewers", 15, || feed.viewers() == 2).await;
    until("the second viewer's IDR", 20, || {
        seen2.idr.load(Ordering::Relaxed) && seen2.packets.load(Ordering::Relaxed) >= 100
    })
    .await;
    assert_eq!(seen2.first.load(Ordering::Relaxed), 24);

    // DELETE ends the session; a second DELETE finds nothing.
    assert_eq!(http(addr, "DELETE", &location, "").await.status, 200);
    until("the first viewer gone", 5, || feed.viewers() == 1).await;
    assert_eq!(http(addr, "DELETE", &location, "").await.status, 404);

    // A viewer that just goes away is noticed too.
    pc2.close().await.unwrap();
    until("the second viewer gone", 40, || feed.viewers() == 0).await;

    stop.store(true, Ordering::Relaxed);
    pc.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_explicit_ip_is_the_only_candidate() {
    let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let (feed, addr, stop) = serve(Some(ip));
    let (pc, seen, reply) = view(addr).await;
    // One address and port, whatever the interfaces (SDP lists it once per
    // component, RTP and RTCP).
    let candidates: Vec<&str> = reply
        .body
        .lines()
        .filter(|l| l.starts_with("a=candidate:"))
        .collect();
    let only = format!(" 127.0.0.1 {} typ host", feed.udp_port().unwrap());
    assert!(!candidates.is_empty());
    assert!(
        candidates.iter().all(|c| c.ends_with(&only)),
        "{candidates:?}"
    );
    until("media over the one candidate", 20, || {
        seen.idr.load(Ordering::Relaxed) && seen.packets.load(Ordering::Relaxed) >= 200
    })
    .await;
    stop.store(true, Ordering::Relaxed);
    pc.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_and_the_http_surface() {
    let opts = Options {
        ip: None,
        udp_port: 0,
        max_sessions: 8,
    };
    let (_feed, addr) = whep::spawn_bound("127.0.0.1:0".parse().unwrap(), opts).unwrap();

    let page = http(
        addr,
        "GET",
        "/live/?controls=false&muted=true&autoplay=true",
        "",
    )
    .await;
    assert_eq!(page.status, 200);
    assert!(page
        .header("content-type")
        .unwrap()
        .starts_with("text/html"));
    assert!(page.body.contains("<video") && page.body.contains("playsinline"));

    let bare = http(addr, "GET", "/live?controls=false", "").await;
    assert_eq!(bare.status, 302);
    assert_eq!(bare.header("location"), Some("/live/?controls=false"));

    for path in ["/live/whep", "/live/whep/abc"] {
        let pre = http(addr, "OPTIONS", path, "").await;
        assert_eq!(pre.status, 204);
        assert_eq!(pre.header("access-control-allow-origin"), Some("*"));
        let methods = pre.header("access-control-allow-methods").unwrap();
        for m in ["POST", "DELETE", "PATCH", "OPTIONS"] {
            assert!(methods.contains(m), "{methods}");
        }
        let exposed = pre.header("access-control-expose-headers").unwrap();
        assert!(exposed.contains("Location"));
    }

    assert_eq!(http(addr, "PATCH", "/live/whep/abc", "").await.status, 204);
    assert_eq!(http(addr, "DELETE", "/live/whep/abc", "").await.status, 404);
    assert_eq!(
        http(addr, "POST", "/live/whep", "not sdp").await.status,
        400
    );
    assert_eq!(http(addr, "POST", "/live/whip", "").await.status, 404);
    // the page and the endpoint under other names
    for path in ["/sh0w", "/stream", "/stream/"] {
        assert_eq!(http(addr, "GET", path, "").await.status, 200, "{path}");
    }
    for path in ["/rtc", "/stream/whep"] {
        assert_eq!(
            http(addr, "POST", path, "not sdp").await.status,
            400,
            "{path}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_session_cap_answers_503_beyond() {
    let opts = Options {
        ip: None,
        udp_port: 0,
        max_sessions: 1,
    };
    let (feed, addr) = whep::spawn_bound("127.0.0.1:0".parse().unwrap(), opts).unwrap();

    // one viewer holds the only slot
    let (pc, _seen, _reply) = view(addr).await;
    until("one viewer", 15, || feed.viewers() == 1).await;

    // a second offer is turned away before any session is built
    let offer = "v=0\r\no=- 0 0 IN IP4 0.0.0.0\r\ns=-\r\nc=IN IP4 0.0.0.0\r\n\
                 t=0 0\r\nm=video 9 UDP/TLS/RTP/SAVPF 96\r\na=rtpmap:96 H264/90000\r\n";
    let reply = http(addr, "POST", "/live/whep", offer).await;
    assert_eq!(reply.status, 503, "{}", reply.body);

    // the slot is freed when the viewer goes away
    pc.close().await.unwrap();
    until("slot freed", 40, || feed.viewers() == 0).await;
}
