//! Holding a rate that the loop's own rate does not divide: the stream's 24
//! frames a second out of a show drawn 60 times a second.

use std::time::{Duration, Instant};

/// How early a frame may be taken: the loop's ticks are not exact.
const EARLY: Duration = Duration::from_millis(4);

/// Whether a frame is due at `now`, and when the one after is counted from.
/// `last` is when the last frame was due (not when it was drawn), so the
/// error of one tick is not carried into the next; a loop that fell more
/// than a frame behind starts again from `now`, never bursting to catch up.
pub fn due(last: Option<Instant>, now: Instant, frame: Duration) -> (bool, Option<Instant>) {
    let Some(last) = last else {
        return (true, Some(now));
    };
    let at = last + frame;
    if now + EARLY < at {
        return (false, Some(last));
    }
    let behind = now.saturating_duration_since(at);
    (true, Some(if behind > frame { now } else { at }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames taken in `seconds` of a loop ticking `hz` times a second.
    fn taken(hz: u32, fps: u32, seconds: u32) -> u32 {
        let (start, tick) = (Instant::now(), Duration::from_secs(1) / hz);
        let frame = Duration::from_secs(1) / fps;
        let (mut last, mut n) = (None, 0);
        for i in 0..hz * seconds {
            let (due, next) = due(last, start + tick * i, frame);
            last = next;
            n += u32::from(due);
        }
        n
    }

    #[test]
    fn the_rate_asked_is_the_rate_sent() {
        // 24 out of 60 was 20: every third frame, the nearest that divides
        for (hz, fps) in [(60, 24), (60, 30), (60, 60), (60, 25), (120, 24), (50, 30)] {
            let n = taken(hz, fps, 10);
            assert!((n as i32 - fps as i32 * 10).abs() <= 1, "{fps} of {hz}: {n}");
        }
        // a loop slower than the stream gives what it has, never more
        assert_eq!(taken(30, 60, 10), 300);
    }

    #[test]
    fn a_stall_is_not_caught_up() {
        let (t0, frame) = (Instant::now(), Duration::from_millis(40));
        let (due0, last) = due(None, t0, frame);
        assert!(due0);
        // two seconds away: one frame now, and the count starts here
        let back = t0 + Duration::from_secs(2);
        let (due1, last) = due(last, back, frame);
        assert_eq!((due1, last), (true, Some(back)));
        assert!(!due(last, back + Duration::from_millis(10), frame).0);
    }
}
