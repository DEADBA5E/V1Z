mod gpu;
mod pipeline;
pub mod presets;
mod wgsl;

pub use gpu::{Held, Stats, Tap};

use anyhow::{Context, bail};
use gpu::{D3d9Gpu, Draw};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/root");

unsafe extern "C" {
    fn md_gpu_draw_size() -> usize;
    fn md_set_logger(f: extern "C" fn(*mut c_void, c_int, *const c_char), ud: *mut c_void);
    fn md_start(gpu: *mut c_void, root: *const c_char, preset_dir: *const c_char, w: c_int, h: c_int, seed: u32, fixed_fps: f64, patience: f64, mesh: c_int) -> c_int;
    fn md_load(gpu: *mut c_void, preset: *const c_char, blend: f32) -> c_int;
    fn md_frame(gpu: *mut c_void, now: f64, left: *const u8, right: *const u8) -> c_int;
    fn md_listen(now: f64, left: *const u8, right: *const u8);
    fn md_backbuffer(gpu: *mut c_void) -> u32;
    fn md_loading() -> c_int;
    fn md_resize(gpu: *mut c_void, w: c_int, h: c_int) -> c_int;
    fn md_abandoned() -> u32;
    fn md_levels() -> *const f32;
    fn md_window_size() -> c_int;
    fn md_warp(out: *mut f32, capacity: c_int, width: *mut c_int, height: *mut c_int) -> c_int;
    fn md_sound(wave: *mut f32, spectrum: *mut f32);
    fn md_state(out: *mut c_char, size: c_int) -> c_int;
}

#[cfg(not(target_arch = "wasm32"))]
const COMPILE_STACK: usize = 8 << 20;

static RUNNING: AtomicBool = AtomicBool::new(false);
static MESSAGES: Mutex<Vec<(bool, String)>> = Mutex::new(Vec::new());

extern "C" fn on_log(_: *mut c_void, fatal: c_int, text: *const c_char) {
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
    MESSAGES.lock().unwrap().push((fatal != 0, text));
}

fn ctx(p: *mut c_void) -> &'static mut D3d9Gpu {
    unsafe { &mut *(p as *mut D3d9Gpu) }
}

