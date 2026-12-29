//! The microphone as an input (`Mic.java` records it): what the room sounds
//! like, for when no deck says. It feeds MilkDrop, and it is a deck of its
//! own in the tracker: a tape that fills with what is heard, under a grid
//! laid at a tempo that is tapped or nudged.
//!
//! The tape's math lives in `droid::mic` (host-testable); here is the one
//! global tape, the gain, the clock, the file the setting is kept in, and the
//! JNI surface Java calls.

use droid::mic::Tape;
use std::ffi::{c_int, c_void};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

pub use droid::mic::{Live, Status};

static WANTED: (Mutex<(bool, bool)>, Condvar) = (Mutex::new((false, false)), Condvar::new());
static TAPE: Mutex<Option<Tape>> = Mutex::new(None);
/// The gain's setting, 0 to 1, in thousandths: a half is as heard.
static GAIN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(500);
/// A gain that changed and has not yet been written down: (since, thousandths).
static GAIN_CHANGED: Mutex<Option<(Instant, u32)>> = Mutex::new(None);
/// Write the gain only once it has held still this long (a drag's end).
const GAIN_SETTLE: Duration = Duration::from_millis(400);
/// One clock for the tape, in ms since the app started.
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub(crate) fn now_ms() -> f64 {
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

pub fn gain() -> f32 {
    GAIN.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0
}

pub fn set_gain(v: f32) {
    let g = (v.clamp(0.0, 1.0) * 1000.0) as u32;
    GAIN.store(g, std::sync::atomic::Ordering::Relaxed);
    let mut changed = GAIN_CHANGED.lock().unwrap();
    if changed.as_ref().is_none_or(|(_, last)| *last != g) {
        *changed = Some((Instant::now(), g));
    }
}

/// Called once a frame from the render loop: write the gain only once it has
/// held still, so a GAIN drag writes once, when it settles.
pub fn tend() {
    let Some(file) = KEPT.get() else { return };
    let mut changed = GAIN_CHANGED.lock().unwrap();
    let Some((since, g)) = *changed else { return };
    if since.elapsed() < GAIN_SETTLE {
        return;
    }
    *changed = None;
    let (on, bpm) = tape(|t| (t.status != Status::Off, t.bpm));
    let _ = std::fs::write(
        file,
        format!(
            "{} {bpm} {}\n",
            if on { "on" } else { "off" },
            g as f32 / 1000.0
        ),
    );
}

/// What the setting multiplies by: a sixteenth at the bottom, sixteen at the top.
fn boost() -> f32 {
    16f32.powf(gain() * 2.0 - 1.0)
}

fn tape<T>(f: impl FnOnce(&mut Tape) -> T) -> T {
    f(TAPE.lock().unwrap().get_or_insert_with(Tape::default))
}

/// Run `f` over the tape's state, under its lock.
pub fn with_tape<T>(f: impl FnOnce(&Tape) -> T) -> T {
    tape(|t| f(t))
}

/// Where the microphone's setting is kept between runs: on or off, tempo, gain.
static KEPT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Take up the setting of the last run, and keep it in `file` from now on.
pub fn restore(file: std::path::PathBuf) {
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = KEPT.set(file);
    let mut words = kept.split_whitespace();
    let on = words.next() == Some("on");
    if let Some(bpm) = words.next().and_then(|w| w.parse::<f32>().ok()) {
        tape(|t| t.bpm = bpm.clamp(60.0, 200.0));
    }
    if let Some(gain) = words.next().and_then(|w| w.parse::<f32>().ok()) {
        GAIN.store(
            (gain.clamp(0.0, 1.0) * 1000.0) as u32,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    if on {
        want(true);
    }
}

fn keep() {
    let Some(file) = KEPT.get() else { return };
    let (on, bpm) = tape(|t| (t.status != Status::Off, t.bpm));
    let _ = std::fs::write(
        file,
        format!("{} {bpm} {}\n", if on { "on" } else { "off" }, gain()),
    );
}

/// Turn the microphone on or off.
pub fn want(on: bool) {
    let changed = tape(|t| t.want(on, now_ms()));
    if changed {
        *WANTED.0.lock().unwrap() = (on, true);
        WANTED.1.notify_one();
        keep();
    }
}

pub fn status() -> Status {
    tape(|t| t.status)
}

/// The newest `frames` samples as MilkDrop takes them: signed bytes, the one
/// channel twice. `None` when the microphone is not recording.
pub fn window(frames: usize) -> Option<(Vec<u8>, Vec<u8>)> {
    tape(|t| {
        if t.status != Status::On {
            return None;
        }
        let have = t.recent.len().min(frames);
        let boost = boost();
        let byte = |s: &i16| ((f32::from(*s) * boost / 256.0).clamp(-128.0, 127.0) as i8) as u8;
        let mut out = vec![0u8; frames - have];
        out.extend(t.recent.iter().skip(t.recent.len() - have).map(byte));
        Some((out.clone(), out))
    })
}

/// What the tracker draws of the tape.
pub fn live() -> Live {
    tape(|t| {
        t.run(now_ms());
        t.live(now_ms())
    })
}

/// How loud the low band is now, 0 to 1: the tape's newest column.
pub fn low() -> f32 {
    tape(|t| t.columns.last().map_or(0.0, |c| f32::from(c[0]) / 255.0))
}

/// The scene's spectrum: the microphone's recent samples through the FFT, in
/// log-spaced bins 0..1, zero while the mic is not recording.
pub fn spectrum() -> [f32; scene::spectrum::BINS] {
    tape(|t| t.spectrum())
}

/// The tape's columns `[from, to)`, for a browser to fill only what it lacks.
pub fn range(from: usize, to: usize) -> Vec<[u8; 3]> {
    tape(|t| {
        if from >= to || from >= t.columns.len() {
            return Vec::new();
        }
        t.columns[from..to.min(t.columns.len())].to_vec()
    })
}

/// Nudge the tempo by `by` bpm.
pub fn nudge(by: f32) {
    tape(|t| t.nudge(by, now_ms()));
    keep();
}

/// Set the tempo, to the half bpm.
pub fn set_bpm(bpm: f32) {
    let bpm = (bpm.clamp(60.0, 200.0) * 2.0).round() / 2.0;
    tape(|t| t.set_bpm(bpm, now_ms()));
    keep();
}

/// The tempo of the tape's grid.
pub fn bpm() -> f32 {
    tape(|t| t.bpm)
}

/// A tap on the beat.
pub fn tap() {
    tape(|t| t.tap(now_ms()));
    keep();
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Mic_awaitWanted(
    _env: *mut c_void,
    _class: *mut c_void,
) -> bool {
    let mut wanted = WANTED
        .1
        .wait_while(WANTED.0.lock().unwrap(), |w| !w.1)
        .unwrap();
    wanted.1 = false;
    wanted.0
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Mic_state(
    _env: *mut c_void,
    _class: *mut c_void,
    state: c_int,
) {
    tape(|t| t.state(state));
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Mic_pcm(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    block: jni_sys::jobject,
    bytes: c_int,
) {
    // ! `block` is the direct buffer Mic.java allocated and filled: `bytes` of it are samples.
    let Some(address) = (unsafe { (**env).GetDirectBufferAddress }) else {
        return;
    };
    let at = unsafe { address(env, block) } as *const i16;
    if at.is_null() || bytes <= 0 {
        return;
    }
    let samples = unsafe { std::slice::from_raw_parts(at, bytes as usize / 2) };
    tape(|t| t.hear(samples, boost(), now_ms()));
}
