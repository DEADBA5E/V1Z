//! Joining the link as a virtual player: the packets that claim a device
//! number and keep it alive, and the replies to what players ask a device.
//! A port of L1NK's `announce.go`, `number.go` and `turn.go` as it joins in
//! `cdj` mode with no library. Everything here is pure; `link` owns sockets.
//!
//! Nothing here controls a deck: the packets say "I am here" and answer
//! "who are you" and "what media have you" (none).

use crate::MAGIC;
use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

/// The device type of a computer on the link.
pub const COMPUTER_TYPE: u8 = 4;
/// How often a device says it is still here.
pub const KEEP_ALIVE: Duration = Duration::from_millis(1500);
/// How often a device sends its own status to the status port.
pub const STATUS_INTERVAL: Duration = Duration::from_millis(100);
/// A device not heard for this long has left.
pub const DEVICE_TIMEOUT: Duration = Duration::from_secs(10);
/// The device numbers a watcher picks from, first free first.
///
/// 7…15 come first: no product claims them (players are 1…6, rekordbox on
/// a computer 17 and up, mixers 33 and up, rekordbox on a phone 41 and up),
/// and CDJ-3000s and rekordbox answer a device there as they do any other,
/// so a listener takes nothing a real device will want. 41…44 and then 17
/// and 18 follow for a link with nine listeners already: those are
/// rekordbox's seats (a CDJ-3000 lists 17 and 18 as LINK sources and never
/// shows 19 or 20), and are best left to what serves tracks. A device on 41
/// and up joins the way rekordbox does. Never a player's number or a
/// mixer's.
pub const NUMBERS: [u8; 15] = [
    7, 8, 9, 10, 11, 12, 13, 14, 15, 0x29, 0x2a, 0x2b, 0x2c, 0x11, 0x12,
];
/// The first of rekordbox's numbers.
pub const FIRST_REKORDBOX: u8 = 0x29;
/// The numbers a serving source claims, in the order it tries them: 17 and
/// 18 are a wired rekordbox's seats (a CDJ-3000 lists them as LINK sources),
/// 41 to 44 a wireless one's.
pub const SOURCE_NUMBERS: [u8; 6] = [0x11, 0x12, 0x29, 0x2a, 0x2b, 0x2c];
/// The name every packet of this host carries where a deck carries its
/// model ("CDJ-3000"). It was rekordbox's, as L1NK sends; a host says its
/// own with [`set_model`].
const DEVICE_NAME: &[u8] = b"rekordbox";
static MODEL: std::sync::OnceLock<[u8; 20]> = std::sync::OnceLock::new();

/// Name this host on the link, in place of "rekordbox": up to 19 bytes of
/// ASCII, set once, before the link is made.
pub fn set_model(name: &str) {
    let mut b = [0u8; 20];
    let ascii: Vec<u8> = name.bytes().filter(u8::is_ascii_graphic).take(19).collect();
    b[..ascii.len()].copy_from_slice(&ascii);
    let _ = MODEL.set(b);
}

fn model() -> [u8; 20] {
    *MODEL.get_or_init(|| {
        let mut b = [0u8; 20];
        b[..DEVICE_NAME.len()].copy_from_slice(DEVICE_NAME);
        b
    })
}
const REKORDBOX_SLOT: u8 = 4;
const CLAIM_INTERVAL: Duration = Duration::from_millis(300);
const CLAIMS: u8 = 4;
const CLASH_WAIT: Duration = Duration::from_millis(4500);
const TURN_INTERVAL: Duration = Duration::from_millis(250);

pub mod kind {
    pub const CLAIM: u8 = 0x00;
    pub const NUMBER: u8 = 0x02;
    pub const MEDIA_QUERY: u8 = 0x05;
    pub const KEEP_ALIVE: u8 = 0x06;
    pub const MEDIA_REPLY: u8 = 0x06;
    pub const GOODBYE: u8 = 0x08;
    pub const NAME_QUERY: u8 = 0x10;
    pub const NAME: u8 = 0x11;
    pub const SETTINGS_QUERY: u8 = 0x30;
    pub const SETTINGS: u8 = 0x31;
    pub const HELLO: u8 = 0x16;
    pub const STATUS: u8 = 0x29;
    pub const LINK_QUERY: u8 = 0x46;
    pub const LINK_INFO: u8 = 0x47;
}

/// What a serving link says is in its collection: the name a deck's SOURCE
/// screen shows, and how many tracks and playlists it holds. `None` for a
/// link that is reading, not serving, which answers "no tracks".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Serving {
    pub name: String,
    pub tracks: u16,
    pub playlists: u32,
}

