//! The stream: the renderer's frames through Android's encoders into the WHEP
//! server viewers connect to. H.264 is the stream; VP8 is made beside it for a
//! browser that offers no H.264. An encoder only runs while someone watches it.

use ndk::media::media_codec::{DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection};
use ndk::media::media_format::MediaFormat;
use ndk::native_window::NativeWindow;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use droid::streamcfg::{Config, Prefer};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

/// How many are watching, for the drawer.
static WATCHING: AtomicUsize = AtomicUsize::new(0);
static CONFIG: Mutex<Option<(Config, Option<PathBuf>)>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Config) -> T, changes: bool) -> T {
    let mut held = CONFIG.lock().unwrap();
    let (cfg, file) = held.get_or_insert_with(|| (Config::default(), None));
    let out = f(cfg);
    if let (true, Some(file)) = (changes, file.as_ref()) {
        let _ = std::fs::write(file, cfg.format());
    }
    out
}

/// Read the settings kept in `file`, and keep changes there from now on.
pub fn restore(file: PathBuf) {
    let cfg = Config::parse(&std::fs::read_to_string(&file).unwrap_or_default());
    *CONFIG.lock().unwrap() = Some((cfg, Some(file)));
}

pub fn config() -> Config {
    with(|c| c.clone(), false)
}

pub fn set_on(on: bool) {
    with(|c| c.on = on, true);
}

/// Take a pick for one setting (`codec`, `size`, `fps`, `bitrate`,
/// `keyframe`, `profile`).
pub fn pick(key: &str, pick: &str) {
    with(|c| c.pick(key, pick), true);
}

/// Back to what a WHEP receiver set up for OBS expects (on or off is kept).
pub fn reset() {
    with(
        |c| {
            *c = Config {
                on: c.on,
                ..Config::default()
            }
        },
        true,
    );
}

pub fn watching() -> usize {
    WATCHING.load(Ordering::Relaxed)
}

pub const PORT: u16 = 1338;
/// MediaMTX's own port: a reader set up for MediaMTX looks here, and the
/// links handed out before the stream moved point here. Answered too.
const MEDIAMTX_PORT: u16 = 8889;
const COLOR_FORMAT_SURFACE: i32 = 0x7F00_0789;
const BITRATE_MODE_CBR: i32 = 2;
const FLAG_KEY_FRAME: u32 = 1;
const FLAG_CODEC_CONFIG: u32 = 2;

struct Codec(MediaCodec);
// ! AMediaCodec is safe to drain on one thread while another feeds its input surface.
unsafe impl Send for Codec {}
unsafe impl Sync for Codec {}

pub struct Encoder {
    codec: Arc<Codec>,
    stop: Arc<AtomicBool>,
    _window: NativeWindow,
    pub surface: Option<wgpu::Surface<'static>>,
    pub format: wgpu::TextureFormat,
    drawn: Option<Instant>,
    /// How long a frame lasts at the rate it was started with.
    frame: Duration,
}

pub struct Stream {
    feed: whep::Feed,
    /// One per [`whep::Codec`], in its order.
    pub encoders: [Option<Encoder>; 2],
    failed: [bool; 2],
    /// The settings the running encoders were started with.
    applied: Config,
}

