//! The live client: sockets and threads around the pure parts. It joins the
//! link as a virtual player the way L1NK does (`watch -link`, `cdj` mode),
//! hears the three ports, and looks tracks up in the background.
//!
//! By default it only announces itself, answers what players ask a device,
//! and reads. With [`Config::write`] it can also send the write commands —
//! load, fader start, on air, sync and tempo master — through the methods on
//! [`Link`]; a link that was not asked to write cannot send any of them.
//! With [`Config::passive`] it takes no number and announces nothing, hearing
//! only what is broadcast, until [`Link::take_number`] or
//! [`Link::give_up_number`] moves it. The ports are bound with reuse-address
//! and reuse-port so another app on the device can hold them too, are
//! movable ([`Config::ports`]), and every datagram goes to [`Config::packet`]
//! and can come in by [`Link::feed`] instead of the network.

use crate::announce::{
    self, Clash, Heard, Identity, Serving, Stopped, DEVICE_TIMEOUT, KEEP_ALIVE,
};
use crate::cache;
use crate::resolve::{Resolver, SLOT_REKORDBOX};
use crate::store::{parse_beat, parse_status, Key, Resolved, Snapshot, Store};
use crate::socket;
use crate::{fader, load, onair, parse_keep_alive, parse_position, port, sync, Kind, Ports, MAGIC};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where a [`Config`] sends word of what happens.
pub type Trace = Arc<dyn Fn(&str) + Send + Sync>;
/// Told of every UDP socket the link makes, before anything is sent on it: a
/// host whose default route does not lead to the players (a phone with the
/// decks on its ethernet and the internet on its wifi) ties the socket to the
/// network that does. The three listening sockets live as long as the link;
/// the rest (a mount's, the one that finds the local address) are short-lived
/// and bound to a port of the system's choosing.
pub type Udp = Arc<dyn Fn(&UdpSocket) + Send + Sync>;
/// Makes the TCP connections the link opens (a player's dbserver), in place
/// of `TcpStream::connect_timeout`, for the same host.
pub type Tcp = Arc<dyn Fn(SocketAddrV4, Duration) -> io::Result<TcpStream> + Send + Sync>;
/// Told of every datagram a port hears, before it is read: the port it came
/// on, the sender, and the bytes. A session recorder hangs off this; a test
/// counts what arrived.
pub type Packet = Arc<dyn Fn(u16, SocketAddr, &[u8]) + Send + Sync>;
type Run = fn(Arc<Shared>, UdpSocket);
type Announcer = fn(Arc<Shared>, Identity, Ipv4Addr, u64);

const POLL: Duration = Duration::from_millis(100);
const NUMBERS_TAKEN_WAIT: Duration = Duration::from_secs(10);
/// How long to wait for another player before asking again for an address.
const ADDRESS_RETRY: Duration = Duration::from_secs(2);
/// How often a joined link asks whether its address is still the way out.
const ROUTE_CHECK: Duration = Duration::from_secs(5);
/// How long there may be no way to the players before the link joins afresh.
const ROUTE_LOST: Duration = Duration::from_secs(10);
/// How long a virtual player waits for a deck to name the network instead.
const VIRTUAL_WAIT: Duration = Duration::from_secs(4);

/// How to join. `Config::new(name)` is what [`Link::spawn`] uses.
#[derive(Clone)]
pub struct Config {
    /// The name players show for this device.
    pub name: String,
    /// The address to announce from. `None` finds it: the address this host
    /// routes to the first player heard from.
    pub local: Option<Ipv4Addr>,
    /// Where announcements go. `None` guesses the network's broadcast address
    /// from `local`: /16 for link-local 169.254 addresses, else /24. A host
    /// that knows its netmask should say.
    pub broadcast: Option<Ipv4Addr>,
    /// The device numbers to pick from, first free first.
    pub numbers: Vec<u8>,
    /// The collection this link serves, when it serves one: its media reply
    /// names and counts it, and the link answers as a source instead of an
    /// empty reader.
    pub serving: Option<Serving>,
    /// Deck addresses every announce and status packet is also unicast to,
    /// for a network whose broadcast does not reach them. Empty keeps the
    /// broadcast-only behaviour.
    pub targets: Vec<Ipv4Addr>,
    /// Told what happens: numbers claimed, tracks resolved, failures.
    pub trace: Option<Trace>,
    /// Whether this link may send the write commands (load, fader start, on
    /// air, sync, tempo master). Default false: a link that was not asked to
    /// write cannot send any of them.
    pub write: bool,
    /// Told of every UDP socket the link makes. `None` leaves them as made.
    pub udp: Option<Udp>,
    /// Makes the link's TCP connections. `None` connects the plain way.
    pub tcp: Option<Tcp>,
    /// A directory to keep found tracks in, so a track stays named after
    /// its player leaves the link and after a restart. `None` keeps none.
    pub cache: Option<std::path::PathBuf>,
    /// Hear all three ports, build decks and resolve tracks, but claim no
    /// device number and announce nothing: only what is broadcast is heard.
    /// [`Link::take_number`] and [`Link::give_up_number`] move between this
    /// and a number of its own. Default false: today's behaviour, a number
    /// claimed as soon as a player is heard.
    pub passive: bool,
    /// The three ports the listener binds. Default 50000…50002; a test moves
    /// them so it need not hold the link's own ports.
    pub ports: Ports,
    /// Told of every datagram heard. `None` lets them pass unobserved.
    pub packet: Option<Packet>,
    /// Open no sockets and hear nothing from the network: packets are fed in
    /// with [`Link::feed`] instead, for replaying a recorded session.
    pub offline: bool,
}

impl Config {
    pub fn new(name: &str) -> Config {
        Config {
            name: name.to_string(),
            local: None,
            broadcast: None,
            numbers: announce::NUMBERS.to_vec(),
            serving: None,
            targets: Vec::new(),
            trace: None,
            write: false,
            udp: None,
            tcp: None,
            cache: None,
            passive: false,
            ports: Ports::default(),
            packet: None,
            offline: false,
        }
    }
}

/// Where the link stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Joined {
    /// This host's address on the players' network, once a player is heard.
    pub address: Option<Ipv4Addr>,
    pub broadcast: Option<Ipv4Addr>,
    /// The device number held; `None` while waiting for a player, claiming,
    /// or when every number is taken.
    pub number: Option<u8>,
}

/// What the system did with the last packet this link sent to the network's
/// broadcast address: a claim, a keep-alive or a status.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Announce {
    /// Nothing has been sent to the broadcast address yet.
    #[default]
    Unsent,
    /// The system took the last one, and this many in a row before it.
    Going { packets: u64 },
    /// The system refused the last one.
    Refused(Refusal),
    /// The system has had the last one for this many seconds and has neither
    /// taken nor refused it: the send has not returned.
    Held { seconds: u64 },
}

/// How long a send may take before it is said to be held.
const HELD: Duration = Duration::from_secs(2);

/// A send in flight, for whoever reads the state from another thread: a
/// system that holds a send (iOS, while it waits on a person's answer about
/// the local network) would otherwise look like a link that has sent nothing.
#[derive(Default)]
pub struct Sending(Mutex<Option<Instant>>);

impl Sending {
    pub const fn new() -> Sending {
        Sending(Mutex::new(None))
    }

    /// Send, marked as in flight until the system returns.
    pub fn send<T>(&self, send: impl FnOnce() -> T) -> T {
        *lock(&self.0) = Some(Instant::now());
        let sent = send();
        *lock(&self.0) = None;
        sent
    }

    /// The whole seconds the send in flight has been held, once it is [`HELD`].
    pub fn held(&self, now: Instant) -> Option<u64> {
        let since = (*lock(&self.0))?;
        let held = now.saturating_duration_since(since);
        (held >= HELD).then_some(held.as_secs())
    }
}

/// A send the system refused: its errno where it gave one, and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub errno: Option<i32>,
    pub words: String,
}

impl Refusal {
    pub fn of(e: &io::Error) -> Refusal {
        let words = e.to_string();
        let words = words.split(" (os error").next().unwrap_or_default().to_string();
        Refusal { errno: e.raw_os_error(), words }
    }
}

