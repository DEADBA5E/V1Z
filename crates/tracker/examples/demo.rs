//! The tracker on a desk: a synthetic six-minute track at 120 bpm, playing.
//!
//!   cargo run --example demo                      portrait, phone-sized
//!   cargo run --example demo -- --landscape
//!   cargo run --example demo -- --select          a cue selected, sheet open
//!   cargo run --example demo -- --shot out.png    draw, write a PNG, exit
//!   cargo run --example demo -- --at 95           start 95 s into the track
//!   cargo run --example demo -- --store DIR       keep cues on disk

use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tracker::{CueAction, Deck, HotCue, Intent, Model, Tracker};

const BEAT_MS: f64 = 500.0;
const ANCHOR_MS: f64 = 60.0;
const DURATION_MS: u32 = 360_000;

struct Demo {
    tracker: Tracker,
    model: Model,
    preview: Option<egui::TextureHandle>,
    start_ms: f64,
    started: Option<f64>,
    shot: Option<String>,
    frames: u32,
    done: Arc<AtomicBool>,
}

fn arg(name: &str) -> Option<String> {
    let mut args = std::env::args();
    args.find(|a| a == name).and_then(|_| args.next())
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

/// A waveform with a kick on every beat, hats between, and a shape to it:
/// intro, build, drop, breakdown, drop, outro.
fn columns() -> Vec<[u8; 3]> {
    let n = 4800;
    let col_ms = f64::from(DURATION_MS) / f64::from(n);
    let mut seed = 0x2545_f491_u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed % 1000) / 1000.0
    };
    (0..n)
        .map(|i| {
            let ms = f64::from(i) * col_ms;
            let beat = (ms - ANCHOR_MS) / BEAT_MS;
            let bar = beat / 4.0;
            let energy = match bar as i32 {
                i32::MIN..=15 => 0.35 + 0.02 * bar,
                16..=31 => 0.6,
                32..=63 => 1.0,
                64..=79 => 0.3,
                80..=87 => 0.3 + 0.08 * (bar - 80.0),
                88..=151 => 1.0,
                _ => (0.8 - 0.03 * (bar - 152.0)).max(0.1),
            };
            let phase = beat.rem_euclid(1.0);
            let kick = if energy > 0.32 || bar < 16.0 {
                (1.0 - phase * 3.0).max(0.0)
            } else {
                0.0
            };
            let hat = if (0.45..0.6).contains(&phase) {
                0.5
            } else {
                0.0
            };
            let body = 0.35 + 0.3 * noise();
            let level = (kick.max(body) * 235.0 * energy) as u8;
            // bass-heavy columns lean red-orange, the rest teal-blue
            let warm = kick * 0.9;
            let air = (hat + 0.3 * noise()).min(1.0);
            let mix = |a: f64, b: f64| (f64::from(level) * (a * warm + b * (1.0 - warm))) as u8;
            [mix(1.0, 0.1), mix(0.45, 0.55 + 0.3 * air), mix(0.1, 1.0)]
        })
        .collect()
}

