//! The pure part of the tracker: grid math, snapping, playhead smoothing,
//! crossing detection and the waveform column look. No egui in here.

use crate::HotCue;

/// How long the playhead coasts on its own after the last position update.
pub const COAST_S: f64 = 1.0;
/// A forward step longer than this many beats is a jump: nothing in it fires.
pub const JUMP_BEATS: f64 = 2.0;
/// A wall-clock step at least this long is a stall (the render loop was
/// blocked), not a normal frame: the deck played through it, so the cues
/// crossed inside it fire late, once.
pub const STALL_S: f64 = 0.2;
/// The grid anchor only moves when a new reading disagrees by more than this.
pub const ANCHOR_TOL_MS: f64 = 4.0;

/// The beat grid of one track, in track time.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Time of beat 1, in track ms (can be slightly negative).
    pub anchor_ms: f64,
    /// Length of one beat, in track ms: exact for a straight grid, the mean
    /// for a per-beat one. Used for the jump threshold, the default zoom and
    /// the spacing past the ends of a per-beat grid.
    pub beat_ms: f64,
    /// The time of each beat in ms, beat 1 first, when the deck sent a real
    /// grid (uneven: a tempo change or a multi-segment rekordbox grid).
    /// Empty: a straight grid from `anchor_ms` and `beat_ms`.
    pub beats: Vec<f64>,
}

impl Grid {
    /// A straight grid: every beat `beat_ms` long, beat 1 at `anchor_ms`.
    pub fn straight(anchor_ms: f64, beat_ms: f64) -> Self {
        Self {
            anchor_ms,
            beat_ms,
            beats: Vec::new(),
        }
    }

    /// Move the whole grid by `ms`: the anchor and every per-beat time, so
    /// the track's delay shifts the lines, the snapping and the cues alike.
    pub fn shift(&mut self, ms: f64) {
        self.anchor_ms += ms;
        for b in &mut self.beats {
            *b += ms;
        }
    }

    /// Track time of a 1-based beat.
    pub fn time_of(&self, beat: u32) -> f64 {
        if beat > 0 {
            if let Some(&t) = self.beats.get(beat as usize - 1) {
                return t;
            }
        }
        self.anchor_ms + (f64::from(beat) - 1.0) * self.beat_ms
    }

    /// Fractional 1-based beat at a track time (beat 1 starts at 1.0).
    pub fn beat_at(&self, ms: f64) -> f64 {
        if self.beats.is_empty() {
            return (ms - self.anchor_ms) / self.beat_ms + 1.0;
        }
        // The last beat that starts at or before `ms`.
        let idx = self.beats.partition_point(|&t| t <= ms);
        if idx == 0 {
            // before beat 1: back off from it at the mean spacing
            return 1.0 + (ms - self.beats[0]) / self.beat_ms;
        }
        if idx >= self.beats.len() {
            // past the last beat: carry on at the mean spacing
            let last = self.beats[self.beats.len() - 1];
            return self.beats.len() as f64 + (ms - last) / self.beat_ms;
        }
        let (prev, next) = (self.beats[idx - 1], self.beats[idx]);
        let frac = if next > prev {
            (ms - prev) / (next - prev)
        } else {
            0.0
        };
        idx as f64 + frac
    }

    /// The nearest beat to a track time, never below beat 1 and never past the
    /// last beat that starts inside `duration_ms` (0 = no upper bound).
    pub fn snap(&self, ms: f64, duration_ms: u32) -> u32 {
        let mut beat = self.beat_at(ms).round().max(1.0);
        if duration_ms > 0 {
            let last = self.beat_at(f64::from(duration_ms)).floor().max(1.0);
            beat = beat.min(last);
        }
        beat as u32
    }

    /// 1-based bar and beat-in-bar (4/4) of a beat.
    pub fn bar_of(beat: u32) -> (u32, u32) {
        let b = beat.max(1) - 1;
        (b / 4 + 1, b % 4 + 1)
    }
}

