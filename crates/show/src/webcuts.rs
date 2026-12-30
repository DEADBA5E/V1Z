//! V1Z's cuts are JavaScript, and Android's WebView is the engine that runs
//! them: `MainActivity` draws V1Z's display page on a display nobody sees and
//! hands every frame of it here. The render loop lays the newest one over
//! MilkDrop, so a cut is in everything the renderer puts out.

use render::LayerSlot;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

static NEWEST: Mutex<Option<Frame>> = Mutex::new(None);
/// The cuts take their color from the palette on air (the drawer's CUT COLOR).
pub static TINT: AtomicBool = AtomicBool::new(false);
/// A frame's buffer the loop has uploaded, for the page's thread to fill again.
static SPARE: Mutex<Option<Frame>> = Mutex::new(None);
/// The ramp of hues the cuts are tinted with, when they are.
static HUES: Mutex<Option<[[u8; 3]; 256]>> = Mutex::new(None);

/// The page's frames carry real alpha (seen once, believed from then on).
static ALPHA: AtomicBool = AtomicBool::new(false);

static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Take frames from a page that knows this key; from none until it is set.
pub fn trust(key: String) {
    let _ = KEY.set(key);
}

pub fn trusts(key: &str) -> bool {
    KEY.get().is_some_and(|known| !known.is_empty() && known == key)
}

/// The widest texture every GPU takes.
const SIDE: usize = 2048;

/// A frame the page sent itself: RGBA as a canvas reads it back, with alpha
/// that is not in the colors yet.
pub fn sent(mut pixels: Vec<u8>, w: usize, h: usize) {
    if w > SIDE || h > SIDE || pixels.len() != w * h * 4 {
        return;
    }
    ALPHA.store(true, Ordering::Relaxed);
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
    }
    give(&pixels, w, h, w * 4);
}

/// The page's newest frame: RGBA rows `stride` bytes apart.
pub fn give(rows: &[u8], w: usize, h: usize, stride: usize) {
    if w == 0 || h == 0 || stride < w * 4 || rows.len() < stride * (h - 1) + w * 4 {
        return;
    }
    // a buffer the loop has finished with, else the frame it never took
    let spare = SPARE.lock().unwrap().take();
    let mut frame = spare
        .or_else(|| NEWEST.lock().unwrap().take())
        .filter(|f| f.pixels.len() == w * h * 4)
        .unwrap_or_else(|| Frame {
            width: 0,
            height: 0,
            pixels: vec![0; w * h * 4],
        });
    (frame.width, frame.height) = (w as u32, h as u32);
    for (y, out) in frame.pixels.chunks_exact_mut(w * 4).enumerate() {
        out.copy_from_slice(&rows[y * stride..y * stride + w * 4]);
    }
    // The pixel work is done here, on the page's thread, so the render loop
    // only uploads. A display's picture comes back opaque, black where the
    // page drew nothing: then a pixel hides what is under it only as much as
    // it is lit. Real alpha, when the page's frames have it, is kept as it is.
    if !ALPHA.load(Ordering::Relaxed) && frame.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
    {
        ALPHA.store(true, Ordering::Relaxed);
    }
    if !ALPHA.load(Ordering::Relaxed) {
        for p in frame.pixels.as_chunks_mut::<4>().0 {
            p[3] = p[0].max(p[1]).max(p[2]);
        }
    }
    let ramp = *HUES.lock().unwrap();
    if let Some(ramp) = ramp.filter(|_| TINT.load(Ordering::Relaxed)) {
        tint(&mut frame.pixels, &ramp);
    }
    // Uploaded here too, once the loop has lent the GPU: an upload waits for
    // the GPU to take it, and that wait belongs on this thread, not in a frame.
    let Some((device, queue, slot)) = GPU.get() else {
        *NEWEST.lock().unwrap() = Some(frame);
        return;
    };
    upload(slot, device, queue, &frame);
    *SPARE.lock().unwrap() = Some(frame);
}

/// The GPU and the layer, lent by the render loop at its first frame.
static GPU: std::sync::OnceLock<(wgpu::Device, wgpu::Queue, Arc<LayerSlot>)> =
    std::sync::OnceLock::new();