fn model(at_ms: f64) -> Model {
    let hot = |letter: &str, beat: u32, name: &str, color: &str| HotCue {
        time_ms: (ANCHOR_MS + f64::from(beat - 1) * BEAT_MS) as u32,
        beat,
        hot: letter.into(),
        name: name.into(),
        color: color.into(),
    };
    Model {
        live: false,
        tape: 0,
        tape_grid: 0,
        detail: Vec::new(),
        grid: Vec::new(),
        decks: vec![
            Deck {
                player: 1,
                playing: true,
                master: true,
                on_air: true,
                bpm: 125.0,
                beat_in_bar: 1,
                title: "Night Drive (Extended Mix)".into(),
                artist: "SAYLESS".into(),
                key: "8A".into(),
                mic: false,
            },
            Deck {
                player: 2,
                playing: false,
                master: false,
                on_air: false,
                bpm: 126.0,
                beat_in_bar: 3,
                title: "Concrete Garden".into(),
                artist: "Unknown Artist feat. Somebody".into(),
                key: "9A".into(),
                mic: false,
            },
        ],
        focus: 1,
        track: "demo/night-drive".into(),
        columns: columns(),
        duration_ms: DURATION_MS,
        hot: vec![
            hot("A", 65, "build", "#30d158"),
            hot("B", 129, "DROP", "#ff8c00"),
            hot("C", 257, "break", ""),
            hot("", 353, "", ""),
        ],
        position_ms: at_ms as u32,
        beat: 1,
        playing: true,
        tempo: 1.0417,
        bpm: 125.004,
        preset: "Geiss/Geiss - Reaction Diffusion 2.milk".into(),
        cut: String::new(),
        status: String::new(),
        cuts: vec!["strobe".into(), "logo".into(), "tunnel".into()],
        lights: true,
        // off the charger: the header's alarm
        battery: Some(tracker::Battery {
            percent: 72,
            charging: false,
        }),
        thumbs: vec![],
        controls: vec![
            tracker::Control {
                key: "art".into(),
                label: "ART".into(),
                value: tracker::Setting::On(true),
                options: vec![],
            },
            tracker::Control {
                key: "viz.opacity".into(),
                label: "V1Z".into(),
                value: tracker::Setting::Level(0.8),
                options: vec![],
            },
            tracker::Control {
                key: "lights.lane".into(),
                label: "LIGHTS LANE".into(),
                value: tracker::Setting::On(true),
                options: vec![],
            },
            tracker::Control {
                key: "lights.usb".into(),
                label: "USB".into(),
                value: tracker::Setting::On(true),
                options: vec![],
            },
            tracker::Control {
                key: "lights.artnet".into(),
                label: "ART-NET".into(),
                value: tracker::Setting::On(false),
                options: vec![],
            },
            tracker::Control {
                key: "lights.address".into(),
                label: "ADDRESS".into(),
                value: tracker::Setting::Stepper {
                    value: 1,
                    min: 1,
                    max: 512,
                    step: 1,
                },
                options: vec![],
            },
            tracker::Control {
                key: "lights.universe".into(),
                label: "UNIVERSE".into(),
                value: tracker::Setting::Stepper {
                    value: 0,
                    min: 0,
                    max: 15,
                    step: 1,
                },
                options: vec![],
            },
        ],
        presets: (0..240)
            .map(|i| {
                let who = ["Geiss", "Flexi", "Rovastar", "Martin", "Eo.S.", "Zylot"][i % 6];
                let what = [
                    "Reaction Diffusion",
                    "Hyperspace Tunnel",
                    "Liquid Mercury",
                    "Neon Cathedral",
                    "Fractal Bloom",
                ][i % 5];
                format!("{who}/{who} - {what} {}.milk", i / 5 + 1)
            })
            .collect(),
    }
}

/// Something that looks like visuals, for the preview.
fn preview(ctx: &egui::Context) -> egui::TextureHandle {
    let (w, h) = (160, 90);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32 - 0.5, y as f32 / h as f32 - 0.5);
            let r = (fx * fx * 3.2 + fy * fy).sqrt();
            let a = fy.atan2(fx);
            let v = ((r * 38.0 - a * 3.0).sin() * 0.5 + 0.5) * (1.0 - r * 1.3).max(0.0);
            px.push(egui::Color32::from_rgb(
                (v * 60.0) as u8,
                (v * 220.0) as u8,
                (v * 200.0 + r * 90.0) as u8,
            ));
        }
    }
    let image = egui::ColorImage::new([w, h], px);
    ctx.load_texture("preview", image, egui::TextureOptions::LINEAR)
}

