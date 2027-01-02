use crate::native;
use crate::registry::{Kind, Scene};
use milkdrop::{Config, Milkdrop};
use render::Gpu;
use scenes::Native;
use std::path::{Path, PathBuf};
use web_time::{Duration, Instant};

pub const QUIET: &str = "[preset00]\nfDecay=0.000\nnWaveMode=0\nfWaveAlpha=0.000\nbAdditiveWaves=0\nbMaximizeWaveColor=0\nfWarpAnimSpeed=0.000\nwarp=0.000\nzoom=1.000\nrot=0.000\nob_size=0.000\nib_size=0.000\nnMotionVectorsX=0.000\nnMotionVectorsY=0.000\nmv_a=0.000\n";
const REDUCED: f32 = 2.0 / 3.0;
const UNSEEN: f32 = 0.1;
const BEFORE_RESTING: u32 = 30;
const NYQUIST: f32 = 22050.0;

pub struct Setup {
    pub root: PathBuf,
    pub presets: Option<PathBuf>,
    pub quiet: PathBuf,
    pub size: (u32, u32),
    pub seed: u32,
    pub mesh: u32,
}

#[derive(Default)]
pub struct Heard<'a> {
    pub audio: Option<(&'a [u8], &'a [u8])>,
    pub beat: Option<f32>,
    pub levels: Option<[f32; 3]>,
    pub spectrum: Option<[f32; scene::spectrum::BINS]>,
    pub accents: [[f32; 3]; 3],
}

struct Small {
    view: wgpu::TextureView,
    size: (u32, u32),
    blitter: wgpu::util::TextureBlitter,
}

impl Small {
    fn new(device: &wgpu::Device, (width, height): (u32, u32)) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("reduced scene"),
            size: render::extent(width, height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: render::SCENE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let blitter = wgpu::util::TextureBlitterBuilder::new(device, render::SCENE_FORMAT).sample_type(wgpu::FilterMode::Linear).build();
        Self { view: texture.create_view(&Default::default()), size: (width, height), blitter }
    }
}

pub struct Picture {
    md: Milkdrop,
    device: wgpu::Device,
    queue: wgpu::Queue,
    native: Option<Box<dyn Native>>,
    root: PathBuf,
    quiet: PathBuf,
    on_air: PathBuf,
    taken: u32,
    quieted: bool,
    unseen_frames: u32,
    reduced: bool,
    small: Option<Small>,
    size: (u32, u32),
    loaded: Instant,
    peak: f32,
    warp: Vec<[f32; 2]>,
    cost: [f32; 2],
}

fn reduce((w, h): (u32, u32)) -> (u32, u32) {
    let side = |n: u32| ((n as f32 * REDUCED).round() as u32).max(1);
    (side(w), side(h))
}

impl Picture {
    pub fn new(gpu: &Gpu, setup: Setup) -> anyhow::Result<Self> {
        let Setup { root, presets, quiet, size, seed, mesh } = setup;
        if cfg!(not(target_arch = "wasm32")) {
            std::fs::write(&quiet, QUIET)?;
        }
        let cfg = Config { root: root.clone(), preset_dir: presets, width: size.0, height: size.1, seed, mesh, ..Config::default() };
        Ok(Self {
            md: Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?,
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            native: None,
            root,
            on_air: quiet.with_file_name("on-air"),
            taken: 0,
            quiet,
            quieted: false,
            unseen_frames: 0,
            reduced: false,
            small: None,
            size,
            loaded: Instant::now(),
            peak: 0.0,
            warp: vec![],
            cost: [0.0; 2],
        })
    }

    pub fn milkdrop(&mut self) -> &mut Milkdrop {
        &mut self.md
    }

    pub fn load(&mut self, scene: &Scene, blend: f32) -> anyhow::Result<()> {
        match &scene.kind {
            Kind::Milkdrop(path) => match pack::shelf().source(pack::Kind::Preset, &scene.name) {
                Some(source) => {
                    let path = self.take_out(&source)?;
                    self.load_preset(&path, blend)
                }
                None => self.load_preset(path, blend),
            },
            Kind::Native => {
                let source = native::source(&self.root, &scene.name)?;
                self.load_native(&scene.name, source.as_deref())
            }
        }
    }

