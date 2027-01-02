//! The droid's own autopilot: a tiny model of csquared's taste, some clever
//! dice, and timing that knows the music. Pure logic, host-testable; the
//! android crate drives it and reports what csquared does.
//!
//! V1Z has its own autopilot (`target/v1z/crates/autopilot`) and it stays
//! pinned and unpatched: this pilot lives beside it and the droid uses it when
//! AUTOPILOT is on. What it decides:
//!
//! - **which scene** — Thompson sampling over the MilkDrop library's folders,
//!   then over the presets in the chosen folder, with a no-repeat bag per
//!   folder and never two folders in a row;
//! - **which cut** — Thompson sampling over the cuts, put on at a drop and
//!   taken off at the next break;
//! - **when** — scene changes land on an 8-bar phrase boundary, never sooner
//!   than 16 bars nor later than 64 after the last change.
//!
//! The **taste** it learns is a few hundred `Beta(yes, no)` counts kept in a
//! plain text file, human-readable and bounded: a count per scene folder, per
//! individual scene and cut that has any evidence, per musical context, plus a
//! tiny transition table of which folder csquared let follow which.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// An 8-bar phrase, in beats (4 beats to the bar).
const PHRASE: u32 = 32;
/// Never change scene more often than every 16 bars (64 beats).
const MIN_GAP: u32 = 64;
/// Never less often than every 64 bars (256 beats).
const MAX_GAP: u32 = 256;
/// The golden ratio's fractional part: the low-discrepancy step.
const PHI: f64 = 0.618_033_988_749_894_9;
/// A Beta count saturates here, so one favourite can never drown the rest.
const MAX_COUNT: u32 = 255;
/// The taste file is bounded: prune the least-evidenced entries to fit.
const MAX_FILE_BYTES: usize = 16 * 1024;
/// The most item entries kept before the size bound prunes further.
const MAX_ITEMS: usize = 1024;
/// With no beat (no deck and no DEVICE), the pilot changes scene this often.
const TIMER_NANOS: u64 = 30_000_000_000;
/// How far ahead of the playhead the co-pilot lays cues, in beats.
const COPILOT_HORIZON: u32 = PHRASE * 4;

/// What the music is doing. Quiet is a break; the rest are the moments V1Z
/// finds on the lead deck's grid, or what the three bands say when only the
/// microphone is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Context {
    Quiet,
    Build,
    Drop,
    Steady,
}

impl Context {
    pub const ALL: [Context; 4] = [
        Context::Quiet,
        Context::Build,
        Context::Drop,
        Context::Steady,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Context::Quiet => "break",
            Context::Build => "build",
            Context::Drop => "drop",
            Context::Steady => "steady",
        }
    }

    /// Parse the taste file's context word.
    fn parse(word: &str) -> Option<Context> {
        match word {
            "quiet" | "break" => Some(Context::Quiet),
            "build" => Some(Context::Build),
            "drop" => Some(Context::Drop),
            "steady" => Some(Context::Steady),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Context::Quiet => "quiet",
            Context::Build => "build",
            Context::Drop => "drop",
            Context::Steady => "steady",
        }
    }

    /// Classify the three bands (low, mid, high, each 0..1) into a context,
    /// for when only the microphone is heard. A loud low band is a drop; a
    /// loud high band is a build; everything quiet is a break; else steady.
    pub fn from_bands(bands: [f32; 3]) -> Context {
        let [low, mid, high] = bands;
        if low < 0.2 && mid < 0.2 && high < 0.2 {
            Context::Quiet
        } else if high > low * 1.5 && high > mid {
            Context::Build
        } else if low > mid && low > high * 0.8 {
            Context::Drop
        } else {
            Context::Steady
        }
    }
}

/// A `Beta(yes, no)` count: the taste's memory of one thing. The counts are
/// the observed `yes` and `no`; sampling draws `Beta(yes + 1, no + 1)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beta {
    pub yes: u32,
    pub no: u32,
}

impl Beta {
    fn note(&mut self, yes: u32, no: u32) {
        self.yes = self.yes.saturating_add(yes).min(MAX_COUNT);
        self.no = self.no.saturating_add(no).min(MAX_COUNT);
    }

    fn evidence(self) -> u32 {
        self.yes + self.no
    }
}

/// SplitMix64's finalizer: avalanche-mixes a seed so neighbouring clocks and
/// tracks land far apart in the generator's state space.
fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The top 53 bits of a state, as a fraction in `[0, 1)`.
fn offset_of(state: u64) -> f64 {
    (state >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

/// The generator: xorshift64* (Vigna), a fast, well-spread 64-bit PRNG, fed
/// through SplitMix64 so the seed (the clock mixed with the track on air, see
/// [`seed`]) avalanches before the first draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // a zero state is a fixed point, so never start there
        Self(splitmix64(seed) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A float in `[0, 1)`, 53 bits.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }
}

/// The seed: the clock mixed with the track on air, so no two nights and no
/// two tracks start alike. The track's bytes are folded by FNV-1a before the
/// clock is mixed in, so the same clock with another track still differs.
pub fn seed(clock: u64, track: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for &b in track.as_bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    splitmix64(clock ^ h)
}

/// The folder a scene lives in: everything before the last `/`. Native scenes
/// live in the folder `native`; a folder-less name is its own folder.
pub fn folder_of(name: &str) -> &str {
    name.rsplit_once('/').map_or(name, |(folder, _)| folder)
}

/// The scene's name without its folder.
pub fn leaf_of(name: &str) -> &str {
    name.rsplit_once('/').map_or(name, |(_, leaf)| leaf)
}

/// Draw from `Beta(alpha, beta)` for Thompson sampling, exact for integer
/// counts via the Gamma representation: `X / (X + Y)` with `X ~ Gamma(alpha)`
/// and `Y ~ Gamma(beta)`, each the sum of `shape` uniforms' negative logs.
fn beta_sample(rng: &mut Rng, yes: u32, no: u32) -> f64 {
    let a = gamma(rng, yes.saturating_add(1).max(1));
    let b = gamma(rng, no.saturating_add(1).max(1));
    a / (a + b)
}

fn gamma(rng: &mut Rng, shape: u32) -> f64 {
    let mut sum = 0.0;
    for _ in 0..shape {
        let u = rng.next_f64().max(f64::MIN_POSITIVE);
        sum += -u.ln();
    }
    sum
}

/// The start of the 8-bar phrase containing `beat` (1-based).
fn phrase_start(beat: u32) -> u32 {
    (beat.saturating_sub(1) / PHRASE) * PHRASE + 1
}

/// A low-discrepancy index into `n` folders at walk step `step`: the golden
/// ratio's fractional multiples, spread so consecutive steps cover the range
/// instead of clustering.
fn golden_index(offset: f64, step: u64, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let u = (offset + step as f64 * PHI).fract();
    (u * n as f64) as usize % n
}

fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
}

