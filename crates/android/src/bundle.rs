use android_activity::AndroidApp;
use anyhow::Context;
use std::ffi::CStr;
use std::io::Read;
use std::path::PathBuf;
use std::time::Instant;

pub struct Files {
    pub presets: PathBuf,
    /// Where the droid keeps the pictures it takes of scenes.
    pub pictures: PathBuf,
    /// The scene pictures pushed to the droid (`android/pictures.sh`), read
    /// after the droid's own: a folder adb made, so the droid never writes here.
    pub pushed_pictures: PathBuf,
    pub root: PathBuf,
    pub skipped: PathBuf,
    /// The pilot's taste file: what csquared does, learned on the phone.
    pub pilot: PathBuf,
}

pub fn unpack(app: &AndroidApp) -> anyhow::Result<Files> {
    let base = app
        .internal_data_path()
        .context("no internal data directory")?;
    let (dir, stamp) = (base.join("bundle"), base.join("bundle.id"));
    let open = |name: &CStr| {
        app.asset_manager()
            .open(name)
            .with_context(|| format!("{name:?} is missing from the APK"))
    };
    let mut id = String::new();
    open(c"bundle.id")?.read_to_string(&mut id)?;
    if std::fs::read_to_string(&stamp).ok().as_deref() != Some(&id) {
        let start = Instant::now();
        let _ = std::fs::remove_file(&stamp);
        let _ = std::fs::remove_dir_all(&dir);
        tar::Archive::new(open(c"bundle.tar")?)
            .unpack(&dir)
            .context("unpack the bundle")?;
        std::fs::write(&stamp, &id)?;
        eprintln!(
            "deadsh0w: unpacked presets in {:.1} s",
            start.elapsed().as_secs_f32()
        );
    }
    let pushed = app
        .external_data_path()
        .map(|p| p.join("presets"))
        .filter(|p| has_presets(p));
    let external = app.external_data_path().unwrap_or_else(|| base.clone());
    Ok(Files {
        pictures: external.join("pictures"),
        pushed_pictures: external.join("scene-pictures"),
        presets: pushed.unwrap_or_else(|| dir.join("presets")),
        root: dir,
        skipped: base.join("skipped.txt"),
        pilot: base.join("pilot.txt"),
    })
}

/// A pushed presets folder with no preset in it (an empty push) is not a
/// library: the droid falls back to the bundled ones instead of failing.
fn has_presets(dir: &std::path::Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if has_presets(&p) {
                return true;
            }
        } else if p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("milk"))
        {
            return true;
        }
    }
    false
}
