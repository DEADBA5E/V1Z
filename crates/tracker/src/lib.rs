//! The DEADSH0W tracker: the touch UI of the visuals operator.
//!
//! It shows what is coming on the decks (the focused deck's waveform, beat
//! grid and rekordbox cues scrolling under a fixed playhead) and lets the
//! operator drop renderer cues on the grid. The host owns the window, the
//! painter, the touch input and all data; this crate owns the egui code and
//! the cue logic. There is no keyboard: everything is taps, drags and lists.
//!
//! Per frame the host calls [`Tracker::due_at`] then [`Tracker::ui`].

pub mod logic;
pub mod manager;
pub mod store;
pub mod sync;
mod ui;
pub mod wire;

use logic::{Grid, Playhead};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How many scene pictures the tracker's texture cache keeps before the ones
/// off screen are let go. Cuts are never evicted: there are few.
pub const SCENE_THUMBS: usize = 240;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deck {
    pub player: u32,
    pub playing: bool,
    pub master: bool,
    pub on_air: bool,
    /// Effective bpm, pitch applied.
    pub bpm: f32,
    pub beat_in_bar: u32,
    pub title: String,
    pub artist: String,
    pub key: String,
    /// The microphone, not a player: it has no number, it is drawn as a microphone.
    pub mic: bool,
}

/// A rekordbox hot cue or memory cue.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotCue {
    pub time_ms: u32,
    /// 1-based grid beat, 0 when unknown.
    pub beat: u32,
    /// "A".. or "" for a memory cue.
    pub hot: String,
    pub name: String,
    /// "#rrggbb" or "".
    pub color: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    pub decks: Vec<Deck>,
    /// Player number shown in the lane.
    pub focus: u32,
    /// Stable key of the focused track, "" when none. Cues are stored per track.
    pub track: String,
    /// Whole-track waveform, evenly spaced over the duration.
    pub columns: Vec<[u8; 3]>,
    /// The detailed waveform over the same duration (about 150 columns a
    /// second), empty until the deck has sent it; drawn in place of `columns`.
    pub detail: Vec<[u8; 3]>,
    /// The track's beat grid: the time of each beat in ms, beat 1 first.
    /// Empty when unknown; then the grid is derived from the cues and playhead.
    pub grid: Vec<u32>,
    pub duration_ms: u32,
    pub hot: Vec<HotCue>,
    pub position_ms: u32,
    /// 1-based beat number at the position, 0 when unknown.
    pub beat: u32,
    pub playing: bool,
    /// Playback rate multiplier, 1.0417 = +4.17%.
    pub tempo: f32,
    /// Effective bpm of the focused deck.
    pub bpm: f32,
    /// The lane shows a live input, not a track: its tempo is set by hand
    /// (the host takes `live.slower`, `live.faster` and `live.tap`).
    pub live: bool,
    /// The microphone's tape, when the lane is the live input: how many of
    /// `detail`'s columns have been heard (the rest are silence), and the
    /// tape's grid version, which changes when the tape starts over or its
    /// grid is re-laid. Both stay 0 for a track read from a deck.
    pub tape: u32,
    pub tape_grid: u64,
    /// Current preset name, display only.
    pub preset: String,
    pub cut: String,
    pub cuts: Vec<String>,
    /// The preset library names (can be hundreds).
    pub presets: Vec<String>,
    /// The newest warning or error, one line, for the header.
    pub status: String,
    /// A small picture of each cut and scene, by name, for the drawer.
    #[serde(skip)]
    pub thumbs: Vec<Thumb>,
    /// The renderer's switches, levels and choices, for the drawer.
    pub controls: Vec<Control>,
    /// The lights lane is on: its cues can be dropped and fire. The host
    /// keeps this (a LIGHTS LANE switch); off, the lane is not drawn, the
    /// other lanes take its room, and the lights cues stay stored but do
    /// not fire.
    pub lights: bool,
    /// The host's own battery, when it has one and has read it. The header
    /// says it loudly while it is not charging: a show run on the battery
    /// ends when it does.
    pub battery: Option<Battery>,
}

/// How full the host's battery is, and whether it is being fed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Battery {
    /// 0 to 100.
    pub percent: u8,
    pub charging: bool,
}

/// A cut's or scene's picture: RGBA8, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    pub name: String,
    pub size: [usize; 2],
    pub rgba: std::sync::Arc<Vec<u8>>,
}

/// One of the renderer's controls, as the drawer shows it. The tracker does
/// not know what a key means: it shows the value and hands back the change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    pub key: String,
    pub label: String,
    pub value: Setting,
    /// The choices of a `Setting::Pick`.
    pub options: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Setting {
    /// A button: do it now.
    Press,
    On(bool),
    /// 0 to 1.
    Level(f32),
    Pick(String),
    /// A QR code to show (the label is its caption): its side in modules and
    /// each module dark or not. A side of 0 is a caption alone.
    Code {
        side: u16,
        dark: Vec<bool>,
    },
    /// A line typed on a keyboard, sent when it is entered: shown only where
    /// there is one (a browser), never on the droid.
    Text(String),
    /// A whole number stepped with - and + buttons, never a keyboard.
    Stepper {
        value: u16,
        min: u16,
        max: u16,
        step: u16,
    },
}

/// The lights' settings, as one small file in the app's storage: whether the
/// lights lane is on, the fixture's DMX start address, the Art-Net universe,
/// and whether the USB adapter sends the frame. The host keeps the file; the
/// tracker only reads the lane, as a bool on the model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lights {
    /// The lights lane's switch. `None` (the default): on only while lights
    /// are in use — a DMX adapter is connected or Art-Net is on.
    pub lane: Option<bool>,
    /// The fixture's DMX start address, 1..=512.
    pub address: u16,
    /// The Art-Net universe, 0..=15.
    pub universe: u16,
    /// The USB DMX adapter sends the frame.
    pub usb: bool,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            lane: None,
            address: 1,
            universe: 0,
            usb: true,
        }
    }
}

impl Lights {
    /// The values the hardware takes: the address in 1..=512, the universe
    /// in 0..=15.
    pub fn clamped(mut self) -> Self {
        self.address = self.address.clamp(1, 512);
        self.universe = self.universe.min(15);
        self
    }

