pub mod art;
#[cfg(target_os = "linux")]
mod kms;
mod layer;
mod overlay;
mod pass;
mod placeholder;
mod timer;

pub use layer::LayerSlot;
pub use overlay::{Frame, Mailbox, OverlaySink, Pixels};
pub use pass::fullscreen_pipeline;
pub use placeholder::Placeholder;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use timer::Timer;
use web_time::Instant;

pub const DRM_FORMAT_ARGB8888: u32 = u32::from_le_bytes(*b"AR24");
pub const DRM_FORMAT_XRGB8888: u32 = u32::from_le_bytes(*b"XR24");
pub const DRM_FORMAT_ABGR8888: u32 = u32::from_le_bytes(*b"AB24");
pub const DRM_FORMAT_XBGR8888: u32 = u32::from_le_bytes(*b"XB24");

pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub enum Target {
    Kms { connector: Option<String> },
    Window { instance: wgpu::Instance, surface: wgpu::Surface<'static>, refresh_mhz: u32 },
    Headless,
    Offscreen { instance: wgpu::Instance },
}

pub struct Options {
    pub target: Target,
    pub size: (u32, u32),
    pub scene_size: (u32, u32),
    pub frame_latency: u32,
    pub grade_table: bool,
}

pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn new(compatible: Option<&wgpu::Surface<'_>>, instance: &wgpu::Instance) -> anyhow::Result<Self> {
        pollster::block_on(Self::request(compatible, instance))
    }

    pub async fn request(compatible: Option<&wgpu::Surface<'_>>, instance: &wgpu::Instance) -> anyhow::Result<Self> {
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: compatible,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await?;
        let wanted = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::FLOAT32_FILTERABLE;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("v1z"),
                required_features: adapter.features() & wanted,
                required_limits: adapter.limits(),
                ..Default::default()
            })
            .await?;
        Ok(Self { adapter, device, queue })
    }

    pub fn headless() -> anyhow::Result<Self> {
        Self::new(None, &instance())
    }
}

pub fn instance() -> wgpu::Instance {
    let backends = if cfg!(any(target_os = "linux", target_os = "windows")) { wgpu::Backends::VULKAN } else { wgpu::Backends::PRIMARY };
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

pub struct FrameInfo {
    pub index: u64,
    pub time: f64,
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
}

pub trait Scene {
    fn render(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo);

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        None
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub index: u64,
    pub cpu_ms: f32,
    pub gpu_ms: f32,
    pub interval_ms: f32,
    pub missed: u64,
}

const CURSOR_SIZE: f32 = 48.0;

struct Cursor {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    position: Option<(f32, f32)>,
}

impl Cursor {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cursor"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("cursor"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }] });
        let pipeline = fullscreen_pipeline(device, &layout, include_str!("cursor.wgsl"), "fs", format, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));
        Self { pipeline, uniform, bind, position: None }
    }
}

struct OverlayTex {
    tex: wgpu::Texture,
    bind: wgpu::BindGroup,
    width: u32,
    height: u32,
}

struct Overlay {
    mailbox: Arc<Mailbox>,
    sink: Arc<dyn OverlaySink>,
    textures: HashMap<usize, OverlayTex>,
    current: Option<usize>,
    generation: u64,
    released: Arc<Mutex<Vec<usize>>>,
}

const CPU_OVERLAY: usize = usize::MAX;

struct Layer {
    bound: Option<(wgpu::Texture, wgpu::BindGroup)>,
    slot: Arc<LayerSlot>,
}

pub struct Compositor {
    gpu: Gpu,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    #[cfg(target_os = "linux")]
    kms: Option<kms::Kms>,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    scene_size: (u32, u32),
    offscreen: Option<wgpu::Texture>,
    scene: wgpu::Texture,
    art: art::ArtLayer,
    look: art::Look,
    bass: f32,
    copy: (wgpu::RenderPipeline, wgpu::BindGroup),
    over: wgpu::RenderPipeline,
    cursor: Cursor,
    layout: wgpu::BindGroupLayout,
    linear: wgpu::Sampler,
    overlay: Option<Overlay>,
    overlay_visible: bool,
    layers: Vec<Layer>,
    layers_visible: bool,
    timer: Option<Timer>,
    start: Instant,
    index: u64,
    prev_acquire: Option<Instant>,
    prev_seq: Option<u32>,
    missed: u64,
    period_ms: f64,
    modifiers: Vec<u64>,
}

