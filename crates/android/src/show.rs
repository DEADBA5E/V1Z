//! The renderer's show: V1Z's MilkDrop stage, its preset rotation and pacing,
//! ported from V1Z's Android app (MIT) and driven by the hub's actions. The
//! native WGSL scenes (`native/`) join the same rotation: loading one switches
//! the stage from MilkDrop to a full-frame shader pass and back.

use crate::bundle::Files;
use crate::link::Link;
use crate::native;
use hud::{Action, Hub, Level, Meter, Pace, Rotation, Sound};
use milkdrop::presets::Library;
use milkdrop::{Config, Milkdrop};
use render::{Compositor, FrameInfo, Gpu, Scene};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tracker::{CueAction, Model, Tracker};

const BLEND: f32 = 2.7;
const HISTORY: usize = 64;
const MESH: u32 = 32;
const REDUCED: f32 = 2.0 / 3.0;
/// MilkDrop's size under a native scene: it is still stepped, because its
/// hearing (levels, spectrum) feeds the scene, but nobody sees its picture, so
/// it draws one pixel in a hundred.
const UNSEEN: f32 = 0.1;
/// A MilkDrop preset with no equations, no wave and no shapes: what MilkDrop
/// steps under a native scene, where only its hearing is wanted.
const QUIET: &str = "[preset00]\nfDecay=0.000\nnWaveMode=0\nfWaveAlpha=0.000\nbAdditiveWaves=0\nbMaximizeWaveColor=0\nfWarpAnimSpeed=0.000\nwarp=0.000\nzoom=1.000\nrot=0.000\nob_size=0.000\nib_size=0.000\nnMotionVectorsX=0.000\nnMotionVectorsY=0.000\nmv_a=0.000\n";
const SKIP: [&str; 5] = ["strobe", "empty", "broken", "transition", "slow"];
const SWITCH_SECONDS: f32 = 30.0;
/// A NEXT/RANDOM within this long of the scene loading is a skip (a no).
const SKIP_SECONDS: Duration = Duration::from_secs(3);

/// One thing the rotation can play: a MilkDrop preset, or a native WGSL scene.
#[derive(Clone, Debug, PartialEq, Eq)]
enum SceneId {
    Milkdrop(PathBuf),
    Native(String),
}

impl SceneId {
    fn name(&self, library: &Library) -> String {
        match self {
            SceneId::Milkdrop(path) => library.name(path),
            SceneId::Native(name) => name.clone(),
        }
    }
}

/// The three accent colors a native scene colors itself with: the palette's
/// three accent stops, skipping the base. The hub publishes the palette, not
/// the accents; the three accent stops are what its UI shows as the swatch.
fn accents(state: &hud::State) -> [[f32; 3]; 3] {
    let (_, stops) = render::art::PALETTES
        .iter()
        .find(|(name, _)| *name == state.art_palette.as_str())
        .unwrap_or(&render::art::PALETTES[0]);
    let rgb = |hex: u32| {
        [
            ((hex >> 16) & 0xff) as f32 / 255.0,
            ((hex >> 8) & 0xff) as f32 / 255.0,
            (hex & 0xff) as f32 / 255.0,
        ]
    };
    [rgb(stops[1]), rgb(stops[2]), rgb(stops[3])]
}

