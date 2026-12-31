//! A tempo of this device's own: beats sent as they fall, and the device's
//! part in who holds tempo master — the master handoff and sync — as the
//! Swift `Clock/` package does it. A separate module: a host that keeps no
//! tempo leaves it off, and a serving link runs it only when asked.
//!
//! Everything here is std-only. The packet shapes follow beat-link's
//! `VirtualCdj` and the Deep Symmetry analysis, as the Swift package ports
//! them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

/// Where beats and handoff packets go: `send(bytes, device, port)`. `device`
/// is `None` for everyone (a beat), a device number for a unicast (a handoff
/// answer); `port` is 50001 or 50002.
pub type Sender = Arc<dyn Fn(&[u8], Option<u8>, u16) + Send + Sync>;

/// Seconds since boot, going forward only: a wall clock being set does not
/// move it.
fn uptime() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

// MARK: - the metronome

/// A tempo and where its beats fall: beat 1 at a moment, every beat after it
/// an interval on. Time is seconds on any clock that only goes forward; the
/// caller passes "now" in, so the arithmetic is tested without waiting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metronome {
    /// Beats a minute, within what a deck shows.
    tempo: f64,
    /// When beat 1 fell.
    origin: f64,
}

impl Metronome {
    /// A metronome at `tempo` beats a minute, its first beat at `now`.
    pub fn new(tempo: f64, now: f64) -> Metronome {
        Metronome {
            tempo: Self::clamp(tempo),
            origin: now,
        }
    }

    fn clamp(tempo: f64) -> f64 {
        if tempo.is_finite() {
            tempo.clamp(20.0, 999.0)
        } else {
            120.0
        }
    }

    /// Seconds from one beat to the next.
    pub fn interval(&self) -> f64 {
        60.0 / self.tempo
    }

    /// Beats since beat 1 fell, a fraction: 0 on beat 1, 1.5 halfway through
    /// beat 2.
    pub fn position(&self, at: f64) -> f64 {
        ((at - self.origin) / self.interval()).max(0.0)
    }

    /// The beat `now` is in, 1 the first.
    pub fn beat(&self, at: f64) -> u32 {
        self.position(at) as u32 + 1
    }

    /// Which beat of its bar a beat is, 1 to 4.
    pub fn beat_in_bar_of(beat: u32) -> u8 {
        ((beat.max(1) - 1) % 4 + 1) as u8
    }

    /// Which beat of the bar `now` is in.
    pub fn beat_in_bar(&self, at: f64) -> u8 {
        Self::beat_in_bar_of(self.beat(at))
    }

    /// How far through its beat `now` is, 0 up to 1.
    pub fn phase(&self, at: f64) -> f64 {
        let p = self.position(at);
        p - p.floor()
    }

    /// When a beat falls.
    pub fn time_of(&self, beat: u32) -> f64 {
        self.origin + (beat - 1) as f64 * self.interval()
    }

    /// The first beat that falls after `now`.
    pub fn next_beat(&self, after: f64) -> (u32, f64) {
        let next = self.beat(after) + 1;
        (next, self.time_of(next))
    }

    /// A new tempo from `now` on: the beat and the phase `now` is at are kept.
    pub fn set_tempo(&mut self, bpm: f64, at: f64) {
        let p = self.position(at);
        self.tempo = Self::clamp(bpm);
        self.origin = at - p * self.interval();
    }

    /// A beat falls at `now`, and it is this beat of the bar: the beats move
    /// by the least that makes it so.
    pub fn align(&mut self, beat_in_bar: u8, at: f64) {
        let nearest = self.position(at).round() as u32 + 1;
        let mut beat = nearest;
        if (1..=4).contains(&beat_in_bar) {
            let shift = (i32::from(beat_in_bar) - i32::from(Self::beat_in_bar_of(nearest)) + 5) % 4
                - 1;
            beat = ((nearest as i64) + i64::from(shift)).max(i64::from(beat_in_bar)) as u32;
        }
        self.origin = at - (beat - 1) as f64 * self.interval();
    }
}

// MARK: - the role

