//! The droid's side of the native scenes: which there are (the `.wgsl` files
//! bundled under `native/`, and the kernel scenes compiled in) and opening one.
//! The scenes themselves, the trait they implement and the harness that checks
//! them are the `scenes` crate, which builds on any machine.

use std::path::{Path, PathBuf};

pub use scenes::{Frame, Info, Native};

/// The native scenes: the `.wgsl` files under `native/` and the kernel's.
pub struct Scenes {
    root: PathBuf,
    names: Vec<String>,
}

impl Scenes {
    /// Scan the bundle root for the `.wgsl` scenes under `native/`.
    pub fn scan(root: &Path) -> Self {
        let dir = root.join(scene::DIR);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter_map(|p| scene::name(root, &p))
            .collect();
        names.extend(scenes::kernel::names());
        names.sort();
        names.dedup();
        Self {
            root: root.to_path_buf(),
            names,
        }
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Add a scene by name (a downloaded one) so it joins the rotation without
    /// a rescan.
    pub fn add(&mut self, name: String) {
        if !self.names.contains(&name) {
            self.names.push(name);
            self.names.sort();
        }
    }

    /// Whether there is a scene of this name: a kernel scene or a file.
    pub fn has(&self, name: &str) -> bool {
        scenes::kernel::find(name).is_some() || self.find(name).is_some()
    }

    fn find(&self, name: &str) -> Option<PathBuf> {
        scene::file(&self.root, name).filter(|p| p.is_file())
    }

    /// Make the scene ready to draw. A kernel scene wins over a file of its
    /// name; a bad shader is an `Err`, never a crash.
    pub fn open(&self, device: &wgpu::Device, name: &str) -> anyhow::Result<Box<dyn Native>> {
        let source = match scenes::kernel::find(name) {
            Some(_) => None,
            None => Some(self.source(name)?),
        };
        scenes::open(device, name, source.as_deref(), render::SCENE_FORMAT)
    }

    fn source(&self, name: &str) -> anyhow::Result<String> {
        let path = self
            .find(name)
            .ok_or_else(|| anyhow::anyhow!("no scene named {name:?}"))?;
        std::fs::read_to_string(&path).map_err(|e| anyhow::anyhow!("read {}: {e}", path.display()))
    }
}
