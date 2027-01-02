use crate::native;
use milkdrop::presets::Library;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SKIP: [&str; 5] = ["strobe", "empty", "broken", "transition", "slow"];
const HISTORY: usize = 64;

pub type Tags = HashMap<String, Vec<String>>;

pub fn tags(json: &[u8]) -> anyhow::Result<Tags> {
    #[derive(serde::Deserialize)]
    struct Survey {
        presets: Tags,
    }
    Ok(serde_json::from_slice::<Survey>(json)?.presets)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A preset file here; empty when only a pack holds it.
    Milkdrop(PathBuf),
    Native,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slow {
    Reduce,
    Drop,
}

pub struct Sources<'a> {
    pub presets: &'a Path,
    pub root: &'a Path,
    pub tags: &'a Tags,
    pub skip: &'a [String],
    pub skipped: Option<PathBuf>,
}

pub struct Registry {
    scenes: Vec<Scene>,
    index: HashMap<String, usize>,
    order: Vec<usize>,
    cursor: usize,
    rng: u64,
    tagged: HashSet<usize>,
    /// Every name the survey says to skip, for the ones a pack brings later.
    unfit: HashSet<String>,
    avoided: HashSet<usize>,
    gone: HashSet<usize>,
    heavy: HashSet<usize>,
    history: Vec<usize>,
    skipped: Option<PathBuf>,
    skipped_count: usize,
}

fn bare(name: &str) -> &str {
    name.trim_end_matches(".milk").trim_end_matches(".wgsl").trim_end_matches(".js")
}

impl Registry {
    pub fn scan(from: Sources<'_>, seed: u64) -> Self {
        let library = Library::scan(from.presets);
        let milkdrop = library.presets.iter().map(|p| Scene { name: library.name(p), kind: Kind::Milkdrop(p.clone()) });
        let native = native::scan(from.root).into_iter().map(|name| Scene { name, kind: Kind::Native });
        let mut registry = Self::new(milkdrop.chain(native).collect(), from.tags, from.skip, seed);
        for name in pack::shelf().names(pack::Kind::Preset) {
            registry.add(Scene { name, kind: Kind::Milkdrop(PathBuf::new()) });
        }
        registry.shuffle();
        let kept = from.skipped.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        registry.skipped = from.skipped;
        for name in kept.lines().filter(|l| !l.is_empty()) {
            registry.skipped_count += 1;
            if let Some(&i) = registry.index.get(name) {
                registry.avoided.insert(i);
            }
        }
        registry
    }

    pub fn new(scenes: Vec<Scene>, tags: &Tags, skip: &[String], seed: u64) -> Self {
        let index = scenes.iter().enumerate().map(|(i, s)| (s.name.clone(), i)).collect();
        let tagged: HashSet<usize> =
            scenes.iter().enumerate().filter(|(_, s)| tags.get(&s.name).is_some_and(|t| t.iter().any(|t| skip.contains(t)))).map(|(i, _)| i).collect();
        let unfit = tags.iter().filter(|(_, t)| t.iter().any(|t| skip.contains(t))).map(|(n, _)| n.clone()).collect();
        let mut registry = Self {
            unfit,
            order: (0..scenes.len()).collect(),
            scenes,
            index,
            cursor: 0,
            rng: seed | 1,
            avoided: tagged.clone(),
            tagged,
            gone: HashSet::new(),
            heavy: HashSet::new(),
            history: vec![],
            skipped: None,
            skipped_count: 0,
        };
        registry.shuffle();
        registry
    }

