use crate::sender::{Port, Universe};
use std::ffi::c_void;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::time::{Duration, Instant};

const BAUD_250K: u16 = 12;
const BREAK: u16 = 0x4000;
const BREAK_TIME: Duration = Duration::from_micros(200);
const EMPTY: u8 = 0x40;
const FRAME: Duration = Duration::from_millis(100);
const FRAMING_8N2: u16 = 0x1008;
const OUT: u32 = 2;
const POLL: Duration = Duration::from_millis(1);
const RTS_OFF: u16 = 0x0200;
const TIMEOUT_MS: u32 = 200;

const RESET: u8 = 0;
const MODEM: u8 = 1;
const FLOW: u8 = 2;
const BAUD: u8 = 3;
const DATA: u8 = 4;
const STATUS: u8 = 5;

#[repr(C)]
struct Control {
    kind: u8,
    request: u8,
    value: u16,
    index: u16,
    length: u16,
    timeout: u32,
    data: *mut c_void,
}

#[repr(C)]
struct Bulk {
    endpoint: u32,
    length: u32,
    timeout: u32,
    data: *mut c_void,
}

const fn request<T>(number: u32) -> u32 {
    3 << 30 | (size_of::<T>() as u32) << 16 | (b'U' as u32) << 8 | number
}

pub struct OpenDmx {
    usb: OwnedFd,
}

impl OpenDmx {
    // ! The descriptor is a usbfs device whose first interface is already claimed.
    pub fn new(usb: OwnedFd) -> io::Result<Self> {
        let port = Self { usb };
        for (request, value) in [(RESET, 0), (BAUD, BAUD_250K), (DATA, FRAMING_8N2), (FLOW, 0), (MODEM, RTS_OFF)] {
            port.set(request, value)?;
        }
        Ok(port)
    }

    fn ioctl<T>(&self, number: u32, arg: &mut T) -> io::Result<usize> {
        let n = unsafe { libc::ioctl(self.usb.as_raw_fd(), request::<T>(number) as _, arg as *mut T) };
        usize::try_from(n).map_err(|_| io::Error::last_os_error())
    }

    fn set(&self, request: u8, value: u16) -> io::Result<()> {
        let mut control = Control { kind: 0x40, request, value, index: 0, length: 0, timeout: TIMEOUT_MS, data: std::ptr::null_mut() };
        self.ioctl(0, &mut control).map(drop)
    }

    fn sent(&self) -> io::Result<bool> {
        let mut status = [0u8; 2];
        let mut control = Control { kind: 0xc0, request: STATUS, value: 0, index: 0, length: 2, timeout: TIMEOUT_MS, data: status.as_mut_ptr().cast() };
        self.ioctl(0, &mut control)?;
        Ok(status[1] & EMPTY != 0)
    }
}

impl Port for OpenDmx {
    fn send(&mut self, universe: &Universe) -> io::Result<()> {
        self.set(DATA, FRAMING_8N2 | BREAK)?;
        std::thread::sleep(BREAK_TIME);
        self.set(DATA, FRAMING_8N2)?;
        let start = Instant::now();
        let mut frame = [0u8; 513];
        frame[1..].copy_from_slice(universe);
        let mut bulk = Bulk { endpoint: OUT, length: frame.len() as u32, timeout: TIMEOUT_MS, data: frame.as_mut_ptr().cast() };
        if self.ioctl(2, &mut bulk)? != frame.len() {
            return Err(io::ErrorKind::WriteZero.into());
        }
        while !self.sent()? {
            if start.elapsed() > FRAME {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(POLL);
        }
        Ok(())
    }
}