/// One thing the pilot chose to do: change the scene, change the cut ("" = cut
/// off), or both in the same frame. `why` is the one line the hub logs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// A scene to load, by full name (`folder/name`).
    pub scene: Option<String>,
    /// A cut to load: `Some(name)`, or `Some("")` to cut off. `None` = no change.
    pub cut: Option<String>,
    pub why: String,
}

/// A cue the co-pilot wants written ahead of the lane's playhead. `beat` is a
/// 1-based grid beat; `scene` is a scene change on the phrase and `cut` a cut
/// on the same beat (`Some("")` = cut off).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedCue {
    pub beat: u32,
    pub scene: String,
    pub cut: Option<String>,
}

/// What the android crate tells the pilot each frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    /// The stable key of the track on air, "" when none (the microphone's tape).
    pub track: String,
    /// 1-based beat, 0 when unknown.
    pub beat: u32,
    pub playing: bool,
    pub context: Context,
    /// The scene and cut on air now ("" = none).
    pub scene: String,
    pub cut: String,
}

/// The learned taste, in a bounded, human-readable plain text form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taste {
    folders: BTreeMap<String, Beta>,
    scenes: BTreeMap<String, Beta>,
    cuts: BTreeMap<String, Beta>,
    contexts: [Beta; 4],
    /// `from -> to` folder pair: how many times csquared let `to` follow `from`.
    edges: BTreeMap<(String, String), u32>,
    /// "Never": csquared put it in the skipped list for good.
    skipped: BTreeSet<String>,
}

impl Taste {
    pub fn folder(&self, folder: &str) -> Option<Beta> {
        self.folders.get(folder).copied()
    }

    pub fn scene(&self, scene: &str) -> Option<Beta> {
        self.scenes.get(scene).copied()
    }

    pub fn cut(&self, cut: &str) -> Option<Beta> {
        self.cuts.get(cut).copied()
    }

    pub fn context(&self, ctx: Context) -> Beta {
        self.contexts[ctx as usize]
    }

    pub fn edge(&self, from: Option<&str>, to: &str) -> u32 {
        from.and_then(|f| self.edges.get(&(f.to_owned(), to.to_owned())))
            .copied()
            .unwrap_or(0)
    }

    pub fn skipped(&self, name: &str) -> bool {
        self.skipped.contains(name)
    }

    fn note_folder(&mut self, folder: &str, yes: u32, no: u32) {
        self.folders
            .entry(folder.to_owned())
            .or_default()
            .note(yes, no);
    }

    fn note_scene(&mut self, scene: &str, yes: u32, no: u32) {
        self.scenes
            .entry(scene.to_owned())
            .or_default()
            .note(yes, no);
    }

    fn note_cut(&mut self, cut: &str, yes: u32, no: u32) {
        self.cuts.entry(cut.to_owned()).or_default().note(yes, no);
    }

    fn note_context(&mut self, ctx: Context, yes: u32, no: u32) {
        self.contexts[ctx as usize].note(yes, no);
    }

    fn note_followed(&mut self, from: &str, to: &str) {
        if !from.is_empty() && !to.is_empty() && from != to {
            let n = self
                .edges
                .entry((from.to_owned(), to.to_owned()))
                .or_default();
            *n = n.saturating_add(1).min(MAX_COUNT);
        }
    }

    fn skip(&mut self, name: &str) {
        if !name.is_empty() {
            self.skipped.insert(name.to_owned());
        }
    }

    fn unskip(&mut self, name: &str) {
        self.skipped.remove(name);
    }

    fn clear_skipped(&mut self) {
        self.skipped.clear();
    }

    /// Drop everything learned.
    pub fn forget(&mut self) {
        *self = Taste::default();
    }

    /// Serialize to the plain text file. Lines, one record each, counts before
    /// the (possibly spaced) name:
    ///
    /// ```text
    /// f <yes> <no> <folder>
    /// s <yes> <no> <scene>
    /// c <yes> <no> <cut>
    /// x <quiet|build|drop|steady> <yes> <no>
    /// > <count> <from> => <to>
    /// ! <name>
    /// ```
    pub fn format(&self) -> String {
        let mut out = String::from(
            "# DEADSH0W pilot taste: Beta(yes, no) counts per folder, scene, cut\n\
             # and context, a tiny folder-transition table, and the never list.\n",
        );
        for (name, b) in &self.folders {
            out.push_str(&format!("f {} {} {name}\n", b.yes, b.no));
        }
        for (name, b) in &self.scenes {
            out.push_str(&format!("s {} {} {name}\n", b.yes, b.no));
        }
        for (name, b) in &self.cuts {
            out.push_str(&format!("c {} {} {name}\n", b.yes, b.no));
        }
        for (ctx, b) in Context::ALL.iter().zip(self.contexts) {
            if b.evidence() > 0 {
                out.push_str(&format!("x {} {} {}\n", ctx.word(), b.yes, b.no));
            }
        }
        for ((from, to), n) in &self.edges {
            out.push_str(&format!("> {n} {from} => {to}\n"));
        }
        for name in &self.skipped {
            out.push_str(&format!("! {name}\n"));
        }
        out
    }

