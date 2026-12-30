//! bz — the Belousov–Zhabotinsky reaction, as a scene. Three species chase
//! each other round a cycle (a feeds on b, b on c, c on a) and diffuse into
//! their neighbours; from noise the dish organises itself into spiral waves
//! that never settle.
//!
//! The reaction runs on the GPU: two small float textures, each step reading
//! one and writing the other (a 3x3 average, then the reaction). The bass
//! pushes the reaction rate and how many steps a frame takes, so the waves
//! run with the music. A kick after a long quiet throws the dish back to
//! noise. The picture is the three species in the palette's three accents,
//! scaled up to the frame and dissolved in from the scene before it.

use crate::{BLEND, Frame, Native};

/// The dish, in cells. Small on purpose: the waves are a few cells wide, and
/// the picture is scaled up smooth.
const DISH: (u32, u32) = (384, 216);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The reaction's rate at rest, and how far the bass pushes it. The three
/// species share one rate: with unequal rates one of them takes the dish.
const REACT: f32 = 1.0;
const PUSH: f32 = 0.4;
/// Steps a second at rest and at full bass; never more than MOST a frame.
const RATE: f32 = 24.0;
const RATE_BASS: f32 = 30.0;
const MOST: u32 = 3;
/// MilkDrop's levels sit near 1 on a steady track.
const LEVEL: f32 = 0.5;
const HIT: f32 = 0.625;
const REARM: f32 = 0.525;
const HIT_GAP_SECONDS: f32 = 0.2;
const DROP_SECONDS: f32 = 6.0;

const SHADER: &str = r#"
struct U {
    texel: vec2<f32>,
    res: vec2<f32>,
    alpha: f32,
    beta: f32,
    gamma: f32,
    seed: f32,
    fade: f32,
    time: f32,
    pad: vec2<f32>,
    a0: vec4<f32>,
    a1: vec4<f32>,
    a2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var dish: texture_2d<f32>;
@group(0) @binding(2) var smooth_dish: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn hash(p: vec2<f32>) -> vec3<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q = q + dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

// One step of the reaction, from the other texture into this one.
@fragment
fn step_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    if (u.seed > 0.5) {
        return vec4<f32>(hash(p.xy + vec2<f32>(u.time * 61.0, u.time * 17.0)), 1.0);
    }
    let uv = p.xy * u.texel;
    var s = vec3<f32>(0.0);
    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            s = s + textureSampleLevel(dish, smooth_dish, uv + vec2<f32>(f32(x), f32(y)) * u.texel, 0.0).rgb;
        }
    }
    s = s / 9.0;
    let a = s.r + s.r * (u.alpha * s.g - u.gamma * s.b);
    let b = s.g + s.g * (u.beta * s.b - u.alpha * s.r);
    let c = s.b + s.b * (u.gamma * s.r - u.beta * s.g);
    return vec4<f32>(clamp(vec3<f32>(a, b, c), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// The dish in the palette's accents, over the frame before.
@fragment
fn show_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let s = textureSampleLevel(dish, smooth_dish, p.xy / u.res, 0.0).rgb;
    let w = s * s * (3.0 - 2.0 * s);
    let c = u.a0.rgb * w.r + u.a1.rgb * w.g * 0.85 + u.a2.rgb * w.b * 0.6;
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * u.fade, u.fade);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    texel: [f32; 2],
    res: [f32; 2],
    alpha: f32,
    beta: f32,
    gamma: f32,
    seed: f32,
    fade: f32,
    time: f32,
    pad: [f32; 2],
    accents: [[f32; 4]; 3],
}

struct Bz {
    step: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    /// The two dishes' views, and a bind group reading each.
    views: [wgpu::TextureView; 2],
    reads: [wgpu::BindGroup; 2],
    /// Which dish holds the reaction now.
    at: usize,
    seeded: bool,
    owed: f32,
    armed: bool,
    since_kick: f32,
    /// The show's time at the first frame: the fade runs on the show's clock.
    loaded: Option<f64>,
    last_time: f64,
}

