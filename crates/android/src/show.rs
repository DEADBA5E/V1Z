use crate::bench::Bench;
use crate::bundle::Files;
use crate::pace::Pace;
use milkdrop::presets::Library;
use milkdrop::{Config, Milkdrop};
use render::{Compositor, FrameInfo, Gpu, Scene};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BLEND: f32 = 2.7;
const HISTORY: usize = 64;
const MESH: u32 = 32;
const SKIP: [&str; 5] = ["strobe", "empty", "broken", "transition", "slow"];
const SWITCH: Duration = Duration::from_secs(30);

struct Stage {
    md: Milkdrop,
    warp: Vec<[f32; 2]>,
}

impl Scene for Stage {
    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        if let Err(e) = self.md.frame(info.time, None) {
            eprintln!("v1z: {e:#}");
        }
        for (_, m) in self.md.messages() {
            eprintln!("v1z: milkdrop: {m}");
        }
        self.md.blit(&gpu.device, enc, target, info.format);
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        let (w, h) = self.md.warp(&mut self.warp);
        Some((&self.warp, w, h))
    }
}

fn library(files: &Files, seed: u64) -> anyhow::Result<Library> {
    #[derive(serde::Deserialize)]
    struct Survey {
        presets: HashMap<String, Vec<String>>,
    }
    let mut library = Library::scan(&files.presets, seed);
    anyhow::ensure!(!library.presets.is_empty(), "no presets in {}", files.presets.display());
    let survey: Survey = serde_json::from_slice(&std::fs::read(files.root.join("presets.json"))?)?;
    library.tag(&survey.presets, &SKIP.map(String::from));
    for name in std::fs::read_to_string(&files.slow).unwrap_or_default().lines() {
        if let Some(path) = library.find(name).map(Path::to_path_buf) {
            library.avoid(&path);
        }
    }
    eprintln!("v1z: {} presets, skipping {}", library.presets.len(), library.avoided());
    Ok(library)
}

pub struct Show {
    auto: bool,
    bench: Option<Bench>,
    history: Vec<PathBuf>,
    library: Library,
    pace: Pace,
    slow: PathBuf,
    stage: Stage,
    switched: Instant,
}

impl Show {
    pub fn new(comp: &Compositor, files: &Files) -> anyhow::Result<Self> {
        let gpu = comp.gpu();
        let (width, height) = comp.scene_size();
        let bench = Bench::from_properties();
        let seed = if bench.is_some() { 1 } else { SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as u64 };
        let library = library(files, seed)?;
        let cfg = Config { root: files.root.clone(), preset_dir: Some(files.presets.clone()), width, height, seed: 1, fixed_fps: None, mesh: crate::property("debug.v1z.mesh").and_then(|m| m.parse().ok()).unwrap_or(MESH) };
        let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
        md.set_log(|m| eprintln!("v1z: milkdrop: {m}"));
        let mut show = Self { auto: true, bench, history: vec![], library, pace: Pace::new(), slow: files.slow.clone(), stage: Stage { md, warp: vec![] }, switched: Instant::now() };
        show.advance(0.0);
        Ok(show)
    }

    fn load(&mut self, path: &Path, blend: f32) -> bool {
        self.switched = Instant::now();
        self.pace = Pace::new();
        let name = self.library.name(path);
        match self.stage.md.load(path, blend) {
            Ok(()) => {
                eprintln!("v1z: preset {name} ({:.0} ms)", self.switched.elapsed().as_secs_f32() * 1000.0);
                if let Some(b) = &mut self.bench {
                    b.start(name);
                }
                true
            }
            Err(e) => {
                eprintln!("v1z: skipping {name}: {e:#}");
                false
            }
        }
    }

    fn advance(&mut self, blend: f32) {
        for _ in 0..8 {
            let Some(path) = self.library.next().map(Path::to_path_buf) else { return };
            if self.load(&path, blend) {
                self.history.push(path);
                if self.history.len() > HISTORY {
                    self.history.remove(0);
                }
                return;
            }
        }
    }

    pub fn next(&mut self) {
        self.advance(BLEND);
    }

    pub fn back(&mut self) {
        if self.history.len() > 1 {
            self.history.pop();
            let path = self.history[self.history.len() - 1].clone();
            self.load(&path, BLEND);
        }
    }

    fn drop_slow(&mut self) -> anyhow::Result<()> {
        let Some(path) = self.history.pop() else { return Ok(()) };
        let name = self.library.name(&path);
        eprintln!("v1z: too slow here, won't play again: {name}");
        self.library.avoid(&path);
        writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&self.slow)?, "{name}")?;
        self.next();
        Ok(())
    }

    pub fn resume(&mut self) {
        self.pace = Pace::new();
    }

    pub fn toggle_auto(&mut self) {
        self.auto = !self.auto;
        self.switched = Instant::now();
        eprintln!("v1z: auto-switch {}", if self.auto { "on" } else { "off" });
    }

    pub fn frame(&mut self, comp: &mut Compositor) -> anyhow::Result<()> {
        let stats = comp.frame(&mut self.stage)?;
        match &mut self.bench {
            Some(b) => {
                if b.frame(comp.gpu(), &stats) {
                    self.advance(0.0);
                }
            }
            None => {
                let slow = self.pace.too_slow();
                if self.auto && slow {
                    self.drop_slow()?;
                } else if self.auto && self.switched.elapsed() >= SWITCH {
                    self.next();
                }
                self.pace.wait();
            }
        }
        Ok(())
    }
}
