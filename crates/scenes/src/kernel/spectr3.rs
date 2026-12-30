//! spectr3 — cymatics' 3D spectrum as a native scene: the constant-Q spectrum
//! scrolling back in time as a lit surface. Ported from csquared's spectr3
//! plugin (its box, its camera, its height shaping), coloured by the palette's
//! accents instead of its pale/inferno looks. Six scenes, one per camera, each
//! a different way of seeing the same surface; the camera moves with the music
//! (a nudge on the kick, a drift with the mids) and never cuts.
//!
//! The surface is a fixed grid of vertices displaced by a small history
//! texture the CPU rolls one column a frame: the newest spectrum at the near
//! edge, four seconds of it scrolling back. The vertex shader lifts each
//! vertex by the sampled level (raised to 1.3, as spectr3 does), shades it
//! like a lit surface, and colours it on a ramp through the palette's accents.

use crate::{BLEND, Frame, Native};
use scene::spectrum;

/// The box, as spectr3's look.rs: half the pitch width, half the time depth, the height.
const BOX_A: f32 = 1.0;
const BOX_D: f32 = 0.6;
const BOX_H: f32 = 0.42;
/// Height = level ^ 1.3, spectr3's shaping.
const SHAPE: f32 = 1.3;
const FOV: f32 = 32.0 * std::f32::consts::PI / 180.0;
/// History rows: four seconds at the scene's one column a frame.
const ROWS: usize = 240;
/// Pitch vertices: one per bin and one between each pair, so the sampler
/// smooths the ridges (spectr3's own PITCH_VERTICES).
const PITCH: usize = 2 * spectrum::BINS - 1;
/// The uniform block's packed size, in bytes.
const UNIFORM_SIZE: usize = 160;

#[derive(Clone, Copy)]
enum Cam {
    Flyover,
    Cliff,
    Topdown,
    Orbit,
    Pushin,
    Canyon,
}

impl Cam {
    fn name(self) -> &'static str {
        match self {
            Cam::Flyover => "spectr3-flyover",
            Cam::Cliff => "spectr3-cliff",
            Cam::Topdown => "spectr3-topdown",
            Cam::Orbit => "spectr3-orbit",
            Cam::Pushin => "spectr3-pushin",
            Cam::Canyon => "spectr3-canyon",
        }
    }
}