/// Who we are on the link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub addr: Ipv4Addr,
    pub mac: [u8; 6],
    pub name: String,
    pub number: u8,
    /// The collection this link serves, when it serves one.
    pub serving: Option<Serving>,
}

/// The locally administered MAC L1NK makes from an IPv4 address where the
/// system won't tell the real one (Android).
pub fn mac_from(addr: Ipv4Addr) -> [u8; 6] {
    let ip = addr.octets();
    [0x02, 0x00, ip[0], ip[1], ip[2], ip[3]]
}

fn header(kind: u8, subtype: bool) -> Vec<u8> {
    let mut b = MAGIC.to_vec();
    b.push(kind);
    if subtype {
        b.push(0);
    }
    b.extend(model());
    b
}

fn utf16be(s: &str, size: usize) -> Vec<u8> {
    let mut b = vec![0u8; size];
    for (i, u) in s.encode_utf16().enumerate() {
        if 2 * i + 1 >= size {
            break;
        }
        b[2 * i..2 * i + 2].copy_from_slice(&u.to_be_bytes());
    }
    b
}

impl Identity {
    /// First stage of joining: "a device is coming", sent three times.
    pub fn claim(&self, n: u8) -> Vec<u8> {
        let mut b = header(kind::CLAIM, true);
        b.extend([1, 3, 0, 44, n, COMPUTER_TYPE]);
        b.extend(self.mac);
        b
    }

    /// Second stage: "I want this number".
    pub fn number_claim(&self, n: u8) -> Vec<u8> {
        let mut b = header(kind::NUMBER, true);
        b.extend([1, 3, 0, 50]);
        b.extend(self.addr.octets());
        b.extend(self.mac);
        b.extend([self.number, n, COMPUTER_TYPE, 1]);
        b
    }

    pub fn keep_alive(&self, peers: u8) -> Vec<u8> {
        let mut b = header(kind::KEEP_ALIVE, true);
        b.extend([1, 3, 0, 54, self.number, 1]);
        b.extend(self.mac);
        b.extend(self.addr.octets());
        let flags = if self.rekordbox() { 0x08 } else { 0x88 };
        b.extend([peers, 1, 0, 0, COMPUTER_TYPE, flags]);
        b
    }

    /// Tells players to drop this device, which they otherwise keep for
    /// several seconds and confuse with the next one on its number.
    pub fn goodbye(&self) -> Vec<u8> {
        let mut b = header(kind::GOODBYE, true);
        b.extend([1, 3, 0, 0x20 + 4 + 5, self.number]);
        b.extend(self.addr.octets());
        b
    }

    fn media_packet(&self, kind: u8, size: usize) -> Vec<u8> {
        let mut b = header(kind, false);
        b.extend([1, 1, self.number]);
        b.extend(((size - 36) as u16).to_be_bytes());
        b.resize(size, 0);
        b
    }

    /// "What media have you": a serving link answers its collection's name
    /// and counts, a reading link a rekordbox collection with no tracks.
    pub fn media_reply(&self) -> Vec<u8> {
        let (name, tracks, playlists) = match &self.serving {
            Some(s) => (s.name.clone(), s.tracks, s.playlists),
            None => ("rekordbox".to_string(), 0, 0),
        };
        self.media_reply_named(&name, tracks, playlists)
    }

    /// The same reply, advertising `tracks` and `playlists` as a served
    /// collection has them.
    pub fn media_reply_with(&self, tracks: u16, playlists: u32) -> Vec<u8> {
        self.media_reply_named("rekordbox", tracks, playlists)
    }

    fn media_reply_named(&self, name: &str, tracks: u16, playlists: u32) -> Vec<u8> {
        let mut b = self.media_packet(kind::MEDIA_REPLY, 192);
        b[36..40].copy_from_slice(&(self.number as u32).to_be_bytes());
        b[40..44].copy_from_slice(&(REKORDBOX_SLOT as u32).to_be_bytes());
        b[44..108].copy_from_slice(&utf16be(name, 64));
        b[166..168].copy_from_slice(&tracks.to_be_bytes());
        b[172..176].copy_from_slice(&playlists.to_be_bytes());
        b[170] = 1;
        b[171] = 1;
        b
    }

    pub fn link_info(&self) -> Vec<u8> {
        let mut b = self.media_packet(kind::LINK_INFO, 72);
        let body = [
            self.number,
            REKORDBOX_SLOT,
            0,
            0,
            0x12,
            0x34,
            0x56,
            0x78,
            0,
            0,
            0,
            1,
            1,
            1,
            1,
            1,
            1,
            1,
            1,
            1,
            1,
        ];
        b[36..36 + body.len()].copy_from_slice(&body);
        b
    }

