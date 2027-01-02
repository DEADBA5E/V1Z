//! The renderer's show: the scenes every platform shares (the `stage` crate),
//! their rotation and pacing, driven by the hub's actions.

use crate::files::Files;
use crate::link::Link;
use hud::{Action, Hub, Level, Meter, Rotation, Sound};
use render::{Compositor, FrameInfo, Gpu, Scene};
use stage::{Heard, Kind, Picture, Player, Refused, Registry, Resolution, Setup, Sources, Tier, Trouble};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tracker::{CueAction, Model, Tracker};

/// Which lanes the pilot may change, while it flies: CYCLE, else STAY.
static CYCLE: [AtomicBool; 2] = [AtomicBool::new(true), AtomicBool::new(true)];

/// A lane of the show a person switches on and off and steps through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Scenes = 0,
    Cuts = 1,
}

/// Whether the pilot changes this lane by itself right now: it is flying
/// (`autopilot`) and the lane is not told to stay.
pub fn cycling(lane: Lane, autopilot: bool) -> bool {
    autopilot && CYCLE[lane as usize].load(Ordering::Relaxed)
}

/// The lanes that cycle after one is told to cycle or to stay.
fn turned(mut cycling: [bool; 2], lane: Lane, on: bool) -> [bool; 2] {
    cycling[lane as usize] = on;
    cycling
}

const BLEND: f32 = 2.7;
const MESH: u32 = 32;
const SWITCH_SECONDS: f32 = 30.0;
/// A NEXT/RANDOM within this long of the scene loading is a skip (a no).
const SKIP_SECONDS: Duration = Duration::from_secs(3);

struct Stage {
    hub: Arc<Hub>,
    player: Player,
    hearing_ms: f32,
    synth: hud::Synth,
    audio: &'static str,
    /// The DEVICE deck's generator reading, when the device is on CLOCK and
    /// no deck is leading: it replaces MilkDrop's levels and spectrum.
    generated: Option<droid::device::Reading>,
}

impl Scene for Stage {
    fn render(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        info: &FrameInfo,
    ) {
        let began = Instant::now();
        let audio = self.listen();
        self.hearing_ms = began.elapsed().as_secs_f32() * 1000.0;
        self.generated = (self.audio == "device")
            .then(crate::mic::generated)
            .flatten();
        let spectrum = match &self.generated {
            Some(g) => Some(g.spectrum),
            None if self.audio == mix::Heard::Microphone.label() => Some(crate::mic::spectrum()),
            None => None,
        };
        let heard = Heard {
            audio: audio.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice())),
            beat: self
                .hub
                .lead()
                .map(|lead| lead.beats(Instant::now()) as f32),
            levels: self.generated.as_ref().map(|g| g.levels()),
            spectrum,
            accents: render::art::scene_accents(&self.hub.read(|s| s.art_palette.clone())),
        };
        if let Err(e) = self.player.picture.frame(gpu, enc, target, info, &heard) {
            self.hub.log("milkdrop", Level::Error, format!("{e:#}"));
        }
        for (fatal, m) in self.player.picture.milkdrop().messages() {
            let level = if fatal { Level::Error } else { Level::Warn };
            self.hub.log("milkdrop", level, m);
        }
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        self.player.picture.warp()
    }
}

impl Stage {
    /// What MilkDrop hears: the microphone when it is on, else the lead
    /// deck's track played back from its waveform (V1Z's synth), else
    /// MilkDrop's own test pulse. The drawer's audio source pick can force
    /// any of the three; "auto" keeps this preference order.
    fn listen(&mut self) -> Option<(Vec<u8>, Vec<u8>)> {
        let frames = milkdrop::window_size();
        // on CLOCK the microphone is not heard at all, so the generator (not
        // the mic) fills the silence
        let mic = if crate::mic::source() == droid::device::Source::Mic {
            crate::mic::window(frames)
        } else {
            None
        };
        let lead = self.hub.lead();
        // a paused deck is not sound: only a playing deck counts as hearing one
        let deck_playing = lead.as_ref().is_some_and(|l| l.playing);
        let heard = mix::resolve(crate::source::source(), mic.is_some(), deck_playing);
        let window = match heard {
            mix::Heard::Microphone => mic,
            mix::Heard::Deck => Some(self.synth.window(&lead?, Instant::now(), frames)),
            mix::Heard::TestPulse => crate::mic::clock_window(frames),
        }?;
        let audio: &'static str = if heard == mix::Heard::TestPulse
            && crate::mic::source() == droid::device::Source::Clock
        {
            "device"
        } else {
            heard.label()
        };
        if audio != self.audio {
            self.audio = audio;
            self.hub.update(|s| s.audio = audio.into());
        }
        self.hub.publish_audio(&window.0, &window.1);
        Some(window)
    }
}

