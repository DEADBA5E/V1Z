//! The phone's battery, as Battery.java reads it every few seconds: how full,
//! and whether anything feeds it. The tracker's header says it, loudly while
//! the show runs on the battery alone.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicI32, Ordering};

/// Nothing read yet.
const UNKNOWN: i32 = -1;
const PLUGGED: i32 = 0x100;
/// The percent in the low byte, [`PLUGGED`] above it; one word, so a reader
/// never sees one reading's percent with another's plug.
static READ: AtomicI32 = AtomicI32::new(UNKNOWN);

/// The last reading, once there is one.
pub fn read() -> Option<tracker::Battery> {
    let read = READ.load(Ordering::Relaxed);
    (read != UNKNOWN).then_some(tracker::Battery {
        percent: (read & 0xff) as u8,
        charging: read & PLUGGED != 0,
    })
}

/// `percent` is negative when Android did not say.
#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Battery_battery(
    _env: *mut c_void,
    _class: *mut c_void,
    percent: c_int,
    plugged: jni_sys::jboolean,
) {
    let read = if percent < 0 {
        UNKNOWN
    } else {
        percent.min(100) | if plugged != 0 { PLUGGED } else { 0 }
    };
    READ.store(read, Ordering::Relaxed);
}
