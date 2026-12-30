//! The phone's own wifi network (Hotspot.java holds it): asked for from the
//! drawer, its name and passphrase handed back by Android, and with them the
//! two codes another phone reads to reach the tracker: join, then open.

use crate::link::PORT;
use droid::net::Interface;
use std::ffi::{c_int, c_void};
use std::net::Ipv4Addr;
use std::sync::{Condvar, Mutex};
use tracker::{Control, Setting};

/// What Hotspot.java's thread is told next: 0 off, 1 on, 2 open the system's
/// tethering page.
static ASKS: (Mutex<Vec<c_int>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());
static STATE: Mutex<State> = Mutex::new(State::new());

#[derive(Clone, Debug, PartialEq, Eq)]
enum Status {
    Off,
    Asked,
    Up { ssid: String, passphrase: String },
    Blocked,
    Failed(i32),
}

struct State {
    status: Status,
    /// The interfaces as they were when it was asked for: the hotspot's is the new one.
    before: Vec<Interface>,
    /// What the drawer shows, made when the status or the addresses change.
    shown: Option<(Vec<Interface>, Vec<Control>)>,
}

impl State {
    const fn new() -> Self {
        Self {
            status: Status::Off,
            before: Vec::new(),
            shown: None,
        }
    }
}

fn ask(what: c_int) {
    ASKS.0.lock().unwrap().push(what);
    ASKS.1.notify_one();
}

/// Turn the hotspot on or off.
pub fn want(on: bool) {
    let mut s = STATE.lock().unwrap();
    if on == (s.status != Status::Off) && s.status != Status::Blocked {
        return;
    }
    if on {
        s.before = crate::net::interfaces();
    }
    s.status = if on { Status::Asked } else { Status::Off };
    s.shown = None;
    drop(s);
    ask(c_int::from(on));
}

/// Open the system's tethering page (ethernet tethering is switched there).
pub fn settings() {
    ask(2);
}

/// The hotspot's own address, when it is up.
pub fn address() -> Option<Ipv4Addr> {
    let s = STATE.lock().unwrap();
    matches!(s.status, Status::Up { .. })
        .then(|| droid::net::hotspot(&crate::net::interfaces(), &s.before))
        .flatten()
}

fn control(key: &str, label: String, value: Setting) -> Control {
    Control {
        key: key.into(),
        label,
        value,
        options: Vec::new(),
    }
}

pub(crate) fn code(key: &str, caption: String, text: &str) -> Control {
    // The controls are listed every frame and a code costs milliseconds to
    // lay out: each text's code is made once and kept (a handful of
    // addresses in a show).
    static MADE: Mutex<Vec<(String, (u16, Vec<bool>))>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap();
    let at = match made.iter().position(|(t, _)| t == text) {
        Some(at) => at,
        None => {
            if made.len() >= 16 {
                made.remove(0);
            }
            made.push((text.to_owned(), droid::qr::cells(text).unwrap_or_default()));
            made.len() - 1
        }
    };
    let (side, dark) = made[at].1.clone();
    control(key, caption, Setting::Code { side, dark })
}

/// The drawer's network controls: where the phone is, the hotspot's switch,
/// its two codes while it is up, and the way to the tethering page.
pub fn controls() -> Vec<Control> {
    let all = crate::net::interfaces();
    let mut s = STATE.lock().unwrap();
    if let Some((seen, list)) = &s.shown
        && *seen == all
    {
        return list.clone();
    }
    let spot = matches!(s.status, Status::Up { .. })
        .then(|| droid::net::hotspot(&all, &s.before))
        .flatten();
    let mut list = vec![control(
        "net.where",
        droid::net::summary(&all, spot),
        Setting::Code {
            side: 0,
            dark: Vec::new(),
        },
    )];
    // ! A hotspot Android has refused has no button: nothing it could do.
    let label = match &s.status {
        Status::Off | Status::Up { .. } => Some("HOTSPOT"),
        Status::Asked => Some("HOTSPOT (STARTING)"),
        Status::Blocked => None,
        Status::Failed(_) => Some("HOTSPOT (FAILED)"),
    };
    if let Some(label) = label {
        list.push(control(
            "net.hotspot",
            label.into(),
            Setting::On(matches!(s.status, Status::Asked | Status::Up { .. })),
        ));
    }
    list.push(control(
        "net.tether",
        "TETHER SETTINGS".into(),
        Setting::Press,
    ));
    if let Status::Up { ssid, passphrase } = &s.status {
        list.push(code(
            "net.join",
            format!("1  JOIN THE WIFI\n{ssid}\n{passphrase}"),
            &droid::net::wifi_join(ssid, passphrase),
        ));
        if let Some(ip) = spot {
            let url = format!("http://{ip}:{PORT}/tracker");
            list.push(code(
                "net.open",
                format!("2  OPEN THE TRACKER\n{url}"),
                &url,
            ));
        }
    }
    s.shown = Some((all, list.clone()));
    list
}

pub fn apply(key: &str, value: &Setting) -> bool {
    match (key, value) {
        ("net.hotspot", Setting::On(on)) => want(*on),
        ("net.tether", _) => settings(),
        _ => return false,
    }
    true
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Hotspot_awaitWanted(
    _env: *mut c_void,
    _class: *mut c_void,
) -> c_int {
    let mut asks = ASKS
        .1
        .wait_while(ASKS.0.lock().unwrap(), |a| a.is_empty())
        .unwrap();
    asks.remove(0)
}

/// A Java string as a Rust one; empty when it is null.
pub(crate) fn string(env: *mut jni_sys::JNIEnv, s: jni_sys::jstring) -> String {
    if s.is_null() {
        return String::new();
    }
    // ! `env` is the calling thread's JNI environment and `s` a live local reference.
    unsafe {
        let (Some(get), Some(release)) = ((**env).GetStringUTFChars, (**env).ReleaseStringUTFChars)
        else {
            return String::new();
        };
        let chars = get(env, s, std::ptr::null_mut());
        if chars.is_null() {
            return String::new();
        }
        let out = std::ffi::CStr::from_ptr(chars)
            .to_string_lossy()
            .into_owned();
        release(env, s, chars);
        out
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Hotspot_state(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    up: c_int,
    ssid: jni_sys::jstring,
    passphrase: jni_sys::jstring,
    why: c_int,
) {
    let (ssid, passphrase) = (string(env, ssid), string(env, passphrase));
    let mut s = STATE.lock().unwrap();
    s.status = match (up, &s.status) {
        // it was switched off meanwhile
        (1, Status::Off) => Status::Off,
        (1, _) => Status::Up { ssid, passphrase },
        (-1, _) => Status::Blocked,
        (-2, _) => Status::Failed(why),
        _ => Status::Off,
    };
    s.shown = None;
}
