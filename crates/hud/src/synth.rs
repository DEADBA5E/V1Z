use crate::lead::Lead;
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

const FADE: Duration = Duration::from_millis(300);
const RATE: f64 = 48_000.0;
const CHORD: [[f64; 3]; 2] = [[440.0, 554.37, 659.25], [440.0, 554.37, 739.99]];

#[derive(Debug, Default)]
pub struct Synth {
    gain: f32,
    heard: Option<Instant>,
}

fn noise(n: i64) -> f64 {
    let mut x = (n as u32).wrapping_mul(2_654_435_761);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    f64::from(x & 0xffff) / 32768.0 - 1.0
}

fn sample(beats: f64, period: f64, [low, mid, high]: [f64; 3]) -> (f64, f64) {
    let t = beats * period;
    let since = beats.rem_euclid(1.0) * period;
    let sweep = TAU * (45.0 * since + 110.0 * (1.0 - (-since * 30.0).exp()) / 30.0);
    let kick = 0.8 * low * sweep.sin() * (-since * 7.0).exp();
    let hiss = noise((t * RATE).round() as i64);
    let backbeat = (beats.floor() as i64).rem_euclid(2) == 1;
    let snare = if backbeat { 0.25 * mid * hiss * (-since * 18.0).exp() } else { 0.0 };
    let hat = 0.35 * high * hiss * (-(beats + 0.5).rem_euclid(1.0) * period * 60.0).exp();
    let notes = CHORD[(beats / 8.0).floor().rem_euclid(2.0) as usize];
    let chord = 0.12 * mid * notes.iter().map(|hz| (TAU * hz * t).sin()).sum::<f64>();
    (kick + snare + hat + chord, kick + snare - hat + chord)
}

impl Synth {
    pub fn window(&mut self, lead: &Lead, now: Instant, frames: usize) -> (Vec<u8>, Vec<u8>) {
        let elapsed = self.heard.replace(now).map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        let step = elapsed.as_secs_f32() / FADE.as_secs_f32();
        self.gain = if lead.playing { (self.gain + step).min(1.0) } else { (self.gain - step).max(0.0) };
        if self.gain == 0.0 {
            return (vec![0; frames], vec![0; frames]);
        }
        let levels = lead.levels(now).map(|v| f64::from(v * self.gain));
        let (beats, period) = (lead.beats(now), lead.period());
        let byte = |v: f64| ((v.clamp(-1.0, 1.0) * 127.0) as i8) as u8;
        (0..frames)
            .map(|i| {
                let (l, r) = sample(beats - (frames - 1 - i) as f64 / RATE / period, period, levels);
                (byte(l), byte(r))
            })
            .unzip()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lead::tests::{deck, feed};
    use crate::lead::Tracker;
    use autopilot::Bands;
    use crate::link::Deck;
    use std::sync::Arc;

    const N: usize = 576;

    fn power(window: &[u8]) -> f64 {
        window.iter().map(|&b| f64::from(b as i8).powi(2)).sum::<f64>() / window.len() as f64
    }

    fn at(columns: &[u8], playing: bool, steps: &[f64]) -> Vec<f64> {
        let t0 = Instant::now();
        let lead = Tracker::default().follow(&feed([Deck { playing, ..deck(1, 41, 120.0) }]), Bands::new(columns).map(Arc::new), t0).unwrap();
        let mut synth = Synth { gain: 1.0, heard: None };
        steps.iter().map(|s| power(&synth.window(&lead, t0 + Duration::from_secs_f64(*s), N).0)).collect()
    }

    #[test]
    fn kicks_on_every_beat() {
        let loud = at(&[127, 0, 0], true, &[0.02, 0.2, 0.45, 0.52, 0.95, 1.02]);
        assert!(loud[0] > 4.0 * loud[2] && loud[3] > 4.0 * loud[2] && loud[5] > 4.0 * loud[4], "{loud:?}");
        assert!(loud[0] > loud[1] && loud[1] > loud[2]);
    }

    #[test]
    fn a_breakdown_has_no_kick() {
        let columns: Vec<u8> = (0..100).flat_map(|i| if i < 50 { [0, 100, 20] } else { [127, 100, 20] }).collect();
        let kick = at(&columns, true, &[0.02])[0];
        let full = at(&[127, 100, 20], true, &[0.02])[0];
        assert!(full > 5.0 * kick && kick > 0.0, "{full} {kick}");
    }

    #[test]
    fn fades_to_silence_when_the_deck_stops() {
        let loud = at(&[127, 127, 127], false, &[0.01, 0.16, 0.5]);
        assert!(loud[0] > 0.0 && loud[1] > 0.0);
        assert_eq!(loud[2], 0.0);
    }

    #[test]
    fn windows_follow_on_from_each_other() {
        let t0 = Instant::now();
        let lead = Tracker::default().follow(&feed([deck(1, 41, 120.0)]), None, t0).unwrap();
        let mut synth = Synth { gain: 1.0, heard: None };
        let later = t0 + Duration::from_millis(502);
        let a = synth.window(&lead, later, N).0;
        let b = synth.window(&lead, later + Duration::from_millis(6), N).0;
        let worst = a[288..].iter().zip(&b[..288]).map(|(a, b)| (i32::from(*a as i8) - i32::from(*b as i8)).abs()).max().unwrap();
        assert!(worst <= 2, "off by {worst}");
    }
}
