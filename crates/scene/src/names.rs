//! A scene's name is its path under the bundle root without the `.wgsl`: the
//! shaders live in a top `native/` folder, so the first one is
//! `native/mandelbrot`. Names are turned into paths only after they pass
//! [`is_safe`], so no scene can reach outside its folder.

use std::path::{Path, PathBuf};

/// The top folder the scenes live in, and so the prefix of every scene name.
pub const DIR: &str = "native";

/// Is this a native scene name (under `native/`)?
pub fn is_native(name: &str) -> bool {
    name == DIR || name.starts_with("native/")
}

/// Is this name safe to turn into a path under the bundle root?
pub fn is_safe(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && name
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// The file a scene name names under `root`: `native/mandelbrot` becomes
/// `root/native/mandelbrot.wgsl`.
pub fn file(root: &Path, name: &str) -> Option<PathBuf> {
    is_safe(name).then(|| root.join(format!("{name}.wgsl")))
}

/// The name of a `.wgsl` scene file under `root`, or `None` if it isn't one.
pub fn name(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    if rel.extension().and_then(|e| e.to_str()) != Some("wgsl") {
        return None;
    }
    let name = rel
        .with_extension("")
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    is_safe(&name).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_names_to_files_and_back() {
        let root = Path::new("/bundle");
        for n in ["native/mandelbrot", "native/deep/fields"] {
            let f = file(root, n).unwrap();
            assert_eq!(f, root.join(format!("{n}.wgsl")));
            assert_eq!(name(root, &f).as_deref(), Some(n));
        }
    }

    #[test]
    fn ignores_non_wgsl_files() {
        let root = Path::new("/bundle");
        assert_eq!(name(root, &root.join("native/notes.txt")), None);
        assert_eq!(name(root, &root.join("native/mandelbrot")), None);
    }

    #[test]
    fn recognizes_native_names() {
        assert!(is_native("native/mandelbrot"));
        assert!(is_native("native"));
        assert!(!is_native("folders/mandelbrot"));
        assert!(!is_native(""));
    }
}
