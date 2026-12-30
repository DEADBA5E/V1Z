//! The drop-in scene: one `.wgsl` fragment shader, compiled under the shared
//! prologue (the fullscreen triangle and the one uniform block in
//! `scene::PROLOGUE`) and drawn as one full-frame pass. A shader that fails to
//! compile is an `Err` (it is compiled inside a wgpu validation scope), never
//! a crash.

use crate::{Frame, Native};

/// The drop-in scene on air and what its last frame was drawn with, for a
/// viewer that draws the scene itself (a browser with WebGPU, at its own
/// size): the same shader and the same numbers make the same picture.
pub struct OnAir {
    pub name: String,
    /// The whole module, prologue and scene.
    pub wgsl: std::sync::Arc<str>,
    pub uniform: scene::SceneUniform,
    /// When that frame was drawn: an old one means the scene is off air.
    pub at: web_time::Instant,
}

static ON_AIR: std::sync::Mutex<Option<OnAir>> = std::sync::Mutex::new(None);

/// The drop-in scene drawn within the last half second, if one was.
pub fn on_air<T>(read: impl FnOnce(&OnAir) -> T) -> Option<T> {
    let on = ON_AIR.lock().unwrap();
    on.as_ref()
        .filter(|o| o.at.elapsed() < std::time::Duration::from_millis(500))
        .map(read)
}

/// The compiled scene: its pipeline and the uniform block it reads.
pub struct Wgsl {
    name: String,
    module: std::sync::Arc<str>,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// The zoom's depth in e-folds, and the period the scene keeps it inside.
    zoom: f64,
    period: Option<f64>,
    /// The depth is held where `pin` put it (the harness, checking the wrap).
    pinned: bool,
    /// The show's time at the first frame: the fade runs on the show's clock.
    loaded: Option<f64>,
    last_time: f64,
}

impl Wgsl {
    /// The depth of one repeat of the zoom, if the scene names one.
    pub fn period(&self) -> Option<f64> {
        self.period
    }

    /// Hold the zoom at this depth (the harness, checking the wrap).
    pub fn pin(&mut self, depth: f64) {
        self.zoom = depth;
        self.pinned = true;
    }

    /// Compile a scene from its fragment source. Fails (returns `Err`) instead
    /// of panicking when the WGSL is bad.
    pub fn compile(
        device: &wgpu::Device,
        name: &str,
        source: &str,
        format: wgpu::TextureFormat,
    ) -> anyhow::Result<Self> {
        let wgsl = scene::wgsl(source);
        let kept: std::sync::Arc<str> = wgsl.as_str().into();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(name),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        // wgpu reports shader and pipeline errors through an uncaptured handler
        // that panics by default; a validation scope captures them instead.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(name),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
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
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let scope_error = crate::caught::check(name, scope);
        if let Some(e) = scope_error {
            // say what: the shader's own messages. They count lines from the
            // top of the prologue, so say where the scene's file starts.
            let said: Vec<String> = pollster::block_on(module.get_compilation_info())
                .messages
                .iter()
                .map(|m| m.message.trim().to_owned())
                .collect();
            if said.is_empty() {
                anyhow::bail!("{name}: {e}");
            }
            anyhow::bail!(
                "{name}: {} (the scene's own first line is wgsl line {})",
                said.join("; "),
                scene::PROLOGUE.lines().count() + 1
            );
        }
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(name),
            size: scene::SIZE as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Ok(Self {
            name: name.to_owned(),
            module: kept,
            pipeline,
            uniform,
            bind,
            zoom: 0.0,
            period: scene::period(source),
            pinned: false,
            loaded: None,
            last_time: 0.0,
        })
    }
}

impl Native for Wgsl {
    /// Draw one frame into the target. The pass loads (never clears) and blends
    /// by the crossfade, so a load dissolves from the frame
    /// already in the target — the same cheap blend the presets get.
    fn frame(&mut self, f: &mut Frame<'_>) {
        let Frame {
            queue,
            enc,
            target,
            info,
            beat,
            levels,
            accents,
            ..
        } = f;
        let (beat, levels, accents) = (*beat, *levels, *accents);
        let mut dt = (info.time - self.last_time) as f32;
        self.last_time = info.time;
        if !(dt > 0.0 && dt < 1.0) {
            dt = 0.0;
        }
        if !self.pinned {
            self.zoom = scene::advance(self.zoom, levels[0], dt, self.period);
        }
        let since = info.time - *self.loaded.get_or_insert(info.time);
        let fade_in = (since as f32 / crate::BLEND).clamp(0.0, 1.0);
        let uniform = scene::SceneUniform::new(
            info.time as f32,
            beat,
            levels,
            [info.width as f32, info.height as f32],
            accents,
            self.zoom as f32,
            fade_in,
        );
        queue.write_buffer(&self.uniform, 0, &uniform.to_bytes());
        if !self.pinned {
            *ON_AIR.lock().unwrap() = Some(OnAir {
                name: self.name.clone(),
                wgsl: self.module.clone(),
                uniform,
                at: web_time::Instant::now(),
            });
        }
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(&self.name),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}