    /// Parse the taste file. Unknown lines are ignored (forward-compatible),
    /// and counts are clamped.
    pub fn parse(text: &str) -> Taste {
        let mut t = Taste::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut words = line.split_whitespace();
            match words.next() {
                Some("f") => {
                    let (Some(yes), Some(no), Some(name)) =
                        (words.next(), words.next(), words.next())
                    else {
                        continue;
                    };
                    let name = line.splitn(4, ' ').nth(3).unwrap_or(name);
                    if let (Ok(yes), Ok(no)) = (yes.parse(), no.parse()) {
                        t.folders.insert(name.to_owned(), Beta { yes, no });
                    }
                }
                Some("s") => {
                    let (Some(yes), Some(no), Some(name)) =
                        (words.next(), words.next(), words.next())
                    else {
                        continue;
                    };
                    let name = line.splitn(4, ' ').nth(3).unwrap_or(name);
                    if let (Ok(yes), Ok(no)) = (yes.parse(), no.parse()) {
                        t.scenes.insert(name.to_owned(), Beta { yes, no });
                    }
                }
                Some("c") => {
                    let (Some(yes), Some(no), Some(name)) =
                        (words.next(), words.next(), words.next())
                    else {
                        continue;
                    };
                    let name = line.splitn(4, ' ').nth(3).unwrap_or(name);
                    if let (Ok(yes), Ok(no)) = (yes.parse(), no.parse()) {
                        t.cuts.insert(name.to_owned(), Beta { yes, no });
                    }
                }
                Some("x") => {
                    let (Some(ctx), Some(yes), Some(no)) =
                        (words.next(), words.next(), words.next())
                    else {
                        continue;
                    };
                    if let (Some(ctx), Ok(yes), Ok(no)) =
                        (Context::parse(ctx), yes.parse(), no.parse())
                    {
                        t.contexts[ctx as usize] = Beta { yes, no };
                    }
                }
                Some(">") => {
                    let rest = line.splitn(3, ' ').nth(2).unwrap_or("");
                    let (Some(count), Some(edge)) =
                        (line.split_whitespace().nth(1), rest.split_once(" => "))
                    else {
                        continue;
                    };
                    let (from, to) = edge;
                    if let Ok(n) = count.parse::<u32>() {
                        t.edges
                            .insert((from.to_owned(), to.to_owned()), n.min(MAX_COUNT));
                    }
                }
                Some("!") => {
                    let name = line.split_once(' ').map(|x| x.1).unwrap_or("").trim();
                    if !name.is_empty() {
                        t.skipped.insert(name.to_owned());
                    }
                }
                _ => {}
            }
        }
        t
    }

    /// Keep the file within [`MAX_FILE_BYTES`]: drop the least-evidenced scene
    /// and cut entries until it fits (folders and edges are few and stay).
    /// Scenes already in the skipped list go first: their Beta is dead weight.
    fn prune(&mut self) {
        while self.format().len() > MAX_FILE_BYTES {
            let scene = self
                .scenes
                .iter()
                .min_by_key(|(n, b)| (self.skipped.contains(*n), b.evidence()))
                .map(|(n, _)| n.clone());
            let cut = self
                .cuts
                .iter()
                .min_by_key(|(_, b)| b.evidence())
                .map(|(n, _)| n.clone());
            match (scene, cut) {
                (Some(s), Some(c)) => {
                    let se = self.scenes.get(&s).map_or(0, |b| b.evidence());
                    let ce = self.cuts.get(&c).map_or(0, |b| b.evidence());
                    if se <= ce {
                        self.scenes.remove(&s);
                    } else {
                        self.cuts.remove(&c);
                    }
                }
                (Some(s), None) => {
                    self.scenes.remove(&s);
                }
                (None, Some(c)) => {
                    self.cuts.remove(&c);
                }
                (None, None) => break,
            }
        }
        // A hard cap on entries, even if each line is tiny.
        while self.scenes.len() + self.cuts.len() > MAX_ITEMS {
            let scene = self.scenes.keys().next().cloned();
            let cut = self.cuts.keys().next().cloned();
            match (scene, cut) {
                (Some(s), _) => {
                    self.scenes.remove(&s);
                }
                (None, Some(c)) => {
                    self.cuts.remove(&c);
                }
                (None, None) => break,
            }
        }
    }
}

/// One scene folder and its presets, with the no-repeat bag.
struct Folder {
    name: String,
    items: Vec<String>,
    /// Indices into `items` not yet played this bag.
    bag: Vec<usize>,
}

/// The pilot itself: taste + dice + timing, driven once a frame by the android
/// crate, which reports csquared's choices back through the signal methods.
pub struct Pilot {
    taste: Taste,
    rng: Rng,
    /// The golden walk's offset, from the seed: where the low-discrepancy
    /// folder walk starts.
    walk_offset: f64,
    walk_step: u64,
    folders: Vec<Folder>,
    cuts: Vec<String>,
    /// Cuts not yet played this bag (indices into `cuts`).
    cut_bag: Vec<usize>,
    /// The track on air (stable key): a change reseeds and resets the timing.
    track: Option<String>,
    /// The scene and folder on air, reconciled from the clock each frame.
    seen_scene: Option<String>,
    last_folder: Option<String>,
    /// The last scene-change boundary and the next scheduled one (beats).
    last_scene_beat: Option<u32>,
    next_scene_beat: Option<u32>,
    current_context: Option<Context>,
    /// The beat of the pilot's last cut change: the next keeps its distance.
    last_cut_beat: Option<u32>,
    /// When the last timer-driven scene change happened (no beat): wall-clock
    /// nanos, the caller's clock.
    last_timer_nanos: Option<u64>,
}

impl Pilot {
    /// Build the pilot for a library of scenes (full names, `folder/name`) and
    /// cuts. `seed` is the clock mixed with the track on air; the taste starts
    /// empty.
    pub fn new(scenes: &[String], cuts: &[String], seed: u64) -> Self {
        let mut folders: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for scene in scenes {
            if !scene.is_empty() {
                folders
                    .entry(folder_of(scene).to_owned())
                    .or_default()
                    .push(scene.clone());
            }
        }
        let mut folders: Vec<Folder> = folders
            .into_iter()
            .map(|(name, mut items)| {
                items.sort();
                items.dedup();
                Folder {
                    name,
                    items,
                    bag: Vec::new(),
                }
            })
            .collect();
        folders.sort_by(|a, b| a.name.cmp(&b.name));
        let rng = Rng::new(seed);
        let walk_offset = offset_of(rng.0);
        Self {
            taste: Taste::default(),
            rng,
            walk_offset,
            walk_step: 0,
            folders,
            cuts: cuts.iter().filter(|c| !c.is_empty()).cloned().collect(),
            cut_bag: Vec::new(),
            track: None,
            seen_scene: None,
            last_folder: None,
            last_scene_beat: None,
            next_scene_beat: None,
            current_context: None,
            last_cut_beat: None,
            last_timer_nanos: None,
        }
    }

    /// Load the taste from `path` (missing or unreadable starts empty) and
    /// build a pilot for `scenes` and `cuts`.
    pub fn from_file(path: &Path, scenes: &[String], cuts: &[String], seed: u64) -> Self {
        let taste = std::fs::read_to_string(path)
            .map(|t| Taste::parse(&t))
            .unwrap_or_default();
        let mut p = Self::new(scenes, cuts, seed);
        p.taste = taste;
        p
    }