struct Stage {
    hub: Arc<Hub>,
    md: Milkdrop,
    /// The loudest value MilkDrop's spectrum has shown, the scale of the scene's.
    spectrum_peak: f32,
    /// Where the scene's own time went last frame, in ms: hearing,
    /// MilkDrop's step, the native scene.
    cost: [f32; 3],
    synth: hud::Synth,
    audio: &'static str,
    /// The DEVICE deck's generator reading, when the device is on CLOCK and
    /// no deck is leading: it replaces MilkDrop's levels and spectrum.
    generated: Option<droid::device::Reading>,
    warp: Vec<[f32; 2]>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    native: Option<Box<dyn native::Native>>,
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
        let heard = self.listen();
        let heard = heard.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice()));
        let listened = Instant::now();
        if let Err(e) = self.md.frame(info.time, heard) {
            self.hub.log("milkdrop", Level::Error, format!("{e:#}"));
        }
        let stepped = Instant::now();
        let ms = |d: Duration| d.as_secs_f32() * 1000.0;
        self.cost = [ms(listened - began), ms(stepped - listened), 0.0];
        for (fatal, m) in self.md.messages() {
            self.hub.log(
                "milkdrop",
                if fatal { Level::Error } else { Level::Warn },
                m,
            );
        }
        // the DEVICE deck on CLOCK, with no deck leading, replaces MilkDrop's
        // levels and spectrum with its generator's reading
        self.generated = (self.audio == "device")
            .then(crate::mic::generated)
            .flatten();
        if let Some(scene) = &mut self.native {
            let state = self.hub.state();
            let now = Instant::now();
            let beat = self
                .hub
                .lead()
                .map_or(info.time as f32 * 2.0, |lead| lead.beats(now) as f32);
            // The spectrum: the generator's when the device is on CLOCK, the
            // mic's when it is what is heard, else whatever MilkDrop is hearing.
            let spectrum = match self.generated {
                Some(g) => g.spectrum,
                None if self.audio == mix::Heard::Microphone.label() => crate::mic::spectrum(),
                None => {
                    let (_, linear) = self.md.sound();
                    scene::spectrum::fold(&linear, 22050.0, &mut self.spectrum_peak)
                }
            };
            let levels = self
                .generated
                .map_or_else(|| self.md.levels(), |g| g.levels());
            scene.frame(&mut native::Frame {
                device: &self.device,
                queue: &self.queue,
                enc,
                target,
                info: native::Info {
                    time: info.time,
                    width: info.width,
                    height: info.height,
                },
                beat,
                levels,
                spectrum,
                accents: accents(&state),
            });
            self.cost[2] = ms(stepped.elapsed());
        } else {
            self.md.blit(&gpu.device, enc, target, info.format);
        }
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        let (w, h) = self.md.warp(&mut self.warp);
        Some((&self.warp, w, h))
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

fn tags(files: &Files) -> anyhow::Result<HashMap<String, Vec<String>>> {
    #[derive(serde::Deserialize)]
    struct Survey {
        presets: HashMap<String, Vec<String>>,
    }
    let survey: Survey = serde_json::from_slice(&std::fs::read(files.root.join("presets.json"))?)?;
    Ok(survey.presets)
}

/// The MilkDrop library, and the presets to keep out of the rotation: those
/// tagged with a [`SKIP`] word. (The droid's own `skipped.txt` is applied in
/// `Show::new`, where the native scenes are too.)
fn library(
    files: &Files,
    tags: &HashMap<String, Vec<String>>,
    seed: u64,
) -> anyhow::Result<(Library, HashSet<PathBuf>)> {
    let library = Library::scan(&files.presets, seed);
    anyhow::ensure!(
        !library.presets.is_empty(),
        "no presets in {}",
        files.presets.display()
    );
    let avoided: HashSet<PathBuf> = library
        .presets
        .iter()
        .filter(|p| {
            tags.get(&library.name(p.as_path()))
                .is_some_and(|t| t.iter().any(|t| SKIP.contains(&t.as_str())))
        })
        .cloned()
        .collect();
    Ok((library, avoided))
}

