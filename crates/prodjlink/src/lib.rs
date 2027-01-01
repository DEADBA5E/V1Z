//! The Pro DJ Link wire: the packets a deck sends on the link's three UDP
//! ports, a live client that joins the link to read them and, asked to,
//! write the commands a virtual player may send, and the serving half that
//! answers a deck's browse and load. A dependency-free crate (std only),
//! embedded wherever a deck source reads the players directly — one binary,
//! no external process at runtime.
//!
//! Three layers:
//!
//! - **The parsers** in this file: status, beat, precise position and
//!   keep-alive, read and never written.
//! - **[`Link`]**, the live client: a native port of L1NK's `watch -link`
//!   (Noah Zoschke's Go, DEADBA5E/L1NK at d1c65a388544). It claims a device
//!   number ([`announce`]), assembles each deck from what it hears
//!   ([`store`]), and asks the players what their tracks are: metadata, beat
//!   grid, cues and waveform over [`dbserver`], cover art out of the audio
//!   file's tags over [`nfs`] and [`tags`]. It announces and reads by
//!   default; with [`Config::write`] it also sends the write commands —
//!   [`load`], [`fader`], [`onair`], [`sync`] — and nothing else.
//! - **The server**, a device that serves a `.cdb` library made by deadbea7:
//!   [`cdb`] reads the catalog (its SQLite reader is std-only),
//!   [`library::Library`] turns it into the menus, playlists, tracks and
//!   analysis a deck browses, [`server::Server`] answers the dbserver
//!   requests, and [`nfsd`] serves the audio over NFS. [`source`] adds a
//!   folder or rekordbox USB export, and [`masterdb`] a rekordbox
//!   `master.db` (SQLCipher 4 decrypted, the SQLite read by hand).
//!
//! The reference for the parsers is two implementations that have each been
//! run against real CDJ-3000s and hold each other to the wire:
//!
//! - **L1NK**: the status packet's [`PlayerStatus`] and the keep-alive's
//!   device kind ([`Kind`]). The differential test in `deck` holds these to
//!   L1NK's own output on the recorded captures.
//! - **cdj10k** (`Listen/LinkPackets.swift`): the beat, precise position and
//!   the CDJ-3000's full status, checked byte for byte against the recorded
//!   captures in `tests/fixtures`.
//!
//! The recorded captures (`.session`, the `prodjlink-session/1` format) are
//! the wire reference: firmware running under cdj3k-emu and a real
//! XDJ-1000MK2, so a deck's state can be read with no decks on the network.

pub mod aes;
pub mod analysis;
pub mod announce;
mod cache;
pub mod cdb;
pub mod clock;
pub mod dbserver;
pub mod fader;
mod json;
pub mod library;
pub mod link;
pub mod load;
pub mod masterdb;
pub mod nfs;
pub mod nfsd;
pub mod onair;
pub mod resolve;
pub mod serve;
pub mod server;
pub mod sha256;
pub mod sha512;
mod socket;
pub mod source;
pub mod store;
pub mod sync;
pub mod tags;
pub mod write;

pub use analysis::Cue;
pub use library::{DirSource, FileSource, Library, MemorySource};
pub use link::{Announce, Config, Joined, Link, Packet, Refusal, Sending, Tcp, Udp, WriteError};
pub use load::TrackKey;
pub use nfsd::{Export, Server as NfsServer};
pub use resolve::{lookup, Lookup};
pub use server::Server as DBServer;
pub use store::{Deck, Device, Snapshot, Track};

/// The 10-byte magic that begins every Pro DJ Link packet: "Qspt1WmJOL".
pub const MAGIC: &[u8; 10] = b"Qspt1WmJOL";

/// The three UDP ports of the link.
pub mod port {
    /// Announce, number claim and keep-alive.
    pub const ANNOUNCE: u16 = 50000;
    /// Beats and the CDJ-3000's precise position: broadcast, so a listener
    /// hears them without announcing.
    pub const BEAT: u16 = 50001;
    /// Device status: sent only to devices that keep-alive on 50000.
    pub const STATUS: u16 = 50002;
}

/// The three link ports a listener binds, each movable so a test (or a host
/// that already holds 50000…50002) can read the link elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ports {
    /// Announce, number claim and keep-alive.
    pub announce: u16,
    /// Beats and the CDJ-3000's precise position.
    pub beat: u16,
    /// Device status.
    pub status: u16,
}

