use anyhow::Context;
use droid::streamcfg::Config;
use objc2_io_surface::IOSurfaceRef;
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wgpu::hal::api::Metal;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// The H.264 encoder Swift runs with VideoToolbox.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Encoders {
    start: extern "C" fn(width: u32, height: u32, fps: u32, mbps: u32, keyframe: u32, profile: u32) -> *mut c_void,
    /// The `IOSurface` to draw the next frame on, or null when all are in use.
    next: extern "C" fn(*mut c_void) -> *mut c_void,
    /// That surface is drawn: encode it.
    encode: extern "C" fn(*mut c_void, surface: *mut c_void, keyframe: bool),
    stop: extern "C" fn(*mut c_void),
}

/// Where the encoded frames go.
static OUT: Mutex<Option<(whep::Feed, Duration)>> = Mutex::new(None);

struct Session {
    raw: *mut c_void,
    calls: Encoders,
    keyframe: AtomicBool,
}
// ! Swift's encoder takes calls from any thread.
unsafe impl Send for Session {}
unsafe impl Sync for Session {}

impl Drop for Session {
    fn drop(&mut self) {
        (self.calls.stop)(self.raw);
    }
}

struct Encoder {
    session: Arc<Session>,
    device: wgpu::Device,
    size: (u32, u32),
    drawing: Option<usize>,
}

pub fn start(calls: Encoders, kind: whep::Codec, cfg: &Config, feed: whep::Feed, gpu: &render::Gpu) -> anyhow::Result<Box<dyn show::stream::Encoder>> {
    anyhow::ensure!(kind == whep::Codec::H264, "no {kind:?} encoder on iOS");
    let size = cfg.size();
    let fps = cfg.fps.max(1);
    *OUT.lock().unwrap() = Some((feed, Duration::from_micros(1_000_000 / u64::from(fps))));
    let raw = (calls.start)(size.0, size.1, fps, cfg.mbps, cfg.keyframe, cfg.profile.level_id() >> 16);
    anyhow::ensure!(!raw.is_null(), "VideoToolbox has no encoder for {}x{}", size.0, size.1);
    let session = Arc::new(Session { raw, calls, keyframe: AtomicBool::new(true) });
    Ok(Box::new(Encoder { session, device: gpu.device.clone(), size, drawing: None }))
}

impl Encoder {
    fn texture(&self, surface: NonNull<IOSurfaceRef>) -> anyhow::Result<wgpu::Texture> {
        let (width, height) = self.size;
        let desc = MTLTextureDescriptor::new();
        // ! The surface was made this size, in BGRA, and Swift keeps it until it is encoded.
        let hal = unsafe {
            desc.setWidth(width as _);
            desc.setHeight(height as _);
            desc.setTextureType(MTLTextureType::Type2D);
            desc.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            desc.setUsage(MTLTextureUsage::RenderTarget);
            desc.setStorageMode(MTLStorageMode::Shared);
            let device = self.device.as_hal::<Metal>().context("not a Metal device")?;
            let raw = device.raw_device().newTextureWithDescriptor_iosurface_plane(&desc, surface.as_ref(), 0).context("IOSurface texture")?;
            <Metal as wgpu::hal::Api>::Device::texture_from_raw(raw, FORMAT, MTLTextureType::Type2D, 1, 1, wgpu::hal::CopyExtent { width, height, depth: 1 }, None)
        };
        let desc = wgpu::TextureDescriptor {
            label: Some("stream"),
            size: render::extent(width, height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        Ok(unsafe { self.device.create_texture_from_hal::<Metal>(hal, &desc, wgpu::TextureUses::UNINITIALIZED, true) })
    }
}

impl show::stream::Encoder for Encoder {
    fn name(&self) -> String {
        "VideoToolbox".into()
    }

    fn keyframe(&self) {
        self.session.keyframe.store(true, Ordering::Relaxed);
    }

    fn target(&mut self) -> Option<(wgpu::TextureView, wgpu::TextureFormat)> {
        let surface = NonNull::new((self.session.calls.next)(self.session.raw).cast::<IOSurfaceRef>())?;
        let texture = self.texture(surface).inspect_err(|e| eprintln!("deadsh0w: stream: {e:#}")).ok()?;
        self.drawing = Some(surface.as_ptr() as usize);
        Some((texture.create_view(&Default::default()), FORMAT))
    }

    fn submitted(&mut self, queue: &wgpu::Queue) {
        let Some(surface) = self.drawing.take() else { return };
        let session = self.session.clone();
        queue.on_submitted_work_done(move || {
            let keyframe = session.keyframe.swap(false, Ordering::Relaxed);
            (session.calls.encode)(session.raw, surface as *mut c_void, keyframe);
        });
    }
}

/// One encoded frame: an Annex-B access unit.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_encoded(data: *const u8, len: usize, keyframe: bool) {
    if data.is_null() {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(data, len) }.to_vec();
    if let Some((feed, duration)) = &*OUT.lock().unwrap() {
        feed.push(whep::Unit { codec: whep::Codec::H264, data, keyframe, duration: *duration });
    }
}
