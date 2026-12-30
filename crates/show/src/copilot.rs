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

/// The pilot's three states, as the drawer offers them: off, AUTO (it plays
/// the output itself) and CUES (it lays cues ahead on the lane).
pub const MODES: [&str; 3] = ["OFF", "AUTO", "CUES"];

/// The pilot's state, given whether the autopilot is on.
pub fn mode(autopilot: bool) -> &'static str {
    match (autopilot, on()) {
        (true, _) => "AUTO",
        (false, true) => "CUES",
        (false, false) => "OFF",
    }
}

/// The state kept from the last run; AUTO on a first run, so the picture
/// never sits still unasked.
pub fn kept_mode() -> &'static str {
    let kept = KEPT
        .get()
        .and_then(|f| std::fs::read_to_string(f.with_file_name("pilot")).ok());
    match kept.as_deref().map(str::trim) {
        Some("OFF") => "OFF",
        Some("CUES") => "CUES",
        Some(_) => "AUTO",
        None if on() => "CUES",
        None => "AUTO",
    }
}

/// Remember the pilot's state for the next run.
pub fn keep_mode(mode: &str) {
    let Some(file) = KEPT.get() else { return };
    let _ = std::fs::write(file.with_file_name("pilot"), format!("{mode}\n"));
}

/// Switch the co-pilot on or off, and remember it.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
    keep();
}
