//! V1Z's HUD as a layer of its own, drawn natively in Rust from the hub
//! state. The WebView runs only the cuts (its page hides the HUD); the HUD is
//! drawn here with true alpha — dark text plates and exact colors — which
//! brightness keying on the WebView's opaque frames can't give.
//!
//! The drawing itself is the pure `hudlayer` crate, so it is unit-tested and
//! rendered headless to PNGs without a phone.

use hud::protocol::HudMode;
use hudlayer::{Deck, Mode, Spec, Track};
use render::LayerSlot;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The HUD is authored for the droid's 1080p output, like the native QR.
const FRAME: (u32, u32) = (1920, 1080);
/// The meters move every frame; redraw them at most this often.
const METER_EVERY: Duration = Duration::from_millis(66);

/// The HUD shows the track on air's artist and title (the drawer's TITLE switch).
pub static TITLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub struct Hud {
    pub slot: Arc<LayerSlot>,
    last: Option<Spec>,
    last_meters: [f32; 3],
    drawn: Instant,
    /// The thread that draws and uploads a picture: a 1080p raster and its
    /// upload take longer than a frame, so the render loop only asks.
    artist: Option<std::sync::mpsc::Sender<Spec>>,
}

impl Hud {
    pub fn new() -> Self {
        Self {
            slot: LayerSlot::new(),
            last: None,
            last_meters: [0.0; 3],
            drawn: Instant::now(),
            artist: None,
        }
    }

    /// Put the HUD the hub describes on the layer, redrawing only when its
    /// content changes (or it shows the meters, they moved and a little time
    /// has passed). A HUD that draws nothing costs nothing.
    pub fn tend(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &hud::State,
        meters: [f32; 3],
    ) {
        let spec = Spec {
            mode: match state.mode {
                HudMode::Full => Mode::Full,
                HudMode::Compact => Mode::Compact,
                HudMode::Hidden => Mode::Hidden,
            },
            opacity: state.hud_opacity,
            show_ids: state.id,
            show_title: TITLE.load(std::sync::atomic::Ordering::Relaxed),
            now: Track {
                artist: state.now.artist.clone(),
                title: state.now.title.clone(),
            },
            playing: track_ids(state),
            meters,
        };
        let content = self.last.as_ref().is_none_or(|l| !l.same_content(&spec));
        let meters_moved = spec.draws_meters() && meters_changed(self.last_meters, meters);
        if !content && !(meters_moved && self.drawn.elapsed() >= METER_EVERY) {
            return;
        }
        self.last_meters = meters;
        self.drawn = Instant::now();
        if spec.blank() {
            // nothing to show: no raster, no upload. Sent to the artist all
            // the same, so a picture still on its way cannot land after this.
            self.slot.clear();
        }
        let artist = self.artist.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<Spec>();
            let (slot, device, queue) = (self.slot.clone(), device.clone(), queue.clone());
            let _ = std::thread::Builder::new()
                .name("hud".into())
                .spawn(move || {
                    while let Ok(mut spec) = rx.recv() {
                        // only the newest asked for is worth drawing
                        while let Ok(newer) = rx.try_recv() {
                            spec = newer;
                        }
                        draw(&slot, &device, &queue, &spec);
                    }
                });
            tx
        });
        let _ = artist.send(spec.clone());
        self.last = Some(spec);
    }
}

fn draw(slot: &LayerSlot, device: &wgpu::Device, queue: &wgpu::Queue, spec: &Spec) {
    if spec.blank() {
        return slot.clear();
    }
    let pixels = hudlayer::render(spec, FRAME.0, FRAME.1);
    let extent = wgpu::Extent3d {
        width: FRAME.0,
        height: FRAME.1,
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
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(FRAME.0 * 4),
                    rows_per_image: None,
                },
                extent,
            );
        },
    );
}

/// The tracks the page shows as IDs, mirroring V1Z's `tracksOf`.
fn track_ids(state: &hud::State) -> Vec<Track> {
    let now = Track {
        artist: state.now.artist.clone(),
        title: state.now.title.clone(),
    };
    let decks: Vec<Deck> = state
        .decks
        .iter()
        .map(|d| Deck {
            player: d.player,
            playing: d.playing,
            on_air: d.on_air,
            artist: d.artist.clone(),
            title: d.title.clone(),
        })
        .collect();
    hudlayer::tracks_of(&now, &decks, state.focus)
}

fn meters_changed(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).any(|i| (a[i] - b[i]).abs() >= 0.02)
}
