//! What a tracker on another screen is sent: the same model the droid's own
//! tracker draws, split by how often each part changes.

use crate::Model;
use serde::{Deserialize, Serialize};

/// Many times a second: the model without its heavy parts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    pub model: Model,
    /// The host tracker's [`crate::Tracker::stamp`].
    pub stamp: u64,
    /// How long the heavy parts are now: columns, detail, grid, presets, cuts.
    pub shape: [usize; 5],
}

/// Once per track (and again when its detailed waveform arrives).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heavy {
    pub track: String,
    pub columns: Vec<[u8; 3]>,
    pub detail: Vec<[u8; 3]>,
    pub grid: Vec<u32>,
    pub presets: Vec<String>,
    pub cuts: Vec<String>,
    /// The live input's tape: how many of `detail`'s columns are heard so far,
    /// and the tape's grid version. Both 0 for a track read from a deck.
    pub tape: u32,
    pub tape_grid: u64,
}

impl Live {
    /// `model` without its heavy parts.
    pub fn of(model: &Model, stamp: u64) -> Self {
        Self {
            shape: [
                model.columns.len(),
                model.detail.len(),
                model.grid.len(),
                model.presets.len(),
                model.cuts.len(),
            ],
            stamp,
            model: Model {
                decks: model.decks.clone(),
                focus: model.focus,
                track: model.track.clone(),
                duration_ms: model.duration_ms,
                hot: model.hot.clone(),
                position_ms: model.position_ms,
                beat: model.beat,
                playing: model.playing,
                tempo: model.tempo,
                bpm: model.bpm,
                live: model.live,
                tape: model.tape,
                tape_grid: model.tape_grid,
                preset: model.preset.clone(),
                cut: model.cut.clone(),
                controls: model.controls.clone(),
                status: model.status.clone(),
                lights: model.lights,
                battery: model.battery,
                ..Model::default()
            },
        }
    }

    /// Whether `heavy` is the heavy half of this.
    pub fn fits(&self, heavy: &Heavy) -> bool {
        heavy.track == self.model.track
            && heavy.tape_grid == self.model.tape_grid
            && self.shape
                == [
                    heavy.columns.len(),
                    heavy.detail.len(),
                    heavy.grid.len(),
                    heavy.presets.len(),
                    heavy.cuts.len(),
                ]
    }
}

impl Heavy {
    pub fn of(model: &Model) -> Self {
        Self {
            track: model.track.clone(),
            columns: model.columns.clone(),
            detail: model.detail.clone(),
            grid: model.grid.clone(),
            presets: model.presets.clone(),
            cuts: model.cuts.clone(),
            tape: model.tape,
            tape_grid: model.tape_grid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Battery;

    #[test]
    fn live_and_heavy_make_the_model_again() {
        let model = Model {
            track: "t".into(),
            columns: vec![[1, 2, 3]; 4],
            grid: vec![0, 500],
            presets: vec!["a".into()],
            position_ms: 9,
            lights: true,
            ..Model::default()
        };
        let live = Live::of(&model, 7);
        let heavy = Heavy::of(&model);
        assert!(live.model.columns.is_empty());
        assert!(live.model.lights);
        assert!(live.fits(&heavy));
        let text = serde_json::to_string(&live).unwrap();
        let back: Live = serde_json::from_str(&text).unwrap();
        assert_eq!(back, live);
        assert!(!live.fits(&Heavy::default()));
    }

    #[test]
    fn live_carries_the_battery_and_an_old_host_has_none() {
        let model = Model {
            battery: Some(Battery {
                percent: 72,
                charging: false,
            }),
            ..Model::default()
        };
        let live = Live::of(&model, 0);
        let text = serde_json::to_string(&live).unwrap();
        let back: Live = serde_json::from_str(&text).unwrap();
        assert_eq!(back.model.battery, model.battery);
        // a host from before the battery line sends no such field
        let old: Live = serde_json::from_str(r#"{"model":{"track":"t"},"stamp":1}"#).unwrap();
        assert_eq!(old.model.battery, None);
        assert_eq!(old.model.track, "t");
    }

    #[test]
    fn live_carries_the_tape_and_heavy_its_base() {
        let model = Model {
            track: "MIC (live input)".into(),
            live: true,
            tape: 400,
            tape_grid: 3,
            detail: vec![[0; 3]; 400],
            grid: vec![0, 500],
            ..Model::default()
        };
        let live = Live::of(&model, 0);
        assert!(live.model.live);
        assert_eq!(live.model.tape, 400);
        assert_eq!(live.model.tape_grid, 3);
        // the tape's waveform filling in never changes its shape: heavy is not re-sent
        let heavy = Heavy::of(&model);
        assert_eq!(heavy.tape, 400);
        assert_eq!(heavy.tape_grid, 3);
        assert!(live.fits(&heavy));
        // a new tape or a re-laid grid is a new heavy, even at the same shape
        let mut moved = heavy.clone();
        moved.tape_grid = 4;
        assert!(!live.fits(&moved));
        let text = serde_json::to_string(&live).unwrap();
        let back: Live = serde_json::from_str(&text).unwrap();
        assert_eq!(back.model.tape, 400);
        assert_eq!(back.model.tape_grid, 3);
        assert!(back.model.live);
    }
}
