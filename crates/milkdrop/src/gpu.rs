use crate::wgsl::{self, Attr, Output};
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;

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
    pub stages: [Stage; 8],
    pub vertices: *const u8,
    pub indices: *const u32,
    pub constants: *const f32,
    pub decl: *const u8,
}

const FAN: u32 = 6;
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
    serial: u64,
}

struct PixelShader {
    module: wgpu::ShaderModule,
    bindings: Vec<(u32, bool, bool)>,
    inputs: HashMap<u32, String>,
}

struct GroupLayout {
    id: u32,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
}

struct Slot {
    binding: u32,
    want3d: bool,
}

struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    group: Arc<GroupLayout>,
    slots: Vec<Slot>,
    constants: bool,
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
    shaders: HashMap<u32, PixelShader>,
    modules: HashMap<String, wgpu::ShaderModule>,
    pipelines: HashMap<Vec<u32>, Arc<Pipeline>>,
    groups: HashMap<Vec<u64>, Arc<wgpu::BindGroup>>,
    layouts: HashMap<String, Arc<GroupLayout>>,
    samplers: HashMap<u32, (wgpu::Sampler, u64)>,
    pub stats: Stats,
    ring: wgpu::Buffer,
    staging: Vec<u8>,
    ring_offset: usize,
    zeros: wgpu::Buffer,
    serial: u64,
    white: Dummy,
    black2d: Dummy,
    black3d: Dummy,
    uniform_layout: wgpu::BindGroupLayout,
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
    mips: HashMap<wgpu::TextureFormat, (wgpu::RenderPipeline, wgpu::Sampler)>,
    uniform_align: usize,
    pub log: Box<dyn FnMut(String) + Send>,
}

fn blend_factor(v: u32) -> wgpu::BlendFactor {
    use wgpu::BlendFactor::*;
    match v {
        1 => Zero,
        2 => One,
        3 => Src,
        4 => OneMinusSrc,
        5 => SrcAlpha,
        6 => OneMinusSrcAlpha,
        7 => DstAlpha,
        8 => OneMinusDstAlpha,
        9 => Dst,
        10 => OneMinusDst,
        11 => SrcAlphaSaturated,
        14 => Constant,
        15 => OneMinusConstant,
        _ => One,
    }
}

fn blend_op(v: u32) -> wgpu::BlendOperation {
    use wgpu::BlendOperation::*;
    match v {
        2 => Subtract,
        3 => ReverseSubtract,
        4 => Min,
        5 => Max,
        _ => Add,
    }
}

