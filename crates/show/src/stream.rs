//! The stream: the renderer's frames through the device's encoders into the WHEP
//! server viewers connect to. H.264 is the stream; VP8 is made beside it for a
//! browser that offers no H.264. An encoder only runs while someone watches it.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use droid::streamcfg::{Config, Prefer};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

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

/// A device's video encoder: the loop draws into its target, then hands the
/// frame over; the encoder pushes what comes out into the feed it was given.
pub trait Encoder {
    fn name(&self) -> String;
    fn keyframe(&self);
    fn target(&mut self) -> Option<(wgpu::TextureView, wgpu::TextureFormat)>;
    fn submitted(&mut self, queue: &wgpu::Queue);
}

/// How the device starts an encoder.
pub type Start =
    Box<dyn Fn(whep::Codec, &Config, whep::Feed, &render::Gpu) -> anyhow::Result<Box<dyn Encoder>>>;

pub struct Running {
    pub encoder: Box<dyn Encoder>,
    drawn: Option<Instant>,
    /// How long a frame lasts at the rate it was started with.
    frame: Duration,
}

impl Running {
    /// Whether the encoder wants a frame now, to hold its rate. The show
    /// draws at the display's rate, which the stream's need not divide (24
    /// into 60): each frame is due a frame's length after the last was due,
    /// not after it was drawn, so the rate asked for is the rate sent (2 and
    /// 3 display frames by turns) and not the next one down that divides.
    pub fn due(&mut self, now: Instant) -> bool {
        let (due, next) = droid::pace::due(self.drawn, now, self.frame);
        self.drawn = next;
        due
    }
}

pub struct Stream {
    feed: whep::Feed,
    start: Start,
    /// One per [`whep::Codec`], in its order.
    pub encoders: [Option<Running>; 2],
    failed: [bool; 2],
    /// The settings the running encoders were started with.
    applied: Config,
}

impl Stream {
    pub fn start(start: Start) -> anyhow::Result<Self> {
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
            start,
            encoders: [None, None],
            failed: [false; 2],
            applied: config(),
        })
    }

    /// Start a codec's encoder when its first viewer arrives, stop it when its
    /// last one leaves.
    pub fn tend(&mut self, gpu: &render::Gpu) -> Vec<String> {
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
                    e.encoder.keyframe();
                }
                continue;
            }
            if self.failed[i] {
                continue;
            }
            match (self.start)(kind, &cfg, self.feed.clone(), gpu) {
                Ok(encoder) => {
                    let name = encoder.name();
                    self.encoders[i] = Some(Running {
                        encoder,
                        drawn: None,
                        frame: Duration::from_micros(1_000_000 / u64::from(cfg.fps.max(1))),
                    });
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
