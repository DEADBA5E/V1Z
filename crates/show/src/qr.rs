//! The QR code of the tracker's address, in a corner of the output. V1Z's
//! page draws its own, but here that page only draws the cuts, so the code is
//! a layer of its own.

use render::LayerSlot;
use std::sync::Arc;

pub struct Qr {
    pub slot: Arc<LayerSlot>,
    shown: Option<(String, String, (u32, u32))>,
}

impl Qr {
    pub fn new() -> Self {
        Self {
            slot: LayerSlot::new(),
            shown: None,
        }
    }

    /// Show the code of `url`, or nothing, at the compositor's `frame` size:
    /// drawn again only when either changes.
    pub fn tend(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        code: Option<(&str, &str)>,
        frame: (u32, u32),
    ) {
        let (url, title) = code.unwrap_or(("", ""));
        if self
            .shown
            .as_ref()
            .is_some_and(|(u, t, f)| u.as_str() == url && t.as_str() == title && *f == frame)
        {
            return;
        }
        self.shown = Some((url.to_owned(), title.to_owned(), frame));
        let Some(pixels) = picture(url, title, frame) else {
            return self.slot.clear();
        };
        let extent = wgpu::Extent3d {
            width: frame.0,
            height: frame.1,
            depth_or_array_layers: 1,
        };
        let _ = self.slot.publish(
            device,
            queue,
            extent,
            wgpu::TextureFormat::Rgba8Unorm,
            |_, texture| {
                queue.write_texture(
                    texture.as_image_copy(),
                    &pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(frame.0 * 4),
                        rows_per_image: None,
                    },
                    extent,
                );
            },
        );
    }
}

/// A clear frame with the code, black on white, at its bottom right, and its
/// title in a strip beneath it when it has one.
fn picture(url: &str, title: &str, frame: (u32, u32)) -> Option<Vec<u8>> {
    let strip = if title.trim().is_empty() { 0 } else { 40 };
    let (px, rect) = droid::qr::titled(url, frame, strip)?;
    Some(if strip == 0 {
        px
    } else {
        hudlayer::label(px, frame.0, frame.1, rect, title)
    })
}

// ---- what the corner says: off, the tracker, or a link; kept in a file

use droid::qr::{Corner, Mode};
use std::path::PathBuf;
use std::sync::Mutex;

static CORNER: Mutex<Option<(Corner, Option<PathBuf>)>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Corner) -> T, changes: bool) -> T {
    let mut held = CORNER.lock().unwrap();
    let (corner, file) = held.get_or_insert_with(|| (Corner::default(), None));
    let out = f(corner);
    if let (true, Some(file)) = (changes, file.as_ref()) {
        let _ = std::fs::write(file, corner.format());
    }
    out
}

/// Read what was kept in `file`, and keep changes there from now on.
pub fn restore(file: PathBuf) {
    let corner = Corner::parse(&std::fs::read_to_string(&file).unwrap_or_default());
    *CORNER.lock().unwrap() = Some((corner, Some(file)));
}

pub fn corner() -> Corner {
    with(|c| c.clone(), false)
}

pub fn set_mode(mode: Mode) {
    with(|c| c.mode = mode, true);
}

pub fn set_link(link: &str) {
    with(|c| c.link = link.trim().to_owned(), true);
}

pub fn set_title(title: &str) {
    with(|c| c.title = title.trim().to_owned(), true);
}
