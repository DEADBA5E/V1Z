use std::path::{Path, PathBuf};

pub struct Library {
    pub root: PathBuf,
    pub presets: Vec<PathBuf>,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, seen: &mut std::collections::HashSet<PathBuf>) {
    if !dir.canonicalize().is_ok_and(|real| seen.insert(real)) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out, seen);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("milk")) {
            out.push(p);
        }
    }
}

impl Library {
    pub fn scan(root: &Path) -> Self {
        let mut presets = vec![];
        walk(root, &mut presets, &mut Default::default());
        presets.sort();
        Self { root: root.to_path_buf(), presets }
    }

    pub fn name(&self, p: &Path) -> String {
        let rel = p.strip_prefix(&self.root).unwrap_or(p).with_extension("");
        rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_preset_by_its_path() {
        let lib = Library { root: PathBuf::from("/p"), presets: vec![] };
        for (path, want) in [("/p/a/martin - v1.0.milk", "a/martin - v1.0"), ("/p/b.MILK", "b")] {
            assert_eq!(lib.name(Path::new(path)), want);
        }
    }
}
