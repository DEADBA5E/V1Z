use crate::audio::Pcm;
use hud::{Hub, Level, Rotation, Sound, Synth};
use render::{Compositor, FrameInfo, Gpu, Placeholder, Scene};
use stage::{Heard, Picture, Player, Refused, Registry, Resolution, Setup, Sources, Tags, Tier, Trouble};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Avoid {
    pub tags: Tags,
    pub skip: Vec<String>,
}

impl Avoid {
    pub fn load(path: &Path, skip: Vec<String>) -> anyhow::Result<Self> {
        Ok(Self { tags: stage::tags(&std::fs::read(path)?)?, skip })
    }

    pub fn hidden(&self) -> HashSet<String> {
        self.tags.iter().filter(|(_, t)| t.iter().any(|t| self.skip.contains(t))).map(|(name, _)| name.clone()).collect()
    }
}

pub enum Engine {
    Placeholder(Placeholder),
    Milkdrop(Box<MilkScene>),
}

impl Scene for Engine {
    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        match self {
            Engine::Placeholder(p) => p.render(gpu, enc, target, info),
            Engine::Milkdrop(m) => m.render(gpu, enc, target, info),
        }
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        match self {
            Engine::Placeholder(_) => None,
            Engine::Milkdrop(m) => m.player.picture.warp(),
        }
    }
}

impl Engine {
    pub fn sound(&mut self, time: f64) -> Sound {
        match self {
            Engine::Placeholder(_) => hud::meter::synthetic(time),
            Engine::Milkdrop(m) => {
                let md = m.player.picture.milkdrop();
                let (wave, spec) = md.sound();
                Sound::new(&wave, &spec, md.levels())
            }
        }
    }
}

pub struct MilkScene {
    player: Player,
    pub pcm: Arc<Pcm>,
    synth: Synth,
    hub: Arc<Hub>,
    pub rotation: Rotation,
    pub blend: f32,
    audio: String,
    cost: Cost,
    window: Option<(Instant, Option<u64>)>,
    trace: Vec<String>,
    switches: u64,
    switch_missed: u64,
    slow: (Option<Instant>, u32),
}

#[derive(Default)]
struct Cost {
    frames: u32,
    total: f64,
    replay: f64,
    draws: u64,
    worst: f64,
    since: Option<Instant>,
}

impl Cost {
    fn push(&mut self, ms: f64, replay: f64, draws: u64) {
        self.since.get_or_insert_with(Instant::now);
        self.frames += 1;
        self.total += ms;
        self.replay += replay;
        self.draws += draws;
        self.worst = self.worst.max(ms);
    }

    fn report(&mut self) -> Option<String> {
        if self.since?.elapsed().as_secs() < 10 {
            return None;
        }
        let n = self.frames.max(1) as f64;
        let s = format!(
            "frame cost avg {:.1} ms (engine {:.1}, replay {:.1}), worst {:.0} ms, {:.0} draws",
            self.total / n,
            (self.total - self.replay) / n,
            self.replay / n,
            self.worst,
            self.draws as f64 / n
        );
        *self = Cost::default();
        Some(s)
    }
}

pub struct Library {
    pub presets: PathBuf,
    pub textures: PathBuf,
    pub milkdrop: PathBuf,
    pub scenes: PathBuf,
    pub state: PathBuf,
}

impl Library {
    fn root(&self) -> anyhow::Result<PathBuf> {
        let root = self.state.join("milkdrop");
        std::fs::create_dir_all(&root)?;
        for (name, target) in [("data", self.milkdrop.join("data")), ("textures", self.textures.clone()), (scene::DIR, self.scenes.clone())] {
            let link = root.join(name);
            let _ = std::fs::remove_file(&link).or_else(|_| std::fs::remove_dir(&link));
            link_dir(&std::path::absolute(target)?, &link)?;
        }
        Ok(root)
    }
}

#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    junction::create(target, link)
}

pub fn seed() -> anyhow::Result<u64> {
    Ok(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos() as u64)
}

pub struct Options<'a> {
    pub library: &'a Library,
    pub avoid: &'a Avoid,
    pub scene: Option<(u32, u32)>,
    pub switch_seconds: f32,
    pub blend: f32,
    pub seed: Option<u64>,
}

