#![cfg(target_arch = "wasm32")]

mod autopilot;
mod wasi;

use milkdrop::{Config, Milkdrop};
use render::{Compositor, FrameInfo, Gpu, Options, Scene, Target};
use std::path::{Path, PathBuf};
use wasm_bindgen::prelude::*;

pub const ROOT: &str = "/milkdrop";

unsafe extern "C" {
    fn __wasm_call_ctors();
}

fn err(e: anyhow::Error) -> JsError {
    JsError::new(&format!("{e:#}"))
}

#[wasm_bindgen]
pub fn add_file(path: &str, data: Vec<u8>) {
    wasi::add_file(path, data);
}

#[wasm_bindgen]
pub fn has_file(path: &str) -> bool {
    wasi::has_file(path)
}

#[wasm_bindgen]
pub fn window_size() -> usize {
    milkdrop::window_size()
}

struct Md {
    md: Milkdrop,
    warp: Vec<[f32; 2]>,
    audio: Option<(Vec<u8>, Vec<u8>)>,
    errors: Vec<String>,
}

impl Scene for Md {
    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        if let Err(e) = self.md.frame(info.time, self.audio.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice()))) {
            self.errors.push(format!("{e:#}"));
        }
        self.md.blit(&gpu.device, enc, target, info.format);
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        let (w, h) = self.md.warp(&mut self.warp);
        Some((&self.warp, w, h))
    }
}

#[wasm_bindgen]
pub struct Frame {
    pub cpu_ms: f32,
    pub gpu_ms: f32,
    pub interval_ms: f32,
    pub missed: u32,
    pub bass: f32,
    pub mid: f32,
    pub treb: f32,
    waveform: Vec<u8>,
    spectrum: Vec<u8>,
}

#[wasm_bindgen]
impl Frame {
    #[wasm_bindgen(getter)]
    pub fn waveform(&self) -> Vec<u8> {
        self.waveform.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn spectrum(&self) -> Vec<u8> {
        self.spectrum.clone()
    }
}

#[wasm_bindgen]
pub struct Viz {
    comp: Compositor,
    scene: Md,
}

#[wasm_bindgen]
impl Viz {
    pub async fn create(canvas: web_sys::HtmlCanvasElement, scene_width: u32, scene_height: u32, seed: u32) -> Result<Viz, JsError> {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| unsafe { __wasm_call_ctors() });
        let size = (canvas.width(), canvas.height());
        let instance = render::instance();
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| err(e.into()))?;
        let target = Target::Window { instance, surface, refresh_mhz: 60_000 };
        let comp = Compositor::create(Options { target, size, scene_size: (scene_width, scene_height), frame_latency: 1, grade_table: false }).await.map_err(err)?;
        let gpu = comp.gpu();
        let cfg = Config { root: PathBuf::from(ROOT), preset_dir: None, width: scene_width, height: scene_height, seed, ..Config::default() };
        let md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg).map_err(err)?;
        Ok(Viz { comp, scene: Md { md, warp: vec![], audio: None, errors: vec![] } })
    }

    pub fn adapter(&self) -> String {
        let info = self.comp.gpu().adapter.get_info();
        format!("{} {}", info.vendor, info.name).trim().to_string()
    }

    pub fn load(&mut self, path: &str, blend_seconds: f32) -> Result<(), JsError> {
        self.scene.md.load(Path::new(path), blend_seconds).map_err(err)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.comp.resize(width, height);
    }

    pub fn set_period_ms(&mut self, ms: f64) {
        self.comp.set_period_ms(ms);
    }

    pub fn palettes() -> Vec<String> {
        render::art::PALETTES.iter().map(|(name, stops)| format!("{name}:{}", stops.map(|c| format!("#{c:06x}")).join(","))).collect()
    }

    pub fn set_look(&mut self, viz: f32, art: f32, warp: f32, grade: f32, effect: i32) {
        self.comp.set_look(render::art::Look { opacity: art, warp, grade, viz, effect, ..Default::default() });
    }

    pub fn set_palette(&mut self, name: &str) {
        self.comp.set_palette(name);
    }

    pub fn accents(&self) -> Vec<String> {
        self.comp.accents().map(render::art::hex).into()
    }

    pub fn add_artwork(&mut self, name: &str, bytes: &[u8]) -> Result<(), JsError> {
        let img = render::art::decode(bytes, Path::new(name)).map_err(err)?;
        self.comp.add_artwork(img);
        Ok(())
    }

    pub fn show_artwork(&mut self, name: &str) -> bool {
        self.comp.show_artwork(Path::new(name))
    }

    pub fn present_artwork(&mut self, name: &str, bytes: &[u8]) -> Result<(), JsError> {
        let img = render::art::decode(bytes, Path::new(name)).map_err(err)?;
        self.comp.present_artwork(&img);
        Ok(())
    }

    pub fn warp_source(&self) -> String {
        self.comp.warp_source().name().to_string()
    }

    pub fn set_audio(&mut self, left: Option<Vec<u8>>, right: Option<Vec<u8>>) {
        self.scene.audio = left.zip(right);
    }

    pub fn messages(&mut self) -> Vec<String> {
        let mut out = std::mem::take(&mut self.scene.errors);
        out.extend(self.scene.md.messages().into_iter().map(|(fatal, m)| if fatal { format!("error: {m}") } else { m }));
        out
    }

    pub fn frame(&mut self) -> Result<Frame, JsError> {
        let stats = self.comp.frame(&mut self.scene).map_err(err)?;
        let (wave, spec) = self.scene.md.sound();
        let levels = self.scene.md.levels();
        self.comp.set_bass(levels[0]);
        Ok(Frame {
            cpu_ms: stats.cpu_ms,
            gpu_ms: stats.gpu_ms,
            interval_ms: stats.interval_ms,
            missed: stats.missed as u32,
            bass: levels[0],
            mid: levels[1],
            treb: levels[2],
            waveform: wave[..480].iter().map(|v| (v.clamp(-128.0, 127.0) as i8) as u8).collect(),
            spectrum: spec.iter().map(|v| (v.max(0.0).sqrt() * 300.0).min(255.0) as u8).collect(),
        })
    }
}
