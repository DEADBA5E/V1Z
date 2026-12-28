use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

pub type Universe = [u8; 512];

const DARK_FRAMES: usize = 3;
const RETRY: Duration = Duration::from_millis(20);
const TRIES: u32 = 5;

pub trait Port: Send + 'static {
    fn send(&mut self, universe: &Universe) -> io::Result<()>;
}

pub struct Sender {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Sender {
    pub fn spawn(mut port: impl Port, mut next: impl FnMut() -> Universe + Send + 'static, lost: impl FnOnce(io::Error) + Send + 'static) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new().name("dmx".into()).spawn(move || {
            hurry();
            let mut failed = 0;
            while !stopped.load(Ordering::Relaxed) {
                match port.send(&next()) {
                    Ok(()) => failed = 0,
                    Err(e) if failed + 1 >= TRIES => return lost(e),
                    Err(_) => {
                        failed += 1;
                        std::thread::sleep(RETRY);
                    }
                }
            }
            for _ in 0..DARK_FRAMES {
                let _ = port.send(&[0; 512]);
            }
        })?;
        Ok(Self { stop, thread: Some(thread) })
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(target_os = "android")]
fn hurry() {
    unsafe { libc::setpriority(libc::PRIO_PROCESS as _, 0, -10) };
}

#[cfg(not(target_os = "android"))]
fn hurry() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::mpsc;

    struct Fake {
        fails: bool,
        sent: Arc<Mutex<Vec<u8>>>,
    }

    impl Port for Fake {
        fn send(&mut self, universe: &Universe) -> io::Result<()> {
            std::thread::sleep(Duration::from_millis(1));
            if self.fails {
                return Err(io::Error::other("unplugged"));
            }
            self.sent.lock().unwrap().push(universe[0]);
            Ok(())
        }
    }

    #[test]
    fn goes_dark_when_dropped() {
        let sent = Arc::new(Mutex::new(vec![]));
        let sender = Sender::spawn(Fake { fails: false, sent: sent.clone() }, || [9; 512], |e| panic!("{e}")).unwrap();
        while sent.lock().unwrap().len() < 5 {
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(sender);
        let sent = sent.lock().unwrap();
        assert_eq!(sent[..5], [9; 5]);
        assert_eq!(sent[sent.len() - DARK_FRAMES..], [0; DARK_FRAMES]);
    }

    #[test]
    fn says_when_the_adapter_is_gone() {
        let (tx, rx) = mpsc::channel();
        let _sender = Sender::spawn(Fake { fails: true, sent: Arc::default() }, || [9; 512], move |e| tx.send(e.to_string()).unwrap()).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "unplugged");
    }
}
