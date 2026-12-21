use crate::gpu::Draw;
use crate::wgsl::{self, Attr, FixedStage, Output};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const FAN: u32 = 6;

pub struct GroupLayout {
    pub id: u32,
    pub layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
}

pub struct Slot {
    pub binding: u32,
    pub want3d: bool,
}

pub struct Pipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub group: Arc<GroupLayout>,
    pub slots: Vec<Slot>,
    pub constants: bool,
}

pub struct PixelShader {
    module: wgpu::ShaderModule,
    bindings: Vec<(u32, bool, bool)>,
    inputs: HashMap<u32, String>,
}

#[derive(Clone)]
pub struct StageSpec {
    pub ops: [u32; 6],
    pub kind: u32,
}

#[derive(Clone)]
pub struct Spec {
    pub shader: u32,
    pub topology: u32,
    pub fvf: u32,
    pub stride: u32,
    pub indexed: bool,
    pub blend: u32,
    pub src_blend: u32,
    pub dst_blend: u32,
    pub blend_op: u32,
    pub color_write: u32,
    pub format_id: u32,
    pub format: wgpu::TextureFormat,
    pub decl: Vec<u8>,
    pub inputs: [u32; 4],
    pub tfactor: u32,
    pub stages: [StageSpec; 2],
}

impl Spec {
    pub fn new(d: &Draw, format: wgpu::TextureFormat, format_id: u32, kind: impl Fn(u32) -> u32) -> Self {
        let decl = if d.decl.is_null() { vec![] } else { unsafe { std::slice::from_raw_parts(d.decl, d.decl_count as usize * 8) }.to_vec() };
        let stage = |i: usize| {
            let s = &d.stages[i];
            StageSpec { ops: [s.color_op, s.color_arg1, s.color_arg2, s.alpha_op, s.alpha_arg1, s.alpha_arg2], kind: kind(s.texture) }
        };
        Self {
            shader: d.shader,
            topology: d.topology,
            fvf: d.fvf,
            stride: d.stride,
            indexed: !d.indices.is_null(),
            blend: if d.blend_enable != 0 { d.src_blend | d.dst_blend << 8 | d.blend_op << 16 } else { 0 },
            src_blend: d.src_blend,
            dst_blend: d.dst_blend,
            blend_op: d.blend_op,
            color_write: d.color_write & if d.target_opaque != 0 { 7 } else { 15 },
            format_id,
            format,
            decl,
            inputs: d.input_location,
            tfactor: d.tfactor,
            stages: [stage(0), stage(1)],
        }
    }

    pub fn key(&self) -> Vec<u32> {
        let mut k = Vec::with_capacity(48);
        k.extend([self.shader, self.topology, self.fvf, self.stride, self.indexed as u32, self.blend, self.color_write, self.format_id]);
        k.push((self.decl.len() / 8) as u32);
        k.extend(self.decl.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())));
        if self.shader != 0 {
            k.extend(self.inputs);
        } else {
            k.push(self.tfactor);
            for s in &self.stages {
                k.extend(s.ops);
                k.push(s.kind);
            }
        }
        k
    }

    pub fn with_shader(&self, shader: u32, inputs: [u32; 4]) -> Self {
        Self { shader, inputs, ..self.clone() }
    }
}

pub struct Shared {
    pub device: wgpu::Device,
    pub uniform_layout: wgpu::BindGroupLayout,
    layouts: Mutex<HashMap<String, Arc<GroupLayout>>>,
    modules: Mutex<HashMap<String, wgpu::ShaderModule>>,
    next_layout: AtomicU32,
}