impl MilkScene {
    pub fn new(comp: &mut Compositor, opts: Options<'_>, pcm: Arc<Pcm>, hub: Arc<Hub>) -> anyhow::Result<Self> {
        let t0 = Instant::now();
        let Options { library, avoid, scene, switch_seconds, blend, seed } = opts;
        let seed = seed.map_or_else(self::seed, Ok)?;
        let root = library.root()?;
        let registry = Registry::scan(
            Sources { presets: &library.presets, root: &root, tags: &avoid.tags, skip: &avoid.skip, skipped: Some(library.state.join("skipped.txt")) },
            seed,
        );
        let mut resolution = Resolution::new(comp.size(), Tier::of(&comp.gpu().adapter.get_info()), Some(library.state.join("resolution")));
        resolution.pin(None, scene);
        let size = resolution.plan().scene;
        comp.resize_scene(size.0, size.1);
        let setup = Setup { root, presets: Some(library.presets.clone()), quiet: library.state.join("quiet.milk"), size, seed: 1, mesh: milkdrop::MESH };
        let mut picture = Picture::new(comp.gpu(), setup)?;
        let log_hub = hub.clone();
        picture.milkdrop().set_log(move |s| log_hub.log("milkdrop", Level::Warn, s));
        hub.log("milkdrop", Level::Info, format!("MilkDrop 2.25c up in {:.0} ms, {} scenes, presets in {}", t0.elapsed().as_secs_f64() * 1000.0, registry.len(), library.presets.display()));
        if registry.avoided() > 0 {
            hub.log("milkdrop", Level::Info, format!("auto-switch skips {} scenes tagged {} or too slow here", registry.avoided(), avoid.skip.join(", ")));
        }
        hub.update(|s| {
            s.engine = "MilkDrop 2.25c".into();
            s.scene = "milkdrop".into();
            s.presets = registry.len() as u32;
            s.auto_switch = true;
            s.switch_seconds = switch_seconds;
        });
        let player = Player::new(registry, picture, resolution, 1000.0 / comp.period_ms());
        let mut me = Self { player, pcm, synth: Synth::default(), hub, rotation: Rotation::new(switch_seconds, Instant::now()), blend, audio: String::new(), cost: Cost::default(), window: None, trace: vec![], switches: 0, switch_missed: 0, slow: (None, 0) };
        me.switch(false, 0.0);
        Ok(me)
    }

    pub fn switch(&mut self, random: bool, blend: f32) {
        for _ in 0..8 {
            let Some(scene) = (if random { self.player.registry.random() } else { self.player.registry.next() }) else { return };
            if self.play(&scene, blend) {
                return;
            }
        }
    }

    fn play(&mut self, scene: &stage::Scene, blend: f32) -> bool {
        let (t0, name) = (Instant::now(), &scene.name);
        self.rotation.switched(t0);
        match self.player.play(scene, blend) {
            Ok(()) => {
                self.window = Some((Instant::now(), self.window.and_then(|(_, base)| base)));
                self.hub.set_preset(name.clone(), blend);
                self.hub.log("milkdrop", Level::Info, format!("{name} ({:.0} ms)", t0.elapsed().as_secs_f64() * 1000.0));
                true
            }
            Err(Refused { why, forever }) => {
                self.hub.log("milkdrop", Level::Warn, format!("skipping {name}: {why:#}"));
                if forever {
                    self.ban(name, "does not compile here");
                }
                false
            }
        }
    }

    fn ban(&mut self, name: &str, why: &str) {
        self.hub.log("milkdrop", Level::Info, format!("{why}, won't play again: {name}"));
        if let Err(e) = self.player.registry.avoid(name) {
            self.hub.log("milkdrop", Level::Warn, format!("can't remember {name}: {e}"));
        }
    }

    pub fn unseen(&mut self) {
        self.player.unseen();
    }

    pub fn resize(&mut self, comp: &mut Compositor) {
        self.player.set_display(comp.size(), None);
        match self.player.resized() {
            Ok(Some(plan)) => comp.resize_scene(plan.scene.0, plan.scene.1),
            Ok(None) => {}
            Err(e) => self.hub.log("milkdrop", Level::Error, format!("{e:#}")),
        }
    }

    pub fn drawn(&self) -> (u32, u32) {
        self.player.picture.drawn()
    }

    pub fn tend(&mut self) -> Duration {
        let changing = self.rotation.auto || self.hub.read(|s| s.autopilot);
        if let Some(trouble) = self.player.tend(changing) {
            let why = match &trouble {
                Trouble::Resized => String::new(),
                Trouble::Reduced(name) => {
                    self.hub.log("milkdrop", Level::Info, format!("drawing at a lower resolution: {name}"));
                    String::new()
                }
                Trouble::Slow(_) => "too slow here".into(),
                Trouble::Stuck(_) => "takes too long to compile".into(),
                Trouble::Froze(_, stall) => format!("froze for {:.1} s", stall.as_secs_f32()),
            };
            let cut = matches!(trouble, Trouble::Reduced(_) | Trouble::Slow(_)) && self.hub.rest_cut();
            if let Some(name) = trouble.ban().filter(|_| !cut) {
                self.ban(name, &why);
            }
            if trouble.over() {
                self.switch(false, self.blend);
            }
        }
        self.player.wait()
    }

    fn slow_due(&mut self) -> bool {
        if self.slow.0.is_some_and(|t| t.elapsed().as_secs() < 5) {
            self.slow.1 += 1;
            return false;
        }
        self.slow.0 = Some(Instant::now());
        true
    }