impl Compositor {
    pub fn new(opts: Options) -> anyhow::Result<Self> {
        pollster::block_on(Self::create(opts))
    }

    pub async fn create(opts: Options) -> anyhow::Result<Self> {
        let Options { target, size, scene_size, frame_latency, grade_table } = opts;
        #[cfg(target_os = "linux")]
        let mut kms_target = None;
        let (instance, surface, (w, h), period_ms) = match target {
            #[cfg(target_os = "linux")]
            Target::Kms { connector } => {
                let instance = instance();
                let k = kms::Kms::open(connector.as_deref(), size.0, size.1)?;
                let s = unsafe {
                    instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::Drm {
                        fd: k.fd(),
                        plane: 0,
                        connector_id: u32::from(k.connector),
                        width: k.width,
                        height: k.height,
                        refresh_rate: k.refresh_mhz,
                    })
                }?;
                let r = (instance, Some(s), (k.width, k.height), k.period_ms());
                kms_target = Some(k);
                r
            }
            #[cfg(not(target_os = "linux"))]
            Target::Kms { .. } => anyhow::bail!("KMS output is only available on Linux"),
            Target::Window { instance, surface, refresh_mhz } => (instance, Some(surface), size, 1e6 / refresh_mhz.max(1) as f64),
            Target::Headless => (instance(), None, size, 1000.0 / 60.0),
            Target::Offscreen { instance } => (instance, None, size, 1000.0 / 60.0),
        };
        let gpu = Gpu::request(surface.as_ref(), &instance).await?;
        let info = gpu.adapter.get_info();
        eprintln!("render: {} ({:?}, {})", info.name, info.backend, info.driver_info);