/// What a device does in answer to what the link says about the tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Send 0x26 to the device that is master.
    RequestHandoff { from: u8 },
    /// Send 0x27 to the device that asked.
    AnswerHandoff { to: u8 },
    /// The master's tempo, to take as our own.
    Follow { tempo_x100: u16 },
    /// The master's beat fell, this beat of its bar.
    Align { beat_in_bar: u8 },
}

/// A device's part in who holds the tempo: whether it is tempo master,
/// whether it follows the master, and the handoff between two devices.
/// Packets heard go in, what to send and follow comes out; it holds no clock
/// and no socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoRole {
    device: u8,
    is_master: bool,
    is_synced: bool,
    /// The device we are handing master to.
    handing_to: Option<u8>,
    /// The other device that says it is master.
    master: Option<u8>,
    /// The master we asked to hand over, until it does.
    asked: Option<u8>,
}

impl TempoRole {
    pub fn new(device: u8) -> TempoRole {
        TempoRole {
            device,
            is_master: false,
            is_synced: false,
            handing_to: None,
            master: None,
            asked: None,
        }
    }

    /// Take tempo master: at once when nobody holds it, else by asking.
    pub fn take_master(&mut self) -> Vec<Action> {
        if self.is_master {
            return Vec::new();
        }
        if let Some(master) = self.master {
            self.asked = Some(master);
            return vec![Action::RequestHandoff { from: master }];
        }
        self.is_master = true;
        Vec::new()
    }

    /// Stop being master without a handoff (the link is being left).
    pub fn resign(&mut self) {
        self.is_master = false;
        self.handing_to = None;
        self.asked = None;
    }

    pub fn set_synced(&mut self, on: bool) {
        self.is_synced = on;
    }

    /// A status from another device: its flags, who it is handing master to,
    /// its tempo.
    pub fn heard_status(
        &mut self,
        other: u8,
        is_master: bool,
        handoff: Option<u8>,
        tempo_x100: Option<u16>,
    ) -> Vec<Action> {
        if other == self.device {
            return Vec::new();
        }
        if is_master {
            self.master = Some(other);
        } else if self.master == Some(other) {
            self.master = None;
        }
        // It names us: the role is ours, asked for or not.
        if handoff == Some(self.device) && !self.is_master {
            self.is_master = true;
            self.asked = None;
            return Vec::new();
        }
        if self.is_master && is_master && handoff != Some(self.device) {
            // The one we handed to has it, or somebody took it unasked.
            self.is_master = false;
            self.handing_to = None;
            return Vec::new();
        }
        if self.is_synced && !self.is_master && is_master {
            if let Some(tempo_x100) = tempo_x100.filter(|t| *t > 0) {
                return vec![Action::Follow { tempo_x100 }];
            }
        }
        Vec::new()
    }

    /// A beat from another device.
    pub fn heard_beat(&self, other: u8, beat_in_bar: u8) -> Vec<Action> {
        if self.is_synced && !self.is_master && self.master == Some(other) {
            vec![Action::Align { beat_in_bar }]
        } else {
            Vec::new()
        }
    }

    /// 0x26: a device asks for master. Only the master answers.
    pub fn heard_handoff_request(&mut self, other: u8) -> Vec<Action> {
        if self.is_master && other != self.device {
            self.handing_to = Some(other);
            vec![Action::AnswerHandoff { to: other }]
        } else {
            Vec::new()
        }
    }

    /// A sync control word sent to us (0x2a).
    pub fn heard_sync_control(&mut self, word: u8) -> Vec<Action> {
        match word {
            0x10 => self.is_synced = true,
            0x20 => self.is_synced = false,
            0x01 => return self.take_master(),
            _ => {}
        }
        Vec::new()
    }

    /// A device left the link.
    pub fn gone(&mut self, other: u8) {
        if self.master == Some(other) {
            self.master = None;
        }
        if self.asked == Some(other) {
            self.asked = None;
        }
        if self.handing_to == Some(other) {
            self.handing_to = None;
        }
    }
}

// MARK: - the packets

/// The type bytes a clock sends and reads on the beat and status ports.
pub mod kind {
    /// A beat (0x28 on 50001), sent as it falls.
    pub const BEAT: u8 = 0x28;
    /// "Hand me tempo master" (0x26 on 50001).
    pub const HANDOFF_REQUEST: u8 = 0x26;
    /// "Take it" (0x27), to the device that asked.
    pub const HANDOFF_RESPONSE: u8 = 0x27;
    /// Sync on, sync off, or become tempo master (0x2a on 50001).
    pub const SYNC_CONTROL: u8 = 0x2a;
}

