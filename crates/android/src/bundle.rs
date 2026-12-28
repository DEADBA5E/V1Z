use android_activity::AndroidApp;
use anyhow::Context;
use std::ffi::CStr;
use std::io::Read;
use std::path::PathBuf;
use std::time::Instant;

pub struct Files {
    pub presets: PathBuf,
    pub root: PathBuf,
    pub skipped: PathBuf,
}

pub fn unpack(app: &AndroidApp) -> anyhow::Result<Files> {
    let base = app.internal_data_path().context("no internal data directory")?;
    let (dir, stamp) = (base.join("bundle"), base.join("bundle.id"));
    let open = |name: &CStr| app.asset_manager().open(name).with_context(|| format!("{name:?} is missing from the APK"));
    let mut id = String::new();
    open(c"bundle.id")?.read_to_string(&mut id)?;
    if std::fs::read_to_string(&stamp).ok().as_deref() != Some(&id) {
        let start = Instant::now();
        let _ = std::fs::remove_file(&stamp);
        let _ = std::fs::remove_dir_all(&dir);
        tar::Archive::new(open(c"bundle.tar")?).unpack(&dir).context("unpack the bundle")?;
        std::fs::write(&stamp, &id)?;
        eprintln!("v1z: unpacked presets in {:.1} s", start.elapsed().as_secs_f32());
    }
    let pushed = app.external_data_path().map(|p| p.join("presets")).filter(|p| p.is_dir());
    Ok(Files { presets: pushed.unwrap_or_else(|| dir.join("presets")), root: dir, skipped: base.join("skipped.txt") })
}