impl Refusal {
    /// The errno's name, when it is one a send fails with.
    pub fn name(&self) -> Option<&'static str> {
        self.errno.and_then(errno_name)
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.errno, self.name()) {
            (Some(n), Some(name)) => write!(f, "{name} (errno {n})"),
            (Some(n), None) => write!(f, "errno {n}: {}", self.words),
            (None, _) => write!(f, "{}", self.words),
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
const ERRNO_NAMES: [(i32, &str); 9] = [
    (1, "EPERM"),
    (13, "EACCES"),
    (40, "EMSGSIZE"),
    (49, "EADDRNOTAVAIL"),
    (50, "ENETDOWN"),
    (51, "ENETUNREACH"),
    (55, "ENOBUFS"),
    (64, "EHOSTDOWN"),
    (65, "EHOSTUNREACH"),
];
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
const ERRNO_NAMES: [(i32, &str); 9] = [
    (1, "EPERM"),
    (13, "EACCES"),
    (90, "EMSGSIZE"),
    (99, "EADDRNOTAVAIL"),
    (100, "ENETDOWN"),
    (101, "ENETUNREACH"),
    (105, "ENOBUFS"),
    (112, "EHOSTDOWN"),
    (113, "EHOSTUNREACH"),
];

/// The name of an errno a send can fail with, as this system numbers them.
pub fn errno_name(errno: i32) -> Option<&'static str> {
    ERRNO_NAMES.iter().find(|(n, _)| *n == errno).map(|(_, name)| *name)
}

impl Announce {
    /// Take in the outcome of one more send. `Some` is what to say: only a
    /// change is said, so ten refusals a second are one line.
    fn took(&mut self, sent: io::Result<usize>, to: Ipv4Addr) -> Option<String> {
        match sent {
            Ok(_) => {
                let was_refused = matches!(self, Announce::Refused(_));
                let packets = match self {
                    Announce::Going { packets } => *packets + 1,
                    _ => 1,
                };
                *self = Announce::Going { packets };
                was_refused.then(|| format!("the announce to {to} is going out again"))
            }
            Err(e) if quiet(&e) => None,
            Err(e) => {
                let refusal = Refusal::of(&e);
                if matches!(self, Announce::Refused(r) if *r == refusal) {
                    return None;
                }
                let say = format!(
                    "the system refused the announce to {to}: {refusal}; no player hears this device"
                );
                *self = Announce::Refused(refusal);
                Some(say)
            }
        }
    }

    /// The report's lines for a device announcing to `to`: short ones, a
    /// phone's drawer does not wrap them.
    pub fn lines(&self, to: Ipv4Addr) -> Vec<String> {
        let mut out = vec![format!("  announcing to {to}")];
        match self {
            Announce::Unsent => {}
            Announce::Going { .. } => out.push("  going out".into()),
            Announce::Refused(r) => out.push(format!("  REFUSED: {r}")),
            Announce::Held { seconds } => out.push(format!("  HELD by the system for {seconds} s")),
        }
        out
    }
}

struct Shared {
    cfg: Config,
    announced: Mutex<Announce>,
    sending: Sending,
    /// Bumped whenever the number is given up, so its announcer stops.
    generation: AtomicU64,
    identity: Mutex<Option<Identity>>,
    joined: Mutex<Joined>,
    resolver: Arc<Resolver>,
    seen: Mutex<BTreeMap<[u8; 6], Instant>>,
    /// The announce port, to send from as rekordbox does. `None` offline.
    announce: Option<UdpSocket>,
    send: Option<UdpSocket>,
    /// The beat port, to send the write commands that go on 50001. `None`
    /// offline.
    beat: Option<UdpSocket>,
    stop: Arc<AtomicBool>,
    /// Whether to claim a number: `!Config::passive`, flipped by
    /// [`Link::take_number`] and [`Link::give_up_number`].
    want_number: AtomicBool,
    store: Mutex<Store>,
    trace: Trace,
    ports: Ports,
    /// The lookup threads, joined on stop so their sockets close.
    lookups: Mutex<Vec<JoinHandle<()>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn quiet(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

fn v4(from: SocketAddr) -> Option<Ipv4Addr> {
    match from {
        SocketAddr::V4(a) => Some(*a.ip()),
        SocketAddr::V6(_) => None,
    }
}

/// The address this host would send to `peer` from. No packet is sent.
pub fn local_address_to(peer: Ipv4Addr) -> io::Result<Ipv4Addr> {
    address_to(peer, port::ANNOUNCE, None)
}

/// [`local_address_to`] as the link's own sockets would be routed: the host
/// is told of the socket that asks, as it is of the ones that send.
fn address_to(peer: Ipv4Addr, port: u16, udp: Option<&Udp>) -> io::Result<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    if let Some(udp) = udp {
        udp(&s);
    }
    s.connect((peer, port))?;
    match s.local_addr()? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Ok(*a.ip()),
        _ => Err(io::Error::other("no IPv4 route to the player")),
    }
}

/// A guess at the broadcast address of `local`'s network.
pub fn guess_broadcast(local: Ipv4Addr) -> Ipv4Addr {
    let o = local.octets();
    if o[0] == 169 && o[1] == 254 {
        Ipv4Addr::new(169, 254, 255, 255)
    } else {
        Ipv4Addr::new(o[0], o[1], o[2], 255)
    }
}

/// Whether `from` is on the network `addr` announces to at `broadcast`: the
/// same address above the host bits the broadcast address sets. The ports
/// hear every network the host is on (a phone on the decks' wire is also on
/// a wifi), and a device on another one is not a neighbour: it can't clash
/// with our number and is not a player to join.
pub fn on_network(addr: Ipv4Addr, broadcast: Ipv4Addr, from: Ipv4Addr) -> bool {
    let host = u32::from(broadcast).trailing_ones();
    let mask = u32::MAX.checked_shl(host).unwrap_or(0);
    u32::from(addr) & mask == u32::from(from) & mask
}

/// The addresses one announce or status packet goes to: the broadcast first,
/// then each directed deck address, for a network whose broadcast does not
/// reach every deck.
pub fn destinations(broadcast: Ipv4Addr, targets: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    std::iter::once(broadcast).chain(targets.iter().copied()).collect()
}

/// A listening socket. Its clones are the same socket to the system, so the
/// host is told of it once, here. The port is bound with reuse-address and
/// reuse-port, so another socket in the process or another app on the device
/// can hold it too.
fn listen(port: u16, udp: Option<&Udp>) -> io::Result<UdpSocket> {
    let s = socket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))?;
    s.set_broadcast(true)?;
    s.set_read_timeout(Some(POLL))?;
    if let Some(udp) = udp {
        udp(&s);
    }
    Ok(s)
}

/// Why a joined link gives up its place to join afresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moved {
    /// This host now sends to the players from another address.
    To(Ipv4Addr),
    /// There has been no way to the players for [`ROUTE_LOST`].
    Lost,
}

/// Whether the address a link joined from is still the one this host sends
/// to the players from, as asked every [`ROUTE_CHECK`].
struct Route {
    held: Ipv4Addr,
    /// Since when no address was found.
    lost: Option<Instant>,
}

impl Route {
    fn new(held: Ipv4Addr) -> Route {
        Route { held, lost: None }
    }

    /// Take in what was `found` at `now`. Another address moves the link at
    /// once; no address at all only once it has lasted, since an interface
    /// that is coming up has none for a moment.
    fn check(&mut self, found: Option<Ipv4Addr>, now: Instant) -> Option<Moved> {
        match found {
            Some(a) if a == self.held => {
                self.lost = None;
                None
            }
            Some(a) => Some(Moved::To(a)),
            None => {
                let since = *self.lost.get_or_insert(now);
                (now.saturating_duration_since(since) >= ROUTE_LOST).then_some(Moved::Lost)
            }
        }
    }
}

/// Says each thing once in a row: a failure that repeats every two seconds
/// is one line, and a new reason is a new line.
#[derive(Default)]
struct Once(Option<String>);

impl Once {
    fn new_to_say(&mut self, what: &str) -> bool {
        if self.0.as_deref() == Some(what) {
            return false;
        }
        self.0 = Some(what.to_string());
        true
    }
}

/// How a watch on a held number ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Left {
    /// Another device uses the number: pick another, from the same address.
    Clash,
    /// The address is no longer the way to the players: join from the start.
    Moved,
    /// A deck names the number as the source of its track: it is another
    /// device's. Pick another.
    Named,
    Stopped,
}

impl Shared {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn send_to(&self, packet: &[u8], to: Ipv4Addr, port: u16) {
        if let Some(send) = &self.send {
            let _ = send.send_to(packet, SocketAddrV4::new(to, port));
        }
    }

    /// Send an announce or status packet to the network's broadcast and, in
    /// directed mode, to each known deck address too.
    fn announce_to(&self, packet: &[u8], broadcast: Ipv4Addr, port: u16) {
        self.announce_from(self.send.as_ref(), packet, broadcast, port);
    }