    /// The lights lane is on: the switch, or, unset, whether lights are in use.
    pub fn lane_on(&self, lights_in_use: bool) -> bool {
        self.lane.unwrap_or(lights_in_use)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CueAction {
    PresetNext,
    PresetRandom,
    /// A named preset from the library.
    Preset(String),
    /// A named cut; "" = cut off.
    Cut(String),
    Blackout,
    /// Advance the rig's scene (NEXT LOOK).
    NextLook,
    /// A named scene of the rig, 1-based: LOOK 1..6.
    Look(u8),
    StrobeOn,
    StrobeOff,
    /// Dark: the lights go out and stay out (LIGHTS OFF).
    LightsOff,
    /// Back to lit at the level and look being held (LIGHTS ON).
    LightsOn,
    /// Back to changing with the visuals (FOLLOW), the default.
    Follow,
}

/// How the outgoing cut gives way to the incoming one. A cue may carry one
/// of its own; when it does not, the drawer's setting is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transition {
    /// Hard, on the beat.
    Cut,
    /// Crossfade.
    Fade,
    /// Out to nothing, then in.
    Dip,
    /// A soft edge, left to right.
    Wipe,
    /// A circle opening from the centre.
    Iris,
    /// Incoming under a one-beat white-to-clear burst, for drops.
    Flash,
}

impl Transition {
    /// The choices, as the drawer and the page name them.
    pub const OPTIONS: [&'static str; 6] = ["cut", "fade", "dip", "wipe", "iris", "flash"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Fade => "fade",
            Self::Dip => "dip",
            Self::Wipe => "wipe",
            Self::Iris => "iris",
            Self::Flash => "flash",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "cut" => Some(Self::Cut),
            "fade" => Some(Self::Fade),
            "dip" => Some(Self::Dip),
            "wipe" => Some(Self::Wipe),
            "iris" => Some(Self::Iris),
            "flash" => Some(Self::Flash),
            _ => None,
        }
    }
}

/// The six looks of V1Z's rig, in the rig's scene order (LOOK 1 = scene 0).
pub const LOOKS: [&str; 6] = ["GLOW", "BEAMS", "BALL", "TRADE", "UV", "FULL"];

/// The short name of a look, for the sheet ("BALL" for LOOK 3).
pub fn look_name(look: u8) -> &'static str {
    match look {
        1..=6 => LOOKS[(look - 1) as usize],
        _ => "LOOK",
    }
}

impl CueAction {
    /// Cuts have a lane of their own.
    pub fn is_cut(&self) -> bool {
        matches!(self, Self::Cut(_))
    }

    /// The lights have a lane of their own.
    pub fn is_lights(&self) -> bool {
        matches!(
            self,
            Self::NextLook
                | Self::Look(_)
                | Self::StrobeOn
                | Self::StrobeOff
                | Self::LightsOff
                | Self::LightsOn
                | Self::Follow
        )
    }

    /// Short label, as shown on a chip.
    pub fn label(&self) -> String {
        match self {
            Self::PresetNext => "NEXT".into(),
            Self::PresetRandom => "RANDOM".into(),
            Self::Preset(name) => preset_name(name).to_owned(),
            Self::Cut(name) if name.is_empty() => "CUT OFF".into(),
            Self::Cut(name) => format!("CUT {name}"),
            Self::Blackout => "BLACKOUT".into(),
            Self::NextLook => "NEXT LOOK".into(),
            Self::Look(n) => format!("LOOK {n}"),
            Self::StrobeOn => "STROBE ON".into(),
            Self::StrobeOff => "STROBE OFF".into(),
            Self::LightsOff => "LIGHTS OFF".into(),
            Self::LightsOn => "LIGHTS ON".into(),
            Self::Follow => "FOLLOW".into(),
        }
    }
}

/// A preset path as a person reads it: no folder, no `.milk`.
pub fn preset_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".milk").unwrap_or(name)
}

/// A cue that fired, with the transition its cut half carries (if any).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fired {
    pub action: CueAction,
    pub transition: Option<Transition>,
}

/// A renderer cue. `beat` is the 1-based grid beat; its time derives from the grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cue {
    pub id: u64,
    pub beat: u32,
    pub action: CueAction,
    /// On a V1Z cue, the cut it switches to on the same beat ("" = cut off):
    /// a cue on both lines. Always `None` when `action` is itself a cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<String>,
    /// The transition this cue's cut change uses; `None` = the drawer's setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<Transition>,
    /// Laid by the co-pilot, not csquared: drawn with a different outline and
    /// removed when the co-pilot is switched off — unless csquared has edited
    /// it, which makes it theirs (`copilot` cleared).
    #[serde(default)]
    pub copilot: bool,
}

/// The line a cue acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    V1z,
    Cuts,
    Both,
    Lights,
}

impl Cue {
    pub fn scope(&self) -> Scope {
        if self.action.is_lights() {
            Scope::Lights
        } else {
            match (self.action.is_cut(), &self.cut) {
                (true, _) => Scope::Cuts,
                (false, Some(_)) => Scope::Both,
                (false, None) => Scope::V1z,
            }
        }
    }

    /// Everything the cue does, V1Z first.
    pub fn actions(&self) -> Vec<CueAction> {
        self.fired().into_iter().map(|f| f.action).collect()
    }

    /// Everything the cue does, each with the transition its cut half carries.
    /// Only a cut action (or a V1Z cue's cut half) carries the cue's transition.
    pub fn fired(&self) -> Vec<Fired> {
        let mut all = vec![Fired {
            action: self.action.clone(),
            transition: self.action.is_cut().then_some(self.transition).flatten(),
        }];
        // the cut half joins a V1Z cue, never a cut or a lights cue
        if !self.action.is_cut() && !self.action.is_lights() {
            if let Some(cut) = &self.cut {
                all.push(Fired {
                    action: CueAction::Cut(cut.clone()),
                    transition: self.transition,
                });
            }
        }
        // BLACKOUT ALL (blackout + cut off) also takes the lights dark.
        if self.action == CueAction::Blackout && self.cut.as_deref() == Some("") {
            all.push(Fired {
                action: CueAction::LightsOff,
                transition: None,
            });
        }
        all
    }

    /// Short label, as shown on a chip.
    pub fn label(&self) -> String {
        match (&self.action, self.scope(), self.cut.as_deref()) {
            (CueAction::Blackout, Scope::Both, Some("")) => "BLACKOUT ALL".into(),
            (a, Scope::Both, Some("")) => format!("{} + CUT OFF", a.label()),
            (a, Scope::Both, Some(cut)) => format!("{} + {cut}", a.label()),
            (a, ..) => a.label(),
        }
    }
}