const SHADER: &str = r#"
struct U {
    mvp: mat4x4<f32>,
    box_a: f32,
    box_d: f32,
    box_h: f32,
    cols: f32,
    rows: f32,
    pitch_verts: f32,
    fade: f32,
    pad: vec3<f32>,
    a0: vec4<f32>,
    a1: vec4<f32>,
    a2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var hist: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

@vertex
fn bg_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn bg_fs() -> @location(0) vec4<f32> {
    let ink = vec3<f32>(0.012, 0.014, 0.020);
    return vec4<f32>(ink * u.fade, u.fade);
}

fn ramp(h: f32) -> vec3<f32> {
    if (h < 0.3333) {
        // A dim tint of the first accent on the floor, so the quiet surface
        // still reads as a lit plate rather than a black void.
        return mix(u.a0.rgb * 0.16, u.a0.rgb, smoothstep(0.0, 0.3333, h));
    } else if (h < 0.6666) {
        return mix(u.a0.rgb, u.a1.rgb, smoothstep(0.3333, 0.6666, h));
    } else {
        return mix(u.a1.rgb, u.a2.rgb, smoothstep(0.6666, 1.0, h));
    }
}

fn shade(h: f32, pu: f32, tu: f32) -> vec3<f32> {
    let ex = 1.0 / u.cols;
    let ey = 1.0 / u.rows;
    let hp = textureSampleLevel(hist, samp, vec2<f32>(pu + ex, tu), 0.0).r;
    let hm = textureSampleLevel(hist, samp, vec2<f32>(pu - ex, tu), 0.0).r;
    let ht = textureSampleLevel(hist, samp, vec2<f32>(pu, tu + ey), 0.0).r;
    let hb = textureSampleLevel(hist, samp, vec2<f32>(pu, tu - ey), 0.0).r;
    let gx = (hp - hm) * u.box_h * u.cols / (4.0 * u.box_a);
    let gz = (ht - hb) * u.box_h * u.rows / (4.0 * u.box_d);
    let n = normalize(vec3<f32>(-gx, 1.0, -gz));
    let l = normalize(vec3<f32>(-0.4, 1.0, 0.5));
    let lit = 0.35 + 0.65 * max(dot(n, l), 0.0);
    return ramp(h) * lit;
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn surf_vs(@builtin(vertex_index) vi: u32) -> VsOut {
    let cols = u32(u.pitch_verts);
    let c = vi % cols;
    let r = vi / cols;
    let pitch = f32(c) / (u.pitch_verts - 1.0);
    let b = pitch * (u.cols - 1.0);
    let pu = (b + 0.5) / u.cols;
    let tu = (f32(r) + 0.5) / u.rows;
    let h = textureSampleLevel(hist, samp, vec2<f32>(pu, tu), 0.0).r;
    let x = (2.0 * pitch - 1.0) * u.box_a;
    let z = (2.0 * tu - 1.0) * u.box_d;
    let y = h * u.box_h;
    var out: VsOut;
    out.pos = u.mvp * vec4<f32>(x, y, z, 1.0);
    let lit = shade(h, pu, tu) * u.fade;
    out.color = vec4<f32>(lit, u.fade);
    out.uv = vec2<f32>(pitch, tu);
    return out;
}

@fragment
fn surf_fs(in: VsOut) -> @location(0) vec4<f32> {
    // A rule at each octave and along time: in silence the plate still reads
    // as a surface in space, where a flat dim sheet reads as nothing at all.
    let g = vec2<f32>(in.uv.x * 9.0, in.uv.y * 8.0);
    let d = abs(fract(g - 0.5) - 0.5) / fwidth(g);
    let rule = 1.0 - clamp(min(d.x, d.y), 0.0, 1.0);
    let ink = u.a1.rgb * 0.45 * u.fade;
    return vec4<f32>(mix(in.color.rgb, max(in.color.rgb, ink), rule), in.color.a);
}
"#;

type Mat = [f32; 16];

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut o = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = a[r] * b[c * 4]
                + a[4 + r] * b[c * 4 + 1]
                + a[8 + r] * b[c * 4 + 2]
                + a[12 + r] * b[c * 4 + 3];
        }
    }
    o
}

fn perspective(fovy: f32, aspect: f32, n: f32, f: f32) -> Mat {
    let t = 1.0 / (fovy / 2.0).tan();
    let mut o = [0.0f32; 16];
    o[0] = t / aspect;
    o[5] = t;
    o[10] = (f + n) / (n - f);
    o[11] = -1.0;
    o[14] = 2.0 * f * n / (n - f);
    o
}

fn look_at(eye: [f32; 3], at: [f32; 3], up: [f32; 3]) -> Mat {
    let fwd = norm([at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]]);
    let right = norm(cross(fwd, up));
    let u = cross(right, fwd);
    let mut m = [0.0f32; 16];
    m[0] = right[0];
    m[4] = right[1];
    m[8] = right[2];
    m[12] = -dot(right, eye);
    m[1] = u[0];
    m[5] = u[1];
    m[9] = u[2];
    m[13] = -dot(u, eye);
    m[2] = -fwd[0];
    m[6] = -fwd[1];
    m[10] = -fwd[2];
    m[14] = dot(fwd, eye);
    m[15] = 1.0;
    m
}

fn orbit_eye(at: [f32; 3], yaw: f32, pitch: f32, dist: f32) -> [f32; 3] {
    let cp = pitch.cos();
    [
        at[0] + dist * cp * yaw.sin(),
        at[1] + dist * pitch.sin(),
        at[2] + dist * cp * yaw.cos(),
    ]
}

/// The packed uniform block: the mvp, the box and grid, the fade, the accents.
fn pack(mvp: &Mat, accents: &[[f32; 3]; 3], fade: f32) -> [u8; UNIFORM_SIZE] {
    let mut b = [0u8; UNIFORM_SIZE];
    let mut at = 0usize;
    for v in mvp {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        at += 4;
    }
    for v in [
        BOX_A,
        BOX_D,
        BOX_H,
        spectrum::BINS as f32,
        ROWS as f32,
        PITCH as f32,
        fade,
    ] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        at += 4;
    }
    // 12 bytes of pad, then the three accents as vec4s at offset 112.
    at = 112;
    for c in accents {
        for v in [c[0], c[1], c[2], 1.0f32] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            at += 4;
        }
    }
    b
}