impl Default for Ports {
    fn default() -> Self {
        Ports {
            announce: port::ANNOUNCE,
            beat: port::BEAT,
            status: port::STATUS,
        }
    }
}

/// Packet type bytes (offset 0x0a) the listener reads.
pub mod packet_type {
    pub const KEEP_ALIVE: u8 = 0x06;
    pub const CDJ_STATUS: u8 = 0x0a;
    pub const PRECISE_POSITION: u8 = 0x0b;
    pub const BEAT: u8 = 0x28;
}

/// The pitch a deck reports: 0x100000 is 0%, 0x200000 is +100%, 0 is stopped.
pub const PITCH_NEUTRAL: u32 = 0x10_0000;

/// The playback rate a raw pitch means: 1.0 at 0%.
pub fn pitch_rate(raw: u32) -> f32 {
    raw as f32 / PITCH_NEUTRAL as f32
}

/// The packet's type byte, when the bytes begin with the Pro DJ Link magic.
pub fn packet_type(bytes: &[u8]) -> Option<u8> {
    if bytes.len() > MAGIC.len() && &bytes[..MAGIC.len()] == MAGIC {
        Some(bytes[MAGIC.len()])
    } else {
        None
    }
}

/// A device's kind, as L1NK's `kindOf` (l1nk.go) reads it: the keep-alive's
/// type byte at 0x34 and its number. Players are 1…6, the mixer is 33 (0x21),
/// a computer is any device of type 4 or a numbered 17…31 — which is how L1NK
/// also reads a CDJ-3000's NXS-GW gateway (device 25). [`Kind::Host`] is not
/// read from the wire: it marks the one device that is this host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Unknown,
    Player,
    Mixer,
    Computer,
    /// The device this host itself announces as.
    Host,
}

impl Kind {
    /// L1NK's `Kind.String`.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Player => "player",
            Kind::Mixer => "mixer",
            Kind::Computer => "computer",
            Kind::Host => "this host",
            Kind::Unknown => "unknown",
        }
    }
}

/// L1NK's `kindOf` (l1nk.go), byte for byte in intent.
pub fn kind_of(device_type: u8, number: u8) -> Kind {
    if device_type == 2 || device_type == 3 {
        Kind::Mixer
    } else if device_type == 4 || (0x11..=0x1f).contains(&number) {
        Kind::Computer
    } else if device_type == 1 && (1..=6).contains(&number) {
        Kind::Player
    } else {
        Kind::Unknown
    }
}

/// The status packet's five fields L1NK reads (announce.go's `ParseStatus`):
/// what is playing, and from where. The Rust port's differential test holds
/// these to L1NK's own reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerStatus {
    /// Play state (offset 0x7b).
    pub play: u8,
    /// The player number (offset 0x21).
    pub player: u8,
    /// The slot the loaded track is on (offset 0x29).
    pub slot: u8,
    /// The player whose media the track is on (offset 0x28).
    pub source: u8,
    /// The track's rekordbox id (offset 0x2c).
    pub track: u32,
}

impl PlayerStatus {
    /// L1NK's `PlayerStatus.String` (announce.go), verbatim in output.
    pub fn l1nk_string(&self) -> String {
        format!(
            "player {} track {} from {} slot {} play {:#x}",
            self.player, self.track, self.source, self.slot, self.play
        )
    }
}

/// L1NK's `ParseStatus` (announce.go): the status packet (type 0x0a) on the
/// status port. `None` for anything shorter than 0x80, without the magic, or
/// of another type.
pub fn parse_status(bytes: &[u8]) -> Option<PlayerStatus> {
    if bytes.len() < 0x80 || &bytes[..10] != MAGIC || bytes[10] != packet_type::CDJ_STATUS {
        return None;
    }
    Some(PlayerStatus {
        play: bytes[0x7b],
        player: bytes[0x21],
        slot: bytes[0x29],
        source: bytes[0x28],
        track: u32_be(bytes, 0x2c),
    })
}

/// What a deck is doing (status offset 0x7b), as cdj10k names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    NoTrack = 0x00,
    Loading = 0x02,
    Playing = 0x03,
    Looping = 0x04,
    Paused = 0x05,
    Cued = 0x06,
    CuePlay = 0x07,
    CueScratch = 0x08,
    Searching = 0x09,
    SpunDown = 0x0e,
    Ended = 0x11,
}