impl Stream {
    pub fn start() -> anyhow::Result<Self> {
        whep::on_udp(crate::wire::media);
        whep::own_socket(crate::wire::own);
        let feed = whep::spawn(SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)))?;
        // the same feed on MediaMTX's port; the stream is no worse without it
        let also = feed.clone();
        let _ = std::thread::Builder::new()
            .name("whep-8889".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                rt.block_on(async move {
                    if let Ok(listener) =
                        tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, MEDIAMTX_PORT)).await
                    {
                        let _ = whep::serve(listener, also).await;
                    }
                });
            });
        Ok(Self {
            feed,
            encoders: [None, None],
            failed: [false; 2],
            applied: config(),
        })
    }

    /// Start a codec's encoder when its first viewer arrives, stop it when its
    /// last one leaves. `surface` makes a wgpu surface on the encoder's input.
    pub fn tend(
        &mut self,
        device: &wgpu::Device,
        adapter: &wgpu::Adapter,
        surface: impl Fn(&NativeWindow) -> anyhow::Result<wgpu::Surface<'static>>,
    ) -> Vec<String> {
        let mut said = vec![];
        let cfg = config();
        if cfg != self.applied {
            // new settings: the encoders start again with them, the viewers stay
            self.encoders = [None, None];
            self.failed = [false; 2];
            said.push(format!(
                "stream: {}, {}x{} at {} fps, {} Mbps, a keyframe every {} s, {} ({})",
                if cfg.on { "on" } else { "off" },
                cfg.size().0,
                cfg.size().1,
                cfg.fps,
                cfg.mbps,
                cfg.keyframe,
                cfg.profile_pick(),
                cfg.codec_pick()
            ));
            self.applied = cfg.clone();
        }
        whep::only(match cfg.codec {
            Prefer::Auto => None,
            Prefer::H264 => Some(whep::Codec::H264),
            Prefer::Vp8 => Some(whep::Codec::Vp8),
        });
        whep::h264_level_id(cfg.profile.level_id());
        WATCHING.store(self.feed.viewers(), Ordering::Relaxed);
        for (i, kind) in whep::Codec::ALL.into_iter().enumerate() {
            if !cfg.on || self.feed.viewers_of(kind) == 0 {
                self.failed[i] = false;
                if self.encoders[i].take().is_some() {
                    said.push(format!(
                        "stream: {kind:?} encoder stopped, nobody is watching"
                    ));
                }
                continue;
            }
            if let Some(e) = &self.encoders[i] {
                if self.feed.take_keyframe_request_of(kind) {
                    e.keyframe();
                }
                continue;
            }
            if self.failed[i] {
                continue;
            }
            match Encoder::start(kind, &cfg, self.feed.clone(), device, adapter, &surface) {
                Ok(e) => {
                    let name = e.codec.0.name().unwrap_or_default();
                    self.encoders[i] = Some(e);
                    said.push(format!(
                        "stream: encoding {kind:?} {}x{} at {} fps, {} Mbps, with {name}",
                        cfg.size().0,
                        cfg.size().1,
                        cfg.fps,
                        cfg.mbps
                    ));
                }
                Err(e) => {
                    self.failed[i] = true;
                    said.push(format!("stream: can't start the {kind:?} encoder: {e:#}"));
                }
            }
        }
        said
    }
}

impl Encoder {
    fn start(
        kind: whep::Codec,
        cfg: &Config,
        feed: whep::Feed,
        device: &wgpu::Device,
        adapter: &wgpu::Adapter,
        surface: impl Fn(&NativeWindow) -> anyhow::Result<wgpu::Surface<'static>>,
    ) -> anyhow::Result<Self> {
        let mime = match kind {
            whep::Codec::H264 => "video/avc",
            whep::Codec::Vp8 => "video/x-vnd.on2.vp8",
        };
        let codec = MediaCodec::from_encoder_type(mime)
            .ok_or_else(|| anyhow::anyhow!("no {kind:?} encoder"))?;
        let mut format = MediaFormat::new();
        format.set_str("mime", mime);
        let size = cfg.size();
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
            format.set_i32("prepend-sps-pps-to-idr-frames", 1);
        }
        codec
            .configure(&format, None, MediaCodecDirection::Encoder)
            .map_err(|e| anyhow::anyhow!("configure: {e}"))?;
        let window = codec
            .create_input_surface()
            .map_err(|e| anyhow::anyhow!("input surface: {e}"))?;
        codec.start().map_err(|e| anyhow::anyhow!("start: {e}"))?;

        let surface = surface(&window)?;
        let caps = surface.get_capabilities(adapter);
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
            device,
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
                while !stopped.load(Ordering::Relaxed) {
                    match drain.0.dequeue_output_buffer(Duration::from_millis(20)) {
                        Ok(DequeuedOutputBufferInfoResult::Buffer(out)) => {
                            let (info, flags) = (*out.info(), out.info().flags());
                            if flags & FLAG_CODEC_CONFIG == 0 && info.size() > 0 {
                                let (from, len) = (info.offset() as usize, info.size() as usize);
                                if let Some(data) = out.buffer().get(from..from + len) {
                                    feed.push(whep::Unit {
                                        codec: kind,
                                        data: data.to_vec(),
                                        keyframe: flags & FLAG_KEY_FRAME != 0,
                                        duration: frame,
                                    });
                                }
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
            codec,
            stop,
            _window: window,
            surface: Some(surface),
            format: texture_format,
            drawn: None,
            frame,
        })
    }

    fn keyframe(&self) {
        let mut params = MediaFormat::new();
        params.set_i32("request-sync", 0);
        let _ = self.codec.0.set_parameters(params);
    }

    /// Whether the encoder wants a frame now, to hold its 30 a second.
    pub fn due(&mut self, now: Instant) -> bool {
        let due = self
            .drawn
            .is_none_or(|t| now.duration_since(t) + Duration::from_millis(4) >= self.frame);
        if due {
            self.drawn = Some(now);
        }
        due
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.surface = None;
        self.stop.store(true, Ordering::Relaxed);
    }
}
