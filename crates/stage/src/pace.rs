use web_time::{Duration, Instant};

const SETTLE: Duration = Duration::from_secs(3);
const SLACK: f64 = 1.05;
const STRIKES: u32 = 2;
const WINDOW: Duration = Duration::from_secs(2);

fn refreshes(period: Duration, fps: f64) -> Duration {
    let n = (1.0 / fps / period.as_secs_f64() - 0.1).ceil().max(1.0);
    period.mul_f64(n)
}

#[derive(Debug)]
pub struct Pace {
    due: Instant,
    frames: u32,
    full: Duration,
    half: Duration,
    holding: bool,
    strikes: u32,
    window: Instant,
}

impl Pace {
    pub fn new(period: Duration, now: Instant) -> Self {
        Self { due: now, frames: 0, full: refreshes(period, 60.0), half: refreshes(period, 30.0), holding: false, strikes: 0, window: now + SETTLE }
    }

    pub fn restart(&mut self, now: Instant) {
        *self = Self { due: now, frames: 0, holding: false, strikes: 0, window: now + SETTLE, ..*self };
    }

    pub fn too_slow(&mut self, now: Instant) -> bool {
        if now < self.window {
            return false;
        }
        self.frames += 1;
        let elapsed = now - self.window;
        if elapsed < WINDOW {
            return false;
        }
        let frame = elapsed.as_secs_f64() / self.frames as f64;
        self.frames = 0;
        self.window = now;
        let misses = |target: Duration| frame > target.as_secs_f64() * SLACK;
        self.strikes = if misses(self.half) { self.strikes + 1 } else { 0 };
        if !self.holding && misses(self.full) {
            self.holding = true;
            self.due = now;
        }
        self.strikes >= STRIKES
    }

    pub fn held(&self) -> bool {
        self.holding
    }

    pub fn wait(&mut self, now: Instant) -> Duration {
        if !self.holding {
            return Duration::ZERO;
        }
        self.due = (self.due + self.half).max(now);
        self.due - now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(refresh: f64, frame_ms: f64) -> (bool, bool) {
        let period = Duration::from_secs_f64(1.0 / refresh);
        let mut now = Instant::now();
        let mut pace = Pace::new(period, now);
        for _ in 0..(8000.0 / frame_ms) as u32 {
            let vsyncs = (frame_ms / 1000.0 / period.as_secs_f64() - 0.01).ceil().max(1.0);
            now += period.mul_f64(vsyncs);
            if pace.too_slow(now) {
                return (true, pace.holding);
            }
        }
        (false, pace.holding)
    }

    #[test]
    fn keeps_up_at_any_refresh_rate() {
        for (refresh, frame_ms, slow, holding) in [
            (60.0, 10.0, false, false),
            (60.0, 25.0, false, true),
            (60.0, 40.0, true, true),
            (59.94, 10.0, false, false),
            (59.94, 30.0, false, true),
            (120.0, 10.0, false, false),
            (120.0, 30.0, false, true),
            (50.0, 10.0, false, false),
            (50.0, 30.0, false, true),
            (50.0, 45.0, true, true),
            (30.0, 10.0, false, false),
            (25.0, 10.0, false, false),
            (24.0, 10.0, false, false),
            (23.976, 30.0, false, false),
            (24.0, 60.0, true, true),
        ] {
            assert_eq!(run(refresh, frame_ms), (slow, holding), "{frame_ms} ms frames at {refresh} Hz");
        }
    }

    #[test]
    fn restarts_for_the_next_preset() {
        let t0 = Instant::now();
        let mut pace = Pace::new(Duration::from_secs_f64(1.0 / 60.0), t0);
        let at = |s: f64| t0 + Duration::from_secs_f64(s);
        assert!(!pace.too_slow(at(5.1)), "one slow window");
        pace.restart(at(5.2));
        assert!(!pace.too_slow(at(10.4)), "strikes don't carry over");
        assert!(pace.too_slow(at(12.5)));
    }
}
