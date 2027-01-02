//! What the tracker draws, built each frame from the decks `prodjlink` reads.
//!
//! The android crate holds this `Builder` and feeds it the decks' snapshot and
//! the microphone's tape; the logic of which deck is in the lane, what the
//! deck-on-air model is, and how a track switch reloads the lane is here, so a
//! host can test it.

use crate::device;
use crate::mic::{self, Live, Status};
use std::sync::Arc;
use tracker::{Battery, Control, Deck, HotCue, Model, Thumb, SCENE_THUMBS};

/// The DEVICE deck's contribution to a frame: its clock (the tape, shared by
/// CLOCK and MIC), the microphone's status, its source, and the columns the
/// tracker draws of it.
pub struct Mic<'a> {
    pub live: Live,
    pub status: Status,
    pub source: device::Source,
    pub columns: &'a [[u8; 3]],
}

pub struct Builder {
    /// The deck on air, for the cuts: its track, position (ms), playing, tempo.
    pub air: Option<(Arc<prodjlink::Track>, u32, bool, f32)>,
    /// The host's battery as last read, for the header.
    battery: Option<Battery>,
    focus: Option<u8>,
    /// What the link made of the decks when the focus was picked: the deck
    /// it ranked first, and the decks on air. The pick holds until the link
    /// sees the mix move on (see `build`).
    held: Option<(u8, Vec<u8>)>,
    /// The player the show runs on: the pick, else the link's own choice.
    shown: u8,
    model: Arc<Model>,
    track: usize,
    /// The microphone's tape is in the lane; how much of it the model has,
    /// and the grid it was laid by.
    live: bool,
    taped: (usize, u64),
    /// The deck on air as a model of its own, for the cues: what is in the
    /// lane may be another deck, and only the one on air fires. Its track's
    /// key, and whether a deck is on air at all.
    on_air: (usize, Model, bool),
}

impl Builder {
    pub fn new(presets: Vec<String>, cuts: Vec<String>) -> Self {
        Self {
            air: None,
            battery: None,
            focus: None,
            held: None,
            shown: 0,
            model: Arc::new(Model {
                presets,
                cuts,
                ..Default::default()
            }),
            track: 0,
            live: false,
            taped: (0, u64::MAX),
            on_air: (0, Model::default(), false),
        }
    }

    /// A cut's or scene's picture has arrived: keep it for the tracker to
    /// show. Every cut is kept; the scenes are bounded to [`tracker::SCENE_THUMBS`],
    /// dropping the oldest, so an evicted scene is asked for again when wanted.
    pub fn thumb(&mut self, name: String, size: [usize; 2], rgba: Vec<u8>) {
        let cuts = self.model.cuts.clone();
        let thumbs = &mut Arc::make_mut(&mut self.model).thumbs;
        if !cuts.iter().any(|c| c == &name) {
            let scenes = thumbs
                .iter()
                .filter(|t| !cuts.iter().any(|c| c == &t.name))
                .count();
            if scenes >= SCENE_THUMBS {
                if let Some(i) = thumbs
                    .iter()
                    .position(|t| !cuts.iter().any(|c| c == &t.name))
                {
                    thumbs.remove(i);
                }
            }
        }
        thumbs.push(Thumb {
            name,
            size,
            rgba: Arc::new(rgba),
        });
    }

    /// The deck on air, when there is one with a track: the cues that fire are its.
    pub fn on_air(&self) -> Option<&Model> {
        self.on_air.2.then_some(&self.on_air.1)
    }

    pub fn focus(&mut self, player: u32) {
        self.live = player == mic::PLAYER;
        self.focus = u8::try_from(player).ok();
        self.held = None;
    }

    /// The player the show runs on, as of the last `build`: the deck picked
    /// in the tracker (or the DEVICE deck, [`mic::PLAYER`]), else the deck
    /// the link ranks first; 0 with none.
    pub fn shown(&self) -> u8 {
        self.shown
    }

    /// The cuts the model holds, for the controls' `cut` choices.
    pub fn cuts(&self) -> Vec<String> {
        self.model.cuts.clone()
    }

    /// Replace the preset list (after a sync downloads a scene), so it appears
    /// in the SCENES page without a restart.
    pub fn set_presets(&mut self, presets: Vec<String>) {
        Arc::make_mut(&mut self.model).presets = presets;
    }

    /// Replace the cut list (after a sync downloads a cut), so it appears in
    /// the CUTS page without a restart.
    pub fn set_cuts(&mut self, cuts: Vec<String>) {
        Arc::make_mut(&mut self.model).cuts = cuts;
    }

