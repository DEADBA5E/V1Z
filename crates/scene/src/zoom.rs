//! The endless zoom. A scene's `u.zoom` is its depth in e-folds: the picture
//! is magnified `exp(u.zoom)` times. [`advance`] deepens it each frame by a
//! speed that rides the bass, and it never resets.
//!
//! No float can count a zoom that never ends, so a scene that zooms into a
//! self-similar place says how deep one repeat of its picture is, in a comment
//! (`// zoom-period: 0.8517678`), and the depth is kept inside that period:
//! at the wrap the picture is the one it started from, so nothing is seen.
//! A scene that names no period gets the depth as it grows.

/// The period a scene declares, if it does: `// zoom-period: <e-folds>`.
pub fn period(source: &str) -> Option<f64> {
    source
        .lines()
        .filter_map(|l| l.trim().strip_prefix("// zoom-period:"))
        .filter_map(|v| v.trim().parse::<f64>().ok())
        .find(|p| p.is_finite() && *p > 0.0)
}

/// One frame's step of the zoom. `bass` is 0..1 (the band MilkDrop hears);
/// `dt` is the frame time in seconds. Returns the next depth, inside the
/// scene's period when it has one.
pub fn advance(depth: f64, bass: f32, dt: f32, period: Option<f64>) -> f64 {
    let bass = f64::from(bass.clamp(0.0, 1.0));
    let dt = f64::from(dt.max(0.0));
    // 0.35 e-folds a second at rest to 2.25 with the bass pegged: a kick picks the zoom up.
    let next = depth.max(0.0) + (0.35 + 1.9 * bass) * dt;
    match period {
        Some(p) => next.rem_euclid(p),
        None => next,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_scenes_period() {
        assert_eq!(
            period("// x\n  // zoom-period: 0.85\nfn fs() {}"),
            Some(0.85)
        );
        assert_eq!(period("// zoom-period: nope\n// zoom-period: -1"), None);
        assert_eq!(period("fn fs() {}"), None);
    }

    #[test]
    fn deepens_for_hours_and_stays_inside_its_period() {
        let p = 0.8517678;
        let (mut depth, mut wraps, mut total) = (0.0f64, 0u32, 0.0f64);
        // three hours at 60 fps
        for i in 0..(3 * 3600 * 60) {
            let bass = if i % 30 == 0 { 1.0 } else { 0.1 };
            let next = advance(depth, bass, 1.0 / 60.0, Some(p));
            assert!((0.0..p).contains(&next));
            let step = (next - depth).rem_euclid(p);
            // every frame moves it on by a frame's worth: it never stalls and never jumps
            assert!(step > 0.005 && step < 0.04, "step {step}");
            wraps += u32::from(next < depth);
            total += step;
            depth = next;
        }
        assert!(
            wraps > 5000,
            "it has been round its period thousands of times"
        );
        assert!(total > 5000.0);
    }

    #[test]
    fn without_a_period_it_just_deepens() {
        let a = advance(10.0, 0.0, 1.0 / 60.0, None);
        let b = advance(10.0, 1.0, 1.0 / 60.0, None);
        assert!(a > 10.0 && b > a, "the bass speeds the zoom up");
    }

    #[test]
    fn clamps_bad_inputs() {
        assert_eq!(
            advance(1.0, -1.0, 1.0 / 60.0, None),
            advance(1.0, 0.0, 1.0 / 60.0, None)
        );
        assert_eq!(advance(1.0, 1.0, -5.0, None), 1.0);
    }
}