pub struct Show {
    blackout: bool,
    followed: Option<PathBuf>,
    link: Link,
    meter: Meter,
    meters: [f32; 3],
    output: (u32, u32),
    palette: String,
    plug: crate::lights::Plug,
    rotation: Rotation,
    stage: Stage,
    /// The droid's own pilot, used instead of V1Z's autopilot when AUTOPILOT is on.
    pilot: droid::pilot::Pilot,
    /// The taste file, in the app's files dir beside `skipped.txt`.
    pilot_file: PathBuf,
    /// The cut that was on air when CUTS' OFF took it off, for OFF to put back.
    cut_was: String,
    /// What the GPU spent on the last frame it has timed (0 when it cannot).
    gpu_ms: f32,
}

/// What the renderer should start at on this GPU, for a display of this size.
pub fn resolution(files: &Files, gpu: &wgpu::AdapterInfo, display: (u32, u32)) -> Resolution {
    Resolution::new(display, Tier::of(gpu), Some(files.dir.join("resolution")))
}

fn pilot_of(files: &Files, registry: &Registry, seed: u64) -> droid::pilot::Pilot {
    let mut pilot = droid::pilot::Pilot::from_file(&files.pilot, &registry.untagged(), &crate::cuts::web_names(&files.root), seed);
    for name in std::fs::read_to_string(&files.skipped).unwrap_or_default().lines() {
        pilot.skip_forever(name);
    }
    pilot
}

impl Show {
    pub fn new(comp: &Compositor, files: &Files, resolution: Resolution) -> anyhow::Result<Self> {
        let gpu = comp.gpu();
        let size = comp.scene_size();
        let unread = crate::packs::open(&files.dir);
        let seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as u64;
        let tags = stage::tags(&std::fs::read(files.root.join("presets.json"))?)?;
        let skip = stage::SKIP.map(String::from);
        let registry = Registry::scan(
            Sources {
                presets: &files.presets,
                root: &files.root,
                tags: &tags,
                skip: &skip,
                skipped: Some(files.skipped.clone()),
            },
            seed,
        );
        let hidden = tags
            .iter()
            .filter(|(_, t)| t.iter().any(|t| skip.contains(t)))
            .map(|(name, _)| name.clone())
            .collect();
        let link = Link::start(files, hidden)?;
        let hub = link.hub.clone();
        let mut picture = Picture::new(
            gpu,
            Setup {
                root: files.root.clone(),
                presets: Some(files.presets.clone()),
                quiet: files.dir.join("quiet.milk"),
                size,
                seed: seed as u32 | 1,
                mesh: crate::property("debug.v1z.mesh")
                    .and_then(|m| m.parse().ok())
                    .unwrap_or(MESH),
            },
        )?;
        let log = hub.clone();
        picture
            .milkdrop()
            .set_log(move |m| log.log("milkdrop", Level::Warn, m));
        let pilot_file = files.pilot.clone();
        let pilot = pilot_of(files, &registry, seed);
        for pack in unread {
            hub.log("packs", Level::Warn, pack);
        }
        hub.log(
            "deadsh0w",
            Level::Info,
            format!(
                "{} scenes, skipping {}",
                registry.len(),
                registry.avoided()
            ),
        );
        hub.update(|s| {
            s.presets = registry.len() as u32;
            // AUTOPILOT owns the timer now; V1Z's AUTO is always off
            s.auto_switch = false;
            s.switch_seconds = SWITCH_SECONDS;
        });
        let mut show = Self {
            blackout: false,
            followed: None,
            link,
            meter: Meter::default(),
            meters: [0.0; 3],
            output: comp.size(),
            palette: String::new(),
            plug: Default::default(),
            // ! V1Z's own timer stays unarmed: the pilot is the one thing that
            // changes a scene unasked, so a lane told to STAY stays
            rotation: {
                let mut rotation = Rotation::new(SWITCH_SECONDS, Instant::now());
                rotation.auto = false;
                rotation
            },
            stage: Stage {
                hub,
                player: Player::new(registry, picture, resolution, 1000.0 / comp.period_ms()),
                hearing_ms: 0.0,
                synth: Default::default(),
                audio: "",
                generated: None,
            },
            pilot,
            pilot_file,
            cut_was: String::new(),
            gpu_ms: 0.0,
        };
        show.advance(false, 0.0);
        Ok(show)
    }

