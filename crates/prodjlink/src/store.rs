//! What each deck is doing, assembled from the packets heard: a port of
//! L1NK's `feed/store.go` (`Store`), without its upstream merging and events.
//! Pure: the clock is passed in, and track lookups are handed back as jobs
//! for `link` to run.

use crate::analysis::{grid_time, Cue};
use crate::announce::DEVICE_TIMEOUT;
use crate::{kind_of, packet_type, Kind, MAGIC};
use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

const ANALYSIS_RETRIES: u32 = 3;
/// The model this host is listed under among the devices.
pub(crate) const OWN_MODEL: &str = "L1NK";
const BEAT_LAG: Duration = Duration::from_millis(100);
const BEAT_TIMEOUT: Duration = Duration::from_secs(2);
const PRECISE_FRESH: Duration = Duration::from_secs(1);
const RETRY_AFTER: Duration = Duration::from_secs(15);

/// A device heard on the link: a deck, a mixer, a computer, or this host.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub number: u8,
    pub name: String,
    pub address: String,
    pub kind: Kind,
}

/// Every deck heard, by player number, and the one to show.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub decks: Vec<Deck>,
    /// The player in focus: the most audible deck on air, else the last one
    /// that was; 0 when there is none.
    pub focus: u8,
    /// Every device heard, not only decks 1…6: the mixer, the computers and
    /// this host beside the players.
    pub devices: Vec<Device>,
}

/// One deck, in L1NK's shape, with what the Swift reader adds: the raw play
/// state and track type, looping, and a playhead that moves between packets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Deck {
    pub player: u8,
    pub model: String,
    pub address: String,
    pub playing: bool,
    pub master: bool,
    pub sync: bool,
    /// Playing and (flagged on air by the mixer, or no deck is flagged).
    pub on_air: bool,
    /// 1 on air, else 0: there is no mixer to weigh the faders.
    pub audible: f64,
    /// Tempo as it sounds: the track's at the deck's pitch.
    pub bpm: f64,
    pub track_bpm: f64,
    /// Percent, two decimals.
    pub pitch: f64,
    /// The beat the playhead is in, 1 the first; 0 unknown.
    pub beat: u32,
    pub beat_in_bar: u8,
    /// The playhead now: where the deck is, interpolated from the last
    /// precise position or beat at its tempo (see [`Deck::position_at`]).
    pub position: u32,
    pub track_id: u32,
    /// Key of the cover art, for [`crate::Link::art`]; empty when none.
    pub art: String,
    pub track: Option<Arc<Track>>,
    /// The slot the track is on: 2 SD, 3 USB, 4 rekordbox. Not in L1NK's
    /// consumer shape, but in its JSON.
    pub slot: u8,
    /// The player whose media the track is on.
    pub source: u8,
    /// The mixer's on-air flag as the deck reports it.
    pub on_air_flag: bool,
    /// The CDJ-3000's own playhead, ms, when it sent one in the last second.
    /// An addition: L1NK does not read it.
    pub precise: Option<u32>,
    /// Raw play state (status offset 0x7b), as [`crate::PlayState`] names it.
    pub play_state: u8,
    /// The loaded track's type (status offset 0x2a): 1 a rekordbox track,
    /// 2 unanalyzed, 5 an audio CD, 0 nothing.
    pub track_type: u8,
    /// The deck is looping (play state 0x04).
    pub looping: bool,
    /// The playhead's anchor: the last known absolute position in track
    /// milliseconds (a CDJ-3000's precise position, else the start of the
    /// beat the deck is in).
    pub playhead_ms: f64,
    /// When the anchor was known.
    pub playhead_at: Option<Instant>,
    /// Track milliseconds per real millisecond the playhead moves at now:
    /// 1 at 0% pitch, 0 stopped, negative in reverse.
    pub rate: f64,
}

impl Deck {
    /// The playhead at `at`, extrapolated from the last precise position or
    /// beat at the deck's rate. A caller drawing at its own frame rate asks
    /// with its own clock.
    pub fn position_at(&self, at: Instant) -> u32 {
        let Some(anchor_at) = self.playhead_at else {
            return self.playhead_ms.max(0.0).round() as u32;
        };
        let dt = at.saturating_duration_since(anchor_at).as_secs_f64() * 1000.0;
        (self.playhead_ms + self.rate * dt).max(0.0).round() as u32
    }

    /// The raw play state as [`crate::PlayState`], `None` for a value that
    /// is not one.
    pub fn play_state_named(&self) -> Option<crate::PlayState> {
        crate::PlayState::from_raw(self.play_state)
    }
}

/// What a deck has loaded.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub key: String,
    pub bpm: f64,
    /// Seconds.
    pub duration: u32,
    pub cues: Vec<Cue>,
    /// Three bytes for each overview column, each up to 127: its low, mid and
    /// high when the player has a three-band overview, else its red, green
    /// and blue (the same order: rekordbox colors the bass red). The bytes
    /// L1NK serves at `/waveform/{hash}`.
    pub waveform: Vec<u8>,
    /// Beat times in ms, beat 1 first; empty if unavailable.
    pub grid: Vec<u32>,
    /// The scrolling waveform in the encoding of `waveform`: three bands of
    /// each column, `detail_rate` columns for each second of track.
    /// It arrives after the rest of the track; empty until then and when the
    /// player has none.
    pub detail: Vec<u8>,
    /// Columns of `detail` per second: 150, or 0 when there is no detail.
    pub detail_rate: u32,
}

/// Which track: the player whose media it is on, the slot and the id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Key {
    pub slot: u8,
    pub source: u8,
    pub track: u32,
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}/{}", self.source, self.slot, self.track)
    }
}