#[cfg(not(target_arch = "wasm32"))]
#[unsafe(no_mangle)]
extern "C" fn md_spawn(run: extern "C" fn(*mut c_void), arg: *mut c_void) {
    let arg = arg as usize;
    std::thread::Builder::new().name("milkdrop-hlsl".into()).stack_size(COMPILE_STACK).spawn(move || run(arg as *mut c_void)).expect("spawn shader compiler");
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_texture(p: *mut c_void, id: u32, w: c_int, h: c_int, d: c_int, levels: c_int, format: c_int, rt: c_int, auto_mips: c_int) {
    ctx(p).texture(id, w as u32, h as u32, d as u32, levels as u32, format as u32, rt != 0, auto_mips != 0);
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_upload(p: *mut c_void, id: u32, level: c_int, data: *const c_void, bpr: c_int, w: c_int, h: c_int, d: c_int) {
    let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, (bpr * h * d) as usize) };
    ctx(p).upload(id, level as u32, bytes, bpr as u32, w as u32, h as u32, d as u32);
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_shader(p: *mut c_void, id: u32, spirv: *const c_void, size: c_int, inputs: *const u32) -> c_int {
    let bytes = unsafe { std::slice::from_raw_parts(spirv as *const u8, size as usize) };
    let inputs = unsafe { std::ptr::read_unaligned(inputs as *const [u32; 4]) };
    ctx(p).shader(id, bytes, inputs) as c_int
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_release_texture(p: *mut c_void, id: u32) {
    ctx(p).release_texture(id);
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_release_shader(p: *mut c_void, id: u32) {
    ctx(p).release_shader(id);
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_clear(p: *mut c_void, id: u32, color: u32) {
    ctx(p).clear(id, color);
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_draw(p: *mut c_void, d: *const Draw) {
    ctx(p).draw(unsafe { &*d });
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_pending(p: *mut c_void) -> c_int {
    ctx(p).pending() as c_int
}

#[unsafe(no_mangle)]
extern "C" fn md_gpu_present(p: *mut c_void) {
    ctx(p).present();
}

pub struct Config {
    pub root: PathBuf,
    pub preset_dir: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    pub seed: u32,
    pub fixed_fps: Option<f64>,
    pub patience: Duration,
    pub mesh: u32,
}

pub const MESH: u32 = 48;
pub const PATIENCE: Duration = Duration::from_secs(10);

impl Default for Config {
    fn default() -> Self {
        Self { root: PathBuf::from(DATA_DIR), preset_dir: None, width: 1920, height: 1080, seed: 1, fixed_fps: None, patience: PATIENCE, mesh: MESH }
    }
}

pub struct Milkdrop {
    gpu: Box<D3d9Gpu>,
    width: u32,
    height: u32,
    blit: Option<(wgpu::TextureFormat, wgpu::RenderPipeline, wgpu::BindGroup)>,
}

fn cstr(p: &Path) -> anyhow::Result<CString> {
    Ok(CString::new(p.to_str().context("path is not UTF-8")?)?)
}

fn window(audio: Option<(&[u8], &[u8])>) -> (*const u8, *const u8) {
    let n = window_size();
    match audio {
        Some((l, r)) if l.len() >= n && r.len() >= n => (l.as_ptr(), r.as_ptr()),
        _ => (std::ptr::null(), std::ptr::null()),
    }
}

pub fn window_size() -> usize {
    unsafe { md_window_size() as usize }
}

impl Milkdrop {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, cfg: &Config) -> anyhow::Result<Self> {
        if RUNNING.swap(true, Ordering::SeqCst) {
            bail!("only one MilkDrop instance can run per process");
        }
        assert_eq!(unsafe { md_gpu_draw_size() }, std::mem::size_of::<Draw>(), "GpuDraw layout differs between C++ and Rust");
        if cfg!(not(target_arch = "wasm32")) && !cfg.root.join("data/include.fx").exists() {
            bail!("{}/data/include.fx not found", cfg.root.display());
        }
        let mut gpu = Box::new(D3d9Gpu::new(device.clone(), queue.clone()));
        unsafe { md_set_logger(on_log, std::ptr::null_mut()) };
        let root = cstr(&cfg.root)?;
        let preset_dir = cfg.preset_dir.as_deref().map(cstr).transpose()?;
        let rc = unsafe {
            md_start(
                &mut *gpu as *mut D3d9Gpu as *mut c_void,
                root.as_ptr(),
                preset_dir.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                cfg.width as c_int,
                cfg.height as c_int,
                cfg.seed,
                cfg.fixed_fps.unwrap_or(0.0),
                cfg.patience.as_secs_f64(),
                cfg.mesh as c_int,
            )
        };
        if rc != 0 {
            bail!("MilkDrop failed to initialize ({rc}): {:?}", take_messages());
        }
        Ok(Self { gpu, width: cfg.width, height: cfg.height, blit: None })
    }

    fn ptr(&mut self) -> *mut c_void {
        &mut *self.gpu as *mut D3d9Gpu as *mut c_void
    }

    pub fn set_log(&mut self, log: impl FnMut(String) + Send + 'static) {
        self.gpu.log = Box::new(log);
    }

    pub fn load(&mut self, preset: &Path, blend_seconds: f32) -> anyhow::Result<()> {
        let path = cstr(preset)?;
        let p = self.ptr();
        let rc = unsafe { md_load(p, path.as_ptr(), blend_seconds) };
        if rc != 0 {
            bail!("{}: {}", preset.display(), take_messages().into_iter().map(|m| m.1).collect::<Vec<_>>().join("; "));
        }
        Ok(())
    }

    pub fn frame(&mut self, now: f64, audio: Option<(&[u8], &[u8])>) -> anyhow::Result<()> {
        let (l, r) = window(audio);
        let p = self.ptr();
        let rc = unsafe { md_frame(p, now, l, r) };
        if rc == 70 {
            bail!("MilkDrop render failed");
        }
        Ok(())
    }

    /// Analyse the sound and draw nothing.
    pub fn listen(&mut self, now: f64, audio: Option<(&[u8], &[u8])>) {
        let (l, r) = window(audio);
        unsafe { md_listen(now, l, r) };
    }

    pub fn loading(&self) -> bool {
        unsafe { md_loading() != 0 }
    }

    pub fn abandoned(&self) -> u32 {
        unsafe { md_abandoned() }
    }

    pub fn messages(&self) -> Vec<(bool, String)> {
        take_messages()
    }

    pub fn levels(&self) -> [f32; 3] {
        let p = unsafe { md_levels() };
        unsafe { [*p, *p.add(1), *p.add(2)] }
    }

    pub fn sound(&self) -> ([f32; 576], [f32; 512]) {
        let (mut wave, mut spectrum) = ([0.0; 576], [0.0; 512]);
        unsafe { md_sound(wave.as_mut_ptr(), spectrum.as_mut_ptr()) };
        (wave, spectrum)
    }

    pub fn warp(&self, out: &mut Vec<[f32; 2]>) -> (u32, u32) {
        let (mut w, mut h) = (0, 0);
        out.resize(128 * 128, [0.0; 2]);
        let n = unsafe { md_warp(out.as_mut_ptr() as *mut f32, (out.len() * 2) as c_int, &mut w, &mut h) };
        out.truncate(n as usize);
        if n == 0 { (0, 0) } else { (w as u32, h as u32) }
    }

    pub fn state(&self) -> String {
        let n = unsafe { md_state(std::ptr::null_mut(), 0) };
        let mut buf = vec![0u8; n as usize + 1];
        unsafe { md_state(buf.as_mut_ptr() as *mut c_char, buf.len() as c_int) };
        String::from_utf8_lossy(&buf[..n as usize]).into_owned()
    }

    pub fn tap(&mut self, on: bool) {
        self.gpu.taps = on.then(Vec::new);
    }

    pub fn taps(&mut self) -> Vec<Tap> {
        self.gpu.taps.as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub fn held(&self) -> Held {
        self.gpu.held()
    }

    pub fn stats(&self) -> Stats {
        self.gpu.stats
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.gpu.set_scale(scale);
        self.blit = None;
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) -> anyhow::Result<bool> {
        if (width, height) == (self.width, self.height) {
            return Ok(true);
        }
        let p = self.ptr();
        match unsafe { md_resize(p, width as c_int, height as c_int) } {
            0 => {}
            75 => return Ok(false),
            rc => bail!("MilkDrop failed to resize to {width}x{height} ({rc}): {:?}", take_messages()),
        }
        (self.width, self.height) = (width, height);
        self.blit = None;
        Ok(true)
    }

    pub fn backbuffer(&mut self) -> &wgpu::Texture {
        let p = self.ptr();
        let id = unsafe { md_backbuffer(p) };
        &self.gpu.textures[&id].tex
    }

    pub fn read_rgb(&mut self, gpu: &render::Gpu) -> Vec<u8> {
        let tex = self.backbuffer().clone();
        let (w, h) = (tex.width(), tex.height());
        let enc = gpu.device.create_command_encoder(&Default::default());
        let bgra = render::read_texture(gpu, enc, &tex, w, h);
        bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect()
    }

    pub fn blit(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, format: wgpu::TextureFormat) {
        let src = self.backbuffer().clone();
        if self.blit.as_ref().is_none_or(|b| b.0 != format) {
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("milkdrop-blit"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("milkdrop-blit"), source: wgpu::ShaderSource::Wgsl(BLIT.into()) });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("milkdrop-blit"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                multiview_mask: None,
                cache: None,
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&src.create_view(&Default::default())) },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&device.create_sampler(&wgpu::SamplerDescriptor {
                            mag_filter: wgpu::FilterMode::Linear,
                            min_filter: wgpu::FilterMode::Linear,
                            ..Default::default()
                        })),
                    },
                ],
            });
            self.blit = Some((format, pipeline, bind));
        }
        let (_, pipeline, bind) = self.blit.as_ref().unwrap();
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("milkdrop-blit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn take_messages() -> Vec<(bool, String)> {
    std::mem::take(&mut *MESSAGES.lock().unwrap())
}

const BLIT: &str = r#"
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}
@fragment fn fs(v: V) -> @location(0) vec4f {
    return vec4f(textureSampleLevel(t, s, v.uv, 0.0).rgb, 1.0);
}
"#;