        let mut format = wgpu::TextureFormat::Bgra8Unorm;
        let mut config = None;
        if let Some(s) = &surface {
            let caps = s.get_capabilities(&gpu.adapter);
            format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).unwrap_or(caps.formats[0]);
            let c = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: w,
                height: h,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: frame_latency.max(1),
                alpha_mode: caps.alpha_modes[0],
                view_formats: vec![],
                color_space: Default::default(),
            };
            s.configure(&gpu.device, &c);
            config = Some(c);
        }
        let offscreen = surface.is_none().then(|| target_texture(&gpu.device, format, w, h));

        let layout = pass::texture_layout(&gpu.device);
        let linear = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blit = include_str!("blit.wgsl");
        let over = fullscreen_pipeline(&gpu.device, &layout, blit, "fs", format, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));

        let cursor = Cursor::new(&gpu.device, format);
        let scene_size = if scene_size.0 == 0 { (w, h) } else { scene_size };
        let scene = scene_texture(&gpu.device, scene_size);
        let copy = (fullscreen_pipeline(&gpu.device, &layout, blit, "fs", format, None), pass::texture_bind(&gpu.device, &layout, &scene, &linear));
        let art = art::ArtLayer::new(&gpu.device, &gpu.queue, format, scene.create_view(&Default::default()), grade_table);
        let timer = Timer::new(&gpu);
        let modifiers = dmabuf_modifiers(&gpu.adapter);

        Ok(Self {
            gpu,
            surface,
            config,
            #[cfg(target_os = "linux")]
            kms: kms_target,
            format,
            size: (w, h),
            scene_size,
            offscreen,
            scene,
            art,
            look: art::Look::default(),
            bass: 1.0,
            copy,
            over,
            cursor,
            layout,
            linear,
            overlay: None,
            overlay_visible: true,
            layers: vec![],
            layers_visible: true,
            timer,
            start: Instant::now(),
            index: 0,
            prev_acquire: None,
            prev_seq: None,
            missed: 0,
            period_ms,
            modifiers,
        })
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn scene_size(&self) -> (u32, u32) {
        self.scene_size
    }

    pub fn period_ms(&self) -> f64 {
        self.period_ms
    }

    pub fn set_period_ms(&mut self, ms: f64) {
        self.period_ms = ms;
    }

    pub fn scene_texture(&self) -> &wgpu::Texture {
        &self.scene
    }

    pub fn output_texture(&self) -> Option<&wgpu::Texture> {
        self.offscreen.as_ref()
    }

    pub fn dmabuf_modifiers(&self) -> &[u64] {
        &self.modifiers
    }

    pub fn add_layer(&mut self, slot: Arc<LayerSlot>) {
        self.layers.push(Layer { bound: None, slot });
    }

    pub fn set_layers_visible(&mut self, visible: bool) {
        self.layers_visible = visible;
    }

    fn bind_layers(&mut self) {
        for layer in &mut self.layers {
            let Some(tex) = layer.slot.current() else {
                layer.bound = None;
                continue;
            };
            if layer.bound.as_ref().is_none_or(|(t, _)| *t != tex) {
                let bind = pass::texture_bind(&self.gpu.device, &self.layout, &tex, &self.linear);
                layer.bound = Some((tex, bind));
            }
        }
    }

    pub fn attach_overlay(&mut self, mailbox: Arc<Mailbox>, sink: Arc<dyn OverlaySink>) {
        self.overlay = Some(Overlay {
            generation: mailbox.generation(),
            mailbox,
            sink,
            textures: HashMap::new(),
            current: None,
            released: Arc::default(),
        });
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) == self.size || w == 0 || h == 0 {
            return;
        }
        if let Some(offscreen) = &mut self.offscreen {
            *offscreen = target_texture(&self.gpu.device, self.format, w, h);
            self.size = (w, h);
            return;
        }
        let (Some(s), Some(c)) = (&self.surface, &mut self.config) else { return };
        c.width = w;
        c.height = h;
        s.configure(&self.gpu.device, c);
        self.size = (w, h);
    }

    pub fn resize_scene(&mut self, w: u32, h: u32) {
        if (w, h) == self.scene_size || w == 0 || h == 0 {
            return;
        }
        self.scene_size = (w, h);
        self.scene = scene_texture(&self.gpu.device, self.scene_size);
        self.copy.1 = pass::texture_bind(&self.gpu.device, &self.layout, &self.scene, &self.linear);
        self.art.set_scene(&self.gpu.device, self.scene.create_view(&Default::default()));
    }

    pub fn detach_surface(&mut self) {
        self.surface = None;
        self.prev_acquire = None;
    }

    pub fn attach_surface(&mut self, surface: wgpu::Surface<'static>, (w, h): (u32, u32)) {
        let Some(c) = &mut self.config else { return };
        (c.width, c.height) = (w.max(1), h.max(1));
        surface.configure(&self.gpu.device, c);
        self.size = (c.width, c.height);
        self.surface = Some(surface);
    }

    pub fn add_artwork(&mut self, img: art::Image) {
        self.art.add(img);
        if self.art.count() == 1 {
            self.art.next(&self.gpu.device, &self.gpu.queue);
        }
    }

    pub fn next_artwork(&mut self) -> Option<&Path> {
        self.art.next(&self.gpu.device, &self.gpu.queue);
        self.art.current()
    }

    pub fn show_artwork(&mut self, path: &Path) -> bool {
        self.art.show(&self.gpu.device, &self.gpu.queue, path)
    }

    pub fn present_artwork(&mut self, img: &art::Image) {
        self.art.present(&self.gpu.device, &self.gpu.queue, img);
    }

    pub fn release_artwork(&mut self) {
        self.art.release(&self.gpu.device, &self.gpu.queue);
    }

    pub fn artwork(&self) -> (Option<&Path>, usize) {
        (self.art.current(), self.art.count())
    }

    pub fn set_bass(&mut self, bass: f32) {
        self.bass = bass;
    }

    pub fn warp_source(&self) -> art::WarpSource {
        self.art.warp_source()
    }

    pub fn set_look(&mut self, look: art::Look) {
        self.look = look;
    }

    pub fn accents(&self) -> art::Accents {
        self.art.accents()
    }

    pub fn palette(&self) -> Option<[[f32; 3]; 9]> {
        self.art.palette()
    }

    pub fn set_palette(&mut self, name: &str) {
        self.art.set_palette(art::named_palette(name));
    }

    pub fn set_cursor(&mut self, position: Option<(f32, f32)>, alpha: f32) {
        self.cursor.position = position.filter(|_| alpha > 0.0);
        self.gpu.queue.write_buffer(&self.cursor.uniform, 0, bytemuck::cast_slice(&[alpha, CURSOR_SIZE]));
    }

    pub fn set_overlay_visible(&mut self, visible: bool) {
        self.overlay_visible = visible;
    }

    pub fn frame(&mut self, scene: &mut dyn Scene) -> anyhow::Result<FrameStats> {
        let (surface_tex, view) = match &self.surface {
            Some(s) => match s.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                    let v = t.texture.create_view(&Default::default());
                    (Some(t), v)
                }
                _ => {
                    if let Some(c) = &self.config {
                        s.configure(&self.gpu.device, c);
                    }
                    return Ok(FrameStats { index: self.index, missed: self.missed, ..Default::default() });
                }
            },
            None => (None, self.offscreen.as_ref().unwrap().create_view(&Default::default())),
        };
        let acquire = Instant::now();
        let interval_ms = self.prev_acquire.map(|p| (acquire - p).as_secs_f64() * 1000.0).unwrap_or(0.0);
        self.prev_acquire = Some(acquire);
        self.track_missed(interval_ms);

        let latched = self.latch_overlay();
        self.bind_layers();
        let info = FrameInfo {
            index: self.index,
            time: self.start.elapsed().as_secs_f64(),
            width: self.scene_size.0,
            height: self.scene_size.1,
            format: SCENE_FORMAT,
        };
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        let slot = self.timer.as_mut().and_then(|t| t.begin(&mut enc));
        let scene_view = self.scene.create_view(&Default::default());
        scene.render(&self.gpu, &mut enc, &scene_view, &info);
        let (ow, oh) = (self.size.0 as f32, self.size.1 as f32);
        if !self.art.idle() && self.art.flat(&self.look).is_none() {
            self.art.set_warp(&self.gpu.queue, scene.warp(), info.time as f32, self.bass, ow / oh);
        }
        self.art.update(&self.gpu.device, &self.gpu.queue, &self.look, (self.period_ms / 1000.0) as f32, info.time as f32, ow, oh);
        if !self.untouched() {
            self.art.draw_table(&mut enc);
        }
        self.composite(&mut enc, &view, slot);
        if let (Some(t), Some(slot)) = (&self.timer, slot) {
            t.resolve(&mut enc, slot);
        }
        self.gpu.queue.submit([enc.finish()]);
        if let Some(st) = surface_tex {
            self.gpu.queue.present(st);
        }
        let cpu_ms = acquire.elapsed().as_secs_f64() * 1000.0;
        if let (Some(t), Some(slot)) = (&mut self.timer, slot) {
            t.map(slot);
        }
        self.finish_overlay(latched);
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        let gpu_ms = self.timer.as_mut().map(|t| t.collect()).unwrap_or(0.0);

        #[cfg(target_os = "linux")]
        if self.index == 1
            && let Some(k) = &mut self.kms
        {
            k.resolve_crtc();
        }
        let stats = FrameStats {
            index: self.index,
            cpu_ms: cpu_ms as f32,
            gpu_ms,
            interval_ms: interval_ms as f32,
            missed: self.missed,
        };
        self.index += 1;
        Ok(stats)
    }

    fn track_missed(&mut self, interval_ms: f64) {
        #[cfg(target_os = "linux")]
        if let Some(seq) = self.kms.as_ref().and_then(|k| k.vblank_seq()) {
            if let Some(prev) = self.prev_seq.replace(seq) {
                self.missed += seq.wrapping_sub(prev).saturating_sub(1) as u64;
            }
            return;
        }
        let _ = &mut self.prev_seq;
        if self.surface.is_some() && interval_ms > 0.0 {
            let n = (interval_ms / self.period_ms).round() as u64;
            self.missed += n.saturating_sub(1);
        }
    }

    fn untouched(&self) -> bool {
        self.look.viz >= 1.0 && (self.art.idle() || self.look.grade <= 0.001 && self.art.flat(&self.look).is_some())
    }

    fn composite(&self, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, slot: Option<u32>) {
        let hud = self.overlay_texture();
        let ts = |end: bool| {
            slot.filter(|_| end).map(|s| wgpu::RenderPassTimestampWrites {
                query_set: self.timer.as_ref().unwrap().queries(),
                beginning_of_pass_write_index: None,
                end_of_pass_write_index: Some(s * 2 + 1),
            })
        };
        let layers: Vec<&wgpu::BindGroup> = self.layers.iter().filter(|_| self.layers_visible).filter_map(|l| l.bound.as_ref().map(|(_, b)| b)).collect();
        let (pipeline, bind) = if self.untouched() { (&self.copy.0, &self.copy.1) } else { (self.art.flat(&self.look).unwrap_or(&self.art.pipeline), &self.art.bind) };
        pass::draw(enc, view, wgpu::LoadOp::Clear(wgpu::Color::BLACK), pipeline, bind, ts(hud.is_none() && layers.is_empty()));
        for (i, bind) in layers.iter().enumerate() {
            pass::draw(enc, view, wgpu::LoadOp::Load, &self.over, bind, ts(hud.is_none() && i + 1 == layers.len()));
        }
        if let Some(t) = hud {
            pass::draw(enc, view, wgpu::LoadOp::Load, &self.over, &t.bind, ts(true));
        }
        if let Some((x, y)) = self.cursor.position {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cursor"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let (w, h) = (self.size.0 as f32, self.size.1 as f32);
            let (x, y) = (x.clamp(0.0, w - 1.0), y.clamp(0.0, h - 1.0));
            pass.set_viewport(x, y, CURSOR_SIZE.min(w - x), CURSOR_SIZE.min(h - y), 0.0, 1.0);
            pass.set_pipeline(&self.cursor.pipeline);
            pass.set_bind_group(0, &self.cursor.bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn overlay_texture(&self) -> Option<&OverlayTex> {
        let o = self.overlay.as_ref().filter(|_| self.overlay_visible)?;
        o.textures.get(&o.current?)
    }

    fn latch_overlay(&mut self) -> Option<(usize, Option<usize>)> {
        let o = self.overlay.as_mut()?;
        for id in o.released.lock().unwrap().drain(..) {
            o.sink.release(id);
        }
        if o.generation != o.mailbox.generation() {
            o.generation = o.mailbox.generation();
            let cur = o.current;
            o.textures.retain(|id, _| Some(*id) == cur || *id == CPU_OVERLAY);
        }
        let frame = o.mailbox.take()?;
        let id = frame.id;
        let prev = o.current;
        match import(&self.gpu, &self.layout, &self.linear, &mut o.textures, frame) {
            Ok(key) => {
                o.current = Some(key);
                Some((id, prev.filter(|p| *p != key && *p != CPU_OVERLAY)))
            }
            Err(e) => {
                eprintln!("render: overlay import failed: {e:#}");
                o.sink.frame_done(id);
                o.sink.release(id);
                None
            }
        }
    }

    fn finish_overlay(&mut self, latched: Option<(usize, Option<usize>)>) {
        let (Some(o), Some((id, prev))) = (&self.overlay, latched) else { return };
        o.sink.frame_done(id);
        if let Some(prev) = prev {
            let q = o.released.clone();
            self.gpu.queue.on_submitted_work_done(move || q.lock().unwrap().push(prev));
        }
    }

    pub fn screenshot(&self, path: &Path) -> anyhow::Result<()> {
        let (w, h) = self.size;
        let target = target_texture(&self.gpu.device, self.format, w, h);
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        self.composite(&mut enc, &target.create_view(&Default::default()), None);
        let bgra = matches!(self.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut data = read_texture(&self.gpu, enc, &target, w, h);
        if bgra {
            for px in data.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
        }
        write_png(path, w, h, &data)
    }

    pub fn read_scene(&self) -> Vec<u8> {
        let (w, h) = self.scene_size;
        let enc = self.gpu.device.create_command_encoder(&Default::default());
        read_texture(&self.gpu, enc, &self.scene, w, h)
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        if let Some(o) = &mut self.overlay {
            o.textures.clear();
        }
        self.surface = None;
    }
}

fn import(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, textures: &mut HashMap<usize, OverlayTex>, frame: Frame) -> anyhow::Result<usize> {
    match frame.pixels {
        #[cfg(target_os = "linux")]
        Pixels::DmaBuf { fd, fourcc, modifier, stride, offset } => {
            if textures.get(&frame.id).is_some_and(|t| (t.width, t.height) == (frame.width, frame.height)) {
                return Ok(frame.id);
            }
            let format = match fourcc {
                DRM_FORMAT_ARGB8888 | DRM_FORMAT_XRGB8888 => wgpu::TextureFormat::Bgra8Unorm,
                DRM_FORMAT_ABGR8888 | DRM_FORMAT_XBGR8888 => wgpu::TextureFormat::Rgba8Unorm,
                other => anyhow::bail!("unsupported fourcc {:?}", other.to_le_bytes()),
            };
            let tex = dmabuf::import(gpu, fd, format, frame.width, frame.height, modifier, stride, offset)?;
            let bind = pass::texture_bind(&gpu.device, layout, &tex, sampler);
            textures.insert(frame.id, OverlayTex { tex, bind, width: frame.width, height: frame.height });
            Ok(frame.id)
        }
        Pixels::Cpu { data, stride, bgra } => {
            let format = if bgra { wgpu::TextureFormat::Bgra8Unorm } else { wgpu::TextureFormat::Rgba8Unorm };
            let stale = textures.get(&CPU_OVERLAY).is_none_or(|t| (t.width, t.height) != (frame.width, frame.height) || t.tex.format() != format);
            if stale {
                let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("overlay"),
                    size: extent(frame.width, frame.height),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let bind = pass::texture_bind(&gpu.device, layout, &tex, sampler);
                textures.insert(CPU_OVERLAY, OverlayTex { tex, bind, width: frame.width, height: frame.height });
            }
            let t = &textures[&CPU_OVERLAY];
            gpu.queue.write_texture(
                t.tex.as_image_copy(),
                &data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
                extent(frame.width, frame.height),
            );
            Ok(CPU_OVERLAY)
        }
    }
}

#[cfg(target_os = "linux")]
mod dmabuf {
    use super::{Gpu, extent};
    use std::os::fd::OwnedFd;
    use wgpu::hal::api::Vulkan;

    #[allow(clippy::too_many_arguments)]
    pub fn import(gpu: &Gpu, fd: OwnedFd, format: wgpu::TextureFormat, w: u32, h: u32, modifier: u64, stride: u32, offset: u32) -> anyhow::Result<wgpu::Texture> {
        let hal_desc = wgpu::hal::TextureDescriptor {
            label: Some("overlay-dmabuf"),
            size: extent(w, h),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_SRC,
            memory_flags: wgpu::hal::MemoryFlags::empty(),
            texture_binding_view_dimension: None,
            view_formats: vec![],
        };
        let hal_tex = unsafe {
            let dev = gpu.device.as_hal::<Vulkan>().ok_or_else(|| anyhow::anyhow!("not a Vulkan device"))?;
            dev.texture_from_dmabuf_fd(fd, &hal_desc, modifier, stride as u64, offset as u64)
        }
        .map_err(|e| anyhow::anyhow!("dmabuf import: {e:?}"))?;
        Ok(unsafe {
            gpu.device.create_texture_from_hal::<Vulkan>(
                hal_tex,
                &wgpu::TextureDescriptor {
                    label: Some("overlay-dmabuf"),
                    size: extent(w, h),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::TextureUses::RESOURCE,
                true,
            )
        })
    }
}

#[cfg(target_os = "linux")]
fn dmabuf_modifiers(adapter: &wgpu::Adapter) -> Vec<u64> {
    use ash::vk;
    use wgpu::hal::api::Vulkan;
    let Some(hal) = (unsafe { adapter.as_hal::<Vulkan>() }) else { return vec![] };
    let inst = hal.shared_instance().raw_instance();
    let pd = hal.raw_physical_device();
    let mut count = vk::DrmFormatModifierPropertiesListEXT::default();
    unsafe { inst.get_physical_device_format_properties2(pd, vk::Format::B8G8R8A8_UNORM, &mut vk::FormatProperties2::default().push_next(&mut count)) };
    let mut props = vec![vk::DrmFormatModifierPropertiesEXT::default(); count.drm_format_modifier_count as usize];
    let mut list = vk::DrmFormatModifierPropertiesListEXT::default().drm_format_modifier_properties(&mut props);
    unsafe { inst.get_physical_device_format_properties2(pd, vk::Format::B8G8R8A8_UNORM, &mut vk::FormatProperties2::default().push_next(&mut list)) };
    props
        .iter()
        .filter(|p| p.drm_format_modifier_plane_count == 1 && p.drm_format_modifier_tiling_features.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE))
        .map(|p| p.drm_format_modifier)
        .collect()
}

#[cfg(not(target_os = "linux"))]
fn dmabuf_modifiers(_: &wgpu::Adapter) -> Vec<u64> {
    vec![]
}

pub fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d { width, height, depth_or_array_layers: 1 }
}

fn scene_texture(device: &wgpu::Device, (w, h): (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene"),
        size: extent(w, h),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SCENE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn target_texture(device: &wgpu::Device, format: wgpu::TextureFormat, w: u32, h: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: extent(w, h),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub fn read_texture(gpu: &Gpu, mut enc: wgpu::CommandEncoder, tex: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
    let bpr = (w * 4).div_ceil(256) * 256;
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (bpr * h) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: None },
        },
        extent(w, h),
    );
    gpu.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let mapped = buf.slice(..).get_mapped_range().unwrap();
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in mapped.chunks_exact(bpr as usize) {
        out.extend_from_slice(&row[..(w * 4) as usize]);
    }
    out
}

pub fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> anyhow::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()?.write_image_data(rgba)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Gray;

    impl Scene for Gray {
        fn render(&mut self, _: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, _: &FrameInfo) {
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.8, g: 0.8, b: 0.8, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
    }

    #[test]
    fn resizes_the_output_and_the_scene() {
        for grade_table in [false, true] {
            let mut comp = Compositor::new(Options { target: Target::Headless, size: (64, 36), scene_size: (32, 18), frame_latency: 2, grade_table }).unwrap();
            comp.frame(&mut Gray).unwrap();
            comp.resize(36, 64);
            comp.resize_scene(18, 32);
            assert_eq!((comp.size(), comp.scene_size()), ((36, 64), (18, 32)));
            comp.frame(&mut Gray).unwrap();
            assert_eq!(comp.read_scene().len(), 18 * 32 * 4);
            let out = comp.output_texture().unwrap();
            assert_eq!((out.width(), out.height()), (36, 64));
        }
    }

    #[test]
    fn dims_without_artwork() {
        for grade_table in [false, true] {
            let mut comp = Compositor::new(Options { target: Target::Headless, size: (64, 36), scene_size: (64, 36), frame_latency: 2, grade_table }).unwrap();
            for (opacity, viz, want) in [(1.0, 1.0, 204), (1.0, 0.5, 102), (0.0, 0.5, 102), (0.0, 1.0, 204)] {
                comp.set_look(art::Look { opacity, viz, ..Default::default() });
                comp.frame(&mut Gray).unwrap();
                let enc = comp.gpu.device.create_command_encoder(&Default::default());
                let px = read_texture(&comp.gpu, enc, comp.offscreen.as_ref().unwrap(), 64, 36);
                let got = px[(18 * 64 + 32) * 4 + 1];
                assert!(got.abs_diff(want) <= 4, "table {grade_table}, artwork {opacity}, visuals {viz}: {got}, want {want}");
            }
        }
    }
}