    /// The hub, to hand to a thread.
    pub fn hub_arc(&self) -> Arc<Hub> {
        self.link.hub.clone()
    }

    pub fn hub(&self) -> &Hub {
        &self.link.hub
    }

    /// The bass, mid and treb levels the HUD's meters draw.
    pub fn meters(&self) -> [f32; 3] {
        self.meters
    }

    fn play(&mut self, scene: stage::Scene, blend: f32) -> bool {
        let start = Instant::now();
        self.rotation.switched(start);
        let played = self.stage.player.play(&scene, blend);
        self.loaded(&scene, played, start, blend)
    }

    fn loaded(
        &mut self,
        scene: &stage::Scene,
        played: Result<(), Refused>,
        start: Instant,
        blend: f32,
    ) -> bool {
        let name = scene.name.as_str();
        let source = if scene.kind == Kind::Native {
            "scene"
        } else {
            "milkdrop"
        };
        if let Err(Refused { why, forever }) = played {
            self.hub()
                .log(source, Level::Warn, format!("skipping {name}: {why:#}"));
            if forever {
                self.drop_scene(name, "does not compile here");
            }
            return false;
        }
        self.say_output();
        self.hub().log(
            source,
            Level::Info,
            format!("{name} ({:.0} ms)", start.elapsed().as_secs_f32() * 1000.0),
        );
        self.hub().update(|s| s.preset = name.to_owned());
        if scene.kind != Kind::Native {
            crate::lights::advance(blend);
        }
        true
    }

    fn advance(&mut self, random: bool, blend: f32) {
        for _ in 0..16 {
            let scene = if random {
                self.stage.player.registry.random()
            } else {
                self.stage.player.registry.next()
            };
            let Some(scene) = scene else { return };
            if self.play(scene, blend) {
                return;
            }
        }
    }

    pub fn next(&mut self) {
        self.advance(false, BLEND);
    }

    pub fn back(&mut self) -> bool {
        let start = Instant::now();
        self.rotation.switched(start);
        let Some((scene, played)) = self.stage.player.back(BLEND) else {
            return false;
        };
        self.loaded(&scene, played, start, BLEND)
    }

    fn say_output(&self) {
        let ((w, h), (sw, sh)) = (self.output, self.stage.player.picture.drawn());
        self.hub()
            .update(|s| s.output = format!("{w}x{h} · scene {sw}x{sh}"));
    }

    /// The picture goes to a display of this size and rate from now on.
    pub fn set_display(&mut self, comp: &mut Compositor, size: (u32, u32), hz: Option<f64>) {
        if let Some(hz) = hz.filter(|hz| *hz > 1.0) {
            comp.set_period_ms(1000.0 / hz);
        }
        self.stage.player.set_display(size, hz);
    }

    pub fn unseen(&mut self) {
        self.stage.player.unseen();
    }

    fn resize(&mut self, comp: &mut Compositor) {
        match self.stage.player.resized() {
            Ok(Some(plan)) => {
                comp.resize(plan.output.0, plan.output.1);
                comp.resize_scene(plan.scene.0, plan.scene.1);
                self.output = comp.size();
                self.say_output();
                let ((w, h), (sw, sh)) = (plan.output, plan.scene);
                self.hub().log(
                    "deadsh0w",
                    Level::Info,
                    format!("output {w}x{h}, scenes drawn at {sw}x{sh}"),
                );
            }
            Ok(None) => {}
            Err(e) => self.hub().log("milkdrop", Level::Error, format!("{e:#}")),
        }
    }

