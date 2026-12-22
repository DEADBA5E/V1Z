use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MEMORY: usize = 16;
const DISK: usize = 256;

#[derive(Default)]
pub struct ArtCache {
    dir: Mutex<Option<PathBuf>>,
    mem: Mutex<VecDeque<(String, Arc<[u8]>)>>,
}

impl ArtCache {
    pub fn set_dir(&self, dir: PathBuf) {
        *self.dir.lock().unwrap() = Some(dir);
    }

    pub fn get(&self, hash: &str) -> Option<Arc<[u8]>> {
        if !valid(hash) {
            return None;
        }
        if let Some(bytes) = self.mem.lock().unwrap().iter().find(|(h, _)| h == hash).map(|(_, b)| b.clone()) {
            return Some(bytes);
        }
        let path = self.dir.lock().unwrap().as_ref()?.join(hash);
        let bytes: Arc<[u8]> = std::fs::read(path).ok()?.into();
        self.remember(hash, bytes.clone());
        Some(bytes)
    }

    pub fn put(&self, hash: &str, bytes: Arc<[u8]>) -> std::io::Result<()> {
        if !valid(hash) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("bad art hash {hash:?}")));
        }
        self.remember(hash, bytes.clone());
        let Some(dir) = self.dir.lock().unwrap().clone() else { return Ok(()) };
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!(".{hash}"));
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, dir.join(hash))?;
        prune(&dir);
        Ok(())
    }

    fn remember(&self, hash: &str, bytes: Arc<[u8]>) {
        let mut mem = self.mem.lock().unwrap();
        mem.retain(|(h, _)| h != hash);
        if mem.len() == MEMORY {
            mem.pop_front();
        }
        mem.push_back((hash.into(), bytes));
    }
}

pub fn valid(hash: &str) -> bool {
    (1..=64).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" }
}

fn prune(dir: &std::path::Path) {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| valid(&e.file_name().to_string_lossy()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= DISK {
        return;
    }
    files.sort();
    for (_, path) in &files[..files.len() - DISK] {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_in_memory_and_on_disk() {
        let dir = std::env::temp_dir().join(format!("v1z-art-{}", std::process::id()));
        let cache = ArtCache::default();
        cache.set_dir(dir.clone());
        cache.put("abc123", Arc::from(&b"\x89PNG data"[..])).unwrap();
        assert_eq!(std::fs::read(dir.join("abc123")).unwrap(), b"\x89PNG data");
        let fresh = ArtCache::default();
        fresh.set_dir(dir.clone());
        assert_eq!(fresh.get("abc123").as_deref(), Some(&b"\x89PNG data"[..]));
        assert!(cache.put("../etc/passwd", Arc::from(&b""[..])).is_err());
        assert!(cache.get("nothere").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
