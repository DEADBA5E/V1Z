//! The display the picture goes to, as MainActivity.java reports it: its
//! name, the mode it is in, the modes it offers, and whether Android let the
//! app present on it. The drawer says so, picks a mode (kept in a file, by
//! the display's name) and asks for the presentation again; the logic is
//! `droid::display`.

use droid::display::{AUTO, Kept, Seen, Status};
use std::ffi::{c_int, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use tracker::{Control, Setting};

/// What `awaitOutput` answers besides a mode id (0 leaves the mode to
/// Android): take the presentation down and present again.
const AGAIN: c_int = -1;

/// What MainActivity.java's thread is told next: a mode id, or [`AGAIN`].
static ASKS: (Mutex<Vec<c_int>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());
static STATE: Mutex<Option<State>> = Mutex::new(None);
/// This device's own screen is the picture (a TV, a projector): with no other
/// display there is no output to speak of.
static SOLO: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct State {
    seen: Seen,
    kept: Kept,
    file: Option<PathBuf>,
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(STATE.lock().unwrap().get_or_insert_with(State::default))
}

fn ask(what: c_int) {
    ASKS.0.lock().unwrap().push(what);
    ASKS.1.notify_one();
}

/// Read the modes kept in `file`, and keep changes there from now on. A
/// display that was reported before this gets its kept mode now.
pub fn restore(file: PathBuf) {
    let kept = Kept::parse(&std::fs::read_to_string(&file).unwrap_or_default());
    let wanted = with(|s| {
        s.kept = kept;
        s.file = Some(file);
        (s.seen.status != Status::None).then(|| s.seen.wanted(&s.kept))
    });
    if let Some(mode @ 1..) = wanted {
        ask(mode);
    }
}

/// Whether there is a display to send the picture to.
pub fn there() -> bool {
    with(|s| s.seen.status != Status::None)
}

pub fn set_solo(solo: bool) {
    SOLO.store(solo, Ordering::Relaxed);
}

fn control(key: &str, label: String, value: Setting) -> Control {
    Control {
        key: key.into(),
        label,
        value,
        options: Vec::new(),
    }
}

/// The drawer's output controls: what the output is doing, the display's
/// mode, and the way to present again. None where the device's own screen is
/// the picture and nothing else is plugged in.
pub fn controls() -> Vec<Control> {
    with(|s| {
        if SOLO.load(Ordering::Relaxed) && s.seen.status == Status::None {
            return Vec::new();
        }
        let modes: &[_] = match s.seen.status {
            Status::None => &[],
            _ => &s.seen.modes,
        };
        vec![
            control(
                "output.where",
                s.seen.line(),
                Setting::Code {
                    side: 0,
                    dark: Vec::new(),
                },
            ),
            Control {
                options: droid::display::options(modes),
                ..control(
                    "output.mode",
                    "MODE".into(),
                    Setting::Pick(s.seen.picked(&s.kept)),
                )
            },
            control("output.again", "SEND AGAIN".into(), Setting::Press),
        ]
    })
}

/// Keep `text` as the mode of the display that is there, and ask for it.
fn pick(text: &str) {
    let wanted = with(|s| {
        if s.seen.status == Status::None
            || (text != AUTO && droid::display::find(&s.seen.modes, text).is_none())
        {
            return None;
        }
        s.kept.set(&s.seen.name, text);
        if let Some(file) = &s.file {
            let _ = std::fs::write(file, s.kept.format());
        }
        Some(s.seen.wanted(&s.kept))
    });
    if let Some(mode) = wanted {
        ask(mode);
    }
}

pub fn apply(key: &str, value: &Setting) -> bool {
    match (key, value) {
        ("output.mode", Setting::Pick(text)) => pick(text),
        ("output.again", _) => ask(AGAIN),
        _ => return key.starts_with("output."),
    }
    true
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_MainActivity_awaitOutput(
    _env: *mut c_void,
    _class: *mut c_void,
) -> c_int {
    let mut asks = ASKS
        .1
        .wait_while(ASKS.0.lock().unwrap(), |a| a.is_empty())
        .unwrap();
    asks.remove(0)
}

/// `MainActivity.display(int status, String name, int mode, String modes)`:
/// status 0 no display, 1 presenting, 2 refused; `mode` the id of the mode
/// the display is in; `modes` each as `id:width:height:rate;`. Answers the
/// mode id to prefer on this display (0 leaves it to Android).
#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_MainActivity_display(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    status: c_int,
    name: jni_sys::jstring,
    mode: c_int,
    modes: jni_sys::jstring,
) -> c_int {
    let seen = Seen {
        status: match status {
            1 => Status::Up,
            2 => Status::Refused,
            _ => Status::None,
        },
        name: crate::hotspot::string(env, name),
        mode,
        modes: droid::display::parse_modes(&crate::hotspot::string(env, modes)),
    };
    with(|s| {
        s.seen = seen;
        s.seen.wanted(&s.kept)
    })
}
