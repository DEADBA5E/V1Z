//! The stand-in track the harness plays a scene: 128 BPM, a kick on every
//! beat, hats between, a break from 8 s to 14 s and the drop at 14 s. Pure in
//! `t`, so two runs see the same music. The three bands and the spectrum are
//! the same music seen two ways: [`levels`] as MilkDrop hears it, [`spectrum`]
//! as the scene's log-spaced bins (the surface the spectrogram draws).

use scene::spectrum;

pub const BPM: f64 = 128.0;
/// The break: the kicks stop here and come back at the drop.
pub const BREAK: (f64, f64) = (8.0, 14.0);

pub fn beat(t: f64) -> f32 {
    (t * BPM / 60.0) as f32
}

/// Bass, mid, treble at `t`, on MilkDrop's scale (near 1 on a steady track).
pub fn levels(t: f64) -> [f32; 3] {
    let phase = (t * BPM / 60.0).fract();
    let off = (t * BPM / 60.0 + 0.5).fract();
    let quiet = t >= BREAK.0 && t < BREAK.1;
    let bass = if quiet {
        0.15
    } else {
        0.35 + 1.9 * (-6.0 * phase).exp()
    };
    let mid = 0.9 + 0.3 * (t * 1.7).sin();
    let treb = 0.4 + 1.2 * (-8.0 * off).exp();
    [bass as f32, mid as f32, treb as f32]
}

/// Nothing playing.
pub fn silence() -> [f32; 3] {
    [0.0; 3]
}

/// A bass line: the root of each bar, a small progression. Kept low so the
/// ridges read as a held bass under the kick.
const BASS: [f32; 4] = [55.0, 65.41, 49.0, 43.65];

/// Add a gaussian bump at `hz` (in bins wide), peaking at `amp`, keeping the
/// louder of what is already there.
fn bump(s: &mut [f32; spectrum::BINS], hz: f32, width: f32, amp: f32) {
    let center = spectrum::bin_of(hz);
    for (i, v) in s.iter_mut().enumerate() {
        let d = (i as f32 - center) / width;
        let g = amp * (-d * d).exp();
        if g > *v {
            *v = g;
        }
    }
}

/// The scene's spectrum at `t`, 0..1: a kick on each beat, a bass line that
/// steps each bar, hats on the off-beat, and a sweep rising through the break.
/// It moves like music, so the pictures show a real surface.
pub fn spectrum(t: f64) -> [f32; spectrum::BINS] {
    let mut s = spectrum::silence();
    let bpm = BPM / 60.0;
    let beat = t * bpm;
    let phase = beat.fract() as f32;
    let off = (beat + 0.5).fract() as f32;
    let quiet = t >= BREAK.0 && t < BREAK.1;
    let bar = (beat / 4.0).floor() as usize;

    // A quiet, slowly drifting floor so the surface is never a flat plate.
    for (i, v) in s.iter_mut().enumerate() {
        let drift = (t as f32 * 0.7 + i as f32 * 0.19).sin() * 0.5 + 0.5;
        *v = 0.02 + 0.05 * drift;
    }

    if !quiet {
        // The kick: a broad low burst, gone by the middle of the beat.
        let kick = (-6.0 * phase).exp();
        bump(&mut s, 80.0, 8.0, 1.0 * kick);
        bump(&mut s, 160.0, 6.0, 0.5 * kick);
        // The bass line: a held note with its first harmonic, stepping a bar.
        let note = BASS[bar % BASS.len()];
        let pluck = 0.85 - 0.25 * phase;
        bump(&mut s, note, 1.6, pluck);
        bump(&mut s, note * 2.0, 1.4, 0.35 * pluck);
    } else {
        // The break: a sweep rising from 400 Hz to about 9 kHz, in and out.
        let prog = ((t - BREAK.0) / (BREAK.1 - BREAK.0)) as f32;
        let window = (prog * (1.0 - prog) * 4.0).clamp(0.0, 1.0);
        let hz = 400.0 * 2f32.powf(prog * 4.5);
        bump(&mut s, hz, 4.0, 0.95 * window);
    }

    // The hats: a high transient on the off-beat, softer through the break.
    let hat = (-8.0 * off).exp();
    bump(
        &mut s,
        10_000.0,
        8.0,
        (if quiet { 0.35 } else { 0.7 }) * hat,
    );

    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kick_lands_on_the_beat_and_stops_for_the_break() {
        let on = levels(60.0 / BPM * 4.0 + 0.005)[0];
        let between = levels(60.0 / BPM * 4.5)[0];
        assert!(on > 2.0 && between < 0.6, "{on} {between}");
        assert!(levels(10.0)[0] < 0.2);
        let after = (0..50).map(|i| levels(14.0 + f64::from(i) * 0.01)[0]);
        assert!(after.fold(0.0, f32::max) > 1.5);
    }

    #[test]
    fn the_spectrum_is_bounded_and_moves_like_music() {
        let at_beat = spectrum(60.0 / BPM * 4.0 + 0.005);
        let mid_beat = spectrum(60.0 / BPM * 4.5);
        assert!(at_beat.iter().all(|v| (0.0..=1.0).contains(v)));

        // The kick adds a loud low burst on top of the held bass line, so
        // the low peak is higher on the beat than between.
        let low_peak = |s: &[f32]| {
            s[..spectrum::BINS / 3]
                .iter()
                .fold(0.0f32, |a, &v| a.max(v))
        };
        assert!(low_peak(&at_beat) > 0.9, "kick {}", low_peak(&at_beat));
        assert!(
            low_peak(&mid_beat) < low_peak(&at_beat),
            "mid-beat {} not below the beat's {}",
            low_peak(&mid_beat),
            low_peak(&at_beat)
        );

        // Hats put a high bin on the off-beat.
        let off = spectrum(60.0 / BPM * 4.5 + 0.005);
        let high_peak = |s: &[f32]| {
            s[spectrum::BINS * 2 / 3..]
                .iter()
                .fold(0.0f32, |a, &v| a.max(v))
        };
        assert!(high_peak(&off) > 0.5, "hat {}", high_peak(&off));

        // The break sweeps: its ridge rises from low to high across the break.
        let early = spectrum(BREAK.0 + 0.5);
        let late = spectrum(BREAK.1 - 0.5);
        let ridge = |s: &[f32]| {
            s.iter()
                .enumerate()
                .fold(
                    (0.0f32, 0usize),
                    |b, (i, &v)| if v > b.0 { (v, i) } else { b },
                )
                .1
        };
        assert!(
            ridge(&early) < ridge(&late),
            "{} then {}",
            ridge(&early),
            ridge(&late)
        );
    }

    #[test]
    fn the_spectrum_is_deterministic() {
        assert_eq!(spectrum(3.5), spectrum(3.5));
    }
}
