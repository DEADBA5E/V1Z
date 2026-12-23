#[cfg(windows)]
mod capture;
#[cfg(unix)]
mod socket;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const RING: usize = 8192;
const LIVE: Duration = Duration::from_millis(1500);

struct Ring {
    frames: Vec<[i16; 2]>,
    pos: usize,
    last_sound: Option<Instant>,
}

pub struct Pcm {
    ring: Mutex<Ring>,
    connected: AtomicBool,
}

impl Pcm {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            ring: Mutex::new(Ring { frames: vec![[0; 2]; RING], pos: 0, last_sound: None }),
            connected: AtomicBool::new(false),
        })
    }

    fn set_connected(&self, connected: bool) {
        self.connected.store(connected, Ordering::Relaxed);
    }

    fn push(&self, frames: impl IntoIterator<Item = [i16; 2]>) {
        let mut ring = self.ring.lock().unwrap();
        let (mut energy, mut n) = (0f64, 0usize);
        for [l, r] in frames {
            energy += (l as f64).powi(2) + (r as f64).powi(2);
            n += 1;
            let pos = ring.pos;
            ring.frames[pos] = [l, r];
            ring.pos = (pos + 1) % RING;
        }
        if n > 0 && (energy / (n as f64 * 2.0)).sqrt() / 32768.0 > 0.0005 {
            ring.last_sound = Some(Instant::now());
        }
    }

    pub fn live(&self) -> bool {
        self.connected.load(Ordering::Relaxed) && self.ring.lock().unwrap().last_sound.is_some_and(|t| t.elapsed() < LIVE)
    }

    pub fn window(&self, n: usize) -> Option<(Vec<u8>, Vec<u8>)> {
        if !self.live() {
            return None;
        }
        let ring = self.ring.lock().unwrap();
        let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let [a, b] = ring.frames[(ring.pos + RING - n + i) % RING];
            l.push(((a / 256) as i8) as u8);
            r.push(((b / 256) as i8) as u8);
        }
        Some((l, r))
    }
}
