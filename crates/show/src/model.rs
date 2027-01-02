//! What the tracker draws: the deck in the lane and the deck on air, built
//! each frame from the decks `prodjlink` reads. The logic lives in
//! `droid::model` (host-testable); here is the glue to the show's `hud` state
//! and the microphone's tape.

use droid::model::Builder as Core;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracker::Model;

const CONTROLS_EVERY: Duration = Duration::from_millis(100);

type Shown = (String, String, bool, usize);

pub struct Builder(Core, Option<(Instant, Shown)>);

impl Builder {
    pub fn new(presets: Vec<String>, cuts: Vec<String>) -> Self {
        Builder(Core::new(presets, cuts), None)
    }

    /// A cut's or scene's picture has arrived: keep it for the tracker to
    /// show.
    pub fn thumb(&mut self, name: String, size: [usize; 2], rgba: Vec<u8>) {
        self.0.thumb(name, size, rgba);
    }

    /// The deck on air, when there is one with a track: the cues that fire are its.
    pub fn on_air(&self) -> Option<&Model> {
        self.0.on_air()
    }

    /// The cuts the model holds, for the controls' `cut` choices.
    pub fn cuts(&self) -> Vec<String> {
        self.0.cuts()
    }

    /// Replace the preset list (after a sync downloads a scene).
    pub fn set_presets(&mut self, presets: Vec<String>) {
        self.0.set_presets(presets);
    }

    /// Replace the cut list (after a sync downloads a cut).
    pub fn set_cuts(&mut self, cuts: Vec<String>) {
        self.0.set_cuts(cuts);
    }

    pub fn focus(&mut self, player: u32) {
        self.0.focus(player);
    }

    /// The player the show runs on (see `droid::model::Builder::shown`).
    pub fn shown(&self) -> u8 {
        self.0.shown()
    }

    /// The drawer's controls name every cut, too much to list each frame.
    fn stale(&mut self, state: &hud::State, blackout: bool, skipped: usize) -> bool {
        let now = Instant::now();
        if let Some((at, (preset, cut, was_black, were_skipped))) = &self.1
            && now - *at < CONTROLS_EVERY
            && *preset == state.preset
            && *cut == state.cut
            && *was_black == blackout
            && *were_skipped == skipped
        {
            return false;
        }
        let shown = (state.preset.clone(), state.cut.clone(), blackout, skipped);
        self.1 = Some((now, shown));
        true
    }

    pub fn build(
        &mut self,
        state: &hud::State,
        decks: Option<&Arc<prodjlink::Link>>,
        blackout: bool,
        skipped: usize,
    ) -> Arc<Model> {
        let snap = decks.map(|d| d.snapshot()).unwrap_or_default();
        let controls = self.stale(state, blackout, skipped).then(|| {
            crate::controls::list(state, &self.0.cuts(), blackout, skipped)
        });
        let lights = crate::lights::lane_on(state);
        let now = crate::mic::now_ms();
        self.0.set_battery(crate::battery::read());
        crate::mic::with_tape(|t| {
            self.0.build(
                &snap,
                droid::model::Mic {
                    live: t.live(now),
                    status: t.status,
                    source: crate::mic::source(),
                    columns: t.columns.as_slice(),
                },
                &state.preset,
                &state.cut,
                controls,
                lights,
            )
        })
    }
}
