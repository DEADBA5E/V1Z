use std::time::{Duration, Instant};

const FULL_MS: f32 = 17.5;
const HALF: Duration = Duration::from_nanos(33_333_333);
const HALF_MS: f32 = 35.0;
const SETTLE: Duration = Duration::from_secs(3);
const STRIKES: u32 = 2;
const WINDOW: Duration = Duration::from_secs(2);

pub struct Pace {
    due: Instant,
    frames: u32,
    half: bool,
    strikes: u32,
    window: Instant,
}

impl Pace {
    pub fn new() -> Self {
        let now = Instant::now();
        Self { due: now, frames: 0, half: false, strikes: 0, window: now + SETTLE }
    }

    pub fn too_slow(&mut self) -> bool {
        let now = Instant::now();
        if now < self.window {
            return false;
        }
        self.frames += 1;
        let elapsed = now - self.window;
        if elapsed < WINDOW {
            return false;
        }
        let ms = elapsed.as_secs_f32() * 1000.0 / self.frames as f32;
        self.frames = 0;
        self.window = now;
        self.strikes = if ms > HALF_MS { self.strikes + 1 } else { 0 };
        if !self.half && ms > FULL_MS {
            self.half = true;
            self.due = now;
            eprintln!("v1z: {:.0} fps, holding 30", 1000.0 / ms);
        }
        self.strikes >= STRIKES
    }

    pub fn wait(&mut self) {
        if !self.half {
            return;
        }
        let now = Instant::now();
        self.due = (self.due + HALF).max(now);
        std::thread::sleep(self.due - now);
    }
}
