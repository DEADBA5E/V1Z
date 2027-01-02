//! The stripe patterns a camera reads the room with: white, black, then each
//! bit of a Gray code across and down the picture, every one followed by its
//! opposite. They take the projector's own screen while a scan runs.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

const SETTLED: u32 = 4;
const PATIENCE: Duration = Duration::from_secs(3);

struct Shown {
    pattern: Option<u32>,
    frames: u32,
}

static SHOWN: (Mutex<Shown>, Condvar) = (Mutex::new(Shown { pattern: None, frames: 0 }), Condvar::new());

/// Put a pattern on the screen and wait until it is surely there. Answers
/// false when no screen is showing the picture.
pub fn show(pattern: u32) -> bool {
    let (shown, drawn) = &SHOWN;
    let mut now = shown.lock().unwrap();
    *now = Shown { pattern: Some(pattern), frames: 0 };
    !drawn.wait_timeout_while(now, PATIENCE, |s| s.frames < SETTLED).unwrap().1.timed_out()
}

pub fn end() {
    SHOWN.0.lock().unwrap().pattern = None;
}

pub(crate) struct Patterns {
    module: wgpu::ShaderModule,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    globals: wgpu::Buffer,
}

impl Patterns {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            module: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("scan"),
                source: wgpu::ShaderSource::Wgsl(include_str!("scan.wgsl").into()),
            }),
            pipeline: None,
            globals: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("scan"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// Draws the pattern a scan wants; false when none is wanted.
    pub fn draw(&mut self, gpu: &render::Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, format: wgpu::TextureFormat, (w, h): (u32, u32)) -> bool {
        let Some(pattern) = SHOWN.0.lock().unwrap().pattern else { return false };
        if self.pipeline.as_ref().is_none_or(|(f, _)| *f != format) {
            self.pipeline = Some((format, pipeline(&gpu.device, &self.module, format)));
        }
        let Some((_, pipeline)) = &self.pipeline else { return false };
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&[pattern, w, h, 0]));
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scan"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() }],
        });
        let mut pass = crate::paint::pass(enc, target, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        let (shown, drawn) = &SHOWN;
        let mut now = shown.lock().unwrap();
        if now.pattern == Some(pattern) {
            now.frames += 1;
            drawn.notify_all();
        }
        true
    }
}

fn pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scan"),
        layout: None,
        vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
