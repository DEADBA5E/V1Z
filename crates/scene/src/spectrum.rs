//! The scene's spectrum: a fixed number of log-spaced bins, on spectr3's
//! constant-Q layout (C1 up nine octaves), each 0..1. Every native scene is
//! handed one each frame in `Frame::spectrum`; this is the layout it is
//! sampled on, and the one pure way to build one from the three bands
//! MilkDrop hears (the coarse stand-in when a deck plays and the mic is off).
//!
//! Kept dependency-free so both the renderer (`scenes`) and the droid's host
//! tests (`droid`) agree on the bins without pulling wgpu.

/// Octaves covered, from C1 (32.7 Hz), as spectr3's constant-Q field.
pub const OCTAVES: usize = 9;
/// Bins per octave: one to a semitone, so the bins land on notes.
pub const BPO: usize = 12;
/// How many bins a frame's spectrum holds.
pub const BINS: usize = OCTAVES * BPO;
/// The lowest bin's centre: C1, as spectr3 words it.
pub const FMIN: f32 = 32.703_194;

/// The centre frequency of a bin, in Hz (fractional, for a peak between two).
pub fn freq(bin: f32) -> f32 {
    FMIN * 2f32.powf(bin / BPO as f32)
}

/// The bin a frequency falls in, fractional: the inverse of [`freq`]. Below
/// C1 it is negative; a caller should have already dropped those.
pub fn bin_of(hz: f32) -> f32 {
    (hz / FMIN).log2() * BPO as f32
}

/// Nothing playing: an all-silent spectrum.
pub fn silence() -> [f32; BINS] {
    [0.0; BINS]
}

/// The three bands MilkDrop hears (bass, mid, treble) spread across the log
/// bins. Honest about being coarse: there are only three bands, so the
/// spectrum is three stripes that crossfade at the band edges the droid's
/// tape uses (about 200 Hz and 4 kHz), each a bit over half an octave wide.
pub fn spread(levels: [f32; 3]) -> [f32; BINS] {
    let [bass, mid, treb] = levels.map(|l| l.clamp(0.0, 1.0));
    let lo = (200.0 / FMIN).log2();
    let hi = (4000.0 / FMIN).log2();
    let w = 0.6;
    let mut out = [0.0; BINS];
    for (i, b) in out.iter_mut().enumerate() {
        let o = i as f32 / BPO as f32;
        let bass_w = 1.0 - smooth((o - lo) / w);
        let treb_w = smooth((o - hi) / w);
        let mid_w = (1.0 - bass_w - treb_w).max(0.0);
        *b = bass * bass_w + mid * mid_w + treb * treb_w;
    }
    out
}

/// A linear spectrum (bin `i` at `i * nyquist / len` Hz, any scale) laid on
/// the log bins: each bin takes the loudest linear value its span covers,
/// read between two linear bins where the span is narrower than one. `peak`
/// is the caller's running loudest value; it sets the scale, so a quiet
/// source and a loud one both fill the height, and it decays slowly so a
/// breakdown still looks quieter than a drop.
pub fn fold(linear: &[f32], nyquist: f32, peak: &mut f32) -> [f32; BINS] {
    let mut out = [0.0; BINS];
    if linear.len() < 2 {
        return out;
    }
    let per = nyquist / linear.len() as f32;
    let at = |hz: f32| {
        let x = (hz / per).clamp(0.0, (linear.len() - 1) as f32);
        let i = x.floor() as usize;
        let j = (i + 1).min(linear.len() - 1);
        linear[i].abs() + (linear[j].abs() - linear[i].abs()) * (x - i as f32)
    };
    let mut top = 0.0f32;
    for (b, o) in out.iter_mut().enumerate() {
        let (lo, hi) = (freq(b as f32 - 0.5), freq(b as f32 + 0.5));
        let mut v = at(freq(b as f32));
        let (i0, i1) = ((lo / per).ceil() as usize, (hi / per).floor() as usize);
        for l in linear.iter().take(i1.min(linear.len() - 1) + 1).skip(i0) {
            v = v.max(l.abs());
        }
        *o = v;
        top = top.max(v);
    }
    *peak = (*peak * 0.999).max(top).max(1e-6);
    for o in &mut out {
        *o = (*o / *peak).sqrt().clamp(0.0, 1.0);
    }
    out
}

fn smooth(t: f32) -> f32 {
    let t = t * 0.5 + 0.5;
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bins_are_log_spaced_from_c1_up_nine_octaves() {
        assert_eq!(BINS, 108);
        assert!((freq(0.0) - FMIN).abs() < 1e-3);
        assert!((freq(12.0) - FMIN * 2.0).abs() < 1e-3, "an octave a BPO");
        assert!((freq(45.0) - 440.0).abs() < 1.0);
        assert!(freq(BINS as f32 - 1.0) < FMIN * 512.0);
        assert!((bin_of(440.0) - 45.0).abs() < 0.01);
        assert!((bin_of(FMIN) - 0.0).abs() < 1e-4);
    }

    #[test]
    fn silence_is_all_zero() {
        assert_eq!(silence(), [0.0; BINS]);
    }

    #[test]
    fn spread_puts_each_band_in_its_octaves() {
        let s = spread([0.9, 0.5, 0.1]);
        assert!(s[0] > 0.8, "the bottom bin is the bass");
        // 440 Hz is bin 45, inside the mid's octaves.
        assert!(
            (s[45] - 0.5).abs() < 0.05,
            "bin 45 is the mid, got {}",
            s[45]
        );
        // The top bin is over 4 kHz: the treble.
        assert!(s[BINS - 1] < 0.2, "the top bin is the treble");
        assert!(s.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn spread_is_coarse_but_not_stepped() {
        // A flat band makes the stripes flat; a bump between two makes them
        // crossfade instead of stepping.
        let a = spread([1.0, 0.0, 0.0]);
        let b = spread([0.0, 1.0, 0.0]);
        let seam = (200.0 / FMIN).log2() * BPO as f32;
        let i = seam.round() as usize;
        // at the seam the two bands' levels meet partway, never a hard step
        assert!(
            a[i] > 0.1 && a[i] < 0.9,
            "bass fades over the seam: {}",
            a[i]
        );
        assert!(
            b[i] > 0.1 && b[i] < 0.9,
            "mid fades in over the seam: {}",
            b[i]
        );
    }

    #[test]
    fn fold_puts_a_tone_on_its_note_and_fills_the_height() {
        let mut linear = [0.0f32; 512];
        let per = 22050.0 / 512.0;
        linear[(1000.0 / per) as usize] = 0.02;
        let mut peak = 0.0;
        let s = fold(&linear, 22050.0, &mut peak);
        let loud = (0..BINS).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
        assert!((loud as f32 - bin_of(1000.0)).abs() < 1.5);
        assert!(s[loud] > 0.99 && s[0] < 0.01);
        // silence after it stays low: the scale is remembered
        assert!(
            fold(&[0.0; 512], 22050.0, &mut peak)
                .iter()
                .all(|v| *v == 0.0)
        );
    }
}
