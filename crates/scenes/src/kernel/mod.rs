//! The kernel scenes: native scenes written in Rust and compiled into the app.
//! A WGSL file under `native/` is the drop-in kind, one full-frame shader; a
//! kernel scene is handed the GPU and the frame and does whatever it likes
//! (several passes, particles, a simulation on the CPU). Both are a
//! [`crate::Native`], are named `native/<name>`, and sit in the same
//! rotation as the MilkDrop presets.
//!
//! To add one: write the module, implement `Native`, and add its line to
//! [`SCENES`].

mod bz;
mod sandplate;
mod spectr3;

use crate::Native;

/// Makes a scene for a target of this format.
pub type Make = fn(&wgpu::Device, wgpu::TextureFormat) -> anyhow::Result<Box<dyn Native>>;

/// Every kernel scene, by the name after `native/`.
pub const SCENES: &[(&str, Make)] = &[
    ("bz", bz::make),
    ("sandplate", sandplate::make),
    ("spectr3-flyover", spectr3::flyover),
    ("spectr3-cliff", spectr3::cliff),
    ("spectr3-topdown", spectr3::topdown),
    ("spectr3-orbit", spectr3::orbit),
    ("spectr3-pushin", spectr3::pushin),
    ("spectr3-canyon", spectr3::canyon),
];

pub fn find(name: &str) -> Option<Make> {
    let short = name.strip_prefix("native/")?;
    SCENES.iter().find(|(n, _)| *n == short).map(|(_, m)| *m)
}

pub fn names() -> impl Iterator<Item = String> {
    SCENES.iter().map(|(n, _)| format!("native/{n}"))
}