fn blend_factor(v: u32) -> wgpu::BlendFactor {
    use wgpu::BlendFactor::*;
    match v {
        1 => Zero,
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

fn vertex_layout(spec: &Spec) -> Vec<Attr> {
    let mut attrs = vec![];
    if !spec.decl.is_empty() {
        for e in spec.decl.chunks_exact(8) {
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
        return attrs;
    }
    let fvf = spec.fvf;
    attrs.push(Attr { location: 0, offset: 0, format: wgpu::VertexFormat::Float32x3, n: 3, color: false });
    let mut offset = if fvf & 0xE == 4 { 16 } else { 12 };
    if fvf & 0x10 != 0 {
        offset += 12;
    }
    if fvf & 0x40 != 0 {
        attrs.push(Attr { location: 1, offset, format: wgpu::VertexFormat::Unorm8x4, n: 4, color: true });
        offset += 4;
    }
    if fvf & 0x80 != 0 {
        offset += 4;
    }
    for i in 0..(fvf >> 8) & 0xF {
        let n = match (fvf >> (16 + i * 2)) & 3 {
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
    attrs
}

impl Shared {
    pub fn new(device: wgpu::Device, uniform_layout: wgpu::BindGroupLayout) -> Self {
        Self { device, uniform_layout, layouts: Mutex::default(), modules: Mutex::default(), next_layout: AtomicU32::new(1) }
    }

    fn create_module(&self, code: &str) -> Result<wgpu::ShaderModule, String> {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(code.into()) });
        match validation(scope) {
            Some(e) => Err(format!("shader module: {e}")),
            None => Ok(module),
        }
    }

    fn module(&self, code: &str) -> Result<wgpu::ShaderModule, String> {
        if let Some(m) = self.modules.lock().unwrap().get(code) {
            return Ok(m.clone());
        }
        let m = self.create_module(code)?;
        self.modules.lock().unwrap().insert(code.to_string(), m.clone());
        Ok(m)
    }

    pub fn pixel_shader(&self, spirv: &[u8]) -> Result<PixelShader, String> {
        let t = wgsl::from_spirv(spirv)?;
        Ok(PixelShader { module: self.create_module(&t.wgsl)?, bindings: t.bindings, inputs: t.inputs })
    }

    fn group_layout(&self, bindings: &[(u32, bool, bool)]) -> Arc<GroupLayout> {
        let key = bindings.iter().map(|(b, d3, _)| format!("{b}:{d3}")).collect::<Vec<_>>().join(",");
        let mut layouts = self.layouts.lock().unwrap();
        if let Some(l) = layouts.get(&key) {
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
        let l = Arc::new(GroupLayout { id: self.next_layout.fetch_add(1, Ordering::Relaxed), layout, pipeline_layout });
        layouts.insert(key, l.clone());
        l
    }

    pub fn pipeline(&self, spec: &Spec, sh: Option<&PixelShader>) -> Result<Pipeline, String> {
        let attrs = vertex_layout(spec);
        let (fs, outputs, bindings): (wgpu::ShaderModule, Vec<Output>, Vec<(u32, bool, bool)>) = match sh {
            Some(sh) => {
                let outputs = [(spec.inputs[0], 1), (spec.inputs[1], 2), (spec.inputs[2], 3), (spec.inputs[3], 4)]
                    .into_iter()
                    .filter_map(|(loc, src)| sh.inputs.get(&loc).map(|ty| Output { location: loc, source: src, ty: ty.clone() }))
                    .collect();
                (sh.module.clone(), outputs, sh.bindings.clone())
            }
            None => {
                let stages: Vec<FixedStage> = spec
                    .stages
                    .iter()
                    .map(|s| FixedStage {
                        color_op: s.ops[0],
                        color_arg1: s.ops[1],
                        color_arg2: s.ops[2],
                        alpha_op: s.ops[3],
                        alpha_arg1: s.ops[4],
                        alpha_arg2: s.ops[5],
                        texture_2d: s.kind == 1,
                    })
                    .collect();
                let (code, used) = wgsl::fixed_fragment(&stages, spec.tfactor);
                let outputs = (0..3).map(|i| Output { location: i, source: i + 1, ty: "vec4f".into() }).collect();
                let bindings = used.iter().flat_map(|&i| [(2 * i, false, false), (2 * i + 1, false, true)]).collect();
                (self.module(&code)?, outputs, bindings)
            }
        };
        let vs_code = wgsl::vertex(&attrs, &outputs, sh.is_none());
        let vs = self.module(&vs_code)?;
        let blend = (spec.blend != 0).then(|| {
            let c = wgpu::BlendComponent { src_factor: blend_factor(spec.src_blend), dst_factor: blend_factor(spec.dst_blend), operation: blend_op(spec.blend_op) };
            wgpu::BlendState { color: c, alpha: c }
        });
        let topo = if spec.topology == FAN { wgpu::PrimitiveTopology::TriangleList } else { topology(spec.topology) };
        let group = self.group_layout(&bindings);
        let vattrs: Vec<wgpu::VertexAttribute> = attrs.iter().map(|a| wgpu::VertexAttribute { format: a.format, offset: a.offset, shader_location: a.location }).collect();
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("d3d9"),
            layout: Some(&group.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vs,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: spec.stride as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vattrs })],
            },
            primitive: wgpu::PrimitiveState {
                topology: topo,
                strip_index_format: (spec.indexed && topo.is_strip()).then_some(wgpu::IndexFormat::Uint32),
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: spec.format, blend, write_mask: wgpu::ColorWrites::from_bits_truncate(spec.color_write) })],
            }),
            multiview_mask: None,
            cache: None,
        });
        if let Some(e) = validation(scope) {
            return Err(format!("pipeline: {e}\n{vs_code}"));
        }
        let slots = bindings.iter().map(|&(binding, want3d, _)| Slot { binding, want3d }).collect();
        Ok(Pipeline { pipeline, group, slots, constants: bindings.iter().any(|b| b.0 == 32) })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn validation(scope: wgpu::ErrorScopeGuard) -> Option<wgpu::Error> {
    pollster::block_on(scope.pop())
}

#[cfg(target_arch = "wasm32")]
fn validation(scope: wgpu::ErrorScopeGuard) -> Option<wgpu::Error> {
    drop(scope);
    None
}
