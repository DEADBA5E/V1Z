//! The microphone tape's pure math: where the tape is, its beat grid, and how
//! nudging, tapping and joining the tape move them. The android crate keeps the
//! one global tape, the gain, the clock and the JNI surface; this is the part a
//! host can test, with the clock passed in.

use crate::spectrum::Analyzer;
use std::collections::VecDeque;

pub const RATE: u32 = 48_000;
/// The tracker's detailed waveform has about 150 columns a second.
const COLUMN: usize = RATE as usize / 150;
/// The tape's length. At its end it starts over.
pub const TAPE_MS: u32 = 15 * 60 * 1000;
const COLUMNS: usize = TAPE_MS as usize * 150 / 1000;
/// The newest samples kept for the renderer's window.
const RECENT: usize = 4096;
/// The player number the tape has among the decks: the real ones are 1 to 6.
pub const PLAYER: u32 = 7;
const BPM: (f32, f32) = (60.0, 200.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Off,
    /// Wanted, and not recording yet.
    Asked,
    On,
    /// Android has not allowed it.
    Blocked,
}

/// What the tracker draws of the tape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    pub bpm: f32,
    pub position_ms: u32,
    /// 1-based, counted from the anchor.
    pub beat: u32,
    /// Changes when the grid has to be laid again.
    pub grid: u64,
    pub anchor: f64,
    /// Listening. Off, the tape's clock and grid still run (cues can be laid
    /// ahead and fire); only the wave stops being drawn.
    pub on: bool,
}

/// The tape, listening or not, at `position_ms` on the caller's clock.
pub fn live(bpm: f32, anchor: f64, position_ms: f64, on: bool, grid: u64) -> Live {
    let period = 60_000.0 / f64::from(bpm);
    Live {
        on,
        bpm,
        position_ms: position_ms as u32,
        beat: ((position_ms - anchor) / period).floor().max(0.0) as u32 + 1,
        grid,
        anchor,
    }
}

/// The time of every beat on the tape, in ms.
pub fn grid(live: &Live) -> Vec<u32> {
    let period = 60_000.0 / f64::from(live.bpm);
    let first = live.anchor.rem_euclid(period);
    (0..)
        .map(|k| first + f64::from(k) * period)
        .take_while(|t| *t < f64::from(TAPE_MS))
        .map(|t| t as u32)
        .collect()
}

/// Fractional beats since the anchor at `position_ms`.
pub fn beats(bpm: f32, anchor: f64, position_ms: f64) -> f64 {
    (position_ms - anchor) / (60_000.0 / f64::from(bpm))
}

/// Nudge the tempo by `by` bpm, keeping the beat under the playhead: the new
/// anchor is chosen so the beat that was under `position_ms` stays there.
pub fn nudge(bpm: f32, anchor: f64, position_ms: f64, by: f32) -> (f32, f64) {
    let was = 60_000.0 / f64::from(bpm);
    let beats = ((position_ms - anchor) / was).floor();
    let held = anchor + beats * was;
    let mut bpm = ((bpm + by) * 10.0).round() / 10.0;
    bpm = bpm.clamp(BPM.0, BPM.1);
    let anchor = held - beats * 60_000.0 / f64::from(bpm);
    (bpm, anchor)
}

/// The tempo from the spacing of `taps` (which ends in the newest tap): the
/// average spacing of the taps kept. One tap keeps the tempo it had (`bpm`).
pub fn tap(taps: &[f64], bpm: f32) -> f32 {
    let bpm = if let [first, .., last] = taps {
        let beat_ms = (*last - *first) / (taps.len() - 1) as f64;
        (((60_000.0 / beat_ms) * 10.0).round() / 10.0) as f32
    } else {
        bpm
    };
    bpm.clamp(BPM.0, BPM.1)
}

/// Where beat 1 lands on the next tape after a join at `position_ms` (the wrap
/// at 15 minutes): the grid keeps its phase, so the beat that was about to
/// fall still falls on the new tape.
pub fn join_anchor(bpm: f32, anchor: f64, position_ms: f64) -> f64 {
    let period = 60_000.0 / f64::from(bpm);
    (anchor - position_ms).rem_euclid(period)
}

