use crate::art::ArtCache;
use crate::protocol::{Action, AudioWindow, Level, LogLine, ServerMessage, State, Telemetry, patch};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;
use tokio::sync::{broadcast, watch};

pub const LOG_LINES: usize = 500;

pub struct Hub {
    state: Mutex<State>,
    logs: Mutex<VecDeque<LogLine>>,
    events: broadcast::Sender<Arc<ServerMessage>>,
    telemetry: watch::Sender<Option<Arc<Telemetry>>>,
    audio: watch::Sender<Option<Arc<AudioWindow>>>,
    actions: Mutex<mpsc::Sender<Action>>,
    start: Instant,
    art: ArtCache,
    followed: Mutex<Option<Arc<render::art::Image>>>,
}

impl Hub {
    pub fn new(state: State) -> (Arc<Self>, mpsc::Receiver<Action>) {
        let (tx, rx) = mpsc::channel();
        let hub = Arc::new(Self {
            state: Mutex::new(state),
            logs: Mutex::new(VecDeque::with_capacity(LOG_LINES)),
            events: broadcast::channel(256).0,
            telemetry: watch::channel(None).0,
            audio: watch::channel(None).0,
            actions: Mutex::new(tx),
            start: Instant::now(),
            art: ArtCache::default(),
            followed: Mutex::default(),
        });
        (hub, rx)
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut State)) {
        let mut state = self.state.lock().unwrap();
        let old = state.clone();
        f(&mut state);
        if let Some(p) = patch(&old, &state) {
            let _ = self.events.send(Arc::new(ServerMessage::Patch(p)));
        }
    }

    pub fn log(&self, source: &str, level: Level, text: impl Into<String>) {
        let mut logs = self.logs.lock().unwrap();
        let line = LogLine {
            seq: logs.back().map_or(0, |l| l.seq + 1),
            time: self.start.elapsed().as_secs_f64(),
            source: source.into(),
            level,
            text: text.into(),
        };
        if logs.len() == LOG_LINES {
            logs.pop_front();
        }
        logs.push_back(line.clone());
        let _ = self.events.send(Arc::new(ServerMessage::Log(line)));
    }

    pub fn logs(&self) -> Vec<LogLine> {
        self.logs.lock().unwrap().iter().cloned().collect()
    }

    pub fn publish(&self, t: Telemetry) {
        self.telemetry.send_replace(Some(Arc::new(t)));
    }

    pub fn publish_audio(&self, left: &[u8], right: &[u8]) {
        if self.audio.receiver_count() > 0 {
            self.audio.send_replace(Some(Arc::new(AudioWindow { left: left.to_vec().into(), right: right.to_vec().into() })));
        }
    }

    pub fn subscribe_audio(&self) -> watch::Receiver<Option<Arc<AudioWindow>>> {
        self.audio.subscribe()
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<Arc<ServerMessage>> {
        self.events.subscribe()
    }

    pub fn subscribe_telemetry(&self) -> watch::Receiver<Option<Arc<Telemetry>>> {
        self.telemetry.subscribe()
    }

    pub fn act(&self, action: Action) {
        let _ = self.actions.lock().unwrap().send(action);
    }

    pub fn art(&self) -> &ArtCache {
        &self.art
    }

    pub fn followed(&self) -> Option<Arc<render::art::Image>> {
        self.followed.lock().unwrap().clone()
    }

    pub fn set_followed(&self, img: Option<Arc<render::art::Image>>) {
        *self.followed.lock().unwrap() = img;
    }

    pub fn uptime(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}
