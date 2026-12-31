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

/// Where the USB DMX adapter stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapter {
    /// None seen, or none answered for yet.
    None,
    /// The user refused it.
    Blocked,
    Connected,
    /// It was sending and came away.
    Unplugged,
}

/// What the LIGHTS switch is called, so a dark fixture is explained where
/// the switch is: a prompt waiting at the phone comes first, then the USB
/// output switched off (the adapter may be plugged in and allowed, and still
/// nothing is sent), then the adapter's own state. With no adapter, Art-Net
/// is named when it is what carries the lights.
pub fn label(adapter: Adapter, usb: bool, asking: bool, artnet: bool) -> &'static str {
    match adapter {
        _ if asking => "LIGHTS: ANSWER THE PHONE'S PROMPT",
        Adapter::Blocked => "LIGHTS: NOT ALLOWED",
        _ if !usb && artnet => "LIGHTS: ART-NET, USB OFF",
        _ if !usb => "LIGHTS: USB OFF",
        Adapter::Unplugged => "LIGHTS: UNPLUGGED",
        Adapter::Connected => "LIGHTS: CONNECTED",
        Adapter::None if artnet => "LIGHTS: ART-NET",
        Adapter::None => "LIGHTS",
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
    fn the_label_says_why_the_fixture_is_dark() {
        use Adapter::*;
        assert_eq!(label(Connected, true, false, false), "LIGHTS: CONNECTED");
        assert_eq!(label(Connected, true, false, true), "LIGHTS: CONNECTED");
        // the switch that was off on 2026-12-30: plugged in, allowed, silent
        assert_eq!(label(None, false, false, false), "LIGHTS: USB OFF");
        assert_eq!(label(Unplugged, false, false, false), "LIGHTS: USB OFF");
        assert_eq!(label(None, false, false, true), "LIGHTS: ART-NET, USB OFF");
        // a reinstall drops Android's grant: the prompt waits at the phone
        assert_eq!(label(None, true, true, true), "LIGHTS: ANSWER THE PHONE'S PROMPT");
        assert_eq!(label(None, false, true, false), "LIGHTS: ANSWER THE PHONE'S PROMPT");
        assert_eq!(label(Blocked, false, false, false), "LIGHTS: NOT ALLOWED");
        assert_eq!(label(Unplugged, true, false, false), "LIGHTS: UNPLUGGED");
        assert_eq!(label(None, true, false, true), "LIGHTS: ART-NET");
        assert_eq!(label(None, true, false, false), "LIGHTS");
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