    fn tend(&mut self, changing: bool) {
        let Some(trouble) = self.stage.player.tend(changing) else {
            return;
        };
        let why = match &trouble {
            Trouble::Resized => return,
            Trouble::Reduced(name) => {
                self.say_output();
                return self.hub().log(
                    "deadsh0w",
                    Level::Info,
                    format!("drawing at a lower resolution: {name}"),
                );
            }
            Trouble::Slow(_) => "too slow here".to_owned(),
            Trouble::Stuck(_) => "takes too long to compile".to_owned(),
            Trouble::Froze(_, stall) => format!("froze for {:.1} s", stall.as_secs_f32()),
        };
        if let Some(name) = trouble.ban() {
            self.drop_scene(name, &why);
        }
        if trouble.over() {
            self.next();
        }
    }

    fn drop_scene(&mut self, name: &str, why: &str) {
        self.hub().log(
            "deadsh0w",
            Level::Info,
            format!("{why}, won't play again: {name}"),
        );
        self.pilot.skip_forever(name);
        let _ = self.pilot.save(&self.pilot_file);
        if let Err(e) = self.stage.player.registry.avoid(name) {
            self.hub().log(
                "deadsh0w",
                Level::Warn,
                format!("can't remember {name}: {e}"),
            );
        }
    }

    /// AUTOPILOT is the one switch: it turns the droid's own pilot on and off,
    /// folding V1Z's old AUTO timer into it (there is no separate AUTO control).
    pub fn set_autopilot(&mut self, on: bool) {
        self.hub().update(|s| s.autopilot = on);
        self.hub().log(
            "pilot",
            Level::Info,
            if on { "autopilot on" } else { "autopilot off" },
        );
    }

    /// The co-pilot writes cues ahead of the lane's playhead, using the same
    /// taste model as the pilot. It never changes anything on air; the cues it
    /// lays are csquared's to move, edit or delete. `tracker` is the lane's
    /// tracker, `model` what the lane shows.
    pub fn top_up_copilot(&mut self, tracker: &mut Tracker, model: &Model) {
        if model.track.is_empty() || !model.playing {
            return;
        }
        let existing: BTreeSet<u32> = tracker.cues().iter().map(|c| c.beat).collect();
        let plan = self.pilot.plan_cues(model.beat, &existing);
        for cue in plan {
            tracker.add_copilot_cue(cue.beat, CueAction::Preset(cue.scene), cue.cut);
        }
    }

    /// PILOT FORGET: clear everything the pilot has learned.
    pub fn forget_pilot(&mut self) {
        self.pilot.forget();
        let _ = self.pilot.save(&self.pilot_file);
        self.hub()
            .log("pilot", Level::Info, "forgot what it had learned");
    }

    /// The pilot's view of the music this frame.
    fn pilot_clock(&self, state: &hud::State) -> droid::pilot::Clock {
        droid::pilot::Clock {
            track: hud::track_key(&state.now).unwrap_or_default(),
            beat: state.playhead.beat,
            playing: state.playhead.playing,
            context: self.context_now(),
            scene: state.preset.clone(),
            cut: state.cut.clone(),
        }
    }

    /// Do what the pilot chose and log its one line.
    fn pilot_act(&mut self, action: droid::pilot::Action) {
        let droid::pilot::Action { scene, cut, why } = action;
        // a lane told to STAY is not the pilot's to change
        let scene = scene.filter(|_| cycling(Lane::Scenes, true));
        let cut = cut.filter(|_| cycling(Lane::Cuts, true));
        if scene.is_none() && cut.is_none() {
            return;
        }
        if let Some(cut) = cut {
            // the autopilot's cut changes use the drawer's transition
            crate::transition::note(None);
            if cut.is_empty() {
                self.hub().update(|s| s.cut.clear());
            } else {
                self.hub().load_cut(cut);
            }
        }
        if let Some(scene) = scene.and_then(|name| self.stage.player.registry.find(&name)) {
            self.play(scene, BLEND);
        }
        self.hub().log("pilot", Level::Info, why);
    }

    /// The time to sleep before the next frame, to hold the output's rate.
    pub fn wait(&mut self) -> Duration {
        self.stage.player.wait()
    }

    /// The tracker on other screens.
    pub fn remote(&self) -> &crate::remote::Remote {
        &self.link.remote
    }

    pub fn decks(&self) -> Option<&Arc<prodjlink::Link>> {
        self.link.decks.as_ref()
    }