/// A beat packet: the tempo, which beat of the bar, and how many milliseconds
/// until the beats and bars after it.
pub fn beat(name: &str, device: u8, tempo_x100: u16, beat_in_bar: u8) -> Vec<u8> {
    let mut p = crate::write::header(kind::BEAT, 0x60, name, device);
    let interval = if tempo_x100 == 0 {
        0.0
    } else {
        6_000_000.0 / f64::from(tempo_x100)
    };
    let bar = beat_in_bar.clamp(1, 4);
    let to_next_bar = f64::from(5 - bar);
    for (beats, at) in [
        (1.0, 0x24usize),
        (2.0, 0x28),
        (to_next_bar, 0x2c),
        (4.0, 0x30),
        (to_next_bar + 4.0, 0x34),
        (8.0, 0x38),
    ] {
        let ms = (interval * beats) as u32;
        p[at..at + 4].copy_from_slice(&ms.to_be_bytes());
    }
    for b in &mut p[0x3c..0x54] {
        *b = 0xff;
    }
    p[0x54..0x58].copy_from_slice(&0x0010_0000u32.to_be_bytes()); // pitch: none
    p[0x5a..0x5c].copy_from_slice(&tempo_x100.to_be_bytes());
    p[0x5c] = bar;
    p[0x5f] = device;
    p
}

/// "Hand me tempo master" (0x26), to the device that holds it.
pub fn handoff_request(name: &str, device: u8) -> Vec<u8> {
    let mut p = crate::write::header(kind::HANDOFF_REQUEST, 0x28, name, device);
    p[0x27] = device;
    p
}

/// "Take it" (0x27), to the device that asked.
pub fn handoff_response(name: &str, device: u8) -> Vec<u8> {
    let mut p = crate::write::header(kind::HANDOFF_RESPONSE, 0x2c, name, device);
    p[0x27] = device;
    p[0x2b] = 0x01;
    p
}

/// The word of a sync control packet (0x2a): 0x10 sync on, 0x20 sync off,
/// 0x01 become tempo master. `None` for any other packet.
pub fn sync_control_word(packet: &[u8]) -> Option<u8> {
    if packet.len() < 0x2c || &packet[..10] != crate::MAGIC || packet[10] != kind::SYNC_CONTROL {
        return None;
    }
    Some(packet[0x2b])
}

// MARK: - the clock

/// What a status packet says about the tempo of the device that sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoFields {
    pub tempo_x100: u16,
    pub is_master: bool,
    pub is_synced: bool,
    pub handing_to: Option<u8>,
    pub beat_in_bar: u8,
}

/// The clock's tempo, as its owner sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoState {
    pub tempo: f64,
    pub is_master: bool,
    pub is_synced: bool,
    /// The other device that holds tempo master.
    pub master: Option<u8>,
    pub beat: u32,
    pub beat_in_bar: u8,
}

#[derive(Debug, Clone, Copy)]
struct State {
    metronome: Metronome,
    role: TempoRole,
}

/// A device's tempo on the link, running: a metronome, the device's part in
/// who is tempo master, a beat packet as each beat falls, and the answers to
/// what other devices send about the tempo. Hold it in an `Arc`; `start`
/// sends beats from the next one on, `stop` joins the beat thread.
pub struct Clock {
    device: u8,
    name: String,
    now: Arc<dyn Fn() -> f64 + Send + Sync>,
    send: Sender,
    state: Mutex<State>,
    stop: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Clock {
    /// A clock for `device` named `name` at `tempo` beats a minute, sending
    /// through `send`.
    pub fn new(device: u8, name: &str, tempo: f64, send: Sender) -> Arc<Clock> {
        Clock::with_now(device, name, tempo, Arc::new(uptime), send)
    }

    /// [`Clock::new`], its clock supplied for tests.
    pub fn with_now(
        device: u8,
        name: &str,
        tempo: f64,
        now: Arc<dyn Fn() -> f64 + Send + Sync>,
        send: Sender,
    ) -> Arc<Clock> {
        let now_at = now();
        Arc::new(Clock {
            device,
            name: name.to_string(),
            state: Mutex::new(State {
                metronome: Metronome::new(tempo, now_at),
                role: TempoRole::new(device),
            }),
            now,
            send,
            stop: AtomicBool::new(false),
            thread: Mutex::new(None),
        })
    }

    /// Send beats from the next one on. Idempotent once started.
    pub fn start(self: &Arc<Self>) {
        if self.thread.lock().unwrap().is_some() {
            return;
        }
        let this = self.clone();
        let handle = std::thread::Builder::new()
            .name("prodjlink-clock".into())
            .spawn(move || this.beat_loop())
            .unwrap();
        *self.thread.lock().unwrap() = Some(handle);
    }

    /// Stop sending beats and join the beat thread.
    pub fn stop(self: &Arc<Self>) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.lock().unwrap().take() {
            let _ = handle.join();
        }
    }