/// Copy the columns the tape has gained since `have` of them were taken.
pub fn columns(have: usize, source: &[[u8; 3]], into: &mut [[u8; 3]]) -> usize {
    let to = source.len().min(into.len());
    if have < to {
        into[have..to].copy_from_slice(&source[have..to]);
    }
    to
}

/// How fast the resting level is followed: about 5 Hz at 48 kHz, under any bass.
const REST: f32 = 0.00065;

/// The microphone tape's own state, with the clock passed in. The android
/// crate holds one of these behind a mutex and feeds it the wall clock.
#[derive(Debug)]
pub struct Tape {
    pub status: Status,
    pub recent: VecDeque<i16>,
    /// The FFT plan the scene's spectrum is computed with.
    pub analyzer: Analyzer,
    /// One column per 1/150 s since the tape began: low, mid and high.
    pub columns: Vec<[u8; 3]>,
    /// Where the tape began, on the caller's clock, in ms.
    pub began: Option<f64>,
    /// The column being filled: its peaks, its samples so far.
    pub peak: [f32; 3],
    pub filled: usize,
    /// Where the microphone rests: not zero on every device, and not a sound.
    pub rest: Option<f32>,
    /// The band filters' memory.
    pub low: f32,
    pub high: f32,
    pub bpm: f32,
    /// Where beat 1 is on the tape, in ms.
    pub anchor: f64,
    /// Tap times, in ms, most recent last.
    pub taps: Vec<f64>,
    /// Counts every change of tempo or anchor, and every new tape.
    pub grid: u64,
}

impl Default for Tape {
    fn default() -> Self {
        Self {
            status: Status::Off,
            recent: VecDeque::with_capacity(RECENT),
            analyzer: Analyzer::new(),
            columns: Vec::new(),
            began: None,
            peak: [0.0; 3],
            filled: 0,
            rest: None,
            low: 0.0,
            high: 0.0,
            bpm: 120.0,
            anchor: 0.0,
            taps: Vec::new(),
            grid: 0,
        }
    }
}

impl Tape {
    /// Where the tape is, in ms: by the clock, so it runs smoothly between blocks.
    pub fn position(&self, now_ms: f64) -> f64 {
        self.began.map_or(0.0, |at| now_ms - at)
    }

    /// The tape, listening or not: the deck is always there.
    pub fn live(&self, now_ms: f64) -> Live {
        let position = self.position(now_ms);
        let period = 60_000.0 / f64::from(self.bpm);
        Live {
            on: self.status == Status::On,
            bpm: self.bpm,
            position_ms: position as u32,
            beat: ((position - self.anchor) / period).floor().max(0.0) as u32 + 1,
            grid: self.grid,
            anchor: self.anchor,
        }
    }

    /// Turn the microphone on or off. Returns whether the wanted flag should
    /// be raised (a real change, or the first ask).
    pub fn want(&mut self, on: bool, now_ms: f64) -> bool {
        // asked again while it is on (a second tracker's switch): nothing to do
        if on && self.status != Status::Off {
            return false;
        }
        if on {
            // a new tape; the grid keeps its phase across the join
            self.anchor = join_anchor(self.bpm, self.anchor, self.position(now_ms));
            self.columns.clear();
            self.began = None;
            self.grid += 1;
        }
        // off: the clock runs on, and nothing more is drawn on the tape
        self.status = if on { Status::Asked } else { Status::Off };
        true
    }

    /// Keep the clock running while nothing is heard: start it, and at the
    /// tape's 15-minute end start a new one, the grid keeping its phase.
    pub fn run(&mut self, now_ms: f64) {
        if self.status != Status::Off {
            return;
        }
        if self.began.is_none() || self.position(now_ms) >= f64::from(TAPE_MS) {
            self.anchor = join_anchor(self.bpm, self.anchor, self.position(now_ms));
            self.began = Some(now_ms);
            self.columns.clear();
            self.grid += 1;
        }
    }

