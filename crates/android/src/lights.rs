use dmx::OpenDmx;
use hud::protocol::LightsStatus;
use hud::{Hub, Level};
use std::ffi::{c_int, c_void};
use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const RETRY: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Again,
    Permission,
}

enum Plugged {
    Blocked,
    Usb(io::Result<OwnedFd>),
}

static ASKED: (Mutex<Option<Ask>>, Condvar) = (Mutex::new(None), Condvar::new());
static PLUGGED: Mutex<Option<Plugged>> = Mutex::new(None);

fn wake(ask: Ask) {
    ASKED.0.lock().unwrap().replace(ask);
    ASKED.1.notify_one();
}

pub fn ask() {
    wake(Ask::Permission);
}

#[derive(Default)]
pub struct Plug {
    lost: Option<Instant>,
}

impl Plug {
    pub fn check(&mut self, hub: &Arc<Hub>) {
        if let Some(plugged) = PLUGGED.lock().unwrap().take() {
            connect(hub, plugged);
        }
        if hub.read(|s| s.lights) != LightsStatus::Unplugged {
            self.lost = None;
        } else if self.lost.get_or_insert_with(Instant::now).elapsed() >= RETRY {
            self.lost = None;
            wake(Ask::Again);
        }
    }
}

fn connect(hub: &Arc<Hub>, plugged: Plugged) {
    let connected = match plugged {
        Plugged::Blocked => {
            hub.log("lights", Level::Warn, "V1Z needs permission to use the DMX adapter");
            return hub.update(|s| s.lights = LightsStatus::Blocked);
        }
        Plugged::Usb(usb) => usb.and_then(OpenDmx::new).and_then(|port| hub.lights().connect(hub, port)),
    };
    if let Err(e) = connected {
        hub.log("lights", Level::Warn, format!("can't use the DMX adapter: {e}"));
        hub.update(|s| s.lights = LightsStatus::Unplugged);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Dmx_awaitAsk(_env: *mut c_void, _class: *mut c_void) -> bool {
    ASKED.1.wait_while(ASKED.0.lock().unwrap(), |asked| asked.is_none()).unwrap().take() == Some(Ask::Permission)
}

// ! Java closes its descriptor after this. The copy keeps the claimed interface.
#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Dmx_connect(_env: *mut c_void, _class: *mut c_void, fd: c_int) {
    let plugged = if fd < 0 { Plugged::Blocked } else { Plugged::Usb(unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()) };
    *PLUGGED.lock().unwrap() = Some(plugged);
}