fn upload(slot: &LayerSlot, device: &wgpu::Device, queue: &wgpu::Queue, f: &Frame) {
    let extent = wgpu::Extent3d {
        width: f.width,
        height: f.height,
        depth_or_array_layers: 1,
    };
    let _ = slot.publish(
        device,
        queue,
        extent,
        wgpu::TextureFormat::Rgba8Unorm,
        |_, texture| {
            queue.write_texture(
                texture.as_image_copy(),
                &f.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(f.width * 4),
                    rows_per_image: None,
                },
                extent,
            );
        },
    );
}

pub struct WebCuts {
    pub slot: Arc<LayerSlot>,
}

impl WebCuts {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            slot: LayerSlot::new(),
        }
    }

    /// Put the newest frame of the page, if there is one, on the layer.
    pub fn tend(&self, device: &wgpu::Device, queue: &wgpu::Queue, palette: Option<[[f32; 3]; 9]>) {
        // the colors the page's thread tints the next frames with
        let ramp = palette.filter(|_| TINT.load(Ordering::Relaxed)).map(hues);
        if *HUES.lock().unwrap() != ramp {
            *HUES.lock().unwrap() = ramp;
        }
        let (device, queue, slot) =
            GPU.get_or_init(|| (device.clone(), queue.clone(), self.slot.clone()));
        // a frame that came before the GPU was lent
        if let Some(f) = NEWEST.lock().unwrap().take() {
            upload(slot, device, queue, &f);
            *SPARE.lock().unwrap() = Some(f);
        }
    }
}

/// The palette as a ramp of hues: for each brightness, the color a pixel that
/// bright takes, at full strength. Dark pixels take the palette's dark end,
/// bright ones its bright end.
fn hues(mut palette: [[f32; 3]; 9]) -> [[u8; 3]; 256] {
    let luma = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    palette.sort_by(|a, b| luma(a).total_cmp(&luma(b)));
    let mut out = [[0; 3]; 256];
    for (i, o) in out.iter_mut().enumerate() {
        let at = i as f32 / 255.0 * 8.0;
        let k = (at as usize).min(7);
        let f = at - k as f32;
        let c: [f32; 3] =
            std::array::from_fn(|j| palette[k][j] * (1.0 - f) + palette[k + 1][j] * f);
        // only the hue: the pixel keeps its own brightness
        let top = c[0].max(c[1]).max(c[2]).max(1e-3);
        *o = c.map(|v| (v / top * 255.0) as u8);
    }
    out
}

/// Recolor premultiplied RGBA in place: each pixel keeps its brightness and
/// its alpha and takes the hue the ramp gives that brightness.
fn tint(pixels: &mut [u8], hues: &[[u8; 3]; 256]) {
    for p in pixels.as_chunks_mut::<4>().0 {
        let v = u32::from(p[0].max(p[1]).max(p[2]));
        if v == 0 {
            continue;
        }
        // brightness against the pixel's own alpha, so a faint edge of a bright shape reads bright
        let a = u32::from(p[3]).max(v);
        let hue = hues[(v * 255 / a) as usize];
        for (c, h) in p[..3].iter_mut().zip(hue) {
            *c = (v * u32::from(h) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_page_with_the_key_may_send_frames() {
        assert!(!trusts(""));
        trust("k".into());
        assert_eq!(["", "x", "k"].map(trusts), [false, false, true]);
    }

    #[test]
    fn a_sent_frame_has_its_alpha_in_its_colors() {
        sent(vec![200, 100, 0, 128, 255, 255, 255, 0], 2, 1);
        let frame = NEWEST.lock().unwrap().take().unwrap();
        assert_eq!(frame.pixels, [100, 50, 0, 128, 0, 0, 0, 0]);
        sent(vec![255; (SIDE + 1) * 4], SIDE + 1, 1);
        assert!(NEWEST.lock().unwrap().is_none(), "wider than a GPU takes");
    }

    #[test]
    fn a_tinted_pixel_keeps_its_brightness_and_alpha() {
        let mut palette = [[0.0; 3]; 9];
        for (i, c) in palette.iter_mut().enumerate() {
            *c = [i as f32 / 8.0, 0.0, 0.0];
        }
        let ramp = hues(palette);
        let mut px = [0, 200, 100, 255, 0, 0, 0, 0, 10, 40, 20, 40];
        tint(&mut px, &ramp);
        assert_eq!(px[..4], [200, 0, 0, 255]);
        assert_eq!(px[4..8], [0, 0, 0, 0]);
        assert_eq!(px[8..], [40, 0, 0, 40]);
    }
}
