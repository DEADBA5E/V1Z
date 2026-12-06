use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub enum Pixels {
    #[cfg(target_os = "linux")]
    DmaBuf {
        fd: std::os::fd::OwnedFd,
        fourcc: u32,
        modifier: u64,
        stride: u32,
        offset: u32,
    },
    Cpu {
        data: Vec<u8>,
        stride: u32,
        bgra: bool,
    },
}

pub struct Frame {
    pub id: usize,
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
    pub arrived: Instant,
}

pub trait OverlaySink: Send + Sync {
    fn frame_done(&self, id: usize);
    fn release(&self, id: usize);
}

#[derive(Default)]
pub struct Mailbox {
    slot: Mutex<Option<Frame>>,
    generation: AtomicU64,
    produced: AtomicU64,
}

impl Mailbox {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn put(&self, frame: Frame) -> Option<Frame> {
        self.produced.fetch_add(1, Ordering::Relaxed);
        self.slot.lock().unwrap().replace(frame)
    }

    pub fn take(&self) -> Option<Frame> {
        self.slot.lock().unwrap().take()
    }

    pub fn bump_generation(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    pub fn produced(&self) -> u64 {
        self.produced.load(Ordering::Relaxed)
    }
}