/// A track's cues and delay, as two trackers pass them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub track: String,
    pub cues: Vec<Cue>,
    #[serde(default)]
    pub delay_ms: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Intent {
    /// Show this player in the lane.
    Focus(u32),
    /// Do this now (the sheet's FIRE NOW).
    Fire(CueAction),
    /// Set this control (the drawer), by its key.
    Set(String, Setting),
    /// The pictures the tracker has room to show and does not have: scenes
    /// by name. The host sends each as a [`Thumb`] when it can.
    Thumbs(Vec<String>),
    /// Fire a whole look: the scene on air, the cut on air, the cut text and
    /// the drawer's settings, by the look's name. The manager (a browser)
    /// sends this; the droid looks the look up and applies it.
    FireLook(String),
}

pub struct Tracker {
    store: Option<PathBuf>,
    track: String,
    focus: u32,
    cues: Vec<Cue>,
    next_id: u64,
    selected: Option<u64>,
    last_action: CueAction,
    /// The cut the next tap in the cuts lane drops.
    last_cut: Option<String>,
    /// The lights action the next tap in the lights lane drops.
    last_lights: CueAction,
    /// Whether the lights lane is on (the host's LIGHTS LANE switch): off,
    /// lights cues are not drawn, dropped or fired, but stay stored.
    lights: bool,
    /// The focused track's delay in ms, saved with its cues: its grid, and
    /// so every cue on it, lands this much later (earlier when negative).
    delay_ms: i32,
    // grid
    grid: Option<Grid>,
    anchor: Option<f64>,
    beat_len: Option<f64>,
    // crossing detection
    last_pos: Option<f64>,
    /// The wall clock (seconds) at the last `due_at` crossing check: a big
    /// step in it says the render loop stalled, not that the deck sought.
    last_now: Option<f64>,
    // view
    head: Playhead,
    live: bool,
    view_ms: f64,
    zoom: Option<f32>,
    drag: Option<ui::ChipDrag>,
    /// The cue the sheet is open on, and for how many frames.
    sheet_for: Option<(u64, u8)>,
    /// There is a keyboard here (a browser): `Setting::Text` controls show.
    pub keyboard: bool,
    /// What is being typed into each of them, by key.
    typing: std::collections::BTreeMap<String, String>,
    /// The controls drawer is open.
    drawer: bool,
    /// Only the drawers are drawn, over everything below the header: the
    /// lanes are left out (the web controller at /play).
    drawers_only: bool,
    /// The cut previews as egui holds them, by name.
    thumbs: std::collections::HashMap<String, egui::TextureHandle>,
    drawer_seen_selected: Option<u64>,
    /// The drawer's page.
    tab: ui::Tab,
    /// The folder of scenes the drawer shows, and every folder there is
    /// (found once per preset list, by its length).
    scene_dir: String,
    scene_dirs: (usize, Vec<String>),
    /// A folder is open, showing its scenes; closed, the folders show.
    scene_open: bool,
    /// How much of the lane the drawer takes, as a fraction: portrait, landscape.
    drawer_size: [f32; 2],
    /// Where the output preview was last drawn, in points.
    preview_at: Option<egui::Rect>,
}

impl Tracker {
    /// `store` is the directory where cues are saved, one JSON file per track
    /// key; `None` keeps them in memory only.
    pub fn new(store: Option<PathBuf>) -> Self {
        Self {
            store,
            track: String::new(),
            focus: 0,
            cues: Vec::new(),
            next_id: 1,
            selected: None,
            last_action: CueAction::PresetNext,
            last_cut: None,
            last_lights: CueAction::Follow,
            lights: true,
            delay_ms: 0,
            grid: None,
            anchor: None,
            beat_len: None,
            last_pos: None,
            last_now: None,
            head: Playhead::default(),
            live: true,
            view_ms: 0.0,
            zoom: None,
            drag: None,
            sheet_for: None,
            keyboard: false,
            typing: Default::default(),
            drawer: false,
            drawers_only: false,
            thumbs: Default::default(),
            drawer_seen_selected: None,
            preview_at: None,
            tab: ui::Tab::Mix,
            scene_dir: String::new(),
            scene_dirs: (usize::MAX, Vec::new()),
            scene_open: true,
            drawer_size: [0.62, 0.42],
        }
    }

