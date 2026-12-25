mod capture;
#[cfg(unix)]
mod socket;

use hud::protocol::AudioSource;
use hud::{Hub, Level};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const RING: usize = 8192;
const LIVE: Duration = Duration::from_millis(1500);
const RESCAN: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(2);
pub const TEST_PULSE: &str = "test pulse";

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Recorder(PathBuf),
    Loopback,
    Input(String),
}

impl Source {
    pub fn id(&self) -> String {
        match self {
            Source::Recorder(_) => "recorder".into(),
            Source::Loopback => "loopback".into(),
            Source::Input(id) => format!("input:{id}"),
        }
    }

    fn parse(id: &str, recorder: &std::path::Path) -> Option<Self> {
        match id {
            "recorder" if cfg!(unix) => Some(Source::Recorder(recorder.to_path_buf())),
            "loopback" if capture::LOOPBACK => Some(Source::Loopback),
            _ => id.strip_prefix("input:").map(|d| Source::Input(d.into())),
        }
    }
}

struct Ring {
    frames: Vec<[i16; 2]>,
    pos: usize,
    last_sound: Option<Instant>,
}

pub struct Pcm {
    ring: Mutex<Ring>,
    connected: AtomicBool,
    generation: AtomicU64,
    name: Mutex<String>,
    wanted: Mutex<Option<String>>,
    recorder: PathBuf,
    hub: Arc<Hub>,
}

#[derive(Clone)]
struct Feed {
    pcm: Arc<Pcm>,
    generation: u64,
}

impl Feed {
    fn current(&self) -> bool {
        self.pcm.generation.load(Ordering::Relaxed) == self.generation
    }

    fn set_connected(&self, connected: bool) {
        if self.current() {
            self.pcm.connected.store(connected, Ordering::Relaxed);
        }
    }

    fn push(&self, frames: impl IntoIterator<Item = [i16; 2]>) {
        if self.current() {
            self.pcm.push(frames);
        }
    }

    fn named(&self, name: impl Into<String>) {
        if self.current() {
            *self.pcm.name.lock().unwrap() = name.into();
        }
    }

    fn log(&self, text: impl Into<String>) {
        if self.current() {
            self.pcm.hub.log("audio", Level::Info, text);
        }
    }
}

