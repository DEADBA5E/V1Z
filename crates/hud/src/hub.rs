use crate::art::ArtCache;
use crate::lead::Lead;
use crate::lights::Lights;
use crate::protocol::{Action, AudioWindow, Level, LogLine, ServerMessage, State, Telemetry, patch};
use autopilot::{Autopilot, Cue, Cuts};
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
    autopilot: Mutex<Autopilot>,
    cuts: Mutex<Cuts>,
    followed: Mutex<Option<Arc<render::art::Image>>>,
    lead: Mutex<Option<Lead>>,
    lights: Lights,
}

pub const CUT_OPACITY: f32 = 0.8;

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
            autopilot: Mutex::default(),
            cuts: Mutex::default(),
            followed: Mutex::default(),
            lead: Mutex::default(),
            lights: Lights::default(),
        });
        (hub, rx)
    }

    pub fn read<T>(&self, f: impl FnOnce(&State) -> T) -> T {
        f(&self.state.lock().unwrap())
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut State)) {
        let mut state = self.state.lock().unwrap();
        let old = state.clone();
        f(&mut state);
        state.colors = self.accents(&state).map(render::art::hex).into();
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

    pub fn set_autopilot(&self, on: bool) {
        let mut autopilot = self.autopilot.lock().unwrap();
        let mut auto = None;
        self.update(|s| auto = s.turn(|d| autopilot.set(on, d)));
        if let Some(auto) = auto {
            self.act(Action::PresetAuto(auto));
        }
        drop(autopilot);
        if on { self.next_cut() } else { self.update(|s| s.cut.clear()) }
    }

    pub fn set_cuts(&self, cuts: Cuts) {
        let count = cuts.len() as u32;
        *self.cuts.lock().unwrap() = cuts;
        self.update(|s| s.cuts = count);
    }

    pub fn load_cut(&self, name: String) {
        if name.is_empty() || self.cuts.lock().unwrap().pick(&name) {
            self.update(|s| {
                s.cut = name;
                if s.cut_opacity == 0.0 {
                    s.cut_opacity = CUT_OPACITY;
                }
            });
        }
    }

    pub fn next_cut(&self) {
        let showing = self.read(|s| s.cut.clone());
        if let Some(name) = self.cuts.lock().unwrap().deal(&showing) {
            self.update(|s| s.cut = name);
        }
    }

    pub fn skip_cut(&self, name: &str) {
        if !name.is_empty() && name == self.read(|s| s.cut.clone()) {
            self.cuts.lock().unwrap().retire(name);
            self.log("cuts", Level::Info, format!("won't play again unless picked: {name}"));
            self.update(|s| s.cut.clear());
        }
    }

    /// A hidden cut is never dealt, and leaves the air at once.
    pub fn hide_cut(&self, name: &str, hidden: bool) {
        let mut cuts = self.cuts.lock().unwrap();
        if !hidden {
            cuts.pick(name);
            return;
        }
        cuts.retire(name);
        drop(cuts);
        if name == self.read(|s| s.cut.clone()) {
            self.update(|s| s.cut.clear());
        }
    }

    pub fn rest_cut(&self) -> bool {
        let name = self.read(|s| s.cut.clone());
        if name.is_empty() {
            return false;
        }
        let out = self.cuts.lock().unwrap().strike(&name);
        self.log("cuts", Level::Info, if out { format!("too slow here, won't play again unless picked: {name}") } else { format!("taking off a cut to keep up: {name}") });
        self.update(|s| s.cut.clear());
        true
    }

    pub fn forgive_cut(&self) {
        self.cuts.lock().unwrap().forgive();
    }

    pub fn cue(&self, cue: Cue) {
        let mut autopilot = self.autopilot.lock().unwrap();
        if self.state().autopilot {
            autopilot.hit(cue, Instant::now());
        }
    }

    pub fn fly(&self) -> bool {
        let mut autopilot = self.autopilot.lock().unwrap();
        let Some(cue) = autopilot.take(Instant::now()) else { return false };
        self.update(|s| s.turn(|d| autopilot.mix(d, cue.moment)));
        self.log("autopilot", Level::Info, format!("cue {}", cue.label()));
        true
    }

    pub fn art(&self) -> &ArtCache {
        &self.art
    }

    pub fn followed(&self) -> Option<Arc<render::art::Image>> {
        self.followed.lock().unwrap().clone()
    }

    pub fn set_followed(&self, img: Option<Arc<render::art::Image>>) {
        *self.followed.lock().unwrap() = img;
        self.update(|_| {});
    }

    pub fn accents(&self, s: &State) -> render::art::Accents {
        let cover = self.followed().filter(|_| s.art_follow).map(|img| img.palette);
        render::art::accents(render::art::named_palette(&s.art_palette), cover)
    }

    pub fn lead(&self) -> Option<Lead> {
        self.lead.lock().unwrap().clone()
    }

    pub fn set_lead(&self, lead: Option<Lead>) {
        *self.lead.lock().unwrap() = lead;
    }

    pub fn lights(&self) -> &Lights {
        &self.lights
    }

    pub fn set_preset(&self, name: String, blend: f32) {
        self.update(|s| s.preset = name);
        if self.read(|s| s.autopilot) {
            self.lights.advance(blend);
            self.next_cut();
        }
    }

    pub fn uptime(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_cut_leaves_the_air_and_is_never_dealt() {
        let (hub, _actions) = Hub::new(State::default());
        hub.set_cuts(Cuts::new(vec!["a".into(), "b".into()], 1));
        hub.load_cut("a".into());
        hub.hide_cut("a", true);
        assert_eq!(hub.read(|s| s.cut.clone()), "");
        for _ in 0..6 {
            hub.next_cut();
            assert_eq!(hub.read(|s| s.cut.clone()), "b");
        }
        hub.hide_cut("b", true);
        hub.hide_cut("a", false);
        hub.next_cut();
        assert_eq!(hub.read(|s| s.cut.clone()), "a");
    }
}