fn topology(v: u32) -> wgpu::PrimitiveTopology {
    use wgpu::PrimitiveTopology::*;
    match v {
        1 => PointList,
        2 => LineList,
        3 => LineStrip,
        5 => TriangleStrip,
        _ => TriangleList,
    }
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

fn decl_type(t: u8) -> (wgpu::VertexFormat, u32) {
    use wgpu::VertexFormat::*;
    match t {
        0 => (Float32, 1),
        1 => (Float32x2, 2),
        2 => (Float32x3, 3),
        4 | 5 | 8 => (Unorm8x4, 4),
        _ => (Float32x4, 4),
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
        Self {
            device,
            queue,
            textures: HashMap::new(),
            shaders: HashMap::new(),
            modules: HashMap::new(),
            pipelines: HashMap::new(),
            groups: HashMap::new(),
            layouts: HashMap::new(),
            samplers: HashMap::new(),
            stats: Stats::default(),
            ring,
            staging: vec![0; RING_SIZE],
            ring_offset: 0,
            zeros,
            serial,
            white,
            black2d,
            black3d,
            uniform_layout,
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
            mips: HashMap::new(),
            uniform_align,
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
        self.textures.insert(id, Texture { tex, view, target, levels: levels.max(1), format_id, dim3, auto_mips, serial });
        self.groups.clear();
        if render_target {
            self.clear(id, 0xFF00_0000);
        }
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
        self.pass = None;
        self.pass_target = 0;
        self.pass_pipeline = None;
        self.pass_group = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upload(&mut self, id: u32, level: u32, data: &[u8], bytes_per_row: u32, width: u32, height: u32, depth: u32) {
        self.flush();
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
        let format = t.tex.format();
        let device = &self.device;
        let (pipeline, sampler) = self.mips.entry(format).or_insert_with(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("d3d9-mips"), source: wgpu::ShaderSource::Wgsl(wgsl::MIPS.into()) });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("d3d9-mips"),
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
        let mut enc = device.create_command_encoder(&Default::default());
        for level in 1..t.levels {
            let mip = |l: u32| t.tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&mip(level - 1)) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                ],
            });
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("d3d9-mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &mip(level),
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
        self.queue.submit([enc.finish()]);
    }

    pub fn shader(&mut self, id: u32, spirv: &[u8]) -> bool {
        match wgsl::from_spirv(spirv) {
            Ok(ps) => {
                let module = self.create_module(&ps.wgsl);
                match module {
                    Some(module) => {
                        self.shaders.insert(id, PixelShader { module, bindings: ps.bindings, inputs: ps.inputs });
                        self.stats.shaders += 1;
                        true
                    }
                    None => {
                        self.stats.shader_failures += 1;
                        false
                    }
                }
            }
            Err(e) => {
                self.stats.shader_failures += 1;
                (self.log)(format!("naga: {e}"));
                false
            }
        }
    }

    fn create_module(&mut self, code: &str) -> Option<wgpu::ShaderModule> {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(code.into()) });
        match pollster::block_on(scope.pop()) {
            Some(e) => {
                (self.log)(format!("shader module: {e}"));
                None
            }
            None => Some(module),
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
        self.flush();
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

    fn vertex_layout(&self, d: &Draw) -> Vec<Attr> {
        let mut attrs = vec![];
        if !d.decl.is_null() {
            let decl = unsafe { std::slice::from_raw_parts(d.decl, d.decl_count as usize * 8) };
            for e in decl.chunks_exact(8) {
                let offset = u16::from_le_bytes([e[2], e[3]]) as u64;
                let (ty, usage, index) = (e[4], e[6], e[7]);
                let (format, n) = decl_type(ty);
                let location = match usage {
                    0 => 0,
                    10 => 1,
                    5 => 2 + index as u32,
                    _ => continue,
                };
                attrs.push(Attr { location, offset, format, n, color: ty == 4 });
            }
        } else {
            attrs.push(Attr { location: 0, offset: 0, format: wgpu::VertexFormat::Float32x3, n: 3, color: false });
            let mut offset = if d.fvf & 0xE == 4 { 16 } else { 12 };
            if d.fvf & 0x10 != 0 {
                offset += 12;
            }
            if d.fvf & 0x40 != 0 {
                attrs.push(Attr { location: 1, offset, format: wgpu::VertexFormat::Unorm8x4, n: 4, color: true });
                offset += 4;
            }
            if d.fvf & 0x80 != 0 {
                offset += 4;
            }
            for i in 0..(d.fvf >> 8) & 0xF {
                let n = match (d.fvf >> (16 + i * 2)) & 3 {
                    3 => 1,
                    1 => 3,
                    2 => 4,
                    _ => 2,
                };
                let format = match n {
                    1 => wgpu::VertexFormat::Float32,
                    3 => wgpu::VertexFormat::Float32x3,
                    4 => wgpu::VertexFormat::Float32x4,
                    _ => wgpu::VertexFormat::Float32x2,
                };
                attrs.push(Attr { location: 2 + i, offset, format, n, color: false });
                offset += n as u64 * 4;
            }
        }
        attrs
    }

    fn group_layout(&mut self, bindings: &[(u32, bool, bool)]) -> Arc<GroupLayout> {
        let key = bindings.iter().map(|(b, d3, _)| format!("{b}:{d3}")).collect::<Vec<_>>().join(",");
        if let Some(l) = self.layouts.get(&key) {
            return l.clone();
        }
        let visibility = wgpu::ShaderStages::FRAGMENT;
        let entries: Vec<_> = bindings
            .iter()
            .map(|&(binding, dim3, _)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility,
                count: None,
                ty: if binding >= 32 {
                    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: binding == 32, min_binding_size: None }
                } else if binding & 1 == 1 {
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
                } else {
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: if dim3 { wgpu::TextureViewDimension::D3 } else { wgpu::TextureViewDimension::D2 },
                        multisampled: false,
                    }
                },
            })
            .collect();
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("d3d9"), entries: &entries });
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("d3d9"),
            bind_group_layouts: &[Some(&layout), Some(&self.uniform_layout)],
            immediate_size: 0,
        });
        let l = Arc::new(GroupLayout { id: self.layouts.len() as u32 + 1, layout, pipeline_layout });
        self.layouts.insert(key, l.clone());
        l
    }

    fn tex_kind(&self, id: u32) -> u32 {
        match self.textures.get(&id) {
            Some(t) if t.dim3 => 2,
            Some(_) => 1,
            None => 0,
        }
    }

    fn pipeline_key(&self, d: &Draw) -> Vec<u32> {
        let mut k = Vec::with_capacity(48);
        k.extend([d.shader, d.topology, d.fvf, d.stride, (!d.indices.is_null()) as u32]);
        k.push(if d.blend_enable != 0 { d.src_blend | d.dst_blend << 8 | d.blend_op << 16 } else { 0 });
        k.push(d.color_write & if d.target_opaque != 0 { 7 } else { 15 });
        k.push(self.textures.get(&d.target).map_or(0, |t| t.format_id));
        k.push(d.decl_count);
        if !d.decl.is_null() {
            let decl = unsafe { std::slice::from_raw_parts(d.decl, d.decl_count as usize * 8) };
            k.extend(decl.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())));
        }
        if d.shader != 0 {
            k.extend(d.input_location);
        } else {
            k.push(d.tfactor);
            for s in &d.stages[..2] {
                k.extend([s.color_op, s.color_arg1, s.color_arg2, s.alpha_op, s.alpha_arg1, s.alpha_arg2]);
                k.push(self.tex_kind(s.texture));
            }
        }
        k
    }

    fn create_pipeline(&mut self, d: &Draw) -> Option<Arc<Pipeline>> {
        let attrs = self.vertex_layout(d);
        let (fs, outputs, bindings): (wgpu::ShaderModule, Vec<Output>, Vec<(u32, bool, bool)>) = if d.shader != 0 {
            let sh = self.shaders.get(&d.shader)?;
            let outputs: Vec<Output> = [(d.input_location[0], 1), (d.input_location[1], 2), (d.input_location[2], 3), (d.input_location[3], 4)]
                .into_iter()
                .filter_map(|(loc, src)| sh.inputs.get(&loc).map(|ty| Output { location: loc, source: src, ty: ty.clone() }))
                .collect();
            let missing: Vec<_> = sh.inputs.keys().filter(|l| !outputs.iter().any(|o| o.location == **l)).collect();
            if !missing.is_empty() {
                let msg = format!("unmapped pixel shader inputs {missing:?} (map {:?})", d.input_location);
                (self.log)(msg);
            }
            (sh.module.clone(), outputs, sh.bindings.clone())
        } else {
            let stages: Vec<wgsl::FixedStage> = d.stages[..2]
                .iter()
                .map(|s| wgsl::FixedStage {
                    color_op: s.color_op,
                    color_arg1: s.color_arg1,
                    color_arg2: s.color_arg2,
                    alpha_op: s.alpha_op,
                    alpha_arg1: s.alpha_arg1,
                    alpha_arg2: s.alpha_arg2,
                    texture_2d: self.tex_kind(s.texture) == 1,
                })
                .collect();
            let (code, used) = wgsl::fixed_fragment(&stages, d.tfactor);
            let module = self.module(&code)?;
            let outputs = (0..3).map(|i| Output { location: i, source: i + 1, ty: "vec4f".into() }).collect();
            let bindings = used.iter().flat_map(|&i| [(2 * i, false, false), (2 * i + 1, false, true)]).collect();
            (module, outputs, bindings)
        };
        let vs_code = wgsl::vertex(&attrs, &outputs, d.shader == 0);
        let vs = self.module(&vs_code)?;
        let blend = (d.blend_enable != 0).then(|| {
            let c = wgpu::BlendComponent { src_factor: blend_factor(d.src_blend), dst_factor: blend_factor(d.dst_blend), operation: blend_op(d.blend_op) };
            wgpu::BlendState { color: c, alpha: c }
        });
        let write_mask = wgpu::ColorWrites::from_bits_truncate(d.color_write & if d.target_opaque != 0 { 7 } else { 15 });
        let topo = if d.topology == FAN { wgpu::PrimitiveTopology::TriangleList } else { topology(d.topology) };
        let group = self.group_layout(&bindings);
        let target_format = self.textures.get(&d.target)?.tex.format();
        let vattrs: Vec<wgpu::VertexAttribute> = attrs.iter().map(|a| wgpu::VertexAttribute { format: a.format, offset: a.offset, shader_location: a.location }).collect();
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("d3d9"),
            layout: Some(&group.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vs,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: d.stride as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vattrs })],
            },
            primitive: wgpu::PrimitiveState {
                topology: topo,
                strip_index_format: (!d.indices.is_null() && topo.is_strip()).then_some(wgpu::IndexFormat::Uint32),
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: target_format, blend, write_mask })],
            }),
            multiview_mask: None,
            cache: None,
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            (self.log)(format!("pipeline: {e}\n{vs_code}"));
            return None;
        }
        self.stats.pipelines += 1;
        let slots = bindings.iter().map(|&(binding, want3d, _)| Slot { binding, want3d }).collect();
        Some(Arc::new(Pipeline { pipeline, group, slots, constants: bindings.iter().any(|b| b.0 == 32) }))
    }

    fn module(&mut self, code: &str) -> Option<wgpu::ShaderModule> {
        if let Some(m) = self.modules.get(code) {
            return Some(m.clone());
        }
        let m = self.create_module(code)?;
        self.modules.insert(code.to_string(), m.clone());
        Some(m)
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
        if d.shader != 0 && !self.shaders.contains_key(&d.shader) {
            self.stats.skipped += 1;
            return;
        }
        if d.vertex_count == 0 || d.stride == 0 || !self.textures.contains_key(&d.target) {
            return;
        }
        let key = self.pipeline_key(d);
        let p = match self.pipelines.get(&key) {
            Some(p) => p.clone(),
            None => match self.create_pipeline(d) {
                Some(p) => {
                    self.pipelines.insert(key, p.clone());
                    p
                }
                None => {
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
        let vp = d.viewport;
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