/// A player's status packet, as L1NK's `ParseStatus` reads it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Status {
    pub bpm: f64,
    pub beat: u32,
    pub beat_in_bar: u8,
    /// A status long enough to carry flags, pitch, tempo and beat.
    pub extended: bool,
    pub master: bool,
    pub model: String,
    pub on_air: bool,
    pub pitch: f64,
    pub play: u8,
    pub player: u8,
    pub playing: bool,
    pub slot: u8,
    pub source: u8,
    pub sync: bool,
    pub track: u32,
    /// The loaded track's type (offset 0x2a): 1 a rekordbox track, 2
    /// unanalyzed, 5 an audio CD, 0 nothing.
    pub track_type: u8,
}

/// A beat packet, as L1NK's `ParseBeat` reads it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Beat {
    pub bpm: f64,
    pub beat_in_bar: u8,
    pub model: String,
    pub pitch: f64,
    pub player: u8,
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}
fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn name(b: &[u8]) -> String {
    let end = b.iter().rposition(|&c| c != 0).map_or(0, |i| i + 1);
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// Raw pitch as a percentage, two decimals: 0 at 0x100000.
pub fn pitch_percent(raw: u32) -> f64 {
    const UNITY: f64 = 0x10_0000 as f64;
    ((raw as f64 - UNITY) * 10000.0 / UNITY).round() / 100.0
}

fn tempo(bpm: f64, pitch: f64) -> f64 {
    bpm * (1.0 + pitch / 100.0)
}

pub fn parse_status(p: &[u8]) -> Option<Status> {
    if p.len() < 0x80 || &p[..10] != MAGIC || p[10] != packet_type::CDJ_STATUS {
        return None;
    }
    let mut s = Status {
        model: name(&p[0x0b..0x1f]),
        play: p[0x7b],
        player: p[0x21],
        slot: p[0x29],
        source: p[0x28],
        track: be32(p, 0x2c),
        track_type: p[0x2a],
        ..Status::default()
    };
    if p.len() < 0xa7 {
        return Some(s);
    }
    let flags = p[0x89];
    s.extended = true;
    s.master = flags & 0x20 != 0;
    s.on_air = flags & 0x08 != 0;
    s.playing = flags & 0x40 != 0;
    s.sync = flags & 0x10 != 0;
    s.pitch = pitch_percent(be32(p, 0x8c));
    let bpm = be16(p, 0x92);
    if bpm != 0xffff {
        s.bpm = bpm as f64 / 100.0;
    }
    let beat = be32(p, 0xa0);
    if beat != 0xffff_ffff {
        s.beat = beat;
        s.beat_in_bar = p[0xa6];
    }
    Some(s)
}

pub fn parse_beat(p: &[u8]) -> Option<Beat> {
    if p.len() < 0x60 || &p[..10] != MAGIC || p[10] != packet_type::BEAT {
        return None;
    }
    Some(Beat {
        bpm: be16(p, 0x5a) as f64 / 100.0,
        beat_in_bar: p[0x5c],
        model: name(&p[0x0b..0x1f]),
        pitch: pitch_percent(be32(p, 0x54)),
        player: p[0x21],
    })
}

/// A track found, or part of one: `partial` when the player gave no whole
/// analysis, so it is asked again a few times.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resolved {
    pub art: String,
    pub partial: bool,
    pub track: Track,
}

#[derive(Debug, Clone)]
struct Held {
    deck: Deck,
    beat_at: Option<Instant>,
    partial: bool,
    precise_at: Option<Instant>,
    seen: Instant,
    since: Option<Instant>,
    status: bool,
}

impl Held {
    fn key(&self) -> Key {
        Key {
            slot: self.deck.slot,
            source: self.deck.source,
            track: self.deck.track_id,
        }
    }

    /// The start of the beat the deck is in, in track milliseconds: on the
    /// grid when the track has one, else the beat at the track's bpm (so an
    /// unanalysed track, and one whose analysis has not arrived, still move).
    fn beat_ms(&self) -> f64 {
        let grid = self.deck.track.as_ref().map_or(&[][..], |t| t.grid.as_slice());
        let bpm = self.deck.track.as_ref().map_or(self.deck.track_bpm, |t| t.bpm);
        f64::from(grid_time(grid, self.deck.beat, bpm))
    }
}

/// The decks. Feed it what is heard; read [`Store::snapshot`].
#[derive(Debug, Default)]
pub struct Store {
    addrs: BTreeMap<u8, Ipv4Addr>,
    /// Tracks whose player is not on the link, already looked for among the
    /// kept copies.
    absent: BTreeSet<Key>,
    /// Tracks shown from the cache: their player did not answer.
    cached: BTreeSet<Key>,
    /// When each device last said it is here.
    heard: BTreeMap<u8, Instant>,
    decks: BTreeMap<u8, Held>,
    failed: BTreeMap<Key, Instant>,
    focus: u8,
    models: BTreeMap<u8, String>,
    /// This host's own device number, once it holds one.
    own: Option<u8>,
    pending: BTreeSet<Key>,
    retries: BTreeMap<Key, (Instant, u32)>,
    /// Each device's type byte from its keep-alive, for its [`Kind`].
    types: BTreeMap<u8, u8>,
    wanted: Vec<(Key, Ipv4Addr)>,
}

impl Store {
    fn deck(&mut self, player: u8, now: Instant) -> &mut Held {
        let d = self.decks.entry(player).or_insert_with(|| Held {
            deck: Deck {
                player,
                ..Deck::default()
            },
            beat_at: None,
            partial: false,
            precise_at: None,
            seen: now,
            since: None,
            status: false,
        });
        d.seen = now;
        if let Some(a) = self.addrs.get(&player) {
            d.deck.address = a.to_string();
        }
        if d.deck.model.is_empty() {
            if let Some(m) = self.models.get(&player) {
                d.deck.model = m.clone();
            }
        }
        d
    }

