//! The audio source MilkDrop hears, kept between runs the way the microphone's
//! setting is: a line in the droid's own storage.

use mix::Source;
use std::sync::{Mutex, OnceLock};

static SOURCE: Mutex<Source> = Mutex::new(Source::Auto);
static KEPT: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Take up the choice of the last run, and keep it in `file` from now on.
pub fn restore(file: std::path::PathBuf) {
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = KEPT.set(file);
    *SOURCE.lock().unwrap() = Source::parse(kept.trim()).unwrap_or(Source::Auto);
}

fn keep() {
    let Some(file) = KEPT.get() else { return };
    let id = source().id();
    let _ = std::fs::write(file, format!("{id}\n"));
}

/// The source the operator picked.
pub fn source() -> Source {
    *SOURCE.lock().unwrap()
}

/// Pick a source, and remember it.
pub fn set(source: Source) {
    *SOURCE.lock().unwrap() = source;
    keep();
}