    /// The link info, with the waveform color a player draws (4 three-band,
    /// 1 blue, 3 RGB; 0 leaves the default).
    pub fn link_info_with(&self, waveform: u8) -> Vec<u8> {
        let mut b = self.link_info();
        if waveform != 0 {
            b[50] = waveform;
        }
        b
    }

    pub fn name_packet(&self) -> Vec<u8> {
        let mut b = self.media_packet(kind::NAME, 296);
        b[36..40].copy_from_slice(&[self.number, 1, 0, 0]);
        b[40..].copy_from_slice(&utf16be(&self.name, 256));
        b
    }

    /// Our own status, sent to the status port ten times a second.
    pub fn status(&self) -> Vec<u8> {
        let mut b = self.media_packet(kind::STATUS, 56);
        let body = [
            self.number,
            0,
            0,
            0xc0,
            0,
            0x10,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0x10,
            0,
            0,
            0,
            9,
            0xff,
            0,
        ];
        b[36..].copy_from_slice(&body);
        b
    }

    pub fn hello(&self) -> Vec<u8> {
        let mut b = self.media_packet(kind::HELLO, 48);
        b[34] = 0;
        b[35] = 0;
        b
    }

    /// Whether this number joins the way rekordbox does (41…44).
    pub fn rekordbox(&self) -> bool {
        self.number >= FIRST_REKORDBOX
    }

    /// A status-port packet as rekordbox frames it: no length, and what
    /// follows the header is the packet's own.
    fn rb_packet(&self, kind: u8, rest: &[u8], size: usize) -> Vec<u8> {
        let mut b = header(kind, false);
        b.push(1);
        b.extend(rest);
        b.resize(size, 0);
        b
    }

    /// rekordbox's "what media have you": a serving link answers its
    /// collection's name and counts, a reading link none, on the slot asked
    /// about.
    pub fn rb_media_reply(&self, slot: u8) -> Vec<u8> {
        let mut b = self.rb_packet(kind::MEDIA_REPLY, &[1, self.number, 0, 0x9c], 192);
        b[0x27] = self.number;
        b[0x2b] = slot;
        let (name, tracks, playlists) = match &self.serving {
            Some(s) => (s.name.clone(), s.tracks, s.playlists),
            None => (self.name.clone(), 0, 0),
        };
        b[0x2c..0x6c].copy_from_slice(&utf16be(&name, 0x40));
        b[0xa6..0xa8].copy_from_slice(&tracks.to_be_bytes());
        b[0xac..0xb0].copy_from_slice(&playlists.to_be_bytes());
        b[0xaa] = 1;
        b[0xab] = 1;
        b
    }

    pub fn rb_host_info(&self) -> Vec<u8> {
        let n = self.number;
        let mut b = self.rb_packet(kind::NAME, &[1, n, 1, 4, n, 1, 0, 0], 296);
        b[0x28..].copy_from_slice(&utf16be(&self.name, 296 - 0x28));
        b
    }

    pub fn rb_settings(&self) -> Vec<u8> {
        self.rb_packet(kind::SETTINGS, &[3, self.number, 0, 8, 6], 44)
    }

    pub fn rb_sync_info(&self) -> Vec<u8> {
        let n = self.number;
        let mut rest = vec![
            1, n, 0, 0x24, n, 4, 0, 0, 0x12, 0x34, 0x56, 0x78, 0, 0, 0, 1,
        ];
        rest.extend([1u8; 9]);
        self.rb_packet(kind::LINK_INFO, &rest, 72)
    }

    /// Sent twice, a second and then two more after a player asks rekordbox
    /// its name or settings.
    pub fn rb_link_state(&self) -> Vec<u8> {
        self.rb_packet(kind::HELLO, &[1, self.number], 48)
    }

    fn rb_replies(&self, packet: &[u8]) -> Vec<Vec<u8>> {
        match packet[10] {
            kind::MEDIA_QUERY => {
                if let Some(q) = parse_media_query(packet) {
                    if q.target == self.number && (q.slot == 0 || q.slot == REKORDBOX_SLOT) {
                        return vec![self.rb_media_reply(q.slot)];
                    }
                }
                Vec::new()
            }
            kind::NAME_QUERY => vec![self.rb_host_info()],
            kind::SETTINGS_QUERY => vec![self.rb_settings()],
            kind::LINK_QUERY => vec![self.rb_sync_info()],
            _ => Vec::new(),
        }
    }

