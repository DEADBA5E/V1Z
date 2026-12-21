use crate::{FrameInfo, Gpu, Scene};

pub struct Placeholder {
    state: Option<(wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup)>,
    pub level: f32,
}

impl Placeholder {
    pub fn new() -> Self {
        Self { state: None, level: 0.0 }
    }
}

impl Default for Placeholder {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene for Placeholder {
    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        let (pipeline, uniform, bind) = self.state.get_or_insert_with(|| {
            let d = &gpu.device;
            let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("placeholder"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                }],
            });
            let uniform = d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("placeholder"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
            });
            let pipeline = crate::fullscreen_pipeline(d, &layout, include_str!("placeholder.wgsl"), "fs", info.format, None);
            (pipeline, uniform, bind)
        });
        let u = [info.time as f32, info.width as f32, info.height as f32, self.level];
        gpu.queue.write_buffer(uniform, 0, bytemuck::cast_slice(&u));
        crate::pass::draw(enc, target, wgpu::LoadOp::Clear(wgpu::Color::BLACK), pipeline, bind, None);
    }
}