    /// A pack's preset as a file, which is what MilkDrop reads. The last few
    /// stay, for the ones still loading or blending out.
    fn take_out(&mut self, source: &[u8]) -> anyhow::Result<PathBuf> {
        self.taken = (self.taken + 1) % 4;
        let path = self.on_air.with_extension(format!("{}.milk", self.taken));
        std::fs::write(&path, source).map_err(|e| anyhow::anyhow!("write {}: {e}", path.display()))?;
        Ok(path)
    }

    pub fn load_preset(&mut self, path: &Path, blend: f32) -> anyhow::Result<()> {
        self.quieted = false;
        self.md.load(path, blend)?;
        self.native = None;
        self.loaded = Instant::now();
        self.set_reduced(false);
        Ok(())
    }

    pub fn load_native(&mut self, name: &str, source: Option<&str>) -> anyhow::Result<()> {
        self.native = Some(scenes::open(&self.device, name, source, render::SCENE_FORMAT)?);
        self.loaded = Instant::now();
        self.set_reduced(false);
        if !self.quieted {
            self.quieted = self.md.load(&self.quiet, 0.0).is_ok();
        }
        Ok(())
    }

    pub fn is_native(&self) -> bool {
        self.native.is_some()
    }

    /// MilkDrop is under a native scene and its quiet preset has settled: it only has to hear.
    fn resting(&mut self) -> bool {
        if self.native.is_none() || !self.quieted || self.md.loading() {
            self.unseen_frames = 0;
            return false;
        }
        self.unseen_frames = self.unseen_frames.saturating_add(1);
        self.unseen_frames > BEFORE_RESTING
    }

    pub fn set_reduced(&mut self, reduced: bool) {
        self.reduced = reduced;
        self.rescale();
    }

    fn rescale(&mut self) {
        let scale = if self.native.is_some() {
            UNSEEN
        } else {
            let drawn = self.drawn();
            drawn.0 as f32 / self.md.size().0 as f32
        };
        self.md.set_scale(scale);
    }

    pub fn drawn(&self) -> (u32, u32) {
        if self.reduced { reduce(self.size) } else { self.size }
    }

    pub fn set_size(&mut self, size: (u32, u32)) -> anyhow::Result<bool> {
        let shape = |(w, h): (u32, u32)| w as f32 / h as f32;
        if (shape(size) / shape(self.md.size()) - 1.0).abs() > 0.01 && !self.md.resize(size.0, size.1)? {
            return Ok(false);
        }
        self.size = size;
        self.rescale();
        Ok(true)
    }

    pub fn frame(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &render::FrameInfo, heard: &Heard<'_>) -> anyhow::Result<()> {
        let began = Instant::now();
        let stepped = if self.resting() {
            self.md.listen(info.time, heard.audio);
            Ok(())
        } else {
            self.md.frame(info.time, heard.audio)
        };
        let drawn = Instant::now();
        let ms = |d: Duration| d.as_secs_f32() * 1000.0;
        self.cost = [ms(drawn - began), 0.0];
        let Some(native) = &mut self.native else {
            self.md.blit(&gpu.device, enc, target, info.format);
            return stepped;
        };
        let settled = self.loaded.elapsed().as_secs_f32() > scenes::BLEND + 0.5;
        let small = (self.reduced && settled).then(|| {
            let size = reduce((info.width, info.height));
            if self.small.as_ref().is_none_or(|s| s.size != size) {
                self.small = Some(Small::new(&self.device, size));
            }
            self.small.as_ref().unwrap()
        });
        let (width, height) = small.map_or((info.width, info.height), |s| s.size);
        let spectrum = heard.spectrum.unwrap_or_else(|| scene::spectrum::fold(&self.md.sound().1, NYQUIST, &mut self.peak));
        native.frame(&mut scenes::Frame {
            device: &self.device,
            queue: &self.queue,
            enc,
            target: small.map_or(target, |s| &s.view),
            info: scenes::Info { time: info.time, width, height },
            beat: heard.beat.unwrap_or(info.time as f32 * 2.0),
            levels: heard.levels.unwrap_or_else(|| self.md.levels()),
            spectrum,
            accents: heard.accents,
        });
        if let Some(s) = small {
            s.blitter.copy(&self.device, enc, &s.view, target);
        }
        self.cost[1] = ms(drawn.elapsed());
        stepped
    }

    pub fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        let (w, h) = self.md.warp(&mut self.warp);
        Some((&self.warp, w, h))
    }

    pub fn cost(&self) -> [f32; 2] {
        self.cost
    }
}