    /// The same from `out`; what the system did with the broadcast is kept
    /// for [`Link::announce`], and said when it changes.
    fn announce_from(&self, out: Option<&UdpSocket>, packet: &[u8], broadcast: Ipv4Addr, port: u16) {
        let Some(out) = out else { return };
        for to in destinations(broadcast, &self.cfg.targets) {
            let to_port = SocketAddrV4::new(to, port);
            if to != broadcast {
                let _ = out.send_to(packet, to_port);
                continue;
            }
            let sent = self.sending.send(|| out.send_to(packet, to_port));
            {
                let say = lock(&self.announced).took(sent, to);
                if let Some(say) = say {
                    (self.trace)(&say);
                }
            }
        }
    }

    /// A write command to the beat port (50001).
    fn send_beat_to(&self, packet: &[u8], to: Ipv4Addr) {
        if let Some(beat) = &self.beat {
            let _ = beat.send_to(packet, SocketAddrV4::new(to, self.ports.beat));
        }
    }

    /// Tell the host of a datagram heard on `port` (its configured port).
    fn packet_hook(&self, port: u16, from: SocketAddr, bytes: &[u8]) {
        if let Some(packet) = &self.cfg.packet {
            packet(port, from, bytes);
        }
    }

    /// Run a change to the decks, then start the lookups it asked for.
    fn with_store(self: &Arc<Self>, change: impl FnOnce(&mut Store, Instant)) {
        let wanted = {
            let mut store = lock(&self.store);
            change(&mut store, Instant::now());
            store.take_wanted()
        };
        self.look_up(wanted);
    }

    fn look_up(self: &Arc<Self>, wanted: Vec<(Key, Ipv4Addr)>) {
        if self.stopped() {
            return;
        }
        for (key, addr) in wanted {
            if self.stopped() {
                return;
            }
            let shared = self.clone();
            let spawned = std::thread::Builder::new()
                .name("prodjlink-resolve".into())
                .spawn(move || {
                    if shared.stopped() {
                        return;
                    }
                    let found = if addr.is_unspecified() {
                        Err(io::Error::other(format!(
                            "player {} is not on the link",
                            key.source
                        )))
                    } else {
                        shared.resolver.resolve(key, addr)
                    };
                    // A rekordbox track whose player is gone or knows no
                    // such track: a rekordbox that left and came back holds
                    // another number now. Ask the ones here, and believe
                    // the one whose track has the tempo the deck reports.
                    let (mut key_asked, mut addr_asked) = (key, addr);
                    let mut found = found;
                    if found.is_err() && key.slot == SLOT_REKORDBOX {
                        let (others, bpm) = {
                            let store = lock(&shared.store);
                            (store.other_rekordboxes(key.source), store.track_bpm_of(key))
                        };
                        for (n, a) in others {
                            let alt = Key { source: n, ..key };
                            let Ok(r) = shared.resolver.resolve(alt, a) else {
                                continue;
                            };
                            if bpm > 0.0 && (r.track.bpm - bpm).abs() <= 0.5 {
                                (shared.trace)(&format!(
                                    "{key}: found on device {n}, the rekordbox that was {}",
                                    key.source
                                ));
                                (key_asked, addr_asked, found) = (alt, a, Ok(r));
                                break;
                            }
                        }
                    }
                    let dir = shared.cfg.cache.as_deref();
                    // a whole answer is kept, for the day its player is gone
                    let keep = |r: &Resolved| {
                        let art = lock(&shared.resolver.art).get(&r.art);
                        if let Some(dir) = dir {
                            cache::put(dir, key, r, art.as_deref().unwrap_or_default());
                        }
                    };
                    let mut kept = None;
                    let mut from_cache = None;
                    match &found {
                        Ok(r) if !r.partial => {
                            keep(r);
                            kept = Some(r.clone());
                        }
                        Ok(_) => {}
                        Err(e) => {
                            let bpm = lock(&shared.store).track_bpm_of(key);
                            from_cache = dir.and_then(|d| cache::get(d, key, bpm));
                            match &from_cache {
                                Some((t, _)) => (shared.trace)(&format!(
                                    "{key}: {e}; showing the kept copy, {} - {}",
                                    t.artist, t.title
                                )),
                                None => (shared.trace)(&format!("{key}: {e}")),
                            }
                        }
                    }
                    let shown = found.is_ok();
                    let wanted = {
                        let mut store = lock(&shared.store);
                        let now = Instant::now();
                        match from_cache {
                            // asked again a few times, in case it comes back
                            Some((track, art)) => {
                                let art = if art.is_empty() {
                                    String::new()
                                } else {
                                    shared.resolver.keep_art(art)
                                };
                                let r = Resolved {
                                    art,
                                    partial: true,
                                    track,
                                };
                                store.from_cache(key, r, now);
                            }
                            // a player that is not there was never asked:
                            // nothing failed, and its announcing asks it
                            None if addr.is_unspecified() => {}
                            None => store.resolved(key, found.ok(), now),
                        }
                        store.take_wanted()
                    };
                    shared.look_up(wanted);
                    if !shown {
                        return;
                    }
                    match shared.resolver.detail(key_asked, addr_asked) {
                        Ok((detail, rate)) => {
                            if let Some(mut r) = kept {
                                (r.track.detail, r.track.detail_rate) = (detail.clone(), rate);
                                keep(&r);
                            }
                            lock(&shared.store).detailed(key, detail, rate);
                        }
                        Err(e) => (shared.trace)(&format!("detail of {key}: {e}")),
                    }
                });
            match spawned {
                Ok(handle) => lock(&self.lookups).push(handle),
                Err(_) => lock(&self.store).resolved(key, None, Instant::now()),
            }
        }
    }

    /// Take in a keep-alive heard on the announce port.
    fn observe(self: &Arc<Self>, packet: &[u8], from: Ipv4Addr) -> Option<(u8, Kind)> {
        if packet.len() != 54 {
            return None;
        }
        let ka = parse_keep_alive(packet)?;
        let now = Instant::now();
        {
            let mut seen = lock(&self.seen);
            seen.retain(|_, at| now - *at < DEVICE_TIMEOUT);
            seen.insert(ka.mac, now);
        }
        if lock(&self.joined).address != Some(from) {
            self.with_store(|s, now| s.device(ka.number, from, &ka.name, ka.device_type, now));
        }
        Some((ka.number, ka.kind()))
    }

    fn peers(&self) -> u8 {
        let now = Instant::now();
        let seen = lock(&self.seen);
        let n = seen
            .values()
            .filter(|at| now - **at < DEVICE_TIMEOUT)
            .count();
        (n + 1).min(255) as u8
    }

    fn sleep(&self, generation: u64, d: Duration) -> bool {
        let until = Instant::now() + d;
        loop {
            if self.stopped() || self.generation.load(Ordering::Relaxed) != generation {
                return false;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            std::thread::sleep(left.min(Duration::from_millis(25)));
        }
    }
}

/// The announce port as the number picker hears it.
struct Picking<'a> {
    addr: Ipv4Addr,
    broadcast: Ipv4Addr,
    shared: &'a Arc<Shared>,
    socket: &'a UdpSocket,
}

impl Heard for Picking<'_> {
    fn read(&mut self, deadline: Instant) -> Result<Option<(u8, u8, Ipv4Addr)>, Stopped> {
        let mut buf = [0u8; 2048];
        loop {
            if self.shared.stopped() || !self.shared.want_number.load(Ordering::Relaxed) {
                return Err(Stopped);
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            let (n, from) = match self.socket.recv_from(&mut buf) {
                Ok(got) => got,
                Err(e) if quiet(&e) => continue,
                Err(_) => return Err(Stopped),
            };
            self.shared
                .packet_hook(self.shared.ports.announce, from, &buf[..n]);
            let Some(from) =
                v4(from).filter(|f| *f != self.addr && on_network(self.addr, self.broadcast, *f))
            else {
                continue;
            };
            self.shared.observe(&buf[..n], from);
            if let Some((typ, number)) = announce::number_in(&buf[..n]) {
                return Ok(Some((typ, number, from)));
            }
        }
    }

    fn claim(&mut self, number: u8, count: u8) -> Result<(), Stopped> {
        let id = Identity {
            addr: self.addr,
            mac: announce::mac_from(self.addr),
            name: self.shared.cfg.name.clone(),
            number,
            serving: self.shared.cfg.serving.clone(),
        };
        self.shared
            .announce_to(&id.number_claim(count), self.broadcast, self.shared.ports.announce);
        Ok(())
    }
}