    /// A device said it is here (a keep-alive).
    pub fn device(
        &mut self,
        number: u8,
        address: Ipv4Addr,
        model: &str,
        device_type: u8,
        now: Instant,
    ) {
        if self.addrs.get(&number) != Some(&address) {
            self.failed.retain(|k, _| k.source != number);
            self.absent.retain(|k| k.source != number);
        }
        self.addrs.insert(number, address);
        self.heard.insert(number, now);
        self.models.insert(number, model.to_string());
        self.types.insert(number, device_type);
        if model == OWN_MODEL {
            self.own = Some(number);
        }
        if let Some(d) = self.decks.get_mut(&number) {
            d.deck.address = address.to_string();
        }
        self.publish(now);
    }

    /// A device is known to be gone (this host giving up its number): its
    /// address is no place to ask any more.
    pub fn forget(&mut self, number: u8, now: Instant) {
        self.addrs.remove(&number);
        self.heard.remove(&number);
        self.models.remove(&number);
        self.types.remove(&number);
        if self.own == Some(number) {
            self.own = None;
        }
        self.failed.retain(|k, _| k.source != number);
        self.publish(now);
    }

    /// Every device heard, by number: what a snapshot and `report` list.
    pub fn devices(&self) -> Vec<Device> {
        self.addrs
            .iter()
            .map(|(&number, &addr)| {
                let model = self.models.get(&number).map_or("", String::as_str);
                let kind = if self.own == Some(number) || model == OWN_MODEL {
                    Kind::Host
                } else {
                    kind_of(self.types.get(&number).copied().unwrap_or(0), number)
                };
                Device {
                    number,
                    name: model.to_string(),
                    address: addr.to_string(),
                    kind,
                }
            })
            .collect()
    }

    /// The address a player announced from, if it has been heard.
    pub fn address_of(&self, player: u8) -> Option<Ipv4Addr> {
        self.addrs.get(&player).copied()
    }

    pub fn beat(&mut self, b: &Beat, now: Instant) {
        if !is_player(b.player) {
            return;
        }
        let d = self.deck(b.player, now);
        if !b.model.is_empty() {
            d.deck.model = b.model.clone();
        }
        let next = d.deck.beat_in_bar % 4 + 1;
        if d.status && d.deck.playing && d.deck.beat != 0 && b.beat_in_bar == next {
            d.deck.beat += 1;
        }
        d.deck.track_bpm = b.bpm;
        d.deck.pitch = b.pitch;
        d.deck.bpm = tempo(b.bpm, b.pitch);
        d.deck.beat_in_bar = b.beat_in_bar;
        d.deck.rate = 1.0 + b.pitch / 100.0;
        d.beat_at = Some(now);
        if !d.status {
            set_playing(d, true, now);
        }
        // A beat is the start of the beat the deck is now in: re-anchor the
        // playhead there unless the CDJ-3000's precise positions hold it.
        if d.precise_at.is_none_or(|at| now - at >= PRECISE_FRESH) {
            d.deck.playhead_ms = d.beat_ms();
            d.deck.playhead_at = Some(now);
        }
        self.publish(now);
    }

    pub fn status(&mut self, st: &Status, now: Instant) {
        if !is_player(st.player) {
            return;
        }
        let d = self.deck(st.player, now);
        if !st.model.is_empty() {
            d.deck.model = st.model.clone();
        }
        d.deck.play_state = st.play;
        d.deck.track_type = st.track_type;
        d.deck.looping = st.play == 0x04;
        let k = Key {
            slot: st.slot,
            source: st.source,
            track: st.track,
        };
        let prev_beat = d.deck.beat;
        if k != d.key() {
            d.deck.slot = st.slot;
            d.deck.source = st.source;
            d.deck.track_id = st.track;
            d.deck.track = None;
            d.deck.art = String::new();
            d.deck.beat = 0;
            d.deck.playhead_ms = 0.0;
            d.deck.playhead_at = Some(now);
            d.deck.rate = 0.0;
            d.beat_at = None;
            d.partial = false;
        }
        let mut playing = st.playing;
        if st.extended {
            d.status = true;
            d.deck.track_bpm = st.bpm;
            d.deck.pitch = st.pitch;
            d.deck.bpm = tempo(st.bpm, st.pitch);
            d.deck.master = st.master;
            d.deck.sync = st.sync;
            d.deck.on_air_flag = st.on_air;
            // A status sent just before a beat arrives just after it.
            let late = st.playing
                && st.beat + 1 == d.deck.beat
                && d.beat_at.is_some_and(|at| now - at < BEAT_LAG);
            if !late {
                d.deck.beat = st.beat;
                if st.beat != 0 {
                    d.deck.beat_in_bar = st.beat_in_bar;
                }
            }
        } else {
            playing = matches!(st.play, 3 | 4 | 7);
        }
        let is_playing = playing && st.track != 0;
        d.deck.rate = if is_playing { 1.0 + st.pitch / 100.0 } else { 0.0 };
        set_playing(d, is_playing, now);
        // A beat jump (a cue, a loop, a needle drop) moves the playhead there
        // at once; without a precise position to say otherwise.
        if d.deck.beat != prev_beat
            && d.deck.beat != 0
            && d.precise_at.is_none_or(|at| now - at >= PRECISE_FRESH)
        {
            d.deck.playhead_ms = d.beat_ms();
            d.deck.playhead_at = Some(now);
        }
        self.publish(now);
    }

