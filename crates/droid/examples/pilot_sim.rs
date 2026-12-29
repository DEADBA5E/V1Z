//! One hour of the pilot, simulated: which scene folders it chose and how
//! often, from a taste that likes two folders and dislikes one. Run it with
//! `cargo run --example pilot_sim --offline` from `crates/droid`.

use droid::pilot::{Clock, Context, Pilot};
use std::collections::BTreeMap;

fn main() {
    // A small stand-in for the MilkDrop library: five folders of 40 presets
    // each, plus two native scenes in their `native` folder.
    let folders = ["Dancer", "Geiss", "Strobe", "Fractal"];
    let mut scenes: Vec<String> = folders
        .iter()
        .flat_map(|f| (0..40).map(move |i| format!("{f}/s{i}")))
        .collect();
    scenes.extend(["native/sandplate".into(), "native/bz".into()]);
    let cuts: Vec<String> = (0..8).map(|i| format!("cut{i}")).collect();

    let track = "one set, no end";
    let mut pilot = Pilot::new(&scenes, &cuts, droid::pilot::seed(1, track));

    // csquared's taste, learned before the hour begins: Dancer and Geiss are
    // loved, Strobe is disliked, Fractal and native are still unknown.
    for f in ["Dancer", "Geiss"] {
        for i in 0..8 {
            pilot.picked_scene(&format!("{f}/s{i}"), Context::Steady);
        }
    }
    for i in 0..8 {
        pilot.skipped_scene(&format!("Strobe/s{i}"), Context::Steady);
    }

    // One hour at 120 bpm: 1800 bars of four beats. The clock's context is
    // steady, so the pilot changes scene every 16..64 bars on phrase edges.
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for beat in 1..=1800 * 4 {
        let clock = Clock {
            track: track.into(),
            beat,
            playing: true,
            context: Context::Steady,
            scene: String::new(),
            cut: String::new(),
        };
        for action in pilot.step(&clock, 1) {
            if let Some(scene) = action.scene {
                let folder = droid::pilot::folder_of(&scene).to_owned();
                *counts.entry(folder).or_default() += 1;
            }
        }
    }

    for (folder, n) in counts {
        println!("{folder} {n}");
    }
}