    /// Whether a packet heard on the status port is one after which
    /// rekordbox sends its link state.
    pub fn pulses(&self, packet: &[u8]) -> bool {
        self.rekordbox()
            && packet.len() >= 36
            && &packet[..10] == MAGIC
            && matches!(packet[10], kind::NAME_QUERY | kind::SETTINGS_QUERY)
    }

    /// What to send back for a packet heard on the status port: nothing for
    /// most, an answer for the questions a player asks a device.
    pub fn replies(&self, packet: &[u8]) -> Vec<Vec<u8>> {
        if packet.len() < 36 || &packet[..10] != MAGIC {
            return Vec::new();
        }
        if self.rekordbox() {
            return self.rb_replies(packet);
        }
        match packet[10] {
            kind::MEDIA_QUERY => {
                if let Some(q) = parse_media_query(packet) {
                    if q.target == self.number && (q.slot == 0 || q.slot == REKORDBOX_SLOT) {
                        return vec![self.media_reply()];
                    }
                }
                Vec::new()
            }
            kind::LINK_QUERY => vec![self.link_info()],
            kind::NAME_QUERY => vec![self.name_packet(), self.hello()],
            _ => Vec::new(),
        }
    }
}

/// A media query (0x05 on 50002): "what is in `slot` of player `target`?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaQuery {
    /// The device asking.
    pub requesting_device: u8,
    /// The asking device's address.
    pub requester_ip: [u8; 4],
    /// The player asked about.
    pub target: u8,
    /// The slot asked about (0 is any).
    pub slot: u8,
}

/// The length of a media query, as a CDJ-3000 sends it.
const MEDIA_QUERY_SIZE: usize = 0x30;

/// Read a media query, as a player sends it: the asking device at 0x21, its
/// address at 0x24, the player asked at 0x2b and the slot at 0x2f.
pub fn parse_media_query(packet: &[u8]) -> Option<MediaQuery> {
    if packet.len() < MEDIA_QUERY_SIZE || &packet[..10] != MAGIC || packet[10] != kind::MEDIA_QUERY {
        return None;
    }
    Some(MediaQuery {
        requesting_device: packet[0x21],
        requester_ip: [packet[0x24], packet[0x25], packet[0x26], packet[0x27]],
        target: packet[0x2b],
        slot: packet[0x2f],
    })
}

/// Build a media query: "what is in `slot` of player `target`?", asked by
/// `player` at `requester_ip`.
pub fn build_media_query(
    name: &str,
    player: u8,
    requester_ip: [u8; 4],
    target: u8,
    slot: u8,
) -> Vec<u8> {
    let mut p = vec![0u8; MEDIA_QUERY_SIZE];
    p[..10].copy_from_slice(MAGIC);
    p[10] = kind::MEDIA_QUERY;
    let name = name.as_bytes();
    let n = name.len().min(20);
    p[0x0b..0x0b + n].copy_from_slice(&name[..n]);
    p[0x1f] = 0x01;
    p[0x21] = player;
    p[0x22..0x24].copy_from_slice(&((MEDIA_QUERY_SIZE - 0x24) as u16).to_be_bytes());
    p[0x24..0x28].copy_from_slice(&requester_ip);
    p[0x2b] = target;
    p[0x2f] = slot;
    p
}

/// The type and device number of an announce-port packet that holds or
/// claims a number.
pub fn number_in(packet: &[u8]) -> Option<(u8, u8)> {
    if packet.len() < 37 || &packet[..10] != MAGIC {
        return None;
    }
    match packet[10] {
        k @ (kind::GOODBYE | kind::KEEP_ALIVE) => Some((k, packet[36])),
        kind::NUMBER if packet.len() >= 47 => Some((kind::NUMBER, packet[46])),
        _ => None,
    }
}

/// How long to wait before the next keep-alive. Each device number sends in
/// its own part of the interval, by the clock, because a player that hears of
/// several sources at once keeps only some of them.
pub fn until_turn(unix: Duration, number: u8) -> Duration {
    // six turns to an interval: rekordbox's numbers keep the turns they
    // have always had, and a listener's number falls into one by its value
    const SOURCES: [u8; 6] = [0x11, 0x12, 0x29, 0x2a, 0x2b, 0x2c];
    let turn = SOURCES
        .iter()
        .position(|&n| n == number)
        .unwrap_or(usize::from(number) % SOURCES.len()) as u32;
    let ka = KEEP_ALIVE.as_nanos();
    let wait = (ka + (TURN_INTERVAL * turn).as_nanos() - unix.as_nanos() % ka) % ka;
    let mut wait = Duration::from_nanos(wait as u64);
    if wait < TURN_INTERVAL / 2 {
        wait += KEEP_ALIVE;
    }
    wait
}