    fn beat_loop(&self) {
        while !self.stop.load(Ordering::Relaxed) {
            let delay = self.tick();
            let deadline = (self.now)() + delay.max(0.001);
            while !self.stop.load(Ordering::Relaxed) {
                let left = deadline - (self.now)();
                if left <= 0.0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs_f64(left.min(0.01)));
            }
        }
    }

    /// The beat thread's turn: send the beat that has just fallen, and how
    /// long until the next.
    pub fn tick(&self) -> f64 {
        let (beat_number, tempo_x100, next) = {
            let state = self.state.lock().unwrap();
            let t = (self.now)();
            let beat_number = state.metronome.position(t).round() as u32 + 1;
            let tempo_x100 = (state.metronome.tempo * 100.0).round() as u16;
            let next = state.metronome.time_of(beat_number + 1) - t;
            (beat_number, tempo_x100, next)
        };
        let beat_in_bar = Metronome::beat_in_bar_of(beat_number);
        (self.send)(
            &beat(&self.name, self.device, tempo_x100, beat_in_bar),
            None,
            crate::port::BEAT,
        );
        next
    }

    pub fn set_tempo(&self, bpm: f64) {
        let t = (self.now)();
        self.state.lock().unwrap().metronome.set_tempo(bpm, t);
    }

    /// This moment is a beat: the first of a bar when `downbeat`.
    pub fn align_beat(&self, beat_in_bar: u8) {
        let t = (self.now)();
        self.state.lock().unwrap().metronome.align(beat_in_bar, t);
    }

    pub fn take_master(&self) {
        let actions = self.state.lock().unwrap().role.take_master();
        self.run(actions);
    }

    pub fn resign(&self) {
        self.state.lock().unwrap().role.resign();
    }

    pub fn set_synced(&self, on: bool) {
        self.state.lock().unwrap().role.set_synced(on);
    }

    /// A device left the link: it holds no part in the tempo.
    pub fn gone(&self, other: u8) {
        self.state.lock().unwrap().role.gone(other);
    }

    /// One datagram the host's beat or status port received.
    pub fn heard(&self, bytes: &[u8], port: u16) {
        if bytes.len() <= 0x21 || bytes[0x21] == self.device {
            return;
        }
        if port == crate::port::BEAT {
            if let Some(word) = sync_control_word(bytes) {
                let actions = self.state.lock().unwrap().role.heard_sync_control(word);
                self.run(actions);
                return;
            }
            if bytes.len() >= 0x28
                && &bytes[..10] == crate::MAGIC
                && bytes[10] == kind::HANDOFF_REQUEST
            {
                let actions = self
                    .state
                    .lock()
                    .unwrap()
                    .role
                    .heard_handoff_request(bytes[0x21]);
                self.run(actions);
                return;
            }
            if let Some(b) = crate::parse_beat(bytes) {
                let mut actions = self.state.lock().unwrap().role.heard_beat(b.device, b.beat_in_bar);
                if !actions.is_empty() {
                    if let Some(bpm) = b.effective_bpm() {
                        actions.insert(0, Action::Follow {
                            tempo_x100: (bpm * 100.0).round() as u16,
                        });
                    }
                }
                self.run(actions);
            }
            return;
        }
        if let Some(s) = crate::parse_cdj_status(bytes) {
            let tempo = s
                .tempo_x100
                .map(|t| (f32::from(t) * crate::pitch_rate(s.pitch)).round() as u16);
            let actions = self.state.lock().unwrap().role.heard_status(
                s.player,
                s.is_master(),
                s.master_handoff,
                tempo,
            );
            self.run(actions);
        }
    }

    fn run(&self, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::RequestHandoff { from } => {
                    (self.send)(
                        &handoff_request(&self.name, self.device),
                        Some(from),
                        crate::port::BEAT,
                    );
                }
                Action::AnswerHandoff { to } => {
                    let answer = handoff_response(&self.name, self.device);
                    (self.send)(&answer, Some(to), crate::port::BEAT);
                    (self.send)(&answer, Some(to), crate::port::STATUS);
                }
                Action::Follow { tempo_x100 } => {
                    let t = (self.now)();
                    self.state
                        .lock()
                        .unwrap()
                        .metronome
                        .set_tempo(f64::from(tempo_x100) / 100.0, t);
                }
                Action::Align { beat_in_bar } => {
                    let t = (self.now)();
                    self.state.lock().unwrap().metronome.align(beat_in_bar, t);
                }
            }
        }
    }

    /// The clock's tempo and part in the tempo, as its owner sees it.
    pub fn state(&self) -> TempoState {
        let state = self.state.lock().unwrap();
        let beat = state.metronome.beat((self.now)());
        TempoState {
            tempo: state.metronome.tempo,
            is_master: state.role.is_master,
            is_synced: state.role.is_synced,
            master: state.role.master,
            beat,
            beat_in_bar: Metronome::beat_in_bar_of(beat),
        }
    }

    /// What the device's status says about the tempo.
    pub fn fields(&self) -> TempoFields {
        let s = self.state();
        let handing_to = self.state.lock().unwrap().role.handing_to;
        TempoFields {
            tempo_x100: (s.tempo * 100.0).round() as u16,
            is_master: s.is_master,
            is_synced: s.is_synced,
            handing_to,
            beat_in_bar: s.beat_in_bar,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send_collect() -> (Sender, Arc<Mutex<Vec<Vec<u8>>>>) {
        let out: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = out.clone();
        let send: Sender = Arc::new(move |bytes, _, _| seen.lock().unwrap().push(bytes.to_vec()));
        (send, out)
    }

    #[test]
    fn a_metronome_counts_beats_and_bars() {
        let m = Metronome::new(120.0, 100.0);
        assert_eq!(m.interval(), 0.5);
        assert_eq!(m.position(100.0), 0.0);
        assert_eq!(m.position(100.5), 1.0);
        assert_eq!(m.beat(100.0), 1);
        assert_eq!(m.beat(100.5), 2);
        assert_eq!(m.beat_in_bar(100.0), 1);
        assert_eq!(m.beat_in_bar(101.5), 4);
        assert_eq!(m.phase(100.25), 0.5);
        assert_eq!(m.next_beat(100.0), (2, 100.5));
    }

    #[test]
    fn a_metronome_keeps_phase_when_the_tempo_moves() {
        let mut m = Metronome::new(120.0, 100.0);
        m.set_tempo(60.0, 100.5); // half a beat in: beat 2 was about to fall
        assert_eq!(m.beat(100.5), 2);
        assert_eq!(m.interval(), 1.0);
        assert_eq!(m.next_beat(100.5).1, 101.5);
    }

    #[test]
    fn a_metronome_aligns_to_a_bar() {
        let mut m = Metronome::new(120.0, 100.0);
        m.align(1, 100.9); // near beat 3, told it is a downbeat
        assert_eq!(m.beat_in_bar(100.9), 1);
    }

    #[test]
    fn the_role_takes_master_by_asking_who_holds_it() {
        let mut role = TempoRole::new(0x11);
        // Not master yet: a handoff request goes unanswered.
        assert!(role.heard_handoff_request(0x12).is_empty());
        // Nobody holds it: we take it at once.
        assert!(role.take_master().is_empty());
        assert_eq!(
            role.heard_handoff_request(0x12),
            vec![Action::AnswerHandoff { to: 0x12 }]
        );
    }

    #[test]
    fn the_role_asks_when_another_is_master() {
        let mut role = TempoRole::new(0x11);
        role.heard_status(0x12, true, None, Some(12400));
        assert_eq!(
            role.take_master(),
            vec![Action::RequestHandoff { from: 0x12 }]
        );
        // The master hands to us: we take it.
        role.heard_status(0x12, true, Some(0x11), Some(12400));
        assert!(role.take_master().is_empty()); // already master, no ask
    }

    #[test]
    fn the_role_follows_the_master_when_synced() {
        let mut role = TempoRole::new(0x11);
        role.set_synced(true);
        assert_eq!(
            role.heard_status(0x12, true, None, Some(12400)),
            vec![Action::Follow { tempo_x100: 12400 }]
        );
        assert_eq!(
            role.heard_beat(0x12, 3),
            vec![Action::Align { beat_in_bar: 3 }]
        );
        assert!(role.heard_beat(0x13, 3).is_empty()); // not the master
    }

    #[test]
    fn a_beat_packet_carries_the_tempo_and_bar() {
        let p = beat("phone", 0x11, 12000, 2);
        assert_eq!(p.len(), 0x60);
        assert_eq!(&p[..10], crate::MAGIC);
        assert_eq!(p[0x0a], kind::BEAT);
        assert_eq!(&p[0x0b..0x10], b"phone");
        assert_eq!(p[0x21], 0x11);
        // 120 BPM: 500 ms a beat.
        assert_eq!(u32::from_be_bytes([p[0x24], p[0x25], p[0x26], p[0x27]]), 500);
        assert_eq!(u32::from_be_bytes([p[0x28], p[0x29], p[0x2a], p[0x2b]]), 1000);
        assert_eq!(&p[0x54..0x58], &0x0010_0000u32.to_be_bytes());
        assert_eq!(u16::from_be_bytes([p[0x5a], p[0x5b]]), 12000);
        assert_eq!(p[0x5c], 2);
        assert_eq!(p[0x5f], 0x11);
    }

    #[test]
    fn the_handoff_packets_match_the_swift_shapes() {
        let req = handoff_request("phone", 0x11);
        assert_eq!((req.len(), req[0x0a], req[0x27]), (0x28, kind::HANDOFF_REQUEST, 0x11));
        let res = handoff_response("phone", 0x11);
        assert_eq!(
            (res.len(), res[0x0a], res[0x27], res[0x2b]),
            (0x2c, kind::HANDOFF_RESPONSE, 0x11, 0x01)
        );
        assert_eq!(sync_control_word(&crate::sync::sync(true, "phone", 0x11)), Some(0x10));
        assert_eq!(sync_control_word(&crate::sync::sync(false, "phone", 0x11)), Some(0x20));
        assert_eq!(sync_control_word(&crate::sync::become_master("phone", 0x11)), Some(0x01));
        assert_eq!(sync_control_word(&req), None);
    }

    #[test]
    fn a_clock_sends_a_beat_on_each_tick() {
        let (send, seen) = send_collect();
        let now = Arc::new(Mutex::new(100.0));
        let now_fn = {
            let now = now.clone();
            Arc::new(move || *now.lock().unwrap()) as Arc<dyn Fn() -> f64 + Send + Sync>
        };
        let clock = Clock::with_now(0x11, "phone", 120.0, now_fn, send);
        clock.tick();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0][0x0a], kind::BEAT);
        assert_eq!(seen[0][0x21], 0x11);
    }

    #[test]
    fn a_clock_takes_master_and_answers_a_handoff() {
        let (send, seen) = send_collect();
        let now = Arc::new(Mutex::new(100.0));
        let now_fn = {
            let now = now.clone();
            Arc::new(move || *now.lock().unwrap()) as Arc<dyn Fn() -> f64 + Send + Sync>
        };
        let clock = Clock::with_now(0x11, "phone", 120.0, now_fn, send);
        clock.take_master();
        // A handoff request from device 0x12 is answered with 0x27.
        clock.heard(&crate::write::header(kind::HANDOFF_REQUEST, 0x28, "CDJ", 0x12), crate::port::BEAT);
        let seen = seen.lock().unwrap();
        assert!(seen.iter().any(|p| p[0x0a] == kind::HANDOFF_RESPONSE));
    }
}