/// Wait on the announce port for a player or mixer: its address. `None` when
/// the link stops, or `until` passes with none heard.
fn hear_player(
    shared: &Arc<Shared>,
    socket: &UdpSocket,
    until: Option<Instant>,
) -> Option<Ipv4Addr> {
    let mut buf = [0u8; 2048];
    let mut fallback: Option<(Ipv4Addr, Instant)> = None;
    while !shared.stopped()
        && shared.want_number.load(Ordering::Relaxed)
        && until.is_none_or(|t| Instant::now() < t)
    {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => {
                if let Some((first, at)) = fallback {
                    if at.elapsed() >= VIRTUAL_WAIT {
                        return Some(first);
                    }
                }
                continue;
            }
            Err(_) => return None,
        };
        shared.packet_hook(shared.ports.announce, from, &buf[..n]);
        let Some(from) = v4(from) else { continue };
        if let Some((number, k)) = shared.observe(&buf[..n], from) {
            if k == Kind::Computer {
                continue;
            }
            // A deck (numbers 1 to 6) names the network at once. A virtual
            // player (another L1NK, on 17 and up) may be on another network
            // this host is also on, so it only names it when no deck speaks
            // within a few keep-alives.
            if number <= 6 {
                return Some(from);
            }
            let (first, at) = *fallback.get_or_insert((from, Instant::now()));
            if at.elapsed() >= VIRTUAL_WAIT {
                return Some(first);
            }
        }
    }
    fallback.map(|(first, _)| first)
}

/// The address to join from: the one asked for, else the one this host
/// routes to `player` from. A host that has none yet (the interface is still
/// coming up, or its sockets are not yet tied to the players' network) is
/// asked again at each player heard, and every [`ADDRESS_RETRY`] at least;
/// the reason is said once. `None` only when the link stops.
fn find_address(
    shared: &Arc<Shared>,
    socket: &UdpSocket,
    mut player: Ipv4Addr,
) -> Option<(Ipv4Addr, Ipv4Addr)> {
    if let Some(addr) = shared.cfg.local {
        return Some((player, addr));
    }
    let mut said = Once::default();
    while !shared.stopped() {
        match address_to(player, shared.ports.announce, shared.cfg.udp.as_ref()) {
            Ok(addr) => return Some((player, addr)),
            Err(e) => {
                let why = e.to_string();
                if said.new_to_say(&why) {
                    (shared.trace)(&format!(
                        "heard {player} but have no address to join from: {why}; trying again"
                    ));
                }
            }
        }
        let until = Instant::now() + ADDRESS_RETRY;
        if let Some(heard) = hear_player(shared, socket, Some(until)) {
            player = heard;
        }
    }
    None
}

/// The announce port: find the network, claim a number, then watch who else
/// is here, greet new players and move if the number is contested. When the
/// address joined from stops being the way to the players, all of it again.
/// In the passive mode it only observes, until a number is taken.
fn discover(shared: Arc<Shared>, socket: UdpSocket) {
    let mut announcers: Vec<JoinHandle<()>> = Vec::new();
    while !shared.stopped() {
        if shared.want_number.load(Ordering::Relaxed) {
            join(&shared, &socket, &mut announcers);
            // Announcers of numbers given up have said goodbye by now, or will.
            announcers.retain(|h| !h.is_finished());
        } else {
            passive(&shared, &socket);
        }
    }
    for h in announcers {
        let _ = h.join();
    }
}

/// Read the announce port without claiming a number: devices are heard and
/// decks built, nothing is sent. Ends when a number is taken or the link
/// stops.
fn passive(shared: &Arc<Shared>, socket: &UdpSocket) {
    let mut buf = [0u8; 2048];
    while !shared.stopped() && !shared.want_number.load(Ordering::Relaxed) {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => continue,
            Err(_) => return,
        };
        if let Some(from) = v4(from) {
            shared.packet_hook(
                shared.ports.announce,
                SocketAddr::V4(SocketAddrV4::new(from, shared.ports.announce)),
                &buf[..n],
            );
            shared.observe(&buf[..n], from);
        }
    }
}

/// Join once: hear a player, find the address and broadcast, and hold a
/// number until the link stops or the address moves.
fn join(shared: &Arc<Shared>, socket: &UdpSocket, announcers: &mut Vec<JoinHandle<()>>) {
    *lock(&shared.joined) = Joined::default();
    *lock(&shared.announced) = Announce::default();
    // A serving device on a known network joins at once, without waiting to
    // hear a player; a reader waits to hear one to learn the network.
    let (player, addr, broadcast) = match (shared.cfg.local, shared.cfg.broadcast) {
        (Some(addr), Some(broadcast)) => {
            (shared.trace)(&format!("joining from {addr}, announcing to {broadcast}"));
            (Ipv4Addr::UNSPECIFIED, addr, broadcast)
        }
        _ => {
            (shared.trace)("waiting for a player");
            let Some(player) = hear_player(shared, socket, None) else {
                return;
            };
            let Some((player, addr)) = find_address(shared, socket, player) else {
                return;
            };
            let broadcast = shared
                .cfg
                .broadcast
                .unwrap_or_else(|| guess_broadcast(addr));
            (shared.trace)(&format!("found a player at {player}; joining from {addr}"));
            (player, addr, broadcast)
        }
    };
    *lock(&shared.joined) = Joined {
        address: Some(addr),
        broadcast: Some(broadcast),
        number: None,
    };
    while !shared.stopped() {
        let mut picking = Picking {
            addr,
            broadcast,
            shared,
            socket,
        };
        // Never a number a deck names as the source of its track: that is
        // a rekordbox that left (a laptop closed, a phone asleep), its
        // tracks are still loaded, and holding its number would send every
        // question about them to this host, and keep it from coming back
        // as itself.
        let named = lock(&shared.store).sources();
        let mut pool: Vec<u8> = shared
            .cfg
            .numbers
            .iter()
            .copied()
            .filter(|n| !named.contains(n))
            .collect();
        if pool.is_empty() {
            pool.clone_from(&shared.cfg.numbers);
        }
        let number = match announce::pick(&mut picking, &pool, addr) {
            Err(Stopped) => break,
            Ok(Some(n)) => n,
            Ok(None) => {
                (shared.trace)("every device number is in use on this network; trying again");
                let until = Instant::now() + NUMBERS_TAKEN_WAIT;
                while Instant::now() < until && !shared.stopped() {
                    let _ = picking.read(until);
                }
                continue;
            }
        };
        let id = Identity {
            addr,
            mac: announce::mac_from(addr),
            name: shared.cfg.name.clone(),
            number,
            serving: shared.cfg.serving.clone(),
        };
        *lock(&shared.identity) = Some(id.clone());
        lock(&shared.joined).number = Some(number);
        shared.with_store(|s, now| {
            s.device(number, addr, crate::store::OWN_MODEL, announce::COMPUTER_TYPE, now)
        });
        (shared.trace)(&format!(
            "listening as {} on {addr}, device number {number}",
            id.name
        ));
        let generation = shared.generation.load(Ordering::Relaxed);
        // rekordbox, whose numbers 41 and up are, sends no status of its own.
        let runs: &[Announcer] = if id.rekordbox() {
            &[keep_alive]
        } else {
            &[keep_alive, status]
        };
        for &run in runs {
            let (shared, id) = (shared.clone(), id.clone());
            if let Ok(h) = std::thread::Builder::new()
                .name("prodjlink-announce".into())
                .spawn(move || run(shared, id, broadcast, generation))
            {
                announcers.push(h);
            }
        }
        let left = watch(shared, socket, &id, broadcast, player);
        // The number is given up: by a clash, because the address moved, or
        // because the link is closing.
        shared.generation.fetch_add(1, Ordering::Relaxed);
        *lock(&shared.identity) = None;
        lock(&shared.joined).number = None;
        shared.with_store(|s, now| s.forget(number, now));
        match left {
            Left::Clash => (shared.trace)("moving to another device number"),
            Left::Named => (shared.trace)(&format!(
                "a deck's track came from device {number}: leaving that number to its owner"
            )),
            Left::Moved => return,
            Left::Stopped => {}
        }
    }
}

