//! What the lights move to: the lead deck, else the microphone's tape. The
//! android crate reads the lead from V1Z's hub and the tape from `mic`, and
//! hands the choice back to V1Z's `dmx` rig; the choice itself is pure.

/// What the rig moves to: a beat phase, a tempo, a low band and whether it is
/// playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Music {
    pub beats: f64,
    pub bpm: f32,
    pub low: f32,
    pub playing: bool,
}

/// The lead deck wins; with no lead, the microphone's tape; with neither,
/// nothing moves.
pub fn music(lead: Option<Music>, mic: Option<Music>) -> Option<Music> {
    lead.or(mic)
}

/// The tape's beat phase for the lights: fractional beats from its anchor,
/// the same count `mic::beats` gives.
pub fn mic_music(beats: f64, bpm: f32, low: f32) -> Music {
    Music {
        beats,
        bpm,
        low,
        playing: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead() -> Music {
        Music {
            beats: 12.5,
            bpm: 125.0,
            low: 0.3,
            playing: true,
        }
    }

    fn mic() -> Music {
        Music {
            beats: 3.0,
            bpm: 120.0,
            low: 0.6,
            playing: true,
        }
    }

    #[test]
    fn the_lead_deck_wins() {
        assert_eq!(music(Some(lead()), Some(mic())), Some(lead()));
    }

    #[test]
    fn the_microphone_tape_fills_in() {
        assert_eq!(music(None, Some(mic())), Some(mic()));
        // the tape always counts as playing: it drives the lights
        assert!(music(None, Some(mic())).unwrap().playing);
    }

    #[test]
    fn nothing_moves_with_neither() {
        assert_eq!(music(None, None), None);
    }

    #[test]
    fn the_tape_phase_is_fractional_beats() {
        assert_eq!(mic_music(0.0, 120.0, 0.5).beats, 0.0);
        assert_eq!(mic_music(1.5, 120.0, 0.5).beats, 1.5);
        assert!(mic_music(1.5, 120.0, 0.5).playing);
    }
}