impl PlayState {
    pub fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0x00 => Some(Self::NoTrack),
            0x02 => Some(Self::Loading),
            0x03 => Some(Self::Playing),
            0x04 => Some(Self::Looping),
            0x05 => Some(Self::Paused),
            0x06 => Some(Self::Cued),
            0x07 => Some(Self::CuePlay),
            0x08 => Some(Self::CueScratch),
            0x09 => Some(Self::Searching),
            0x0e => Some(Self::SpunDown),
            0x11 => Some(Self::Ended),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::NoTrack => "empty",
            Self::Loading => "loading",
            Self::Playing => "playing",
            Self::Looping => "looping",
            Self::Paused => "paused",
            Self::Cued => "cued",
            Self::CuePlay => "cue-play",
            Self::CueScratch => "scratch",
            Self::Searching => "search",
            Self::SpunDown => "spun-down",
            Self::Ended => "ended",
        }
    }
}

/// A CDJ's status (type 0x0a on the status port), the full form cdj10k reads.
/// The status is the deck's own word on what is loaded, how fast it is set,
/// and which beat it is in.
#[derive(Debug, Clone, PartialEq)]
pub struct CdjStatus {
    pub player: u8,
    /// The player whose media the loaded track is on (0 with nothing loaded).
    pub source_player: u8,
    /// The slot on that player: 1 CD, 2 SD, 3 USB, 4 rekordbox.
    pub source_slot: u8,
    /// 1 a rekordbox track, 2 unanalyzed, 5 an audio CD track, 0 nothing.
    pub track_type: u8,
    pub rekordbox_id: u32,
    /// Position in the playlist or menu it was loaded from.
    pub track_number: u16,
    /// Raw play state (offset 0x7b).
    pub play_state: u8,
    pub firmware: String,
    /// Raw flags (offset 0x89).
    pub flags: u8,
    /// Offset 0x8b: the platter's motion word.
    pub play_state2: u8,
    /// Raw pitch the deck is set to (offset 0x8c), held while stopped.
    pub pitch: u32,
    /// Raw pitch the track is moving at (offset 0x98); 0 when it is not.
    pub moving_pitch: u32,
    /// The track's tempo, BPM × 100, before pitch; `None` when the deck has
    /// none (0xffff).
    pub tempo_x100: Option<u16>,
    /// Offset 0x9d: direction and vinyl/CDJ-mode word.
    pub play_state3: u8,
    /// The player this deck is handing tempo master to; `None` when none.
    pub master_handoff: Option<u8>,
    /// The beat the playhead is in, 1 the first; `None` when the deck does
    /// not know (0xffffffff).
    pub beat_number: Option<u32>,
    /// Which beat of the bar, 1…4 (0 unknown).
    pub beat_in_bar: u8,
    pub packet_counter: u32,
    /// A status of 0xd4 bytes or more is a Nexus-2 or later player's.
    pub is_long_form: bool,
}

impl CdjStatus {
    pub const FLAG_PLAYING: u8 = 0x40;
    pub const FLAG_MASTER: u8 = 0x20;
    pub const FLAG_SYNC: u8 = 0x10;
    pub const FLAG_ON_AIR: u8 = 0x08;

    pub fn play_state(&self) -> Option<PlayState> {
        PlayState::from_raw(self.play_state)
    }

    pub fn is_master(&self) -> bool {
        self.flags & Self::FLAG_MASTER != 0
    }

    pub fn is_synced(&self) -> bool {
        self.flags & Self::FLAG_SYNC != 0
    }

    pub fn is_on_air(&self) -> bool {
        self.flags & Self::FLAG_ON_AIR != 0
    }

    /// Whether a track is loaded: a nonzero track type and not the no-track
    /// play state.
    pub fn has_track(&self) -> bool {
        self.track_type != 0 && self.play_state != PlayState::NoTrack as u8
    }

    /// The track's own tempo in BPM, `None` when the deck has none.
    pub fn track_bpm(&self) -> Option<f32> {
        self.tempo_x100.map(|t| t as f32 / 100.0)
    }

    /// Tempo as the deck's pitch is set to play it, in BPM.
    pub fn bpm(&self) -> Option<f32> {
        self.track_bpm().map(|bpm| bpm * pitch_rate(self.pitch))
    }
}

