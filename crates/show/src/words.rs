//! The cut text on the phone: `droid::words` behind a lock, kept in a file,
//! served to the cut page at `/api/cut-text`.

use droid::words::Words;
use std::path::PathBuf;
use std::sync::Mutex;

static WORDS: Mutex<Option<(Words, Option<PathBuf>)>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Words) -> T, changes: bool) -> T {
    let mut held = WORDS.lock().unwrap();
    let (words, file) = held.get_or_insert_with(|| (Words::default(), None));
    let out = f(words);
    if let (true, Some(file)) = (changes, file.as_ref()) {
        let _ = std::fs::write(file, words.format());
    }
    out
}

/// Read what was kept in `file`, and keep changes there from now on.
pub fn restore(file: PathBuf) {
    let words = Words::parse(&std::fs::read_to_string(&file).unwrap_or_default());
    *WORDS.lock().unwrap() = Some((words, Some(file)));
}

/// The word on air.
pub fn now() -> String {
    with(|w| w.now.clone(), false)
}

/// Every phrase kept, the default first.
pub fn phrases() -> Vec<String> {
    with(|w| w.phrases.clone(), false)
}

pub fn pick(phrase: &str) {
    with(|w| w.pick(phrase), true);
}

pub fn add(typed: &str) {
    with(|w| w.add(typed), true);
}

pub fn forget() {
    with(Words::forget, true);
}
