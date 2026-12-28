use crate::link::Feed;
use std::sync::Arc;
use std::time::Instant;

const EASE: f64 = 0.2;
const STRAY: f64 = 0.2;
const UNKNOWN: [f32; 3] = [1.0, 0.6, 0.6];

#[derive(Clone, Debug, PartialEq)]
pub struct Bands(Vec<[f32; 3]>);

impl Bands {
    pub fn new(columns: &[u8]) -> Option<Self> {
        let (columns, _) = columns.as_chunks::<3>();
        let flat = columns.iter().all(|[low, mid, _]| low == mid);
        let heights = columns.iter().map(|c| if flat { [c[0].max(c[2]); 3] } else { *c });
        let mut loudest = [0u8; 3];
        for c in heights.clone() {
            loudest = std::array::from_fn(|i| loudest[i].max(c[i]));
        }
        let bands: Vec<[f32; 3]> = heights.map(|c| std::array::from_fn(|i| c[i] as f32 / loudest[i].max(1) as f32)).collect();
        (loudest != [0; 3]).then_some(Self(bands))
    }

    pub fn mean(&self, from: f64, to: f64) -> [f32; 3] {
        let column = |along: f64| (along.clamp(0.0, 1.0) * self.0.len() as f64).round() as usize;
        let start = column(from).min(self.0.len() - 1);
        let part = &self.0[start..column(to).max(start + 1)];
        std::array::from_fn(|i| part.iter().map(|c| c[i]).sum::<f32>() / part.len() as f32)
    }

    fn at(&self, along: f64) -> [f32; 3] {
        let x = (along * self.0.len() as f64 - 0.5).clamp(0.0, (self.0.len() - 1) as f64);
        let (i, k) = (x as usize, x.fract() as f32);
        let (a, b) = (self.0[i], self.0[(i + 1).min(self.0.len() - 1)]);
        std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
    }
}

fn seconds(from: Instant, to: Instant) -> f64 {
    if to >= from { (to - from).as_secs_f64() } else { -(from - to).as_secs_f64() }
}

#[derive(Clone, Debug)]
struct Clock {
    at: Instant,
    beats: f64,
    period: f64,
    strays: u32,
}

impl Clock {
    fn new(now: Instant, period: f64, bar: u8) -> Self {
        Self { at: now, beats: f64::from(bar.clamp(1, 4) - 1), period, strays: 1 }
    }

    fn beats(&self, now: Instant) -> f64 {
        self.beats + seconds(self.at, now) / self.period
    }

    fn retime(&mut self, now: Instant, period: f64) {
        (self.beats, self.at, self.period) = (self.beats(now), now, period);
    }

    fn hear(&mut self, now: Instant, bar: u8) {
        let beats = self.beats(now);
        let off = beats - beats.round();
        self.strays = if off.abs() > STRAY { self.strays + 1 } else { 0 };
        let mut beats = match self.strays {
            0 => beats - off * EASE,
            1 => beats,
            _ => {
                self.strays = 0;
                beats.round()
            }
        };
        if self.strays == 0 && (1..=4).contains(&bar) {
            let turn = (i64::from(bar) - 1 - beats.round() as i64).rem_euclid(4);
            beats += if turn == 3 { -1.0 } else { turn as f64 };
        }
        (self.beats, self.at) = (beats, now);
    }
}

#[derive(Clone, Debug)]
pub struct Lead {
    pub bpm: f64,
    pub player: u8,
    pub playing: bool,
    bands: Option<Arc<Bands>>,
    clock: Clock,
    length: f64,
    place: Option<(f64, f64)>,
    track_period: f64,
}

impl Lead {
    pub fn beats(&self, now: Instant) -> f64 {
        self.clock.beats(now)
    }

    pub fn period(&self) -> f64 {
        self.clock.period
    }

    pub fn levels(&self, now: Instant) -> [f32; 3] {
        let (Some(bands), Some((beats, position)), true) = (&self.bands, self.place, self.length > 0.0) else { return UNKNOWN };
        bands.at((position + (self.beats(now) - beats) * self.track_period) / self.length)
    }
}

#[derive(Debug, Default)]
pub struct Tracker {
    beat: (u32, u8, u32),
    lead: Option<Lead>,
}

