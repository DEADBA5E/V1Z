//! DEADSH0W on iOS: the C functions the Swift app (`apple/ios`) hands its
//! layers, touches, sound and encoder to. The show (`crates/show`) runs on a
//! thread of its own.

#![cfg(target_os = "ios")]
#![allow(clippy::missing_safety_doc)]

mod encoder;
mod files;

use egui::{Pos2, Rect, TouchPhase};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use show::host::{Host, Setup, View, Window};
use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const RELEASE: Duration = Duration::from_millis(500);
/// Longer than a scene takes to load, and less than iOS gives an app to leave.
const PAUSE: Duration = Duration::from_secs(4);

struct Layer {
    /// A `CAMetalLayer` this owns one reference to.
    raw: usize,
    size: (u32, u32),
    hz: f64,
}

enum Say {
    Active(bool, Sender<()>),
    Display(Option<Layer>, Sender<()>),
    Resize((u32, u32)),
    Screen(Layer),
    Touch(u64, TouchPhase, Pos2),
    View(View),
}

static SHOW: OnceLock<Sender<Say>> = OnceLock::new();

fn say(what: Say) {
    if let Some(show) = SHOW.get() {
        let _ = show.send(what);
    }
}

/// Say it and wait until the show has let go of what it drew on.
fn say_and_wait(most: Duration, what: impl FnOnce(Sender<()>) -> Say) {
    let (done, wait) = channel();
    say(what(done));
    let _ = wait.recv_timeout(most);
}

unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn window(instance: &wgpu::Instance, layer: &Layer) -> anyhow::Result<Window> {
    // ! Swift passed the layer retained; this takes that reference over.
    let keep = unsafe { Retained::from_raw(layer.raw as *mut AnyObject) }
        .ok_or_else(|| anyhow::anyhow!("no layer"))?;
    let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer.raw as *mut c_void);
    Ok(Window {
        surface: unsafe { instance.create_surface_unsafe(target) }?,
        size: layer.size,
        hz: Some(layer.hz),
        keep: Box::new(keep),
    })
}

fn run(host: &mut Host, heard: &Receiver<Say>) -> anyhow::Result<()> {
    let (mut view, mut active): (Option<View>, bool) = (None, true);
    loop {
        let mut next = if active && view.is_some() {
            heard.try_recv().ok()
        } else {
            Some(heard.recv()?)
        };
        while let Some(what) = next {
            match what {
                Say::Active(on, done) => {
                    active = on;
                    let _ = done.send(());
                }
                Say::Display(layer, done) => {
                    host.set_display(None);
                    let _ = done.send(());
                    if let Some(layer) = layer {
                        host.set_display(Some(window(host.instance(), &layer)?));
                    }
                }
                Say::Resize(size) => host.resize_screen(size),
                Say::Screen(layer) => host.set_screen(Some(window(host.instance(), &layer)?)),
                Say::Touch(id, phase, at) => host.touch(id, phase, at),
                Say::View(now) => view = Some(now),
            }
            next = heard.try_recv().ok();
        }
        let (true, Some(view)) = (active, &view) else {
            continue;
        };
        std::thread::sleep(host.step(view)?);
    }
}

/// Start the show with what the app ships in `bundle`, keeping what it learns
/// in `state`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_start(
    bundle: *const c_char,
    state: *const c_char,
    name: *const c_char,
    key: *const c_char,
    encoders: encoder::Encoders,
) {
    let (bundle, state, name) =
        unsafe { (PathBuf::from(text(bundle)), PathBuf::from(text(state)), text(name)) };
    show::webcuts::trust(unsafe { text(key) });
    let (tell, heard) = channel();
    if SHOW.set(tell).is_err() {
        return;
    }
    // ! Called once, before the app has any other thread that reads the environment.
    unsafe { std::env::set_var("DEADSH0W_NAME", name) };
    let show = std::thread::Builder::new().name("show".into()).spawn(move || {
        let mut host = Host::new(Setup {
            instance: render::instance(),
            solo: false,
            solo_always: false,
            files: std::thread::spawn(move || files::lay_out(&bundle, &state)),
            encoder: Box::new(move |kind, cfg, feed, gpu| encoder::start(encoders, kind, cfg, feed, gpu)),
        });
        if let Err(e) = run(&mut host, &heard) {
            eprintln!("deadsh0w: {e:#}");
            std::process::exit(1);
        }
    });
    if let Err(e) = show {
        eprintln!("deadsh0w: {e}");
    }
}

/// The phone's own screen: a retained `CAMetalLayer`, its size in pixels.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_screen(layer: *mut c_void, width: u32, height: u32, hz: f64) {
    say(Say::Screen(Layer { raw: layer as usize, size: (width, height), hz }));
}

#[unsafe(no_mangle)]
pub extern "C" fn v1z_resize(width: u32, height: u32) {
    say(Say::Resize((width, height)));
}

/// The external display the picture goes to: a retained `CAMetalLayer`, or
/// null once it is gone. Returns when the old layer is no longer drawn on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_display(layer: *mut c_void, width: u32, height: u32, hz: f64, name: *const c_char) {
    let there = !layer.is_null();
    let modes = format!("1:{width}:{height}:{hz};");
    let name = unsafe { text(name) };
    show::display::report(i32::from(there), name, i32::from(there), if there { &modes } else { "" });
    let layer = there.then(|| Layer { raw: layer as usize, size: (width, height), hz });
    say_and_wait(RELEASE, |done| Say::Display(layer, done));
}

/// Pixels per point, and the points clear of the system's bars and cutouts.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_view(scale: f32, left: f32, top: f32, right: f32, bottom: f32) {
    let content = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom));
    say(Say::View(View { scale, content }));
}

/// `phase`: 0 down, 1 moved, 2 up, 3 taken away by the system.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_touch(id: u64, phase: u32, x: f32, y: f32) {
    let phase = match phase {
        0 => TouchPhase::Start,
        1 => TouchPhase::Move,
        2 => TouchPhase::End,
        _ => TouchPhase::Cancel,
    };
    say(Say::Touch(id, phase, Pos2::new(x, y)));
}

/// ! iOS ends an app that uses the GPU in the background, so this returns
/// once the show has stopped drawing.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_active(active: bool) {
    say_and_wait(PAUSE, |done| Say::Active(active, done));
}

/// Blocks until the microphone is switched: whether to record.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_mic_wanted() -> bool {
    show::mic::await_wanted()
}

/// 1 recording, 0 off, -1 not allowed.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_mic_state(state: i32) {
    show::mic::report(state);
}

/// The next samples: one channel at 48 kHz.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_mic_hear(samples: *const i16, len: usize) {
    if !samples.is_null() {
        show::mic::hear(unsafe { std::slice::from_raw_parts(samples, len) });
    }
}

/// `percent` is negative when iOS did not say.
#[unsafe(no_mangle)]
pub extern "C" fn v1z_battery(percent: i32, plugged: bool) {
    show::battery::report(u8::try_from(percent).ok(), plugged);
}

/// What the app group the app shares with DEADSTREAM held: whether iOS gave
/// its container, the keychain query's `OSStatus`, and DEADSTREAM's server
/// and token when it is signed in (null otherwise).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn v1z_deadstream(container: bool, keychain: i32, server: *const c_char, token: *const c_char) {
    let (server, token) = unsafe { (text(server), text(token)) };
    show::sync::group(container, keychain, &server, &token);
}