struct Spectr3 {
    cam: Cam,
    bg: wgpu::RenderPipeline,
    surf: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    history: wgpu::Texture,
    indices: wgpu::Buffer,
    index_count: u32,
    /// The history, oldest column first, as shaped levels in bytes.
    columns: Vec<u8>,
    /// The kick impulse, decayed each frame; and the bass the frame before.
    kick: f32,
    last_low: f32,
    loaded: Option<f64>,
    last_time: f64,
}

pub fn flyover(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    make(device, format, Cam::Flyover)
}

pub fn cliff(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    make(device, format, Cam::Cliff)
}

pub fn topdown(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    make(device, format, Cam::Topdown)
}

pub fn orbit(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    make(device, format, Cam::Orbit)
}

pub fn pushin(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    make(device, format, Cam::Pushin)
}

pub fn canyon(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    make(device, format, Cam::Canyon)
}

fn make(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    cam: Cam,
) -> anyhow::Result<Box<dyn Native>> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(cam.name()),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(cam.name()),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(cam.name()),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = |vs: &str, fs: &str| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(cam.name()),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vs),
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
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let bg = pipeline("bg_vs", "bg_fs");
    let surf = pipeline("surf_vs", "surf_fs");
    if let Some(e) = crate::caught::check(&format!("native/{}", cam.name()), scope) {
        anyhow::bail!("{}: {e}", cam.name());
    }
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(cam.name()),
        size: UNIFORM_SIZE as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let history = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(cam.name()),
        size: wgpu::Extent3d {
            width: spectrum::BINS as u32,
            height: ROWS as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let history_view = history.create_view(&Default::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(cam.name()),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(cam.name()),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&history_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    // The grid's triangles, far (oldest) to near (newest), painter's order.
    let mut indices = Vec::with_capacity((PITCH - 1) * (ROWS - 1) * 6);
    for r in 0..(ROWS - 1) {
        for c in 0..(PITCH - 1) {
            let i = (r * PITCH + c) as u32;
            let d = i + PITCH as u32;
            indices.extend_from_slice(&[i, d, i + 1, i + 1, d, d + 1]);
        }
    }
    let index_count = indices.len() as u32;
    let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(cam.name()),
        size: (indices.len() * size_of::<u32>()) as u64,
        usage: wgpu::BufferUsages::INDEX,
        mapped_at_creation: true,
    });
    index_buffer
        .slice(..)
        .get_mapped_range_mut()
        .expect("the index buffer is mapped at creation")
        .copy_from_slice(bytemuck::cast_slice(&indices));
    index_buffer.unmap();
    Ok(Box::new(Spectr3 {
        cam,
        bg,
        surf,
        uniform,
        bind,
        history,
        indices: index_buffer,
        index_count,
        columns: vec![0u8; ROWS * spectrum::BINS],
        kick: 0.0,
        last_low: 0.0,
        loaded: None,
        last_time: 0.0,
    }))
}

impl Spectr3 {
    /// The shaped height of the surface at a pitch and time in box space.
    fn height_at(&self, x: f32, z: f32) -> f32 {
        let pitch = ((x / BOX_A + 1.0) * 0.5).clamp(0.0, 1.0);
        let tu = ((z / BOX_D) + 1.0) * 0.5;
        let bin = (pitch * (spectrum::BINS - 1) as f32).round() as usize;
        let row = ((tu * ROWS as f32) - 0.5)
            .round()
            .clamp(0.0, (ROWS - 1) as f32) as usize;
        f32::from(self.columns[row * spectrum::BINS + bin]) / 255.0
    }

