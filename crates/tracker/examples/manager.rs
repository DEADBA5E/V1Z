//! The manager on a desk, with a stand-in library: a few hundred pieces with
//! the real thumbnails (android/scenes/thumbs and android/cuts/thumbs) cycled
//! across them, so the grid is judged the way the real one is.
//!
//!   cargo run --example manager                      portrait, phone-sized
//!   cargo run --example manager -- --landscape
//!   cargo run --example manager -- --shot out.png    draw, write a PNG, exit

use eframe::egui;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tracker::manager::{self, Library, Look, OnAir, Piece, PieceState, SceneRef};
use tracker::{Control, Setting};

/// A picture's raw rgba, keyed by `kind/name`.
type Thumbs = HashMap<String, (usize, usize, Vec<u8>)>;

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn arg(name: &str) -> Option<String> {
    let mut args = std::env::args();
    args.find(|a| a == name).and_then(|_| args.next())
}

fn repo() -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR")); // crates/tracker
    p.pop();
    p.pop();
    p
}

/// Load every jpeg in a thumbs dir, keyed by its file stem.
fn load_thumbs(dir: &std::path::Path) -> Thumbs {
    let mut out = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("jpg") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_owned();
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        let img = img.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        out.insert(stem, (size[0], size[1], img.into_raw()));
    }
    out
}