    /// Write the taste to `path`, pruned to the size bound.
    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        self.taste.prune();
        std::fs::write(path, self.taste.format()).map_err(|e| e.to_string())
    }

    pub fn taste(&self) -> &Taste {
        &self.taste
    }

    /// Drop everything learned (the PILOT FORGET control).
    pub fn forget(&mut self) {
        self.taste.forget();
        // the bags reshuffle fresh, as if newly learned
        let s = seed(self.rng.0, "forget");
        self.rng = Rng::new(s);
        self.walk_offset = offset_of(self.rng.0);
        self.walk_step = 0;
        self.last_folder = None;
        self.last_timer_nanos = None;
        self.cut_bag.clear();
        for f in &mut self.folders {
            f.bag.clear();
        }
    }

    fn reseed(&mut self, clock: u64, track: &str) {
        let s = seed(clock, track);
        self.rng = Rng::new(s);
        self.walk_offset = offset_of(self.rng.0);
        self.walk_step = 0;
        self.last_timer_nanos = None;
        for f in &mut self.folders {
            f.bag.clear();
        }
        self.cut_bag.clear();
    }

    fn reset_timing(&mut self, beat: u32, ctx: Context) {
        self.last_scene_beat = None;
        self.schedule_from(beat, ctx);
    }

    fn schedule_from(&mut self, anchor: u32, ctx: Context) {
        let start = phrase_start(anchor);
        self.next_scene_beat = Some(start + self.gap_beats(ctx));
    }

    /// The scene-change gap in beats, a phrase multiple in `[MIN_GAP, MAX_GAP]`,
    /// pulled toward the minimum in contexts csquared likes and the maximum in
    /// ones they do not.
    fn gap_beats(&self, ctx: Context) -> u32 {
        let b = self.taste.context(ctx);
        let like = if b.evidence() == 0 {
            0.5
        } else {
            f64::from(b.yes) / f64::from(b.evidence())
        };
        let raw = f64::from(MIN_GAP) + f64::from(MAX_GAP - MIN_GAP) * (1.0 - like);
        (((raw / f64::from(PHRASE)).round() as u32) * PHRASE).clamp(MIN_GAP, MAX_GAP)
    }

    /// Decide this frame's actions. Call once a frame; the android crate acts
    /// on each returned [`Action`] and logs its `why`.
    pub fn step(&mut self, clock: &Clock, now_nanos: u64) -> Vec<Action> {
        // reconcile with what is actually on air (a manual change)
        if !clock.scene.is_empty() && self.seen_scene.as_deref() != Some(clock.scene.as_str()) {
            self.seen_scene = Some(clock.scene.clone());
            self.last_folder = Some(folder_of(&clock.scene).to_owned());
        }
        // a new track: reseed and restart the rotation on its beat
        if self.track.as_deref() != Some(clock.track.as_str()) {
            self.track = Some(clock.track.clone());
            self.reseed(now_nanos, &clock.track);
            self.current_context = Some(clock.context);
            self.last_timer_nanos = None;
            self.reset_timing(clock.beat, clock.context);
            return Vec::new();
        }
        if !clock.playing || clock.beat == 0 {
            // no beat (no deck, no DEVICE): change scene on a timer instead
            return self.timer_decision(clock, now_nanos);
        }
        // a beat is leading again: the timer restarts fresh next time it is needed
        self.last_timer_nanos = None;
        let mut out = Vec::new();
        if let Some(cut) = self.cut_decision(clock.beat, clock.context, &clock.cut) {
            out.push(cut);
        }
        if let Some(scene) = self.scene_decision(clock.beat, clock.context) {
            out.push(scene);
        }
        out
    }

    /// With no beat the scene still changes, on the wall clock. A cut is left
    /// to the context: without a beat the room reads quiet, so the cut stays
    /// off rather than being flickered by an invented drop.
    fn timer_decision(&mut self, clock: &Clock, now_nanos: u64) -> Vec<Action> {
        if self
            .last_timer_nanos
            .is_some_and(|l| now_nanos < l.saturating_add(TIMER_NANOS))
        {
            return Vec::new();
        }
        self.last_timer_nanos = Some(now_nanos);
        let Some((folder, full, draw, fresh)) = self.choose_scene(clock.context) else {
            return Vec::new();
        };
        self.last_folder = Some(folder.clone());
        self.seen_scene = Some(full.clone());
        let leaf = leaf_of(&full);
        let why = format!(
            "{folder}/{leaf} because timer, folder {draw:.2}, {}",
            if fresh { "fresh" } else { "known" }
        );
        vec![Action {
            scene: Some(full),
            cut: None,
            why,
        }]
    }

    fn scene_decision(&mut self, beat: u32, ctx: Context) -> Option<Action> {
        if self.next_scene_beat.is_none() {
            self.schedule_from(beat, ctx);
            return None;
        }
        let next = self.next_scene_beat?;
        if beat < next {
            return None;
        }
        let (folder, full, draw, fresh) = self.choose_scene(ctx)?;
        self.last_folder = Some(folder.clone());
        self.seen_scene = Some(full.clone());
        self.last_scene_beat = Some(next);
        // the next change is a full gap from this boundary, so the cadence
        // never comes sooner than 16 bars nor later than 64
        self.schedule_from(beat, ctx);
        let leaf = leaf_of(&full);
        let why = format!(
            "{folder}/{leaf} because {}, folder {draw:.2}, {}",
            ctx.name(),
            if fresh { "fresh" } else { "known" }
        );
        Some(Action {
            scene: Some(full),
            cut: None,
            why,
        })
    }

    fn cut_decision(&mut self, beat: u32, ctx: Context, current_cut: &str) -> Option<Action> {
        // The context is read from the levels of one frame, and a kick
        // alone swings it into a drop and out again on every beat. A cut
        // change keeps its distance from the last one (16 bars before the
        // next goes on, 8 before one comes off), so the pilot changes cuts
        // at the pace of the music and not of its meters.
        if self.last_cut_beat.is_some_and(|l| beat < l) {
            self.last_cut_beat = None; // the beat ran back: another track
        }
        let since = self.last_cut_beat.map(|l| beat - l);
        if since.is_some_and(|s| s < MIN_GAP / 2) {
            return None;
        }
        let was = self.current_context;
        self.current_context = Some(ctx);
        // into a drop: put a cut on (a fresh one, never the one already on)
        if ctx == Context::Drop && was != Some(Context::Drop) {
            if since.is_some_and(|s| s < MIN_GAP) {
                // too soon: wait here, and take the drop when the time is up
                self.current_context = was;
                return None;
            }
            let name = self.choose_cut(current_cut)?;
            self.last_cut_beat = Some(beat);
            let why = format!("cut {name} because drop");
            return Some(Action {
                scene: None,
                cut: Some(name),
                why,
            });
        }
        // into a break: take it off
        if ctx == Context::Quiet && was != Some(Context::Quiet) && !current_cut.is_empty() {
            self.last_cut_beat = Some(beat);
            return Some(Action {
                scene: None,
                cut: Some(String::new()),
                why: "cut off because break".to_owned(),
            });
        }
        None
    }

    /// Thompson-sample a folder (the taste, transition table included), then an
    /// item in it. Unknown folders are explored by the golden walk so an hour
    /// covers the library instead of clustering.
    fn choose_scene(&mut self, _ctx: Context) -> Option<(String, String, f64, bool)> {
        let (fi, draw) = self.pick_folder()?;
        let full = self.pick_item(fi)?;
        let folder = self.folders[fi].name.clone();
        let fresh = self.taste.scene(&full).is_none_or(|b| b.evidence() == 0);
        Some((folder, full, draw, fresh))
    }

    fn pick_folder(&mut self) -> Option<(usize, f64)> {
        let from = self.last_folder.clone();
        let mut cands: Vec<usize> = (0..self.folders.len())
            .filter(|&i| {
                let f = &self.folders[i];
                !f.items.is_empty()
                    && !self.taste.skipped(&f.name)
                    && Some(f.name.as_str()) != from.as_deref()
            })
            .collect();
        if cands.is_empty() {
            cands = (0..self.folders.len())
                .filter(|&i| {
                    !self.folders[i].items.is_empty() && !self.taste.skipped(&self.folders[i].name)
                })
                .collect();
        }
        if cands.is_empty() {
            return None;
        }
        let any_known = cands.iter().any(|&i| {
            let f = &self.folders[i];
            self.taste.folder(&f.name).is_some_and(|b| b.evidence() > 0)
                || self.taste.edge(from.as_deref(), &f.name) > 0
        });
        if any_known {
            let mut best: Option<(usize, f64)> = None;
            for &i in &cands {
                let draw = self.folder_draw(i);
                if best.is_none_or(|(_, d)| draw > d) {
                    best = Some((i, draw));
                }
            }
            best
        } else {
            // nothing learned yet: walk the unknown folders low-discrepantly
            let n = cands.len();
            let k = golden_index(self.walk_offset, self.walk_step, n);
            self.walk_step += 1;
            let i = cands[k];
            // the "draw" for the log is the walk's own value, not a Beta
            let draw = (self.walk_offset + (self.walk_step - 1) as f64 * PHI).fract();
            Some((i, draw))
        }
    }

    fn folder_draw(&mut self, i: usize) -> f64 {
        let f = &self.folders[i];
        let b = self.taste.folder(&f.name).unwrap_or_default();
        let edge = self.taste.edge(self.last_folder.as_deref(), &f.name);
        // the transition table acts as weak positive evidence: a folder
        // csquared tends to follow this one with is a little more likely now.
        let yes = b.yes.saturating_add(edge);
        let no = b.no;
        if yes + no == 0 {
            self.rng.next_f64()
        } else {
            beta_sample(&mut self.rng, yes + 1, no + 1)
        }
    }

    fn pick_item(&mut self, folder_idx: usize) -> Option<String> {
        if self.folders[folder_idx].bag.is_empty() {
            let n = self.folders[folder_idx].items.len();
            self.folders[folder_idx].bag = (0..n).collect();
            shuffle(&mut self.folders[folder_idx].bag, &mut self.rng);
        }
        let items = &self.folders[folder_idx].items;
        let bag = &self.folders[folder_idx].bag;
        let mut best: Option<(usize, f64)> = None;
        for (pos, &item_idx) in bag.iter().enumerate() {
            let name = &items[item_idx];
            let draw = match self.taste.scene(name) {
                Some(b) if b.evidence() > 0 => beta_sample(&mut self.rng, b.yes + 1, b.no + 1),
                _ => self.rng.next_f64(),
            };
            if best.is_none_or(|(_, d)| draw > d) {
                best = Some((pos, draw));
            }
        }
        let (pos, _) = best?;
        let item_idx = self.folders[folder_idx].bag.remove(pos);
        Some(self.folders[folder_idx].items[item_idx].clone())
    }

    fn choose_cut(&mut self, current: &str) -> Option<String> {
        if self.cuts.is_empty() {
            return None;
        }
        if self.cut_bag.is_empty() {
            self.cut_bag = (0..self.cuts.len()).filter(|&i| !self.taste.skipped(&self.cuts[i])).collect();
            shuffle(&mut self.cut_bag, &mut self.rng);
        }
        let mut best: Option<(usize, f64)> = None;
        for (pos, &idx) in self.cut_bag.iter().enumerate() {
            let name = &self.cuts[idx];
            if name == current || self.taste.skipped(name) {
                continue;
            }
            let draw = match self.taste.cut(name) {
                Some(b) if b.evidence() > 0 => beta_sample(&mut self.rng, b.yes + 1, b.no + 1),
                _ => self.rng.next_f64(),
            };
            if best.is_none_or(|(_, d)| draw > d) {
                best = Some((pos, draw));
            }
        }
        let (pos, _) = best?;
        let idx = self.cut_bag.remove(pos);
        Some(self.cuts[idx].clone())
    }

    /// A cut for RANDOM: any of `cuts` but the one on air and the ones skipped
    /// for good, each as likely as the next. Taste plays no part, and learns
    /// nothing from it.
    pub fn random_cut(&mut self, cuts: &[String], current: &str) -> Option<String> {
        let open: Vec<&String> = cuts
            .iter()
            .filter(|name| !name.is_empty() && *name != current && !self.taste.skipped(name))
            .collect();
        if open.is_empty() {
            return None;
        }
        Some(open[(self.rng.next_u64() % open.len() as u64) as usize].clone())
    }

    /// The cut before or after the one on air in `cuts`' own order (`by` -1 or
    /// 1), going round at the ends and past the ones skipped for good. With
    /// no cut on air, the first or the last.
    pub fn step_cut(&self, cuts: &[String], current: &str, by: isize) -> Option<String> {
        let open: Vec<&String> = cuts
            .iter()
            .filter(|name| !name.is_empty() && !self.taste.skipped(name))
            .collect();
        if open.is_empty() {
            return None;
        }
        let n = open.len() as isize;
        let at = match open.iter().position(|name| *name == current) {
            Some(i) => (i as isize + by).rem_euclid(n),
            None if by < 0 => n - 1,
            None => 0,
        };
        let next = open[at as usize];
        (next != current).then(|| next.clone())
    }

    /// Plan the co-pilot's cues: a scene change at every phrase boundary ahead
    /// of `beat` (up to [`COPILOT_HORIZON`] beats), and a cut on the same
    /// phrase every other phrase, cut off on the one between — a cut at each
    /// moment, cut off after. Beats that already hold a cue are never touched.
    /// The scene and cut are chosen by the same taste model the pilot uses.
    pub fn plan_cues(&mut self, beat: u32, existing: &BTreeSet<u32>) -> Vec<PlannedCue> {
        let mut out = Vec::new();
        // always ahead of the playhead: the first phrase boundary after this one
        let mut p = phrase_start(beat) + PHRASE;
        let end = beat.saturating_add(COPILOT_HORIZON);
        while p <= end {
            if !existing.contains(&p) {
                if let Some((_, full, ..)) = self.choose_scene(Context::Steady) {
                    // a cut on the first moment, cut off after, then on again
                    let cut = if ((p - 1) / PHRASE).is_multiple_of(2) {
                        Some(String::new())
                    } else {
                        self.choose_cut("")
                    };
                    out.push(PlannedCue {
                        beat: p,
                        scene: full,
                        cut,
                    });
                }
            }
            p += PHRASE;
        }
        out
    }

    // --- the signals csquared sends, from the android crate ---

    /// Picked by hand: a strong yes.
    pub fn picked_scene(&mut self, name: &str, ctx: Context) {
        self.taste.note_folder(folder_of(name), 2, 0);
        self.taste.note_scene(name, 2, 0);
        self.taste.note_context(ctx, 1, 0);
    }

    /// Picked a cut by hand: a strong yes.
    pub fn picked_cut(&mut self, name: &str, ctx: Context) {
        self.taste.note_cut(name, 2, 0);
        self.taste.note_context(ctx, 1, 0);
    }

    /// Let a scene play to its natural end: a weak yes.
    pub fn ended_scene(&mut self, name: &str, ctx: Context) {
        self.taste.note_folder(folder_of(name), 1, 0);
        self.taste.note_scene(name, 1, 0);
        self.taste.note_context(ctx, 1, 0);
    }

    /// A cut was left until it was naturally taken off: a weak yes.
    pub fn ended_cut(&mut self, name: &str, ctx: Context) {
        self.taste.note_cut(name, 1, 0);
        self.taste.note_context(ctx, 1, 0);
    }

    /// Skipped with NEXT/RANDOM within a few seconds: a no.
    pub fn skipped_scene(&mut self, name: &str, ctx: Context) {
        self.taste.note_folder(folder_of(name), 0, 1);
        self.taste.note_scene(name, 0, 1);
        self.taste.note_context(ctx, 0, 1);
    }

    /// A cut csquared cut off by hand within a moment: a no.
    pub fn skipped_cut(&mut self, name: &str, ctx: Context) {
        self.taste.note_cut(name, 0, 1);
        self.taste.note_context(ctx, 0, 1);
    }

    /// Put in a cue (observed as the cue firing): a yes.
    pub fn cued_scene(&mut self, name: &str, ctx: Context) {
        self.taste.note_folder(folder_of(name), 1, 0);
        self.taste.note_scene(name, 1, 0);
        self.taste.note_context(ctx, 1, 0);
    }

    /// A cut cue fired: a yes.
    pub fn cued_cut(&mut self, name: &str, ctx: Context) {
        self.taste.note_cut(name, 1, 0);
        self.taste.note_context(ctx, 1, 0);
    }

    /// csquared let one folder follow another (a natural end or a hand pick):
    /// the transition table's entry.
    pub fn scene_followed(&mut self, from: &str, to: &str) {
        self.taste.note_followed(folder_of(from), folder_of(to));
    }

    /// In the skipped list: never.
    pub fn skip_forever(&mut self, name: &str) {
        self.taste.skip(name);
    }

    /// Taken off the skipped list: it may play again.
    pub fn unskip(&mut self, name: &str) {
        self.taste.unskip(name);
    }

    /// The skipped list was cleared: those scenes may play again.
    pub fn unskip_all(&mut self) {
        self.taste.clear_skipped();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenes() -> Vec<String> {
        let mut v = Vec::new();
        for f in ["A", "B", "C", "D"] {
            for i in 0..3 {
                v.push(format!("{f}/s{i}"));
            }
        }
        v.push("native/sandplate".to_owned());
        v
    }

    fn clock(beat: u32, ctx: Context) -> Clock {
        Clock {
            track: "t1".into(),
            beat,
            playing: true,
            context: ctx,
            scene: String::new(),
            cut: String::new(),
        }
    }

    #[test]
    fn random_cut_leaves_the_one_on_air_and_the_skipped() {
        let cuts: Vec<String> = ["", "a", "b", "c"].map(String::from).into();
        let mut p = Pilot::new(&[], &cuts, 7);
        p.skip_forever("c");
        let mut seen = BTreeSet::new();
        for _ in 0..200 {
            seen.insert(p.random_cut(&cuts, "a").unwrap());
        }
        assert_eq!(seen, BTreeSet::from(["b".to_owned()]));
        for _ in 0..200 {
            seen.insert(p.random_cut(&cuts, "").unwrap());
        }
        assert_eq!(seen, BTreeSet::from(["a".to_owned(), "b".to_owned()]));
        p.unskip("c");
        for _ in 0..200 {
            seen.insert(p.random_cut(&cuts, "").unwrap());
        }
        assert_eq!(seen.len(), 3);
        // one cut, and it is on air: nothing to change to
        assert_eq!(p.random_cut(&cuts[..2], "a"), None);
        assert_eq!(p.random_cut(&[], ""), None);
    }

    #[test]
    fn the_autopilot_never_chooses_a_cut_skipped_for_good() {
        let cuts: Vec<String> = ["a", "b", "c"].map(String::from).into();
        let mut p = Pilot::new(&[], &cuts, 7);
        let _ = p.choose_cut("");
        p.skip_forever("c");
        for _ in 0..50 {
            assert_ne!(p.choose_cut("").as_deref(), Some("c"));
        }
        p.skip_forever("a");
        p.skip_forever("b");
        assert_eq!(p.choose_cut(""), None);
    }

    #[test]
    fn step_cut_walks_the_list_round_and_past_the_skipped() {
        let cuts: Vec<String> = ["", "a", "b", "c", "d"].map(String::from).into();
        let mut p = Pilot::new(&[], &cuts, 7);
        p.skip_forever("c");
        let step = |p: &Pilot, at: &str, by| p.step_cut(&cuts, at, by);
        assert_eq!(step(&p, "a", 1).as_deref(), Some("b"));
        assert_eq!(step(&p, "b", 1).as_deref(), Some("d"));
        assert_eq!(step(&p, "d", 1).as_deref(), Some("a"));
        assert_eq!(step(&p, "a", -1).as_deref(), Some("d"));
        // nothing on air: the first, or the last
        assert_eq!(step(&p, "", 1).as_deref(), Some("a"));
        assert_eq!(step(&p, "", -1).as_deref(), Some("d"));
        // a cut that is not in the list any more starts over
        assert_eq!(step(&p, "gone", 1).as_deref(), Some("a"));
        // one cut, and it is on air: nowhere to go
        assert_eq!(p.step_cut(&cuts[..2], "a", 1), None);
        assert_eq!(p.step_cut(&[], "", 1), None);
    }

    #[test]
    fn beta_updates_are_learned() {
        let mut t = Taste::default();
        t.note_folder("A", 2, 0);
        t.note_folder("A", 1, 0);
        t.note_scene("A/s0", 2, 0);
        t.note_cut("gasket", 1, 1);
        t.note_context(Context::Drop, 1, 0);
        assert_eq!(t.folder("A"), Some(Beta { yes: 3, no: 0 }));
        assert_eq!(t.scene("A/s0"), Some(Beta { yes: 2, no: 0 }));
        assert_eq!(t.cut("gasket"), Some(Beta { yes: 1, no: 1 }));
        assert_eq!(t.context(Context::Drop), Beta { yes: 1, no: 0 });
        // counts saturate, never overflow
        for _ in 0..300 {
            t.note_folder("A", 1, 0);
        }
        assert_eq!(t.folder("A").unwrap().yes, MAX_COUNT);
    }

    #[test]
    fn liked_folder_comes_up_more_unknown_still_appears_skipped_never() {
        let mut p = Pilot::new(&scenes(), &["x".into(), "y".into()], 7);
        // "A" is loved, "B" is disliked, "C"/"D"/"native" are unknown,
        // "native" is skipped for good.
        p.picked_scene("A/s0", Context::Steady);
        p.picked_scene("A/s1", Context::Steady);
        p.picked_scene("A/s2", Context::Steady);
        p.skipped_scene("B/s0", Context::Steady);
        p.skipped_scene("B/s1", Context::Steady);
        p.skip_forever("native");
        let mut counts = BTreeMap::<String, u32>::new();
        for _ in 0..10_000 {
            let full = p.choose_scene(Context::Steady).unwrap().1;
            *counts.entry(folder_of(&full).to_owned()).or_default() += 1;
        }
        assert!(
            counts["A"] > counts["B"] * 3,
            "liked folder dominates: {counts:?}"
        );
        assert!(
            counts.contains_key("C") || counts.contains_key("D"),
            "unknown still appears"
        );
        assert!(
            !counts.contains_key("native"),
            "skipped never appears: {counts:?}"
        );
        assert!(counts["B"] > 0, "disliked fades but is never impossible");
    }

    #[test]
    fn no_two_scenes_in_a_row_from_one_folder() {
        let mut p = Pilot::new(&scenes(), &[], 42);
        let mut last = String::new();
        for _ in 0..200 {
            let (folder, full, ..) = p.choose_scene(Context::Steady).unwrap();
            assert_ne!(folder, last, "two in a row from {folder}: {full}");
            last = folder;
        }
    }

    #[test]
    fn no_item_repeats_until_the_folders_bag_is_spent() {
        let scenes: Vec<String> = (0..4).map(|i| format!("A/s{i}")).collect();
        let mut p = Pilot::new(&scenes, &[], 9);
        // A has 4 items; three draws must be distinct, the fourth spends the bag
        let mut seen = Vec::new();
        for _ in 0..4 {
            let (folder, full, ..) = p.choose_scene(Context::Steady).unwrap();
            assert_eq!(folder, "A");
            assert!(
                !seen.contains(&full),
                "repeated {full} before the bag was spent"
            );
            seen.push(full);
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn timing_changes_on_phrase_boundaries_within_cadence() {
        let mut p = Pilot::new(&scenes(), &[], 3);
        // start at beat 1 (a phrase boundary); the first change is at least
        // 16 bars (64 beats) and at most 64 bars (256 beats) later, and lands
        // exactly on an 8-bar phrase boundary.
        let first = p.step(&clock(1, Context::Steady), 0);
        assert!(first.is_empty(), "no change on the first beat");
        let mut changed = 0;
        let mut last_beat = 1;
        for beat in 1..=600 {
            for a in p.step(&clock(beat, Context::Steady), 0) {
                if a.scene.is_some() {
                    assert_eq!((beat - 1) % PHRASE, 0, "changed mid-phrase at beat {beat}");
                    let gap = beat - last_beat;
                    assert!(gap >= MIN_GAP, "too soon: {gap} beats at {beat}");
                    assert!(gap <= MAX_GAP, "too late: {gap} beats at {beat}");
                    last_beat = beat;
                    changed += 1;
                }
            }
        }
        assert!(changed >= 2, "changed {changed} times over 600 beats");
    }

    #[test]
    fn timing_holds_on_an_uneven_grid() {
        // a synthetic grid with uneven beat spacing; the pilot only knows the
        // beat number, so phrase boundaries are still every 32 beats.
        let mut p = Pilot::new(&scenes(), &[], 3);
        let mut changed = Vec::new();
        for beat in [1u32, 5, 33, 65, 97, 129, 161, 193, 225, 257] {
            for a in p.step(&clock(beat, Context::Steady), 0) {
                if a.scene.is_some() {
                    assert_eq!((beat - 1) % PHRASE, 0, "mid-phrase at {beat}");
                    changed.push(beat);
                }
            }
        }
        assert!(!changed.is_empty());
    }

    #[test]
    fn a_drop_puts_a_cut_on_and_a_break_takes_it_off() {
        let mut p = Pilot::new(&scenes(), &["gasket".into(), "plates".into()], 5);
        let mut c = clock(1, Context::Steady);
        assert!(p.step(&c, 0).is_empty());
        c.context = Context::Drop;
        let on = p.step(&c, 0);
        assert_eq!(on.len(), 1);
        let name = on[0].cut.clone().unwrap();
        assert!(!name.is_empty(), "a cut goes on at a drop");
        c.cut = name;
        c.context = Context::Build;
        assert!(p.step(&c, 0).is_empty(), "a build keeps the cut on");
        c.context = Context::Quiet;
        assert!(p.step(&c, 0).is_empty(), "not within 8 bars of going on");
        c.beat += MIN_GAP / 2;
        c.context = Context::Build;
        p.step(&c, 0);
        c.context = Context::Quiet;
        let off: Vec<Action> = p
            .step(&c, 0)
            .into_iter()
            .filter(|a| a.cut.is_some())
            .collect();
        assert_eq!(
            off[0].cut.as_deref(),
            Some(""),
            "the cut comes off at the break"
        );
    }

    #[test]
    fn the_file_round_trips_and_stays_bounded() {
        let mut t = Taste::default();
        t.note_folder("Dancer/Glowsticks Mirror", 3, 1);
        t.note_scene("Dancer/Glowsticks Mirror/glowsticks", 2, 0);
        t.note_cut("gasket", 1, 2);
        t.note_context(Context::Drop, 4, 1);
        t.note_followed("Dancer/Glowsticks Mirror", "native");
        t.skip("strobe");
        let text = t.format();
        let back = Taste::parse(&text);
        assert_eq!(back, t, "round trip");

        // many entries: pruned to the bound, still parses
        let mut big = Taste::default();
        for i in 0..4000 {
            big.note_scene(&format!("F/s{i}"), (i % 3) as u32, (i % 2) as u32);
        }
        big.prune();
        let text = big.format();
        assert!(text.len() <= MAX_FILE_BYTES, "{} bytes", text.len());
        assert!(Taste::parse(&text).scenes.len() <= MAX_ITEMS);
    }

    #[test]
    fn one_hundred_seeds_give_one_hundred_different_first_tens() {
        let scenes = scenes();
        let cuts = vec!["gasket".into(), "plates".into(), "bz".into()];
        let mut sequences = BTreeSet::new();
        for s in 1..=100u64 {
            let mut p = Pilot::new(&scenes, &cuts, s);
            let mut ten = Vec::new();
            let mut beat = 1;
            while ten.len() < 10 {
                for a in p.step(&clock(beat, Context::Steady), s) {
                    if let Some(scene) = a.scene {
                        ten.push(scene);
                    }
                }
                beat += 1;
            }
            sequences.insert(ten);
        }
        assert_eq!(sequences.len(), 100, "two seeds gave the same first ten");
    }

    #[test]
    fn the_generator_spreads_over_a_range() {
        // xorshift64*'s low bits are scrambled; the golden walk over 100
        // folders visits each roughly once per 100 steps, never clustering.
        let offset = (seed(1, "track") >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0);
        let mut hits = vec![0u32; 100];
        for step in 0..1000 {
            hits[golden_index(offset, step, 100)] += 1;
        }
        for &h in &hits {
            assert!(
                (5..=15).contains(&h),
                "a folder was hit {h} times in 1000 steps"
            );
        }
    }

    #[test]
    fn context_from_bands_reads_the_room() {
        assert_eq!(Context::from_bands([0.0, 0.0, 0.0]), Context::Quiet);
        assert_eq!(Context::from_bands([0.2, 0.3, 0.9]), Context::Build);
        assert_eq!(Context::from_bands([0.9, 0.5, 0.4]), Context::Drop);
        assert_eq!(Context::from_bands([0.5, 0.5, 0.5]), Context::Steady);
    }

    fn silent() -> Clock {
        Clock {
            track: "none".into(),
            beat: 0,
            playing: false,
            context: Context::Quiet,
            scene: String::new(),
            cut: String::new(),
        }
    }

    #[test]
    fn the_autopilot_picks_on_a_timer_with_no_beat() {
        let mut p = Pilot::new(&scenes(), &["gasket".into(), "plates".into()], 11);
        let c = silent();
        // settle the track on the first step, then two minutes of fake clock
        assert!(p.step(&c, 0).is_empty());
        let mut picked = 0;
        let mut seen_timer = 0;
        for sec in 1..=120u64 {
            for a in p.step(&c, sec * 1_000_000_000) {
                if a.scene.is_some() {
                    picked += 1;
                    if a.why.contains("timer") {
                        seen_timer += 1;
                    }
                }
            }
        }
        assert!(
            picked >= 2,
            "the pilot made no scene picks over two minutes of no beat"
        );
        assert_eq!(picked, seen_timer, "every no-beat pick is a timer pick");
    }

    #[test]
    fn plan_cues_lays_ahead_on_phrases_and_skips_existing() {
        let mut p = Pilot::new(&scenes(), &["gasket".into(), "plates".into()], 5);
        let mut existing = BTreeSet::new();
        existing.insert(65); // csquared already has a cue here
        let plan = p.plan_cues(1, &existing);
        assert!(!plan.is_empty(), "the co-pilot lays cues ahead");
        for cue in &plan {
            assert_eq!(
                (cue.beat - 1) % PHRASE,
                0,
                "a scene change lands on a phrase"
            );
            assert!(
                !existing.contains(&cue.beat),
                "never sits on a cue csquared placed"
            );
            assert!(!cue.scene.is_empty());
        }
        // the first phrase boundary after beat 1 is beat 33
        assert_eq!(plan[0].beat, 33);
        // a cut on the first moment, cut off after, then on again
        let cut_on = plan
            .iter()
            .find(|c| c.cut.as_deref().is_some_and(|s| !s.is_empty()))
            .unwrap();
        let cut_off = plan.iter().find(|c| c.cut.as_deref() == Some("")).unwrap();
        assert_ne!(cut_on.beat, cut_off.beat);
    }

    #[test]
    fn plan_cues_tops_up_as_the_playhead_advances() {
        let mut p = Pilot::new(&scenes(), &["gasket".into()], 6);
        // beat 1: cues from 33 onward
        let first = p.plan_cues(1, &BTreeSet::new());
        assert_eq!(first[0].beat, 33);
        // the playhead reached 40: the existing cues stay, nothing new overlaps
        let existing: BTreeSet<u32> = first.iter().map(|c| c.beat).collect();
        let again = p.plan_cues(40, &existing);
        for cue in &again {
            assert!(!existing.contains(&cue.beat));
        }
    }

    #[test]
    fn a_kick_swinging_the_context_does_not_change_the_cut_every_beat() {
        let cuts: Vec<String> = vec!["a".into(), "b".into(), "c".into()];
        let mut p = Pilot::new(&[], &cuts, 7);
        let mut changes = 0;
        let mut cut = String::new();
        // 64 bars of a context that is a drop on the beat and steady off it
        for frame in 0..(256 * 4) {
            let beat = 1 + frame / 4;
            let ctx = if frame % 4 == 0 {
                Context::Drop
            } else {
                Context::Steady
            };
            if let Some(a) = p.cut_decision(beat, ctx, &cut) {
                cut = a.cut.unwrap_or_default();
                changes += 1;
            }
        }
        assert!(
            (1..=5).contains(&changes),
            "{changes} cut changes in 64 bars"
        );
    }
}
