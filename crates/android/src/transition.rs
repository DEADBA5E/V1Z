//! The cut transition on the phone: `droid::transition::Settings` behind a
//! lock, kept in a file, served to the cut page at `/api/cut-transition`.
//!
//! A cue may carry its own transition (an optional field on `tracker::Cue`);
//! `note` stages that for the cut change that is about to happen, and the
//! page's next read of `/api/cut-transition` takes it. A change with no cue
//! (the autopilot, a hand pick) notes nothing, so the drawer's setting is used.

use droid::transition::{Length, Settings};
use std::path::PathBuf;
use std::sync::Mutex;
use tracker::Transition;

static DRAWER: Mutex<Option<(Settings, Option<PathBuf>)>> = Mutex::new(None);
/// The transition a cue asked for on the cut change that is about to happen.
static NOTED: Mutex<Option<Transition>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Settings) -> T, changes: bool) -> T {
    let mut held = DRAWER.lock().unwrap();
    let (settings, file) = held.get_or_insert_with(|| (Settings::default(), None));
    let out = f(settings);
    if let (true, Some(file)) = (changes, file.as_ref()) {
        let _ = std::fs::write(file, settings.format());
    }
    out
}

/// Read what was kept in `file`, and keep changes there from now on.
pub fn restore(file: PathBuf) {
    let settings = Settings::parse(&std::fs::read_to_string(&file).unwrap_or_default());
    *DRAWER.lock().unwrap() = Some((settings, Some(file)));
}

/// The drawer's transition kind.
pub fn kind() -> Transition {
    with(|s| s.kind, false)
}

/// The drawer's transition length.
pub fn length() -> Length {
    with(|s| s.length, false)
}

pub fn pick_kind(kind: &str) {
    if let Some(kind) = Transition::parse(kind) {
        with(|s| s.kind = kind, true);
    }
}

pub fn pick_length(length: &str) {
    if let Some(length) = Length::parse(length) {
        with(|s| s.length = length, true);
    }
}

/// Stage the transition for the cut change that is about to happen: a cue's
/// own, or `None` for the drawer's setting.
pub fn note(kind: Option<Transition>) {
    *NOTED.lock().unwrap() = kind;
}

/// The transition and length for the cut change that is happening now: the
/// cue's own if one was noted (taken once), else the drawer's setting.
pub fn for_cut() -> (Transition, Length) {
    let noted = NOTED.lock().unwrap().take();
    (noted.unwrap_or_else(kind), length())
}