/// Beat length in track ms from the effective bpm and the playback rate.
pub fn beat_ms(bpm: f32, tempo: f32) -> Option<f64> {
    let tempo = if tempo > 0.0 { tempo } else { 1.0 };
    let track_bpm = f64::from(bpm) / f64::from(tempo);
    (track_bpm.is_finite() && track_bpm > 20.0).then_some(60_000.0 / track_bpm)
}

/// Beat length from two rekordbox cues that know their beats (the furthest
/// apart): exact where the bpm/tempo quotient is only rounded.
pub fn beat_ms_from_hot(hot: &[HotCue]) -> Option<f64> {
    let known = || hot.iter().filter(|c| c.beat > 0);
    let first = known().min_by_key(|c| c.beat)?;
    let last = known().max_by_key(|c| c.beat)?;
    if last.beat - first.beat < 4 || last.time_ms <= first.time_ms {
        return None;
    }
    let ms = f64::from(last.time_ms - first.time_ms) / f64::from(last.beat - first.beat);
    (200.0..3000.0).contains(&ms).then_some(ms)
}

/// Keep the held beat length while a new reading agrees with it to rounding,
/// so pitch-fader noise in bpm/tempo does not breathe the grid.
pub fn hold_beat_ms(held: Option<f64>, seen: f64) -> f64 {
    match held {
        Some(h) if ((seen - h) / h).abs() < 0.0005 => h,
        _ => seen,
    }
}

/// Beat 1 from a rekordbox cue that knows its beat: exact, so preferred.
pub fn anchor_from_hot(hot: &[HotCue], beat_ms: f64) -> Option<f64> {
    hot.iter()
        .find(|c| c.beat > 0)
        .map(|c| f64::from(c.time_ms) - (f64::from(c.beat) - 1.0) * beat_ms)
}

/// Beat 1 from the playhead: `position - (beat-1) * beat_ms`. The position is
/// somewhere inside the beat, so this reads late by up to one beat.
pub fn anchor_from_head(position_ms: u32, beat: u32, beat_ms: f64) -> Option<f64> {
    (beat > 0).then(|| f64::from(position_ms) - (f64::from(beat) - 1.0) * beat_ms)
}

/// Hold the anchor steady against playhead readings. A reading is late by
/// `0..beat_ms`, so the earliest one seen is the best: move down when a reading
/// is earlier, start over when one cannot belong to the held grid at all.
pub fn hold_anchor(held: Option<f64>, seen: f64, beat_ms: f64) -> f64 {
    match held {
        None => seen,
        Some(h) if seen < h - ANCHOR_TOL_MS => seen,
        Some(h) if seen > h + beat_ms + ANCHOR_TOL_MS => seen,
        Some(h) => h,
    }
}

/// Did the playhead cross `cue_ms` going from `prev` to `cur`? Backwards never
/// fires (and so re-arms); a forward step over `max_jump_ms` is a seek, so
/// nothing in it fires — unless `stalled` (the wall clock also jumped): then
/// the deck played through, and the cues inside fire late, once.
pub fn crossed(prev_ms: f64, cur_ms: f64, cue_ms: f64, max_jump_ms: f64, stalled: bool) -> bool {
    if cur_ms <= prev_ms || prev_ms >= cue_ms || cue_ms > cur_ms {
        return false;
    }
    stalled || cur_ms - prev_ms <= max_jump_ms
}

/// The playhead between the deck's reports. It runs at the deck's tempo on
/// our own clock and is only ever *steered* toward the reports: each one's
/// disagreement is averaged with the ones before (a report's arrival time is
/// noisy by a frame or two) and closed by running a few percent fast or slow.
/// The picture never steps unless the deck really jumped.
#[derive(Clone, Copy, Debug, Default)]
pub struct Playhead {
    base_ms: f64,
    base_t: f64,
    heard_t: f64,
    tempo: f64,
    /// The change of rate that is closing the disagreement.
    trim: f64,
    /// The disagreement with the deck, averaged over its last reports, in ms.
    err: f64,
    playing: bool,
    sample: Option<(u32, bool)>,
}

