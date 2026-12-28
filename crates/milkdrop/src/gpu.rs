use crate::pipeline::{PixelShader, Pipeline, Shared, Slot, Spec};
use crate::wgsl;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::mpsc;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stage {
    pub texture: u32,
    pub sampler: [u32; 6],
    pub color_op: u32,
    pub color_arg1: u32,
    pub color_arg2: u32,
    pub alpha_op: u32,
    pub alpha_arg1: u32,
    pub alpha_arg2: u32,
}

#[repr(C)]
pub struct Draw {
    pub target: u32,
    pub target_width: u32,
    pub target_height: u32,
    pub target_opaque: u32,
    pub viewport: [f32; 4],
    pub topology: u32,
    pub fvf: u32,
    pub stride: u32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub shader: u32,
    pub blend_enable: u32,
    pub src_blend: u32,
    pub dst_blend: u32,
    pub blend_op: u32,
    pub color_write: u32,
    pub tfactor: u32,
    pub input_location: [u32; 4],
    pub decl_count: u32,
    pub matrix: [f32; 16],
    pub stages: [Stage; 16],
    pub vertices: *const u8,
    pub indices: *const u32,
    pub constants: *const f32,
    pub decl: *const u8,
}

const FAN: u32 = 6;
const MAX_TEMPLATES: usize = 12;
const RING_SIZE: usize = 16 << 20;
const UNIFORM_SIZE: usize = 80;
const CONSTANTS_SIZE: usize = 224 * 16;
const DRAW_OVERHEAD: usize = 256 + UNIFORM_SIZE + 256 + CONSTANTS_SIZE + 64;

pub struct Texture {
    pub tex: wgpu::Texture,
    view: wgpu::TextureView,
    target: Option<wgpu::TextureView>,
    levels: u32,
    format_id: u32,
    dim3: bool,
    auto_mips: bool,
    rendered: Option<(u32, u32)>,
    serial: u64,
}

pub struct Tap {
    pub target: u32,
    pub width: u32,
    pub height: u32,
    pub tex: wgpu::Texture,
}

struct Dummy {
    view: wgpu::TextureView,
    serial: u64,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub draws: u64,
    pub passes: u64,
    pub pipelines: u64,
    pub shaders: u64,
    pub shader_failures: u64,
    pub skipped: u64,
    pub waits: u64,
    pub prebuilt: u64,
    pub replay_us: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub pipelines: usize,
    pub shaders: usize,
    pub textures: usize,
}

