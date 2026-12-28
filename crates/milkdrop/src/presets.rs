use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Library {
    pub root: PathBuf,
    pub presets: Vec<PathBuf>,
    avoid: Vec<bool>,
    order: Vec<usize>,
    cursor: usize,
    rng: u64,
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
    pub fn scan(root: &Path, seed: u64) -> Self {
        let mut presets = vec![];
        walk(root, &mut presets, &mut Default::default());
        presets.sort();
        let mut lib = Self { root: root.to_path_buf(), avoid: vec![false; presets.len()], order: (0..presets.len()).collect(), presets, cursor: 0, rng: seed | 1 };
        lib.shuffle();
        lib
    }

    fn next_u64(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn shuffle(&mut self) {
        for i in (1..self.order.len()).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            self.order.swap(i, j);
        }
        self.cursor = 0;
    }

    pub fn tag(&mut self, tags: &HashMap<String, Vec<String>>, skip: &[String]) -> usize {
        let avoid: Vec<bool> = self.presets.iter().map(|p| tags.get(&self.name(p)).is_some_and(|t| t.iter().any(|t| skip.contains(t)))).collect();
        self.avoid = avoid;
        self.avoided()
    }

    pub fn avoid(&mut self, preset: &Path) {
        if let Some(i) = self.presets.iter().position(|p| p == preset) {
            self.avoid[i] = true;
        }
    }

    pub fn avoided(&self) -> usize {
        self.avoid.iter().filter(|&&a| a).count()
    }

    fn playable(&self, i: usize) -> bool {
        !self.avoid.get(i).copied().unwrap_or(false) || self.avoided() == self.presets.len()
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<&Path> {
        if self.presets.is_empty() {
            return None;
        }
        loop {
            if self.cursor >= self.order.len() {
                self.shuffle();
            }
            let i = self.order[self.cursor];
            self.cursor += 1;
            if self.playable(i) {
                return Some(&self.presets[i]);
            }
        }
    }

    pub fn random(&mut self) -> Option<&Path> {
        if self.presets.is_empty() {
            return None;
        }
        loop {
            let i = (self.next_u64() % self.presets.len() as u64) as usize;
            if self.playable(i) {
                return Some(&self.presets[i]);
            }
        }
    }

    pub fn step(&self, current: &Path, by: isize) -> Option<&Path> {
        let folder = current.parent()?;
        let siblings: Vec<&PathBuf> = self.presets.iter().filter(|p| p.parent() == Some(folder)).collect();
        let at = siblings.iter().position(|p| p.as_path() == current)? as isize;
        let n = siblings.len() as isize;
        Some(siblings[((at + by) % n + n) as usize % n as usize])
    }

    pub fn find(&self, name: &str) -> Option<&Path> {
        self.presets.iter().find(|p| self.name(p) == name).map(PathBuf::as_path)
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
    fn steps_within_folder() {
        let lib = Library { root: PathBuf::from("/p"), avoid: vec![], presets: ["/p/a/1.milk", "/p/a/2.milk", "/p/a/3.milk", "/p/b/1.milk"].map(PathBuf::from).to_vec(), order: vec![], cursor: 0, rng: 1 };
        for (name, from, by, want) in [
            ("next", "/p/a/1.milk", 1, Some("/p/a/2.milk")),
            ("prev wraps", "/p/a/1.milk", -1, Some("/p/a/3.milk")),
            ("next wraps", "/p/a/3.milk", 1, Some("/p/a/1.milk")),
            ("alone in folder", "/p/b/1.milk", 1, Some("/p/b/1.milk")),
            ("unknown", "/p/c/1.milk", 1, None),
        ] {
            assert_eq!(lib.step(Path::new(from), by), want.map(Path::new), "{name}");
        }
    }

    #[test]
    fn rotation_skips_avoided_presets() {
        let tags = HashMap::from([("b".to_string(), vec!["strobe".to_string()]), ("c".to_string(), vec!["dim".to_string(), "flashy".to_string()])]);
        for (name, skip, avoided, never) in [
            ("strobe skipped", vec!["strobe"], 1, vec!["/p/b.milk"]),
            ("dim kept", vec!["empty"], 0, vec![]),
            ("two skipped", vec!["strobe", "flashy"], 2, vec!["/p/b.milk", "/p/c.milk"]),
        ] {
            let mut lib = Library { root: PathBuf::from("/p"), avoid: vec![], presets: ["/p/a.milk", "/p/b.milk", "/p/c.milk"].map(PathBuf::from).to_vec(), order: vec![0, 1, 2], cursor: 0, rng: 1 };
            let skip: Vec<String> = skip.into_iter().map(String::from).collect();
            assert_eq!(lib.tag(&tags, &skip), avoided, "{name}");
            for _ in 0..30 {
                for p in [lib.next().unwrap().to_path_buf(), lib.random().unwrap().to_path_buf()] {
                    assert!(!never.iter().any(|n| p == Path::new(n)), "{name}: played {}", p.display());
                }
            }
        }
        let mut lib = Library { root: PathBuf::from("/p"), avoid: vec![true; 2], presets: ["/p/a.milk", "/p/b.milk"].map(PathBuf::from).to_vec(), order: vec![0, 1], cursor: 0, rng: 1 };
        assert!(lib.next().is_some() && lib.random().is_some(), "everything avoided still plays");
    }

    #[test]
    fn finds_by_name() {
        let lib = Library { root: PathBuf::from("/p"), avoid: vec![], presets: ["/p/a/martin - v1.0.milk", "/p/b.MILK"].map(PathBuf::from).to_vec(), order: vec![], cursor: 0, rng: 1 };
        for (name, want) in [("a/martin - v1.0", Some("/p/a/martin - v1.0.milk")), ("b", Some("/p/b.MILK")), ("a/martin - v1", None)] {
            assert_eq!(lib.find(name), want.map(Path::new), "{name}");
        }
    }
}