/// Where the number picker hears the announce port. `Ok(None)` is quiet until
/// the deadline; `Err` stops the pick.
pub trait Heard {
    /// The next number-holding packet from another address: its type, number
    /// and sender.
    fn read(&mut self, deadline: Instant) -> Result<Option<(u8, u8, Ipv4Addr)>, Stopped>;
    /// Send a number claim for `number`, the `count`th of four.
    fn claim(&mut self, number: u8, count: u8) -> Result<(), Stopped>;
}

/// The link is shutting down, or the socket failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped;

/// Find the numbers in use. A device that is still claiming may claim several
/// numbers, as rekordbox does, so this waits until it keeps one alive or goes
/// quiet.
fn listen(h: &mut impl Heard, pool: &[u8]) -> Result<BTreeMap<u8, Ipv4Addr>, Stopped> {
    let settle = 2 * KEEP_ALIVE + CLAIM_INTERVAL;
    let until = Instant::now() + settle;
    let mut held = BTreeMap::new();
    let mut claiming: BTreeMap<Ipv4Addr, Instant> = BTreeMap::new();
    loop {
        let deadline = claiming.values().copied().fold(until, Instant::max);
        let Some((typ, number, from)) = h.read(deadline)? else {
            return Ok(held);
        };
        match typ {
            kind::GOODBYE if held.get(&number) == Some(&from) => {
                held.remove(&number);
            }
            kind::KEEP_ALIVE => {
                held.insert(number, from);
                claiming.remove(&from);
            }
            kind::NUMBER if pool.contains(&number) => {
                claiming.insert(from, Instant::now() + settle);
            }
            _ => {}
        }
    }
}