impl Tracker {
    pub fn follow(&mut self, feed: &Feed, bands: Option<Arc<Bands>>, now: Instant) -> Option<Lead> {
        let before = self.lead.take();
        let d = feed.lead().filter(|d| d.bpm > 0.0)?;
        let period = 60.0 / d.bpm;
        let beat = (d.beat, d.beat_in_bar, d.track_id);
        let arrived = std::mem::replace(&mut self.beat, beat) != beat;
        let kept = before.filter(|l| l.player == d.player && l.playing == d.playing);
        let mut place = kept.as_ref().filter(|_| !arrived).and_then(|l| l.place);
        let mut clock = kept.map_or_else(|| Clock::new(now, period, d.beat_in_bar), |l| l.clock);
        if clock.period != period {
            clock.retime(now, period);
        }
        if arrived && d.playing {
            clock.hear(now, d.beat_in_bar);
        }
        if place.is_none() && d.beat > 0 {
            place = Some((clock.beats(now).round(), f64::from(d.position) / 1000.0));
        }
        self.lead = Some(Lead {
            bpm: d.bpm,
            player: d.player,
            playing: d.playing,
            bands,
            clock,
            length: d.track.as_ref().map_or(0.0, |t| f64::from(t.duration)),
            place,
            track_period: if d.track_bpm > 0.0 { 60.0 / d.track_bpm } else { period },
        });
        self.lead.clone()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::link::{Deck, Track};
    use std::time::Duration;

    pub fn deck(player: u8, beat: u32, bpm: f64) -> Deck {
        let track = Track { duration: 100, ..Default::default() };
        Deck { player, playing: true, bpm, track_bpm: bpm, beat, beat_in_bar: ((beat + 3) % 4 + 1) as u8, position: ((beat - 1) as f64 * 60_000.0 / bpm) as u32, track: Some(track), ..Default::default() }
    }

    pub fn feed(decks: impl IntoIterator<Item = Deck>) -> Feed {
        let decks: std::collections::BTreeMap<_, _> = decks.into_iter().map(|d| (d.player, d)).collect();
        Feed { focus: *decks.keys().next().unwrap(), decks, ..Default::default() }
    }

    fn after(t0: Instant, s: f64) -> Instant {
        t0 + Duration::from_secs_f64(s)
    }

    fn off(lead: &Lead, now: Instant, beat: u32) -> f64 {
        let d = (lead.beats(now) - f64::from(beat - 1)).rem_euclid(4.0);
        d.min(4.0 - d)
    }

    #[test]
    fn keeps_the_beat_through_jitter_and_lost_packets() {
        let t0 = Instant::now();
        let mut tracker = Tracker::default();
        let mut lead = tracker.follow(&feed([deck(1, 1, 120.0)]), None, t0).unwrap();
        let mut before = lead.beats(t0);
        for beat in 2..200 {
            let on = f64::from(beat - 1) * 0.5;
            if !(80..90).contains(&beat) && beat % 7 != 0 {
                let late = [0.0, 0.012, 0.004, 0.02, 0.18][beat as usize % 5] * if beat % 5 == 4 && beat % 3 != 0 { 0.1 } else { 1.0 };
                lead = tracker.follow(&feed([deck(1, beat, 120.0)]), None, after(t0, on + late)).unwrap();
            }
            for step in 0..10 {
                let now = after(t0, on + 0.2 + f64::from(step) * 0.029);
                assert!(lead.beats(now) > before - 0.05, "never runs backwards");
                before = lead.beats(now);
            }
            assert!(off(&lead, after(t0, on), beat) < 0.09, "beat {beat} is off by {}", off(&lead, after(t0, on), beat));
        }
    }

    #[test]
    fn locks_on_after_play_a_jump_and_a_new_tempo() {
        let t0 = Instant::now();
        let mut tracker = Tracker::default();
        tracker.follow(&feed([Deck { playing: false, ..deck(1, 9, 120.0) }]), None, t0);
        tracker.follow(&feed([deck(1, 9, 120.0)]), None, after(t0, 3.3));
        let lead = tracker.follow(&feed([deck(1, 10, 120.0)]), None, after(t0, 3.61)).unwrap();
        assert!(off(&lead, after(t0, 3.61), 10) < 0.01, "on the first beat it hears");
        tracker.follow(&feed([deck(1, 40, 120.0)]), None, after(t0, 3.85));
        let lead = tracker.follow(&feed([deck(1, 41, 120.0)]), None, after(t0, 4.35)).unwrap();
        assert!(off(&lead, after(t0, 4.35), 41) < 0.01, "after a hot cue off the beat");
        let lead = tracker.follow(&feed([deck(1, 42, 150.0)]), None, after(t0, 4.85)).unwrap();
        assert!(off(&lead, after(t0, 5.25), 43) < 0.01);
    }

    #[test]
    fn follows_the_master_over_the_focused_deck() {
        let t0 = Instant::now();
        let master = Deck { master: true, ..deck(2, 5, 130.0) };
        let mut tracker = Tracker::default();
        let lead = tracker.follow(&feed([deck(1, 1, 120.0), master.clone()]), None, t0).unwrap();
        assert_eq!((lead.player, lead.bpm), (2, 130.0));
        let lead = tracker.follow(&feed([deck(1, 2, 120.0), Deck { playing: false, ..master }]), None, t0).unwrap();
        assert_eq!((lead.player, lead.playing), (1, true));
        assert!(tracker.follow(&Feed::default(), None, t0).is_none());
    }

    #[test]
    fn reads_the_bands_where_the_deck_is() {
        let t0 = Instant::now();
        let columns: Vec<u8> = (0..100).flat_map(|i| if i < 50 { [100, 20, 5] } else { [0, 60, 50] }).collect();
        let bands = Bands::new(&columns).map(Arc::new);
        let mut tracker = Tracker::default();
        let lead = tracker.follow(&feed([deck(1, 89, 120.0)]), bands, t0).unwrap();
        let [low, mid, high] = lead.levels(t0);
        assert!(low == 1.0 && (mid - 1.0 / 3.0).abs() < 0.01 && (high - 0.1).abs() < 0.01);
        assert_eq!(lead.levels(after(t0, 10.0)), [0.0, 1.0, 1.0], "between beats, it keeps moving");
        assert_eq!(lead.levels(after(t0, 1e4)), [0.0, 1.0, 1.0], "past the end");
    }

    #[test]
    fn a_blue_waveform_has_one_height_for_every_band() {
        let bands = Bands::new(&[10, 10, 127, 0, 0, 64]).unwrap();
        assert_eq!(bands.at(0.0), [1.0; 3]);
        assert_eq!(bands.at(1.0), [64.0 / 127.0; 3]);
        assert_eq!((Bands::new(&[]), Bands::new(&[0; 6])), (None, None));
    }
}