/// Hear the announce port until our number is contested, the address we hold
/// it from stops being the way to the players, or the link stops. `player` is
/// the one the address was found by.
fn watch(
    shared: &Arc<Shared>,
    socket: &UdpSocket,
    id: &Identity,
    broadcast: Ipv4Addr,
    mut player: Ipv4Addr,
) -> Left {
    let mut clash = Clash::new(id.addr, id.number);
    // L1NK starts watching once its first keep-alive is out and settled.
    let armed = Instant::now() + Duration::from_millis(1200) + KEEP_ALIVE;
    let mut greeted = BTreeSet::new();
    let mut buf = [0u8; 2048];
    // An address that was asked for is held whatever the routes say.
    let mut route = shared.cfg.local.is_none().then(|| Route::new(id.addr));
    let mut check = Instant::now() + ROUTE_CHECK;
    while !shared.stopped() {
        if !shared.want_number.load(Ordering::Relaxed) {
            return Left::Stopped;
        }
        if let Some(route) = route.as_mut().filter(|_| Instant::now() >= check) {
            check = Instant::now() + ROUTE_CHECK;
            let found = address_to(player, shared.ports.announce, shared.cfg.udp.as_ref()).ok();
            match route.check(found, Instant::now()) {
                Some(Moved::To(to)) => {
                    (shared.trace)(&format!(
                        "address moved from {} to {to}; joining again",
                        id.addr
                    ));
                    return Left::Moved;
                }
                Some(Moved::Lost) => {
                    (shared.trace)(&format!(
                        "no way to the players from {} any more; joining again",
                        id.addr
                    ));
                    return Left::Moved;
                }
                None => {}
            }
        }
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => continue,
            Err(_) => return Left::Stopped,
        };
        shared.packet_hook(shared.ports.announce, from, &buf[..n]);
        let Some(from) = v4(from).filter(|f| *f != id.addr && on_network(id.addr, broadcast, *f))
        else {
            continue;
        };
        let Some((number, k)) = shared.observe(&buf[..n], from) else {
            continue;
        };
        if k != Kind::Computer {
            player = from;
        }
        let now = Instant::now();
        if now >= armed {
            let named = lock(&shared.store).sources();
            let free = shared.cfg.numbers.iter().any(|n| !named.contains(n));
            if named.contains(&id.number) && free {
                return Left::Named;
            }
        }
        if now >= armed && clash.moves(number, from, now) {
            (shared.trace)(&format!("device number {number} is also used by {from}"));
            return Left::Clash;
        }
        if k == Kind::Player && !id.rekordbox() && greeted.insert(from) {
            shared.send_to(&id.name_packet(), from, shared.ports.status);
            shared.send_to(&id.hello(), from, shared.ports.status);
        }
    }
    Left::Stopped
}

/// Claim the number, then say we are here in our turn of every interval.
/// On 17 and 18 the claim is a CDJ's; on 41 and up it is rekordbox's, sent
/// from the announce port, except that only our own number is claimed where
/// rekordbox (and L1NK) claim all six of the pool.
fn keep_alive(shared: Arc<Shared>, id: Identity, broadcast: Ipv4Addr, generation: u64) {
    let ms = Duration::from_millis;
    let out = if id.rekordbox() {
        shared.announce.as_ref()
    } else {
        shared.send.as_ref()
    };
    let send =
        |packet: &[u8]| shared.announce_from(out, packet, broadcast, shared.ports.announce);
    let (claims, wait) = if id.rekordbox() {
        (6, ms(200))
    } else {
        (3, ms(100))
    };
    let steps = (1..=3u8)
        .map(|n| (id.claim(n), ms(300)))
        .chain((1..=claims).map(|n| (id.number_claim(n), wait)));
    for (packet, wait) in steps {
        send(&packet);
        if !shared.sleep(generation, wait) {
            break;
        }
    }
    while !shared.stopped() && shared.generation.load(Ordering::Relaxed) == generation {
        send(&id.keep_alive(shared.peers()));
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        if !shared.sleep(generation, announce::until_turn(unix, id.number)) {
            break;
        }
    }
    // Players otherwise keep a device that left for several seconds.
    for _ in 0..3 {
        send(&id.goodbye());
    }
}

/// rekordbox's link state, a second and then two more after a player asks.
fn pulse(shared: Arc<Shared>, id: Identity, to: Ipv4Addr, generation: u64) {
    for wait in [Duration::from_millis(1200), Duration::from_millis(2300)] {
        if !shared.sleep(generation, wait) {
            return;
        }
        for _ in 0..2 {
            shared.send_to(&id.rb_link_state(), to, shared.ports.status);
        }
    }
}

/// Our own status, to the status port ten times a second.
fn status(shared: Arc<Shared>, id: Identity, broadcast: Ipv4Addr, generation: u64) {
    let packet = id.status();
    loop {
        shared.announce_to(&packet, broadcast, shared.ports.status);
        if !shared.sleep(generation, announce::STATUS_INTERVAL) {
            return;
        }
    }
}

/// The beat port: beats, and the CDJ-3000's precise position.
fn beats(shared: Arc<Shared>, socket: UdpSocket) {
    let mut buf = [0u8; 2048];
    while !shared.stopped() {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => continue,
            Err(_) => return,
        };
        shared.packet_hook(shared.ports.beat, from, &buf[..n]);
        if let Some(b) = parse_beat(&buf[..n]) {
            shared.with_store(|s, now| s.beat(&b, now));
        } else if let Some(p) = parse_position(&buf[..n]) {
            let rate = 1.0 + f64::from(p.pitch_percent_x100) / 10_000.0;
            lock(&shared.store).precise(p.device, p.position_ms, rate, Instant::now());
        }
    }
}

/// The status port: what each deck has loaded and is doing, and the
/// questions players ask a device. Also the once-a-second tidy.
fn statuses(shared: Arc<Shared>, socket: UdpSocket) {
    let mut buf = [0u8; 2048];
    let mut tidy = Instant::now() + Duration::from_secs(1);
    while !shared.stopped() {
        if Instant::now() >= tidy {
            tidy += Duration::from_secs(1);
            shared.with_store(|s, now| s.expire(now));
        }
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => continue,
            Err(_) => return,
        };
        shared.packet_hook(shared.ports.status, from, &buf[..n]);
        let packet = &buf[..n];
        if n < 11 || &packet[..10] != MAGIC {
            continue;
        }
        if let Some(st) = parse_status(packet) {
            shared.with_store(|s, now| s.status(&st, now));
            continue;
        }
        let (Some(from), Some(id)) = (v4(from), lock(&shared.identity).clone()) else {
            continue;
        };
        if from != id.addr {
            for reply in id.replies(packet) {
                shared.send_to(&reply, from, shared.ports.status);
            }
            if id.pulses(packet) {
                let (shared, generation) =
                    (shared.clone(), shared.generation.load(Ordering::Relaxed));
                let _ = std::thread::Builder::new()
                    .name("prodjlink-pulse".into())
                    .spawn(move || pulse(shared, id, from, generation));
            }
        }
    }
}

/// Why a write command did not go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// The link was not asked to write (`Config::write` is false).
    Disabled,
    /// The link holds no device number yet: nothing to send from.
    NoNumber,
    /// The player the command is for has not been heard.
    Unheard(u8),
    /// The link has no broadcast address yet.
    NoBroadcast,
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Disabled => write!(f, "the link was not asked to write"),
            WriteError::NoNumber => write!(f, "no number on the link yet"),
            WriteError::Unheard(player) => write!(f, "player {player} has not been heard"),
            WriteError::NoBroadcast => write!(f, "this network has no broadcast address"),
        }
    }
}

impl std::error::Error for WriteError {}

/// A place on the link. Dropping it says goodbye and stops its threads.
pub struct Link {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Link {
    /// Join the network as a virtual player called `name`: claim a free
    /// device number the way L1NK does, keep it alive, hear ports 50000,
    /// 50001 and 50002, and look tracks up in background threads. Fails only
    /// when a port can't be bound; everything after happens in the
    /// background and shows in [`Link::snapshot`] and [`Link::joined`].
    pub fn spawn(name: &str) -> io::Result<Link> {
        Link::spawn_with(Config::new(name))
    }

