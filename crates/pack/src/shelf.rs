use crate::{Kind, Pack, check, sha256};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

const LIST: &str = "packs.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Origin {
    id: String,
    url: String,
    etag: String,
}

#[derive(Clone, Debug)]
pub struct Held {
    pub pack: Arc<Pack>,
    pub url: String,
    pub etag: String,
}

/// The packs held here, in the order they were added: the first with a name plays it.
#[derive(Default)]
pub struct Shelf {
    dir: RwLock<PathBuf>,
    held: RwLock<Vec<Held>>,
    changing: Mutex<()>,
}

static SHELF: std::sync::LazyLock<Shelf> = std::sync::LazyLock::new(Shelf::default);

pub fn shelf() -> &'static Shelf {
    &SHELF
}

fn write(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path)).with_context(|| format!("write {}", path.display()))
}

impl Shelf {
    /// Take the packs kept in `dir`, and say which could not be read.
    pub fn open(&self, dir: &Path) -> Vec<String> {
        let _one = self.changing.lock().unwrap();
        let list: Vec<Origin> = std::fs::read(dir.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut failed = vec![];
        let mut held = vec![];
        for Origin { id, url, etag } in list {
            match Pack::open(&dir.join(format!("{id}.zip"))) {
                Ok(pack) => held.push(Held { pack: Arc::new(pack), url, etag }),
                Err(e) => failed.push(format!("{id}: {e:#}")),
            }
        }
        *self.dir.write().unwrap() = dir.into();
        *self.held.write().unwrap() = held;
        failed
    }

    pub fn held(&self) -> Vec<Held> {
        self.held.read().unwrap().clone()
    }

    pub fn get(&self, id: &str) -> Option<Held> {
        self.held.read().unwrap().iter().find(|h| h.pack.manifest.id == id).cloned()
    }

    fn keep(&self, held: Vec<Held>) -> anyhow::Result<()> {
        let list: Vec<Origin> = held.iter().map(|h| Origin { id: h.pack.manifest.id.clone(), url: h.url.clone(), etag: h.etag.clone() }).collect();
        write(&self.dir.read().unwrap().join(LIST), &serde_json::to_vec_pretty(&list)?)?;
        *self.held.write().unwrap() = held;
        Ok(())
    }

    /// Add a pack, or put a new version in the place of the one held.
    pub fn add(&self, bytes: &[u8], url: &str, etag: &str) -> anyhow::Result<Held> {
        let manifest = check(bytes)?;
        let _one = self.changing.lock().unwrap();
        let dir = self.dir.read().unwrap().clone();
        std::fs::create_dir_all(&dir).with_context(|| format!("make {}", dir.display()))?;
        let path = dir.join(format!("{}.zip", manifest.id));
        write(&path, bytes)?;
        let new = Held { pack: Arc::new(Pack { manifest, sha256: sha256(bytes), path }), url: url.into(), etag: etag.into() };
        let mut held = self.held();
        match held.iter_mut().find(|h| h.pack.manifest.id == new.pack.manifest.id) {
            Some(old) => *old = new.clone(),
            None => held.push(new.clone()),
        }
        self.keep(held)?;
        Ok(new)
    }

    pub fn remove(&self, id: &str) -> anyhow::Result<bool> {
        let _one = self.changing.lock().unwrap();
        let mut held = self.held();
        let Some(at) = held.iter().position(|h| h.pack.manifest.id == id) else { return Ok(false) };
        let gone = held.remove(at);
        self.keep(held)?;
        let _ = std::fs::remove_file(&gone.pack.path);
        Ok(true)
    }

    pub fn owner(&self, kind: Kind, name: &str) -> Option<Arc<Pack>> {
        self.held.read().unwrap().iter().find(|h| h.pack.piece(kind, name).is_some()).map(|h| h.pack.clone())
    }

    pub fn has(&self, kind: Kind, name: &str) -> bool {
        self.owner(kind, name).is_some()
    }

    pub fn source(&self, kind: Kind, name: &str) -> Option<Vec<u8>> {
        self.owner(kind, name)?.source(kind, name)
    }

    pub fn thumb(&self, kind: Kind, name: &str) -> Option<Vec<u8>> {
        self.owner(kind, name)?.thumb(kind, name)
    }

    pub fn names(&self, kind: Kind) -> Vec<String> {
        let mut names: Vec<String> = self.held.read().unwrap().iter().flat_map(|h| h.pack.manifest.pieces.iter().filter(|p| p.kind == kind).map(|p| p.name.clone()).collect::<Vec<_>>()).collect();
        names.sort();
        names.dedup();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for (name, text) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn manifest(id: &str, pieces: &str) -> String {
        format!(r#"{{"type":"cut-pack","id":"{id}","name":"{id}","pieces":[{pieces}]}}"#)
    }

    fn pack(id: &str, cut: &str, source: &str) -> Vec<u8> {
        zip(&[("manifest.json", &manifest(id, &format!(r#"{{"kind":"cut","name":"{cut}","file":"a.js"}}"#))), ("a.js", source)])
    }

    fn place(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_first_pack_added_wins_and_the_next_steps_in_when_it_goes() {
        let dir = place("order");
        let shelf = Shelf::default();
        shelf.open(&dir);
        shelf.add(&pack("one", "x", "1"), "http://a/one.zip", "e1").unwrap();
        shelf.add(&pack("two", "x", "2"), "", "").unwrap();
        assert_eq!(shelf.source(Kind::Cut, "x").unwrap(), b"1");
        shelf.add(&pack("one", "x", "1b"), "http://a/one.zip", "e2").unwrap();
        assert_eq!(shelf.source(Kind::Cut, "x").unwrap(), b"1b");
        let again = Shelf::default();
        assert!(again.open(&dir).is_empty());
        assert_eq!(again.held().iter().map(|h| (h.pack.manifest.id.as_str(), h.etag.as_str())).collect::<Vec<_>>(), [("one", "e2"), ("two", "")]);
        assert!(again.remove("one").unwrap());
        assert!(!again.remove("one").unwrap());
        assert_eq!(again.source(Kind::Cut, "x").unwrap(), b"2");
        assert_eq!(again.names(Kind::Cut), ["x"]);
        assert!(!dir.join("one.zip").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_bad_pack_is_refused_whole_and_the_held_one_stays() {
        let dir = place("bad");
        let shelf = Shelf::default();
        shelf.open(&dir);
        shelf.add(&pack("one", "x", "1"), "", "").unwrap();
        let big = "x".repeat(crate::MAX_SOURCE as usize + 1);
        let cut = |name: &str, more: &str| manifest("one", &format!(r#"{{"kind":"cut","name":"{name}","file":"a.js"{more}}}"#));
        for (bytes, why) in [
            (b"nope".to_vec(), "not a zip"),
            (zip(&[("a.js", "")]), "manifest.json"),
            (zip(&[("manifest.json", &cut("x", ""))]), "a.js is not in the pack"),
            (zip(&[("manifest.json", &cut("x", "")), ("a.js", &big)]), "over 2048 KB"),
            (zip(&[("manifest.json", &cut("../x", "")), ("a.js", "")]), "bad Cut name"),
            (zip(&[("manifest.json", &cut("x", r#","thumb":"a.js""#)), ("a.js", "1")]), "not a jpeg"),
            (zip(&[("manifest.json", &manifest("one", "").replace("cut-pack", "app"))]), "is a \"app\", not a cut-pack"),
            (pack("../up", "x", ""), "bad pack id"),
            (zip(&[("manifest.json", &cut("x", "").replace("\"cut\"", "\"palette\"")), ("a.js", r##"["#000000","#ff0000","#00ff00","blue"]"##)]), "bad color"),
        ] {
            let said = format!("{:#}", shelf.add(&bytes, "", "").unwrap_err());
            assert!(said.contains(why), "{said} should say {why}");
        }
        assert_eq!(shelf.source(Kind::Cut, "x").unwrap(), b"1");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