    /// The host's battery as just read (`None` when it has none, or has not
    /// said): the next model carries it.
    pub fn set_battery(&mut self, battery: Option<Battery>) {
        self.battery = battery;
    }

    /// The model the tracker draws, from the decks' snapshot and the tape.
    pub fn build(
        &mut self,
        snap: &prodjlink::Snapshot,
        mic: Mic,
        preset: &str,
        cut: &str,
        controls: impl Into<Option<Vec<Control>>>,
        lights: bool,
    ) -> Arc<Model> {
        let mut snap = snap.clone();
        // ! Players are numbered 1-6; anything above is a mixer or a laptop, never a deck to cue from.
        snap.decks.retain(|d| (1..=6).contains(&d.player));
        // The deck picked in the tracker is the show's deck at once: the
        // lane, the cues, the cover and the beat all go to it. The pick is
        // let go when the link sees the mix move on, so the show follows the
        // next transition by itself: for a deck, when the link ranks another
        // deck first than it did at the pick; for the DEVICE deck, when a
        // deck comes on air.
        let on_air: Vec<u8> = snap
            .decks
            .iter()
            .filter(|d| d.on_air)
            .map(|d| d.player)
            .collect();
        if let Some(pick) = self.focus {
            let device = u32::from(pick) == mic::PLAYER;
            let moved = match &self.held {
                None => false,
                Some((_, air)) if device => on_air.iter().any(|p| !air.contains(p)),
                Some((rank, _)) => snap.focus != 0 && snap.focus != *rank,
            };
            if moved {
                (self.focus, self.live, self.held) = (None, false, None);
            } else {
                let rank = self.held.as_ref().map_or(snap.focus, |h| h.0);
                self.held = Some((rank, on_air));
            }
        }
        let focus = self
            .focus
            .filter(|p| snap.decks.iter().any(|d| d.player == *p))
            .unwrap_or(snap.focus);
        snap.focus = focus;
        self.shown = if self.live { mic::PLAYER as u8 } else { focus };
        let deck = snap.decks.iter().find(|d| d.player == focus);
        let track = deck.and_then(|d| d.track.as_ref());
        let key = track.map_or(0, |t| Arc::as_ptr(t) as usize);
        let tempo = |d: &prodjlink::Deck| {
            if d.bpm > 0.0 && d.track_bpm > 0.0 {
                (d.bpm / d.track_bpm) as f32
            } else {
                1.0
            }
        };
        self.air = snap
            .decks
            .iter()
            .find(|d| d.player == snap.focus)
            .and_then(|d| Some((d.track.clone()?, d.position, d.playing, tempo(d))));
        let air = snap.decks.iter().find(|d| d.player == snap.focus);
        self.on_air.2 = air.is_some_and(|d| d.track.is_some());
        if let Some((d, t)) = air.and_then(|d| Some((d, d.track.as_ref()?))) {
            let a = &mut self.on_air;
            if a.0 != Arc::as_ptr(t) as usize {
                a.0 = Arc::as_ptr(t) as usize;
                a.1 = Model {
                    track: track_name(t),
                    grid: t.grid.clone(),
                    duration_ms: t.duration.saturating_mul(1000),
                    ..Default::default()
                };
            }
            a.1.focus = d.player.into();
            a.1.position_ms = d.position;
            a.1.beat = d.beat;
            a.1.playing = d.playing;
            a.1.bpm = d.bpm as f32;
            a.1.tempo = tempo(d);
            a.1.lights = lights;
        }
        let taped = self.live || snap.decks.is_empty();
        let m = Arc::make_mut(&mut self.model);
        if !taped && key != self.track {
            self.track = key;
            m.track = track.map(|t| track_name(t)).unwrap_or_default();
            m.columns = track
                .map(|t| t.waveform.as_chunks::<3>().0.to_vec())
                .unwrap_or_default();
            m.detail = track
                .map(|t| t.detail.as_chunks::<3>().0.to_vec())
                .unwrap_or_default();
            m.grid = track.map(|t| t.grid.clone()).unwrap_or_default();
            m.duration_ms = track.map_or(0, |t| t.duration.saturating_mul(1000));
            m.hot = track
                .map(|t| {
                    t.cues
                        .iter()
                        .map(|c| HotCue {
                            time_ms: c.time,
                            beat: c.beat,
                            hot: c.hot.clone(),
                            name: c.name.clone(),
                            color: c.color.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default();
        }
        m.decks = snap
            .decks
            .iter()
            .map(|d| Deck {
                player: d.player.into(),
                playing: d.playing,
                master: d.master,
                on_air: d.on_air,
                bpm: d.bpm as f32,
                beat_in_bar: d.beat_in_bar.into(),
                // a track loaded that the link cannot name is said to be
                // that, and whose it is: not the same as nothing loaded
                title: match &d.track {
                    Some(t) => t.title.clone(),
                    None if d.track_id != 0 => {
                        format!("(a track from {}: not on the link)", d.source)
                    }
                    None => String::new(),
                },
                artist: d
                    .track
                    .as_ref()
                    .map(|t| t.artist.clone())
                    .unwrap_or_default(),
                key: d.track.as_ref().map(|t| t.key.clone()).unwrap_or_default(),
                mic: false,
            })
            .collect();
        // the microphone's tape is always a deck, in the lane when it is picked,
        // or when it listens and there is no other
        m.decks.push(Deck {
            player: mic::PLAYER,
            // its clock runs whether or not it listens
            playing: true,
            master: false,
            on_air: !snap.decks.iter().any(|d| d.playing),
            bpm: mic.live.bpm,
            beat_in_bar: (mic.live.beat.max(1) - 1) % 4 + 1,
            mic: true,
            title: "DEVICE".into(),
            artist: match mic.source {
                device::Source::Clock => "clock",
                device::Source::Mic => match mic.status {
                    Status::On => "listening",
                    Status::Asked => "starting",
                    Status::Blocked => "not allowed",
                    Status::Off => "off",
                },
            }
            .into(),
            key: String::new(),
        });
        let taped = taped.then_some(mic.live);
        m.live = taped.is_some();
        if let Some(live) = taped {
            if self.track != usize::MAX {
                self.track = usize::MAX;
                m.track = "MIC (live input)".into();
                m.columns = Vec::new();
                m.detail = Vec::new();
                m.hot = Vec::new();
                m.duration_ms = mic::TAPE_MS;
                self.taped = (0, u64::MAX);
            }
            if self.taped.1 != live.grid {
                m.grid = mic::grid(&live);
                // a new tape starts empty
                if live.position_ms < 1000 {
                    m.detail = Vec::new();
                    self.taped.0 = 0;
                }
                self.taped.1 = live.grid;
            }
            m.detail.resize(mic::TAPE_MS as usize * 150 / 1000, [0; 3]);
            self.taped.0 = mic::columns(self.taped.0, mic.columns, &mut m.detail);
            m.tape = self.taped.0 as u32;
            m.tape_grid = live.grid;
            m.focus = mic::PLAYER;
            m.position_ms = live.position_ms;
            m.beat = live.beat;
            m.playing = true;
            m.bpm = live.bpm;
            m.tempo = 1.0;
            return self.finish(preset, cut, controls, lights);
        }
        m.focus = focus.into();
        m.tape = 0;
        m.tape_grid = 0;
        m.position_ms = deck.map_or(0, |d| d.position);
        m.beat = deck.map_or(0, |d| d.beat);
        m.playing = deck.is_some_and(|d| d.playing);
        m.bpm = deck.map_or(0.0, |d| d.bpm as f32);
        m.tempo = deck
            .filter(|d| d.bpm > 0.0 && d.track_bpm > 0.0)
            .map_or(1.0, |d| (d.bpm / d.track_bpm) as f32);
        self.finish(preset, cut, controls, lights)
    }

    /// The part of the model that is the show's, whatever deck is in the lane.
    fn finish(
        &mut self,
        preset: &str,
        cut: &str,
        controls: impl Into<Option<Vec<Control>>>,
        lights: bool,
    ) -> Arc<Model> {
        let m = Arc::make_mut(&mut self.model);
        if m.preset != preset {
            m.preset = preset.to_owned();
        }
        if m.cut != cut {
            m.cut = cut.to_owned();
        }
        if let Some(controls) = controls.into().filter(|c| *c != m.controls) {
            m.controls = controls;
        }
        if m.lights != lights {
            m.lights = lights;
        }
        if m.battery != self.battery {
            m.battery = self.battery;
        }
        self.model.clone()
    }
}

/// A track's stable name: its cues are kept under it.
fn track_name(t: &prodjlink::Track) -> String {
    format!("{} - {} [{}]", t.artist, t.title, t.duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artist: &str, duration: u32) -> Arc<prodjlink::Track> {
        Arc::new(prodjlink::Track {
            title: title.into(),
            artist: artist.into(),
            duration,
            grid: vec![0, 500, 1000, 1500],
            waveform: vec![1, 2, 3, 4, 5, 6],
            detail: vec![9, 9, 9],
            detail_rate: 150,
            cues: vec![prodjlink::analysis::Cue {
                time: 1000,
                beat: 3,
                hot: "A".into(),
                name: "cue".into(),
                color: "#ff0000".into(),
                end: 0,
            }],
            ..Default::default()
        })
    }

    fn deck(player: u8, t: &Arc<prodjlink::Track>, playing: bool) -> prodjlink::Deck {
        prodjlink::Deck {
            player,
            playing,
            on_air: true,
            bpm: 120.0,
            track_bpm: 120.0,
            position: 2500,
            beat: 6,
            beat_in_bar: 2,
            track: Some(t.clone()),
            ..Default::default()
        }
    }

    fn snapshot(decks: Vec<prodjlink::Deck>, focus: u8) -> prodjlink::Snapshot {
        prodjlink::Snapshot {
            decks,
            focus,
            devices: vec![],
        }
    }

    fn mic_live(on: bool) -> Live {
        Live {
            bpm: 120.0,
            position_ms: 2500,
            beat: 6,
            grid: 0,
            anchor: 60.0,
            on,
        }
    }

    fn mic(on: bool, status: Status) -> Mic<'static> {
        Mic {
            live: mic_live(on),
            status,
            source: device::Source::Mic,
            columns: &[],
        }
    }

    #[test]
    fn the_model_carries_the_battery_as_last_read() {
        let mut b = Builder::new(vec![], vec![]);
        let build = |b: &mut Builder| {
            b.build(
                &snapshot(vec![], 0),
                mic(false, Status::Off),
                "",
                "",
                vec![],
                false,
            )
        };
        assert_eq!(build(&mut b).battery, None);
        let read = Some(Battery {
            percent: 72,
            charging: false,
        });
        b.set_battery(read);
        assert_eq!(build(&mut b).battery, read);
        b.set_battery(None);
        assert_eq!(build(&mut b).battery, None);
    }

    #[test]
    fn the_lane_shows_the_focused_deck() {
        let t1 = track("One", "A", 200);
        let t2 = track("Two", "B", 300);
        let mut b = Builder::new(vec![], vec![]);
        let m = b.build(
            &snapshot(vec![deck(1, &t1, true), deck(2, &t2, false)], 1),
            mic(false, Status::Off),
            "preset",
            "cut",
            vec![],
            false,
        );
        assert_eq!(m.track, "A - One [200]");
        assert_eq!(m.focus, 1);
        assert_eq!(m.duration_ms, 200_000);
        assert_eq!(m.columns, vec![[1, 2, 3], [4, 5, 6]]);
        assert_eq!(m.grid, vec![0, 500, 1000, 1500]);
        assert_eq!(m.hot.len(), 1);
        assert_eq!(m.hot[0].hot, "A");
        assert_eq!(m.position_ms, 2500);
        assert_eq!(m.beat, 6);
        assert!(m.playing);
        assert_eq!(m.bpm, 120.0);
        assert_eq!(m.tempo, 1.0);
        // both decks are listed, with the mic always seventh
        assert_eq!(m.decks.len(), 3);
        assert_eq!(m.decks[0].player, 1);
        assert_eq!(m.decks[1].player, 2);
    }

    #[test]
    fn the_deck_picked_in_the_tracker_is_the_shows_deck() {
        let t1 = track("One", "A", 200);
        let t2 = track("Two", "B", 300);
        let mut b = Builder::new(vec![], vec![]);
        // the link ranks deck 1 first; deck 2 is picked in the tracker
        b.focus(2);
        let decks = || vec![deck(1, &t1, true), deck(2, &t2, true)];
        let m = b.build(
            &snapshot(decks(), 1),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(m.track, "B - Two [300]", "the lane shows deck 2");
        assert_eq!(b.shown(), 2);
        let air = b.on_air().expect("a deck is on air");
        assert_eq!(air.track, "B - Two [300]", "and the cues fire on it");
        assert_eq!(air.focus, 2);
        // the pick holds while the link's own choice stays where it was
        b.build(
            &snapshot(decks(), 1),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(b.shown(), 2);
        // the link sees the mix move on: the show follows it again
        b.build(
            &snapshot(decks(), 2),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        b.build(
            &snapshot(decks(), 1),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(b.shown(), 1, "the pick was let go at the transition");
    }

    #[test]
    fn a_deck_coming_on_air_takes_the_show_from_the_device_deck() {
        let t1 = track("One", "A", 200);
        let mut b = Builder::new(vec![], vec![]);
        b.focus(mic::PLAYER);
        let mut stopped = deck(1, &t1, false);
        stopped.on_air = false;
        b.build(
            &snapshot(vec![stopped.clone()], 1),
            mic(true, Status::On),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(u32::from(b.shown()), mic::PLAYER);
        b.build(
            &snapshot(vec![stopped], 1),
            mic(true, Status::On),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(
            u32::from(b.shown()),
            mic::PLAYER,
            "it holds while no deck plays"
        );
        let m = b.build(
            &snapshot(vec![deck(1, &t1, true)], 1),
            mic(true, Status::On),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(b.shown(), 1, "a deck came on air");
        assert!(!m.live);
        let air = b.on_air().expect("a deck is on air");
        assert_eq!(air.focus, 1);
        assert_eq!(air.position_ms, 2500);
        assert!(air.playing);
        assert_eq!(air.bpm, 120.0);
    }

    #[test]
    fn no_deck_on_air_is_none() {
        let mut b = Builder::new(vec![], vec![]);
        let _ = b.build(
            &snapshot(vec![], 0),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert!(b.on_air().is_none());
    }

    #[test]
    fn a_track_switch_reloads_the_lane() {
        let t1 = track("One", "A", 200);
        let t2 = track("Two", "B", 300);
        let mut b = Builder::new(vec![], vec![]);
        let m1 = b.build(
            &snapshot(vec![deck(1, &t1, true)], 1),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(m1.track, "A - One [200]");
        assert_eq!(m1.duration_ms, 200_000);
        // the same player now plays another track
        let m2 = b.build(
            &snapshot(vec![deck(1, &t2, true)], 1),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(m2.track, "B - Two [300]");
        assert_eq!(m2.duration_ms, 300_000);
        // no deck at all: the lane is the microphone's clock, listening or not,
        // so cues can still be laid on its grid
        let m3 = b.build(
            &snapshot(vec![], 1),
            mic(false, Status::Off),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(m3.track, "MIC (live input)");
        assert_eq!(m3.columns.len(), 0);
    }

    #[test]
    fn the_mic_tape_is_a_lane() {
        let t1 = track("One", "A", 200);
        let mut b = Builder::new(vec![], vec![]);
        b.focus(mic::PLAYER);
        let m = b.build(
            &snapshot(vec![deck(1, &t1, true)], 1),
            mic(true, Status::On),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(m.track, "MIC (live input)");
        assert_eq!(m.focus, mic::PLAYER);
        assert!(m.live);
        assert_eq!(m.duration_ms, mic::TAPE_MS);
        assert_eq!(m.position_ms, 2500);
        assert_eq!(m.tempo, 1.0);
        let mic_deck = m.decks.iter().find(|d| d.player == mic::PLAYER).unwrap();
        assert_eq!(mic_deck.title, "DEVICE");
        assert_eq!(mic_deck.artist, "listening");
    }

    #[test]
    fn the_mic_tape_takes_the_lane_with_no_decks() {
        let mut b = Builder::new(vec![], vec![]);
        let m = b.build(
            &snapshot(vec![], 0),
            mic(true, Status::On),
            "p",
            "c",
            vec![],
            false,
        );
        assert_eq!(m.track, "MIC (live input)");
        assert!(m.live);
        assert_eq!(m.focus, mic::PLAYER);
    }

    #[test]
    fn the_device_names_its_source() {
        let mut b = Builder::new(vec![], vec![]);
        b.focus(mic::PLAYER);
        let clock = b.build(
            &snapshot(vec![], 0),
            Mic {
                live: mic_live(false),
                status: Status::Off,
                source: device::Source::Clock,
                columns: &[],
            },
            "p",
            "c",
            vec![],
            false,
        );
        let deck = clock
            .decks
            .iter()
            .find(|d| d.player == mic::PLAYER)
            .unwrap();
        assert_eq!(deck.title, "DEVICE");
        assert_eq!(deck.artist, "clock");
        let mic = b.build(
            &snapshot(vec![], 0),
            Mic {
                live: mic_live(true),
                status: Status::On,
                source: device::Source::Mic,
                columns: &[],
            },
            "p",
            "c",
            vec![],
            false,
        );
        let deck = mic.decks.iter().find(|d| d.player == mic::PLAYER).unwrap();
        assert_eq!(deck.artist, "listening");
    }

    #[test]
    fn the_mic_status_names_the_tape() {
        let mut b = Builder::new(vec![], vec![]);
        b.focus(mic::PLAYER);
        for (status, name) in [
            (Status::On, "listening"),
            (Status::Asked, "starting"),
            (Status::Blocked, "not allowed"),
            (Status::Off, "off"),
        ] {
            let m = b.build(
                &snapshot(vec![], 0),
                mic(true, status),
                "p",
                "c",
                vec![],
                false,
            );
            let mic_deck = m.decks.iter().find(|d| d.player == mic::PLAYER).unwrap();
            assert_eq!(mic_deck.artist, name);
        }
    }
}
