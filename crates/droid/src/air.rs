//! The rule that only the deck on air fires cues, taken out of the android
//! crate's frame loop. The lane can show another deck — to lay cues for what
//! comes next — while the deck on air keeps firing its own; a second tracker
//! follows the air while the lane shows another, and is kept in step so it
//! takes over without a backlog.

use std::path::PathBuf;
use tracker::{Fired, Model, Tracker};

/// Follows the deck on air when the lane shows another.
pub struct Air {
    tracker: Tracker,
    in_lane: bool,
}

impl Air {
    /// `store` is the same cues directory the lane's tracker uses, so both
    /// read the same cues per track.
    pub fn new(store: Option<PathBuf>) -> Self {
        Self {
            tracker: Tracker::new(store),
            in_lane: true,
        }
    }

    /// Whether the deck on air is the one in the lane (the air tracker is not
    /// leading).
    pub fn in_lane(&self) -> bool {
        self.in_lane
    }

    /// The air tracker itself, for the host to lay cues on the deck on air.
    pub fn tracker_mut(&mut self) -> &mut Tracker {
        &mut self.tracker
    }

    /// The cues to fire this frame, each with the transition its cut half
    /// carries. `lane` is the lane's tracker, always advanced; `lane_model` is
    /// what the lane shows; `air_model` is the deck on air (its track differs
    /// from the lane's when the lane shows another).
    pub fn fire(
        &mut self,
        lane: &mut Tracker,
        lane_model: &Model,
        air_model: Option<&Model>,
        now: f64,
    ) -> Vec<Fired> {
        let lane_due = lane.due_at_fired(lane_model, now);
        match air_model {
            Some(air) if air.track != lane_model.track => {
                if self.in_lane {
                    self.tracker.reload();
                    self.in_lane = false;
                }
                let due = self.tracker.due_at_fired(air, now);
                // the microphone's tape leads only while no deck plays
                if lane_model.live && !air.playing {
                    lane_due
                } else {
                    due
                }
            }
            Some(air) => {
                // kept in step, so it takes over without a backlog
                let _ = self.tracker.due_at_fired(air, now);
                self.in_lane = true;
                lane_due
            }
            None => lane_due,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker::CueAction;
    use tracker::Tracker;

    fn model(track: &str, position_ms: u32, playing: bool, live: bool) -> Model {
        Model {
            focus: 1,
            track: track.into(),
            grid: (0..64).map(|i| i * 500).collect(),
            duration_ms: 360_000,
            position_ms,
            beat: position_ms / 500 + 1,
            playing,
            tempo: 1.0,
            bpm: 120.0,
            live,
            ..Default::default()
        }
    }

    fn mic_model(position_ms: u32) -> Model {
        let mut m = model("MIC (live input)", position_ms, true, true);
        m.focus = 7;
        m
    }

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("droid-air-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Drive the air rule from one position to the next on a fixed clock,
    /// firing as the real frame loop would.
    fn step(
        air: &mut Air,
        lane: &mut Tracker,
        lane_model: &mut Model,
        air_model: &mut Model,
        pos: u32,
        now: f64,
        out: &mut Vec<Fired>,
    ) {
        lane_model.position_ms = pos;
        air_model.position_ms = pos;
        out.extend(air.fire(lane, &*lane_model, Some(&*air_model), now));
    }

    #[test]
    fn the_lane_on_another_deck_fires_only_the_air_deck() {
        let mut lane = Tracker::new(None);
        let mut air = Air::new(None);
        // the air deck (T3) has a cue on beat 5; the lane (T1) has another
        let mut air_model = model("T3", 0, true, false);
        air.tracker_mut().due_at(&air_model, 0.0);
        air.tracker_mut().add_cue(5, CueAction::PresetNext).unwrap();
        let mut lane_model = model("T1", 0, true, false);
        lane.due_at(&lane_model, 0.0);
        lane.add_cue(5, CueAction::PresetRandom).unwrap();

        let mut fired = vec![];
        let mut pos = 0u32;
        let mut now = 0.0f64;
        while pos < 2500 {
            pos += 100;
            now += 0.1;
            step(
                &mut air,
                &mut lane,
                &mut lane_model,
                &mut air_model,
                pos,
                now,
                &mut fired,
            );
        }
        assert_eq!(
            fired,
            vec![Fired {
                action: CueAction::PresetNext,
                transition: None
            }],
            "only the deck on air fires"
        );
        assert!(!air.in_lane(), "the air tracker took over");
    }

    #[test]
    fn the_mic_tape_does_not_lead_while_a_deck_plays() {
        let mut lane = Tracker::new(None);
        let mut air = Air::new(None);
        // a deck (T3) plays, with a cue; the lane shows the mic tape, with its own
        let mut air_model = model("T3", 0, true, false);
        air.tracker_mut().due_at(&air_model, 0.0);
        air.tracker_mut().add_cue(5, CueAction::PresetNext).unwrap();
        let mut lane_model = mic_model(0);
        lane.due_at(&lane_model, 0.0);
        lane.add_cue(5, CueAction::Blackout).unwrap();

        let mut fired = vec![];
        let mut pos = 0u32;
        let mut now = 0.0f64;
        while pos < 2500 {
            pos += 100;
            now += 0.1;
            step(
                &mut air,
                &mut lane,
                &mut lane_model,
                &mut air_model,
                pos,
                now,
                &mut fired,
            );
        }
        assert_eq!(
            fired,
            vec![Fired {
                action: CueAction::PresetNext,
                transition: None
            }],
            "the playing deck fires, not the tape"
        );
    }

    #[test]
    fn the_mic_tape_leads_when_no_deck_plays() {
        let mut lane = Tracker::new(None);
        let mut air = Air::new(None);
        // a deck (T3) is on air but not playing; the lane shows the mic tape
        let mut air_model = model("T3", 0, false, false);
        air.tracker_mut().due_at(&air_model, 0.0);
        air.tracker_mut().add_cue(5, CueAction::PresetNext).unwrap();
        let mut lane_model = mic_model(0);
        lane.due_at(&lane_model, 0.0);
        lane.add_cue(5, CueAction::Blackout).unwrap();

        let mut fired = vec![];
        let mut pos = 0u32;
        let mut now = 0.0f64;
        while pos < 2500 {
            pos += 100;
            now += 0.1;
            step(
                &mut air,
                &mut lane,
                &mut lane_model,
                &mut air_model,
                pos,
                now,
                &mut fired,
            );
        }
        assert_eq!(
            fired,
            vec![Fired {
                action: CueAction::Blackout,
                transition: None
            }],
            "the tape leads while no deck plays"
        );
    }

    #[test]
    fn the_handover_fires_once_without_backlog() {
        let dir = scratch();
        let mut lane = Tracker::new(Some(dir.clone()));
        let mut air = Air::new(Some(dir.clone()));
        // the air deck (T3) has cues at beats 5 and 9, laid while it was in the lane
        let mut lane_model = model("T3", 0, true, false);
        lane.due_at(&lane_model, 0.0);
        lane.add_cue(5, CueAction::PresetNext).unwrap();
        lane.add_cue(9, CueAction::Blackout).unwrap();
        let mut air_model = model("T3", 0, true, false);

        let mut fired = vec![];
        let mut pos = 0u32;
        let mut now = 0.0f64;

        // phase A: the lane is the air deck; its beat-5 cue fires
        while pos < 2500 {
            pos += 100;
            now += 0.1;
            step(
                &mut air,
                &mut lane,
                &mut lane_model,
                &mut air_model,
                pos,
                now,
                &mut fired,
            );
        }
        assert_eq!(
            fired,
            vec![Fired {
                action: CueAction::PresetNext,
                transition: None
            }],
            "phase A: the lane's beat-5 cue fires"
        );
        assert!(air.in_lane());

        // phase B: the lane shows another deck; the air tracker fires beat 9
        lane_model = model("T1", pos, true, false);
        while pos < 4500 {
            pos += 100;
            now += 0.1;
            step(
                &mut air,
                &mut lane,
                &mut lane_model,
                &mut air_model,
                pos,
                now,
                &mut fired,
            );
        }
        assert_eq!(
            fired,
            vec![
                Fired {
                    action: CueAction::PresetNext,
                    transition: None
                },
                Fired {
                    action: CueAction::Blackout,
                    transition: None
                },
            ],
            "phase B: the air tracker fires beat 9"
        );
        assert!(!air.in_lane());

        // phase C: the lane returns to the air deck; nothing fires again
        lane_model = model("T3", pos, true, false);
        while pos < 6000 {
            pos += 100;
            now += 0.1;
            step(
                &mut air,
                &mut lane,
                &mut lane_model,
                &mut air_model,
                pos,
                now,
                &mut fired,
            );
        }
        assert_eq!(
            fired,
            vec![
                Fired {
                    action: CueAction::PresetNext,
                    transition: None
                },
                Fired {
                    action: CueAction::Blackout,
                    transition: None
                },
            ],
            "no double fire and no backlog across the handover"
        );
        assert!(air.in_lane());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