    /// The scene's spectrum: the recent samples through the FFT, in log-spaced
    /// bins 0..1. Zero when nothing has been heard yet.
    pub fn spectrum(&mut self) -> [f32; scene::spectrum::BINS] {
        let recent: Vec<i16> = self.recent.iter().copied().collect();
        self.analyzer.bins(&recent)
    }

    /// Set the tempo, keeping the beat under the playhead.
    pub fn set_bpm(&mut self, bpm: f32, now_ms: f64) {
        self.nudge(bpm - self.bpm, now_ms);
    }

    /// Android reports the recording state: `1` on, `-1` blocked, else asked.
    pub fn state(&mut self, state: i32) {
        self.status = match (state, self.status) {
            (_, Status::Off) => Status::Off,
            (1, _) => Status::On,
            (-1, _) => Status::Blocked,
            _ => Status::Asked,
        }
    }

    /// Nudge the tempo by `by` bpm, keeping the beat under the playhead.
    pub fn nudge(&mut self, by: f32, now_ms: f64) {
        let position = self.position(now_ms);
        (self.bpm, self.anchor) = nudge(self.bpm, self.anchor, position, by);
        self.grid += 1;
    }

    /// A tap on the beat.
    pub fn tap(&mut self, now_ms: f64) {
        if self.taps.last().is_some_and(|last| now_ms - *last > 2000.0) {
            self.taps.clear();
        }
        self.taps.push(now_ms);
        if self.taps.len() > 8 {
            self.taps.remove(0);
        }
        let position = self.position(now_ms);
        self.bpm = tap(&self.taps, self.bpm);
        self.anchor = position;
        self.grid += 1;
    }

