use std::sync::Mutex;

const RING: usize = 3;

#[derive(Default)]
struct Ring {
    current: Option<usize>,
    next: usize,
    textures: Vec<wgpu::Texture>,
}

#[derive(Default)]
pub struct LayerSlot {
    ring: Mutex<Ring>,
}

impl LayerSlot {
    pub fn new() -> std::sync::Arc<Self> {
        Default::default()
    }

    pub fn publish(&self, device: &wgpu::Device, queue: &wgpu::Queue, size: wgpu::Extent3d, format: wgpu::TextureFormat, encode: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::Texture)) -> anyhow::Result<()> {
        let target = {
            let mut ring = self.ring.lock().unwrap();
            if ring.textures.first().is_none_or(|t| t.size() != size || t.format() != format) {
                ring.textures = (0..RING).map(|_| layer_texture(device, size, format)).collect();
                ring.current = None;
            }
            let i = ring.next;
            ring.next = (i + 1) % RING;
            (i, ring.textures[i].clone())
        };
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("layer") });
        encode(&mut enc, &target.1);
        let index = queue.submit([enc.finish()]);
        device.poll(wgpu::PollType::Wait { submission_index: index, timeout: Some(std::time::Duration::from_secs(1)) })?;
        let mut ring = self.ring.lock().unwrap();
        if ring.textures.get(target.0).is_some_and(|t| *t == target.1) {
            ring.current = Some(target.0);
        }
        Ok(())
    }

    pub fn clear(&self) {
        self.ring.lock().unwrap().current = None;
    }

    pub(crate) fn current(&self) -> Option<wgpu::Texture> {
        let ring = self.ring.lock().unwrap();
        ring.current.map(|i| ring.textures[i].clone())
    }
}

fn layer_texture(device: &wgpu::Device, size: wgpu::Extent3d, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("layer"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
