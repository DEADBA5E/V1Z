//! A USB camera's isochronous stream, which Android's own USB classes can't
//! read: Camera.java claims and configures the camera, this moves its packets.

use droid::uvc::Frames;
use std::ffi::{c_int, c_uint, c_void};
use std::io::{Error, ErrorKind, Result};
use std::time::{Duration, Instant};

const TRANSFERS: usize = 32;
// ! Each transfer is one contiguous kernel buffer: larger ones fail on a projector short of memory.
const PACKETS: usize = 8;
const SILENCE: Duration = Duration::from_secs(3);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Packet {
    length: c_uint,
    actual: c_uint,
    status: c_uint,
}

#[repr(C)]
struct Urb {
    kind: u8,
    endpoint: u8,
    status: c_int,
    flags: c_uint,
    buffer: *mut c_void,
    buffer_length: c_int,
    actual_length: c_int,
    start_frame: c_int,
    packets: c_int,
    errors: c_int,
    signal: c_uint,
    context: *mut c_void,
}

#[repr(C)]
struct Transfer {
    urb: Urb,
    packets: [Packet; PACKETS],
}

#[repr(C)]
struct DriverCall {
    interface: c_int,
    code: c_int,
    data: *mut c_void,
}

const fn request(direction: u32, number: u32, size: usize) -> u32 {
    direction << 30 | (size as u32) << 16 | (b'U' as u32) << 8 | number
}

const SUBMIT: u32 = request(2, 10, size_of::<Urb>());
const DISCARD: u32 = request(0, 11, 0);
const REAP_NOW: u32 = request(1, 13, size_of::<*mut c_void>());
const DRIVER: u32 = request(3, 18, size_of::<DriverCall>());
const CONNECT: u32 = request(0, 23, 0);
const ISOCHRONOUS: u8 = 0;
const AS_SOON_AS_POSSIBLE: c_uint = 2;

/// Safety: `arg` must be what the request expects.
unsafe fn control<T>(fd: c_int, request: u32, arg: *mut T) -> Result<()> {
    match unsafe { libc::ioctl(fd, request as _, arg) } {
        ..0 => Err(Error::last_os_error()),
        _ => Ok(()),
    }
}

pub struct Stream {
    fd: c_int,
    packet: usize,
    transfers: Vec<(*mut Transfer, *mut u8)>,
    flying: usize,
    frames: Frames,
}

impl Stream {
    /// Java holds `fd` open, with its streaming interface claimed, until the
    /// stream is dropped.
    pub fn start(fd: c_int, endpoint: u8, packet: usize, most: usize) -> Result<Self> {
        let mut stream = Self { fd, packet, transfers: vec![], flying: 0, frames: Frames::new(most) };
        for _ in 0..TRANSFERS {
            let size = packet * PACKETS;
            let buffer = Box::into_raw(vec![0u8; size].into_boxed_slice()).cast::<u8>();
            let transfer = Box::into_raw(Box::new(Transfer {
                urb: Urb {
                    kind: ISOCHRONOUS,
                    endpoint,
                    status: 0,
                    flags: AS_SOON_AS_POSSIBLE,
                    buffer: buffer.cast(),
                    buffer_length: size as c_int,
                    actual_length: 0,
                    start_frame: 0,
                    packets: PACKETS as c_int,
                    errors: 0,
                    signal: 0,
                    context: std::ptr::null_mut(),
                },
                packets: [Packet { length: packet as c_uint, ..Default::default() }; PACKETS],
            }));
            stream.transfers.push((transfer, buffer));
            stream.submit(transfer)?;
        }
        Ok(stream)
    }

    fn submit(&mut self, transfer: *mut Transfer) -> Result<()> {
        // ! The transfer and its buffer stay allocated until the kernel hands them back or `drop` leaks them.
        unsafe { control(self.fd, SUBMIT, transfer) }?;
        self.flying += 1;
        Ok(())
    }

    fn reap(&mut self) -> Result<*mut Transfer> {
        let mut done: *mut Transfer = std::ptr::null_mut();
        unsafe { control(self.fd, REAP_NOW, &mut done) }?;
        self.flying -= 1;
        Ok(done)
    }

    /// The next whole picture after `skip` others.
    pub fn next(&mut self, mut skip: usize) -> Result<Vec<u8>> {
        let mut heard = Instant::now();
        while heard.elapsed() < SILENCE {
            let done = match self.reap() {
                Ok(done) => done,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    let mut ready = libc::pollfd { fd: self.fd, events: libc::POLLOUT, revents: 0 };
                    unsafe { libc::poll(&mut ready, 1, 30) };
                    continue;
                }
                Err(e) => return Err(e),
            };
            let mut found = None;
            // ! A reaped transfer is one of `transfers`, and the kernel no longer writes to it.
            let (packets, buffer) = unsafe { ((*done).packets, (*done).urb.buffer.cast::<u8>()) };
            for (i, p) in packets.iter().enumerate() {
                if p.status != 0 || p.actual == 0 {
                    continue;
                }
                heard = Instant::now();
                let bytes = unsafe { std::slice::from_raw_parts(buffer.add(i * self.packet), (p.actual as usize).min(self.packet)) };
                if let Some(picture) = self.frames.take(bytes) {
                    if skip == 0 && found.is_none() {
                        found = Some(picture);
                    }
                    skip = skip.saturating_sub(1);
                }
            }
            self.submit(done)?;
            if let Some(picture) = found {
                return Ok(picture);
            }
        }
        Err(ErrorKind::TimedOut.into())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        for (transfer, _) in &self.transfers {
            let _ = unsafe { control(self.fd, DISCARD, *transfer) };
        }
        let since = Instant::now();
        while self.flying > 0 && since.elapsed() < Duration::from_secs(1) {
            match self.reap() {
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => break,
                Ok(_) => {}
            }
        }
        if self.flying > 0 {
            return;
        }
        for (transfer, buffer) in self.transfers.drain(..) {
            // ! Nothing is in flight, so both allocations are ours alone again.
            unsafe {
                drop(Box::from_raw(transfer));
                drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(buffer, self.packet * PACKETS)));
            }
        }
    }
}

// ! The pointers are the stream's own allocations; whoever holds the stream may use them.
unsafe impl Send for Stream {}

/// Hand the camera back to the system's own driver.
pub fn give_back(fd: c_int) {
    for interface in 0..2 {
        let mut call = DriverCall { interface, code: CONNECT as c_int, data: std::ptr::null_mut() };
        let _ = unsafe { control(fd, DRIVER, &mut call) };
    }
}
