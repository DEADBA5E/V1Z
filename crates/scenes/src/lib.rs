//! The native scenes. Anything that implements [`Native`] is one: it is
//! handed the GPU and the frame each tick and draws what it likes into the
//! target (the same one MilkDrop blits to on the droid). There are two kinds:
//!
//! - the drop-in: one `.wgsl` file, a full-frame fragment shader ([`Wgsl`]),
//!   compiled under the shared prologue in the `scene` crate;
//! - the kernel scenes: Rust compiled into the app ([`kernel`]), free to run
//!   several passes, particles or a simulation.
//!
//! Nothing here knows about Android. The droid app draws these, and so does
//! `scene-harness` (src/bin/harness.rs), which renders every scene headless
//! against a stand-in track and checks it, on any machine with a GPU.

pub mod caught;
pub mod cymatics;
pub mod kernel;
pub mod track;
pub mod wgsl;

pub use wgsl::Wgsl;

/// The format a scene's target has.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// How long a scene takes to dissolve in over the frame before it.
pub const BLEND: f32 = 2.7;

/// The frame's clock and size.
#[derive(Clone, Copy, Debug)]
pub struct Info {
    /// Seconds since the show began. Never assume it starts at 0.
    pub time: f64,
    pub width: u32,
    pub height: u32,
}

/// What a scene is handed each frame: the GPU, the pass to draw into, and what
/// the show knows.
pub struct Frame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub enc: &'a mut wgpu::CommandEncoder,
    /// The scene's target. It holds the frame before; a scene that loads it
    /// and blends by its own fade dissolves in.
    pub target: &'a wgpu::TextureView,
    pub info: Info,
    /// The lead deck's beat, or two a second with no deck.
    pub beat: f32,
    /// Bass, mid, treble, as MilkDrop hears them (near 1 on a steady track).
    pub levels: [f32; 3],
    /// The spectrum, in [`scene::spectrum::BINS`] log-spaced bins (C1 up nine
    /// octaves), each 0..1: the newest moment's column. The three bands are
    /// its coarse stand-in when a deck plays and the mic is off.
    pub spectrum: [f32; scene::spectrum::BINS],
    /// The palette's three accent colors.
    pub accents: [[f32; 3]; 3],
}

/// A native scene.
pub trait Native: wgpu::WasmNotSend {
    fn frame(&mut self, f: &mut Frame<'_>);
}

/// Make the scene of this name: a kernel scene, or else the WGSL source given.
/// A bad shader is an `Err`, never a crash.
pub fn open(
    device: &wgpu::Device,
    name: &str,
    source: Option<&str>,
    format: wgpu::TextureFormat,
) -> anyhow::Result<Box<dyn Native>> {
    let Some(source) = source else {
        let make = kernel::find(name).ok_or_else(|| anyhow::anyhow!("no scene named {name:?}"))?;
        return make(device, format);
    };
    Ok(Box::new(Wgsl::compile(device, name, source, format)?))
}
