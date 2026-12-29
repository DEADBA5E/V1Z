//! The DEVICE deck's generators: levels and a spectrum for when there is no
//! sound in (the deck is on CLOCK). One deck, always listed after the players;
//! its source is CLOCK or MIC, picked on its INPUT page. CLOCK gives the show
//! a beat and bar from its tempo and a reading from a generator; MIC is the
//! microphone tape, as before.
//!
//! A generator is a pure function of `(seed, time)`: deterministic, every
//! value in 0..1, and the beat pulse's kick lands on the beat. The reading it
//! produces (three bands plus a [`scene::spectrum::BINS`] spectrum) is what
//! reaches everything sound reaches: MilkDrop's levels, the native scenes'
//! spectrum, the cuts' energy and the lights.

use scene::spectrum;

/// MilkDrop's linear spectrum: the width the droid folds to the scene's bins.
pub const LINEAR: usize = 512;
/// The nyquist frequency of that linear spectrum, in Hz.
pub const NYQUIST: f32 = 22_050.0;

/// What the DEVICE deck draws its input from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// No sound in: the generator drives the levels and spectrum.
    Clock,
    /// The microphone tape, as the mic deck did before.
    Mic,
}

impl Source {
    pub const OPTIONS: [&'static str; 2] = ["clock", "mic"];

    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "clock" => Some(Self::Clock),
            "mic" => Some(Self::Mic),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::Mic => "mic",
        }
    }
}

/// The generator the CLOCK source runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generator {
    /// A kick on the beat, decaying through it.
    Beat,
    /// Pink noise: energy falls with frequency.
    Pink,
    /// A slow sine swell: a peak that sweeps and breathes.
    Sine,
    /// A curve (ramp, saw or walk) driving the whole reading.
    Curve,
}

impl Generator {
    pub const OPTIONS: [&'static str; 4] = ["beat", "pink", "sine", "curve"];

    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "beat" => Some(Self::Beat),
            "pink" => Some(Self::Pink),
            "sine" => Some(Self::Sine),
            "curve" => Some(Self::Curve),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Beat => "beat",
            Self::Pink => "pink",
            Self::Sine => "sine",
            Self::Curve => "curve",
        }
    }
}

/// The shape the [`Generator::Curve`] follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// A ramp 0..1 each bar.
    Ramp,
    /// A saw 0..1 every four bars.
    Saw,
    /// A random walk, one step a bar.
    Walk,
}

impl Curve {
    pub const OPTIONS: [&'static str; 3] = ["ramp", "saw", "walk"];

    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "ramp" => Some(Self::Ramp),
            "saw" => Some(Self::Saw),
            "walk" => Some(Self::Walk),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Ramp => "ramp",
            Self::Saw => "saw",
            Self::Walk => "walk",
        }
    }
}

/// The generator's reading: three bands (0..1) and a spectrum (0..1), on the
/// scene's own bins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// The log spectrum the native scenes are handed ([`scene::spectrum::BINS`]).
    pub spectrum: [f32; spectrum::BINS],
    /// The same reading laid on MilkDrop's linear spectrum, for the cuts.
    pub linear: [f32; LINEAR],
}

impl Reading {
    pub fn silence() -> Self {
        Self {
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            spectrum: spectrum::silence(),
            linear: [0.0; LINEAR],
        }
    }

    pub fn levels(&self) -> [f32; 3] {
        [self.low, self.mid, self.high]
    }
}

/// The length of one beat in ms.
fn beat_ms(bpm: f32) -> f64 {
    60_000.0 / f64::from(bpm)
}

/// The length of one bar (4 beats) in ms.
fn bar_ms(bpm: f32) -> f64 {
    4.0 * beat_ms(bpm)
}

/// SplitMix64's finalizer: avalanches a seed so neighbouring times land apart.
fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A deterministic unit value in `[0, 1)` for the step `k`.
fn unit(seed: u64, k: u64) -> f32 {
    (mix64(seed ^ mix64(k)) >> 11) as f32 * (1.0 / 9_007_199_254_740_992.0)
}

/// A deterministic noise in `[-1, 1)`.
fn noise(seed: u64, k: u64) -> f32 {
    unit(seed, k) * 2.0 - 1.0
}

/// The curve shape's level at `now_ms`, in 0..1.
fn curve_level(curve: Curve, seed: u64, now_ms: f64, bpm: f32, anchor: f64) -> f32 {
    match curve {
        Curve::Ramp => ((now_ms - anchor) / bar_ms(bpm)).rem_euclid(1.0) as f32,
        Curve::Saw => ((now_ms - anchor) / (4.0 * bar_ms(bpm))).rem_euclid(1.0) as f32,
        Curve::Walk => {
            // value noise, one random node a bar, smoothed between: reads as a
            // walk and stays deterministic and bounded without carrying state
            let step = bar_ms(bpm);
            let x = (now_ms - anchor) / step;
            let k = x.floor();
            let frac = (x - k) as f32;
            let a = unit(seed, k.max(0.0) as u64);
            let b = unit(seed, (k + 1.0).max(0.0) as u64);
            let f = frac * frac * (3.0 - 2.0 * frac);
            a + (b - a) * f
        }
    }
}

