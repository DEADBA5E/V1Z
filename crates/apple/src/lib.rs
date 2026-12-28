#![cfg(target_vendor = "apple")]
#![allow(clippy::missing_safety_doc)]

use milkdrop::{Config, Milkdrop};
use render::{Compositor, FrameInfo, Gpu, Options, Scene, Target};
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::time::Instant;

const SCENE: (u32, u32) = (1280, 720);

struct Md {
    md: Milkdrop,
    warp: Vec<[f32; 2]>,
    audio: Option<(Vec<u8>, Vec<u8>)>,
    time: f64,
}

impl Scene for Md {
    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        if let Err(e) = self.md.frame(self.time, self.audio.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice()))) {
            eprintln!("v1z: {e:#}");
        }
        self.md.blit(&gpu.device, enc, target, info.format);
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        let (w, h) = self.md.warp(&mut self.warp);
        Some((&self.warp, w, h))
    }
}

pub struct V1zEngine {
    comp: Compositor,
    scene: Md,
    adapter: CString,
}

#[repr(C)]
#[derive(Default)]
pub struct V1zFrameStats {
    pub cpu_ms: f32,
    pub gpu_ms: f32,
    pub interval_ms: f32,
    pub missed: u64,
}

fn pixels(points: u32, scale: f32) -> u32 {
    ((points as f32 * scale).round() as u32).max(1)
}

fn path(p: *const c_char) -> Option<PathBuf> {
    (!p.is_null()).then(|| PathBuf::from(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()))
}

fn create(layer: *mut c_void, size: (u32, u32), root: PathBuf) -> anyhow::Result<V1zEngine> {
    let instance = render::instance();
    let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer)) }?;
    let target = Target::Window { instance, surface, refresh_mhz: 60_000 };
    let comp = Compositor::new(Options { target, size, scene_size: SCENE, frame_latency: 2, grade_table: false })?;
    let gpu = comp.gpu();
    let info = gpu.adapter.get_info();
    let adapter = CString::new(format!("{} ({:?})", info.name, info.backend))?;
    let cfg = Config { root, preset_dir: None, width: SCENE.0, height: SCENE.1, seed: 1, fixed_fps: None, mesh: milkdrop::MESH };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
    md.set_log(|m| eprintln!("v1z: {m}"));
    Ok(V1zEngine { comp, scene: Md { md, warp: vec![], audio: None, time: 0.0 }, adapter })
}

#[unsafe(no_mangle)]
pub extern "C" fn v1z_create(layer: *mut c_void, width: u32, height: u32, scale: f32, root: *const c_char) -> *mut V1zEngine {
    let Some(root) = path(root) else { return std::ptr::null_mut() };
    match create(layer, (pixels(width, scale), pixels(height, scale)), root) {
        Ok(e) => Box::into_raw(Box::new(e)),
        Err(e) => {
            eprintln!("v1z: create: {e:#}");
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn v1z_resize(engine: &mut V1zEngine, width: u32, height: u32, scale: f32) {
    engine.comp.resize(pixels(width, scale), pixels(height, scale));
}

#[unsafe(no_mangle)]
pub extern "C" fn v1z_load_preset(engine: &mut V1zEngine, preset: *const c_char, blend_seconds: f32) -> f64 {
    let Some(preset) = path(preset) else { return -1.0 };
    let start = Instant::now();
    match engine.scene.md.load(Path::new(&preset), blend_seconds) {
        Ok(()) => start.elapsed().as_secs_f64() * 1000.0,
        Err(e) => {
            eprintln!("v1z: load: {e:#}");
            -1.0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_set_audio(engine: &mut V1zEngine, pcm: *const f32, frames: usize) {
    let n = milkdrop::window_size();
    if pcm.is_null() || frames < n {
        engine.scene.audio = None;
        return;
    }
    let pcm = unsafe { std::slice::from_raw_parts(pcm, frames * 2) };
    let sample = |v: f32| ((v.clamp(-1.0, 1.0) * 127.0) as i8) as u8;
    let tail = &pcm[(frames - n) * 2..];
    engine.scene.audio = Some(tail.chunks_exact(2).map(|f| (sample(f[0]), sample(f[1]))).unzip());
}

#[unsafe(no_mangle)]
pub extern "C" fn v1z_frame(engine: &mut V1zEngine, time: f64) -> V1zFrameStats {
    engine.scene.time = time;
    match engine.comp.frame(&mut engine.scene) {
        Ok(s) => V1zFrameStats { cpu_ms: s.cpu_ms, gpu_ms: s.gpu_ms, interval_ms: s.interval_ms, missed: s.missed },
        Err(e) => {
            eprintln!("v1z: frame: {e:#}");
            V1zFrameStats::default()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn v1z_adapter(engine: &V1zEngine) -> *const c_char {
    engine.adapter.as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_destroy(engine: *mut V1zEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}
