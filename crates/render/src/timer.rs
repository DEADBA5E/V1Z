use crate::Gpu;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const SLOTS: u32 = 4;

struct Slot {
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    ready: Arc<AtomicBool>,
    pending: bool,
}

pub struct Timer {
    queries: wgpu::QuerySet,
    marker: wgpu::TextureView,
    slots: Vec<Slot>,
    next: u32,
    period_ns: f64,
    last_ms: f32,
}

impl Timer {
    pub fn new(gpu: &Gpu) -> Option<Self> {
        if !gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let d = &gpu.device;
        let buffer = |usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some("timestamps"), size: 16, usage, mapped_at_creation: false });
        let marker = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("timer-marker"),
            size: crate::extent(1, 1),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Some(Self {
            queries: d.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: SLOTS * 2 }),
            marker: marker.create_view(&Default::default()),
            slots: (0..SLOTS)
                .map(|_| Slot {
                    resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                    read: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                    ready: Arc::default(),
                    pending: false,
                })
                .collect(),
            next: 0,
            period_ns: gpu.queue.get_timestamp_period() as f64,
            last_ms: 0.0,
        })
    }

    pub fn queries(&self) -> &wgpu::QuerySet {
        &self.queries
    }

    pub fn begin(&mut self, enc: &mut wgpu::CommandEncoder) -> Option<u32> {
        let slot = self.next;
        if self.slots[slot as usize].pending {
            return None;
        }
        self.next = (self.next + 1) % SLOTS;
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("timer-begin"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.marker,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: Some(slot * 2),
                end_of_pass_write_index: None,
            }),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        Some(slot)
    }

    pub fn resolve(&self, enc: &mut wgpu::CommandEncoder, slot: u32) {
        let s = &self.slots[slot as usize];
        enc.resolve_query_set(&self.queries, slot * 2..slot * 2 + 2, &s.resolve, 0);
        enc.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, 16);
    }

    pub fn map(&mut self, slot: u32) {
        let s = &mut self.slots[slot as usize];
        s.pending = true;
        let ready = s.ready.clone();
        s.read.slice(..).map_async(wgpu::MapMode::Read, move |_| ready.store(true, Ordering::Release));
    }

    pub fn collect(&mut self) -> f32 {
        for s in self.slots.iter_mut().filter(|s| s.pending && s.ready.load(Ordering::Acquire)) {
            let v: [u64; 2] = {
                let data = s.read.slice(..).get_mapped_range().unwrap();
                bytemuck::pod_read_unaligned(&data[..16])
            };
            s.read.unmap();
            s.pending = false;
            s.ready.store(false, Ordering::Relaxed);
            if v[1] > v[0] {
                self.last_ms = ((v[1] - v[0]) as f64 * self.period_ns / 1e6) as f32;
            }
        }
        self.last_ms
    }
}
