//! sandplate — sand on a driven Chladni plate, as a scene. The physics is the
//! kit's (`cymatics::plate`, the port of V1Z's SandPlate sketch): a
//! square of aluminium 320 mm across, free at its edges, driven at its centre.
//! The bass drives the section's note and the highs the fifth above it; the
//! grains hop wherever the plate shakes harder than 1 g and gather on the
//! lines where it is still. A kick after a long quiet moves to the next note
//! of the chord and throws fresh sand; every 32 beats the note moves on and
//! the sand walks to the new figure.
//!
//! The sand steps on the CPU at 60 Hz and is drawn as one instanced quad a
//! grain, over a dark plate that dissolves in from the scene before it. The
//! square plate is stretched over the whole frame, so the figure fills the
//! picture; the grains stay round.

use crate::cymatics::plate::{self, FieldBuf, Grains, MODEL, Plate};

use crate::{BLEND, Frame, Native};

const GRID: usize = 128;
const RATE: f32 = 60.0;
const GRAINS: usize = 90000;
/// How many lots the sand is stepped in, one thread each.
const CREWS: usize = 4;
/// The longest a frame spends stepping the sand before it lets steps go.
const STEP_BUDGET: std::time::Duration = std::time::Duration::from_millis(5);
/// The note's peak acceleration at full drive, and the fifth's, in g.
const MAX_G: f32 = 40.0;
const CHORD_G: f32 = 12.0;
const ROOT: f64 = 440.0;
/// The chord, in semitones above the root: one note per section.
const DEGREES: [f64; 6] = [0.0, 7.0, 12.0, 15.0, 19.0, 5.0];
const KEPT: usize = 16;
/// MilkDrop's levels sit near 1 on a steady track; the sketch's bands run to 1.
const LEVEL: f32 = 0.5;
const HIT: f32 = 0.625;
const REARM: f32 = 0.525;
const HIT_GAP_SECONDS: f32 = 0.2;
const DROP_SECONDS: f32 = 6.0;
const STRIKE_SECONDS: f32 = 0.05;
/// Beats a note is held before the chord moves on.
const HOLD_BEATS: f32 = 32.0;
const SAND: [f32; 3] = [0.886, 0.855, 0.792];
/// How far the sand leans toward the palette's first accent.
const TINT: f32 = 0.3;

const SHADER: &str = r#"
struct U {
    res: vec2<f32>,
    dot: f32,
    fade: f32,
    sand: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;


@vertex
fn plate_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn plate_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    _ = p;
    let c = vec3<f32>(0.012, 0.014, 0.018);
    return vec4<f32>(c * u.fade, u.fade);
}

@vertex
fn grain_vs(@builtin(vertex_index) i: u32, @location(0) at: vec2<f32>) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u)) - vec2<f32>(0.5);
    let px = at * u.res + corner * u.dot;
    return vec4<f32>(px.x / u.res.x * 2.0 - 1.0, 1.0 - px.y / u.res.y * 2.0, 0.0, 1.0);
}

@fragment
fn grain_fs() -> @location(0) vec4<f32> {
    let a = u.sand.a * u.fade;
    return vec4<f32>(u.sand.rgb * a, a);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    dot: f32,
    fade: f32,
    sand: [f32; 4],
}

/// A note's field, levelled so its strongest point moves at 1 g.
struct Note {
    key: i32,
    field: FieldBuf,
}

/// The sand and what shakes it: everything but the drawing.
struct Sand {
    plate: Plate,
    stiffness: f64,
    /// The sand, in `CREWS` lots stepped side by side: each lot has its own
    /// dice, so the lots are independent.
    grains: Vec<Grains>,
    notes: Vec<Note>,
    live: FieldBuf,
    section: usize,
    armed: bool,
    since_kick: f32,
    since_strike: f32,
    held_from: f32,
    owed: f32,
}

impl Sand {
    fn new(seed: u32) -> Self {
        let material = plate::material("aluminium");
        let plate = Plate::new("square", "free", material.nu);
        let grains = (0..CREWS)
            .map(|i| {
                let mut lot = plate::grains(GRAINS / CREWS, seed.wrapping_add(i as u32 * 7919));
                plate::scatter(&mut lot, &plate);
                lot
            })
            .collect();
        Self {
            plate,
            stiffness: plate::stiffness(material, 0.32, 0.001),
            grains,
            notes: Vec::new(),
            live: FieldBuf::new(GRID),
            section: 0,
            armed: true,
            since_kick: f32::INFINITY,
            since_strike: f32::INFINITY,
            held_from: f32::NAN,
            owed: 0.0,
        }
    }

    fn note(&mut self, f: f64) -> usize {
        let key = (96.0 * (f / ROOT).log2()).round() as i32;
        if let Some(i) = self.notes.iter().position(|n| n.key == key) {
            return i;
        }
        if self.notes.len() >= KEPT {
            self.notes.remove(0);
        }
        let f = ROOT * 2f64.powf(f64::from(key) / 96.0);
        let mut field = FieldBuf::new(GRID);
        let peak = self
            .plate
            .field(f, self.stiffness, MODEL.q, 0.5, 0.5, 1.0, &mut field);
        let level = if peak > 0.0 { 1.0 / peak } else { 0.0 };
        for v in field.re.iter_mut().chain(field.im.iter_mut()) {
            *v *= level;
        }
        field.hop = MODEL.hop * plate::reach(f, self.stiffness);
        self.notes.push(Note { key, field });
        self.notes.len() - 1
    }

