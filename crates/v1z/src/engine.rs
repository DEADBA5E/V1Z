use crate::audio::Pcm;
use hud::{Hub, Level};
use milkdrop::presets::Library;
use milkdrop::{Config, Milkdrop};
use render::{FrameInfo, Gpu, Placeholder, Scene};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

#[derive(Default)]
pub struct Avoid {
    pub tags: HashMap<String, Vec<String>>,
    pub skip: Vec<String>,
}

impl Avoid {
    pub fn load(path: &Path, skip: Vec<String>) -> anyhow::Result<Self> {
        #[derive(serde::Deserialize)]
        struct File {
            presets: HashMap<String, Vec<String>>,
        }
        let file: File = serde_json::from_slice(&std::fs::read(path)?)?;
        Ok(Self { tags: file.presets, skip })
    }

    pub fn hidden(&self) -> std::collections::HashSet<String> {
        self.tags.iter().filter(|(_, t)| t.iter().any(|t| self.skip.contains(t))).map(|(name, _)| name.clone()).collect()
    }
}

#[derive(Debug)]
pub struct Rotation {
    pub auto: bool,
    pub switch_seconds: f32,
    heard: Option<String>,
    last_switch: Instant,
    track: Option<String>,
}

impl Rotation {
    pub fn new(switch_seconds: f32, now: Instant) -> Self {
        Self { auto: true, switch_seconds, heard: None, last_switch: now, track: None }
    }

    pub fn switched(&mut self, now: Instant) {
        self.last_switch = now;
    }

    pub fn on_track(&self) -> bool {
        self.track.is_some()
    }

    pub fn due(&mut self, now: Instant, track: Option<&str>) -> bool {
        let changed = track.is_some() && self.heard.as_deref() != track;
        if track.is_none() && self.track.is_some() {
            self.last_switch = now;
        }
        self.track = track.map(Into::into);
        if self.track.is_some() {
            self.heard.clone_from(&self.track);
        }
        if !self.auto {
            return false;
        }
        match track {
            Some(_) => changed,
            None => now.duration_since(self.last_switch).as_secs_f32() >= self.switch_seconds,
        }
    }
}

pub fn track_key(now: &hud::protocol::NowPlaying) -> Option<String> {
    (!now.title.is_empty() || !now.artist.is_empty()).then(|| format!("{}\u{1f}{}", now.artist, now.title))
}

pub struct Sound {
    pub waveform: Vec<u8>,
    pub spectrum: Vec<u8>,
    pub levels: [f32; 3],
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
            Engine::Milkdrop(m) => {
                let (w, h) = m.md.warp(&mut m.warp);
                Some((&m.warp, w, h))
            }
        }
    }
}

impl Engine {
    pub fn sound(&self, time: f64) -> Sound {
        match self {
            Engine::Placeholder(_) => crate::telemetry::synthetic(time),
            Engine::Milkdrop(m) => {
                let (wave, spec) = m.md.sound();
                Sound {
                    waveform: wave[..480].iter().map(|v| (v.clamp(-128.0, 127.0) as i8) as u8).collect(),
                    spectrum: spec.iter().map(|v| (v.max(0.0).sqrt() * 300.0).min(255.0) as u8).collect(),
                    levels: m.md.levels(),
                }
            }
        }
    }
}

pub struct MilkScene {
    md: Milkdrop,
    pub pcm: Arc<Pcm>,
    library: Library,
    current: Option<PathBuf>,
    hub: Arc<Hub>,
    pub rotation: Rotation,
    pub blend: f32,
    audio: String,
    cost: Cost,
    window: Option<(Instant, Option<u64>)>,
    warp: Vec<[f32; 2]>,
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

pub fn milkdrop_root(dir: &Path, textures: &Path) -> anyhow::Result<PathBuf> {
    let root = dir.join("milkdrop");
    std::fs::create_dir_all(&root)?;
    for (name, target) in [("data", Path::new(milkdrop::DATA_DIR).join("data")), ("textures", textures.to_path_buf())] {
        let link = root.join(name);
        let _ = std::fs::remove_file(&link).or_else(|_| std::fs::remove_dir(&link));
        link_dir(&std::path::absolute(target)?, &link)?;
    }
    Ok(root)
}

#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    junction::create(target, link)
}