    /// Draw the whole screen and take the touches. Returns what the operator asked for.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        preview: Option<egui::TextureId>,
        now: f64,
    ) -> Vec<Intent> {
        self.sync(model);
        ui::draw(self, ctx, model, preview, now)
    }

    /// Where the output preview is on screen, in points, less the strip that
    /// names the preset: a host with a picture of its own (a browser's video)
    /// lays it there.
    pub fn preview_rect(&self) -> Option<egui::Rect> {
        self.preview_at
    }

    /// A number that changes whenever the focused track's cues or delay do:
    /// two trackers showing the same track agree on it when they hold the same.
    pub fn stamp(&self) -> u64 {
        hash_stamp(&self.track, &self.cues, self.delay_ms)
    }

    /// The focused track, its cues and its delay, to hand to another tracker.
    pub fn export(&self) -> Sheet {
        Sheet {
            track: self.track.clone(),
            cues: self.cues.clone(),
            delay_ms: self.delay_ms,
        }
    }

    /// Take another tracker's cues and delay for the track on screen, and
    /// keep them. One for another track is not ours to hold: `false`.
    pub fn import(&mut self, sheet: Sheet) -> bool {
        if sheet.track != self.track || self.track.is_empty() {
            return false;
        }
        self.cues = sheet.cues;
        self.cues.sort_by_key(|c| (c.beat, c.id));
        self.delay_ms = sheet.delay_ms.clamp(-500, 500);
        self.next_id = self.cues.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        if self
            .selected
            .is_some_and(|id| !self.cues.iter().any(|c| c.id == id))
        {
            self.selected = None;
        }
        self.commit();
        true
    }

    /// The cues whose beat the focused deck's playhead crossed since the last
    /// call, while playing. Each fires once per crossing; a seek backwards
    /// re-arms; a jump forward of more than two beats fires nothing.
    pub fn due(&mut self, model: &Model) -> Vec<CueAction> {
        self.due_fired(model)
            .into_iter()
            .map(|f| f.action)
            .collect()
    }

    /// As [`Tracker::due`], each with the transition its cut half carries.
    pub fn due_fired(&mut self, model: &Model) -> Vec<Fired> {
        self.sync(model);
        // `due` has no wall clock: a later `due_at` starts its stall clock anew.
        self.last_now = None;
        self.crossed(model, f64::from(model.position_ms), false)
    }

    /// As [`Tracker::due`], on the playhead carried between the deck's
    /// reports to `now` (seconds on the caller's clock, the one `ui` gets):
    /// a cue fires to the millisecond, not at the next report. A forward jump
    /// is read as a seek and fires nothing, unless the wall clock also jumped
    /// (a stalled render loop): then the deck played through it and the cues
    /// crossed inside fire late, once.
    pub fn due_at(&mut self, model: &Model, now: f64) -> Vec<CueAction> {
        self.due_at_fired(model, now)
            .into_iter()
            .map(|f| f.action)
            .collect()
    }

    /// As [`Tracker::due_at`], each with the transition its cut half carries.
    pub fn due_at_fired(&mut self, model: &Model, now: f64) -> Vec<Fired> {
        self.sync(model);
        self.head
            .feed(model.position_ms, model.playing, model.tempo, now);
        let cur = self.head.at(now);
        let stalled = self.last_now.is_some_and(|p| now - p >= logic::STALL_S);
        self.last_now = Some(now);
        self.crossed(model, cur, stalled)
    }

    /// Read the track's cues and delay from the store again: another tracker
    /// (the lane's) may have changed them. The playhead is kept.
    pub fn reload(&mut self) {
        if let (Some(dir), false) = (&self.store, self.track.is_empty()) {
            (self.cues, self.delay_ms) = store::load_all(dir, &self.track);
            self.next_id = self.cues.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        }
    }

    /// The focused track's delay in ms.
    pub fn delay_ms(&self) -> i32 {
        self.delay_ms
    }

    /// Move the focused track's grid later (or earlier) by `by` ms, and keep it.
    pub fn nudge_delay(&mut self, by: i32) {
        if !self.track.is_empty() {
            self.delay_ms = (self.delay_ms + by).clamp(-500, 500);
            self.commit();
        }
    }

    fn crossed(&mut self, model: &Model, cur: f64, stalled: bool) -> Vec<Fired> {
        let prev = self.last_pos.replace(cur);
        match (prev, self.grid.as_ref()) {
            (Some(prev), Some(grid)) if model.playing => {
                due_cues(&self.cues, grid, prev, cur, stalled, self.lights)
            }
            _ => Vec::new(),
        }
    }

    /// The cues of the focused track, sorted by beat.
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// The beat grid of the focused track, when its tempo is known.
    pub fn grid(&self) -> Option<Grid> {
        self.grid.clone()
    }

    pub fn selected(&self) -> Option<u64> {
        self.selected
    }

    /// Select a cue (opens the sheet) or clear the selection.
    pub fn select(&mut self, id: Option<u64>) {
        self.selected = id.filter(|id| self.cues.iter().any(|c| c.id == *id));
    }

    /// Drop a cue on a beat. Returns its id; `None` when no track is loaded.
    pub fn add_cue(&mut self, beat: u32, action: CueAction) -> Option<u64> {
        if self.track.is_empty() {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.cues.push(Cue {
            id,
            beat: beat.max(1),
            action,
            cut: None,
            transition: None,
            copilot: false,
        });
        self.commit();
        Some(id)
    }

    pub fn remove_cue(&mut self, id: u64) {
        self.cues.retain(|c| c.id != id);
        if self.selected == Some(id) {
            self.selected = None;
        }
        self.commit();
    }

    /// Drop a cue the co-pilot laid, marked as its own (a different outline).
    /// Returns its id; `None` when no track is loaded.
    pub fn add_copilot_cue(
        &mut self,
        beat: u32,
        action: CueAction,
        cut: Option<String>,
    ) -> Option<u64> {
        if self.track.is_empty() {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.cues.push(Cue {
            id,
            beat: beat.max(1),
            action,
            cut,
            transition: None,
            copilot: true,
        });
        self.commit();
        Some(id)
    }

    /// Remove the co-pilot's untouched cues (still marked as its own). Cues
    /// csquared has edited are theirs and stay.
    pub fn remove_copilot_cues(&mut self) {
        let before = self.cues.len();
        self.cues.retain(|c| !c.copilot);
        if self.cues.len() != before {
            self.selected = None;
            self.commit();
        }
    }

    /// Follow the playhead (true) or hold the view where it is (false).
    pub fn set_live(&mut self, live: bool) {
        self.live = live;
    }

    /// Draw only the drawers, filling everything below the header: the same
    /// menus as the tracker's, with no lanes.
    pub fn set_drawers_only(&mut self, on: bool) {
        self.drawers_only = on;
    }

    /// Open or close the controls drawer (the MIX drawer).
    pub fn set_drawer(&mut self, open: bool) {
        self.drawer = open;
    }

    /// A cue for editing: touching it makes it csquared's own, so a co-pilot
    /// cue that csquared moves or re-points is no longer removed with the rest.
    fn cue_mut(&mut self, id: u64) -> Option<&mut Cue> {
        let mut cue = self.cues.iter_mut().find(|c| c.id == id);
        if let Some(c) = &mut cue {
            c.copilot = false;
        }
        cue
    }

    /// Sort and save: the end of every edit.
    fn commit(&mut self) {
        self.cues.sort_by_key(|c| (c.beat, c.id));
        if let (Some(dir), false) = (&self.store, self.track.is_empty()) {
            if let Err(e) = store::save_all(dir, &self.track, &self.cues, self.delay_ms) {
                eprintln!("tracker: saving cues for {:?}: {e}", self.track);
            }
        }
    }

    /// Follow the model: a new track loads its cues and starts a new grid.
    fn sync(&mut self, model: &Model) {
        self.lights = model.lights;
        self.follow(model);
        // the delay moves the whole grid: lines, cues and all
        if let Some(grid) = &mut self.grid {
            grid.shift(f64::from(self.delay_ms));
        }
    }

    fn follow(&mut self, model: &Model) {
        if model.track != self.track || model.focus != self.focus {
            self.track.clone_from(&model.track);
            self.focus = model.focus;
            (self.cues, self.delay_ms) = match (&self.store, self.track.is_empty()) {
                (Some(dir), false) => store::load_all(dir, &self.track),
                _ => (Vec::new(), 0),
            };
            self.next_id = self.cues.iter().map(|c| c.id).max().unwrap_or(0) + 1;
            self.selected = None;
            self.drag = None;
            self.anchor = None;
            self.beat_len = None;
            self.last_pos = None;
            self.last_now = None;
            self.live = true;
            self.head.reset();
        }
        if let Some(grid) = logic::grid_from_beats(&model.grid) {
            self.beat_len = Some(grid.beat_ms);
            self.anchor = Some(grid.anchor_ms);
            self.grid = Some(grid);
            return;
        }
        let seen = logic::beat_ms_from_hot(&model.hot).or_else(|| {
            logic::beat_ms(model.bpm, model.tempo).map(|b| logic::hold_beat_ms(self.beat_len, b))
        });
        self.grid = seen.map(|beat_ms| {
            self.beat_len = Some(beat_ms);
            let anchor_ms = logic::anchor_from_hot(&model.hot, beat_ms).unwrap_or_else(|| {
                match logic::anchor_from_head(model.position_ms, model.beat, beat_ms) {
                    Some(seen) => logic::hold_anchor(self.anchor, seen, beat_ms),
                    None => self.anchor.unwrap_or(0.0),
                }
            });
            self.anchor = Some(anchor_ms);
            Grid::straight(anchor_ms, beat_ms)
        });
    }
}

/// The actions of the cues crossed going from `prev_ms` to `cur_ms`. A forward
/// step of more than [`logic::JUMP_BEATS`] is a seek and fires nothing, unless
/// `stalled`: the wall clock also jumped, so the deck played through and the
/// cues inside fire late, once.
pub fn due_cues(
    cues: &[Cue],
    grid: &Grid,
    prev_ms: f64,
    cur_ms: f64,
    stalled: bool,
    lights: bool,
) -> Vec<Fired> {
    let jump = grid.beat_ms * logic::JUMP_BEATS;
    cues.iter()
        // lights cues stay stored but do not fire while the lane is off
        .filter(|c| lights || !c.action.is_lights())
        .filter(|c| logic::crossed(prev_ms, cur_ms, grid.time_of(c.beat), jump, stalled))
        .flat_map(Cue::fired)
        .collect()
}

/// The stamp of a track's cues and delay as [`Tracker::import`] would hold
/// them: cues sorted by beat then id, delay clamped to ±500 ms. Two trackers
/// holding the same agree on it; a droid answers a cue POST with this number,
/// so a browser knows the droid has the edit.
pub fn stamp_of(track: &str, cues: &[Cue], delay_ms: i32) -> u64 {
    let mut cues = cues.to_vec();
    cues.sort_by_key(|c| (c.beat, c.id));
    hash_stamp(track, &cues, delay_ms.clamp(-500, 500))
}

/// FNV-1a, 64 bit, over the track, its cues and its delay.
fn hash_stamp(track: &str, cues: &[Cue], delay_ms: i32) -> u64 {
    let text = serde_json::to_string(&(track, cues, delay_ms)).unwrap_or_default();
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(position_ms: u32, playing: bool) -> Model {
        Model {
            focus: 1,
            track: "t1".into(),
            duration_ms: 360_000,
            hot: vec![HotCue {
                time_ms: 32060,
                beat: 65,
                hot: "A".into(),
                ..Default::default()
            }],
            position_ms,
            beat: ((f64::from(position_ms) - 60.0) / 500.0).floor().max(0.0) as u32 + 1,
            playing,
            tempo: 1.0417,
            bpm: 125.004,
            lights: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_delay_moves_the_grid_and_its_cues() {
        let mut t = tracker();
        let at = t.grid().unwrap().time_of(5);
        t.nudge_delay(30);
        t.due(&model(2000, true));
        assert!((t.grid().unwrap().time_of(5) - (at + 30.0)).abs() < 1e-6);
        assert!(t.due(&model(2080, true)).is_empty(), "not yet: 30 ms later");
        assert_eq!(t.due(&model(2095, true)), vec![CueAction::PresetNext]);
        t.nudge_delay(-1000);
        assert_eq!(t.delay_ms(), -500);
    }

    #[test]
    fn a_cue_on_both_lines_does_both() {
        let mut t = tracker();
        let id = t.add_cue(5, CueAction::Blackout).unwrap();
        t.cue_mut(id).unwrap().cut = Some(String::new());
        let cue = t.cues().iter().find(|c| c.id == id).unwrap().clone();
        assert_eq!(cue.scope(), Scope::Both);
        assert_eq!(cue.label(), "BLACKOUT ALL");
        t.due(&model(2000, true));
        let fired = t.due(&model(2080, true));
        assert!(
            fired.contains(&CueAction::Blackout)
                && fired.contains(&CueAction::Cut(String::new()))
                && fired.contains(&CueAction::LightsOff),
            "BLACKOUT ALL takes the lights dark too: {fired:?}"
        );
        // an old file, without the field, still reads
        let old: Cue = serde_json::from_str(r#"{"id":1,"beat":5,"action":"PresetNext"}"#).unwrap();
        assert_eq!(old.scope(), Scope::V1z);
    }

    fn tracker() -> Tracker {
        let mut t = Tracker::new(None);
        t.due(&model(0, true));
        // beat 5 = 2060 ms, beat 9 = 4060 ms
        t.add_cue(9, CueAction::Blackout).unwrap();
        t.add_cue(5, CueAction::PresetNext).unwrap();
        t
    }

    #[test]
    fn grid_from_the_live_example() {
        let t = tracker();
        let g = t.grid().unwrap();
        assert!((g.beat_ms - 500.0).abs() < 0.01);
        assert!((g.anchor_ms - 60.0).abs() < 1.0);
        assert_eq!(t.cues()[0].beat, 5, "sorted by beat");
    }

    #[test]
    fn fires_once_per_crossing() {
        let mut t = tracker();
        assert!(t.due(&model(2000, true)).is_empty(), "a jump from 0");
        assert!(t.due(&model(2040, true)).is_empty());
        assert_eq!(t.due(&model(2080, true)), vec![CueAction::PresetNext]);
        assert!(t.due(&model(2120, true)).is_empty(), "only once");
        assert!(t.due(&model(2120, true)).is_empty());
    }

    #[test]
    fn seek_back_rearms_and_jump_forward_skips() {
        let mut t = tracker();
        t.due(&model(2000, true));
        assert_eq!(t.due(&model(2100, true)).len(), 1);
        // back before it, then through again
        assert!(t.due(&model(1900, true)).is_empty());
        assert_eq!(t.due(&model(2070, true)), vec![CueAction::PresetNext]);
        // a jump over beat 9 (more than two beats) fires nothing
        assert!(t.due(&model(6000, true)).is_empty());
        assert!(t.due(&model(6040, true)).is_empty());
    }

    #[test]
    fn cues_fire_on_the_tracks_own_uneven_beats() {
        // beats 1..=4 are 500 ms apart, then the track speeds up to 300 ms
        let grid: Vec<u32> = (0..4)
            .map(|i| 60 + i * 500)
            .chain((4..8).map(|i| 2060 + (i - 4) * 300))
            .collect();
        let mut m = model(0, true);
        m.grid = grid;
        let mut t = Tracker::new(None);
        t.due(&m);
        t.add_cue(5, CueAction::PresetNext).unwrap();
        // beat 5 sits at its real time, not on the mean spacing (~1717 ms)
        assert!((t.grid().unwrap().time_of(5) - 2060.0).abs() < 1e-9);
        m.position_ms = 2000;
        t.due(&m);
        m.position_ms = 2050;
        assert!(t.due(&m).is_empty(), "not yet");
        m.position_ms = 2060;
        assert_eq!(t.due(&m), vec![CueAction::PresetNext]);
    }

    #[test]
    fn a_stall_fires_the_cues_inside_but_a_seek_does_not() {
        let mut t = tracker();
        // settle the playhead just before beat 5 (2060 ms)
        t.due_at(&model(2000, true), 0.0);
        // a seek: the deck's position jumped to 6000 while the clock took one
        // frame
        assert!(t.due_at(&model(6000, true), 0.016).is_empty());
        // re-arm, then a stall: position and the wall clock both jumped
        t.due_at(&model(1900, true), 0.032);
        assert_eq!(
            t.due_at(&model(6000, true), 2.0),
            vec![CueAction::PresetNext, CueAction::Blackout]
        );
        // once: the next step does not fire them again
        assert!(t.due_at(&model(6016, true), 2.016).is_empty());
    }

    #[test]
    fn paused_does_not_fire() {
        let mut t = tracker();
        t.due(&model(2000, false));
        assert!(
            t.due(&model(2100, false)).is_empty(),
            "scrubbing while paused"
        );
        // and the scrub is not replayed on play
        assert!(t.due(&model(2140, true)).is_empty());
    }

    #[test]
    fn track_change_does_not_fire_into_the_new_track() {
        let mut t = tracker();
        t.due(&model(2000, true));
        let mut other = model(2100, true);
        other.track = "t2".into();
        assert!(t.due(&other).is_empty());
        assert!(t.cues().is_empty(), "memory only: the other track has none");
    }

    #[test]
    fn two_cues_in_one_step() {
        let g = Grid::straight(60.0, 500.0);
        let cues = vec![
            Cue {
                id: 1,
                beat: 5,
                action: CueAction::PresetNext,
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 2,
                beat: 5,
                action: CueAction::Cut("strobe".into()),
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 3,
                beat: 6,
                action: CueAction::Blackout,
                cut: None,
                transition: None,
                copilot: false,
            },
        ];
        assert_eq!(due_cues(&cues, &g, 2000.0, 2600.0, false, true).len(), 3);
        assert_eq!(due_cues(&cues, &g, 2000.0, 2100.0, false, true).len(), 2);
        // a seek (a jump over them) fires nothing; a stall fires them late
        assert!(due_cues(&cues, &g, 0.0, 6000.0, false, true).is_empty());
        assert_eq!(due_cues(&cues, &g, 0.0, 6000.0, true, true).len(), 3);
    }

    #[test]
    fn a_cues_transition_is_optional_and_skipped_when_absent() {
        // an old file, without a transition field, still reads as None
        let old: Cue = serde_json::from_str(r#"{"id":1,"beat":5,"action":{"Cut":"x"}}"#).unwrap();
        assert_eq!(old.transition, None);
        assert_eq!(old.action, CueAction::Cut("x".into()));
        // a cue with a transition keeps it
        let cued = Cue {
            id: 2,
            beat: 6,
            action: CueAction::Cut("x".into()),
            cut: None,
            transition: Some(Transition::Wipe),
            copilot: false,
        };
        let text = serde_json::to_string(&cued).unwrap();
        assert!(text.contains("\"Wipe\""), "{text}");
        let back: Cue = serde_json::from_str(&text).unwrap();
        assert_eq!(back, cued);
        // absent serializes as nothing, not null
        assert!(!serde_json::to_string(&old).unwrap().contains("transition"));
    }

    #[test]
    fn a_cut_cue_carries_its_transition_through_fired() {
        let cue = Cue {
            id: 1,
            beat: 5,
            action: CueAction::Cut("blade".into()),
            cut: None,
            transition: Some(Transition::Iris),
            copilot: false,
        };
        assert_eq!(
            cue.fired(),
            vec![Fired {
                action: CueAction::Cut("blade".into()),
                transition: Some(Transition::Iris),
            }]
        );
        // a V1Z cue's cut half carries the transition; the V1Z half does not
        let both = Cue {
            id: 2,
            beat: 6,
            action: CueAction::PresetNext,
            cut: Some("blade".into()),
            transition: Some(Transition::Flash),
            copilot: false,
        };
        assert_eq!(
            both.fired(),
            vec![
                Fired {
                    action: CueAction::PresetNext,
                    transition: None,
                },
                Fired {
                    action: CueAction::Cut("blade".into()),
                    transition: Some(Transition::Flash),
                },
            ]
        );
        // a cue with no transition fires None, so the drawer's setting is used
        let plain = Cue {
            id: 3,
            beat: 7,
            action: CueAction::Cut(String::new()),
            cut: None,
            transition: None,
            copilot: false,
        };
        assert_eq!(
            plain.fired(),
            vec![Fired {
                action: CueAction::Cut(String::new()),
                transition: None,
            }]
        );
    }

    #[test]
    fn cues_follow_the_track_on_disk() {
        let dir = std::env::temp_dir().join(format!("tracker-test-{}-lib", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut t = Tracker::new(Some(dir.clone()));
        t.due(&model(0, true));
        let id = t.add_cue(17, CueAction::Preset("a/b.milk".into())).unwrap();
        t.add_cue(33, CueAction::Blackout).unwrap();
        t.remove_cue(id);
        let mut other = model(0, true);
        other.track = "t2".into();
        t.due(&other);
        assert!(t.cues().is_empty());
        t.add_cue(3, CueAction::PresetRandom).unwrap();
        // back to the first track, in a new tracker
        let mut again = Tracker::new(Some(dir.clone()));
        again.due(&model(0, true));
        assert_eq!(again.cues().len(), 1);
        assert_eq!(again.cues()[0].beat, 33);
        assert_eq!(again.cues()[0].action, CueAction::Blackout);
        // ids keep counting past what was loaded
        let next = again.add_cue(1, CueAction::PresetNext).unwrap();
        assert!(next > again.cues()[1].id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_track_no_cues() {
        let mut t = Tracker::new(None);
        assert_eq!(t.add_cue(1, CueAction::Blackout), None);
        t.select(Some(9));
        assert_eq!(t.selected(), None);
    }

    #[test]
    fn labels() {
        assert_eq!(
            CueAction::Preset("geiss/tunnel.milk".into()).label(),
            "tunnel"
        );
        assert_eq!(CueAction::Cut(String::new()).label(), "CUT OFF");
        assert_eq!(CueAction::Cut("strobe".into()).label(), "CUT strobe");
        assert_eq!(preset_name("plain"), "plain");
    }

    #[test]
    fn lights_cues_have_their_own_scope_and_fire() {
        let mut t = Tracker::new(None);
        t.due(&model(0, true));
        let id = t.add_cue(5, CueAction::Look(3)).unwrap();
        assert_eq!(t.cues()[0].scope(), Scope::Lights);
        // the cut half is never set on a lights cue
        t.cue_mut(id).unwrap().cut = Some(String::new());
        assert_eq!(t.cues()[0].scope(), Scope::Lights);
        assert_eq!(t.cues()[0].label(), "LOOK 3");
        t.due(&model(2000, true));
        assert_eq!(t.due(&model(2080, true)), vec![CueAction::Look(3)]);
        assert!(t.due(&model(2120, true)).is_empty(), "only once");
    }

    #[test]
    fn lights_labels_and_look_names() {
        assert_eq!(CueAction::NextLook.label(), "NEXT LOOK");
        assert_eq!(CueAction::StrobeOn.label(), "STROBE ON");
        assert_eq!(CueAction::StrobeOff.label(), "STROBE OFF");
        assert_eq!(CueAction::LightsOff.label(), "LIGHTS OFF");
        assert_eq!(CueAction::LightsOn.label(), "LIGHTS ON");
        assert_eq!(CueAction::Follow.label(), "FOLLOW");
        assert_eq!(look_name(1), "GLOW");
        assert_eq!(look_name(3), "BALL");
        assert_eq!(look_name(6), "FULL");
        assert_eq!(look_name(0), "LOOK");
        assert_eq!(look_name(7), "LOOK");
    }

    #[test]
    fn lights_cues_round_trip_through_serde() {
        for action in [
            CueAction::NextLook,
            CueAction::Look(1),
            CueAction::Look(6),
            CueAction::StrobeOn,
            CueAction::StrobeOff,
            CueAction::LightsOff,
            CueAction::LightsOn,
            CueAction::Follow,
        ] {
            let cue = Cue {
                id: 7,
                beat: 12,
                action: action.clone(),
                cut: None,
                transition: None,
                copilot: false,
            };
            let text = serde_json::to_string(&cue).unwrap();
            let back: Cue = serde_json::from_str(&text).unwrap();
            assert_eq!(back, cue);
            assert_eq!(back.scope(), Scope::Lights);
        }
        // an old file, without any lights field, still reads
        let old: Cue = serde_json::from_str(r#"{"id":1,"beat":5,"action":"PresetNext"}"#).unwrap();
        assert_eq!(old.scope(), Scope::V1z);
        // a new lights action, read back, keeps its look
        let look: Cue = serde_json::from_str(r#"{"id":2,"beat":6,"action":{"Look":3}}"#).unwrap();
        assert_eq!(look.action, CueAction::Look(3));
        assert_eq!(look.scope(), Scope::Lights);
    }

    #[test]
    fn import_refuses_a_sheet_for_another_track() {
        let mut t = tracker();
        let before = t.stamp();
        let mut other = t.export();
        other.track = "t2".into();
        assert!(!t.import(other), "another track's sheet is refused");
        assert_eq!(t.stamp(), before, "our cues are untouched");
        let mut empty = t.export();
        empty.track = String::new();
        assert!(!t.import(empty), "an empty track's sheet is refused");
    }

    #[test]
    fn import_accepts_the_lane_track_and_agrees_with_stamp_of() {
        let mut t = tracker();
        let sheet = Sheet {
            track: "t1".into(),
            cues: vec![
                Cue {
                    id: 2,
                    beat: 3,
                    action: CueAction::Blackout,
                    cut: None,
                    transition: None,
                    copilot: false,
                },
                Cue {
                    id: 1,
                    beat: 5,
                    action: CueAction::PresetNext,
                    cut: None,
                    transition: None,
                    copilot: false,
                },
            ],
            delay_ms: 12,
        };
        assert!(t.import(sheet.clone()));
        assert_eq!(t.cues()[0].beat, 3, "sorted by beat");
        assert_eq!(t.stamp(), stamp_of("t1", &sheet.cues, sheet.delay_ms));
    }

    #[test]
    fn stamp_of_sorts_and_clamps_like_import() {
        let late = Cue {
            id: 2,
            beat: 9,
            action: CueAction::Blackout,
            cut: None,
            transition: None,
            copilot: false,
        };
        let early = Cue {
            id: 1,
            beat: 5,
            action: CueAction::PresetNext,
            cut: None,
            transition: None,
            copilot: false,
        };
        // import sorts by beat: the order in the sheet does not matter
        assert_eq!(
            stamp_of("t", &[late.clone(), early.clone()], 0),
            stamp_of("t", &[early.clone(), late.clone()], 0)
        );
        // import clamps the delay to ±500 ms
        assert_eq!(
            stamp_of("t", std::slice::from_ref(&early), 600),
            stamp_of("t", std::slice::from_ref(&early), 500)
        );
        assert_eq!(
            stamp_of("t", std::slice::from_ref(&early), -600),
            stamp_of("t", std::slice::from_ref(&early), -500)
        );
        // a tracker holding the same agrees
        let t = tracker();
        assert_eq!(t.stamp(), stamp_of("t1", t.cues(), t.delay_ms()));
    }

    #[test]
    fn the_lights_lane_can_be_off() {
        let mut m = model(0, true);
        m.lights = false;
        let mut t = Tracker::new(None);
        t.due(&m);
        assert_eq!(t.add_cue(5, CueAction::Look(3)), Some(1));
        // beat 5 = 2060 ms: while the lane is off it stays stored and silent
        m.position_ms = 2000;
        t.due(&m);
        m.position_ms = 2080;
        assert!(
            t.due(&m).is_empty(),
            "a lights cue does not fire with the lane off"
        );
        assert_eq!(t.cues().len(), 1, "still stored");
        // the lane back on fires it on the next crossing
        m.lights = true;
        m.position_ms = 2040;
        t.due(&m);
        m.position_ms = 2080;
        assert_eq!(t.due(&m), vec![CueAction::Look(3)]);
    }

    #[test]
    fn a_cue_on_both_lines_still_blackouts_the_lights_when_the_lane_is_off() {
        // BLACKOUT ALL is a V1Z/cuts cue: its lights-off side still fires even
        // while the lights lane is off, so the room goes fully dark.
        let mut m = model(0, true);
        m.lights = false;
        let mut t = Tracker::new(None);
        t.due(&m);
        let id = t.add_cue(5, CueAction::Blackout).unwrap();
        t.cue_mut(id).unwrap().cut = Some(String::new());
        m.position_ms = 2000;
        t.due(&m);
        let fired = t.due(&model(2080, true));
        assert!(
            fired.contains(&CueAction::Blackout)
                && fired.contains(&CueAction::Cut(String::new()))
                && fired.contains(&CueAction::LightsOff),
            "BLACKOUT ALL keeps its lights-off half: {fired:?}"
        );
    }

    #[test]
    fn lights_settings_round_trip() {
        let lights = Lights {
            lane: Some(true),
            address: 47,
            universe: 3,
            usb: false,
        };
        let text = serde_json::to_string(&lights).unwrap();
        let back: Lights = serde_json::from_str(&text).unwrap();
        assert_eq!(back, lights);
        // missing fields take the defaults, and the values are clamped
        let empty: Lights = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Lights::default());
        let wild: Lights =
            serde_json::from_str::<Lights>(r#"{"address":900,"universe":40,"lane":null}"#)
                .unwrap()
                .clamped();
        assert_eq!(wild.address, 512);
        assert_eq!(wild.universe, 15);
        assert_eq!(wild.lane, None);
        assert!(wild.lane_on(true));
        assert!(!wild.lane_on(false));
        // a set lane wins over lights-in-use
        assert!(!Lights {
            lane: Some(false),
            ..Default::default()
        }
        .lane_on(true));
        // an old file without the new fields still reads
        let old: Lights = serde_json::from_str(r#"{"lane":true}"#).unwrap();
        assert_eq!(
            old,
            Lights {
                lane: Some(true),
                ..Default::default()
            }
        );
    }

    #[test]
    fn due_at_interpolates_between_reports() {
        let mut t = tracker();
        t.due(&model(2000, true));
        // beat 5 is at 2060 ms: a first report starts the playhead at 2000
        assert!(t.due_at(&model(2000, true), 0.0).is_empty());
        // a tenth of a second later, the playhead has run to 2104 ms and the
        // cue fires to the millisecond, before the deck reports again
        assert_eq!(
            t.due_at(&model(2000, true), 0.1),
            vec![CueAction::PresetNext]
        );
        assert!(t.due_at(&model(2000, true), 0.2).is_empty(), "only once");
    }

    #[test]
    fn reload_reads_the_store_again() {
        let dir =
            std::env::temp_dir().join(format!("tracker-reload-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut t = Tracker::new(Some(dir.clone()));
        t.due(&model(0, true));
        t.add_cue(5, CueAction::PresetNext).unwrap();
        assert_eq!(t.cues().len(), 1);
        // another tracker (the web tracker) writes a cue for the same track
        let mut other = Tracker::new(Some(dir.clone()));
        other.due(&model(0, true));
        other.add_cue(17, CueAction::Blackout).unwrap();
        // this tracker re-reads the store: both cues, sorted by beat
        t.reload();
        assert_eq!(t.cues().len(), 2);
        assert_eq!(t.cues()[0].beat, 5);
        assert_eq!(t.cues()[1].beat, 17);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_takes_another_trackers_sheet() {
        let mut t = tracker();
        let sheet = Sheet {
            track: "t1".into(),
            cues: vec![Cue {
                id: 7,
                beat: 3,
                action: CueAction::Cut("x".into()),
                cut: None,
                transition: None,
                copilot: false,
            }],
            delay_ms: 42,
        };
        assert!(t.import(sheet));
        assert_eq!(t.cues().len(), 1);
        assert_eq!(t.cues()[0].beat, 3);
        assert_eq!(t.delay_ms(), 42);
        // a sheet for another track is not ours to hold
        let other = Sheet {
            track: "t2".into(),
            cues: vec![],
            delay_ms: 0,
        };
        assert!(!t.import(other));
        assert_eq!(t.cues().len(), 1, "unchanged");
        assert_eq!(t.delay_ms(), 42);
    }

    #[test]
    fn stamp_agrees_and_changes_with_the_sheet() {
        let mut t = tracker();
        let before = t.stamp();
        t.add_cue(3, CueAction::PresetNext).unwrap();
        let after = t.stamp();
        assert_ne!(before, after);
        assert_eq!(t.stamp(), after, "the same sheet stamps the same");
        // two trackers holding the same sheet agree
        let mut other = Tracker::new(None);
        other.due(&model(0, true));
        assert!(other.import(t.export()));
        assert_eq!(other.stamp(), t.stamp());
        // the delay is part of the sheet
        t.nudge_delay(5);
        assert_ne!(t.stamp(), after);
        assert_ne!(other.stamp(), t.stamp());
    }

    #[test]
    fn copilot_cues_are_marked_and_removable() {
        let mut t = Tracker::new(None);
        t.due(&model(0, true));
        let mine = t.add_cue(5, CueAction::PresetNext).unwrap();
        let theirs = t
            .add_copilot_cue(9, CueAction::Preset("a/b.milk".into()), Some(String::new()))
            .unwrap();
        assert!(!t.cues().iter().find(|c| c.id == mine).unwrap().copilot);
        assert!(t.cues().iter().find(|c| c.id == theirs).unwrap().copilot);
        // switching the co-pilot off removes only its own untouched cues
        t.remove_copilot_cues();
        assert_eq!(t.cues().len(), 1, "csquared's cue stays");
        assert_eq!(t.cues()[0].id, mine);
    }

    #[test]
    fn editing_a_copilot_cue_makes_it_theirs() {
        let mut t = Tracker::new(None);
        t.due(&model(0, true));
        let id = t.add_copilot_cue(9, CueAction::PresetNext, None).unwrap();
        // csquared re-points it in the sheet
        t.cue_mut(id).unwrap().action = CueAction::Blackout;
        assert!(!t.cues().iter().find(|c| c.id == id).unwrap().copilot);
        t.remove_copilot_cues();
        assert_eq!(t.cues().len(), 1, "an edited cue is csquared's and stays");
        assert_eq!(t.cues()[0].action, CueAction::Blackout);
    }

    #[test]
    fn the_copilot_flag_round_trips_and_old_files_read_false() {
        let cue = Cue {
            id: 1,
            beat: 5,
            action: CueAction::PresetNext,
            cut: None,
            transition: None,
            copilot: true,
        };
        let text = serde_json::to_string(&cue).unwrap();
        assert!(text.contains("copilot"), "{text}");
        assert_eq!(serde_json::from_str::<Cue>(&text).unwrap(), cue);
        // a file written before the co-pilot reads as csquared's own
        let old: Cue = serde_json::from_str(r#"{"id":1,"beat":5,"action":"PresetNext"}"#).unwrap();
        assert!(!old.copilot);
    }
}
