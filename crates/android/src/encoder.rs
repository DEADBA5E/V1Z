use droid::streamcfg::{Config, whole_keyframe};
use ndk::media::media_codec::{DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection};
use ndk::media::media_format::MediaFormat;
use ndk::native_window::NativeWindow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const COLOR_FORMAT_SURFACE: i32 = 0x7F00_0789;
const BITRATE_MODE_CBR: i32 = 2;
const FLAG_KEY_FRAME: u32 = 1;
const FLAG_CODEC_CONFIG: u32 = 2;

struct Codec(MediaCodec);
// ! AMediaCodec is safe to drain on one thread while another feeds its input surface.
unsafe impl Send for Codec {}
unsafe impl Sync for Codec {}

pub struct Encoder {
    name: String,
    codec: Arc<Codec>,
    stop: Arc<AtomicBool>,
    _window: NativeWindow,
    surface: Option<wgpu::Surface<'static>>,
    format: wgpu::TextureFormat,
    drawing: Option<wgpu::SurfaceTexture>,
}

impl Encoder {
    pub fn start(
        kind: whep::Codec,
        cfg: &Config,
        feed: whep::Feed,
        gpu: &render::Gpu,
        instance: &wgpu::Instance,
    ) -> anyhow::Result<Self> {
        let mime = match kind {
            whep::Codec::H264 => "video/avc",
            whep::Codec::Vp8 => "video/x-vnd.on2.vp8",
        };
        let codec = MediaCodec::from_encoder_type(mime)
            .ok_or_else(|| anyhow::anyhow!("no {kind:?} encoder"))?;
        let mut format = MediaFormat::new();
        format.set_str("mime", mime);
        let name = codec.name().unwrap_or_default();
        let size = cfg.size_on(&name);
        format.set_i32("width", size.0 as i32);
        format.set_i32("height", size.1 as i32);
        format.set_i32("color-format", COLOR_FORMAT_SURFACE);
        format.set_i32("bitrate", cfg.mbps as i32 * 1_000_000);
        format.set_i32("bitrate-mode", BITRATE_MODE_CBR);
        format.set_i32("frame-rate", cfg.fps as i32);
        format.set_i32("i-frame-interval", cfg.keyframe as i32);
        if kind == whep::Codec::H264 {
            format.set_i32("max-bframes", 0);
            format.set_i32("profile", cfg.profile.media_codec());
        }
        codec
            .configure(&format, None, MediaCodecDirection::Encoder)
            .map_err(|e| anyhow::anyhow!("configure: {e}"))?;
        let window = codec
            .create_input_surface()
            .map_err(|e| anyhow::anyhow!("input surface: {e}"))?;
        codec.start().map_err(|e| anyhow::anyhow!("start: {e}"))?;

        let surface = crate::surface_on(instance, &window)?;
        let caps = surface.get_capabilities(&gpu.adapter);
        anyhow::ensure!(
            !caps.formats.is_empty(),
            "the encoder's surface can't present any format"
        );
        let texture_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() == *f)
            .unwrap_or(caps.formats[0]);
        surface.configure(
            &gpu.device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: texture_format,
                width: size.0,
                height: size.1,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: caps.alpha_modes[0],
                view_formats: vec![],
                color_space: Default::default(),
            },
        );

        let frame = Duration::from_micros(1_000_000 / u64::from(cfg.fps.max(1)));
        let codec = Arc::new(Codec(codec));
        let stop = Arc::new(AtomicBool::new(false));
        let (drain, stopped) = (codec.clone(), stop.clone());
        std::thread::Builder::new()
            .name("encoder".into())
            .spawn(move || {
                let mut parameters = vec![];
                while !stopped.load(Ordering::Relaxed) {
                    match drain.0.dequeue_output_buffer(Duration::from_millis(20)) {
                        Ok(DequeuedOutputBufferInfoResult::Buffer(out)) => {
                            let (info, flags) = (*out.info(), out.info().flags());
                            let (from, len) = (info.offset().max(0) as usize, info.size().max(0) as usize);
                            let data = out.buffer().get(from..from + len).unwrap_or_default();
                            let keyframe = flags & FLAG_KEY_FRAME != 0;
                            if flags & FLAG_CODEC_CONFIG != 0 {
                                parameters = data.to_vec();
                            } else if !data.is_empty() {
                                let data = if keyframe && kind == whep::Codec::H264 {
                                    whole_keyframe(&parameters, data)
                                } else {
                                    data.to_vec()
                                };
                                feed.push(whep::Unit { codec: kind, data, keyframe, duration: frame });
                            }
                            let _ = drain.0.release_output_buffer(out, false);
                        }
                        Ok(_) => {}
                        Err(_) => std::thread::sleep(Duration::from_millis(20)),
                    }
                }
                let _ = drain.0.stop();
            })?;
        Ok(Self {
            name: format!("{name}, drawn at {}x{}", size.0, size.1),
            codec,
            stop,
            _window: window,
            surface: Some(surface),
            format: texture_format,
            drawing: None,
        })
    }
}

impl show::stream::Encoder for Encoder {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn keyframe(&self) {
        let mut params = MediaFormat::new();
        params.set_i32("request-sync", 0);
        let _ = self.codec.0.set_parameters(params);
    }

    fn target(&mut self) -> Option<(wgpu::TextureView, wgpu::TextureFormat)> {
        let (wgpu::CurrentSurfaceTexture::Success(tex)
        | wgpu::CurrentSurfaceTexture::Suboptimal(tex)) =
            self.surface.as_ref()?.get_current_texture()
        else {
            return None;
        };
        let view = tex.texture.create_view(&Default::default());
        self.drawing = Some(tex);
        Some((view, self.format))
    }

    fn submitted(&mut self, queue: &wgpu::Queue) {
        if let Some(tex) = self.drawing.take() {
            queue.present(tex);
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.drawing = None;
        self.surface = None;
        self.stop.store(true, Ordering::Relaxed);
    }
}
