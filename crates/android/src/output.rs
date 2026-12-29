//! The external display's surface, handed over from Java. `MainActivity`
//! shows a `Presentation` on the HDMI/cast display and calls `output` when its
//! surface appears, changes or goes; the render loop takes it from here.

use ndk::native_window::NativeWindow;
use std::ffi::c_void;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Slot {
    window: Option<(NativeWindow, u32, u32)>,
    generation: u64,
    taken: u64,
}

static SLOT: Mutex<Option<Slot>> = Mutex::new(None);
static TAKEN: Condvar = Condvar::new();

/// How long Java waits for the render loop to let go of a surface it is about
/// to destroy.
const RELEASE: Duration = Duration::from_millis(500);

/// `MainActivity.output(Surface surface, int width, int height)`; a null
/// surface means the display is gone. Returns once the loop has dropped the
/// old surface, so Java can destroy it.
#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_MainActivity_output(
    env: *mut c_void,
    _this: *mut c_void,
    surface: *mut c_void,
    width: i32,
    height: i32,
) {
    let window = if surface.is_null() {
        None
    } else {
        unsafe { NativeWindow::from_surface(env.cast(), surface.cast()) }
    };
    let mut guard = SLOT.lock().unwrap();
    let slot = guard.get_or_insert_with(Slot::default);
    slot.window = window.map(|w| (w, width.max(1) as u32, height.max(1) as u32));
    slot.generation += 1;
    let want = slot.generation;
    if slot.window.is_none() {
        let _ = TAKEN.wait_timeout_while(guard, RELEASE, |s| {
            s.as_ref().is_some_and(|s| s.taken < want)
        });
    }
}

/// The external surface, when it changed since the last call: `Some(None)`
/// says it went away. Call `released` after dropping the old one.
pub fn changed(seen: &mut u64) -> Option<Option<(NativeWindow, u32, u32)>> {
    let guard = SLOT.lock().unwrap();
    let slot = guard.as_ref()?;
    if slot.generation == *seen {
        return None;
    }
    *seen = slot.generation;
    Some(slot.window.clone())
}

pub fn released(seen: u64) {
    if let Some(slot) = SLOT.lock().unwrap().as_mut() {
        slot.taken = seen;
    }
    TAKEN.notify_all();
}
