//! The live client: sockets and threads around the pure parts. It joins the
//! link as a virtual player the way L1NK does (`watch -link`, `cdj` mode),
//! hears the three ports, and looks tracks up in the background.
//!
//! By default it only announces itself, answers what players ask a device,
//! and reads. With [`Config::write`] it can also send the write commands —
//! load, fader start, on air, sync and tempo master — through the methods on
//! [`Link`]; a link that was not asked to write cannot send any of them.

use crate::announce::{self, Clash, Heard, Identity, Stopped, DEVICE_TIMEOUT, KEEP_ALIVE};
use crate::resolve::Resolver;
use crate::store::{parse_beat, parse_status, Key, Snapshot, Store};
use crate::{fader, load, onair, parse_keep_alive, parse_position, port, sync, Kind, MAGIC};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where a [`Config`] sends word of what happens.
pub type Trace = Arc<dyn Fn(&str) + Send + Sync>;
type Run = fn(Arc<Shared>, UdpSocket);
type Announcer = fn(Arc<Shared>, Identity, Ipv4Addr, u64);

const POLL: Duration = Duration::from_millis(100);
const NUMBERS_TAKEN_WAIT: Duration = Duration::from_secs(10);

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
    /// Told what happens: numbers claimed, tracks resolved, failures.
    pub trace: Option<Trace>,
    /// Whether this link may send the write commands (load, fader start, on
    /// air, sync, tempo master). Default false: a link that was not asked to
    /// write cannot send any of them.
    pub write: bool,
}