/// A disagreement this large is a jump on the deck, not jitter: follow it at once.
const SEEK_MS: f64 = 250.0;
/// How long the averaged disagreement takes to close, in seconds.
const CLOSE_S: f64 = 1.0;
/// The most the playhead runs fast or slow to close it: too little to see.
const TRIM_MAX: f64 = 0.04;
/// The weight of a new report in the average.
const HEED: f64 = 0.25;
/// How long a correction runs with no new report.
const GLIDE_S: f64 = 1.0;

impl Playhead {
    /// Give it the latest reading every frame; only a changed one counts.
    pub fn feed(&mut self, position_ms: u32, playing: bool, tempo: f32, now: f64) {
        let tempo = if tempo > 0.0 { f64::from(tempo) } else { 1.0 };
        if self.sample == Some((position_ms, playing)) {
            self.tempo = tempo;
            return;
        }
        let predicted = self.at(now);
        let fresh = f64::from(position_ms);
        let err = fresh - predicted;
        let steer = self.sample.is_some() && self.playing && playing && err.abs() < SEEK_MS;
        if steer {
            self.err += (err - self.err) * HEED;
            self.base_ms = predicted;
            self.trim = (self.err / (CLOSE_S * 1000.0)).clamp(-TRIM_MAX, TRIM_MAX);
        } else {
            self.err = 0.0;
            self.base_ms = fresh;
            self.trim = 0.0;
        }
        self.base_t = now;
        self.heard_t = now;
        self.tempo = tempo;
        self.playing = playing;
        self.sample = Some((position_ms, playing));
    }

