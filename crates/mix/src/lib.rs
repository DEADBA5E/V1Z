//! The MIX drawer's pure logic: the blackout/level arithmetic and the audio
//! source choice. No android, no egui, no I/O — just the decisions, so the
//! droid and its host tests share them.

/// The V1Z level as the renderer shows it: a blackout dims MilkDrop and art
/// to nothing (never the cut) and never writes the slider's level.
pub fn effective_viz(blackout: bool, level: f32) -> f32 {
    if blackout {
        0.0
    } else {
        level
    }
}

/// The audio source the operator picked in the drawer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Prefer the microphone when it is listening, else the lead deck, else
    /// the test pulse: the behaviour the droid shipped with.
    Auto,
    /// The microphone, `crate::mic`.
    Microphone,
    /// The lead deck's track, played back from its waveform by V1Z's synth.
    Deck,
    /// MilkDrop's own test pulse, whatever decks are playing.
    TestPulse,
}

impl Source {
    /// The option id, as the drawer shows and stores it.
    pub fn id(self) -> &'static str {
        match self {
            Source::Auto => "auto",
            Source::Microphone => "microphone",
            Source::Deck => "deck",
            Source::TestPulse => "test pulse",
        }
    }

    /// Parse an option id back; `None` for anything else.
    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "auto" => Some(Source::Auto),
            "microphone" => Some(Source::Microphone),
            "deck" => Some(Source::Deck),
            "test pulse" => Some(Source::TestPulse),
            _ => None,
        }
    }

    /// The drawer's options, in order: the first is the default.
    pub const OPTIONS: [&'static str; 4] = ["auto", "microphone", "deck", "test pulse"];
}

/// What MilkDrop hears, once the pick meets what is live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    Microphone,
    Deck,
    TestPulse,
}

impl Heard {
    /// Whether the sound itself may be sent to other devices: never a room's.
    pub fn may_leave(self) -> bool {
        self != Heard::Microphone
    }

    /// The label published as `State::audio`.
    pub fn label(self) -> &'static str {
        match self {
            Heard::Microphone => "microphone",
            Heard::Deck => "Link",
            Heard::TestPulse => "test pulse",
        }
    }
}

/// Resolve the pick against what is live. Auto prefers the microphone, then
/// the lead deck, then the test pulse; a forced pick falls back to the test
/// pulse when its source is not live.
pub fn resolve(source: Source, mic: bool, deck: bool) -> Heard {
    match source {
        Source::Auto => {
            if mic {
                Heard::Microphone
            } else if deck {
                Heard::Deck
            } else {
                Heard::TestPulse
            }
        }
        Source::Microphone => {
            if mic {
                Heard::Microphone
            } else {
                Heard::TestPulse
            }
        }
        Source::Deck => {
            if deck {
                Heard::Deck
            } else {
                Heard::TestPulse
            }
        }
        Source::TestPulse => Heard::TestPulse,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rooms_sound_stays_on_the_device() {
        assert!(!Heard::Microphone.may_leave());
        assert!(Heard::Deck.may_leave() && Heard::TestPulse.may_leave());
    }

    #[test]
    fn blackout_dims_and_never_writes_the_level() {
        assert_eq!(effective_viz(true, 0.7), 0.0);
        assert_eq!(effective_viz(true, 0.0), 0.0);
        assert_eq!(effective_viz(false, 0.7), 0.7);
        assert_eq!(effective_viz(false, 0.0), 0.0);
    }

    #[test]
    fn source_ids_round_trip() {
        for id in Source::OPTIONS {
            assert_eq!(Source::parse(id).map(Source::id), Some(id));
        }
        assert_eq!(Source::parse(""), None);
        assert_eq!(Source::parse("line-in"), None);
    }

    #[test]
    fn auto_prefers_mic_then_deck_then_pulse() {
        assert_eq!(resolve(Source::Auto, true, true), Heard::Microphone);
        assert_eq!(resolve(Source::Auto, true, false), Heard::Microphone);
        assert_eq!(resolve(Source::Auto, false, true), Heard::Deck);
        assert_eq!(resolve(Source::Auto, false, false), Heard::TestPulse);
    }

    #[test]
    fn a_forced_pick_skips_the_others_and_falls_back_to_pulse() {
        assert_eq!(resolve(Source::Microphone, true, true), Heard::Microphone);
        assert_eq!(resolve(Source::Microphone, false, true), Heard::TestPulse);
        assert_eq!(resolve(Source::Deck, true, true), Heard::Deck);
        assert_eq!(resolve(Source::Deck, true, false), Heard::TestPulse);
        assert_eq!(resolve(Source::TestPulse, true, true), Heard::TestPulse);
    }

    #[test]
    fn heard_labels_match_the_show() {
        assert_eq!(Heard::Microphone.label(), "microphone");
        assert_eq!(Heard::Deck.label(), "Link");
        assert_eq!(Heard::TestPulse.label(), "test pulse");
    }
}