    /// Every scene there is, by name.
    pub fn presets(&self) -> Vec<String> {
        self.stage.player.registry.names()
    }

    /// A scene downloaded from the server joins the rotation, so NEXT and
    /// RANDOM deal it and the SCENES page lists it without a restart.
    pub fn add_scene(&mut self, name: &str) {
        if scene::is_native(name) {
            self.stage.player.registry.add(stage::Scene { name: name.into(), kind: stage::Kind::Native });
        }
    }

    /// Take up the scenes and cuts there are now that the packs changed.
    pub fn take_packs(&mut self, files: &Files, seed: u64) {
        let registry = &mut self.stage.player.registry;
        registry.set_packed(stage::native::scan(&files.root), pack::shelf().names(pack::Kind::Preset));
        let _ = self.pilot.save(&files.pilot);
        self.pilot = pilot_of(files, &self.stage.player.registry, seed);
        self.hub().set_cuts(hud::cuts_with(pack::shelf().names(pack::Kind::Cut), seed));
        let palettes = crate::link::palettes();
        self.palette = String::new();
        self.hub().update(|s| {
            if palettes.iter().all(|p| p.name != s.art_palette) {
                s.art_palette = String::new();
            }
            s.palettes = palettes;
        });
    }

    /// Whether the stage is blacked out: V1Z (MilkDrop and art) dark, the cut
    /// untouched.
    pub fn blackout(&self) -> bool {
        self.blackout
    }

    /// Blackout or come back: the flag only. The level stays whatever the
    /// slider says, and the slider never changes this flag.
    pub fn set_blackout(&mut self, on: bool) {
        self.blackout = on;
    }

    /// How many scenes are skipped for good (the ones in `skipped.txt`).
    pub fn skipped(&self) -> usize {
        self.stage.player.registry.skipped()
    }

    /// The manager marked a scene or cut hide or keep: make it so now, without
    /// waiting for a restart. `skipped.txt` has already been written by the
    /// library store; here the in-memory rotation is told. A tag-based skip
    /// (strobe, broken, ...) is never lifted by the manager.
    pub fn set_skipped(&mut self, name: &str, hidden: bool) {
        self.stage.player.registry.set_skipped(name, hidden);
        // the pilot too, so RANDOM and AUTOPILOT leave a hidden cut alone now
        if hidden {
            self.pilot.skip_forever(name);
        } else {
            self.pilot.unskip(name);
        }
    }

    /// Clear the skipped list: those scenes play again. The tag-based skips
    /// (strobe, broken, ...) stay.
    pub fn clear_skipped(&mut self) {
        if self.stage.player.registry.skipped() == 0 {
            return;
        }
        self.stage.player.registry.clear_skipped();
        self.pilot.unskip_all();
        let _ = self.pilot.save(&self.pilot_file);
        self.hub()
            .log("deadsh0w", Level::Info, "cleared the skipped scenes");
    }

    /// The musical context right now, read from the three bands MilkDrop
    /// hears: the same bands V1Z's moments are found from, so a deck and the
    /// microphone both read it.
    fn context_now(&self) -> droid::pilot::Context {
        droid::pilot::Context::from_bands(self.meters)
    }

    /// Load a named scene and remember what csquared did: a hand pick is a
    /// strong yes, a cue firing is a yes, and a hand pick also records the
    /// folder transition.
    pub(crate) fn load_scene_named(&mut self, name: String, cue: bool) {
        let from = self.stage.player.playing();
        let Some(scene) = self.stage.player.registry.find(&name) else {
            self.hub().log(
                "deadsh0w",
                Level::Warn,
                format!("no scene named {name:?} in the library"),
            );
            return;
        };
        let name = scene.name.clone();
        let loaded = self.play(scene, BLEND);
        if loaded {
            let ctx = self.context_now();
            if cue {
                self.pilot.cued_scene(&name, ctx);
            } else {
                self.pilot.picked_scene(&name, ctx);
                if let Some(from) = from {
                    self.pilot.scene_followed(&from, &name);
                }
            }
            let _ = self.pilot.save(&self.pilot_file);
        }
    }

