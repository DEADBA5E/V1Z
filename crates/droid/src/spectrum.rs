//! The scene's spectrum from the microphone: a small real FFT over the tape's
//! recent samples, its power folded into [`scene::spectrum::BINS`] log-spaced
//! bins (spectr3's constant-Q layout, C1 up nine octaves). Kept here, not in
//! the android crate, so a host can test it. The android crate owns the one
//! tape and hands this its `recent` samples.

use scene::spectrum;
use std::f32::consts::TAU;

/// The FFT size: the tape keeps 4096 recent samples (85 ms at 48 kHz).
pub const FFT: usize = 4096;
/// The sample rate the tape is recorded at.
pub const RATE: f32 = 48_000.0;
/// Decibels under full scale that read as 0; 0 dB reads as 1.
const FLOOR_DB: f32 = -60.0;

/// A fixed radix-2 FFT plan: the Hann window, the bit-reversed order, and the
/// scratch the butterflies run in. Built once, so each frame only walks the
/// butterflies and folds their power into the bins.
pub struct Analyzer {
    window: Vec<f32>,
    rev: Vec<usize>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Analyzer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Analyzer")
            .field("n", &self.window.len())
            .finish()
    }
}

impl Analyzer {
    pub fn new() -> Self {
        let n = FFT;
        let window = (0..n)
            .map(|i| 0.5 - 0.5 * (TAU * (i as f32 + 0.5) / n as f32).cos())
            .collect();
        let mut rev = vec![0usize; n];
        let bits = n.trailing_zeros();
        for (i, r) in rev.iter_mut().enumerate() {
            *r = i.reverse_bits() >> (usize::BITS - bits);
        }
        Self {
            window,
            rev,
            re: vec![0.0; n],
            im: vec![0.0; n],
        }
    }

    /// The spectrum of `samples` (oldest first, any length): its power in
    /// [`scene::spectrum::BINS`] log-spaced bins, each 0..1 on a fixed
    /// -60 dB to full-scale range.
    pub fn bins(&mut self, samples: &[i16]) -> [f32; spectrum::BINS] {
        let n = FFT;
        // The most recent `n` samples, windowed, oldest first; the rest zero.
        let skip = samples.len().saturating_sub(n);
        for (i, r) in self.re.iter_mut().enumerate() {
            let s = samples.get(skip + i).copied().unwrap_or(0);
            *r = f32::from(s) / 32768.0 * self.window[i];
        }
        self.im.fill(0.0);

        // Bit-reversal permutation, then the in-place butterflies.
        for i in 0..n {
            let j = self.rev[i];
            if i < j {
                self.re.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let (wr, wi) = (-TAU / len as f32).sin_cos();
            for start in (0..n).step_by(len) {
                let (mut cr, mut ci) = (1.0f32, 0.0f32);
                for k in 0..half {
                    let (er, ei) = (self.re[start + k], self.im[start + k]);
                    let (or, oi) = (self.re[start + k + half], self.im[start + k + half]);
                    let (tr, ti) = (or * cr - oi * ci, or * ci + oi * cr);
                    self.re[start + k] = er + tr;
                    self.im[start + k] = ei + ti;
                    self.re[start + k + half] = er - tr;
                    self.im[start + k + half] = ei - ti;
                    let (nr, ni) = (cr * wr - ci * wi, cr * wi + ci * wr);
                    cr = nr;
                    ci = ni;
                }
            }
            len <<= 1;
        }

        // Fold the positive-frequency power into the log bins.
        let mut power = [0.0f32; spectrum::BINS];
        let mut count = [0u32; spectrum::BINS];
        for k in 0..n / 2 {
            let f = k as f32 * RATE / n as f32;
            let b = spectrum::bin_of(f).floor();
            if b < 0.0 {
                continue;
            }
            let b = b as usize;
            if b >= spectrum::BINS {
                break;
            }
            power[b] += self.re[k] * self.re[k] + self.im[k] * self.im[k];
            count[b] += 1;
        }

        let mut out = spectrum::silence();
        for b in 0..spectrum::BINS {
            if count[b] == 0 {
                continue;
            }
            // The mean power of the band, as a full-scale amplitude: a Hann
            // window's coherent gain is a half, so a full-scale sine reads 1.
            let mag = 2.0 * (power[b] / count[b] as f32).sqrt() / n as f32;
            let db = 20.0 * mag.max(1e-6).log10();
            out[b] = ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, n: usize, amp: f32) -> Vec<i16> {
        (0..n)
            .map(|i| (TAU * hz * i as f32 / RATE).sin() * amp * 32767.0)
            .map(|v| v as i16)
            .collect()
    }

    #[test]
    fn silence_reads_zero_everywhere() {
        let mut a = Analyzer::new();
        let s = a.bins(&vec![0i16; FFT]);
        assert!(s.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn a_loud_sine_lands_in_its_log_bin() {
        let mut a = Analyzer::new();
        // 750 Hz is exactly FFT bin 64, so the energy is one clean line; its
        // log bin is bin_of(750) ~ 54.
        let s = a.bins(&sine(750.0, FFT, 1.0));
        let (peak, at) =
            s.iter().enumerate().fold(
                (0.0f32, 0usize),
                |best, (i, &v)| if v > best.0 { (v, i) } else { best },
            );
        let want = spectrum::bin_of(750.0).round() as usize;
        assert!(
            (at as i32 - want as i32).abs() <= 1,
            "peak bin {at}, wanted ~{want}"
        );
        assert!(peak > 0.7, "peak {peak}");
        // The bass floor and the very top stay down.
        assert!(s[0] < 0.2 && s[spectrum::BINS - 1] < 0.2);
    }

    #[test]
    fn a_low_sine_sits_below_a_high_one() {
        let mut a = Analyzer::new();
        let low = a.bins(&sine(93.75, FFT, 1.0)); // FFT bin 8, log bin ~18
        let high = a.bins(&sine(1500.0, FFT, 1.0)); // log bin ~66
        let peak = |s: &[f32; spectrum::BINS]| {
            s.iter().enumerate().fold(
                (0.0f32, 0usize),
                |b, (i, &v)| if v > b.0 { (v, i) } else { b },
            )
        };
        let (_, low_at) = peak(&low);
        let (_, high_at) = peak(&high);
        assert!(
            low_at < high_at,
            "low {low_at} should sit below high {high_at}"
        );
    }

    #[test]
    fn short_input_pads_and_still_reads() {
        let mut a = Analyzer::new();
        let s = a.bins(&sine(750.0, FFT / 4, 1.0));
        // A quarter of a window is quieter and smeared by the padding, but it
        // still reads a clear line rather than silence.
        assert!(
            s.iter().any(|v| *v > 0.2),
            "a quarter window still has a peak"
        );
    }
}