/// A CDJ's full status (type 0x0a), as cdj10k's `parseCDJStatus` reads it.
/// 0xcc bytes is the shortest status a player sends; everything read below
/// 0xcc is in all of them.
pub fn parse_cdj_status(bytes: &[u8]) -> Option<CdjStatus> {
    if bytes.len() < 0xcc || &bytes[..10] != MAGIC || bytes[10] != packet_type::CDJ_STATUS {
        return None;
    }
    let tempo = u16_be(bytes, 0x92);
    let beat = u32_be(bytes, 0xa0);
    let handoff = bytes[0x9f];
    Some(CdjStatus {
        player: bytes[0x21],
        source_player: bytes[0x28],
        source_slot: bytes[0x29],
        track_type: bytes[0x2a],
        rekordbox_id: u32_be(bytes, 0x2c),
        track_number: u16_be(bytes, 0x32),
        play_state: bytes[0x7b],
        firmware: fixed_ascii(&bytes[0x7c..0x80]),
        flags: bytes[0x89],
        play_state2: bytes[0x8b],
        pitch: u32_be(bytes, 0x8c),
        moving_pitch: u32_be(bytes, 0x98),
        tempo_x100: (tempo != 0xffff).then_some(tempo),
        play_state3: bytes[0x9d],
        master_handoff: (handoff != 0xff).then_some(handoff),
        beat_number: (beat != 0xffff_ffff).then_some(beat),
        beat_in_bar: bytes[0xa6],
        packet_counter: u32_be(bytes, 0xc8),
        is_long_form: bytes.len() >= 0xd4,
    })
}

/// A beat (type 0x28 on the beat port): the deck has just reached a beat of
/// its track, playing forward.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatPacket {
    pub device: u8,
    /// Milliseconds to the next beat at normal speed (0xffffffff past the end).
    pub next_beat_ms: u32,
    /// Milliseconds to the next bar's first beat at normal speed.
    pub next_bar_ms: u32,
    /// Raw pitch (see [`pitch_rate`]).
    pub pitch: u32,
    /// The track's tempo, BPM × 100, before pitch; `None` when the deck has
    /// none (0xffff).
    pub tempo_x100: Option<u16>,
    /// Which beat of the bar this is, 1…4.
    pub beat_in_bar: u8,
}

impl BeatPacket {
    /// Tempo as it sounds: the track's tempo at the deck's pitch.
    pub fn effective_bpm(&self) -> Option<f32> {
        self.tempo_x100
            .map(|t| t as f32 / 100.0 * pitch_rate(self.pitch))
    }
}

/// The beat packet (type 0x28 on the beat port), as cdj10k reads it.
pub fn parse_beat(bytes: &[u8]) -> Option<BeatPacket> {
    if bytes.len() < 0x60 || &bytes[..10] != MAGIC || bytes[10] != packet_type::BEAT {
        return None;
    }
    let tempo = u16_be(bytes, 0x5a);
    Some(BeatPacket {
        device: bytes[0x21],
        next_beat_ms: u32_be(bytes, 0x24),
        next_bar_ms: u32_be(bytes, 0x2c),
        pitch: u32_be(bytes, 0x54),
        tempo_x100: (tempo != 0xffff).then_some(tempo),
        beat_in_bar: bytes[0x5c],
    })
}

/// The CDJ-3000's precise position (type 0x0b on the beat port), about every
/// 30 ms whether or not the deck is moving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionPacket {
    pub device: u8,
    /// Track length in seconds, rounded down.
    pub track_length_seconds: u32,
    /// The playhead, milliseconds from the start of the track.
    pub position_ms: u32,
    /// Pitch as a signed percentage × 100 (326 is +3.26%).
    pub pitch_percent_x100: i32,
    /// Tempo as it sounds, BPM × 10; `None` when the deck has none
    /// (0xffffffff).
    pub effective_tempo_x10: Option<u32>,
}

impl PositionPacket {
    /// The playhead position in seconds.
    pub fn position(&self) -> f32 {
        self.position_ms as f32 / 1000.0
    }

    /// Tempo as it sounds, in BPM.
    pub fn effective_bpm(&self) -> Option<f32> {
        self.effective_tempo_x10.map(|t| t as f32 / 10.0)
    }
}