    /// Feed `samples` (interleaved i16) heard at `now_ms`, with the band gain
    /// `boost` already applied. Wraps to a new tape at the 15-minute end,
    /// keeping the grid's phase.
    pub fn hear(&mut self, samples: &[i16], boost: f32, now_ms: f64) {
        if self.began.is_none() || self.columns.len() >= COLUMNS {
            // a new tape; the grid keeps its phase across the join
            let position = self.position(now_ms);
            self.anchor = join_anchor(self.bpm, self.anchor, position);
            self.began = Some(now_ms);
            self.columns.clear();
            self.grid += 1;
        }
        for &s in samples {
            let heard = f32::from(s);
            let rest = self.rest.get_or_insert(heard);
            *rest += REST * (heard - *rest);
            let s = (heard - *rest) as i16;
            if self.recent.len() == RECENT {
                self.recent.pop_front();
            }
            self.recent.push_back(s);
            // three bands by two one-pole filters: under ~200 Hz, over ~4 kHz, between
            let x = f32::from(s) / 32768.0 * boost;
            self.low += 0.026 * (x - self.low);
            self.high += 0.41 * (x - self.high);
            let high = x - self.high;
            let mid = self.high - self.low;
            for (peak, v) in self.peak.iter_mut().zip([self.low, mid, high]) {
                *peak = peak.max(v.abs());
            }
            self.filled += 1;
            if self.filled == COLUMN {
                // a room is quiet next to a line: lift it, and keep the bands apart
                let lift = |v: f32, by: f32| ((v * by).sqrt().min(1.0) * 255.0) as u8;
                self.columns.push([
                    lift(self.peak[0], 6.0),
                    lift(self.peak[1], 8.0),
                    lift(self.peak[2], 12.0),
                ]);
                self.peak = [0.0; 3];
                self.filled = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_runs_listening_or_not() {
        let mut t = Tape::default();
        assert_eq!(t.position(0.0), 0.0);
        // off and never heard: the clock starts when it is first run
        t.run(1000.0);
        assert_eq!(t.position(2500.0), 1500.0);
        // at the tape's end a new one starts, the beat still on the grid
        let period = 60_000.0 / f64::from(t.bpm);
        let end = 1000.0 + f64::from(TAPE_MS) + 123.0;
        let before = (t.position(end) - t.anchor).rem_euclid(period);
        t.run(end);
        assert!(t.position(end) < 1.0);
        let after = (t.position(end) - t.anchor).rem_euclid(period);
        assert!((before - after).abs() < 1e-6 || (before - after).abs() > period - 1e-6);
        // the tempo is set outright, the beat under the playhead kept
        t.set_bpm(140.0, end + 400.0);
        assert_eq!(t.bpm, 140.0);
    }

    #[test]
    fn grid_covers_the_tape() {
        let l = live(120.0, 0.0, 0.0, true, 0);
        let g = grid(&l);
        assert_eq!(g[0], 0);
        assert_eq!(g[1], 500);
        assert!(g.last().copied().unwrap() < TAPE_MS);
        // 60 bpm: 1000 ms beats, 900 of them before 15 minutes
        let l60 = live(60.0, 0.0, 0.0, true, 0);
        assert_eq!(grid(&l60).len(), 900);
        // the anchor shifts every beat, in phase
        let l30 = live(60.0, 250.0, 0.0, true, 0);
        assert_eq!(grid(&l30)[0], 250);
        assert_eq!(grid(&l30)[1], 1250);
    }

    #[test]
    fn beats_are_fractional() {
        assert_eq!(beats(120.0, 0.0, 0.0), 0.0);
        assert_eq!(beats(120.0, 0.0, 500.0), 1.0);
        assert!((beats(120.0, 0.0, 750.0) - 1.5).abs() < 1e-9);
        assert!((beats(120.0, 60.0, 560.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn nudge_keeps_the_beat_under_the_playhead() {
        // 120 bpm, beat 1 at 0: at 2500 ms the playhead is on beat 6 (2500).
        let (bpm, anchor) = nudge(120.0, 0.0, 2500.0, 0.5);
        assert!((bpm - 120.5).abs() < 0.001);
        // the beat that was under the playhead is still exactly there
        let period = 60_000.0 / f64::from(bpm);
        let k = ((2500.0 - anchor) / period).round();
        assert!((anchor + k * period - 2500.0).abs() < 1e-6);
        // and the anchor is the held beat minus its new offset
        assert!((anchor - (2500.0 - 5.0 * period)).abs() < 1e-6);
    }

    #[test]
    fn nudge_clamps_to_the_bpm_range() {
        let (bpm, _) = nudge(60.0, 0.0, 0.0, -100.0);
        assert_eq!(bpm, 60.0);
        let (bpm, _) = nudge(200.0, 0.0, 0.0, 100.0);
        assert_eq!(bpm, 200.0);
    }

    #[test]
    fn tap_sets_the_tempo() {
        // two taps 500 ms apart are 120 bpm
        assert!((tap(&[0.0, 500.0], 200.0) - 120.0).abs() < 0.001);
        // one tap keeps the tempo it had
        assert_eq!(tap(&[500.0], 200.0), 200.0);
        // three taps 500 ms apart still average 500 ms
        assert!((tap(&[0.0, 500.0, 1000.0], 120.0) - 120.0).abs() < 0.001);
        // a very slow pair clamps into the range
        assert_eq!(tap(&[0.0, 5000.0], 120.0), 60.0);
    }

    #[test]
    fn a_tap_moves_the_anchor_to_the_playhead() {
        let mut t = Tape {
            began: Some(1000.0),
            ..Default::default()
        };
        t.tap(2500.0);
        assert_eq!(t.anchor, 1500.0, "the tape's position, not the wall clock");
        assert_eq!(t.grid, 1);
    }

    #[test]
    fn taps_clear_after_a_two_second_gap() {
        let mut t = Tape {
            began: Some(0.0),
            ..Default::default()
        };
        t.tap(0.0);
        t.tap(500.0);
        assert_eq!(t.taps.len(), 2);
        t.tap(3000.0); // more than 2 s later: starts a fresh sequence
        assert_eq!(t.taps, vec![3000.0]);
    }

    #[test]
    fn the_wrap_keeps_the_grid_phase() {
        // beat 1 at 60 ms, 120 bpm (500 ms): joining at 35 000 ms, the phase
        // of 60 ms off the beat is kept on the new tape.
        let anchor = join_anchor(120.0, 60.0, 35_000.0);
        assert!((anchor - 60.0).abs() < 1e-6);
        // a join mid-beat keeps that same offset into the beat
        let anchor = join_anchor(120.0, 60.0, 35_250.0);
        assert!((anchor - 310.0).abs() < 1e-6);
    }

    #[test]
    fn want_transitions() {
        let mut t = Tape::default();
        assert_eq!(t.status, Status::Off);
        assert!(t.want(true, 0.0));
        assert_eq!(t.status, Status::Asked);
        assert_eq!(t.grid, 1);
        // asked again while asked: nothing
        assert!(!t.want(true, 0.0));
        assert_eq!(t.status, Status::Asked);
        // Android says it is recording
        t.state(1);
        assert_eq!(t.status, Status::On);
        // a second tracker's switch while on: nothing
        assert!(!t.want(true, 1000.0));
        assert_eq!(t.status, Status::On);
        // it has been hearing: the tape began
        t.began = Some(0.0);
        // off: the clock runs on
        assert!(t.want(false, 2500.0));
        assert_eq!(t.status, Status::Off);
        assert_eq!(t.position(4000.0), 4000.0);
        // on again: a new tape
        assert!(t.want(true, 3000.0));
        assert_eq!(t.status, Status::Asked);
        assert_eq!(t.began, None);
        assert_eq!(t.grid, 2);
    }

    #[test]
    fn blocked_then_off_then_on() {
        let mut t = Tape::default();
        t.want(true, 0.0);
        t.state(-1);
        assert_eq!(t.status, Status::Blocked);
        // a refused permission is not re-asked in a loop
        assert!(!t.want(true, 0.0));
        assert_eq!(t.status, Status::Blocked);
        t.want(false, 0.0);
        assert_eq!(t.status, Status::Off);
        assert!(t.want(true, 0.0));
        assert_eq!(t.status, Status::Asked);
    }

    #[test]
    fn a_stuck_microphone_is_silent_and_bass_on_an_offset_is_kept() {
        let mut stuck = Tape::default();
        stuck.hear(&[-21430; 9600], 1.0, 0.0);
        assert!(stuck.columns.iter().all(|c| *c == [0, 0, 0]));

        let bass = |offset: f32| -> Vec<i16> {
            (0..48_000).map(|i| (offset + 6000.0 * (i as f32 * std::f32::consts::TAU * 50.0 / 48_000.0).sin()) as i16).collect()
        };
        let (mut centred, mut offset) = (Tape::default(), Tape::default());
        centred.hear(&bass(0.0), 1.0, 0.0);
        offset.hear(&bass(-21430.0), 1.0, 0.0);
        let low = |t: &Tape| t.columns[75..].iter().map(|c| c[0]).max().unwrap();
        assert!(low(&centred) > 200);
        assert!(low(&centred).abs_diff(low(&offset)) <= 2);
    }

    #[test]
    fn hearing_wraps_at_fifteen_minutes() {
        let mut t = Tape {
            bpm: 120.0,
            anchor: 60.0,
            ..Default::default()
        };
        t.want(true, 0.0);
        t.state(1);
        t.began = Some(0.0);
        // the tape is full
        t.columns = vec![[0; 3]; COLUMNS];
        let grid = t.grid;
        // the next block wraps: a new tape, the phase kept, the grid counted
        t.hear(&[0i16; 4], 1.0, 0.0);
        assert!(t.columns.len() < COLUMNS);
        assert_eq!(t.grid, grid + 1);
        assert!((t.anchor - 60.0).abs() < 1e-6);
    }

    #[test]
    fn columns_copies_only_what_is_new() {
        let source = [[1, 1, 1], [2, 2, 2], [3, 3, 3]];
        let mut into = [[0; 3]; 5];
        assert_eq!(columns(0, &source, &mut into), 3);
        assert_eq!(&into[..3], &source);
        // from an earlier position, only the tail is copied
        let mut into2 = [[9; 3]; 5];
        assert_eq!(columns(2, &source, &mut into2), 3);
        assert_eq!(&into2[..2], &[[9; 3], [9; 3]]);
        assert_eq!(into2[2], [3, 3, 3]);
        // a shorter destination stops at its end
        let mut into3 = [[0; 3]; 2];
        assert_eq!(columns(0, &source, &mut into3), 2);
        assert_eq!(&into3, &[[1, 1, 1], [2, 2, 2]]);
    }
}
