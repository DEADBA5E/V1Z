//! The CO-PILOT switch: a second pilot that never changes anything on air. It
//! writes cues ahead of the lane's playhead (scene changes on phrases, a cut
//! at each moment, cut off after), marked as its own, so csquared can move,
//! edit or delete them like any cue. Kept between runs like the other switches.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);
static KEPT: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Take up the choice of the last run, and keep it in `file` from now on.
pub fn restore(file: std::path::PathBuf) {
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = KEPT.set(file);
    ON.store(kept.trim() == "on", Ordering::Relaxed);
}

fn keep() {
    let Some(file) = KEPT.get() else { return };
    let _ = std::fs::write(file, if on() { "on\n" } else { "off\n" });
}

/// Whether the co-pilot is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Switch the co-pilot on or off, and remember it.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
    keep();
}