/// The precise position packet (type 0x0b on the beat port).
pub fn parse_position(bytes: &[u8]) -> Option<PositionPacket> {
    if bytes.len() < 0x3c || &bytes[..10] != MAGIC || bytes[10] != packet_type::PRECISE_POSITION {
        return None;
    }
    let tempo = u32_be(bytes, 0x38);
    Some(PositionPacket {
        device: bytes[0x21],
        track_length_seconds: u32_be(bytes, 0x24),
        position_ms: u32_be(bytes, 0x28),
        pitch_percent_x100: i32_be(bytes, 0x2c),
        effective_tempo_x10: (tempo != 0xffff_ffff).then_some(tempo),
    })
}

/// A keep-alive (type 0x06 on the announce port), read leniently as L1NK's
/// `Discovery.Read` reads it: the number, name, MAC, address and type are all
/// a listener needs.
#[derive(Debug, Clone, PartialEq)]
pub struct KeepAlive {
    pub name: String,
    pub number: u8,
    pub device_type: u8,
    pub mac: [u8; 6],
    pub ip: [u8; 4],
    pub peer_count: u8,
}

impl KeepAlive {
    /// The device's kind, as L1NK's `kindOf` reads it.
    pub fn kind(&self) -> Kind {
        kind_of(self.device_type, self.number)
    }

    /// L1NK's `Device` as the differential test prints it.
    pub fn l1nk_string(&self) -> String {
        format!(
            "device {} {} {} {:x}",
            self.number,
            self.kind().word(),
            self.name,
            Hex4(&self.mac)
        )
    }
}

/// A `[u8; 6]` MAC as lowercase hex with no separators, for the L1NK line.
struct Hex4<'a>(&'a [u8; 6]);

impl std::fmt::LowerHex for Hex4<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

/// The keep-alive packet (type 0x06 on the announce port).
pub fn parse_keep_alive(bytes: &[u8]) -> Option<KeepAlive> {
    if bytes.len() < 0x36 || &bytes[..10] != MAGIC || bytes[10] != packet_type::KEEP_ALIVE {
        return None;
    }
    Some(KeepAlive {
        name: fixed_ascii(&bytes[0x0c..0x20]),
        number: bytes[0x24],
        device_type: bytes[0x34],
        mac: [
            bytes[0x26],
            bytes[0x27],
            bytes[0x28],
            bytes[0x29],
            bytes[0x2a],
            bytes[0x2b],
        ],
        ip: [bytes[0x2c], bytes[0x2d], bytes[0x2e], bytes[0x2f]],
        peer_count: bytes[0x30],
    })
}

/// Build a keep-alive packet (type 0x06 on the announce port): what a device
/// sends so the players address status packets to it. `number` is the device's
/// slot on the link (1..=6 reads as a mixer; 17..=31 as a computer).
pub fn keep_alive(number: u8, name: &str) -> Vec<u8> {
    let mut b = vec![0u8; 0x36];
    b[..10].copy_from_slice(MAGIC);
    b[10] = packet_type::KEEP_ALIVE;
    let name = name.as_bytes();
    let n = name.len().min(20);
    b[0x0c..0x0c + n].copy_from_slice(&name[..n]);
    b[0x24] = number;
    b[0x34] = 4; // device type 4: a computer/software on the link
    b
}

// MARK: - one recorded datagram

/// One recorded datagram of a `prodjlink-session/1` capture.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionPacket {
    /// Seconds since the recording began.
    pub time: f64,
    pub port: u16,
    pub from: String,
    pub bytes: Vec<u8>,
}

/// Parse one `prodjlink-session/1` line (`t= port= from= hex=`) into a
/// [`SessionPacket`]. `None` for a blank line or a comment; `Err` for anything
/// else unreadable.
pub fn parse_session_line(
    line: &str,
    number: usize,
) -> Result<Option<SessionPacket>, SessionError> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return Ok(None);
    }
    let mut time = None;
    let mut port = None;
    let mut from = None;
    let mut bytes = None;
    for pair in trimmed.split_whitespace() {
        let Some((key, value)) = pair.split_once('=') else {
            return Err(SessionError::BadLine(number));
        };
        match key {
            "t" => time = value.parse::<f64>().ok(),
            "port" => port = value.parse::<u16>().ok(),
            "from" => from = Some(value.to_string()),
            "hex" => bytes = unhex(value),
            _ => {} // a later version's key: not this reader's to refuse
        }
    }
    match (time, port, from, bytes) {
        (Some(time), Some(port), Some(from), Some(bytes)) => Ok(Some(SessionPacket {
            time,
            port,
            from,
            bytes,
        })),
        _ => Err(SessionError::BadLine(number)),
    }
}