    /// Track position in ms at `now`.
    pub fn at(&self, now: f64) -> f64 {
        if !self.playing {
            return self.base_ms;
        }
        let run = (now.min(self.heard_t + COAST_S) - self.base_t).max(0.0);
        self.base_ms + run * 1000.0 * self.tempo + run.min(GLIDE_S) * 1000.0 * self.trim
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The grid a track's own beat times give: each beat at its real time, so a
/// tempo change or a multi-segment rekordbox grid keeps its beats where they
/// are. `anchor_ms` and `beat_ms` carry the mean for the fallback; `None`
/// under two beats.
pub fn grid_from_beats(beats: &[u32]) -> Option<Grid> {
    let (first, last) = (*beats.first()?, *beats.last()?);
    (beats.len() > 1 && last > first).then(|| Grid {
        anchor_ms: f64::from(first),
        beat_ms: f64::from(last - first) / (beats.len() - 1) as f64,
        beats: beats.iter().map(|&b| f64::from(b)).collect(),
    })
}

/// The colors of a waveform's three bands, low, mid and high, as DEADCA7
/// draws them: blue, orange and near white, the low at the back.
pub const BAND_COLORS: [[u8; 3]; 3] = [[46, 89, 242], [250, 158, 41], [242, 242, 242]];

/// How tall each band may stand, of the lane's half height: DEADCA7's
/// balance (127, 90 and 45 of 127). Highs run as tall as lows, and drawn
/// white over them they wash the waveform out; held to a third they sit
/// inside the mids and lows.
pub const BAND_CEILINGS: [f32; 3] = [1.0, 90.0 / 127.0, 45.0 / 127.0];

/// The tallest each band stands anywhere in the track, never 0.
pub fn band_peaks(columns: &[[u8; 3]]) -> [u8; 3] {
    columns
        .iter()
        .fold([1; 3], |p, c| [p[0].max(c[0]), p[1].max(c[1]), p[2].max(c[2])])
}

/// A stretch of columns as one bar: each band's tallest in the stretch, over
/// its tallest in the track, under its ceiling. 0..1, low, mid and high.
pub fn band_heights(columns: &[[u8; 3]], peaks: [u8; 3]) -> [f32; 3] {
    std::array::from_fn(|band| {
        let most = columns.iter().map(|c| c[band]).max().unwrap_or(0);
        f32::from(most) / f32::from(peaks[band].max(1)) * BAND_CEILINGS[band]
    })
}

/// A blue waveform (an old player's, one height a column, carried as a white
/// level twice and then the height): drawn as the low band alone.
pub fn is_blue(columns: &[[u8; 3]]) -> bool {
    !columns.is_empty() && columns.iter().all(|c| c[0] == c[1])
}

/// A stretch of a blue waveform as one bar: its tallest height over the
/// track's, 0..1.
pub fn blue_height(columns: &[[u8; 3]], peaks: [u8; 3]) -> f32 {
    let most = columns.iter().map(|c| c[2]).max().unwrap_or(0);
    f32::from(most) / f32::from(peaks[2].max(1))
}

/// Default zoom: about 16 bars along a lane `len_pt` long.
pub fn default_ms_per_pt(beat_ms: Option<f64>, len_pt: f32) -> f32 {
    let span = beat_ms.map_or(32_000.0, |b| b * 64.0);
    (span / f64::from(len_pt.max(1.0))) as f32
}

/// `m:ss.t`
pub fn clock(ms: f64) -> String {
    let tenths = (ms.max(0.0) / 100.0).floor() as u64;
    format!("{}:{:02}.{}", tenths / 600, (tenths / 10) % 60, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_comes_from_the_tracks_own_beats() {
        let beats: Vec<u32> = (0..64).map(|i| 60 + i * 500).collect();
        let g = grid_from_beats(&beats).unwrap();
        assert_eq!(g.anchor_ms, 60.0);
        assert_eq!(g.beat_ms, 500.0);
        assert_eq!(g.time_of(65), 32060.0);
        assert!(grid_from_beats(&[]).is_none());
        assert!(grid_from_beats(&[60]).is_none());
    }

    #[test]
    fn uneven_beats_keep_their_own_times() {
        // a tempo change: four beats of 500 ms, then four of 300 ms
        let beats: Vec<u32> = (0..4)
            .map(|i| 60 + i * 500)
            .chain((4..8).map(|i| 2060 + (i - 4) * 300))
            .collect();
        let g = grid_from_beats(&beats).unwrap();
        assert_eq!(g.time_of(1), 60.0);
        assert_eq!(g.time_of(4), 1560.0);
        assert_eq!(g.time_of(5), 2060.0);
        assert_eq!(g.time_of(8), 2960.0);
        // the mean is only the fallback, not the cue times
        assert!((g.beat_ms - (2960.0 - 60.0) / 7.0).abs() < 1e-9);
        // beat_at lands on the real beats, not the straight line
        assert!((g.beat_at(2060.0) - 5.0).abs() < 1e-9);
        assert!((g.beat_at(2210.0) - 5.5).abs() < 1e-9);
        assert_eq!(g.snap(2060.0, 0), 5);
    }

    fn hot(time_ms: u32, beat: u32) -> HotCue {
        HotCue {
            time_ms,
            beat,
            hot: "A".into(),
            name: String::new(),
            color: String::new(),
        }
    }

    #[test]
    fn live_example_grid() {
        // bpm 125.004 at +4.17% is a 120 bpm track; hot cue beat 65 at 32060 ms
        let b = beat_ms(125.004, 1.0417).unwrap();
        assert!((b - 500.0).abs() < 0.01, "{b}");
        let anchor = anchor_from_hot(&[hot(32060, 65)], b).unwrap();
        assert!((anchor - 60.0).abs() < 1.0, "{anchor}");
        let g = Grid::straight(60.0, 500.0);
        assert_eq!(g.time_of(1), 60.0);
        assert_eq!(g.time_of(65), 32060.0);
        assert!((g.beat_at(32060.0) - 65.0).abs() < 1e-9);
    }

    #[test]
    fn beat_length_from_cues_and_held() {
        assert_eq!(
            beat_ms_from_hot(&[hot(32060, 65), hot(60, 1), hot(16060, 33)]),
            Some(500.0)
        );
        assert_eq!(beat_ms_from_hot(&[hot(32060, 65)]), None);
        assert_eq!(beat_ms_from_hot(&[hot(32060, 0), hot(100, 0)]), None);
        assert_eq!(hold_beat_ms(None, 500.0), 500.0);
        assert_eq!(hold_beat_ms(Some(500.0), 500.01), 500.0);
        assert_eq!(hold_beat_ms(Some(500.0), 468.75), 468.75);
    }

    #[test]
    fn beat_ms_needs_a_tempo() {
        assert!(beat_ms(0.0, 1.0).is_none());
        assert!(beat_ms(f32::NAN, 1.0).is_none());
        assert_eq!(beat_ms(120.0, 0.0), Some(500.0));
    }

    #[test]
    fn snap_to_nearest_beat_in_range() {
        let g = Grid::straight(60.0, 500.0);
        assert_eq!(g.snap(60.0, 0), 1);
        assert_eq!(g.snap(300.0, 0), 1);
        assert_eq!(g.snap(320.0, 0), 2);
        assert_eq!(g.snap(-5000.0, 0), 1);
        assert_eq!(g.snap(32100.0, 0), 65);
        // a 10 s track: beats start at 60, 560, .. 9560 (beat 20)
        assert_eq!(g.snap(99_000.0, 10_000), 20);
    }

    #[test]
    fn bars() {
        assert_eq!(Grid::bar_of(1), (1, 1));
        assert_eq!(Grid::bar_of(4), (1, 4));
        assert_eq!(Grid::bar_of(5), (2, 1));
        assert_eq!(Grid::bar_of(65), (17, 1));
    }

    #[test]
    fn anchor_holds_then_improves() {
        // readings arrive late by 0..beat: keep the earliest
        let mut held = None;
        for seen in [400.0, 250.0, 300.0, 62.0, 63.5, 480.0, 61.0] {
            held = Some(hold_anchor(held, seen, 500.0));
        }
        assert_eq!(held, Some(62.0));
        // a reading the grid cannot explain starts over
        assert_eq!(hold_anchor(Some(62.0), 900.0, 500.0), 900.0);
        assert_eq!(hold_anchor(Some(62.0), 20.0, 500.0), 20.0);
    }

    #[test]
    fn anchor_from_playhead() {
        assert_eq!(anchor_from_head(32060, 65, 500.0), Some(60.0));
        assert_eq!(anchor_from_head(32060, 0, 500.0), None);
    }

    #[test]
    fn crossing() {
        let jump = 1000.0;
        assert!(crossed(900.0, 1010.0, 1000.0, jump, false));
        assert!(crossed(900.0, 1000.0, 1000.0, jump, false));
        // already on it: fired by the step that arrived there
        assert!(!crossed(1000.0, 1050.0, 1000.0, jump, false));
        // not reached
        assert!(!crossed(900.0, 990.0, 1000.0, jump, false));
        // backwards
        assert!(!crossed(1100.0, 900.0, 1000.0, jump, false));
        // a jump over it
        assert!(!crossed(0.0, 5000.0, 1000.0, jump, false));
        // a stall (the wall clock jumped too) fires what a seek would not
        assert!(crossed(0.0, 5000.0, 1000.0, jump, true));
        assert!(crossed(0.0, 5000.0, 900.0, jump, true));
        // but a stall still never fires backwards or one not reached
        assert!(!crossed(5000.0, 0.0, 1000.0, jump, true));
        assert!(!crossed(0.0, 5000.0, 6000.0, jump, true));
    }

    #[test]
    fn playhead_interpolates_and_coasts() {
        let mut p = Playhead::default();
        p.feed(1000, true, 1.0417, 10.0);
        assert!((p.at(10.0) - 1000.0).abs() < 1e-6);
        assert!((p.at(10.1) - 1104.17).abs() < 0.01);
        // the same sample again changes nothing
        p.feed(1000, true, 1.0417, 10.05);
        assert!((p.at(10.1) - 1104.17).abs() < 0.01);
        // no updates: stops after the coast
        assert!((p.at(20.0) - (1000.0 + 1041.7)).abs() < 0.01);
    }

    #[test]
    fn playhead_steers_toward_reports_and_jumps_on_a_seek() {
        // a deck 40 ms ahead of where we thought, reporting every 100 ms
        let mut p = Playhead::default();
        p.feed(1000, true, 1.0, 0.0);
        let (mut last, mut t) = (p.at(0.0), 0.0);
        for i in 1..=80 {
            let now = f64::from(i) * 0.1;
            // no step at a report: the position just before and at it agree
            let before = p.at(now);
            p.feed((1040.0 + now * 1000.0) as u32, true, 1.0, now);
            assert!((p.at(now) - before).abs() < 1e-6);
            // between reports it never runs more than 4% off the deck's rate
            let rate = (p.at(now) - last) / ((now - t) * 1000.0);
            assert!((0.96 - 1e-9..=1.04 + 1e-9).contains(&rate), "rate {rate}");
            (last, t) = (p.at(now), now);
        }
        // and it has closed the 40 ms
        assert!((p.at(8.0) - 9040.0).abs() < 2.0, "{}", p.at(8.0));

        // reports that arrive a frame early or late barely move the rate
        let mut j = Playhead::default();
        j.feed(1000, true, 1.0, 0.0);
        for i in 1..=50 {
            let now = f64::from(i) * 0.1;
            let noise = if i % 2 == 0 { 8.0 } else { -8.0 };
            j.feed((1000.0 + now * 1000.0 + noise) as u32, true, 1.0, now);
            let rate = (j.at(now + 0.05) - j.at(now)) / 50.0;
            assert!((rate - 1.0).abs() < 0.005, "rate {rate}");
        }

        // told it is behind: it slows, and never runs backwards
        let mut q = Playhead::default();
        q.feed(1000, true, 1.0, 0.0);
        q.feed(1010, true, 1.0, 0.1);
        assert!(q.at(0.1) < q.at(0.11) && q.at(0.5) < q.at(0.51));
        // a seek lands exactly
        p.feed(90_000, true, 1.0, 8.1);
        assert!((p.at(8.1) - 90_000.0).abs() < 1e-6);
        // paused holds
        p.feed(90_010, false, 1.0, 8.2);
        assert!((p.at(15.0) - 90_010.0).abs() < 1e-6);
    }

    #[test]
    fn bands_stand_under_their_ceilings() {
        let track = [[100, 40, 10], [50, 80, 20], [0, 0, 0]];
        let peaks = band_peaks(&track);
        assert_eq!(peaks, [100, 80, 20]);
        assert_eq!(band_peaks(&[]), [1, 1, 1]);
        // each band at its tallest stands at its ceiling
        assert_eq!(band_heights(&track[..2], peaks), BAND_CEILINGS);
        let [low, mid, high] = band_heights(&track[1..2], peaks);
        assert_eq!((low, mid, high), (0.5, BAND_CEILINGS[1], BAND_CEILINGS[2]));
        // silence, and no columns at all, draw nothing
        assert_eq!(band_heights(&track[2..], peaks), [0.0; 3]);
        assert_eq!(band_heights(&[], peaks), [0.0; 3]);
        // an old player's blue waveform is one band, as tall as it was
        let blue = [[10, 10, 127], [0, 0, 64]];
        assert!(is_blue(&blue) && !is_blue(&track) && !is_blue(&[]));
        assert_eq!(blue_height(&blue[1..], band_peaks(&blue)), 64.0 / 127.0);
    }

    #[test]
    fn default_zoom_is_sixteen_bars() {
        // 64 beats of 500 ms over 640 pt
        assert_eq!(default_ms_per_pt(Some(500.0), 640.0), 50.0);
        assert_eq!(default_ms_per_pt(None, 320.0), 100.0);
    }

    #[test]
    fn clocks() {
        assert_eq!(clock(0.0), "0:00.0");
        assert_eq!(clock(32_060.0), "0:32.0");
        assert_eq!(clock(83_450.0), "1:23.4");
    }
}