/// The amplitude (0..1) the generator puts at `freq` Hz at `now_ms`, before
/// the drive level is applied. This one function is the whole generator: the
/// three bands, the scene's log bins and the cuts' linear bins all sample it.
fn amp(
    gen: Generator,
    curve: Curve,
    seed: u64,
    now_ms: f64,
    bpm: f32,
    anchor: f64,
    freq: f32,
) -> f32 {
    let beat = beat_ms(bpm);
    let phase = ((now_ms - anchor) / beat).rem_euclid(1.0) as f32;
    let f = freq.max(1.0);
    let v = match gen {
        Generator::Beat => {
            // a kick on the beat, decaying through it, plus a click at the instant
            let kick = (-phase * 7.0).exp();
            let click = if phase < 0.02 { 1.0 } else { 0.0 };
            let bass = 200.0 / (f + 200.0);
            let treble = f / (f + 2000.0);
            (kick * bass + click * treble).min(1.0)
        }
        Generator::Pink => {
            // energy falls with frequency (1/sqrt(f)); the whole is breathed by noise
            let n = noise(seed, (now_ms / 40.0).floor() as u64);
            let pink = (spectrum::FMIN / f).sqrt().min(1.0);
            (pink * (0.5 + 0.5 * n)).clamp(0.0, 1.0)
        }
        Generator::Sine => {
            // a slow swell (8 bars) and a peak that sweeps 200..2000 Hz (4 bars)
            let swell = 0.5
                + 0.5 * (std::f32::consts::TAU * now_ms as f32 / (8.0 * bar_ms(bpm) as f32)).sin();
            let centre = 200.0
                + 1800.0
                    * (0.5
                        + 0.5
                            * (std::f32::consts::TAU * now_ms as f32 / (4.0 * bar_ms(bpm) as f32))
                                .sin());
            let width = (centre * 0.6).max(80.0);
            let peak = (-((f - centre) / width).powi(2)).exp();
            (swell * peak).clamp(0.0, 1.0)
        }
        Generator::Curve => {
            // the curve drives the whole reading, slightly low-leaning
            let level = curve_level(curve, seed, now_ms, bpm, anchor);
            let profile = 1.0 / (1.0 + f / 8000.0);
            (level * profile).clamp(0.0, 1.0)
        }
    };
    v.clamp(0.0, 1.0)
}

/// The generator's reading at `now_ms`: the three bands, the scene's log
/// spectrum and MilkDrop's linear one, all 0..1 and scaled by `drive`.
pub fn reading(
    gen: Generator,
    curve: Curve,
    seed: u64,
    now_ms: f64,
    bpm: f32,
    anchor: f64,
    drive: f32,
) -> Reading {
    let drive = drive.clamp(0.0, 1.0);
    let at = |hz: f32| (amp(gen, curve, seed, now_ms, bpm, anchor, hz) * drive).clamp(0.0, 1.0);
    let mut spectrum = spectrum::silence();
    for (b, bin) in spectrum.iter_mut().enumerate() {
        *bin = at(spectrum::freq(b as f32));
    }
    let mut linear = [0.0f32; LINEAR];
    for (i, bin) in linear.iter_mut().enumerate() {
        *bin = at(i as f32 * NYQUIST / LINEAR as f32);
    }
    Reading {
        low: at(60.0),
        mid: at(1000.0),
        high: at(6000.0),
        spectrum,
        linear,
    }
}

