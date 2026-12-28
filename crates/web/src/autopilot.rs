use autopilot::{Autopilot, Bands, Cues, Cuts, Feed, Moment, Rotation};
use wasm_bindgen::prelude::*;
use web_time::Instant;

#[wasm_bindgen]
pub struct Rules {
    autopilot: Autopilot,
    bands: Option<Bands>,
    cues: Cues,
    cuts: Cuts,
    feed: Feed,
    moment: Option<Moment>,
    rotation: Rotation,
}

#[wasm_bindgen]
impl Rules {
    #[wasm_bindgen(constructor)]
    pub fn new(cuts: Vec<String>, switch_seconds: f32, seed: u32) -> Self {
        Self {
            autopilot: Autopilot::default(),
            bands: None,
            cues: Cues::default(),
            cuts: Cuts::new(cuts, seed.into()),
            feed: Feed::default(),
            moment: None,
            rotation: Rotation::new(switch_seconds, Instant::now()),
        }
    }

    pub fn set_autopilot(&mut self, on: bool, dials: &str) -> Result<String, JsError> {
        let mut dials = serde_json::from_str(dials)?;
        if let Some(auto) = self.autopilot.set(on, &mut dials) {
            dials.auto_switch = auto;
        }
        Ok(serde_json::to_string(&dials)?)
    }

    pub fn mix(&mut self, dials: &str) -> Result<String, JsError> {
        let mut dials = serde_json::from_str(dials)?;
        self.autopilot.mix(&mut dials, self.moment);
        Ok(serde_json::to_string(&dials)?)
    }

    pub fn hear(&mut self, event: &str, data: &str) -> Result<Option<String>, JsError> {
        let before = self.lead_waveform();
        self.feed.apply(event, data).map_err(crate::err)?;
        if self.lead_waveform() != before {
            self.bands = None;
        }
        let cue = self.cues.observe(&self.feed, self.bands.as_ref(), Instant::now());
        Ok(cue.map(|cue| {
            self.moment = cue.moment;
            cue.label()
        }))
    }

    pub fn lead_waveform(&self) -> String {
        self.feed.lead().and_then(|d| d.track.as_ref()).map(|t| t.waveform.clone()).unwrap_or_default()
    }

    pub fn set_waveform(&mut self, hash: &str, columns: &[u8]) {
        if hash == self.lead_waveform() {
            self.bands = Bands::new(columns);
        }
    }

    pub fn unlink(&mut self) {
        (self.bands, self.cues, self.feed) = (None, Cues::default(), Feed::default());
    }

    pub fn deal_cut(&mut self, showing: &str) -> Option<String> {
        self.cuts.deal(showing)
    }

    pub fn pick_cut(&mut self, name: &str) -> bool {
        self.cuts.pick(name)
    }

    pub fn retire_cut(&mut self, name: &str) {
        self.cuts.retire(name);
    }

    pub fn set_auto_switch(&mut self, on: bool) {
        self.rotation.auto = on;
    }

    pub fn switched(&mut self) {
        self.rotation.switched(Instant::now());
    }

    pub fn joined(&mut self, track: &str) {
        self.rotation.joined(track);
    }

    pub fn on_track(&self) -> bool {
        self.rotation.on_track()
    }

    pub fn switch_due(&mut self, track: Option<String>) -> bool {
        self.rotation.due(Instant::now(), track.as_deref())
    }
}