    pub fn spawn_with(cfg: Config) -> io::Result<Link> {
        let trace: Trace = cfg.trace.clone().unwrap_or_else(|| Arc::new(|_| {}));
        let stop = Arc::new(AtomicBool::new(false));
        let ports = cfg.ports;
        let want_number = !cfg.passive;
        // Bind the three ports first (unless offline), so the shared struct
        // holds a sending clone of each and the port threads hold the originals.
        let bound = if cfg.offline {
            None
        } else {
            Some((
                listen(cfg.ports.announce, cfg.udp.as_ref())?,
                listen(cfg.ports.beat, cfg.udp.as_ref())?,
                listen(cfg.ports.status, cfg.udp.as_ref())?,
            ))
        };
        let resolver = Arc::new(Resolver::new(
            trace.clone(),
            cfg.udp.clone(),
            cfg.tcp.clone(),
            stop.clone(),
        ));
        let shared = Arc::new(Shared {
            generation: AtomicU64::new(0),
            identity: Mutex::new(None),
            joined: Mutex::new(Joined::default()),
            resolver,
            cfg,
            announced: Mutex::new(Announce::default()),
            sending: Sending::new(),
            seen: Mutex::new(BTreeMap::new()),
            announce: bound.as_ref().map(|(a, _, _)| a.try_clone()).transpose()?,
            send: bound.as_ref().map(|(_, _, s)| s.try_clone()).transpose()?,
            beat: bound.as_ref().map(|(_, b, _)| b.try_clone()).transpose()?,
            stop,
            want_number: AtomicBool::new(want_number),
            store: Mutex::new(Store::default()),
            trace,
            ports,
            lookups: Mutex::new(Vec::new()),
        });
        let mut threads = Vec::new();
        if let Some((announce, beat, status)) = bound {
            let runs: [(&str, Run, UdpSocket); 3] = [
                ("prodjlink-announce", discover, announce),
                ("prodjlink-beat", beats, beat),
                ("prodjlink-status", statuses, status),
            ];
            for (name, run, socket) in runs {
                let shared = shared.clone();
                threads.push(
                    std::thread::Builder::new()
                        .name(name.into())
                        .spawn(move || run(shared, socket))?,
                );
            }
        }
        Ok(Link { shared, threads })
    }