    /// A CDJ-3000's precise position packet: where the deck is, to the
    /// millisecond. `nominal_rate` is the pitch the packet carries (track
    /// ms per real ms); a position that has not moved since the last packet
    /// is a deck at rest, so the playhead stops.
    pub fn precise(&mut self, player: u8, position_ms: u32, nominal_rate: f64, now: Instant) {
        if let Some(d) = self.decks.get_mut(&player) {
            let at_rest = d.precise_at.is_some_and(|at| now - at < PRECISE_FRESH)
                && d.deck.precise == Some(position_ms);
            d.deck.rate = if at_rest { 0.0 } else { nominal_rate };
            d.deck.precise = Some(position_ms);
            d.deck.playhead_ms = f64::from(position_ms);
            d.deck.playhead_at = Some(now);
            d.precise_at = Some(now);
            self.publish(now);
        }
    }

    /// Forget decks not heard for ten seconds. Call it every second.
    pub fn expire(&mut self, now: Instant) {
        self.decks.retain(|_, d| now - d.seen < DEVICE_TIMEOUT);
        // a device that stopped announcing is gone: its address is no place
        // to ask for a track any more
        let gone: Vec<u8> = self
            .heard
            .iter()
            .filter(|(_, at)| now - **at >= DEVICE_TIMEOUT)
            .map(|(n, _)| *n)
            .collect();
        for n in gone {
            // this host's own entry is made once, at joining, and stays
            if self.models.get(&n).is_some_and(|m| m == OWN_MODEL) {
                continue;
            }
            self.heard.remove(&n);
            self.addrs.remove(&n);
            self.models.remove(&n);
            self.types.remove(&n);
        }
        for d in self.decks.values_mut() {
            if !d.status && d.deck.playing && d.beat_at.is_none_or(|at| now - at >= BEAT_TIMEOUT) {
                d.deck.playing = false;
            }
            if d.precise_at.is_none_or(|at| now - at >= PRECISE_FRESH) {
                d.deck.precise = None;
            }
        }
        self.publish(now);
    }

    fn infer(&mut self) {
        let flagged = self.decks.values().any(|d| d.deck.on_air_flag);
        for d in self.decks.values_mut() {
            d.deck.on_air = d.deck.playing && (d.deck.on_air_flag || !flagged || !d.status);
            d.deck.audible = if d.deck.on_air { 1.0 } else { 0.0 };
        }
    }

    /// Players from before the CDJ-2000NXS2 never give a whole analysis, so
    /// asking again has a limit.
    fn wants(&self, d: &Held, now: Instant) -> bool {
        let k = d.key();
        if d.deck.track.is_none() {
            return self
                .failed
                .get(&k)
                .is_none_or(|&at| now - at >= RETRY_AFTER);
        }
        let (at, count) = self.retries.get(&k).copied().unzip();
        d.partial
            && count.unwrap_or(0) <= ANALYSIS_RETRIES
            && at.is_none_or(|at: Instant| now - at >= RETRY_AFTER)
    }

    fn retried(&mut self, k: Key, now: Instant) {
        let count = self.retries.get(&k).map_or(0, |r| r.1);
        self.retries.insert(k, (now, count + 1));
    }

    fn resolve(&mut self, now: Instant) {
        let keys: Vec<Key> = self
            .decks
            .values()
            .filter(|d| d.key().track != 0 && self.wants(d, now))
            .map(Held::key)
            .collect();
        for k in keys {
            if self.pending.contains(&k) {
                continue;
            }
            match self.addrs.get(&k.source) {
                Some(&addr) => {
                    self.pending.insert(k);
                    self.wanted.push((k, addr));
                }
                // no such player on the link: the lookup has only the
                // kept copies to go to, says so by this address, and is
                // made once (the player announcing asks it properly)
                None => {
                    if self.absent.insert(k) {
                        self.wanted.push((k, Ipv4Addr::UNSPECIFIED));
                        self.retried(k, now);
                    }
                }
            }
        }
    }

    /// The tracks to look up now, each to be answered with
    /// [`Store::resolved`]. A key is handed out once until it is answered.
    pub fn take_wanted(&mut self) -> Vec<(Key, Ipv4Addr)> {
        std::mem::take(&mut self.wanted)
    }

    /// The answer to a lookup: the track, or `None` when it failed.
    pub fn resolved(&mut self, k: Key, found: Option<Resolved>, now: Instant) {
        self.pending.remove(&k);
        self.cached.remove(&k);
        let Some(r) = found else {
            self.failed.insert(k, now);
            self.retried(k, now);
            return;
        };
        self.failed.remove(&k);
        if r.partial {
            self.retried(k, now);
        } else {
            self.retries.remove(&k);
        }
        let track = Arc::new(r.track);
        for d in self.decks.values_mut() {
            let better = d
                .deck
                .track
                .as_ref()
                .is_none_or(|old| !r.partial || track.cues.len() > old.cues.len());
            if d.key() == k && better {
                d.deck.track = Some(track.clone());
                d.deck.art = r.art.clone();
                d.partial = r.partial;
                // The grid just arrived: the beat's start is knowable now.
                if d.precise_at.is_none_or(|at| now - at >= PRECISE_FRESH) {
                    d.deck.playhead_ms = d.beat_ms();
                    d.deck.playhead_at = Some(now);
                }
            }
        }
        self.publish(now);
    }

    /// The detail waveform of a track already shown: every deck playing it
    /// gets a new track with the detail in.
    pub fn detailed(&mut self, k: Key, detail: Vec<u8>, rate: u32) {
        let mut with: Option<Arc<Track>> = None;
        for d in self.decks.values_mut().filter(|d| d.key() == k) {
            let Some(old) = &d.deck.track else { continue };
            let new = with.get_or_insert_with(|| {
                Arc::new(Track {
                    detail: detail.clone(),
                    detail_rate: rate,
                    ..(**old).clone()
                })
            });
            d.deck.track = Some(new.clone());
        }
    }

