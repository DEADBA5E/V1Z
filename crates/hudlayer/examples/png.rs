//! Render the HUD headless to PNGs, for the report: proves the layer draws
//! what the phone would compose, without a phone.
//!
//! Run from the hudlayer crate: `cargo run --offline --example png -- <dir>`.

use hudlayer::{Mode, Spec, Track};
use std::path::Path;

fn track(artist: &str, title: &str) -> Track {
    Track {
        artist: artist.into(),
        title: title.into(),
    }
}

fn write(dir: &Path, name: &str, spec: &Spec) {
    let pixels = hudlayer::render(spec, 1920, 1080);
    let img = image::RgbaImage::from_raw(1920, 1080, pixels).expect("buffer");
    let path = dir.join(format!("{name}.png"));
    img.save(&path).expect("save png");
    println!("{}", path.display());
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    std::fs::create_dir_all(&dir).expect("mkdir");

    let now = track("Floating Points", "Silhouettes (I, II & III)");
    let ids = vec![
        track("Floating Points", "Silhouettes (I, II & III)"),
        track("Moodymann", "Taken Away"),
    ];

    write(
        &dir,
        "hud-full-ids",
        &Spec {
            mode: Mode::Full,
            opacity: 1.0,
            show_ids: true,
            show_title: true,
            now: now.clone(),
            playing: ids.clone(),
            meters: [0.9, 0.6, 0.4],
        },
    );
    write(
        &dir,
        "hud-compact-ids",
        &Spec {
            mode: Mode::Compact,
            opacity: 1.0,
            show_ids: true,
            show_title: true,
            now: now.clone(),
            playing: ids.clone(),
            meters: [0.5, 0.9, 0.7],
        },
    );
    write(
        &dir,
        "hud-full",
        &Spec {
            mode: Mode::Full,
            opacity: 1.0,
            show_ids: false,
            show_title: true,
            now: now.clone(),
            playing: ids.clone(),
            meters: [0.2, 0.3, 0.8],
        },
    );
    write(
        &dir,
        "hud-hidden-ids",
        &Spec {
            mode: Mode::Hidden,
            opacity: 1.0,
            show_ids: true,
            show_title: true,
            now,
            playing: ids,
            meters: [0.0; 3],
        },
    );
    write(
        &dir,
        "hud-half-opacity",
        &Spec {
            mode: Mode::Full,
            opacity: 0.5,
            show_ids: true,
            show_title: true,
            now: track("Floating Points", "Silhouettes (I, II & III)"),
            playing: vec![track("Floating Points", "Silhouettes (I, II & III)")],
            meters: [0.9, 0.6, 0.4],
        },
    );
}
