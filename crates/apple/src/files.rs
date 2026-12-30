use anyhow::Context;
use show::Files;
use std::os::unix::fs::symlink;
use std::path::Path;

/// Folders the show adds files of its own to, beside the app's.
const SHARED: [&str; 3] = ["cuts", "native", "native-pictures/native"];

fn relink(from: &Path, to: &Path) -> std::io::Result<()> {
    match to.symlink_metadata() {
        Ok(there) if there.is_symlink() => std::fs::remove_file(to)?,
        Ok(_) => return Ok(()),
        Err(_) => {}
    }
    symlink(from, to)
}

fn drop_dead_links(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.is_symlink() && !path.exists() {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// The app's own files cannot be written beside, and move with every update:
/// link them into a folder that can.
pub fn lay_out(bundle: &Path, state: &Path) -> anyhow::Result<Files> {
    let root = state.join("bundle");
    std::fs::create_dir_all(&root)?;
    drop_dead_links(&root)?;
    for name in ["data", "presets", "presets.json", "textures"] {
        relink(&bundle.join(name), &root.join(name)).with_context(|| format!("link {name}"))?;
    }
    if !root.join("cuts.txt").exists() {
        std::fs::copy(bundle.join("cuts.txt"), root.join("cuts.txt")).context("copy cuts.txt")?;
    }
    for name in SHARED {
        let (from, to) = (bundle.join(name), root.join(name));
        std::fs::create_dir_all(&to)?;
        drop_dead_links(&to)?;
        for entry in std::fs::read_dir(&from).with_context(|| format!("read {name}"))?.flatten() {
            relink(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(Files {
        dir: state.to_path_buf(),
        pictures: state.join("pictures"),
        pushed_pictures: state.join("scene-pictures"),
        presets: root.join("presets"),
        root,
        skipped: state.join("skipped.txt"),
        pilot: state.join("pilot.txt"),
    })
}