    fn random_u64(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn shuffle(&mut self) {
        for i in (1..self.order.len()).rev() {
            let j = (self.random_u64() % (i as u64 + 1)) as usize;
            self.order.swap(i, j);
        }
        self.cursor = 0;
    }

    pub fn len(&self) -> usize {
        self.scenes.len() - self.gone.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn names(&self) -> Vec<String> {
        self.here().map(|(_, s)| s.name.clone()).collect()
    }

    fn here(&self) -> impl Iterator<Item = (usize, &Scene)> {
        self.scenes.iter().enumerate().filter(|(i, _)| !self.gone.contains(i))
    }

    pub fn playable(&self) -> Vec<String> {
        self.here().filter(|(i, _)| !self.avoided.contains(i)).map(|(_, s)| s.name.clone()).collect()
    }

    pub fn untagged(&self) -> Vec<String> {
        self.here().filter(|(i, _)| !self.tagged.contains(i)).map(|(_, s)| s.name.clone()).collect()
    }

    pub fn avoided(&self) -> usize {
        self.avoided.len()
    }

    pub fn skipped(&self) -> usize {
        self.skipped_count
    }

    fn open(&self, i: usize) -> bool {
        !self.gone.contains(&i) && (!self.avoided.contains(&i) || self.avoided.len() == self.scenes.len())
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<Scene> {
        for _ in 0..self.order.len() * 2 {
            if self.cursor >= self.order.len() {
                self.shuffle();
            }
            let i = self.order[self.cursor];
            self.cursor += 1;
            if self.open(i) {
                return Some(self.scenes[i].clone());
            }
        }
        None
    }

    pub fn random(&mut self) -> Option<Scene> {
        let open: Vec<usize> = (0..self.scenes.len()).filter(|&i| self.open(i)).collect();
        if open.is_empty() {
            return None;
        }
        let i = open[(self.random_u64() % open.len() as u64) as usize];
        Some(self.scenes[i].clone())
    }

    pub fn find(&self, name: &str) -> Option<Scene> {
        self.index.get(bare(name)).filter(|i| !self.gone.contains(i)).map(|&i| self.scenes[i].clone())
    }

    pub fn sibling(&self, by: isize) -> Option<Scene> {
        let folder = |i: usize| self.scenes[i].name.rsplit_once('/').map_or("", |(f, _)| f);
        let current = *self.history.last()?;
        let siblings: Vec<usize> = (0..self.scenes.len()).filter(|&i| folder(i) == folder(current) && (i == current || !self.gone.contains(&i))).collect();
        let at = siblings.iter().position(|&i| i == current)? as isize;
        Some(self.scenes[siblings[(at + by).rem_euclid(siblings.len() as isize) as usize]].clone())
    }

    pub fn played(&mut self, name: &str) {
        if let Some(&i) = self.index.get(name) {
            self.history.push(i);
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
        }
    }

    pub fn current(&self) -> Option<&Scene> {
        self.history.last().map(|&i| &self.scenes[i])
    }

    pub fn before(&self) -> Option<Scene> {
        self.history.iter().rev().nth(1).map(|&i| self.scenes[i].clone())
    }

    pub fn forget_before(&mut self) {
        if let Some(at) = self.history.len().checked_sub(2) {
            self.history.remove(at);
        }
    }

    pub fn forget_current(&mut self) {
        self.history.pop();
    }

    pub fn is_heavy(&self, name: &str) -> bool {
        self.index.get(name).is_some_and(|i| self.heavy.contains(i))
    }

    pub fn forgive_heavy(&mut self) {
        self.heavy.clear();
    }

    pub fn slow(&mut self) -> Option<(Scene, Slow)> {
        let i = *self.history.last()?;
        let verdict = if self.heavy.insert(i) { Slow::Reduce } else { Slow::Drop };
        Some((self.scenes[i].clone(), verdict))
    }

    pub fn avoid(&mut self, name: &str) -> std::io::Result<()> {
        let Some(&i) = self.index.get(name) else { return Ok(()) };
        if !self.avoided.insert(i) {
            return Ok(());
        }
        self.skipped_count += 1;
        let Some(file) = &self.skipped else { return Ok(()) };
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
        writeln!(f, "{name}")
    }

    pub fn set_skipped(&mut self, name: &str, hidden: bool) {
        let Some(&i) = self.index.get(bare(name)) else { return };
        if hidden {
            if self.avoided.insert(i) {
                self.skipped_count += 1;
            }
        } else if !self.tagged.contains(&i) && self.avoided.remove(&i) {
            self.skipped_count = self.skipped_count.saturating_sub(1);
        }
    }

    pub fn clear_skipped(&mut self) {
        if let Some(file) = &self.skipped {
            let _ = std::fs::write(file, "");
        }
        self.avoided = self.tagged.clone();
        self.heavy.clear();
        self.skipped_count = 0;
    }

    /// Make these the native scenes there are, and these the presets the packs
    /// hold, as when a pack comes or goes.
    pub fn set_packed(&mut self, native: Vec<String>, presets: Vec<String>) {
        let (natives, packed): (HashSet<&String>, HashSet<&String>) = (native.iter().collect(), presets.iter().collect());
        let gone = |s: &Scene| match &s.kind {
            Kind::Native => !natives.contains(&s.name),
            Kind::Milkdrop(file) => file.as_os_str().is_empty() && !packed.contains(&s.name),
        };
        self.gone = self.scenes.iter().enumerate().filter(|(_, s)| gone(s)).map(|(i, _)| i).collect();
        self.heavy.clear();
        let hidden = self.skipped.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let hidden: HashSet<&str> = hidden.lines().collect();
        let native = native.into_iter().map(|name| Scene { name, kind: Kind::Native });
        for scene in native.chain(presets.into_iter().map(|name| Scene { name, kind: Kind::Milkdrop(PathBuf::new()) })) {
            let (new, hide) = (!self.index.contains_key(&scene.name), hidden.contains(scene.name.as_str()));
            self.add(scene);
            if new && hide {
                self.avoided.insert(self.scenes.len() - 1);
            }
        }
    }

    pub fn add(&mut self, scene: Scene) {
        if let Some(i) = self.index.get(&scene.name) {
            self.gone.remove(i);
            return;
        }
        let i = self.scenes.len();
        if self.unfit.contains(&scene.name) {
            self.tagged.insert(i);
            self.avoided.insert(i);
        }
        self.index.insert(scene.name.clone(), i);
        self.scenes.push(scene);
        self.order.push(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packs_presets_come_and_go_and_never_play_what_the_survey_skips() {
        let tags = Tags::from([("b/flash".to_owned(), vec!["strobe".to_owned()])]);
        let here = Scene { name: "a".into(), kind: Kind::Milkdrop("/p/a.milk".into()) };
        let mut r = Registry::new(vec![here], &tags, &SKIP.map(String::from), 1);
        r.set_packed(vec![], vec!["a".into(), "b/calm".into(), "b/flash".into()]);
        assert_eq!(r.names(), ["a", "b/calm", "b/flash"]);
        let mut playable = r.playable();
        playable.sort();
        assert_eq!(playable, ["a", "b/calm"]);
        r.set_packed(vec![], vec![]);
        assert_eq!(r.names(), ["a"], "the preset that is a file here stays");
    }

    #[test]
    fn a_packs_scenes_come_and_go() {
        let mut r = registry(&["a", "native/x"], &[]);
        r.played("native/x");
        r.set_packed(vec!["native/y".into()], vec![]);
        assert_eq!(r.names(), ["a", "native/y"]);
        assert_eq!(r.len(), 2);
        assert!(r.find("native/x").is_none());
        assert!((0..50).all(|_| r.next().unwrap().name != "native/x" && r.random().unwrap().name != "native/x"));
        assert_eq!(r.sibling(1).unwrap().name, "native/y");
        r.set_packed(vec!["native/x".into()], vec![]);
        assert_eq!(r.names(), ["a", "native/x"]);
    }

    fn registry(names: &[&str], tags: &[(&str, &str)]) -> Registry {
        let scenes = names
            .iter()
            .map(|n| Scene { name: (*n).into(), kind: if scene::is_native(n) { Kind::Native } else { Kind::Milkdrop(PathBuf::from(format!("/p/{n}.milk"))) } })
            .collect();
        let tags = tags.iter().map(|(n, t)| ((*n).to_string(), vec![(*t).to_string()])).collect();
        Registry::new(scenes, &tags, &SKIP.map(String::from), 7)
    }

    #[test]
    fn deals_presets_and_native_scenes_but_never_a_skipped_tag() {
        let mut r = registry(&["a", "b", "c", "native/x", "native/y"], &[("b", "slow"), ("c", "flashy"), ("native/y", "slow")]);
        let mut dealt = HashSet::new();
        for _ in 0..40 {
            dealt.insert(r.next().unwrap().name);
            dealt.insert(r.random().unwrap().name);
        }
        assert_eq!(dealt, HashSet::from(["a", "c", "native/x"].map(String::from)));
        assert_eq!(r.playable().len(), 3);
    }

    #[test]
    fn deals_every_scene_before_repeating_one() {
        let mut r = registry(&["a", "b", "c", "d"], &[]);
        let first: HashSet<String> = (0..4).map(|_| r.next().unwrap().name).collect();
        assert_eq!(first.len(), 4);
    }

    #[test]
    fn plays_on_when_everything_is_skipped() {
        let mut r = registry(&["a", "b"], &[("a", "slow"), ("b", "slow")]);
        assert!(r.next().is_some() && r.random().is_some());
        assert!(registry(&[], &[]).next().is_none());
    }

    #[test]
    fn a_slow_scene_is_reduced_then_dropped() {
        for name in ["a", "native/x"] {
            let mut r = registry(&["a", "native/x"], &[]);
            r.played(name);
            assert_eq!(r.slow().unwrap().1, Slow::Reduce, "{name}");
            assert!(r.is_heavy(name));
            assert_eq!(r.slow().unwrap().1, Slow::Drop, "{name}");
        }
    }

    #[test]
    fn remembers_skips_between_runs() {
        let dir = std::env::temp_dir().join(format!("stage-registry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("presets")).unwrap();
        std::fs::create_dir_all(dir.join("native")).unwrap();
        for f in ["presets/a.milk", "presets/b.milk", "native/x.wgsl"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let open = || {
            let (presets, tags) = (dir.join("presets"), Tags::new());
            Registry::scan(Sources { presets: &presets, root: &dir, tags: &tags, skip: &[], skipped: Some(dir.join("skipped.txt")) }, 1)
        };
        let mut r = open();
        let all = r.playable().len();
        r.avoid("a").unwrap();
        r.avoid("a").unwrap();
        r.avoid("native/x").unwrap();
        let mut r = open();
        assert_eq!((r.skipped(), r.playable().len()), (2, all - 2));
        r.set_skipped("a.milk", false);
        assert_eq!((r.skipped(), r.playable().len()), (1, all - 1));
        r.clear_skipped();
        assert_eq!((r.skipped(), r.playable().len()), (0, all));
        assert_eq!(open().skipped(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn steps_within_a_folder_and_back_through_history() {
        let mut r = registry(&["a/1", "a/2", "a/3", "b/1"], &[]);
        assert!(r.sibling(1).is_none() && r.before().is_none());
        for (from, by, want) in [("a/1", 1, "a/2"), ("a/1", -1, "a/3"), ("a/3", 1, "a/1"), ("b/1", 1, "b/1")] {
            r.played(from);
            assert_eq!(r.sibling(by).unwrap().name, want, "{from} {by}");
        }
        assert_eq!(r.before().unwrap().name, "a/3");
        r.forget_before();
        assert_eq!((r.current().unwrap().name.as_str(), r.before().unwrap().name.as_str()), ("b/1", "a/1"));
        r.forget_current();
        assert_eq!(r.current().unwrap().name, "a/1");
        assert!(r.before().is_some());
        assert_eq!(r.find("a/2.milk").unwrap().name, "a/2");
        assert!(r.find("a/4").is_none());
    }
}