    /// The latest state: a cheap clone.
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.shared.store).snapshot()
    }

    /// Cover art bytes (JPEG or PNG) by the key in [`crate::Deck::art`].
    pub fn art(&self, key: &str) -> Option<Arc<[u8]>> {
        lock(&self.shared.resolver.art).get(key)
    }

    /// The link as lines of text, for a person setting it up: where this
    /// device stands, the devices announcing, and each deck's track.
    pub fn report(&self) -> Vec<String> {
        let j = self.joined();
        let mut out = vec!["THIS DEVICE".to_string()];
        out.push(match (j.number, j.address) {
            (Some(n), Some(a)) => format!("  {n:>2}  {}  {a}", self.shared.cfg.name),
            (None, Some(a)) => format!("  taking a number, from {a}"),
            _ if self.passive() => "  reading without a number".to_string(),
            _ => "  waiting to hear a player".to_string(),
        });
        if let Some(b) = j.broadcast {
            out.extend(self.announce().lines(b));
        }
        out.extend(lock(&self.shared.store).report(j.number));
        out
    }

    /// What the system did with the last packet sent to the broadcast
    /// address: going out, or refused and with which error.
    pub fn announce(&self) -> Announce {
        match self.shared.sending.held(Instant::now()) {
            Some(seconds) => Announce::Held { seconds },
            None => lock(&self.shared.announced).clone(),
        }
    }

    /// Whether the link is reading without a number (it claims none and
    /// announces nothing).
    pub fn passive(&self) -> bool {
        !self.shared.want_number.load(Ordering::Relaxed)
    }

    /// Take a device number: a passive link claims one as a [`Link::spawn`]
    /// link would have from the start. Nothing happens when one is held or
    /// being claimed.
    pub fn take_number(&self) {
        if self.passive() {
            (self.shared.trace)("taking a number");
            self.shared.want_number.store(true, Ordering::Relaxed);
        }
    }

    /// Give the number up: the announcer says goodbye and stops, and the
    /// link goes on reading without one. Nothing happens when it is already
    /// passive.
    pub fn give_up_number(&self) {
        if !self.passive() {
            self.shared.want_number.store(false, Ordering::Relaxed);
            // Bump the generation so the announcer stops and sends goodbye.
            self.shared.generation.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Feed one datagram in as if it had been heard on `port` (the link's
    /// configured port), instead of the network: for replaying a recorded
    /// session, and for tests. Works online and offline; the packet hook is
    /// called with it too.
    pub fn feed(&self, port: u16, from: SocketAddr, bytes: &[u8]) {
        let shared = &self.shared;
        shared.packet_hook(port, from, bytes);
        let Some(from_v4) = v4(from) else { return };
        if port == shared.ports.announce {
            shared.observe(bytes, from_v4);
        } else if port == shared.ports.beat {
            if let Some(b) = parse_beat(bytes) {
                shared.with_store(|s, now| s.beat(&b, now));
            } else if let Some(p) = parse_position(bytes) {
                let rate = 1.0 + f64::from(p.pitch_percent_x100) / 10_000.0;
                lock(&shared.store).precise(p.device, p.position_ms, rate, Instant::now());
            }
        } else if port == shared.ports.status {
            if bytes.len() >= 11 && &bytes[..10] == MAGIC {
                if let Some(st) = parse_status(bytes) {
                    shared.with_store(|s, now| s.status(&st, now));
                }
            }
        }
    }

    /// Our address and device number, as far as joining has got.
    pub fn joined(&self) -> Joined {
        *lock(&self.shared.joined)
    }

    /// The device number to send from, or why not. Write commands need the
    /// link to have been asked to write and to hold a number.
    fn device_for_write(&self) -> Result<u8, WriteError> {
        if !self.shared.cfg.write {
            return Err(WriteError::Disabled);
        }
        lock(&self.shared.joined).number.ok_or(WriteError::NoNumber)
    }

    /// A player's address, if it has been heard.
    fn player_address(&self, target: u8) -> Result<Ipv4Addr, WriteError> {
        lock(&self.shared.store)
            .address_of(target)
            .ok_or(WriteError::Unheard(target))
    }

    /// The network's broadcast address, once joining found it.
    fn broadcast_for_write(&self) -> Result<Ipv4Addr, WriteError> {
        lock(&self.shared.joined)
            .broadcast
            .ok_or(WriteError::NoBroadcast)
    }

    /// Load `track` on player `target`. Sent twice, as a rekordbox sends a
    /// load; the deck answers on the status port. The track's media must be
    /// on a player this link can name (the player whose slot it is on).
    pub fn load(&self, target: u8, track: load::TrackKey) -> Result<(), WriteError> {
        let device = self.device_for_write()?;
        let to = self.player_address(target)?;
        let packet = load::load(target, track, &self.shared.cfg.name, device);
        self.shared.send_to(&packet, to, self.shared.ports.status);
        self.shared.send_to(&packet, to, self.shared.ports.status);
        Ok(())
    }

    /// The mixer's fader start: the players on the channels in `start` start,
    /// those in `stop` go back to their cue, the rest are left. Channels are
    /// 1–4. Broadcast to the link.
    pub fn fader_start(&self, start: &[u8], stop: &[u8]) -> Result<(), WriteError> {
        let device = self.device_for_write()?;
        let to = self.broadcast_for_write()?;
        let packet = fader::fader_start(start, stop, &self.shared.cfg.name, device);
        self.shared.send_beat_to(&packet, to);
        Ok(())
    }

    /// Which channels the audience hears, channel 1 first: four of them, or
    /// six as a DJM-V10 says it. Broadcast to the link.
    pub fn on_air(&self, channels: &[bool]) -> Result<(), WriteError> {
        let device = self.device_for_write()?;
        let to = self.broadcast_for_write()?;
        let packet = onair::on_air(channels, &self.shared.cfg.name, device);
        self.shared.send_beat_to(&packet, to);
        Ok(())
    }

    /// Turn player `target`'s sync on or off.
    pub fn sync(&self, target: u8, on: bool) -> Result<(), WriteError> {
        let device = self.device_for_write()?;
        let to = self.player_address(target)?;
        let packet = sync::sync(on, &self.shared.cfg.name, device);
        self.shared.send_beat_to(&packet, to);
        Ok(())
    }

    /// Tell player `target` to take tempo master (the master handoff).
    pub fn become_master(&self, target: u8) -> Result<(), WriteError> {
        let device = self.device_for_write()?;
        let to = self.player_address(target)?;
        let packet = sync::become_master(&self.shared.cfg.name, device);
        self.shared.send_beat_to(&packet, to);
        Ok(())
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // Lookups abandon once stopped (their resolver checks the flag), so
        // they join within about a second; the port threads close their
        // sockets as they exit, and the shared socket clones close with them.
        loop {
            let batch: Vec<JoinHandle<()>> = {
                let mut lookups = lock(&self.shared.lookups);
                std::mem::take(&mut *lookups)
            };
            if batch.is_empty() {
                break;
            }
            for t in batch {
                let _ = t.join();
            }
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_on_another_network_is_not_a_neighbour() {
        let wire = Ipv4Addr::new(172, 18, 171, 176);
        let bc = guess_broadcast(wire);
        assert!(on_network(wire, bc, Ipv4Addr::new(172, 18, 171, 178)));
        // the wifi the phone is also on
        assert!(!on_network(wire, bc, Ipv4Addr::new(192, 168, 50, 158)));
        // link-local is one /16
        let ll = Ipv4Addr::new(169, 254, 12, 7);
        assert!(on_network(
            ll,
            guess_broadcast(ll),
            Ipv4Addr::new(169, 254, 200, 9)
        ));
        assert!(!on_network(
            ll,
            guess_broadcast(ll),
            Ipv4Addr::new(169, 253, 200, 9)
        ));
        // a host that says its broadcast address is taken at its word
        let wide = Ipv4Addr::new(10, 0, 255, 255);
        assert!(on_network(
            Ipv4Addr::new(10, 0, 1, 2),
            wide,
            Ipv4Addr::new(10, 0, 9, 9)
        ));
    }

    #[test]
    fn broadcast_is_guessed_from_the_address() {
        assert_eq!(
            guess_broadcast(Ipv4Addr::new(192, 168, 50, 80)),
            Ipv4Addr::new(192, 168, 50, 255)
        );
        assert_eq!(
            guess_broadcast(Ipv4Addr::new(169, 254, 12, 7)),
            Ipv4Addr::new(169, 254, 255, 255)
        );
    }

    #[test]
    fn the_local_address_is_found_without_sending() {
        assert_eq!(
            local_address_to(Ipv4Addr::LOCALHOST).unwrap(),
            Ipv4Addr::LOCALHOST
        );
    }

    #[test]
    fn the_host_is_told_of_the_socket_that_finds_the_address() {
        let told = Arc::new(AtomicU64::new(0));
        let count = told.clone();
        let udp: Udp = Arc::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(
            address_to(Ipv4Addr::LOCALHOST, port::ANNOUNCE, Some(&udp)).unwrap(),
            Ipv4Addr::LOCALHOST
        );
        assert_eq!(told.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_link_has_no_hooks_by_default() {
        let cfg = Config::new("prodjlink");
        assert!(cfg.udp.is_none() && cfg.tcp.is_none());
    }

    #[test]
    fn the_same_address_stays() {
        let held = Ipv4Addr::new(192, 168, 50, 80);
        let mut route = Route::new(held);
        let t = Instant::now();
        for s in 0..10 {
            assert_eq!(route.check(Some(held), t + ROUTE_CHECK * s), None);
        }
    }

    #[test]
    fn another_address_moves_at_once() {
        let mut route = Route::new(Ipv4Addr::new(192, 168, 50, 80));
        let to = Ipv4Addr::new(10, 0, 0, 7);
        assert_eq!(route.check(Some(to), Instant::now()), Some(Moved::To(to)));
    }

    #[test]
    fn no_address_moves_only_once_it_has_lasted() {
        let held = Ipv4Addr::new(192, 168, 50, 80);
        let mut route = Route::new(held);
        let t = Instant::now();
        assert_eq!(route.check(None, t), None);
        assert_eq!(route.check(None, t + ROUTE_CHECK), None);
        assert_eq!(route.check(None, t + ROUTE_LOST), Some(Moved::Lost));
    }

    #[test]
    fn an_address_that_comes_back_starts_the_wait_again() {
        let held = Ipv4Addr::new(192, 168, 50, 80);
        let mut route = Route::new(held);
        let t = Instant::now();
        assert_eq!(route.check(None, t), None);
        assert_eq!(route.check(Some(held), t + ROUTE_CHECK), None);
        assert_eq!(route.check(None, t + ROUTE_LOST), None);
        assert_eq!(route.check(None, t + ROUTE_LOST + ROUTE_CHECK), None);
        assert_eq!(route.check(None, t + ROUTE_LOST * 2), Some(Moved::Lost));
    }

    #[test]
    fn a_failure_is_said_once_per_reason() {
        let mut said = Once::default();
        assert!(said.new_to_say("no IPv4 route to the player"));
        assert!(!said.new_to_say("no IPv4 route to the player"));
        assert!(said.new_to_say("network is unreachable"));
        assert!(!said.new_to_say("network is unreachable"));
        assert!(said.new_to_say("no IPv4 route to the player"));
    }

    #[test]
    fn a_link_is_not_asked_to_write_by_default() {
        assert!(!Config::new("prodjlink").write);
    }

    #[test]
    fn a_link_serves_nothing_and_broadcasts_by_default() {
        let cfg = Config::new("prodjlink");
        assert!(cfg.serving.is_none());
        assert!(cfg.targets.is_empty());
    }

    #[test]
    fn directed_mode_unicasts_to_each_deck_address() {
        let bc = Ipv4Addr::new(192, 168, 50, 255);
        let targets = [
            Ipv4Addr::new(192, 168, 50, 1),
            Ipv4Addr::new(192, 168, 50, 2),
        ];
        assert_eq!(
            destinations(bc, &targets),
            vec![bc, targets[0], targets[1]]
        );
        assert_eq!(destinations(bc, &[]), vec![bc]);
    }

    #[test]
    fn a_refused_announce_is_said_once_with_its_errno() {
        let to = Ipv4Addr::new(192, 168, 1, 255);
        let unreachable = errno_of("EHOSTUNREACH");
        let mut a = Announce::default();
        assert_eq!(a.lines(to), ["  announcing to 192.168.1.255"]);
        let said = a.took(Err(io::Error::from_raw_os_error(unreachable)), to).unwrap();
        assert_eq!(
            said,
            format!(
                "the system refused the announce to 192.168.1.255: EHOSTUNREACH (errno {unreachable}); no player hears this device"
            )
        );
        assert_eq!(a.took(Err(io::Error::from_raw_os_error(unreachable)), to), None);
        assert_eq!(
            a.lines(to),
            [
                "  announcing to 192.168.1.255".to_string(),
                format!("  REFUSED: EHOSTUNREACH (errno {unreachable})")
            ]
        );
        let down = errno_of("ENETDOWN");
        assert!(a
            .took(Err(io::Error::from_raw_os_error(down)), to)
            .unwrap()
            .contains(&format!("ENETDOWN (errno {down})")));
        assert_eq!(
            a.took(Ok(54), to).as_deref(),
            Some("the announce to 192.168.1.255 is going out again")
        );
        assert_eq!(a.took(Ok(54), to), None);
        assert_eq!(a, Announce::Going { packets: 2 });
        assert_eq!(a.lines(to), ["  announcing to 192.168.1.255", "  going out"]);
    }

    #[test]
    fn a_send_the_system_holds_is_said_after_two_seconds() {
        let sending = Sending::new();
        let now = Instant::now();
        assert_eq!(sending.held(now + Duration::from_secs(9)), None);
        let during = sending.send(|| {
            (
                sending.held(Instant::now()),
                sending.held(Instant::now() + Duration::from_millis(1900)),
                sending.held(Instant::now() + Duration::from_secs(31)),
            )
        });
        assert_eq!(during, (None, None, Some(31)));
        assert_eq!(sending.held(Instant::now() + Duration::from_secs(31)), None);
        assert_eq!(
            Announce::Held { seconds: 31 }.lines(Ipv4Addr::new(10, 0, 0, 255)),
            ["  announcing to 10.0.0.255", "  HELD by the system for 31 s"]
        );
    }

    #[test]
    fn a_send_that_would_block_is_not_a_refusal() {
        let to = Ipv4Addr::new(192, 168, 1, 255);
        let mut a = Announce::Going { packets: 7 };
        assert_eq!(a.took(Err(io::ErrorKind::WouldBlock.into()), to), None);
        assert_eq!(a, Announce::Going { packets: 7 });
    }

    #[test]
    fn an_errno_without_a_name_keeps_its_number_and_words() {
        let r = Refusal::of(&io::Error::from_raw_os_error(2));
        assert_eq!(r.errno, Some(2));
        assert_eq!(r.to_string(), "errno 2: No such file or directory");
        let r = Refusal::of(&io::Error::other("no socket"));
        assert_eq!(r.to_string(), "no socket");
    }

    fn errno_of(name: &str) -> i32 {
        ERRNO_NAMES.iter().find(|(_, n)| *n == name).unwrap().0
    }

    fn joined_at_once(ports: &[u16], broadcast: Ipv4Addr) -> Config {
        let mut cfg = Config::new("test");
        cfg.ports = Ports { announce: ports[0], beat: ports[1], status: ports[2] };
        cfg.local = Some(Ipv4Addr::LOCALHOST);
        cfg.broadcast = Some(broadcast);
        cfg
    }

    fn wait_for(link: &Link, want: impl Fn(&Announce) -> bool) -> Announce {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let a = link.announce();
            if want(&a) || Instant::now() > until {
                return a;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_link_says_its_announce_is_going_out() {
        let ports = free_ports(3);
        let link = Link::spawn_with(joined_at_once(&ports, Ipv4Addr::LOCALHOST)).unwrap();
        let a = wait_for(&link, |a| matches!(a, Announce::Going { .. }));
        assert!(matches!(a, Announce::Going { .. }), "{a:?}");
        assert_eq!(link.report()[2..4], ["  announcing to 127.0.0.1", "  going out"]);
    }

    #[test]
    fn a_link_says_the_send_the_system_refused() {
        let ports = free_ports(3);
        let said = Arc::new(Mutex::new(Vec::<String>::new()));
        let mut cfg = joined_at_once(&ports, Ipv4Addr::BROADCAST);
        // ! A socket with SO_BROADCAST off is refused a broadcast: EHOSTUNREACH on a Mac, EACCES on Linux.
        cfg.udp = Some(Arc::new(|s: &UdpSocket| {
            let _ = s.set_broadcast(false);
        }));
        let to = said.clone();
        cfg.trace = Some(Arc::new(move |line: &str| lock(&to).push(line.to_string())));
        let link = Link::spawn_with(cfg).unwrap();
        let a = wait_for(&link, |a| matches!(a, Announce::Refused(_)));
        let Announce::Refused(refusal) = a else { panic!("{a:?}") };
        let errno = refusal.errno.unwrap();
        let name = errno_name(errno).unwrap();
        assert!(["EHOSTUNREACH", "EACCES", "ENETUNREACH"].contains(&name), "{refusal}");
        assert_eq!(
            link.report()[2..4],
            ["  announcing to 255.255.255.255".to_string(), format!("  REFUSED: {name} (errno {errno})")]
        );
        std::thread::sleep(Duration::from_millis(400));
        let refused = lock(&said).iter().filter(|l| l.contains("refused the announce")).count();
        assert_eq!(refused, 1, "{:?}", lock(&said));
    }

    #[test]
    fn write_errors_say_why() {
        assert_eq!(
            WriteError::Disabled.to_string(),
            "the link was not asked to write"
        );
        assert_eq!(
            WriteError::NoNumber.to_string(),
            "no number on the link yet"
        );
        assert_eq!(
            WriteError::Unheard(4).to_string(),
            "player 4 has not been heard"
        );
        assert_eq!(
            WriteError::NoBroadcast.to_string(),
            "this network has no broadcast address"
        );
    }

    /// `n` free UDP ports, held open until they are all known.
    fn free_ports(n: usize) -> Vec<u16> {
        let sockets: Vec<UdpSocket> = (0..n)
            .map(|_| UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap())
            .collect();
        sockets
            .iter()
            .map(|s| s.local_addr().unwrap().port())
            .collect()
    }

    #[test]
    fn two_sockets_hold_one_port() {
        let port = free_ports(1)[0];
        let a = listen(port, None).unwrap();
        let b = listen(port, None).unwrap();
        drop((a, b));
    }

    #[test]
    fn the_udp_hook_sees_every_listening_socket() {
        let ports = free_ports(3);
        let told = Arc::new(Mutex::new(Vec::new()));
        let seen = told.clone();
        let mut cfg = Config::new("prodjlink");
        cfg.passive = true;
        cfg.ports = Ports {
            announce: ports[0],
            beat: ports[1],
            status: ports[2],
        };
        cfg.udp = Some(Arc::new(move |_| {
            seen.lock().unwrap().push(());
        }));
        let link = Link::spawn_with(cfg).unwrap();
        drop(link);
        assert_eq!(told.lock().unwrap().len(), 3);
    }

    #[test]
    fn a_link_starts_again_on_its_ports_at_once() {
        let ports = free_ports(3);
        let p = Ports {
            announce: ports[0],
            beat: ports[1],
            status: ports[2],
        };
        let cfg = || Config {
            passive: true,
            ports: p,
            ..Config::new("prodjlink")
        };
        let link = Link::spawn_with(cfg()).unwrap();
        drop(link);
        // The ports are free at once: a plain bind, no reuse, succeeds.
        for port in [p.announce, p.beat, p.status] {
            UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).unwrap();
        }
        // And the link starts again on them.
        let link = Link::spawn_with(cfg()).unwrap();
        drop(link);
    }

    #[test]
    fn a_passive_link_claims_no_number_until_told() {
        let ports = free_ports(3);
        let mut cfg = Config::new("prodjlink");
        cfg.passive = true;
        cfg.ports = Ports {
            announce: ports[0],
            beat: ports[1],
            status: ports[2],
        };
        let link = Link::spawn_with(cfg).unwrap();
        assert!(link.passive());
        assert_eq!(link.joined().number, None);
        link.take_number();
        assert!(!link.passive());
        link.give_up_number();
        assert!(link.passive());
        drop(link);
    }

    #[test]
    fn a_live_link_reports_packets_heard() {
        let ports = free_ports(3);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let seen = heard.clone();
        let mut cfg = Config::new("prodjlink");
        cfg.passive = true;
        cfg.ports = Ports {
            announce: ports[0],
            beat: ports[1],
            status: ports[2],
        };
        cfg.packet = Some(Arc::new(move |port, from, bytes| {
            seen.lock().unwrap().push((port, from, bytes.to_vec()));
        }));
        let link = Link::spawn_with(cfg).unwrap();
        let mut beat = vec![0u8; 0x60];
        beat[..10].copy_from_slice(MAGIC);
        beat[10] = crate::packet_type::BEAT;
        beat[0x0b..0x13].copy_from_slice(b"CDJ-3000");
        beat[0x21] = 1;
        beat[0x54..0x58].copy_from_slice(&0x0010_0000u32.to_be_bytes());
        beat[0x5a..0x5c].copy_from_slice(&12800u16.to_be_bytes());
        beat[0x5c] = 1;
        let send = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        send.send_to(&beat, (Ipv4Addr::LOCALHOST, ports[1])).unwrap();
        // The beat thread reads it within its poll.
        std::thread::sleep(Duration::from_millis(300));
        let heard = lock(&heard);
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].0, ports[1]);
        assert_eq!(heard[0].2, beat);
        assert_eq!(link.snapshot().decks.len(), 1);
        assert_eq!(link.snapshot().decks[0].player, 1);
        drop(link);
    }

    #[test]
    fn an_offline_link_feeds_packets_and_builds_the_snapshot() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let seen = heard.clone();
        let mut cfg = Config::new("prodjlink");
        cfg.offline = true;
        cfg.packet = Some(Arc::new(move |port, from, bytes| {
            seen.lock().unwrap().push((port, from, bytes.to_vec()));
        }));
        let link = Link::spawn_with(cfg).unwrap();
        let from = SocketAddr::from(([192, 168, 50, 10], 50000));
        // A keep-alive: device 1 is a player.
        let mut ka = vec![0u8; 54];
        ka[..10].copy_from_slice(MAGIC);
        ka[10] = crate::packet_type::KEEP_ALIVE;
        ka[0x0c..0x14].copy_from_slice(b"CDJ-3000");
        ka[0x24] = 1;
        ka[0x34] = 1;
        link.feed(50000, from, &ka);
        assert_eq!(link.snapshot().devices.len(), 1);
        assert_eq!(link.snapshot().devices[0].kind, Kind::Player);
        assert_eq!(link.snapshot().devices[0].number, 1);
        // A beat: deck 1 is playing at 128 BPM.
        let mut beat = vec![0u8; 0x60];
        beat[..10].copy_from_slice(MAGIC);
        beat[10] = crate::packet_type::BEAT;
        beat[0x0b..0x13].copy_from_slice(b"CDJ-3000");
        beat[0x21] = 1;
        beat[0x54..0x58].copy_from_slice(&0x0010_0000u32.to_be_bytes());
        beat[0x5a..0x5c].copy_from_slice(&12800u16.to_be_bytes());
        beat[0x5c] = 1;
        link.feed(50001, from, &beat);
        let snap = link.snapshot();
        assert_eq!(snap.decks.len(), 1);
        assert!(snap.decks[0].playing);
        assert_eq!(snap.decks[0].bpm, 128.0);
        // The hook saw both datagrams.
        let heard = lock(&heard);
        assert_eq!(heard.len(), 2);
        assert_eq!(heard[0].0, 50000);
        assert_eq!(heard[1].0, 50001);
        drop(link);
    }
}