/// An error reading a `prodjlink-session/1` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    BadLine(usize),
}

/// Parse a whole session capture into its datagrams, in arrival order.
pub fn parse_session(text: &str) -> Result<Vec<SessionPacket>, SessionError> {
    let mut out = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        if let Some(packet) = parse_session_line(line, i + 1)? {
            out.push(packet);
        }
    }
    Ok(out)
}

// MARK: - byte helpers

fn u16_be(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn u32_be(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn i32_be(bytes: &[u8], at: usize) -> i32 {
    i32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// A NUL-padded ASCII field, trimmed of its padding and surrounding space.
fn fixed_ascii(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

/// Decode lowercase hex into bytes, `None` on an odd or non-hex run.
fn unhex(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    for i in (0..b.len()).step_by(2) {
        out.push((nibble(b[i])? << 4) | nibble(b[i + 1])?);
    }
    Some(out)
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal link packet: magic + type, padded to `len`.
    fn link(typ: u8, len: usize) -> Vec<u8> {
        let mut b = Vec::with_capacity(len);
        b.extend_from_slice(MAGIC);
        b.push(typ);
        b.resize(len, 0);
        b
    }

    #[test]
    fn packet_type_reads_the_magic_and_refuses_others() {
        assert_eq!(packet_type(b"Qspt1WmJOL\x0a"), Some(0x0a));
        assert_eq!(packet_type(b"not dj link!"), None);
        assert_eq!(packet_type(b"Qspt1WmJOL"), None);
    }

    #[test]
    fn kind_of_is_l1nks_reading() {
        // A deck is a player; the mixer (33) and rekordbox (17) are not.
        assert_eq!(kind_of(1, 1), Kind::Player);
        assert_eq!(kind_of(1, 6), Kind::Player);
        assert_eq!(kind_of(2, 0x21), Kind::Mixer);
        assert_eq!(kind_of(3, 0x21), Kind::Mixer);
        assert_eq!(kind_of(4, 0x11), Kind::Computer);
        // A device numbered 17…31 is a computer whatever its type byte: a
        // CDJ-3000's NXS-GW (device 25, type 8) reads as a computer in L1NK.
        assert_eq!(kind_of(8, 25), Kind::Computer);
        assert_eq!(kind_of(1, 9), Kind::Unknown);
        assert_eq!(kind_of(1, 0x12), Kind::Computer);
    }

    #[test]
    fn parse_status_is_l1nks_parse_status() {
        let mut p = link(packet_type::CDJ_STATUS, 0x80);
        p[0x21] = 1;
        p[0x28] = 5;
        p[0x29] = 3;
        p[0x2c] = 0x76;
        p[0x2d] = 0xf9;
        p[0x2e] = 0x4f;
        p[0x2f] = 0xec;
        p[0x7b] = 0x03;
        let st = parse_status(&p).unwrap();
        assert_eq!(
            st,
            PlayerStatus {
                play: 0x03,
                player: 1,
                slot: 3,
                source: 5,
                track: 0x76f9_4fec,
            }
        );
        assert_eq!(
            st.l1nk_string(),
            "player 1 track 1996050412 from 5 slot 3 play 0x3"
        );
    }

    #[test]
    fn parse_status_refuses_short_other_type_and_bad_magic() {
        assert_eq!(parse_status(&link(packet_type::CDJ_STATUS, 0x7f)), None);
        assert_eq!(parse_status(&link(packet_type::BEAT, 0x80)), None);
        let mut bad = link(packet_type::CDJ_STATUS, 0x80);
        bad[0] = 0;
        assert_eq!(parse_status(&bad), None);
    }

    #[test]
    fn parse_cdj_status_reads_the_cdj3000s_fields() {
        let mut p = link(packet_type::CDJ_STATUS, 0xcc);
        p[0x21] = 1;
        p[0x28] = 5;
        p[0x29] = 3;
        p[0x2a] = 1;
        p[0x2c..0x30].copy_from_slice(&[0x76, 0xf9, 0x4f, 0xec]);
        p[0x32..0x34].copy_from_slice(&[0x00, 0x01]);
        p[0x7b] = 0x03;
        p[0x7c..0x80].copy_from_slice(b"3.20");
        p[0x89] = 0x84;
        p[0x8c..0x90].copy_from_slice(&[0x00, 0x10, 0x00, 0x00]);
        p[0x92..0x94].copy_from_slice(&[0x2e, 0xed]); // 12013
        p[0xa0..0xa4].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
        let st = parse_cdj_status(&p).unwrap();
        assert_eq!(st.player, 1);
        assert_eq!(st.rekordbox_id, 0x76f9_4fec);
        assert_eq!(st.tempo_x100, Some(12013));
        assert_eq!(st.track_bpm(), Some(120.13));
        assert_eq!(st.bpm(), Some(120.13));
        assert_eq!(st.beat_number, None);
        assert_eq!(st.play_state(), Some(PlayState::Playing));
        assert!(!st.is_master());
        assert!(st.has_track());
    }

    #[test]
    fn parse_beat_reads_tempo_and_bar_position() {
        let mut p = link(packet_type::BEAT, 0x60);
        p[0x21] = 1;
        p[0x54..0x58].copy_from_slice(&[0x00, 0x10, 0x00, 0x00]);
        p[0x5a..0x5c].copy_from_slice(&[0x31, 0x38]); // 12600
        p[0x5c] = 2;
        let b = parse_beat(&p).unwrap();
        assert_eq!(b.device, 1);
        assert_eq!(b.tempo_x100, Some(12600));
        assert_eq!(b.effective_bpm(), Some(126.0));
        assert_eq!(b.beat_in_bar, 2);
    }

    #[test]
    fn parse_position_reads_playhead_and_length() {
        let mut p = link(packet_type::PRECISE_POSITION, 0x3c);
        p[0x21] = 1;
        p[0x24..0x28].copy_from_slice(&[0, 0, 0, 40]);
        p[0x28..0x2c].copy_from_slice(&[0, 0, 0x09, 0xa6]); // 2470 ms
        p[0x38..0x3c].copy_from_slice(&[0, 0, 0x04, 0xb1]); // 1201
        let pos = parse_position(&p).unwrap();
        assert_eq!(pos.track_length_seconds, 40);
        assert_eq!(pos.position_ms, 2470);
        assert_eq!(pos.position(), 2.47);
        assert_eq!(pos.effective_bpm(), Some(120.1));
    }

    #[test]
    fn parse_keep_alive_reads_a_device() {
        let mut p = link(packet_type::KEEP_ALIVE, 0x36);
        p[0x0c..0x14].copy_from_slice(b"CDJ-3000");
        p[0x24] = 1;
        p[0x26..0x2c].copy_from_slice(&[0xbe, 0xc6, 0xbf, 0x01, 0xb9, 0x4e]);
        p[0x2c..0x30].copy_from_slice(&[192, 168, 50, 201]);
        p[0x34] = 1;
        let ka = parse_keep_alive(&p).unwrap();
        assert_eq!(ka.name, "CDJ-3000");
        assert_eq!(ka.number, 1);
        assert_eq!(ka.kind(), Kind::Player);
        assert_eq!(ka.mac, [0xbe, 0xc6, 0xbf, 0x01, 0xb9, 0x4e]);
        assert_eq!(ka.l1nk_string(), "device 1 player CDJ-3000 bec6bf01b94e");
    }

    #[test]
    fn session_lines_parse_and_skip_comments() {
        let text = "# prodjlink-session/1\n\
                    t=0.5 port=50001 from=192.168.1.11 hex=5173707431576d4a4f4c28\n";
        let packets = parse_session(text).unwrap();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].port, 50001);
        assert_eq!(packets[0].from, "192.168.1.11");
        assert_eq!(packets[0].bytes, b"Qspt1WmJOL\x28".to_vec());
    }

    #[test]
    fn session_lines_refuse_malformed_input() {
        assert_eq!(
            parse_session_line("t=1.0 port=50001 from=x", 3),
            Err(SessionError::BadLine(3))
        );
        assert_eq!(
            parse_session_line("t=1.0 port=50001 from=x hex=zz", 4),
            Err(SessionError::BadLine(4))
        );
    }
}