/// The stand-in library: every native scene, a few hundred presets, and the
/// cuts, each with a real picture where there is one.
fn library() -> (Library, Thumbs) {
    let scenes = load_thumbs(&repo().join("android/scenes/thumbs"));
    let cuts = load_thumbs(&repo().join("android/cuts/thumbs"));
    let mut thumbs: Thumbs = HashMap::new();
    let mut pieces = Vec::new();

    // the native scenes: the WGSL drop-ins and the two kernel scenes
    let wgsl: Vec<String> = std::fs::read_dir(repo().join("android/scenes"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("wgsl"))
                .filter_map(|e| {
                    e.path()
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(str::to_owned)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut natives: Vec<String> = wgsl
        .iter()
        .map(|n| format!("native/{n}"))
        .chain(["native/bz", "native/sandplate"].map(str::to_owned))
        .collect();
    natives.sort();
    for name in natives {
        let stem = name.strip_prefix("native/").unwrap_or(&name).to_owned();
        let thumb = scenes.contains_key(&stem);
        if let Some(t) = scenes.get(&stem) {
            thumbs.insert(format!("scene/{name}"), t.clone());
        }
        pieces.push(Piece {
            kind: "scene".into(),
            name,
            rev: String::new(),
            folder: "native".into(),
            state: PieceState::New,
            tags: vec![],
            checked: None,
            thumb,
            source: true,
        });
    }

    // a few hundred presets across the classic folders
    let folders = ["Geiss", "Flexi", "Rovastar", "Martin", "Eo.S.", "Zylot"];
    let words = [
        "Reaction Diffusion",
        "Hyperspace Tunnel",
        "Liquid Mercury",
        "Neon Cathedral",
        "Fractal Bloom",
        "Plasma Loom",
        "Aurora Field",
        "Glass Maze",
    ];
    let scene_stems: Vec<String> = scenes.keys().cloned().collect();
    for i in 0..270 {
        let folder = folders[i % folders.len()];
        let word = words[(i / folders.len()) % words.len()];
        let name = format!("{folder}/{folder} - {word} {}.milk", i / folders.len() + 1);
        let stem = &scene_stems[i % scene_stems.len()];
        if let Some(t) = scenes.get(stem) {
            thumbs.insert(format!("preset/{name}"), t.clone());
        }
        let state = match i % 13 {
            3 => PieceState::Keep,
            7 => PieceState::Hide,
            _ => PieceState::New,
        };
        pieces.push(Piece {
            kind: "preset".into(),
            name,
            rev: "0123456789ab".into(),
            folder: folder.into(),
            state,
            tags: if i % 13 == 3 {
                vec!["show".into()]
            } else {
                vec![]
            },
            checked: None,
            thumb: true,
            source: true,
        });
    }

    // the cuts: the dead-* ones with their pictures, and the other families
    let cut_stems: Vec<String> = cuts.keys().cloned().collect();
    for stem in &cut_stems {
        let name = format!("dead-{stem}");
        if let Some(t) = cuts.get(stem) {
            thumbs.insert(format!("cut/{name}"), t.clone());
        }
        pieces.push(Piece {
            kind: "cut".into(),
            name,
            rev: "fedcba987654".into(),
            folder: "dead".into(),
            state: PieceState::New,
            tags: vec![],
            checked: Some(true),
            thumb: true,
            source: true,
        });
    }
    for i in 0..30 {
        let family = ["gasket", "plates", "polychora"][i % 3];
        let name = format!("{family}-{}", i / 3 + 1);
        let stem = &cut_stems[i % cut_stems.len()];
        if let Some(t) = cuts.get(stem) {
            thumbs.insert(format!("cut/{name}"), t.clone());
        }
        pieces.push(Piece {
            kind: "cut".into(),
            name,
            rev: "abc123def456".into(),
            folder: family.into(),
            state: PieceState::New,
            tags: vec![],
            checked: None,
            thumb: true,
            source: true,
        });
    }

    let looks = vec![Look {
        name: "opener".into(),
        scene: SceneRef {
            kind: "scene".into(),
            name: "native/bz".into(),
        },
        cut: "dead-bz".into(),
        text: "SAYLESS".into(),
        settings: [("art".into(), serde_json::json!(true))].into(),
        updated: "2026-12-29T09:00:00Z".into(),
    }];
    (Library { pieces, looks }, thumbs)
}

fn on_air() -> OnAir {
    OnAir {
        scene: "native/bz".into(),
        cut: "dead-bz".into(),
        text: "SAYLESS".into(),
        controls: vec![
            Control {
                key: "art".into(),
                label: "ART".into(),
                value: Setting::On(true),
                options: vec![],
            },
            Control {
                key: "viz.opacity".into(),
                label: "V1Z".into(),
                value: Setting::Level(0.8),
                options: vec![],
            },
            Control {
                key: "cut".into(),
                label: "CUT".into(),
                value: Setting::Pick("dead-bz".into()),
                options: vec![],
            },
        ],
    }
}

struct Demo {
    manager: manager::Manager,
    library: Library,
    on_air: OnAir,
    thumbs: Thumbs,
    pushed: bool,
    shot: Option<String>,
    frames: u32,
    done: Arc<AtomicBool>,
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.pushed {
            self.pushed = true;
            let thumbs = std::mem::take(&mut self.thumbs);
            for (key, (w, h, rgba)) in thumbs {
                let Some((kind, name)) = key.split_once('/') else {
                    continue;
                };
                self.manager.push_thumb(kind, name, [w, h], rgba);
            }
        }
        let intents = self.manager.ui(&ctx, &self.library, Some(&self.on_air));
        for intent in intents {
            match intent {
                manager::Intent::Fire { .. } | manager::Intent::FireLook(_) => {}
                manager::Intent::Patch { kind, name, patch } => {
                    if let Some(p) = self
                        .library
                        .pieces
                        .iter_mut()
                        .find(|p| p.kind == kind && p.name == name)
                    {
                        if let Some(s) = patch.state {
                            p.state = s;
                        }
                        if let Some(tags) = patch.tags {
                            p.tags = tags;
                        }
                        if let Some(checked) = patch.checked {
                            p.checked = Some(checked);
                        }
                    }
                }
                manager::Intent::SaveLook(look) => {
                    if let Some(at) = self.library.looks.iter().position(|l| l.name == look.name) {
                        self.library.looks[at] = look;
                    } else {
                        self.library.looks.push(look);
                    }
                }
                manager::Intent::DeleteLook(name) => {
                    self.library.looks.retain(|l| l.name != name);
                }
                manager::Intent::Thumb { .. }
                | manager::Intent::AddPack(_)
                | manager::Intent::RefreshPack(_)
                | manager::Intent::RemovePack(_)
                | manager::Intent::SavePack(_)
                | manager::Intent::DownloadPack(_)
                | manager::Intent::OpenPng
                | manager::Intent::MakePack { .. } => {}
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
        [970.0, 560.0]
    } else {
        [432.0, 900.0]
    };
    let (library, thumbs) = library();
    let demo = Demo {
        manager: manager::Manager::new(),
        library,
        on_air: on_air(),
        thumbs,
        pushed: false,
        shot: arg("--shot"),
        frames: 0,
        done: Arc::new(AtomicBool::new(false)),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_title("DEADSH0W manager"),
        ..Default::default()
    };
    eframe::run_native("manager-demo", options, Box::new(|_cc| Ok(Box::new(demo))))
}