    /// The eye, aim and up of this camera at `since` seconds, moved by the
    /// music: a nudge on the kick, a drift with the mids. Every camera keeps
    /// the eye outside the surface (it never dips into it), so the whole box
    /// stays framed as the history scrolls.
    fn camera(&self, since: f32, mid: f32, kick: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let up = [0.0, 1.0, 0.0];
        let aim = [0.0, BOX_H * 0.35, 0.0];
        match self.cam {
            // A low fly-over along the time axis: a shallow sweep that sways
            // above the surface, following it from the old to the new edge.
            Cam::Flyover => {
                let yaw = -0.9 + 0.35 * (since * 0.31).sin() - 0.25 * mid;
                let pitch = 0.22 + 0.06 * mid;
                let dist = 2.3 - 0.12 * kick;
                (orbit_eye(aim, yaw, pitch, dist), aim, up)
            }
            // Side-on: the surface seen edge-on along the pitch axis, its
            // height over time standing up as a cliff.
            Cam::Cliff => {
                let yaw = -std::f32::consts::FRAC_PI_2 - 0.06 * mid;
                let pitch = 0.2 + 0.04 * kick;
                (orbit_eye(aim, yaw, pitch, 2.5), aim, up)
            }
            // Straight down: the classic spectrogram, pitch across, time away.
            Cam::Topdown => {
                let dist = 2.1 + 0.1 * mid;
                ([0.0, dist, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, -1.0])
            }
            // A slow orbit, its angle drifted by the mids.
            Cam::Orbit => {
                let yaw = since * 0.25 + 0.35 * mid;
                let pitch = 0.45 + 0.06 * mid;
                let dist = 2.0 - 0.12 * kick;
                (orbit_eye(aim, yaw, pitch, dist), aim, up)
            }
            // A slow push-in from far, a nudge nearer on each kick.
            Cam::Pushin => {
                let prog = (since / 18.0).clamp(0.0, 1.0);
                let dist = 3.4 - 1.8 * prog - 0.10 * kick;
                (orbit_eye(aim, -0.5, 0.5, dist), aim, up)
            }
            // A first-person ride down the bass canyon: from the far end,
            // low, aimed at the bass ridge, the history rushing toward it.
            Cam::Canyon => {
                let x = -0.5;
                let h = self.height_at(x, 0.0).max(0.02);
                let at = [x, h * BOX_H, 0.0];
                let pitch = 0.12 + 0.05 * mid;
                let dist = 1.7 - 0.15 * kick;
                (orbit_eye(at, std::f32::consts::PI, pitch, dist), at, up)
            }
        }
    }
}

impl Native for Spectr3 {
    fn frame(&mut self, f: &mut Frame<'_>) {
        let mut dt = (f.info.time - self.last_time) as f32;
        self.last_time = f.info.time;
        if !(dt > 0.0 && dt < 1.0) {
            dt = 0.0;
        }
        let since = (f.info.time - *self.loaded.get_or_insert(f.info.time)) as f32;
        let fade = (since / BLEND).clamp(0.0, 1.0);

        let low = f.levels[0].clamp(0.0, 1.0);
        let mid = f.levels[1].clamp(0.0, 1.0);
        self.kick *= (-dt * 5.0).exp();
        if low > 0.85 && self.last_low <= 0.85 {
            self.kick = 1.0;
        }
        self.last_low = low;

        // Roll the history: drop the oldest column, append the new spectrum at
        // the near edge, shaped as spectr3 shapes its height.
        self.columns
            .copy_within(spectrum::BINS..(ROWS * spectrum::BINS), 0);
        let start = (ROWS - 1) * spectrum::BINS;
        for (i, &v) in f.spectrum.iter().enumerate() {
            self.columns[start + i] = (v.clamp(0.0, 1.0).powf(SHAPE) * 255.0) as u8;
        }
        f.queue.write_texture(
            self.history.as_image_copy(),
            &self.columns,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(spectrum::BINS as u32),
                rows_per_image: Some(ROWS as u32),
            },
            wgpu::Extent3d {
                width: spectrum::BINS as u32,
                height: ROWS as u32,
                depth_or_array_layers: 1,
            },
        );

        let (eye, at, up) = self.camera(since, mid, self.kick);
        let view = look_at(eye, at, up);
        let mvp = mul(
            &perspective(FOV, f.info.width as f32 / f.info.height as f32, 0.1, 60.0),
            &view,
        );
        f.queue
            .write_buffer(&self.uniform, 0, &pack(&mvp, &f.accents, fade));

        let mut pass = f.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(self.cam.name()),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: f.target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_pipeline(&self.bg);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.surf);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
}