    fn hop(&mut self, f: f64, peak: f32) {
        if peak <= 1.0 {
            return;
        }
        let i = self.note(f);
        let note = &self.notes[i].field;
        for (out, v) in self.live.re.iter_mut().zip(&note.re) {
            *out = v * peak;
        }
        for (out, v) in self.live.im.iter_mut().zip(&note.im) {
            *out = v * peak;
        }
        let (live, hop) = (&self.live, note.hop);
        let step = |lot| {
            plate::step(lot, live, false, hop, MODEL.gref, MODEL.floor);
        };
        if cfg!(target_arch = "wasm32") {
            self.grains.iter_mut().for_each(step);
            return;
        }
        std::thread::scope(|crew| {
            for lot in &mut self.grains {
                crew.spawn(move || step(lot));
            }
        });
    }

    /// One 1/60 s step with the bands at `[low, mid, high]`, each 0..1.
    fn step(&mut self, bands: [f32; 3]) {
        let dt = 1.0 / RATE;
        let [low, mid, high] = bands;
        let full = (low + mid + high) / 3.0;
        self.since_kick += dt;
        self.since_strike += dt;
        if low < REARM {
            self.armed = true;
        }
        if self.armed && low >= HIT && self.since_kick >= HIT_GAP_SECONDS {
            self.armed = false;
            if self.since_kick.is_finite() && self.since_kick >= DROP_SECONDS {
                self.section = (self.section + 1) % DEGREES.len();
                for lot in &mut self.grains {
                    plate::scatter(lot, &self.plate);
                }
                self.since_strike = 0.0;
            }
            self.since_kick = 0.0;
        }
        let f = ROOT * 2f64.powf(DEGREES[self.section] / 12.0);
        self.hop(f, MAX_G * low.max(0.6 * full).powi(2));
        self.hop(f * 1.5, CHORD_G * high * high);
    }

    /// Advance by `dt` seconds of the show at `beat`.
    fn advance(&mut self, dt: f32, beat: f32, levels: [f32; 3]) {
        if !(beat - self.held_from).abs().lt(&HOLD_BEATS) {
            // the first frame, a seek, or the hold is up: the chord moves on
            if self.held_from.is_finite() {
                self.section = (self.section + 1) % DEGREES.len();
            }
            self.held_from = beat;
        }
        let bands = levels.map(|l| (l * LEVEL).clamp(0.0, 1.0));
        self.owed += dt.clamp(0.0, 0.1) * RATE;
        // A frame's stepping has a budget. Steps owed beyond it are let go:
        // on a slow phone the sand runs a little slow, and the frame holds.
        // (Owing them instead feeds itself: a late frame owes more steps,
        // which make the next one later.)
        let began = web_time::Instant::now();
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.step(bands);
            if began.elapsed() >= STEP_BUDGET {
                self.owed = self.owed.min(1.0);
                break;
            }
        }
    }

    fn struck(&self) -> bool {
        self.since_strike < STRIKE_SECONDS
    }
}

struct SandPlate {
    sand: Sand,
    plate: wgpu::RenderPipeline,
    grain: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    at: wgpu::Buffer,
    points: Vec<[f32; 2]>,
    /// The show's time at the first frame: the fade runs on the show's clock.
    loaded: Option<f64>,
    last_time: f64,
}

pub fn make(device: &wgpu::Device, format: wgpu::TextureFormat) -> anyhow::Result<Box<dyn Native>> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sandplate"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("sandplate"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sandplate"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x2];
    let grains = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<[f32; 2]>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &attributes,
    })];
    let pipeline = |vs: &str, fs: &str, buffers, topology| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sandplate"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology,
                ..Default::default()
            },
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
    let plate = pipeline(
        "plate_vs",
        "plate_fs",
        &[],
        wgpu::PrimitiveTopology::TriangleList,
    );
    let grain = pipeline(
        "grain_vs",
        "grain_fs",
        &grains,
        wgpu::PrimitiveTopology::TriangleStrip,
    );
    if let Some(e) = crate::caught::check("native/sandplate", scope) {
        anyhow::bail!("sandplate: {e}");
    }
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sandplate"),
        size: size_of::<Uniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sandplate"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let at = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sandplate grains"),
        size: (GRAINS * size_of::<[f32; 2]>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    Ok(Box::new(SandPlate {
        sand: Sand::new(0x9e37_79b9),
        plate,
        grain,
        uniform,
        bind,
        at,
        points: vec![[0.0; 2]; GRAINS],
        loaded: None,
        last_time: 0.0,
    }))
}

impl Native for SandPlate {
    fn frame(&mut self, f: &mut Frame<'_>) {
        let mut dt = (f.info.time - self.last_time) as f32;
        self.last_time = f.info.time;
        if !(dt > 0.0 && dt < 1.0) {
            dt = 0.0;
        }
        self.sand.advance(dt, f.beat, f.levels);

        let (w, h) = (f.info.width as f32, f.info.height as f32);
        let since = f.info.time - *self.loaded.get_or_insert(f.info.time);
        let fade = (since as f32 / BLEND).clamp(0.0, 1.0);
        let lean = |i: usize| SAND[i] + (f.accents[0][i] - SAND[i]) * TINT;
        let sand = if self.sand.struck() {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [lean(0), lean(1), lean(2), 0.9]
        };
        let uniform = Uniform {
            res: [w, h],
            dot: 0.55 * (w.min(h) / 1080.0).max(1.0),
            fade,
            sand,
        };
        f.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let lots = self.sand.grains.iter();
        let all = lots.flat_map(|lot| lot.x.iter().zip(&lot.y));
        for (p, (x, y)) in self.points.iter_mut().zip(all) {
            *p = [*x, *y];
        }
        f.queue
            .write_buffer(&self.at, 0, bytemuck::cast_slice(&self.points));

        let mut pass = f.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sandplate"),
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
        pass.set_pipeline(&self.plate);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.grain);
        pass.set_vertex_buffer(0, self.at.slice(..));
        pass.draw(0..4, 0..GRAINS as u32);
    }
}