/// Whether the number is kept. Of devices claiming it at once, the one with
/// the lowest address keeps it.
fn claim(h: &mut impl Heard, n: u8, addr: Ipv4Addr) -> Result<bool, Stopped> {
    for c in 1..=CLAIMS {
        h.claim(n, c)?;
        let deadline = Instant::now() + CLAIM_INTERVAL;
        while let Some((typ, number, from)) = h.read(deadline)? {
            if number == n && (typ == kind::KEEP_ALIVE || typ == kind::NUMBER && from < addr) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Claim the first number of `pool` nobody holds, never one a device keeps
/// alive. `Ok(None)` when every number is taken.
pub fn pick(h: &mut impl Heard, pool: &[u8], addr: Ipv4Addr) -> Result<Option<u8>, Stopped> {
    loop {
        let held = listen(h, pool)?;
        let Some(&n) = pool.iter().find(|n| !held.contains_key(n)) else {
            return Ok(None);
        };
        if claim(h, n, addr)? {
            return Ok(Some(n));
        }
    }
}

/// Watches for another device on our number, as when two networks are joined.
/// The higher address moves at once, and the lower one only if the other
/// stays.
#[derive(Debug)]
pub struct Clash {
    pub addr: Ipv4Addr,
    pub number: u8,
    last: Option<Instant>,
    since: Option<Instant>,
}

impl Clash {
    pub fn new(addr: Ipv4Addr, number: u8) -> Clash {
        Clash {
            addr,
            number,
            last: None,
            since: None,
        }
    }

    /// Whether to give the number up, on hearing `number` kept alive by `from`.
    pub fn moves(&mut self, number: u8, from: Ipv4Addr, now: Instant) -> bool {
        if number != self.number || from == self.addr {
            return false;
        }
        if self.last.is_none_or(|l| now - l > DEVICE_TIMEOUT) {
            self.since = Some(now);
        }
        self.last = Some(now);
        from < self.addr || self.since.is_some_and(|s| now - s >= CLASH_WAIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn me() -> Identity {
        let addr = Ipv4Addr::new(192, 168, 50, 80);
        Identity {
            addr,
            mac: mac_from(addr),
            name: "droid".into(),
            number: 0x11,
            serving: None,
        }
    }

    #[test]
    fn discovery_packets_have_the_sizes_they_declare() {
        let id = me();
        for (p, size) in [
            (id.claim(1), 44),
            (id.number_claim(2), 50),
            (id.keep_alive(3), 54),
            (id.goodbye(), 41),
        ] {
            assert_eq!(p.len(), size);
            assert_eq!(p[35] as usize, size);
            assert_eq!(&p[..10], MAGIC);
            assert_eq!(&p[12..21], b"rekordbox");
        }
        let ka = crate::parse_keep_alive(&id.keep_alive(3)).unwrap();
        assert_eq!(
            (ka.number, ka.device_type, ka.peer_count, ka.mac, ka.ip),
            (0x11, 4, 3, [2, 0, 192, 168, 50, 80], [192, 168, 50, 80])
        );
        assert_eq!(ka.kind(), crate::Kind::Computer);
        assert_eq!(number_in(&id.keep_alive(1)), Some((kind::KEEP_ALIVE, 0x11)));
        assert_eq!(number_in(&id.number_claim(1)), Some((kind::NUMBER, 0x11)));
        assert_eq!(number_in(&id.goodbye()), Some((kind::GOODBYE, 0x11)));
        assert_eq!(number_in(&id.claim(1)), None);
    }

    #[test]
    fn status_port_packets() {
        let id = me();
        for (p, kind, size) in [
            (id.media_reply(), kind::MEDIA_REPLY, 192),
            (id.link_info(), kind::LINK_INFO, 72),
            (id.name_packet(), kind::NAME, 296),
            (id.status(), kind::STATUS, 56),
            (id.hello(), kind::HELLO, 48),
        ] {
            assert_eq!(p.len(), size);
            assert_eq!(p[10], kind);
            assert_eq!(&p[11..20], b"rekordbox");
            assert_eq!(p[33], 0x11);
            if kind != kind::HELLO {
                assert_eq!(u16::from_be_bytes([p[34], p[35]]) as usize, size - 36);
            }
        }
        assert_eq!(
            &id.name_packet()[40..50],
            [0, b'd', 0, b'r', 0, b'o', 0, b'i', 0, b'd']
        );
        assert_eq!(&id.media_reply()[44..48], [0, b'r', 0, b'e']);
        assert_eq!(id.media_reply()[39], 0x11);
        // The collection counts, and the waveform colour, ride along.
        let m = id.media_reply_with(1234, 42);
        assert_eq!(u16::from_be_bytes([m[166], m[167]]), 1234);
        assert_eq!(u32::from_be_bytes([m[172], m[173], m[174], m[175]]), 42);
        assert_eq!(id.link_info_with(4)[50], 4);
        assert_eq!(id.link_info()[50], 1); // the body's default
    }

    #[test]
    fn a_serving_link_names_and_counts_its_collection() {
        let id = Identity {
            serving: Some(Serving {
                name: "DEADSTREAM".into(),
                tracks: 1234,
                playlists: 42,
            }),
            ..me()
        };
        let m = id.media_reply();
        assert_eq!(u16::from_be_bytes([m[166], m[167]]), 1234);
        assert_eq!(u32::from_be_bytes([m[172], m[173], m[174], m[175]]), 42);
        // The collection's name, UTF-16BE at 0x2c.
        assert_eq!(&m[44..52], [0, b'D', 0, b'E', 0, b'A', 0, b'D']);

        // The rekordbox reply carries the same name and counts.
        let rb = Identity { number: 0x2a, ..id }.rb_media_reply(4);
        assert_eq!(&rb[0x2c..0x34], [0, b'D', 0, b'E', 0, b'A', 0, b'D']);
        assert_eq!(u16::from_be_bytes([rb[0xa6], rb[0xa7]]), 1234);
        assert_eq!(u32::from_be_bytes([rb[0xac], rb[0xad], rb[0xae], rb[0xaf]]), 42);
    }

    #[test]
    fn answers_only_the_three_questions() {
        let id = me();
        let ask = |kind: u8, len: usize| {
            let mut p = MAGIC.to_vec();
            p.push(kind);
            p.resize(len, 0);
            p
        };
        let mut media = ask(kind::MEDIA_QUERY, 48);
        assert!(id.replies(&media).is_empty()); // about another device
        media[43] = 0x11;
        assert_eq!(id.replies(&media), [id.media_reply()]);
        assert_eq!(id.replies(&ask(kind::LINK_QUERY, 36)), [id.link_info()]);
        assert_eq!(
            id.replies(&ask(kind::NAME_QUERY, 36)),
            [id.name_packet(), id.hello()]
        );
        assert!(id.replies(&ask(0x0a, 200)).is_empty());
        assert!(id.replies(&ask(kind::LINK_QUERY, 20)).is_empty());
        assert!(id.replies(&[0u8; 60]).is_empty());
    }

    #[test]
    fn a_media_query_round_trips_and_is_answered() {
        let q = build_media_query("droid", 0x11, [192, 168, 50, 7], 0x2a, 4);
        assert_eq!(
            parse_media_query(&q),
            Some(MediaQuery {
                requesting_device: 0x11,
                requester_ip: [192, 168, 50, 7],
                target: 0x2a,
                slot: 4,
            })
        );

        // A rekordbox-numbered link answers a query about itself; not one
        // about another device.
        let rb = Identity { number: 0x2a, ..me() };
        assert_eq!(rb.replies(&q), [rb.rb_media_reply(4)]);
        let mut other = q.clone();
        other[0x2b] = 0x2b;
        assert!(rb.replies(&other).is_empty());

        // A non-rekordbox link answers the same query with its own reply.
        let mine = me();
        let to_me = build_media_query("droid", 7, [192, 168, 50, 7], 0x11, 0);
        assert_eq!(mine.replies(&to_me), [mine.media_reply()]);
    }

    #[test]
    fn on_rekordboxs_numbers_it_answers_as_rekordbox() {
        let id = Identity {
            number: 0x2a,
            ..me()
        };
        assert!(id.rekordbox() && !me().rekordbox());
        assert_eq!(id.keep_alive(2)[53], 0x08);
        assert_eq!(me().keep_alive(2)[53], 0x88);
        let ask = |kind: u8, len: usize| {
            let mut p = MAGIC.to_vec();
            p.push(kind);
            p.resize(len, 0);
            p
        };
        let mut media = ask(kind::MEDIA_QUERY, 0x30);
        media[0x2b] = 0x2a; // target: us
        media[0x2f] = 4; // the rekordbox slot
        let reply = &id.replies(&media)[0];
        assert_eq!(
            (reply.len(), reply[10], reply[0x27], reply[0x2b]),
            (192, 6, 0x2a, 4)
        );
        assert_eq!(&reply[31..36], [1, 1, 0x2a, 0, 0x9c]);
        assert_eq!(&reply[0x2c..0x30], [0, b'd', 0, b'r']);
        let name = &id.replies(&ask(kind::NAME_QUERY, 36))[0];
        assert_eq!((name.len(), name[10]), (296, 0x11));
        assert_eq!(&name[31..40], [1, 1, 0x2a, 1, 4, 0x2a, 1, 0, 0]);
        assert_eq!(&name[0x28..0x2c], [0, b'd', 0, b'r']);
        let settings = &id.replies(&ask(kind::SETTINGS_QUERY, 36))[0];
        assert_eq!(
            (settings.len(), &settings[31..37]),
            (44, &[1, 3, 0x2a, 0, 8, 6][..])
        );
        let sync = &id.replies(&ask(kind::LINK_QUERY, 36))[0];
        assert_eq!(
            (sync.len(), sync[10], sync[0x23], sync[56]),
            (72, 0x47, 0x24, 1)
        );
        assert_eq!(
            &sync[36..48],
            [0x2a, 4, 0, 0, 0x12, 0x34, 0x56, 0x78, 0, 0, 0, 1]
        );
        assert_eq!(sync[57], 0);
        let state = id.rb_link_state();
        assert_eq!(
            (state.len(), state[10], &state[31..34]),
            (48, 0x16, &[1, 1, 0x2a][..])
        );
        assert!(id.pulses(&ask(kind::NAME_QUERY, 36)) && id.pulses(&ask(kind::SETTINGS_QUERY, 36)));
        assert!(!id.pulses(&media) && !me().pulses(&ask(kind::NAME_QUERY, 36)));
        assert!(me().replies(&ask(kind::SETTINGS_QUERY, 36)).is_empty());
    }

    #[test]
    fn keep_alives_take_turns_by_the_clock() {
        let ms = Duration::from_millis;
        assert_eq!(until_turn(ms(0), 0x11), ms(1500));
        assert_eq!(until_turn(ms(1000), 0x11), ms(500));
        assert_eq!(until_turn(ms(1400), 0x11), ms(1600)); // too soon: next round
        assert_eq!(until_turn(ms(0), 0x12), ms(250));
        assert_eq!(until_turn(ms(3200), 0x12), ms(1550));
        assert_eq!(until_turn(ms(0), 0x2c), ms(1250));
        // a listener's number has a turn too, and two listeners differ
        assert_eq!(until_turn(ms(0), 7), ms(250));
        assert_eq!(until_turn(ms(0), 8), ms(500));
    }

    struct Script {
        heard: VecDeque<(u8, u8, Ipv4Addr)>,
        on_claim: Vec<(u8, (u8, u8, Ipv4Addr))>,
        claims: Vec<(u8, u8)>,
    }

    impl Heard for Script {
        fn read(&mut self, _: Instant) -> Result<Option<(u8, u8, Ipv4Addr)>, Stopped> {
            Ok(self.heard.pop_front())
        }
        fn claim(&mut self, number: u8, count: u8) -> Result<(), Stopped> {
            self.claims.push((number, count));
            if let Some(i) = self.on_claim.iter().position(|(n, _)| *n == number) {
                self.heard.push_back(self.on_claim.remove(i).1);
            }
            Ok(())
        }
    }

    #[test]
    fn picks_the_first_number_nobody_keeps_alive() {
        let (a, b) = (Ipv4Addr::new(10, 0, 0, 9), Ipv4Addr::new(10, 0, 0, 200));
        let mine = Ipv4Addr::new(10, 0, 0, 50);
        let mut s = Script {
            heard: [(kind::KEEP_ALIVE, 3, a), (kind::KEEP_ALIVE, 0x11, b)].into(),
            on_claim: Vec::new(),
            claims: Vec::new(),
        };
        assert_eq!(pick(&mut s, &[0x11, 0x12], mine), Ok(Some(0x12)));
        assert_eq!(s.claims, [(0x12, 1), (0x12, 2), (0x12, 3), (0x12, 4)]);

        // A goodbye from the holder frees its number; from another it doesn't.
        let mut s = Script {
            heard: [
                (kind::KEEP_ALIVE, 0x11, b),
                (kind::GOODBYE, 0x11, a),
                (kind::KEEP_ALIVE, 0x12, a),
                (kind::GOODBYE, 0x12, a),
            ]
            .into(),
            on_claim: Vec::new(),
            claims: Vec::new(),
        };
        assert_eq!(pick(&mut s, &[0x11, 0x12], mine), Ok(Some(0x12)));

        let mut s = Script {
            heard: [(kind::KEEP_ALIVE, 0x11, a), (kind::KEEP_ALIVE, 0x12, b)].into(),
            on_claim: Vec::new(),
            claims: Vec::new(),
        };
        assert_eq!(pick(&mut s, &[0x11, 0x12], mine), Ok(None));
        assert!(s.claims.is_empty());
    }

    #[test]
    fn a_contested_claim_goes_to_the_lowest_address() {
        let (low, high) = (Ipv4Addr::new(10, 0, 0, 9), Ipv4Addr::new(10, 0, 0, 200));
        let mine = Ipv4Addr::new(10, 0, 0, 50);
        // A higher address claims the same number: we keep it.
        let mut s = Script {
            heard: VecDeque::new(),
            on_claim: vec![(0x11, (kind::NUMBER, 0x11, high))],
            claims: Vec::new(),
        };
        assert_eq!(pick(&mut s, &[0x11, 0x12], mine), Ok(Some(0x11)));
        // A lower address claims it and then keeps it alive: we take the next.
        let mut s = Script {
            heard: VecDeque::new(),
            on_claim: vec![(0x11, (kind::NUMBER, 0x11, low))],
            claims: Vec::new(),
        };
        s.heard.clear();
        let got = {
            // After losing, the next listen hears the winner's keep-alive.
            struct Then<'a>(&'a mut Script, bool, Ipv4Addr);
            impl Heard for Then<'_> {
                fn read(&mut self, d: Instant) -> Result<Option<(u8, u8, Ipv4Addr)>, Stopped> {
                    let got = self.0.read(d)?;
                    if got.is_some_and(|(t, _, _)| t == kind::NUMBER) && !self.1 {
                        self.1 = true;
                        self.0.heard.push_back((kind::KEEP_ALIVE, 0x11, self.2));
                    }
                    Ok(got)
                }
                fn claim(&mut self, n: u8, c: u8) -> Result<(), Stopped> {
                    self.0.claim(n, c)
                }
            }
            pick(&mut Then(&mut s, false, low), &[0x11, 0x12], mine)
        };
        assert_eq!(got, Ok(Some(0x12)));
        assert_eq!(s.claims[0], (0x11, 1));
        assert_eq!(s.claims.last(), Some(&(0x12, 4)));
    }

    #[test]
    fn a_clash_moves_the_higher_address_at_once() {
        let now = Instant::now();
        let mine = Ipv4Addr::new(10, 0, 0, 50);
        let mut c = Clash::new(mine, 0x11);
        assert!(!c.moves(0x12, Ipv4Addr::new(10, 0, 0, 1), now));
        assert!(!c.moves(0x11, mine, now));
        assert!(c.moves(0x11, Ipv4Addr::new(10, 0, 0, 1), now));
        let mut c = Clash::new(mine, 0x11);
        let other = Ipv4Addr::new(10, 0, 0, 99);
        assert!(!c.moves(0x11, other, now));
        assert!(!c.moves(0x11, other, now + Duration::from_secs(3)));
        assert!(c.moves(0x11, other, now + Duration::from_secs(5)));
    }
}
