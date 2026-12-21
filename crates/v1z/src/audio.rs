use std::io::Read;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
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
    pub fn spawn(path: PathBuf, log: impl Fn(String) + Send + 'static) -> std::sync::Arc<Self> {
        let pcm = std::sync::Arc::new(Self {
            ring: Mutex::new(Ring { frames: vec![[0; 2]; RING], pos: 0, last_sound: None }),
            connected: AtomicBool::new(false),
        });
        let me = pcm.clone();
        std::thread::Builder::new()
            .name("pcm".into())
            .spawn(move || {
                let mut waiting = false;
                loop {
                    match UnixStream::connect(&path) {
                        Ok(stream) => {
                            log(format!("recorder PCM connected ({})", path.display()));
                            waiting = false;
                            me.connected.store(true, Ordering::Relaxed);
                            let reason = me.read(stream);
                            me.connected.store(false, Ordering::Relaxed);
                            log(format!("recorder PCM disconnected: {reason}"));
                        }
                        Err(e) if !waiting => {
                            log(format!("waiting for recorder PCM at {} ({e}); using the test pulse", path.display()));
                            waiting = true;
                        }
                        Err(_) => {}
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            })
            .expect("spawn pcm thread");
        pcm
    }

    fn read(&self, mut stream: UnixStream) -> String {
        let mut buf = vec![0u8; 16384];
        let mut carry = Vec::new();
        loop {
            let n = match stream.read(&mut buf) {
                Ok(0) => return "closed".into(),
                Ok(n) => n,
                Err(e) => return e.to_string(),
            };
            carry.extend_from_slice(&buf[..n]);
            let frames = carry.len() / 4;
            let mut ring = self.ring.lock().unwrap();
            let mut energy = 0f64;
            for f in carry[..frames * 4].chunks_exact(4) {
                let l = i16::from_le_bytes([f[0], f[1]]);
                let r = i16::from_le_bytes([f[2], f[3]]);
                energy += (l as f64).powi(2) + (r as f64).powi(2);
                let pos = ring.pos;
                ring.frames[pos] = [l, r];
                ring.pos = (pos + 1) % RING;
            }
            if frames > 0 && (energy / (frames as f64 * 2.0)).sqrt() / 32768.0 > 0.0005 {
                ring.last_sound = Some(Instant::now());
            }
            carry.drain(..frames * 4);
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
