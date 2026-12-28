use crate::lead::Bands;
use crate::link::{Cue, Deck};

const FILL: u32 = 64 * 4;
const GAP: u32 = 8 * 4;
const LEAP: f32 = 0.3;
const PHRASE: u32 = 4 * 4;
const TURN: f32 = 0.15;
const WEIGHTS: [f32; 3] = [1.0, 0.7, 0.7];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Breakdown,
    Change,
    Drop,
    Steady,
}

impl Moment {
    fn name(self) -> &'static str {
        match self {
            Self::Breakdown => "breakdown",
            Self::Change => "change",
            Self::Drop => "drop",
            Self::Steady => "64 bars",
        }
    }

    fn at(self, beat: u32) -> Cue {
        Cue { beat, name: format!("{} at beat {beat}", self.name()), moment: Some(self), ..Default::default() }
    }
}

pub fn find(deck: &Deck, bands: Option<&Bands>) -> Vec<Cue> {
    let length = deck.track.as_ref().map_or(0.0, |t| f64::from(t.duration));
    if deck.beat == 0 || deck.track_bpm <= 0.0 || length <= 0.0 {
        return vec![];
    }
    let period = 60.0 / deck.track_bpm;
    let seconds = |beat: u32| f64::from(deck.position) / 1000.0 + (f64::from(beat) - f64::from(deck.beat)) * period;
    let first = (deck.beat + 4 - u32::from(deck.beat_in_bar.clamp(1, 4))) % 4 + 1;
    let end = f64::from(deck.beat) + (length - seconds(deck.beat)) / period;
    let end = end.max(0.0) as u32;

    let mut leaps: Vec<(f32, u32, Moment)> = vec![];
    if let Some(bands) = bands {
        let mean = |from: u32, to: u32| bands.mean(seconds(from) / length, seconds(to) / length);
        for beat in (first + PHRASE..end.saturating_sub(PHRASE)).step_by(PHRASE as usize) {
            let (before, after) = (mean(beat - PHRASE, beat), mean(beat, beat + PHRASE));
            let leap = (0..3).map(|i| WEIGHTS[i] * (after[i] - before[i]).abs()).sum();
            let moment = match after[0] - before[0] {
                low if low > TURN => Moment::Drop,
                low if low < -TURN => Moment::Breakdown,
                _ => Moment::Change,
            };
            if leap >= LEAP {
                leaps.push((leap, beat, moment));
            }
        }
    }
    leaps.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut found: Vec<(u32, Moment)> = vec![];
    for (_, beat, moment) in leaps {
        if found.iter().all(|(b, _)| b.abs_diff(beat) >= GAP) {
            found.push((beat, moment));
        }
    }
    found.sort_by_key(|(beat, _)| *beat);

    let mut cues = vec![];
    let mut last = first;
    for (beat, moment) in found.into_iter().map(|(b, m)| (b, Some(m))).chain([(end, None)]) {
        while last + FILL + GAP <= beat {
            last += FILL;
            cues.push(Moment::Steady.at(last));
        }
        if let Some(moment) = moment {
            cues.push(moment.at(beat));
            last = beat;
        }
    }
    cues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Track;

    fn deck(beat: u32, bars: u32) -> Deck {
        let track = Track { duration: bars * 2, ..Default::default() };
        Deck { beat, beat_in_bar: ((beat + 3) % 4 + 1) as u8, position: (beat - 1) * 500, track_bpm: 120.0, track: Some(track), ..Default::default() }
    }

    fn song(parts: &[(usize, [u8; 3])]) -> Option<Bands> {
        let columns: Vec<u8> = parts.iter().flat_map(|(bars, c)| c.repeat(bars * 8)).collect();
        Bands::new(&columns)
    }

    fn found(deck: &Deck, bands: Option<&Bands>) -> Vec<(u32, Moment)> {
        find(deck, bands).into_iter().map(|c| (c.beat, c.moment.unwrap())).collect()
    }

    #[test]
    fn finds_the_breakdown_and_the_drop() {
        let loud = [100, 60, 60];
        let bands = song(&[(32, loud), (16, [10, 60, 30]), (48, loud)]);
        let want = [(129, Moment::Breakdown), (193, Moment::Drop)];
        for beat in [1, 50, 131, 300] {
            assert_eq!(found(&deck(beat, 96), bands.as_ref()), want, "wherever the deck is, at {beat}");
        }
    }

    #[test]
    fn a_steady_track_changes_every_64_bars() {
        let steady = [(257, Moment::Steady), (513, Moment::Steady)];
        assert_eq!(found(&deck(1, 160), song(&[(160, [100, 60, 60])]).as_ref()), steady);
        assert_eq!(found(&deck(90, 160), None), steady, "without a waveform");
    }

    #[test]
    fn fills_only_the_long_gaps() {
        let bands = song(&[(20, [20, 20, 20]), (100, [100, 90, 90])]);
        assert_eq!(found(&deck(1, 120), bands.as_ref()), [(81, Moment::Drop), (337, Moment::Steady)]);
    }

    #[test]
    fn keeps_quiet_without_a_beat_grid() {
        assert_eq!(found(&Deck { beat: 0, position: 0, ..deck(1, 160) }, None), []);
        assert_eq!(found(&Deck { track: None, ..deck(1, 160) }, None), []);
    }
}