pub struct Show {
    abandoned: u32,
    blackout: bool,
    drawn: Option<Instant>,
    followed: Option<PathBuf>,
    heavy: HashSet<PathBuf>,
    history: Vec<SceneId>,
    library: Library,
    link: Link,
    loaded: Instant,
    meter: Meter,
    meters: [f32; 3],
    native: native::Scenes,
    pace: Pace,
    output: (u32, u32),
    palette: String,
    plug: crate::lights::Plug,
    rotation: Rotation,
    scene: (u32, u32),
    skipped: PathBuf,
    /// How many scenes are in `skipped.txt`.
    skipped_count: usize,
    /// The tag-based skips (strobe, broken, ...), to restore when the list clears.
    tag_avoided: HashSet<PathBuf>,
    stage: Stage,
    /// The rotation's order: every scene, shuffled.
    order: Vec<SceneId>,
    cursor: usize,
    rng: u64,
    /// MilkDrop presets removed from the rotation (slow, frozen, skipped).
    avoided: HashSet<PathBuf>,
    /// Native scenes removed from the rotation (a shader that won't compile).
    avoided_native: HashSet<String>,
    /// The droid's own pilot, used instead of V1Z's autopilot when AUTOPILOT is on.
    pilot: droid::pilot::Pilot,
    /// The taste file, in the app's files dir beside `skipped.txt`.
    pilot_file: PathBuf,
    /// What the GPU spent on the last frame it has timed (0 when it cannot).
    gpu_ms: f32,
    /// A preset that does nothing, for MilkDrop to step while a native scene
    /// is the picture, and whether it is the one loaded.
    quiet: (PathBuf, bool),
}