enum ShaderSlot {
    Pending,
    Ready(Arc<PixelShader>),
    Failed,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct Job {
    id: u32,
    spirv: Vec<u8>,
    inputs: [u32; 4],
    templates: Vec<Spec>,
}

type Built = (Vec<u32>, Result<Arc<Pipeline>, String>);

struct Done {
    id: u32,
    shader: Result<Arc<PixelShader>, String>,
    pipelines: Vec<Built>,
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_worker(shared: Arc<Shared>, jobs: mpsc::Receiver<Job>, done: mpsc::Sender<Done>) {
    std::thread::Builder::new().name("milkdrop-shaders".into()).spawn(move || worker(shared, jobs, done)).expect("spawn shader worker");
}

#[cfg(target_arch = "wasm32")]
fn spawn_worker(_: Arc<Shared>, _: mpsc::Receiver<Job>, _: mpsc::Sender<Done>) {}

#[cfg(not(target_arch = "wasm32"))]
fn worker(shared: Arc<Shared>, jobs: mpsc::Receiver<Job>, done: mpsc::Sender<Done>) {
    for job in jobs {
        let shader = shared.pixel_shader(&job.spirv).map(Arc::new);
        let pipelines = match &shader {
            Ok(sh) => {
                let build = |t: &Spec| {
                    let spec = t.with_shader(job.id, job.inputs);
                    (spec.key(), shared.pipeline(&spec, Some(sh)).map(Arc::new))
                };
                let build = &build;
                std::thread::scope(|s| {
                    let builds: Vec<_> = job.templates.iter().map(|t| s.spawn(move || build(t))).collect();
                    builds.into_iter().filter_map(|b| b.join().ok()).collect()
                })
            }
            Err(_) => vec![],
        };
        if done.send(Done { id: job.id, shader, pipelines }).is_err() {
            return;
        }
    }
}

fn scaled((width, height): (u32, u32), scale: f32) -> (u32, u32) {
    let side = |n: u32| ((n as f32 * scale).round() as u32).max(1);
    (side(width), side(height))
}

#[derive(Default)]
struct Bound {
    pipeline: Option<usize>,
    group: Option<usize>,
    uniform: Option<usize>,
    viewport: Option<[f32; 4]>,
    fan_index: bool,
    ring_index: bool,
    vertex: bool,
}

pub struct D3d9Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub textures: HashMap<u32, Texture>,
    shared: Arc<Shared>,
    shaders: HashMap<u32, ShaderSlot>,
    pipelines: HashMap<Vec<u32>, Arc<Pipeline>>,
    templates: Vec<(Spec, [u32; 4])>,
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<Done>,
    sync: Option<HashMap<u32, Vec<u8>>>,
    by_hash: HashMap<u64, u32>,
    alias: HashMap<u32, u32>,
    users: HashMap<u32, usize>,
    groups: HashMap<Vec<u64>, Arc<wgpu::BindGroup>>,
    samplers: HashMap<u32, (wgpu::Sampler, u64)>,
    scale: f32,
    pub stats: Stats,
    ring: wgpu::Buffer,
    staging: Vec<u8>,
    ring_offset: usize,
    zeros: wgpu::Buffer,
    serial: u64,
    white: Dummy,
    black2d: Dummy,
    black3d: Dummy,
    uniform_group: wgpu::BindGroup,
    fan: Option<(wgpu::Buffer, u32)>,
    last_matrix: [f32; 16],
    last_clip: [f32; 2],
    last_uniform: Option<usize>,
    encoder: Option<wgpu::CommandEncoder>,
    pass: Option<wgpu::RenderPass<'static>>,
    pass_target: u32,
    pass_pipeline: Option<Arc<Pipeline>>,
    pass_group: Option<Arc<wgpu::BindGroup>>,
    bound: Bound,
    copies: HashMap<wgpu::TextureFormat, (wgpu::RenderPipeline, wgpu::Sampler)>,
    uniform_align: usize,
    pub taps: Option<Vec<Tap>>,
    pub log: Box<dyn FnMut(String) + Send>,
}

fn address(v: u32) -> wgpu::AddressMode {
    match v {
        2 | 5 => wgpu::AddressMode::MirrorRepeat,
        3 | 4 => wgpu::AddressMode::ClampToEdge,
        _ => wgpu::AddressMode::Repeat,
    }
}

fn format(d3d: u32) -> (wgpu::TextureFormat, u32) {
    match d3d {
        113 => (wgpu::TextureFormat::Rgba16Float, 2),
        116 => (wgpu::TextureFormat::Rgba32Float, 3),
        _ => (wgpu::TextureFormat::Bgra8Unorm, 1),
    }
}

impl D3d9Gpu {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let ring = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("d3d9-ring"),
            size: RING_SIZE as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX | wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let zeros = device.create_buffer(&wgpu::BufferDescriptor { label: Some("d3d9-zeros"), size: 4096, usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("d3d9-uniform"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None },
                count: None,
            }],
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("d3d9-uniform"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &ring, offset: 0, size: NonZeroU64::new(UNIFORM_SIZE as u64) }),
            }],
        });
        let uniform_align = device.limits().min_uniform_buffer_offset_alignment.max(256) as usize;
        let mut serial = 0;
        let mut dummy = |dim3: bool, rgba: [u8; 4]| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("d3d9-dummy"),
                size: render::extent(1, 1),
                mip_level_count: 1,
                sample_count: 1,
                dimension: if dim3 { wgpu::TextureDimension::D3 } else { wgpu::TextureDimension::D2 },
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            queue.write_texture(tex.as_image_copy(), &rgba, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) }, render::extent(1, 1));
            serial += 1;
            Dummy { view: tex.create_view(&Default::default()), serial }
        };
        let white = dummy(false, [255; 4]);
        let black3d = dummy(true, [0; 4]);
        let black2d = dummy(false, [0; 4]);
        let encoder = Some(device.create_command_encoder(&Default::default()));
        #[cfg_attr(target_arch = "wasm32", allow(clippy::arc_with_non_send_sync))]
        let shared = Arc::new(Shared::new(device.clone(), uniform_layout));
        let (jobs, rx) = mpsc::channel();
        let (tx, done) = mpsc::channel();
        let sync = cfg!(target_arch = "wasm32") || std::env::var_os("MILKDROP_SYNC_SHADERS").is_some();
        if !sync {
            spawn_worker(shared.clone(), rx, tx);
        }
        Self {
            device,
            queue,
            textures: HashMap::new(),
            shared,
            shaders: HashMap::new(),
            pipelines: HashMap::new(),
            templates: vec![],
            jobs,
            done,
            sync: sync.then(HashMap::new),
            by_hash: HashMap::new(),
            alias: HashMap::new(),
            users: HashMap::new(),
            groups: HashMap::new(),
            samplers: HashMap::new(),
            scale: 1.0,
            stats: Stats::default(),
            ring,
            staging: vec![0; RING_SIZE],
            ring_offset: 0,
            zeros,
            serial,
            white,
            black2d,
            black3d,
            uniform_group,
            fan: None,
            last_matrix: [0.0; 16],
            last_clip: [f32::NAN; 2],
            last_uniform: None,
            encoder,
            pass: None,
            pass_target: 0,
            pass_pipeline: None,
            pass_group: None,
            bound: Bound::default(),
            copies: HashMap::new(),
            uniform_align,
            taps: None,
            log: Box::new(|s| eprintln!("milkdrop: {s}")),
        }
    }

    fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    #[allow(clippy::too_many_arguments)]
    pub fn texture(&mut self, id: u32, width: u32, height: u32, depth: u32, levels: u32, d3d_format: u32, render_target: bool, auto_mips: bool) {
        let (fmt, format_id) = format(d3d_format);
        let dim3 = depth > 1;
        let rendered = (render_target && !dim3 && levels <= 1).then_some((width, height));
        let (width, height) = rendered.map_or((width, height), |size| scaled(size, self.scale));
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
        if !dim3 {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("d3d9"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: depth },
            mip_level_count: levels.max(1),
            sample_count: 1,
            dimension: if dim3 { wgpu::TextureDimension::D3 } else { wgpu::TextureDimension::D2 },
            format: fmt,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&Default::default());
        let target = (!dim3).then(|| tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: 0, mip_level_count: Some(1), ..Default::default() }));
        let serial = self.next_serial();
        self.textures.insert(id, Texture { tex, view, target, levels: levels.max(1), format_id, dim3, auto_mips, rendered, serial });
        self.groups.clear();
        if render_target {
            self.clear(id, 0xFF00_0000);
        }
    }

    pub fn set_scale(&mut self, scale: f32) {
        if scale == self.scale {
            return;
        }
        self.scale = scale;
        self.flush();
        let rendered: Vec<(u32, (u32, u32))> = self.textures.iter().filter_map(|(id, t)| Some((*id, t.rendered?))).collect();
        for (id, size) in rendered {
            self.resize_target(id, scaled(size, scale));
        }
        self.groups.clear();
    }

    fn resize_target(&mut self, id: u32, (width, height): (u32, u32)) {
        let serial = self.next_serial();
        let old = &self.textures[&id];
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("d3d9"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: old.tex.format(),
            usage: old.tex.usage(),
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&Default::default());
        let from = old.view.clone();
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.copy(&mut enc, tex.format(), &from, &view);
        self.queue.submit([enc.finish()]);
        let t = self.textures.get_mut(&id).unwrap();
        (t.target, t.tex, t.view, t.serial) = (Some(view.clone()), tex, view, serial);
    }

    pub fn flush(&mut self) {
        self.end_pass();
        if self.ring_offset > 0 {
            let n = self.ring_offset.div_ceil(4) * 4;
            self.queue.write_buffer(&self.ring, 0, &self.staging[..n]);
        }
        let enc = self.encoder.replace(self.device.create_command_encoder(&Default::default())).unwrap();
        self.queue.submit([enc.finish()]);
        self.ring_offset = 0;
        self.last_uniform = None;
    }

    fn end_pass(&mut self) {
        if self.pass.take().is_some() && self.taps.is_some() {
            self.tap(self.pass_target);
        }
        self.pass_target = 0;
        self.pass_pipeline = None;
        self.pass_group = None;
    }

    fn tap(&mut self, id: u32) {
        let Some(t) = self.textures.get(&id) else { return };
        let size = wgpu::Extent3d { depth_or_array_layers: 1, ..t.tex.size() };
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("d3d9-tap"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: t.tex.format(),
            usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.encoder.as_mut().unwrap().copy_texture_to_texture(t.tex.as_image_copy(), tex.as_image_copy(), size);
        self.taps.as_mut().unwrap().push(Tap { target: id, width: size.width, height: size.height, tex });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upload(&mut self, id: u32, level: u32, data: &[u8], bytes_per_row: u32, width: u32, height: u32, depth: u32) {
        self.flush();
        if let Some(t) = self.textures.get_mut(&id)
            && let Some(size) = t.rendered.take()
            && size != (t.tex.width(), t.tex.height())
        {
            self.resize_target(id, size);
            self.groups.clear();
        }
        let Some(t) = self.textures.get(&id) else { return };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &t.tex, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: depth },
        );
        if t.auto_mips && level == 0 && t.levels > 1 {
            self.generate_mips(id);
        }
    }

    fn generate_mips(&mut self, id: u32) {
        let t = &self.textures[&id];
        let (tex, levels) = (t.tex.clone(), t.levels);
        let mip = |l: u32| tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() });
        let mut enc = self.device.create_command_encoder(&Default::default());
        for level in 1..levels {
            self.copy(&mut enc, tex.format(), &mip(level - 1), &mip(level));
        }
        self.queue.submit([enc.finish()]);
    }

    fn copy(&mut self, enc: &mut wgpu::CommandEncoder, format: wgpu::TextureFormat, from: &wgpu::TextureView, to: &wgpu::TextureView) {
        let device = &self.device;
        let (pipeline, sampler) = self.copies.entry(format).or_insert_with(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("d3d9-copy"), source: wgpu::ShaderSource::Wgsl(wgsl::COPY.into()) });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("d3d9-copy"),
                layout: None,
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
            (pipeline, sampler)
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(from) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }],
        });
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("d3d9-copy"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn shader(&mut self, id: u32, spirv: &[u8], inputs: [u32; 4]) -> bool {
        let hash = inputs.iter().flat_map(|v| v.to_le_bytes()).chain(spirv.iter().copied()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        if let Some(&canonical) = self.by_hash.get(&hash)
            && !matches!(self.shaders.get(&canonical), Some(ShaderSlot::Failed))
        {
            self.alias.insert(id, canonical);
            *self.users.entry(canonical).or_default() += 1;
            return true;
        }
        self.by_hash.insert(hash, id);
        self.users.insert(id, 1);
        self.shaders.insert(id, ShaderSlot::Pending);
        if let Some(sync) = &mut self.sync {
            sync.insert(id, spirv.to_vec());
            return true;
        }
        let job = Job { id, spirv: spirv.to_vec(), inputs, templates: self.templates.iter().filter(|t| t.1 == inputs).map(|t| t.0.clone()).collect() };
        self.jobs.send(job).is_ok()
    }

    pub fn held(&self) -> Held {
        Held { pipelines: self.pipelines.len(), shaders: self.shaders.len(), textures: self.textures.len() }
    }

    pub fn release_shader(&mut self, id: u32) {
        let shader = self.alias.remove(&id).unwrap_or(id);
        let Some(users) = self.users.get_mut(&shader) else { return };
        *users -= 1;
        if *users > 0 {
            return;
        }
        self.users.remove(&shader);
        self.shaders.remove(&shader);
        self.by_hash.retain(|_, id| *id != shader);
        self.pipelines.retain(|key, _| key[0] != shader);
        if let Some(sync) = &mut self.sync {
            sync.remove(&shader);
        }
    }

    pub fn release_texture(&mut self, id: u32) {
        if self.textures.remove(&id).is_some() {
            self.groups.clear();
        }
    }

    fn receive(&mut self, done: Done) {
        if !self.shaders.contains_key(&done.id) {
            return;
        }
        match done.shader {
            Ok(sh) => {
                self.stats.shaders += 1;
                self.shaders.insert(done.id, ShaderSlot::Ready(sh));
            }
            Err(e) => {
                self.stats.shader_failures += 1;
                self.shaders.insert(done.id, ShaderSlot::Failed);
                (self.log)(e);
            }
        }
        for (key, p) in done.pipelines {
            match p {
                Ok(p) => {
                    self.stats.prebuilt += 1;
                    self.pipelines.entry(key).or_insert(p);
                }
                Err(e) => (self.log)(e),
            }
        }
    }

    fn poll_worker(&mut self) {
        while let Ok(done) = self.done.try_recv() {
            self.receive(done);
        }
    }

    pub fn pending(&mut self) -> usize {
        if let Some(id) = self.sync.as_ref().and_then(|s| s.keys().next().copied()) {
            self.shader_ready(id);
            return self.sync.as_ref().map_or(0, HashMap::len);
        }
        self.poll_worker();
        self.shaders.values().filter(|s| matches!(s, ShaderSlot::Pending)).count()
    }

    fn shader_ready(&mut self, id: u32) -> Option<Arc<PixelShader>> {
        if let Some(spirv) = self.sync.as_mut().and_then(|s| s.remove(&id)) {
            let shader = self.shared.pixel_shader(&spirv).map(Arc::new);
            self.receive(Done { id, shader, pipelines: vec![] });
        }
        self.poll_worker();
        if matches!(self.shaders.get(&id), Some(ShaderSlot::Pending)) {
            self.stats.waits += 1;
            while matches!(self.shaders.get(&id), Some(ShaderSlot::Pending)) {
                match self.done.recv() {
                    Ok(done) => self.receive(done),
                    Err(_) => return None,
                }
            }
        }
        match self.shaders.get(&id) {
            Some(ShaderSlot::Ready(sh)) => Some(sh.clone()),
            _ => None,
        }
    }

    fn begin_pass(&mut self, target: u32, clear: Option<u32>) {
        if self.pass.is_some() && self.pass_target == target && clear.is_none() {
            return;
        }
        self.end_pass();
        let Some(t) = self.textures.get(&target) else { return };
        let Some(view) = &t.target else { return };
        let load = match clear {
            Some(c) => wgpu::LoadOp::Clear(wgpu::Color {
                r: ((c >> 16) & 255) as f64 / 255.0,
                g: ((c >> 8) & 255) as f64 / 255.0,
                b: (c & 255) as f64 / 255.0,
                a: (c >> 24) as f64 / 255.0,
            }),
            None => wgpu::LoadOp::Load,
        };
        let pass = self
            .encoder
            .as_mut()
            .unwrap()
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("d3d9"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        self.pass = Some(pass);
        self.pass_target = target;
        self.bound = Bound::default();
        self.stats.passes += 1;
    }

    pub fn clear(&mut self, id: u32, color: u32) {
        self.begin_pass(id, Some(color));
    }

    pub fn present(&mut self) {
        let t0 = web_time::Instant::now();
        self.flush();
        self.stats.replay_us += t0.elapsed().as_micros() as u64;
    }

    fn reserve(&mut self, bytes: usize) {
        if self.ring_offset + bytes <= RING_SIZE {
            return;
        }
        let target = self.pass_target;
        self.flush();
        if target != 0 {
            self.begin_pass(target, None);
        }
    }

    fn alloc(&mut self, bytes: usize, align: usize) -> usize {
        let offset = self.ring_offset.div_ceil(align) * align;
        self.ring_offset = offset + bytes;
        offset
    }

    fn sampler(&mut self, s: &[u32; 6]) -> (wgpu::Sampler, u64) {
        let key = s.iter().enumerate().fold(0u32, |k, (i, v)| k | ((v & 15) << (4 * i)));
        if let Some(v) = self.samplers.get(&key) {
            return v.clone();
        }
        let filter = |f: u32| if f >= 2 { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("d3d9"),
            address_mode_u: address(s[0]),
            address_mode_v: address(s[1]),
            address_mode_w: address(s[2]),
            mag_filter: filter(s[3]),
            min_filter: filter(s[4]),
            mipmap_filter: if s[5] == 2 { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
            lod_max_clamp: if s[5] == 0 { 0.0 } else { 32.0 },
            ..Default::default()
        });
        let serial = self.next_serial();
        self.samplers.insert(key, (sampler.clone(), serial));
        (sampler, serial)
    }

    fn remember_template(&mut self, spec: &Spec) {
        let t = spec.with_shader(0, [0; 4]);
        let key = t.key();
        if self.templates.iter().any(|x| x.1 == spec.inputs && x.0.key() == key) {
            return;
        }
        if self.templates.len() == MAX_TEMPLATES {
            self.templates.remove(0);
        }
        self.templates.push((t, spec.inputs));
    }

    fn tex_kind(&self, id: u32) -> u32 {
        match self.textures.get(&id) {
            Some(t) if t.dim3 => 2,
            Some(_) => 1,
            None => 0,
        }
    }

    fn texture_view(&self, d: &Draw, slot: &Slot) -> (&wgpu::TextureView, u64) {
        let id = d.stages[(slot.binding >> 1) as usize].texture;
        if let Some(t) = self.textures.get(&id).filter(|t| t.dim3 == slot.want3d) {
            return (&t.view, t.serial);
        }
        let dummy = if slot.want3d {
            &self.black3d
        } else if d.shader != 0 {
            &self.black2d
        } else {
            &self.white
        };
        (&dummy.view, dummy.serial)
    }

    fn bind_group(&mut self, p: &Pipeline, d: &Draw) -> Arc<wgpu::BindGroup> {
        let mut key = vec![p.group.id as u64];
        let mut samplers = HashMap::new();
        for slot in &p.slots {
            if slot.binding >= 32 {
                continue;
            }
            if slot.binding & 1 == 1 {
                let s = self.sampler(&d.stages[(slot.binding >> 1) as usize].sampler);
                key.push(s.1);
                samplers.insert(slot.binding, s.0);
            } else {
                key.push(self.texture_view(d, slot).1);
            }
        }
        if let Some(g) = self.groups.get(&key) {
            return g.clone();
        }
        if self.groups.len() > 4096 {
            self.groups.clear();
        }
        let entries: Vec<wgpu::BindGroupEntry> = p
            .slots
            .iter()
            .map(|slot| {
                let b = slot.binding;
                let resource = if b == 32 {
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &self.ring, offset: 0, size: NonZeroU64::new(CONSTANTS_SIZE as u64) })
                } else if b > 32 {
                    self.zeros.as_entire_binding()
                } else if b & 1 == 1 {
                    wgpu::BindingResource::Sampler(&samplers[&b])
                } else {
                    wgpu::BindingResource::TextureView(self.texture_view(d, slot).0)
                };
                wgpu::BindGroupEntry { binding: b, resource }
            })
            .collect();
        let g = Arc::new(self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("d3d9"), layout: &p.group.layout, entries: &entries }));
        self.groups.insert(key, g.clone());
        g
    }

    fn uniform(&mut self, d: &Draw) -> usize {
        let clip = [1.0 / d.viewport[2], 1.0 / d.viewport[3]];
        if let Some(u) = self.last_uniform
            && clip == self.last_clip
            && d.matrix == self.last_matrix
        {
            return u;
        }
        let offset = self.alloc(UNIFORM_SIZE, self.uniform_align);
        self.staging[offset..offset + 64].copy_from_slice(bytemuck::cast_slice(&d.matrix));
        self.staging[offset + 64..offset + 72].copy_from_slice(bytemuck::cast_slice(&clip));
        self.last_matrix = d.matrix;
        self.last_clip = clip;
        self.last_uniform = Some(offset);
        offset
    }

    fn fan_buffer(&mut self, vertex_count: u32) -> wgpu::Buffer {
        if self.fan.as_ref().is_none_or(|(_, cap)| vertex_count > *cap) {
            let cap = vertex_count.next_power_of_two().max(1024);
            let idx: Vec<u32> = (0..cap - 2).flat_map(|i| [0, i + 1, i + 2]).collect();
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("d3d9-fan"),
                size: (idx.len() * 4) as u64,
                usage: wgpu::BufferUsages::INDEX,
                mapped_at_creation: true,
            });
            buf.slice(..).get_mapped_range_mut().unwrap().copy_from_slice(bytemuck::cast_slice(&idx));
            buf.unmap();
            self.fan = Some((buf, cap));
            self.bound.fan_index = false;
        }
        self.fan.as_ref().unwrap().0.clone()
    }

    pub fn draw(&mut self, d: &Draw) {
        let t0 = web_time::Instant::now();
        self.draw_inner(d);
        self.stats.replay_us += t0.elapsed().as_micros() as u64;
    }

    fn draw_inner(&mut self, d: &Draw) {
        if d.vertex_count == 0 || d.stride == 0 {
            return;
        }
        let Some(target) = self.textures.get(&d.target) else { return };
        let (format, format_id) = (target.tex.format(), target.format_id);
        let (sx, sy) = target.rendered.map_or((1.0, 1.0), |(w, h)| (target.tex.width() as f32 / w as f32, target.tex.height() as f32 / h as f32));
        let viewport = [d.viewport[0] * sx, d.viewport[1] * sy, d.viewport[2] * sx, d.viewport[3] * sy];
        let shader = self.alias.get(&d.shader).copied().unwrap_or(d.shader);
        let sh = if shader != 0 {
            match self.shader_ready(shader) {
                Some(sh) => Some(sh),
                None => {
                    self.stats.skipped += 1;
                    return;
                }
            }
        } else {
            None
        };
        let mut spec = Spec::new(d, format, format_id, |id| self.tex_kind(id));
        spec.shader = shader;
        let key = spec.key();
        let p = match self.pipelines.get(&key) {
            Some(p) => p.clone(),
            None => match self.shared.pipeline(&spec, sh.as_deref()) {
                Ok(p) => {
                    let p = Arc::new(p);
                    self.stats.pipelines += 1;
                    self.pipelines.insert(key, p.clone());
                    if sh.is_some() && self.sync.is_none() {
                        self.remember_template(&spec);
                    }
                    p
                }
                Err(e) => {
                    (self.log)(e);
                    self.stats.skipped += 1;
                    return;
                }
            },
        };
        let group = self.bind_group(&p, d);
        let stride = d.stride as usize;
        let vbytes = stride * d.vertex_count as usize;
        let index_count = d.index_count as usize;
        self.reserve(vbytes + stride + index_count * 4 + DRAW_OVERHEAD);
        if self.pass.is_none() || self.pass_target != d.target {
            self.begin_pass(d.target, None);
        }
        let voffset = self.alloc(vbytes, stride);
        self.staging[voffset..voffset + vbytes].copy_from_slice(unsafe { std::slice::from_raw_parts(d.vertices, vbytes) });
        let mut ioffset = 0;
        if !d.indices.is_null() {
            ioffset = self.alloc(index_count * 4, 4);
            let src = unsafe { std::slice::from_raw_parts(d.indices as *const u8, index_count * 4) };
            self.staging[ioffset..ioffset + index_count * 4].copy_from_slice(src);
        }
        let uoffset = self.uniform(d);
        let coffset = p.constants.then(|| {
            let o = self.alloc(CONSTANTS_SIZE, self.uniform_align);
            let src = unsafe { std::slice::from_raw_parts(d.constants as *const u8, CONSTANTS_SIZE) };
            self.staging[o..o + CONSTANTS_SIZE].copy_from_slice(src);
            o
        });
        let fan = (d.indices.is_null() && d.topology == FAN && d.vertex_count >= 3).then(|| self.fan_buffer(d.vertex_count));

        let pass = self.pass.as_mut().unwrap();
        let b = &mut self.bound;
        let pid = Arc::as_ptr(&p) as usize;
        if b.pipeline != Some(pid) {
            pass.set_pipeline(&p.pipeline);
            b.pipeline = Some(pid);
        }
        let gid = Arc::as_ptr(&group) as usize;
        if let Some(c) = coffset {
            pass.set_bind_group(0, &*group, &[c as u32]);
            b.group = None;
        } else if b.group != Some(gid) {
            pass.set_bind_group(0, &*group, &[]);
            b.group = Some(gid);
        }
        if b.uniform != Some(uoffset) {
            pass.set_bind_group(1, &self.uniform_group, &[uoffset as u32]);
            b.uniform = Some(uoffset);
        }
        let vp = viewport;
        if b.viewport != Some(vp) {
            pass.set_viewport(vp[0], vp[1], vp[2], vp[3], 0.0, 1.0);
            b.viewport = Some(vp);
        }
        if !b.vertex {
            pass.set_vertex_buffer(0, self.ring.slice(..));
            b.vertex = true;
        }
        let first = (voffset / stride) as u32;
        if !d.indices.is_null() {
            if !b.ring_index {
                pass.set_index_buffer(self.ring.slice(..), wgpu::IndexFormat::Uint32);
                b.ring_index = true;
                b.fan_index = false;
            }
            let i0 = (ioffset / 4) as u32;
            pass.draw_indexed(i0..i0 + d.index_count, first as i32, 0..1);
        } else if d.topology == FAN {
            if let Some(fan) = fan {
                if !b.fan_index {
                    pass.set_index_buffer(fan.slice(..), wgpu::IndexFormat::Uint32);
                    b.fan_index = true;
                    b.ring_index = false;
                }
                pass.draw_indexed(0..(d.vertex_count - 2) * 3, first as i32, 0..1);
            }
        } else {
            pass.draw(first..first + d.vertex_count, 0..1);
        }
        self.pass_pipeline = Some(p);
        self.pass_group = Some(group);
        self.stats.draws += 1;
    }
}