impl Config {
    pub fn new(name: &str) -> Config {
        Config {
            name: name.to_string(),
            local: None,
            broadcast: None,
            numbers: announce::NUMBERS.to_vec(),
            trace: None,
            write: false,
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

struct Shared {
    cfg: Config,
    /// Bumped whenever the number is given up, so its announcer stops.
    generation: AtomicU64,
    identity: Mutex<Option<Identity>>,
    joined: Mutex<Joined>,
    resolver: Arc<Resolver>,
    seen: Mutex<BTreeMap<[u8; 6], Instant>>,
    /// The announce port, to send from as rekordbox does.
    announce: UdpSocket,
    send: UdpSocket,
    /// The beat port, to send the write commands that go on 50001.
    beat: UdpSocket,
    stop: AtomicBool,
    store: Mutex<Store>,
    trace: Trace,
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
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    s.connect((peer, port::ANNOUNCE))?;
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

fn listen(port: u16) -> io::Result<UdpSocket> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
    s.set_broadcast(true)?;
    s.set_read_timeout(Some(POLL))?;
    Ok(s)
}

impl Shared {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn send_to(&self, packet: &[u8], to: Ipv4Addr, port: u16) {
        let _ = self.send.send_to(packet, SocketAddrV4::new(to, port));
    }

    /// A write command to the beat port (50001).
    fn send_beat_to(&self, packet: &[u8], to: Ipv4Addr) {
        let _ = self.beat.send_to(packet, SocketAddrV4::new(to, port::BEAT));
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
        for (key, addr) in wanted {
            let shared = self.clone();
            let spawned = std::thread::Builder::new()
                .name("prodjlink-resolve".into())
                .spawn(move || {
                    let found = shared.resolver.resolve(key, addr);
                    if let Err(e) = &found {
                        (shared.trace)(&format!("{key}: {e}"));
                    }
                    let shown = found.is_ok();
                    let wanted = {
                        let mut store = lock(&shared.store);
                        store.resolved(key, found.ok(), Instant::now());
                        store.take_wanted()
                    };
                    shared.look_up(wanted);
                    if !shown {
                        return;
                    }
                    match shared.resolver.detail(key, addr) {
                        Ok((detail, rate)) => lock(&shared.store).detailed(key, detail, rate),
                        Err(e) => (shared.trace)(&format!("detail of {key}: {e}")),
                    }
                });
            if spawned.is_err() {
                lock(&self.store).resolved(key, None, Instant::now());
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
            self.with_store(|s, now| s.device(ka.number, from, &ka.name, now));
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
            if self.shared.stopped() {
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
            let Some(from) = v4(from).filter(|f| *f != self.addr) else {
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
        };
        self.shared
            .send_to(&id.number_claim(count), self.broadcast, port::ANNOUNCE);
        Ok(())
    }
}

/// Wait on the announce port for a player or mixer: its address.
fn hear_player(shared: &Arc<Shared>, socket: &UdpSocket) -> Option<Ipv4Addr> {
    let mut buf = [0u8; 2048];
    while !shared.stopped() {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => continue,
            Err(_) => return None,
        };
        let Some(from) = v4(from) else { continue };
        if let Some((_, k)) = shared.observe(&buf[..n], from) {
            if k != Kind::Computer {
                return Some(from);
            }
        }
    }
    None
}

/// The announce port: find the network, claim a number, then watch who else
/// is here, greet new players and move if the number is contested.
fn discover(shared: Arc<Shared>, socket: UdpSocket) {
    (shared.trace)("waiting for a player");
    let Some(player) = hear_player(&shared, &socket) else {
        return;
    };
    let addr = match shared
        .cfg
        .local
        .map(Ok)
        .unwrap_or_else(|| local_address_to(player))
    {
        Ok(a) => a,
        Err(e) => {
            (shared.trace)(&format!(
                "heard {player} but have no address to join from: {e}"
            ));
            return;
        }
    };
    let broadcast = shared
        .cfg
        .broadcast
        .unwrap_or_else(|| guess_broadcast(addr));
    *lock(&shared.joined) = Joined {
        address: Some(addr),
        broadcast: Some(broadcast),
        number: None,
    };
    (shared.trace)(&format!("found a player at {player}; joining from {addr}"));
    let mut announcers: Vec<JoinHandle<()>> = Vec::new();
    while !shared.stopped() {
        let mut picking = Picking {
            addr,
            broadcast,
            shared: &shared,
            socket: &socket,
        };
        let number = match announce::pick(&mut picking, &shared.cfg.numbers, addr) {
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
        };
        *lock(&shared.identity) = Some(id.clone());
        lock(&shared.joined).number = Some(number);
        shared.with_store(|s, now| s.device(number, addr, "L1NK", now));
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
        watch(&shared, &socket, &id);
        // The number is given up: by a clash, or because the link is closing.
        shared.generation.fetch_add(1, Ordering::Relaxed);
        *lock(&shared.identity) = None;
        lock(&shared.joined).number = None;
        if !shared.stopped() {
            (shared.trace)("moving to another device number");
        }
    }
    for h in announcers {
        let _ = h.join();
    }
}

/// Hear the announce port until our number is contested or the link stops.
fn watch(shared: &Arc<Shared>, socket: &UdpSocket, id: &Identity) {
    let mut clash = Clash::new(id.addr, id.number);
    // L1NK starts watching once its first keep-alive is out and settled.
    let armed = Instant::now() + Duration::from_millis(1200) + KEEP_ALIVE;
    let mut greeted = BTreeSet::new();
    let mut buf = [0u8; 2048];
    while !shared.stopped() {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(got) => got,
            Err(e) if quiet(&e) => continue,
            Err(_) => return,
        };
        let Some(from) = v4(from).filter(|f| *f != id.addr) else {
            continue;
        };
        let Some((number, k)) = shared.observe(&buf[..n], from) else {
            continue;
        };
        let now = Instant::now();
        if now >= armed && clash.moves(number, from, now) {
            (shared.trace)(&format!("device number {number} is also used by {from}"));
            return;
        }
        if k == Kind::Player && !id.rekordbox() && greeted.insert(from) {
            shared.send_to(&id.name_packet(), from, port::STATUS);
            shared.send_to(&id.hello(), from, port::STATUS);
        }
    }
}

/// Claim the number, then say we are here in our turn of every interval.
/// On 17 and 18 the claim is a CDJ's; on 41 and up it is rekordbox's, sent
/// from the announce port, except that only our own number is claimed where
/// rekordbox (and L1NK) claim all six of the pool.
fn keep_alive(shared: Arc<Shared>, id: Identity, broadcast: Ipv4Addr, generation: u64) {
    let ms = Duration::from_millis;
    let out = if id.rekordbox() {
        &shared.announce
    } else {
        &shared.send
    };
    let send = |packet: &[u8]| {
        let _ = out.send_to(packet, SocketAddrV4::new(broadcast, port::ANNOUNCE));
    };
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
            shared.send_to(&id.rb_link_state(), to, port::STATUS);
        }
    }
}

/// Our own status, to the status port ten times a second.
fn status(shared: Arc<Shared>, id: Identity, broadcast: Ipv4Addr, generation: u64) {
    let packet = id.status();
    loop {
        shared.send_to(&packet, broadcast, port::STATUS);
        if !shared.sleep(generation, announce::STATUS_INTERVAL) {
            return;
        }
    }
}

/// The beat port: beats, and the CDJ-3000's precise position.
fn beats(shared: Arc<Shared>, socket: UdpSocket) {
    let mut buf = [0u8; 2048];
    while !shared.stopped() {
        let n = match socket.recv_from(&mut buf) {
            Ok((n, _)) => n,
            Err(e) if quiet(&e) => continue,
            Err(_) => return,
        };
        if let Some(b) = parse_beat(&buf[..n]) {
            shared.with_store(|s, now| s.beat(&b, now));
        } else if let Some(p) = parse_position(&buf[..n]) {
            lock(&shared.store).precise(p.device, p.position_ms, Instant::now());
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
                shared.send_to(&reply, from, port::STATUS);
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
        let announce = listen(port::ANNOUNCE)?;
        let beat = listen(port::BEAT)?;
        let status = listen(port::STATUS)?;
        let trace: Trace = cfg.trace.clone().unwrap_or_else(|| Arc::new(|_| {}));
        let shared = Arc::new(Shared {
            cfg,
            generation: AtomicU64::new(0),
            identity: Mutex::new(None),
            joined: Mutex::new(Joined::default()),
            resolver: Arc::new(Resolver::new(trace.clone())),
            seen: Mutex::new(BTreeMap::new()),
            announce: announce.try_clone()?,
            send: status.try_clone()?,
            beat: beat.try_clone()?,
            stop: AtomicBool::new(false),
            store: Mutex::new(Store::default()),
            trace,
        });
        let runs: [(&str, Run, UdpSocket); 3] = [
            ("prodjlink-announce", discover, announce),
            ("prodjlink-beat", beats, beat),
            ("prodjlink-status", statuses, status),
        ];
        let mut threads = Vec::new();
        for (name, run, socket) in runs {
            let shared = shared.clone();
            threads.push(
                std::thread::Builder::new()
                    .name(name.into())
                    .spawn(move || run(shared, socket))?,
            );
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
        self.shared.send_to(&packet, to, port::STATUS);
        self.shared.send_to(&packet, to, port::STATUS);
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
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_link_is_not_asked_to_write_by_default() {
        assert!(!Config::new("prodjlink").write);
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
}