    pub fn observe(&mut self, missed: u64) {
        let Some((start, base)) = &mut self.window else { return };
        let base = *base.get_or_insert(missed);
        if start.elapsed().as_secs_f32() < 1.5 {
            return;
        }
        self.window = None;
        self.switches += 1;
        if missed > base {
            let worst = self.trace.iter().filter_map(|t| t.split('/').next()?.parse::<f64>().ok()).fold(0.0, f64::max);
            self.hub.log("milkdrop", Level::Warn, format!("switch missed {} vblanks (worst frame {worst:.0} ms)", missed - base));
            if std::env::var_os("V1Z_TRACE_SWITCH").is_some() {
                self.hub.log("milkdrop", Level::Info, format!("switch frames ms engine/replay: {}", self.trace.join(" ")));
            }
        }
        self.trace.clear();
        self.switch_missed += missed - base;
        if self.switches.is_multiple_of(10) {
            self.hub.log(
                "milkdrop",
                Level::Info,
                format!("{} switches: {} missed vblanks in the 1.5 s after each switch", self.switches, self.switch_missed),
            );
        }
    }

    pub fn step(&mut self, by: isize) {
        match self.player.registry.sibling(by) {
            Some(scene) => _ = self.play(&scene, self.blend),
            None => self.switch(false, self.blend),
        }
    }

    pub fn load_named(&mut self, name: &str) {
        match self.player.registry.find(name) {
            Some(scene) => _ = self.play(&scene, self.blend),
            None => self.hub.log("milkdrop", Level::Warn, format!("no scene named {name:?} in the library")),
        }
    }

    pub fn set_auto(&mut self, on: bool) {
        self.rotation.auto = on;
        self.rotation.switched(Instant::now());
        self.hub.update(|s| s.auto_switch = on);
    }

    pub fn tick(&mut self, track: Option<&str>) {
        let before = self.rotation.on_track();
        let due = self.rotation.due(Instant::now(), track);
        let on_track = self.rotation.on_track();
        if on_track != before {
            self.hub.update(|s| s.switch_on_track = on_track);
        }
        if due {
            self.switch(false, self.blend);
        }
    }

    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        let live = self.pcm.window(milkdrop::window_size());
        let lead = if live.is_none() { self.hub.lead() } else { None };
        let audio = lead.as_ref().map_or_else(|| self.pcm.label(), |l| format!("Link · deck {}", l.player));
        let window = live.or_else(|| Some(self.synth.window(&lead?, Instant::now(), milkdrop::window_size())));
        if let Some((l, r)) = &window {
            self.hub.publish_audio(l, r);
        }
        if audio != self.audio {
            self.audio = audio.clone();
            self.hub.update(|s| s.audio = audio);
        }
        let heard = Heard {
            audio: window.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice())),
            beat: self.hub.lead().map(|lead| lead.beats(Instant::now()) as f32),
            accents: render::art::scene_accents(&self.hub.read(|s| s.art_palette.clone())),
            ..Heard::default()
        };
        let before = self.player.picture.milkdrop().stats();
        if let Err(e) = self.player.picture.frame(gpu, enc, target, info, &heard) {
            self.hub.log("milkdrop", Level::Error, format!("{e:#}"));
        }
        let ms = f64::from(self.player.picture.cost()[0]);
        let after = self.player.picture.milkdrop().stats();
        self.cost.push(ms, (after.replay_us - before.replay_us) as f64 / 1000.0, after.draws - before.draws);
        if self.window.is_some() {
            self.trace.push(format!("{ms:.0}/{:.0}", (after.replay_us - before.replay_us) as f64 / 1000.0));
        }
        if ms > 20.0 && self.slow_due() {
            self.hub.log(
                "milkdrop",
                Level::Warn,
                format!(
                    "slow frame {ms:.0} ms{} (replay {:.1} ms, {} draws): {} new shaders, {} built here, {} waited",
                    match std::mem::take(&mut self.slow.1) {
                        0 => String::new(),
                        n => format!(" (+{n} more in 5 s)"),
                    },
                    (after.replay_us - before.replay_us) as f64 / 1000.0,
                    after.draws - before.draws,
                    after.shaders - before.shaders,
                    after.pipelines - before.pipelines,
                    after.waits - before.waits
                ),
            );
        }
        if let Some(summary) = self.cost.report() {
            self.hub.log("milkdrop", Level::Info, summary);
        }
        for (fatal, m) in self.player.picture.milkdrop().messages() {
            self.hub.log("milkdrop", if fatal { Level::Error } else { Level::Warn }, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_shipped_preset_tags() {
        let avoid = Avoid::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets.json")), vec!["strobe".into()]).unwrap();
        assert!(avoid.tags.values().any(|t| t.iter().any(|t| t == "strobe")));
    }
}
