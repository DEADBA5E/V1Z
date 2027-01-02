use std::path::PathBuf;

#[derive(Clone)]
pub struct Files {
    /// Where the app may write: its settings and what it learns.
    pub dir: PathBuf,
    pub presets: PathBuf,
    /// Where the droid keeps the pictures it takes of scenes.
    pub pictures: PathBuf,
    /// Scene pictures pushed from outside, read after the droid's own.
    pub pushed_pictures: PathBuf,
    pub root: PathBuf,
    pub skipped: PathBuf,
    /// The pilot's taste file: what csquared does, learned on the device.
    pub pilot: PathBuf,
}