impl Show {
    pub fn new(comp: &Compositor, files: &Files) -> anyhow::Result<Self> {
        let gpu = comp.gpu();
        let (width, height) = comp.scene_size();
        let seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as u64;
        let tags = tags(files)?;
        let (library, mut avoided) = library(files, &tags, seed)?;
        let tag_avoided = avoided.clone();
        let native = native::Scenes::scan(&files.root);
        let mut avoided_native: HashSet<String> = HashSet::new();
        for name in std::fs::read_to_string(&files.skipped)
            .unwrap_or_default()
            .lines()
        {
            if let Some(path) = library.find(name).map(Path::to_path_buf) {
                avoided.insert(path);
            } else if scene::is_native(name) && native.has(name) {
                avoided_native.insert(name.to_owned());
            }
        }
        let hidden = tags
            .iter()
            .filter(|(_, t)| t.iter().any(|t| SKIP.contains(&t.as_str())))
            .map(|(name, _)| name.clone())
            .collect();
        let link = Link::start(files, hidden)?;
        let hub = link.hub.clone();
        let cfg = Config {
            root: files.root.clone(),
            preset_dir: Some(files.presets.clone()),
            width,
            height,
            // MilkDrop's own dice (a preset's random start), by the clock too
            seed: seed as u32 | 1,
            mesh: crate::property("debug.v1z.mesh")
                .and_then(|m| m.parse().ok())
                .unwrap_or(MESH),
            ..Config::default()
        };
        let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
        let log = hub.clone();
        md.set_log(move |m| log.log("milkdrop", Level::Warn, m));
        let mut order: Vec<SceneId> = library
            .presets
            .iter()
            .filter(|p| !avoided.contains(*p))
            .map(|p| SceneId::Milkdrop(p.clone()))
            .chain(native.names().iter().map(|n| SceneId::Native(n.clone())))
            .collect();
        let mut rng = seed | 1;
        for i in (1..order.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let j = (rng % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        // The pilot's world: every scene by full name, the cuts by name, and
        // the taste file in the app's own storage.
        let scene_names: Vec<String> = order.iter().map(|s| s.name(&library)).collect();
        let cut_names = crate::cuts::web_names(&files.root);
        let pilot_file = files.pilot.clone();
        // written fresh each start: it is ours, and tiny
        let quiet = files.root.join("quiet.milk");
        let _ = std::fs::write(&quiet, QUIET);
        let quiet = (quiet, false);
        let pilot = droid::pilot::Pilot::from_file(&pilot_file, &scene_names, &cut_names, seed);
        let total = library.presets.len() + native.names().len();
        hub.log(
            "deadsh0w",
            Level::Info,
            format!(
                "{} scenes, skipping {}",
                total,
                avoided.len() + avoided_native.len()
            ),
        );
        hub.update(|s| {
            s.presets = total as u32;
            // AUTOPILOT owns the timer now; V1Z's AUTO is always off
            s.auto_switch = false;
            s.switch_seconds = SWITCH_SECONDS;
        });
        let mut show = Self {
            abandoned: 0,
            blackout: false,
            drawn: None,
            followed: None,
            heavy: HashSet::new(),
            history: vec![],
            library,
            link,
            loaded: Instant::now(),
            meter: Meter::default(),
            meters: [0.0; 3],
            pace: Pace::new(
                Duration::from_secs_f64(comp.period_ms() / 1000.0),
                Instant::now(),
            ),
            native,
            output: comp.size(),
            palette: String::new(),
            plug: Default::default(),
            rotation: Rotation::new(SWITCH_SECONDS, Instant::now()),
            scene: (width, height),
            skipped: files.skipped.clone(),
            skipped_count: std::fs::read_to_string(&files.skipped)
                .unwrap_or_default()
                .lines()
                .count(),
            tag_avoided,
            stage: Stage {
                hub,
                md,
                spectrum_peak: 0.0,
                cost: [0.0; 3],
                synth: Default::default(),
                audio: "",
                generated: None,
                warp: vec![],
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
                native: None,
            },
            order,
            cursor: 0,
            rng,
            avoided,
            avoided_native,
            pilot,
            pilot_file,
            gpu_ms: 0.0,
            quiet,
        };
        // The scenes csquared put in the skipped list are never played again.
        for name in std::fs::read_to_string(&files.skipped)
            .unwrap_or_default()
            .lines()
        {
            show.pilot.skip_forever(name);
        }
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

    fn load_milkdrop(&mut self, path: &Path, blend: f32) -> bool {
        let start = Instant::now();
        self.rotation.switched(start);
        let name = self.library.name(path);
        let loaded = self.stage.md.load(path, blend);
        self.quiet.1 = false;
        self.pace.restart(Instant::now());
        match loaded {
            Ok(()) => {
                // MilkDrop is the picture again: a native scene on air steps down
                self.stage.native = None;
                self.loaded = Instant::now();
                self.set_reduced(self.heavy.contains(path));
                self.hub().log(
                    "milkdrop",
                    Level::Info,
                    format!("{name} ({:.0} ms)", start.elapsed().as_secs_f32() * 1000.0),
                );
                self.hub().update(|s| s.preset = name.clone());
                crate::lights::advance(blend);
                true
            }
            Err(e) => {
                self.hub()
                    .log("milkdrop", Level::Warn, format!("skipping {name}: {e:#}"));
                if self.gave_up() {
                    self.hub().log(
                        "deadsh0w",
                        Level::Warn,
                        format!("takes too long to compile, won't play again: {name}"),
                    );
                    self.avoid(&SceneId::Milkdrop(path.to_path_buf()));
                }
                false
            }
        }
    }

    fn load_native(&mut self, name: &str) -> bool {
        let start = Instant::now();
        self.rotation.switched(start);
        self.pace.restart(Instant::now());
        match self.native.open(&self.stage.device, name) {
            Ok(scene) => {
                self.stage.native = Some(scene);
                self.stage.md.set_scale(UNSEEN);
                // MilkDrop goes on hearing for the scene (levels, spectrum),
                // but a preset's equations are most of a frame's work on the
                // CPU and nobody sees them: it steps one that has none.
                if !self.quiet.1 {
                    self.quiet.1 = self.stage.md.load(&self.quiet.0, 0.0).is_ok();
                }
                self.loaded = Instant::now();
                let (w, h) = self.scene;
                self.hub().update(|s| {
                    s.preset = name.to_owned();
                    s.output = format!("{}x{} · scene {}x{}", self.output.0, self.output.1, w, h);
                });
                self.hub().log(
                    "scene",
                    Level::Info,
                    format!("{name} ({:.0} ms)", start.elapsed().as_secs_f32() * 1000.0),
                );
                true
            }
            Err(e) => {
                self.hub()
                    .log("scene", Level::Error, format!("skipping {name}: {e:#}"));
                self.avoided_native.insert(name.to_owned());
                false
            }
        }
    }

    fn play(&mut self, scene: SceneId, blend: f32) -> bool {
        let loaded = match &scene {
            SceneId::Milkdrop(path) => self.load_milkdrop(path, blend),
            SceneId::Native(name) => self.load_native(name),
        };
        if loaded {
            self.history.push(scene);
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
        }
        loaded
    }

    fn playable(&self, scene: &SceneId) -> bool {
        match scene {
            SceneId::Milkdrop(path) => {
                let all_avoided = self.avoided.len() == self.library.presets.len();
                (all_avoided && self.native.names().is_empty()) || !self.avoided.contains(path)
            }
            SceneId::Native(name) => !self.avoided_native.contains(name),
        }
    }

    fn shuffle(&mut self) {
        let order = &mut self.order;
        for i in (1..order.len()).rev() {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 7;
            self.rng ^= self.rng << 17;
            let j = (self.rng % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        self.cursor = 0;
    }

    fn next_scene(&mut self) -> Option<SceneId> {
        if self.order.is_empty() {
            return None;
        }
        let len = self.order.len();
        for _ in 0..len {
            if self.cursor >= len {
                self.shuffle();
            }
            let scene = self.order[self.cursor].clone();
            self.cursor += 1;
            if self.playable(&scene) {
                return Some(scene);
            }
        }
        // everything is avoided: play the next in the order anyway
        if self.cursor >= len {
            self.shuffle();
        }
        let scene = self.order[self.cursor].clone();
        self.cursor += 1;
        Some(scene)
    }

    fn random_scene(&mut self) -> Option<SceneId> {
        if self.order.is_empty() {
            return None;
        }
        let len = self.order.len();
        for _ in 0..len {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 7;
            self.rng ^= self.rng << 17;
            let i = (self.rng % len as u64) as usize;
            let scene = self.order[i].clone();
            if self.playable(&scene) {
                return Some(scene);
            }
        }
        Some(self.order[0].clone())
    }

    fn advance(&mut self, random: bool, blend: f32) {
        for _ in 0..16 {
            let Some(scene) = (if random {
                self.random_scene()
            } else {
                self.next_scene()
            }) else {
                return;
            };
            if self.play(scene, blend) {
                return;
            }
        }
    }

    pub fn next(&mut self) {
        self.advance(false, BLEND);
    }

    pub fn back(&mut self) {
        if self.history.len() > 1 {
            self.history.pop();
            let scene = self.history[self.history.len() - 1].clone();
            let _ = match &scene {
                SceneId::Milkdrop(path) => self.load_milkdrop(path, BLEND),
                SceneId::Native(name) => self.load_native(name),
            };
        }
    }

    fn set_reduced(&mut self, reduced: bool) {
        let scale = if reduced { REDUCED } else { 1.0 };
        self.stage.md.set_scale(scale);
        let (w, h) = self.stage.md.size();
        let side = |n: u32| (n as f32 * scale).round() as u32;
        let output = self.output;
        self.hub().update(|s| {
            s.output = format!("{}x{} · scene {}x{}", output.0, output.1, side(w), side(h))
        });
    }

    fn too_slow(&mut self) {
        let Some(scene) = self.history.last().cloned() else {
            return;
        };
        match &scene {
            SceneId::Native(name) => {
                if self.avoided_native.insert(name.clone()) {
                    self.hub().log(
                        "deadsh0w",
                        Level::Info,
                        format!("too slow here, won't play again: {name}"),
                    );
                }
                if self.rotation.auto {
                    self.history.pop();
                    self.next();
                }
            }
            SceneId::Milkdrop(path) => {
                let name = self.library.name(path);
                if self.heavy.insert(path.clone()) {
                    self.hub().log(
                        "deadsh0w",
                        Level::Info,
                        format!("drawing at a lower resolution: {name}"),
                    );
                    self.set_reduced(true);
                    self.pace.restart(Instant::now());
                    return;
                }
                if !self.rotation.auto {
                    return;
                }
                self.history.pop();
                self.hub().log(
                    "deadsh0w",
                    Level::Info,
                    format!("too slow here, won't play again: {name}"),
                );
                self.avoid(&SceneId::Milkdrop(path.clone()));
                self.next();
            }
        }
    }

    fn avoid(&mut self, scene: &SceneId) {
        let name = scene.name(&self.library);
        match scene {
            SceneId::Milkdrop(path) => {
                self.avoided.insert(path.clone());
            }
            SceneId::Native(n) => {
                self.avoided_native.insert(n.clone());
            }
        }
        self.skipped_count += 1;
        self.pilot.skip_forever(&name);
        let _ = self.pilot.save(&self.pilot_file);
        let saved = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.skipped)
            .and_then(|mut f| writeln!(f, "{name}"));
        if let Err(e) = saved {
            self.hub().log(
                "deadsh0w",
                Level::Warn,
                format!("can't remember {name}: {e}"),
            );
        }
    }

    fn gave_up(&mut self) -> bool {
        let abandoned = self.stage.md.abandoned();
        std::mem::replace(&mut self.abandoned, abandoned) != abandoned
    }

    fn froze(&mut self) {
        let now = Instant::now();
        if self.stage.md.loading() {
            self.loaded = now;
            self.pace.restart(now);
        }
        if self.gave_up()
            && let Some(scene) = self.history.pop()
        {
            self.avoid(&scene);
            self.next();
        }
        let Some(stall) = self
            .drawn
            .replace(now)
            .and_then(|drawn| hud::froze(self.loaded, drawn, now))
        else {
            return;
        };
        let Some(scene) = self.history.last().cloned() else {
            return;
        };
        self.hub().log(
            "deadsh0w",
            Level::Info,
            format!(
                "froze for {:.1} s, won't play again: {}",
                stall.as_secs_f32(),
                scene.name(&self.library)
            ),
        );
        self.avoid(&scene);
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
        if let Some(cut) = cut {
            // the autopilot's cut changes use the drawer's transition
            crate::transition::note(None);
            if cut.is_empty() {
                self.hub().update(|s| s.cut.clear());
            } else {
                self.hub().load_cut(cut);
            }
        }
        if let Some(scene) = scene {
            let name = scene.trim_end_matches(".milk").trim_end_matches(".wgsl");
            if let Some(path) = self.library.find(name).map(Path::to_path_buf) {
                self.play(SceneId::Milkdrop(path), BLEND);
            } else if scene::is_native(name) && self.native.has(name) {
                self.play(SceneId::Native(name.to_owned()), BLEND);
            }
        }
        self.hub().log("pilot", Level::Info, why);
    }

    /// The time to sleep before the next frame, to hold the output's rate.
    pub fn wait(&mut self) -> Duration {
        self.pace.wait(Instant::now())
    }

    /// The tracker on other screens.
    pub fn remote(&self) -> &crate::remote::Remote {
        &self.link.remote
    }

    pub fn decks(&self) -> Option<&Arc<prodjlink::Link>> {
        self.link.decks.as_ref()
    }

    /// Every scene the rotation can play, by name.
    pub fn presets(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .library
            .presets
            .iter()
            .map(|p| self.library.name(p))
            .collect();
        names.extend(self.native.names().iter().cloned());
        names
    }

    /// A scene downloaded from the server joins the rotation, so NEXT and
    /// RANDOM deal it and the SCENES page lists it without a restart.
    pub fn add_scene(&mut self, name: &str) {
        if !scene::is_native(name) || !self.native.has(name) {
            return;
        }
        self.native.add(name.to_owned());
        if !self
            .order
            .iter()
            .any(|s| matches!(s, SceneId::Native(n) if n == name))
        {
            self.order.push(SceneId::Native(name.to_owned()));
        }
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
        self.skipped_count
    }

    /// The manager marked a scene or cut hide or keep: make it so now, without
    /// waiting for a restart. `skipped.txt` has already been written by the
    /// library store; here the in-memory rotation is told. A tag-based skip
    /// (strobe, broken, ...) is never lifted by the manager.
    pub fn set_skipped(&mut self, name: &str, hidden: bool) {
        let name = name
            .trim_end_matches(".milk")
            .trim_end_matches(".wgsl")
            .trim_end_matches(".js");
        if hidden {
            if let Some(path) = self.library.find(name).map(Path::to_path_buf) {
                if self.avoided.insert(path) {
                    self.skipped_count += 1;
                }
            } else if scene::is_native(name)
                && self.native.has(name)
                && self.avoided_native.insert(name.to_owned())
            {
                self.skipped_count += 1;
            }
        } else if let Some(path) = self.library.find(name).map(Path::to_path_buf) {
            if !self.tag_avoided.contains(&path) && self.avoided.remove(&path) {
                self.skipped_count = self.skipped_count.saturating_sub(1);
            }
        } else if scene::is_native(name) && self.avoided_native.remove(name) {
            self.skipped_count = self.skipped_count.saturating_sub(1);
        }
    }

    /// Clear the skipped list: those scenes play again. The tag-based skips
    /// (strobe, broken, ...) stay.
    pub fn clear_skipped(&mut self) {
        if self.skipped_count == 0 {
            return;
        }
        let _ = std::fs::write(&self.skipped, "");
        self.avoided = self.tag_avoided.clone();
        self.avoided_native.clear();
        self.skipped_count = 0;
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
        let name = name.trim_end_matches(".milk").trim_end_matches(".wgsl");
        let from = self.history.last().map(|s| s.name(&self.library));
        let loaded = if let Some(path) = self.library.find(name).map(Path::to_path_buf) {
            self.play(SceneId::Milkdrop(path), BLEND)
        } else if scene::is_native(name) && self.native.has(name) {
            self.play(SceneId::Native(name.to_owned()), BLEND)
        } else {
            self.hub().log(
                "milkdrop",
                Level::Warn,
                format!("no preset named {name:?} in the library"),
            );
            false
        };
        if loaded {
            let ctx = self.context_now();
            if cue {
                self.pilot.cued_scene(name, ctx);
            } else {
                self.pilot.picked_scene(name, ctx);
                if let Some(from) = from {
                    self.pilot.scene_followed(&from, name);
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

    /// The scene on air was skipped quickly: a no for it.
    fn note_current_scene_skip(&mut self) {
        if self.loaded.elapsed() >= SKIP_SECONDS {
            return;
        }
        if let Some(prev) = self.history.last().map(|s| s.name(&self.library)) {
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
                self.back();
                if let Some(now) = self.history.last().map(|s| s.name(&self.library)) {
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
            let prev = self.history.last().map(|s| s.name(&self.library));
            if let Some(prev) = &prev {
                let ctx = self.context_now();
                self.pilot.ended_scene(prev, ctx);
            }
            self.next();
            if let (Some(prev), Some(now)) =
                (prev, self.history.last().map(|s| s.name(&self.library)))
            {
                self.pilot.scene_followed(&prev, &now);
            }
            let _ = self.pilot.save(&self.pilot_file);
        } else if self.pace.too_slow(Instant::now()) {
            self.too_slow();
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
        self.stage.cost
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
        let stats = comp.frame(&mut self.stage)?;
        self.gpu_ms = stats.gpu_ms;
        let (wave, spectrum) = self.stage.md.sound();
        // the DEVICE deck on CLOCK, with no deck leading, publishes its
        // generator's reading instead of MilkDrop's silent test pulse, so the
        // cuts' energy and the pilot's context move with the clock
        // the generator's linear spectrum replaces MilkDrop's silent one for
        // the cuts' energy; the wave stays MilkDrop's own (the HUD's scope)
        let (levels, spec_ref): ([f32; 3], &[f32]) = match &self.stage.generated {
            Some(g) => (g.levels(), &g.linear[..]),
            None => (self.stage.md.levels(), &spectrum[..]),
        };
        let sound = Sound::new(&wave, spec_ref, levels);
        comp.set_bass(levels[0]);
        self.meters = levels;
        let telemetry = self.meter.sample(&stats, sound);
        self.hub().publish(telemetry);
        self.froze();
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