impl MilkScene {
    #[allow(clippy::too_many_arguments)]
    pub fn new(gpu: &Gpu, root: PathBuf, presets: &Path, size: (u32, u32), pcm: Arc<Pcm>, hub: Arc<Hub>, switch_seconds: f32, blend: f32, seed: Option<u64>, avoid: &Avoid) -> anyhow::Result<Self> {
        let t0 = Instant::now();
        let seed = seed.unwrap_or(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos() as u64);
        let mut library = Library::scan(presets, seed);
        let avoided = library.tag(&avoid.tags, &avoid.skip);
        let cfg = Config { root, preset_dir: Some(presets.to_path_buf()), width: size.0, height: size.1, seed: 1, fixed_fps: None, mesh: milkdrop::MESH };
        let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
        let log_hub = hub.clone();
        md.set_log(move |s| log_hub.log("milkdrop", Level::Warn, s));
        hub.log("milkdrop", Level::Info, format!("MilkDrop 2.25c up in {:.0} ms, {} presets in {}", t0.elapsed().as_secs_f64() * 1000.0, library.presets.len(), presets.display()));
        if avoided > 0 {
            hub.log("milkdrop", Level::Info, format!("auto-switch skips {avoided} presets tagged {}", avoid.skip.join(", ")));
        }
        hub.update(|s| {
            s.engine = "MilkDrop 2.25c".into();
            s.scene = "milkdrop".into();
            s.presets = library.presets.len() as u32;
            s.auto_switch = true;
            s.switch_seconds = switch_seconds;
        });
        let mut me = Self { md, pcm, library, current: None, hub, rotation: Rotation::new(switch_seconds, Instant::now()), blend, audio: String::new(), cost: Cost::default(), window: None, warp: vec![], trace: vec![], switches: 0, switch_missed: 0, slow: (None, 0) };
        me.switch(false, 0.0);
        Ok(me)
    }

    pub fn switch(&mut self, random: bool, blend: f32) {
        self.rotation.switched(Instant::now());
        for _ in 0..8 {
            let Some(p) = (if random { self.library.random() } else { self.library.next() }).map(Path::to_path_buf) else { return };
            let name = self.library.name(&p);
            let t0 = Instant::now();
            match self.md.load(&p, blend) {
                Ok(()) => {
                    self.window = Some((Instant::now(), self.window.and_then(|(_, base)| base)));
                    self.current = Some(p);
                    self.hub.update(|s| s.preset = name.clone());
                    self.hub.log("milkdrop", Level::Info, format!("{name} ({:.0} ms)", t0.elapsed().as_secs_f64() * 1000.0));
                    return;
                }
                Err(e) => self.hub.log("milkdrop", Level::Warn, format!("skipping {name}: {e:#}")),
            }
        }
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
        match self.current.as_deref().and_then(|c| self.library.step(c, by)).map(Path::to_path_buf) {
            Some(path) => self.load_path(path),
            None => self.switch(false, self.blend),
        }
    }

    pub fn load_named(&mut self, name: &str) {
        match self.library.find(name) {
            Some(path) => self.load_path(path.to_path_buf()),
            None => self.hub.log("milkdrop", Level::Warn, format!("no preset named {name:?} in the library")),
        }
    }

    fn load_path(&mut self, path: PathBuf) {
        let t0 = Instant::now();
        match self.md.load(&path, self.blend) {
            Ok(()) => {
                self.rotation.switched(Instant::now());
                self.window = Some((Instant::now(), self.window.and_then(|(_, base)| base)));
                let name = self.library.name(&path);
                self.current = Some(path);
                self.hub.update(|s| s.preset = name.clone());
                self.hub.log("milkdrop", Level::Info, format!("{name} ({:.0} ms)", t0.elapsed().as_secs_f64() * 1000.0));
            }
            Err(e) => self.hub.log("milkdrop", Level::Warn, format!("{e:#}")),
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
        let window = self.pcm.window(milkdrop::window_size());
        if let Some((l, r)) = &window {
            self.hub.publish_audio(l, r);
        }
        let audio = self.pcm.label();
        if audio != self.audio {
            self.audio = audio.clone();
            self.hub.update(|s| s.audio = audio);
        }
        let (t0, before) = (Instant::now(), self.md.stats());
        if let Err(e) = self.md.frame(info.time, window.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice()))) {
            self.hub.log("milkdrop", Level::Error, format!("{e:#}"));
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let after = self.md.stats();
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
        for (fatal, m) in self.md.messages() {
            self.hub.log("milkdrop", if fatal { Level::Error } else { Level::Warn }, m);
        }
        self.md.blit(&gpu.device, enc, target, info.format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_follows_tracks_when_now_playing_is_known() {
        let t0 = Instant::now();
        let later = |s: u64| t0 + std::time::Duration::from_secs(s);
        let mut r = Rotation::new(30.0, t0);
        assert!(!r.due(later(10), None));
        assert!(r.due(later(31), None), "timer without now-playing");
        r.switched(later(31));
        assert!(r.due(later(32), Some("a")), "a new track switches");
        assert!(!r.due(later(500), Some("a")), "the same track holds its preset");
        assert!(r.due(later(501), Some("b")));
        assert!(!r.due(later(502), None), "the timer restarts when now-playing goes away");
        assert!(!r.due(later(531), None));
        assert!(r.due(later(533), None), "then switches on the timer");
        r.switched(later(533));
        assert!(r.due(later(534), Some("d")));
        assert!(!r.due(later(535), None));
        assert!(!r.due(later(536), Some("d")), "the same track after a dropout keeps its preset");
        r.auto = false;
        assert!(!r.due(later(600), Some("c")));
        r.auto = true;
        assert!(!r.due(later(601), Some("c")), "a track that started while auto was off keeps its preset");
    }

    #[test]
    fn loads_shipped_preset_tags() {
        let avoid = Avoid::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets.json")), vec!["strobe".into()]).unwrap();
        assert!(avoid.tags.values().any(|t| t.iter().any(|t| t == "strobe")));
    }
}