impl Pcm {
    pub fn start(hub: Arc<Hub>, recorder: PathBuf, device: Option<&str>) -> Arc<Self> {
        let pcm = Arc::new(Self {
            ring: Mutex::new(Ring { frames: vec![[0; 2]; RING], pos: 0, last_sound: None }),
            connected: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            name: Mutex::new(String::new()),
            wanted: Mutex::new(device.map(Into::into)),
            recorder,
            hub,
        });
        let sources = pcm.scan();
        if !pcm.pick_wanted(&sources) {
            if let Some(wanted) = device {
                let inputs: Vec<&str> = sources.iter().filter(|s| s.id.starts_with("input:")).map(|s| s.name.as_str()).collect();
                pcm.hub.log("audio", Level::Warn, format!("no input device matches {wanted:?} yet (inputs: {}); switching to it once it appears", inputs.join(", ")));
            }
            pcm.select(if cfg!(unix) { Source::Recorder(pcm.recorder.clone()) } else { Source::Loopback });
        }
        let me = pcm.clone();
        std::thread::Builder::new()
            .name("audio-scan".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(RESCAN);
                    let sources = me.scan();
                    me.pick_wanted(&sources);
                }
            })
            .expect("spawn audio scan thread");
        pcm
    }

    pub fn choose(self: &Arc<Self>, id: &str) {
        let mut wanted = self.wanted.lock().unwrap();
        wanted.take();
        match Source::parse(id, &self.recorder) {
            Some(source) => self.select(source),
            None => self.hub.log("audio", Level::Warn, format!("no audio source {id:?}")),
        }
    }

    fn select(self: &Arc<Self>, source: Source) {
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        self.connected.store(false, Ordering::Relaxed);
        self.ring.lock().unwrap().last_sound = None;
        let id = source.id();
        self.hub.update(|s| s.audio_source = id);
        let feed = Feed { pcm: self.clone(), generation };
        std::thread::Builder::new()
            .name("pcm".into())
            .spawn(move || feed.run(source))
            .expect("spawn pcm thread");
    }

    fn pick_wanted(self: &Arc<Self>, sources: &[AudioSource]) -> bool {
        let mut wanted = self.wanted.lock().unwrap();
        let Some(id) = wanted.as_deref().and_then(|w| matching_input(sources, w)).map(|s| s.id.clone()) else { return false };
        let Some(source) = Source::parse(&id, &self.recorder) else { return false };
        wanted.take();
        self.select(source);
        true
    }

    fn scan(&self) -> Vec<AudioSource> {
        let mut sources = vec![];
        if cfg!(unix) {
            sources.push(AudioSource { id: "recorder".into(), name: "DEADCA7 recorder".into() });
        }
        if capture::LOOPBACK {
            sources.push(AudioSource { id: "loopback".into(), name: "System audio".into() });
        }
        sources.extend(capture::inputs().into_iter().map(|(id, name)| AudioSource { id: format!("input:{id}"), name }));
        self.hub.update(|s| {
            if s.audio_sources != sources {
                s.audio_sources = sources.clone();
            }
        });
        sources
    }

    fn push(&self, frames: impl IntoIterator<Item = [i16; 2]>) {
        let mut ring = self.ring.lock().unwrap();
        let (mut energy, mut n) = (0f64, 0usize);
        for [l, r] in frames {
            energy += (l as f64).powi(2) + (r as f64).powi(2);
            n += 1;
            let pos = ring.pos;
            ring.frames[pos] = [l, r];
            ring.pos = (pos + 1) % RING;
        }
        if n > 0 && (energy / (n as f64 * 2.0)).sqrt() / 32768.0 > 0.0005 {
            ring.last_sound = Some(Instant::now());
        }
    }

    pub fn live(&self) -> bool {
        self.connected.load(Ordering::Relaxed) && self.ring.lock().unwrap().last_sound.is_some_and(|t| t.elapsed() < LIVE)
    }

    pub fn label(&self) -> String {
        if self.live() { self.name.lock().unwrap().clone() } else { TEST_PULSE.into() }
    }

    pub fn window(&self, n: usize) -> Option<(Vec<u8>, Vec<u8>)> {
        if !self.live() {
            return None;
        }
        let ring = self.ring.lock().unwrap();
        let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let [a, b] = ring.frames[(ring.pos + RING - n + i) % RING];
            l.push(((a / 256) as i8) as u8);
            r.push(((b / 256) as i8) as u8);
        }
        Some((l, r))
    }
}

fn matching_input<'a>(sources: &'a [AudioSource], wanted: &str) -> Option<&'a AudioSource> {
    let needle = wanted.to_lowercase();
    sources.iter().find(|s| s.id.starts_with("input:") && s.name.to_lowercase().contains(&needle))
}

impl Feed {
    fn run(self, source: Source) {
        let mut last = String::new();
        while self.current() {
            let result = match &source {
                #[cfg(unix)]
                Source::Recorder(path) => self.listen(path),
                #[cfg(not(unix))]
                Source::Recorder(_) => Err(anyhow::anyhow!("the DEADCA7 recorder needs macOS or Linux")),
                Source::Loopback => self.capture(None),
                Source::Input(id) => self.capture(Some(id)),
            };
            self.set_connected(false);
            let reason = match result {
                Ok(reason) => reason,
                Err(e) => format!("{e:#}"),
            };
            if self.current() && reason != last {
                self.log(format!("{reason}; using the {TEST_PULSE}"));
                last = reason;
            }
            std::thread::sleep(RETRY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_ids_round_trip() {
        let rec = PathBuf::from("/tmp/pcm.sock");
        let input = Source::Input("coreaudio:BuiltInMicrophoneDevice".into());
        assert_eq!(Source::parse(&input.id(), &rec), Some(input));
        assert_eq!(Source::parse("recorder", &rec), cfg!(unix).then(|| Source::Recorder(rec.clone())));
        assert_eq!(Source::parse("nonsense", &rec), None);
    }

    #[test]
    fn audio_device_matches_input_names_only() {
        let sources = [
            AudioSource { id: "recorder".into(), name: "DEADCA7 recorder".into() },
            AudioSource { id: "input:alsa:default:CARD=DJM".into(), name: "DJM-A9".into() },
        ];
        assert_eq!(matching_input(&sources, "djm").map(|s| s.id.as_str()), Some("input:alsa:default:CARD=DJM"));
        assert!(matching_input(&sources, "recorder").is_none());
        assert!(matching_input(&sources, "scarlett").is_none());
    }
}