/// The generator as audio, so MilkDrop hears it and its presets move with the
/// same reading. Mono i16, `frames` samples ending at `now_ms`, at
/// [`crate::mic::RATE`]. The three bands are sonified as three tones, so
/// MilkDrop's own analysis lands on roughly the same levels.
#[allow(clippy::too_many_arguments)]
pub fn window(
    gen: Generator,
    curve: Curve,
    seed: u64,
    now_ms: f64,
    bpm: f32,
    anchor: f64,
    drive: f32,
    frames: usize,
) -> Vec<i16> {
    let rate = f64::from(crate::mic::RATE);
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = now_ms - (frames - 1 - i) as f64 / rate * 1000.0;
        let r = reading(gen, curve, seed, t, bpm, anchor, drive);
        let s = r.low * (std::f32::consts::TAU * 80.0 * t as f32 / 1000.0).sin() * 0.9
            + r.mid * (std::f32::consts::TAU * 700.0 * t as f32 / 1000.0).sin() * 0.5
            + r.high * (std::f32::consts::TAU * 3000.0 * t as f32 / 1000.0).sin() * 0.3;
        out.push((s.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(now_ms: f64) -> (f64, f32, f64) {
        (now_ms, 120.0, 0.0)
    }

    #[test]
    fn every_generator_is_deterministic_and_in_range() {
        for gen in [
            Generator::Beat,
            Generator::Pink,
            Generator::Sine,
            Generator::Curve,
        ] {
            for curve in [Curve::Ramp, Curve::Saw, Curve::Walk] {
                for ms in [0.0, 123.0, 500.0, 999.0, 12_345.0] {
                    let (now, bpm, anchor) = t(ms);
                    let a = reading(gen, curve, 7, now, bpm, anchor, 0.8);
                    let b = reading(gen, curve, 7, now, bpm, anchor, 0.8);
                    assert_eq!(a, b, "deterministic at {ms}ms for {gen:?}/{curve:?}");
                    assert!((0.0..=1.0).contains(&a.low), "{gen:?} low {}", a.low);
                    assert!((0.0..=1.0).contains(&a.mid), "{gen:?} mid {}", a.mid);
                    assert!((0.0..=1.0).contains(&a.high), "{gen:?} high {}", a.high);
                    assert!(a.spectrum.iter().all(|v| (0.0..=1.0).contains(v)));
                    assert!(a.linear.iter().all(|v| (0.0..=1.0).contains(v)));
                }
            }
        }
    }

    #[test]
    fn the_pulse_lands_on_the_beat() {
        // 120 bpm, anchor 0: beats at 0, 500, 1000 ms
        for ms in [0.0, 500.0, 1000.0, 1500.0] {
            let on = reading(Generator::Beat, Curve::Ramp, 7, ms, 120.0, 0.0, 1.0);
            let off = reading(Generator::Beat, Curve::Ramp, 7, ms + 250.0, 120.0, 0.0, 1.0);
            assert!(
                on.low > off.low,
                "the kick is louder on the beat ({ms}ms) than mid-beat: {} vs {}",
                on.low,
                off.low
            );
        }
    }

    #[test]
    fn the_reading_is_not_flat_under_clock() {
        for gen in [
            Generator::Beat,
            Generator::Pink,
            Generator::Sine,
            Generator::Curve,
        ] {
            // each generator is non-flat at the right moment in its cycle; a
            // sweep finds that moment, since the beat pulse (say) is meant to
            // be near-silent mid-beat.
            let mut spread = 0.0f32;
            let mut loudest = 0.0f32;
            for ms in (0..5000).step_by(125) {
                let r = reading(gen, Curve::Saw, 3, ms as f64, 120.0, 0.0, 1.0);
                let lo = *r.spectrum.iter().min_by(|a, b| a.total_cmp(b)).unwrap();
                let hi = *r.spectrum.iter().max_by(|a, b| a.total_cmp(b)).unwrap();
                spread = spread.max(hi - lo);
                loudest = loudest.max(hi);
            }
            assert!(
                spread > 0.1,
                "{gen:?} spectrum is too flat over its cycle: spread {spread}"
            );
            assert!(
                loudest > 0.1,
                "{gen:?} spectrum is silent over its cycle: {loudest}"
            );
        }
    }

    #[test]
    fn drive_scales_but_never_exceeds_one() {
        let off = reading(Generator::Beat, Curve::Ramp, 7, 0.0, 120.0, 0.0, 0.0);
        let quiet = reading(Generator::Beat, Curve::Ramp, 7, 0.0, 120.0, 0.0, 0.1);
        let loud = reading(Generator::Beat, Curve::Ramp, 7, 0.0, 120.0, 0.0, 1.0);
        assert_eq!(off.low, 0.0, "no drive is silence");
        assert!(quiet.low <= loud.low);
        assert!(loud.low <= 1.0);
        assert!(
            loud.low > 0.5,
            "a kick on the beat at full drive is loud: {}",
            loud.low
        );
    }

    #[test]
    fn pink_falls_with_frequency() {
        let (now, bpm, anchor) = t(0.0);
        let r = reading(Generator::Pink, Curve::Ramp, 7, now, bpm, anchor, 1.0);
        let low = r.spectrum[0];
        let high = r.spectrum[spectrum::BINS - 1];
        assert!(low >= high, "pink puts more energy low: {low} vs {high}");
    }

    #[test]
    fn the_curve_shapes_move() {
        // a ramp goes 0..1 over a bar (500 ms at 120 bpm)
        let a = curve_level(Curve::Ramp, 7, 0.0, 120.0, 0.0);
        let b = curve_level(Curve::Ramp, 7, 250.0, 120.0, 0.0);
        let c = curve_level(Curve::Ramp, 7, 499.0, 120.0, 0.0);
        assert!(a < b && b < c, "ramp climbs: {a} {b} {c}");
        // a walk is deterministic and stays in range over a long span
        let mut last = None;
        for ms in (0..30_000).step_by(500) {
            let v = curve_level(Curve::Walk, 7, ms as f64, 120.0, 0.0);
            assert!((0.0..=1.0).contains(&v));
            last = Some(v);
        }
        assert!(last.is_some());
    }

    #[test]
    fn the_window_is_deterministic_and_bounded() {
        let a = window(
            Generator::Beat,
            Curve::Ramp,
            7,
            1000.0,
            120.0,
            0.0,
            0.8,
            512,
        );
        let b = window(
            Generator::Beat,
            Curve::Ramp,
            7,
            1000.0,
            120.0,
            0.0,
            0.8,
            512,
        );
        assert_eq!(a, b);
        assert_eq!(a.len(), 512);
        assert!(a.iter().any(|s| *s != 0), "a live generator is not silence");
    }
}
