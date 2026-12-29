//! The cut transition's length, and the drawer's transition settings (the
//! kind from `tracker::Transition` and the length here), kept in a file like
//! `words.rs` keeps the cut text. The page reads them at `/api/cut-transition`.

use tracker::Transition;

/// The default kind: a crossfade, the gentlest.
pub const DEFAULT: Transition = Transition::Fade;
/// The default length: one bar.
pub const DEFAULT_LENGTH: Length = Length::Bar;

/// How long a transition runs, in musical time from the beat clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Length {
    /// One beat.
    Beat,
    /// One bar (four beats).
    Bar,
    /// Four bars (sixteen beats).
    Bars4,
}

impl Length {
    /// The choices, as the drawer and the page name them.
    pub const OPTIONS: [&'static str; 3] = ["1 beat", "1 bar", "4 bars"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Beat => "1 beat",
            Self::Bar => "1 bar",
            Self::Bars4 => "4 bars",
        }
    }

    /// The length in beats.
    pub fn beats(self) -> f64 {
        match self {
            Self::Beat => 1.0,
            Self::Bar => 4.0,
            Self::Bars4 => 16.0,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "1 beat" | "beat" => Some(Self::Beat),
            "1 bar" | "bar" => Some(Self::Bar),
            "4 bars" | "bars4" | "4" => Some(Self::Bars4),
            _ => None,
        }
    }
}

/// The drawer's transition: a kind and a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub kind: Transition,
    pub length: Length,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            kind: DEFAULT,
            length: DEFAULT_LENGTH,
        }
    }
}

impl Settings {
    /// The file's two lines: the kind, then the length.
    pub fn parse(kept: &str) -> Self {
        let mut lines = kept.lines().map(str::trim).filter(|l| !l.is_empty());
        let kind = lines.next().and_then(Transition::parse).unwrap_or(DEFAULT);
        let length = lines
            .next()
            .and_then(Length::parse)
            .unwrap_or(DEFAULT_LENGTH);
        Self { kind, length }
    }

    pub fn format(&self) -> String {
        format!("{}\n{}\n", self.kind.as_str(), self.length.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_a_bar_fade() {
        let s = Settings::default();
        assert_eq!(s.kind, Transition::Fade);
        assert_eq!(s.length, Length::Bar);
        assert_eq!(Settings::parse(""), s);
        assert_eq!(Settings::parse("\n  \n"), s);
    }

    #[test]
    fn the_file_round_trips() {
        let s = Settings {
            kind: Transition::Wipe,
            length: Length::Bars4,
        };
        assert_eq!(s.format(), "wipe\n4 bars\n");
        assert_eq!(Settings::parse(&s.format()), s);
        // a file with only a kind keeps the default length, and vice versa
        assert_eq!(
            Settings::parse("iris\n"),
            Settings {
                kind: Transition::Iris,
                length: Length::Bar
            }
        );
        assert_eq!(
            Settings::parse("bogus\n1 beat\n"),
            Settings {
                kind: Transition::Fade,
                length: Length::Beat
            }
        );
    }

    #[test]
    fn lengths_name_their_beats() {
        assert_eq!(Length::Beat.beats(), 1.0);
        assert_eq!(Length::Bar.beats(), 4.0);
        assert_eq!(Length::Bars4.beats(), 16.0);
        assert_eq!(Length::parse("1 bar"), Some(Length::Bar));
        assert_eq!(Length::parse("bar"), Some(Length::Bar));
        assert_eq!(Length::parse("4 bars"), Some(Length::Bars4));
        assert_eq!(Length::parse("nonsense"), None);
    }
}