pub fn make(device: &wgpu::Device, format: wgpu::TextureFormat) -> anyhow::Result<Box<dyn Native>> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("bz"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bz"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("bz"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = |fs: &str, format, blend| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bz"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let step = pipeline("step_fs", FORMAT, None);
    let show = pipeline(
        "show_fs",
        format,
        Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
    );
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bz"),
        size: size_of::<Uniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("bz"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let view = || {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("bz dish"),
                size: wgpu::Extent3d {
                    width: DISH.0,
                    height: DISH.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default())
    };
    let views = [view(), view()];
    let read = |view: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bz"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        })
    };
    let reads = [read(&views[0]), read(&views[1])];
    if let Some(e) = crate::caught::check("native/bz", scope) {
        anyhow::bail!("bz: {e}");
    }
    Ok(Box::new(Bz {
        step,
        show,
        uniform,
        views,
        reads,
        at: 0,
        seeded: false,
        owed: 0.0,
        armed: true,
        since_kick: f32::INFINITY,
        loaded: None,
        last_time: 0.0,
    }))
}

impl Bz {
    /// Whether a kick lands after a long quiet: the dish goes back to noise.
    fn dropped(&mut self, dt: f32, low: f32) -> bool {
        self.since_kick += dt;
        if low < REARM {
            self.armed = true;
        }
        if self.armed && low >= HIT && self.since_kick >= HIT_GAP_SECONDS {
            self.armed = false;
            let quiet = self.since_kick.is_finite() && self.since_kick >= DROP_SECONDS;
            self.since_kick = 0.0;
            return quiet;
        }
        false
    }

    fn pass<'a>(
        enc: &'a mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) -> wgpu::RenderPass<'a> {
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bz"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }
}

impl Native for Bz {
    fn frame(&mut self, f: &mut Frame<'_>) {
        let mut dt = (f.info.time - self.last_time) as f32;
        self.last_time = f.info.time;
        if !(dt > 0.0 && dt < 1.0) {
            dt = 0.0;
        }
        let low = (f.levels[0] * LEVEL).clamp(0.0, 1.0);
        let seed = !self.seeded || self.dropped(dt, low);
        self.seeded = true;
        // every pass of a frame reads the one uniform: a seeding frame only seeds
        let steps = if seed {
            self.owed = 0.0;
            1
        } else {
            self.owed += dt.min(0.1) * (RATE + RATE_BASS * low);
            let n = (self.owed as u32).min(MOST);
            self.owed = (self.owed - n as f32).min(1.0);
            n
        };
        let accent = |i: usize| [f.accents[i][0], f.accents[i][1], f.accents[i][2], 1.0];
        let uniform = Uniform {
            texel: [1.0 / DISH.0 as f32, 1.0 / DISH.1 as f32],
            res: [f.info.width as f32, f.info.height as f32],
            alpha: REACT + PUSH * low,
            beta: REACT + PUSH * low,
            gamma: REACT + PUSH * low,
            seed: if seed { 1.0 } else { 0.0 },
            fade: ((f.info.time - *self.loaded.get_or_insert(f.info.time)) as f32 / BLEND)
                .clamp(0.0, 1.0),
            time: f.info.time as f32,
            pad: [0.0; 2],
            accents: [accent(0), accent(1), accent(2)],
        };
        f.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        for _ in 0..steps {
            let to = 1 - self.at;
            let mut pass = Self::pass(
                f.enc,
                &self.views[to],
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            );
            pass.set_pipeline(&self.step);
            pass.set_bind_group(0, &self.reads[self.at], &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            self.at = to;
        }
        let mut pass = Self::pass(f.enc, f.target, wgpu::LoadOp::Load);
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &self.reads[self.at], &[]);
        pass.draw(0..3, 0..1);
    }
}
