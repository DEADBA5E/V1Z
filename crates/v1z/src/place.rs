use std::path::{Path, PathBuf};

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default())
}

fn env_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| home().join(fallback))
}

fn bundled(exe: &Path) -> Option<PathBuf> {
    let resources = exe.parent()?.parent()?.join("Resources");
    resources.join("milkdrop/data").is_dir().then_some(resources)
}

fn resource(name: &str, in_repo: &str) -> PathBuf {
    let resources = std::env::current_exe().ok().and_then(|exe| bundled(&exe));
    resources.map_or_else(|| Path::new(REPO).join(in_repo), |r| r.join(name))
}

pub fn milkdrop() -> PathBuf {
    resource("milkdrop", "crates/milkdrop/root")
}

pub fn artwork() -> PathBuf {
    resource("artwork", "assets/artwork")
}

pub fn preset_tags() -> PathBuf {
    resource("presets.json", "assets/presets.json")
}

pub fn scenes() -> PathBuf {
    resource("scenes", "android/scenes")
}

pub fn presets() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home().join("Library/Application Support/DEADCA7")
    } else if cfg!(windows) {
        env_dir("APPDATA", "AppData/Roaming").join("DEADCA7")
    } else {
        home().join(".local/share/deadca7/visualizer")
    };
    let library = base.join("CreamOfTheCrop/Presets");
    if library.is_dir() { library } else { resource("Presets", "web/site/public/presets") }
}

pub fn state() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else if cfg!(windows) {
        env_dir("LOCALAPPDATA", "AppData/Local")
    } else {
        env_dir("XDG_STATE_HOME", ".local/state")
    };
    base.join("v1z")
}

pub fn cache() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home().join("Library/Caches")
    } else if cfg!(windows) {
        env_dir("LOCALAPPDATA", "AppData/Local")
    } else {
        env_dir("XDG_CACHE_HOME", ".cache")
    };
    base.join("v1z")
}

pub fn shots() -> PathBuf {
    if cfg!(target_os = "macos") { home().join("Pictures/V1Z") } else { PathBuf::from("shots") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_the_app_was_bundled_with() {
        let app = std::env::temp_dir().join(format!("v1z-place-{}/V1Z.app/Contents", std::process::id()));
        std::fs::create_dir_all(app.join("Resources/milkdrop/data")).unwrap();
        assert_eq!(bundled(&app.join("MacOS/v1z")), Some(app.join("Resources")));
        assert_eq!(bundled(Path::new("/usr/local/bin/v1z")), None);
        std::fs::remove_dir_all(app.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn every_resource_is_in_the_repo() {
        for path in [milkdrop().join("data"), artwork(), preset_tags(), scenes()] {
            assert!(path.exists(), "{}", path.display());
        }
    }
}