    fn publish(&mut self, now: Instant) {
        self.infer();
        self.resolve(now);
        for d in self.decks.values_mut() {
            // The playhead runs from its anchor (the last precise position
            // or beat) at the deck's rate between packets.
            d.deck.position = d.deck.position_at(now);
        }
        self.focus = self.rank();
    }

    fn rank(&self) -> u8 {
        let mut best: Option<&Held> = None;
        for d in self.decks.values().filter(|d| d.deck.on_air) {
            let wins = best.is_none_or(|b| {
                d.deck
                    .audible
                    .total_cmp(&b.deck.audible)
                    .then(d.deck.master.cmp(&b.deck.master))
                    .then(d.since.cmp(&b.since))
                    .is_gt()
            });
            if wins {
                best = Some(d);
            }
        }
        match best {
            Some(d) => d.deck.player,
            None if self.decks.contains_key(&self.focus) => self.focus,
            None => 0,
        }
    }

    /// The track a lookup could only take from the cache: shown, and marked.
    pub fn from_cache(&mut self, k: Key, r: Resolved, now: Instant) {
        self.resolved(k, Some(r), now);
        self.cached.insert(k);
    }

    /// The players the decks name as where their tracks came from. A number
    /// among them is another device's, on the link now or not: its tracks
    /// can only be asked of it.
    pub fn sources(&self) -> BTreeSet<u8> {
        self.decks
            .values()
            .map(Held::key)
            .filter(|k| k.track != 0)
            .map(|k| k.source)
            .collect()
    }

    /// The rekordboxes on the link other than `source`: a rekordbox that
    /// left and came back takes another number, and the tracks loaded from
    /// it still name the old one.
    pub fn other_rekordboxes(&self, source: u8) -> Vec<(u8, Ipv4Addr)> {
        self.addrs
            .iter()
            .filter(|(n, _)| **n != source)
            .filter(|(n, _)| self.models.get(n).is_some_and(|m| m == "rekordbox"))
            .map(|(n, a)| (*n, *a))
            .collect()
    }

    /// The track tempo a deck holding `k` reports; 0 when none does.
    pub fn track_bpm_of(&self, k: Key) -> f64 {
        self.decks
            .values()
            .find(|d| d.key() == k)
            .map_or(0.0, |d| d.deck.track_bpm)
    }

    /// The link as lines of text: the devices announcing, then each deck's
    /// track and where it came from.
    pub fn report(&self, own: Option<u8>) -> Vec<String> {
        let mut out = vec!["DEVICES".to_string()];
        for d in self.devices() {
            if d.kind == Kind::Host {
                continue; // said above, as this device
            }
            out.push(format!("  {:>2}  {}  {}", d.number, d.name, d.address));
        }
        if self.addrs.is_empty() {
            out.push("  none heard".into());
        }
        out.push("DECKS".into());
        for d in self.decks.values() {
            let k = d.key();
            let what = if k.track == 0 {
                "nothing loaded".to_string()
            } else {
                let from = match k.slot {
                    1 => "CD".to_string(),
                    2 => format!("SD of {}", k.source),
                    3 => format!("USB of {}", k.source),
                    4 => format!("rekordbox on {}", k.source),
                    s => format!("slot {s} of {}", k.source),
                };
                let gone = !self.addrs.contains_key(&k.source);
                let state = match &d.deck.track {
                    Some(t) if self.cached.contains(&k) => {
                        format!("{} (kept copy: {} is not answering)", t.title, k.source)
                    }
                    Some(t) => t.title.clone(),
                    None if Some(k.source) == own => {
                        format!("unknown: this device holds number {}", k.source)
                    }
                    None if gone => format!("unknown: {} is not on the link", k.source),
                    None if self.pending.contains(&k) => "asking".to_string(),
                    None => format!("unknown: {} does not answer", k.source),
                };
                format!("{state}\n      {from}, id {}", k.track)
            };
            out.push(format!("  {:>2}  {what}", d.deck.player));
        }
        if self.decks.is_empty() {
            out.push("  none heard".into());
        }
        out
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            decks: self.decks.values().map(|d| d.deck.clone()).collect(),
            focus: self.focus,
            devices: self.devices(),
        }
    }
}

/// Decks are players, numbered 1 to 6. A mixer (33 and up) sends no beats, but
/// a computer on the link can: rekordbox and the like, on 17 and up, send
/// beats at their own tempo with nothing loaded. L1NK lists such a device as
/// a deck, on air for as long as it beats; here it is left out.
fn is_player(number: u8) -> bool {
    (1..=6).contains(&number)
}