    /// Load a named cut and remember it: a hand pick is a strong yes, a cue
    /// firing a yes.
    pub(crate) fn load_cut_named(&mut self, name: String, cue: bool) {
        self.hub().load_cut(name.clone());
        let ctx = self.context_now();
        if cue {
            self.pilot.cued_cut(&name, ctx);
        } else {
            self.pilot.picked_cut(&name, ctx);
        }
        let _ = self.pilot.save(&self.pilot_file);
    }

    /// A lane's CYCLE or STAY. The pilot flies while either lane cycles and
    /// lands when both stay; switching one lane leaves the other as it was.
    pub(crate) fn set_cycle(&mut self, lane: Lane, on: bool) {
        let flying = self.hub().read(|s| s.autopilot);
        let now = turned([cycling(Lane::Scenes, flying), cycling(Lane::Cuts, flying)], lane, on);
        for (flag, on) in CYCLE.iter().zip(now) {
            flag.store(on, Ordering::Relaxed);
        }
        let fly = now[0] || now[1];
        if fly != flying {
            crate::controls::apply(self, "pilot", tracker::Setting::Pick(if fly { "AUTO" } else { "OFF" }.into()));
        }
    }

    /// PILOT AUTO picked by name: both lanes cycle.
    pub(crate) fn cycle_all(&mut self) {
        for flag in &CYCLE {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Put a cut on air (or none, with ""), with the drawer's transition. Not
    /// a pick: the pilot learns nothing from it.
    fn set_cut(&mut self, cut: String) {
        crate::transition::note(None);
        if cut.is_empty() {
            self.hub().update(|s| s.cut.clear());
        } else {
            self.hub().load_cut(cut);
        }
    }

    /// The cuts' RANDOM (and MIX's RANDOM's other half): a cut out of `cuts`
    /// that isn't the one on air.
    pub(crate) fn random_cut(&mut self, cuts: &[String]) {
        let current = self.hub().read(|s| s.cut.clone());
        if let Some(cut) = self.pilot.random_cut(cuts, &current) {
            self.set_cut(cut);
        }
    }

    /// The cuts' PREV and NEXT: the cut before or after the one on air.
    pub(crate) fn step_cut(&mut self, cuts: &[String], by: isize) {
        let current = self.hub().read(|s| s.cut.clone());
        if let Some(cut) = self.pilot.step_cut(cuts, &current, by) {
            self.set_cut(cut);
        }
    }

    /// The cuts' ON and OFF: off takes the cut off air and remembers it, on
    /// puts it back (a random one when there is none to put back, or it has
    /// gone from the list).
    pub(crate) fn cut_off(&mut self, off: bool, cuts: &[String]) {
        let current = self.hub().read(|s| s.cut.clone());
        if off {
            if !current.is_empty() {
                self.cut_was = current;
                self.set_cut(String::new());
            }
        } else if current.is_empty() {
            let back = std::mem::take(&mut self.cut_was);
            if cuts.contains(&back) && !back.is_empty() {
                self.set_cut(back);
            } else {
                self.random_cut(cuts);
            }
        }
    }

    /// The scene on air was skipped quickly: a no for it.
    fn note_current_scene_skip(&mut self) {
        if self.stage.player.since_loaded() >= SKIP_SECONDS {
            return;
        }
        if let Some(prev) = self.stage.player.playing() {
            let ctx = self.context_now();
            self.pilot.skipped_scene(&prev, ctx);
            let _ = self.pilot.save(&self.pilot_file);
        }
    }

    pub fn act(&mut self, action: Action) {
        match action {
            Action::LightsAccess => crate::lights::ask(),
            Action::PresetNext => {
                self.note_current_scene_skip();
                self.next();
            }
            Action::PresetPrev => {
                if self.back()
                    && let Some(now) = self.stage.player.playing()
                {
                    let ctx = self.context_now();
                    self.pilot.picked_scene(&now, ctx);
                    let _ = self.pilot.save(&self.pilot_file);
                }
            }
            Action::PresetRandom => {
                self.note_current_scene_skip();
                self.advance(true, BLEND);
            }
            // V1Z's AUTO is folded into AUTOPILOT: the one switch
            Action::PresetAuto(on) => self.set_autopilot(on),
            Action::PresetLoad(name) => self.load_scene_named(name, false),
            other => self.hub().log(
                "deadsh0w",
                Level::Warn,
                format!("{other:?} isn't available on the droid yet"),
            ),
        }
    }

    fn switch(&mut self, track: Option<&str>) {
        let before = self.rotation.on_track();
        let due = self.rotation.due(Instant::now(), track);
        let on_track = self.rotation.on_track();
        if on_track != before {
            self.hub().update(|s| s.switch_on_track = on_track);
        }
        if due {
            // the scene played to its natural end: a weak yes, and the next
            // scene follows it in the transition table
            let prev = self.stage.player.playing();
            if let Some(prev) = &prev {
                let ctx = self.context_now();
                self.pilot.ended_scene(prev, ctx);
            }
            self.next();
            if let (Some(prev), Some(now)) =
                (prev, self.stage.player.playing())
            {
                self.pilot.scene_followed(&prev, &now);
            }
            let _ = self.pilot.save(&self.pilot_file);
        }
    }

    fn follow(&mut self, comp: &mut Compositor, state: &hud::State) {
        let want = state.art_follow.then(|| self.hub().followed()).flatten();
        if want.as_ref().map(|i| &i.path) != self.followed.as_ref() {
            match &want {
                Some(img) => comp.present_artwork(img),
                None => comp.release_artwork(),
            }
            self.followed = want.map(|i| i.path.clone());
            let name = self
                .followed
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.hub().update(|s| s.art_image = name);
        }
        if state.art_palette != self.palette {
            self.palette.clone_from(&state.art_palette);
            comp.set_palette(&self.palette);
        }
        let mut look = state.look();
        look.viz = mix::effective_viz(self.blackout, state.viz_opacity);
        comp.set_look(look);
    }

    /// The GPU's time on the newest frame it has timed, in ms.
    pub fn gpu_ms(&self) -> f32 {
        self.gpu_ms
    }

    /// The scene's own time last frame, in ms: hearing, MilkDrop, native.
    pub fn cost(&self) -> [f32; 3] {
        let [milkdrop, native] = self.stage.player.picture.cost();
        [self.stage.hearing_ms, milkdrop, native]
    }

    pub fn frame(&mut self, comp: &mut Compositor) -> anyhow::Result<()> {
        self.link.refresh_ip();
        self.plug.check(&self.link.hub);
        while let Ok(action) = self.link.actions.try_recv() {
            self.act(action);
        }
        let cue = self.hub().fly();
        let state = self.hub().state();
        self.follow(comp, &state);
        self.resize(comp);
        let stats = comp.frame(&mut self.stage)?;
        self.gpu_ms = stats.gpu_ms;
        let (wave, spectrum) = self.stage.player.picture.milkdrop().sound();
        // the DEVICE deck on CLOCK, with no deck leading, publishes its
        // generator's reading instead of MilkDrop's silent test pulse, so the
        // cuts' energy and the pilot's context move with the clock
        // the generator's linear spectrum replaces MilkDrop's silent one for
        // the cuts' energy; the wave stays MilkDrop's own (the HUD's scope)
        let (levels, spec_ref): ([f32; 3], &[f32]) = match &self.stage.generated {
            Some(g) => (g.levels(), &g.linear[..]),
            None => (self.stage.player.picture.milkdrop().levels(), &spectrum[..]),
        };
        let sound = Sound::new(&wave, spec_ref, levels);
        comp.set_bass(levels[0]);
        self.meters = levels;
        let telemetry = self.meter.sample(&stats, sound);
        self.hub().publish(telemetry);
        self.tend(state.autopilot || self.rotation.auto);
        if state.autopilot {
            // the droid's own pilot drives scenes and cuts on the music's
            // phrases; V1Z's rotation and cue-tied advance rest beside it
            let clock = self.pilot_clock(&state);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            for action in self.pilot.step(&clock, now) {
                self.pilot_act(action);
            }
        } else {
            self.switch(hud::track_key(&state.now).as_deref());
            if cue && self.rotation.auto {
                self.advance(false, hud::CUE_BLEND);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grounded_pilot_cycles_nothing_and_one_lane_wakes_alone() {
        assert!(!cycling(Lane::Scenes, false) && !cycling(Lane::Cuts, false));
        let held = [false, false];
        assert_eq!(turned(held, Lane::Scenes, true), [true, false]);
        assert_eq!(turned(held, Lane::Cuts, true), [false, true]);
        assert_eq!(turned([true, true], Lane::Scenes, false), [false, true]);
    }
}