impl Demo {
    fn act(&mut self, action: &CueAction) {
        match action {
            CueAction::PresetNext => self.model.preset = "next preset".into(),
            CueAction::PresetRandom => self.model.preset = "random preset".into(),
            CueAction::Preset(name) => self.model.preset.clone_from(name),
            CueAction::Cut(name) => self.model.cut.clone_from(name),
            CueAction::Blackout => self.model.preset = "(blackout)".into(),
            CueAction::NextLook
            | CueAction::Look(_)
            | CueAction::StrobeOn
            | CueAction::StrobeOff
            | CueAction::LightsOff
            | CueAction::LightsOn
            | CueAction::Follow => {}
        }
    }
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let started = *self.started.get_or_insert(now);
        if self.preview.is_none() {
            self.preview = Some(preview(&ctx));
        }

        // the deck reports its position at ~20 Hz, like the real thing
        if self.model.playing {
            let wall = ((now - started) * 20.0).floor() / 20.0;
            let pos = (self.start_ms + wall * 1000.0 * f64::from(self.model.tempo))
                % f64::from(DURATION_MS);
            self.model.position_ms = pos as u32;
            self.model.beat = ((pos - ANCHOR_MS) / BEAT_MS).floor().max(0.0) as u32 + 1;
            self.model.decks[0].beat_in_bar = (self.model.beat - 1) % 4 + 1;
        }

        for action in self.tracker.due(&self.model) {
            self.act(&action);
        }
        let tex = self.preview.as_ref().map(egui::TextureHandle::id);
        for intent in self.tracker.ui(&ctx, &self.model, tex, now) {
            match intent {
                Intent::Focus(player) => {
                    // one synthetic track: the focus moves, the lane stays
                    for d in &mut self.model.decks {
                        d.on_air = d.player == player;
                    }
                }
                Intent::Fire(action) => self.act(&action),
                Intent::Set(..) => {}
                Intent::Thumbs(_) => {}
                Intent::FireLook(_) => {}
            }
        }

        self.frames += 1;
        if let Some(path) = self.shot.clone() {
            if self.frames == 30 {
                let done = self.done.clone();
                ctx.request_screenshot(move |image| {
                    let [w, h] = image.resolution();
                    let bytes: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
                    image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8)
                        .expect("write the screenshot");
                    done.store(true, Ordering::SeqCst);
                });
            }
            if self.done.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let size = if flag("--landscape") {
        [970.0, 432.0]
    } else {
        [432.0, 970.0]
    };
    let at_ms = arg("--at")
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(24.0)
        * 1000.0;
    let mut model = model(at_ms);
    if flag("--no-cuts") {
        model.cuts.clear();
    }
    if flag("--no-lights") {
        model.lights = false;
    }
    let mut tracker = Tracker::new(arg("--store").map(Into::into));
    // load the track, then lay a few cues down on the grid
    tracker.due(&model);
    if tracker.cues().is_empty() {
        tracker.add_cue(57, CueAction::PresetRandom);
        let build = tracker.add_cue(65, CueAction::Cut("strobe".into()));
        tracker.add_cue(73, CueAction::PresetNext);
        let preset = tracker.add_cue(
            81,
            CueAction::Preset("Flexi/Flexi - Hyperspace Tunnel 7.milk".into()),
        );
        tracker.add_cue(97, CueAction::Cut(String::new()));
        tracker.add_cue(129, CueAction::Blackout);
        // the lights lane, laid beside the cuts
        let look = tracker.add_cue(57, CueAction::Look(3));
        tracker.add_cue(65, CueAction::StrobeOn);
        tracker.add_cue(89, CueAction::LightsOff);
        tracker.add_cue(101, CueAction::Follow);
        if flag("--select-lights") {
            tracker.select(look);
        }
        if flag("--select") {
            tracker.select(if flag("--no-cuts") { preset } else { build });
        }
    }
    if flag("--detached") {
        tracker.set_live(false);
    }
    if flag("--drawer") {
        tracker.set_drawer(true);
    }
    let demo = Demo {
        tracker,
        model,
        preview: None,
        start_ms: at_ms,
        started: None,
        shot: arg("--shot"),
        frames: 0,
        done: Arc::new(AtomicBool::new(false)),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_title("DEADSH0W tracker"),
        ..Default::default()
    };
    eframe::run_native("tracker-demo", options, Box::new(|_cc| Ok(Box::new(demo))))
}