fn set_playing(d: &mut Held, playing: bool, now: Instant) {
    if playing && !d.deck.playing {
        d.since = Some(now);
    }
    d.deck.playing = playing;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(player: u8, track: u32, flags: u8, beat: u32) -> Vec<u8> {
        let mut p = vec![0u8; 0xd4];
        p[..10].copy_from_slice(MAGIC);
        p[10] = packet_type::CDJ_STATUS;
        p[0x0b..0x13].copy_from_slice(b"CDJ-3000");
        p[0x21] = player;
        p[0x28] = 3;
        p[0x29] = 2;
        p[0x2c..0x30].copy_from_slice(&track.to_be_bytes());
        p[0x7b] = 3;
        p[0x89] = flags;
        p[0x8c..0x90].copy_from_slice(&0x0010_0000u32.to_be_bytes());
        p[0x92..0x94].copy_from_slice(&12800u16.to_be_bytes());
        p[0xa0..0xa4].copy_from_slice(&beat.to_be_bytes());
        p[0xa6] = ((beat.max(1) - 1) % 4) as u8 + 1;
        p
    }

    fn beat(player: u8, beat_in_bar: u8) -> Beat {
        Beat {
            bpm: 128.0,
            beat_in_bar,
            model: "CDJ-3000".into(),
            pitch: 0.0,
            player,
        }
    }

    const PLAY: u8 = 0x40;
    const MASTER: u8 = 0x20;
    const SYNC: u8 = 0x10;
    const ON_AIR: u8 = 0x08;

    #[test]
    fn status_reads_as_l1nk_reads_it() {
        let mut p = status(4, 665, PLAY | MASTER | ON_AIR, 515);
        p[0x8c..0x90].copy_from_slice(&0x000f_bfb1u32.to_be_bytes());
        p[0x92..0x94].copy_from_slice(&12700u16.to_be_bytes());
        let s = parse_status(&p).unwrap();
        assert_eq!(
            (s.player, s.source, s.slot, s.track, s.play),
            (4, 3, 2, 665, 3)
        );
        assert_eq!(s.model, "CDJ-3000");
        assert!(s.extended && s.playing && s.master && s.on_air && !s.sync);
        assert_eq!((s.beat, s.beat_in_bar), (515, 3));
        assert_eq!(s.pitch, -1.57);
        assert_eq!(s.bpm, 127.0);
        // The tempo L1NK prints for this deck: 125.00609999999999.
        assert_eq!(tempo(s.bpm, s.pitch).to_string(), "125.00609999999999");
        // No beat and no tempo read as zero.
        p[0xa0..0xa4].copy_from_slice(&[0xff; 4]);
        p[0x92..0x94].copy_from_slice(&[0xff; 2]);
        let s = parse_status(&p).unwrap();
        assert_eq!((s.beat, s.beat_in_bar, s.bpm), (0, 0, 0.0));
        // A short status has what is loaded and no more.
        let s = parse_status(&p[..0x80]).unwrap();
        assert!(!s.extended && !s.playing);
        assert_eq!(s.track, 665);
        assert_eq!(parse_status(&p[..0x7f]), None);
    }

    #[test]
    fn beat_reads_tempo_and_pitch() {
        let mut p = vec![0u8; 0x60];
        p[..10].copy_from_slice(MAGIC);
        p[10] = packet_type::BEAT;
        p[0x0b..0x13].copy_from_slice(b"CDJ-3000");
        p[0x21] = 3;
        p[0x54..0x58].copy_from_slice(&0x0010_64c2u32.to_be_bytes());
        p[0x5a..0x5c].copy_from_slice(&12200u16.to_be_bytes());
        p[0x5c] = 3;
        let b = parse_beat(&p).unwrap();
        assert_eq!((b.player, b.beat_in_bar, b.bpm), (3, 3, 122.0));
        assert_eq!(b.pitch, 2.46);
        assert_eq!(parse_beat(&p[..0x5f]), None);
    }

    #[test]
    fn a_deck_is_assembled_from_status_and_beats() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut s = Store::default();
        s.device(3, Ipv4Addr::new(192, 168, 50, 140), "CDJ-3000", 1, t0);
        s.status(&parse_status(&status(3, 3191, PLAY | SYNC, 7)).unwrap(), t0);
        let d = &s.snapshot().decks[0];
        assert_eq!((d.player, d.track_id, d.slot, d.source), (3, 3191, 2, 3));
        assert_eq!(d.address, "192.168.50.140");
        assert!(d.playing && d.sync && !d.master);
        assert_eq!((d.beat, d.beat_in_bar, d.bpm), (7, 3, 128.0));
        // The next beat of the bar counts the beat up before the status does.
        s.beat(&beat(3, 4), t0 + ms(400));
        assert_eq!(s.snapshot().decks[0].beat, 8);
        // A status from just before that beat does not count it back down…
        s.status(
            &parse_status(&status(3, 3191, PLAY, 7)).unwrap(),
            t0 + ms(450),
        );
        assert_eq!(s.snapshot().decks[0].beat, 8);
        assert_eq!(s.snapshot().decks[0].beat_in_bar, 4);
        // …but a later one is believed.
        s.status(
            &parse_status(&status(3, 3191, PLAY, 7)).unwrap(),
            t0 + ms(600),
        );
        assert_eq!(s.snapshot().decks[0].beat, 7);
        // A beat that is not the next of the bar is a jump: left to the status.
        s.beat(&beat(3, 2), t0 + ms(700));
        assert_eq!(s.snapshot().decks[0].beat, 7);
        // A new track clears what was known of the old one.
        s.status(
            &parse_status(&status(3, 12, PLAY, 0xffff_ffff)).unwrap(),
            t0 + ms(800),
        );
        let d = &s.snapshot().decks[0];
        assert_eq!((d.track_id, d.beat, d.position), (12, 0, 0));
        assert!(d.track.is_none());
    }

    #[test]
    fn on_air_follows_the_flag_when_any_deck_has_one() {
        let now = Instant::now();
        let mut s = Store::default();
        s.status(&parse_status(&status(1, 5, PLAY, 1)).unwrap(), now);
        s.status(&parse_status(&status(2, 6, PLAY, 1)).unwrap(), now);
        // No deck is flagged (no DJM on the link): playing is on air.
        assert!(s
            .snapshot()
            .decks
            .iter()
            .all(|d| d.on_air && d.audible == 1.0));
        s.status(&parse_status(&status(2, 6, PLAY | ON_AIR, 1)).unwrap(), now);
        let snap = s.snapshot();
        assert!(!snap.decks[0].on_air && snap.decks[1].on_air);
        assert_eq!(snap.decks[0].audible, 0.0);
        assert_eq!(snap.focus, 2);
        // A flagged deck that is not playing is not on air.
        s.status(&parse_status(&status(2, 6, ON_AIR, 1)).unwrap(), now);
        assert!(!s.snapshot().decks[1].on_air);
        // Nothing on air: the focus stays where it was.
        assert_eq!(s.snapshot().focus, 2);
    }

    #[test]
    fn focus_prefers_master_then_the_latest_to_start() {
        let t0 = Instant::now();
        let later = t0 + Duration::from_secs(5);
        let mut s = Store::default();
        s.status(&parse_status(&status(1, 5, PLAY | ON_AIR, 1)).unwrap(), t0);
        assert_eq!(s.snapshot().focus, 1);
        s.status(
            &parse_status(&status(2, 6, PLAY | ON_AIR, 1)).unwrap(),
            later,
        );
        assert_eq!(s.snapshot().focus, 2);
        s.status(
            &parse_status(&status(1, 5, PLAY | ON_AIR | MASTER, 1)).unwrap(),
            later,
        );
        assert_eq!(s.snapshot().focus, 1);
        // Nothing on air: the focus stays on the last deck that was.
        s.status(&parse_status(&status(1, 5, 0, 1)).unwrap(), later);
        s.status(&parse_status(&status(2, 6, 0, 1)).unwrap(), later);
        assert_eq!(s.snapshot().focus, 2);
        // That deck leaves the link: no focus.
        s.status(
            &parse_status(&status(1, 5, 0, 1)).unwrap(),
            later + Duration::from_secs(9),
        );
        s.expire(later + Duration::from_secs(11));
        assert_eq!(s.snapshot().decks.len(), 1);
        assert_eq!(s.snapshot().focus, 0);
    }

    #[test]
    fn beats_alone_mean_playing_until_they_stop() {
        let t0 = Instant::now();
        let mut s = Store::default();
        s.beat(&beat(4, 1), t0);
        let d = &s.snapshot().decks[0];
        assert!(d.playing && d.on_air);
        assert_eq!((d.beat, d.bpm, d.model.as_str()), (0, 128.0, "CDJ-3000"));
        s.expire(t0 + Duration::from_secs(1));
        assert!(s.snapshot().decks[0].playing);
        s.expire(t0 + Duration::from_secs(3));
        assert!(!s.snapshot().decks[0].playing);
    }

    fn found(cues: usize, partial: bool) -> Resolved {
        Resolved {
            art: "abc".into(),
            partial,
            track: Track {
                title: "Go".into(),
                cues: vec![Cue::default(); cues],
                grid: vec![25, 494, 963],
                ..Track::default()
            },
        }
    }

    #[test]
    fn tracks_are_looked_up_once_and_retried_slowly() {
        let t0 = Instant::now();
        let secs = Duration::from_secs;
        let st = parse_status(&status(4, 665, PLAY, 2)).unwrap();
        let k = Key {
            slot: 2,
            source: 3,
            track: 665,
        };
        let mut s = Store::default();
        // The source player's address is not known yet: only the kept
        // copies can be asked, once.
        s.status(&st, t0);
        assert_eq!(s.take_wanted(), [(k, Ipv4Addr::UNSPECIFIED)]);
        s.status(&st, t0);
        assert!(s.take_wanted().is_empty());
        // Learning the address lets the lookup happen at once.
        let addr = Ipv4Addr::new(192, 168, 50, 140);
        s.device(3, addr, "CDJ-3000", 1, t0 + secs(1));
        assert_eq!(s.take_wanted(), [(k, addr)]);
        // Asked once while the answer is pending.
        s.status(&st, t0 + secs(2));
        assert!(s.take_wanted().is_empty());
        // A failure waits fifteen seconds.
        s.resolved(k, None, t0 + secs(3));
        s.status(&st, t0 + secs(10));
        assert!(s.take_wanted().is_empty());
        s.status(&st, t0 + secs(18));
        assert_eq!(s.take_wanted(), [(k, addr)]);
        // A partial answer shows, and is asked again later.
        s.resolved(k, Some(found(1, true)), t0 + secs(19));
        let d = s.snapshot().decks[0].clone();
        assert_eq!(d.track.as_ref().unwrap().title, "Go");
        assert_eq!((d.art.as_str(), d.position), ("abc", 494));
        s.status(&st, t0 + secs(20));
        assert!(s.take_wanted().is_empty());
        s.status(&st, t0 + secs(40));
        assert_eq!(s.take_wanted(), [(k, addr)]);
        // A partial answer with no more cues does not replace the one shown.
        let mut worse = found(1, true);
        worse.track.title = "worse".into();
        s.resolved(k, Some(worse), t0 + secs(41));
        assert_eq!(s.snapshot().decks[0].track.as_ref().unwrap().title, "Go");
        // Asking again has a limit.
        s.status(&st, t0 + secs(60));
        assert!(s.take_wanted().is_empty());
        // A whole answer replaces a partial one.
        s.resolved(k, Some(found(3, false)), t0 + secs(61));
        assert_eq!(s.snapshot().decks[0].track.as_ref().unwrap().cues.len(), 3);
        s.status(&st, t0 + secs(200));
        assert!(s.take_wanted().is_empty());
        // The position is the start of the beat the deck is in.
        s.status(
            &parse_status(&status(4, 665, PLAY, 3)).unwrap(),
            t0 + secs(201),
        );
        assert_eq!(s.snapshot().decks[0].position, 963);
        s.status(
            &parse_status(&status(4, 665, PLAY, 4)).unwrap(),
            t0 + secs(202),
        );
        assert_eq!(s.snapshot().decks[0].position, 0);
    }

    #[test]
    fn a_deck_names_its_play_state_track_type_and_looping() {
        let t0 = Instant::now();
        let mut s = Store::default();
        let mut p = status(4, 665, PLAY, 2);
        p[0x2a] = 1; // a rekordbox track
        p[0x7b] = 0x04; // looping
        s.status(&parse_status(&p).unwrap(), t0);
        let d = &s.snapshot().decks[0];
        assert_eq!(d.play_state, 0x04);
        assert_eq!(d.track_type, 1);
        assert!(d.looping);
        assert_eq!(d.play_state_named(), Some(crate::PlayState::Looping));
        // The playhead runs from the beat's start at the deck's rate.
        assert_eq!(d.position, d.position_at(t0));
        assert_eq!(
            d.position_at(t0 + Duration::from_millis(200)),
            d.position + 200
        );
    }

    #[test]
    fn only_players_are_decks() {
        let now = Instant::now();
        let mut s = Store::default();
        s.device(41, Ipv4Addr::new(192, 168, 50, 222), "rekordbox", 4, now);
        s.device(33, Ipv4Addr::new(192, 168, 50, 200), "DJM-V10", 3, now);
        s.beat(&beat(41, 1), now);
        s.status(&parse_status(&status(33, 0, PLAY, 1)).unwrap(), now);
        assert!(s.snapshot().decks.is_empty());
        s.beat(&beat(6, 1), now);
        assert_eq!(s.snapshot().decks.len(), 1);
    }

    #[test]
    fn every_device_heard_is_in_the_snapshot() {
        let now = Instant::now();
        let mut s = Store::default();
        s.device(1, Ipv4Addr::new(192, 168, 50, 140), "CDJ-3000", 1, now);
        s.device(33, Ipv4Addr::new(192, 168, 50, 200), "DJM-V10", 3, now);
        s.device(17, Ipv4Addr::new(192, 168, 50, 17), "rekordbox", 4, now);
        s.device(7, Ipv4Addr::new(192, 168, 50, 7), OWN_MODEL, 4, now);
        let devices = s.snapshot().devices;
        let kind = |n: u8| devices.iter().find(|d| d.number == n).unwrap().kind;
        assert_eq!(kind(1), Kind::Player);
        assert_eq!(kind(33), Kind::Mixer);
        assert_eq!(kind(17), Kind::Computer);
        assert_eq!(kind(7), Kind::Host);
        // The host is left out of report's device list (said above).
        let report = s.report(None);
        assert!(report.iter().any(|l| l.contains("DJM-V10")));
        assert!(report.iter().all(|l| !l.contains(OWN_MODEL)));
    }

    #[test]
    fn detail_arrives_after_the_track() {
        let now = Instant::now();
        let mut s = Store::default();
        let k = Key {
            slot: 2,
            source: 3,
            track: 665,
        };
        s.device(3, Ipv4Addr::new(192, 168, 50, 140), "CDJ-3000", 1, now);
        s.status(&parse_status(&status(3, 665, PLAY, 2)).unwrap(), now);
        s.status(&parse_status(&status(4, 665, PLAY, 2)).unwrap(), now);
        s.status(&parse_status(&status(5, 9, PLAY, 2)).unwrap(), now);
        s.detailed(k, vec![1, 2, 3], 150); // nothing shown yet: dropped
        s.resolved(k, Some(found(2, false)), now);
        let before = s.snapshot();
        assert!(before.decks[0].track.as_ref().unwrap().detail.is_empty());
        s.detailed(k, vec![1, 2, 3], 150);
        let after = s.snapshot();
        let (a, b) = (
            after.decks[0].track.as_ref().unwrap(),
            after.decks[1].track.as_ref().unwrap(),
        );
        assert!(Arc::ptr_eq(a, b));
        assert_eq!(
            (a.detail.as_slice(), a.detail_rate),
            (&[1u8, 2, 3][..], 150)
        );
        assert_eq!((a.title.as_str(), a.cues.len()), ("Go", 2));
        assert!(after.decks[2].track.is_none());
        // The snapshot taken before still holds the track it was given.
        assert!(before.decks[0].track.as_ref().unwrap().detail.is_empty());
    }

    #[test]
    fn precise_position_drives_the_position_until_it_goes_stale() {
        let t0 = Instant::now();
        let mut s = Store::default();
        s.precise(4, 100, 1.0, t0); // no deck yet: dropped
        s.status(&parse_status(&status(4, 665, PLAY, 2)).unwrap(), t0);
        s.resolved(
            Key {
                slot: 2,
                source: 3,
                track: 665,
            },
            Some(found(2, false)),
            t0,
        );
        // before any precise packet: the beat's start on the grid
        assert_eq!(s.snapshot().decks[0].position, 494);
        s.precise(4, 118_823, 1.0, t0);
        assert_eq!(s.snapshot().decks[0].precise, Some(118_823));
        assert_eq!(s.snapshot().decks[0].position, 118_823);
        s.status(
            &parse_status(&status(4, 665, PLAY, 2)).unwrap(),
            t0 + Duration::from_secs(2),
        );
        s.expire(t0 + Duration::from_secs(2));
        assert_eq!(s.snapshot().decks[0].precise, None);
        // The playhead keeps running from where the deck last said it was,
        // at its tempo; it no longer snaps back to the beat's start.
        assert_eq!(s.snapshot().decks[0].position, 120_823);
    }

    #[test]
    fn a_track_with_no_grid_moves_by_bpm() {
        let t0 = Instant::now();
        let mut s = Store::default();
        let k = Key {
            slot: 2,
            source: 3,
            track: 665,
        };
        s.status(&parse_status(&status(4, 665, PLAY, 2)).unwrap(), t0);
        let mut plain = found(1, false);
        plain.track.grid = Vec::new();
        plain.track.bpm = 120.0;
        s.resolved(k, Some(plain), t0);
        // no grid: beat 2 at 120 bpm starts 500 ms in, so the playhead moves
        assert_eq!(s.snapshot().decks[0].position, 500);
    }
}
