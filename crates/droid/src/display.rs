//! The display the picture goes to, as Android reports it: its name, the mode
//! it is in and the modes it offers. What the drawer says about it, which
//! mode a kept choice means on the display that is there now, and when the
//! header's warning about it is over.

/// The choice that leaves the mode to Android.
pub const AUTO: &str = "AUTO";

/// How far a kept rate may be from a mode's and still mean it: the text keeps
/// two decimals, and a display says 59.94 as 59.94006.
const NEAR: f32 = 0.02;

/// One mode a display offers. The id is Android's, and only good while the
/// display stays plugged in.
#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub id: i32,
    pub width: u32,
    pub height: u32,
    /// Frames a second.
    pub rate: f32,
}

impl Mode {
    /// As the drawer writes it and the file keeps it: `1920x1080 60`,
    /// `1920x1080 59.94`.
    pub fn text(&self) -> String {
        let rate = format!("{:.2}", self.rate);
        let rate = rate.trim_end_matches('0').trim_end_matches('.');
        format!("{}x{} {rate}", self.width, self.height)
    }
}

/// The modes as Java writes them, `id:width:height:rate;` each. One that does
/// not read is left out.
pub fn parse_modes(text: &str) -> Vec<Mode> {
    text.split(';')
        .filter_map(|one| {
            let mut parts = one.trim().split(':');
            let mode = Mode {
                id: parts.next()?.parse().ok()?,
                width: parts.next()?.parse().ok()?,
                height: parts.next()?.parse().ok()?,
                rate: parts.next()?.parse().ok()?,
            };
            (parts.next().is_none() && mode.rate.is_finite()).then_some(mode)
        })
        .collect()
}

/// A mode's text back into its size and rate.
fn read(text: &str) -> Option<(u32, u32, f32)> {
    let (size, rate) = text.trim().split_once(' ')?;
    let (w, h) = size.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?, rate.trim().parse().ok()?))
}

/// The mode a kept text means among `modes`: the same size, and the rate
/// nearest within [`NEAR`]. `None` when the display has no such mode.
pub fn find<'a>(modes: &'a [Mode], text: &str) -> Option<&'a Mode> {
    let (w, h, rate) = read(text)?;
    modes
        .iter()
        .filter(|m| m.width == w && m.height == h && (m.rate - rate).abs() <= NEAR)
        .min_by(|a, b| (a.rate - rate).abs().total_cmp(&(b.rate - rate).abs()))
}

/// The drawer's choices: [`AUTO`], then every mode once, the biggest and
/// fastest first.
pub fn options(modes: &[Mode]) -> Vec<String> {
    let mut sorted: Vec<&Mode> = modes.iter().collect();
    sorted.sort_by(|a, b| {
        (b.width * b.height, b.width)
            .cmp(&(a.width * a.height, a.width))
            .then(b.rate.total_cmp(&a.rate))
    });
    let mut out = vec![AUTO.to_owned()];
    for mode in sorted {
        let text = mode.text();
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// What became of the picture's way out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// No display to present on.
    #[default]
    None,
    /// The presentation is up.
    Up,
    /// There is a display, and Android would not let the app present on it.
    Refused,
}

/// The display as Java last reported it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub status: Status,
    pub name: String,
    /// The id of the mode it is in.
    pub mode: i32,
    pub modes: Vec<Mode>,
}

impl Seen {
    /// The drawer's one line about the output.
    pub fn line(&self) -> String {
        match self.status {
            Status::None => "OUTPUT none: plug in a display".to_owned(),
            Status::Refused => format!("OUTPUT {} refused: open the app on the phone", self.name),
            Status::Up => match self.modes.iter().find(|m| m.id == self.mode) {
                Some(mode) => format!("OUTPUT {} {}", self.name, mode.text()),
                None => format!("OUTPUT {}", self.name),
            },
        }
    }

    /// The mode id to ask Android for, given what is kept: 0 leaves it to
    /// Android, and is the answer whenever the kept mode is not one this
    /// display has.
    pub fn wanted(&self, kept: &Kept) -> i32 {
        self.kept_mode(kept).map_or(0, |m| m.id)
    }

    /// What the drawer shows as picked: the kept mode as this display writes
    /// it, or [`AUTO`].
    pub fn picked(&self, kept: &Kept) -> String {
        self.kept_mode(kept).map_or(AUTO.to_owned(), Mode::text)
    }

    fn kept_mode(&self, kept: &Kept) -> Option<&Mode> {
        if self.status == Status::None {
            return None;
        }
        find(&self.modes, kept.get(&self.name)?)
    }
}

/// The mode chosen for each display, by the display's name: a small file, a
/// display a line, `mode<TAB>name`. The mode is kept as its text, since the
/// ids change from one plugging-in to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept(Vec<(String, String)>);

/// A display's name as one line of the file.
fn plain(name: &str) -> String {
    name.replace(|c: char| c.is_control(), " ")
        .trim()
        .to_owned()
}

impl Kept {
    pub fn parse(text: &str) -> Kept {
        let mut kept = Kept::default();
        for line in text.lines() {
            if let Some((mode, name)) = line.split_once('\t') {
                kept.set(name, mode);
            }
        }
        kept
    }

    pub fn format(&self) -> String {
        self.0
            .iter()
            .map(|(name, mode)| format!("{mode}\t{name}\n"))
            .collect()
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        let name = plain(name);
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, mode)| mode.as_str())
    }

    /// Keep `mode` for the display named `name`; [`AUTO`] (or anything that
    /// is not a mode) forgets it.
    pub fn set(&mut self, name: &str, mode: &str) {
        let name = plain(name);
        self.0.retain(|(n, _)| *n != name);
        if read(mode).is_some() {
            self.0.push((name, mode.trim().to_owned()));
        }
    }
}

/// Which line the tracker's header shows: the newest that is not plain
/// information, as `(source, is information)` from oldest to newest. A fault
/// belongs to the scene it happened in (once another has loaded, it is
/// history), and the output's is over as soon as the output says something
/// good again: the display came back.
pub fn warning(lines: &[(&str, bool)]) -> Option<usize> {
    let mut output_fine = false;
    for (i, (source, info)) in lines.iter().enumerate().rev() {
        match (*source, *info) {
            ("scene" | "milkdrop", true) => return None,
            ("output", true) => output_fine = true,
            (_, true) => {}
            ("output", false) if output_fine => {}
            (_, false) => return Some(i),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the projector told Android, in the order it told it.
    const NEBULA: &str = "1:1920:1080:60.0;2:1920:1080:59.94006;3:1280:720:60.0;\
                          4:1280:720:59.94006;5:720:480:60.0;6:720:480:59.94006;";

    fn seen(status: Status) -> Seen {
        Seen {
            status,
            name: "NEBULA X1".into(),
            mode: 1,
            modes: parse_modes(NEBULA),
        }
    }

    #[test]
    fn a_mode_is_written_short() {
        let text = |rate| {
            Mode {
                id: 1,
                width: 1920,
                height: 1080,
                rate,
            }
            .text()
        };
        assert_eq!(text(60.0), "1920x1080 60");
        assert_eq!(text(60.000004), "1920x1080 60");
        assert_eq!(text(59.94006), "1920x1080 59.94");
        assert_eq!(text(23.976), "1920x1080 23.98");
        assert_eq!(text(50.0), "1920x1080 50");
        assert_eq!(text(29.5), "1920x1080 29.5");
    }

    #[test]
    fn modes_are_read_and_the_broken_left_out() {
        let modes = parse_modes(NEBULA);
        assert_eq!(modes.len(), 6);
        assert_eq!(
            modes[1],
            Mode {
                id: 2,
                width: 1920,
                height: 1080,
                rate: 59.94006
            }
        );
        assert_eq!(parse_modes(""), vec![]);
        assert_eq!(parse_modes("1:1920:1080;x:1:1:60;7:640:480:NaN;").len(), 0);
        assert_eq!(parse_modes("9:640:480:60.0:extra;8:640:480:60.0").len(), 1);
    }

    #[test]
    fn the_choices_are_auto_then_each_mode_once() {
        assert_eq!(
            options(&parse_modes(NEBULA)),
            [
                "AUTO",
                "1920x1080 60",
                "1920x1080 59.94",
                "1280x720 60",
                "1280x720 59.94",
                "720x480 60",
                "720x480 59.94"
            ]
        );
        // listed small first and one of them twice: still big first, each once
        assert_eq!(
            options(&parse_modes(
                "1:720:480:60.0;2:1920:1080:60.0;3:1920:1080:60.000004"
            )),
            ["AUTO", "1920x1080 60", "720x480 60"]
        );
        assert_eq!(options(&[]), ["AUTO"]);
    }

    #[test]
    fn a_kept_text_finds_its_mode_by_size_and_near_rate() {
        let modes = parse_modes(NEBULA);
        let id = |text| find(&modes, text).map(|m| m.id);
        assert_eq!(id("1920x1080 60"), Some(1));
        assert_eq!(id("1920x1080 59.94"), Some(2));
        assert_eq!(id("720x480 59.94"), Some(6));
        assert_eq!(id(" 1280x720 60 "), Some(3));
        // a rate a hair off is the same mode; 60 is never 59.94
        assert_eq!(id("1280x720 59.95"), Some(4));
        assert_eq!(id("1280x720 59.9"), None);
        assert_eq!(id("3840x2160 60"), None);
        assert_eq!(id("1920x1080 50"), None);
        assert_eq!(id(AUTO), None);
        assert_eq!(id(""), None);
        assert_eq!(id("1920x1080"), None);
        // every mode's own text finds that mode again
        for mode in &modes {
            assert_eq!(find(&modes, &mode.text()), Some(mode));
        }
    }

    #[test]
    fn two_rates_within_reach_give_the_nearer() {
        let modes = parse_modes("1:1920:1080:59.94;2:1920:1080:59.95");
        assert_eq!(find(&modes, "1920x1080 59.95").map(|m| m.id), Some(2));
        assert_eq!(find(&modes, "1920x1080 59.94").map(|m| m.id), Some(1));
    }

    #[test]
    fn the_line_says_what_is_happening() {
        assert_eq!(seen(Status::Up).line(), "OUTPUT NEBULA X1 1920x1080 60");
        assert_eq!(
            Seen {
                mode: 4,
                ..seen(Status::Up)
            }
            .line(),
            "OUTPUT NEBULA X1 1280x720 59.94"
        );
        // a mode Android did not list
        assert_eq!(
            Seen {
                mode: 99,
                ..seen(Status::Up)
            }
            .line(),
            "OUTPUT NEBULA X1"
        );
        assert_eq!(
            seen(Status::Refused).line(),
            "OUTPUT NEBULA X1 refused: open the app on the phone"
        );
        assert_eq!(Seen::default().line(), "OUTPUT none: plug in a display");
    }

    #[test]
    fn the_kept_mode_is_asked_for_only_on_its_own_display() {
        let mut kept = Kept::default();
        let up = seen(Status::Up);
        assert_eq!((up.wanted(&kept), up.picked(&kept).as_str()), (0, AUTO));
        kept.set("NEBULA X1", "1280x720 59.94");
        assert_eq!(up.wanted(&kept), 4);
        assert_eq!(up.picked(&kept), "1280x720 59.94");
        // refused now, wanted for when it is let in
        assert_eq!(seen(Status::Refused).wanted(&kept), 4);
        // the ids changed with the plugging-in: the text still finds it
        let again = Seen {
            modes: parse_modes("11:1280:720:59.94006;12:1280:720:60.0"),
            ..seen(Status::Up)
        };
        assert_eq!(again.wanted(&kept), 11);
        // another display, a display without that mode, no display: AUTO
        let other = Seen {
            name: "HDMI Screen".into(),
            ..seen(Status::Up)
        };
        assert_eq!(
            (other.wanted(&kept), other.picked(&kept).as_str()),
            (0, AUTO)
        );
        let lesser = Seen {
            modes: parse_modes("1:1920:1080:60.0"),
            ..seen(Status::Up)
        };
        assert_eq!(
            (lesser.wanted(&kept), lesser.picked(&kept).as_str()),
            (0, AUTO)
        );
        let gone = seen(Status::None);
        assert_eq!((gone.wanted(&kept), gone.picked(&kept).as_str()), (0, AUTO));
        // AUTO forgets it
        kept.set("NEBULA X1", AUTO);
        assert_eq!(up.wanted(&kept), 0);
        assert_eq!(kept, Kept::default());
    }

    #[test]
    fn what_is_kept_round_trips_a_display_a_line() {
        let mut kept = Kept::default();
        kept.set("NEBULA X1", "1280x720 60");
        kept.set("HDMI\tScreen\n", "1920x1080 59.94");
        kept.set("NEBULA X1", "720x480 60");
        assert_eq!(
            kept.format(),
            "1920x1080 59.94\tHDMI Screen\n720x480 60\tNEBULA X1\n"
        );
        assert_eq!(Kept::parse(&kept.format()), kept);
        assert_eq!(kept.get("NEBULA X1"), Some("720x480 60"));
        assert_eq!(kept.get("HDMI\tScreen\n"), Some("1920x1080 59.94"));
        assert_eq!(kept.get("TV"), None);
        // a file that is not one keeps nothing
        assert_eq!(Kept::parse("garbage\nAUTO\tTV\n\n"), Kept::default());
        assert_eq!(Kept::parse(""), Kept::default());
    }

    #[test]
    fn the_header_drops_the_output_warning_when_the_display_is_back() {
        const INFO: bool = true;
        const WARN: bool = false;
        assert_eq!(warning(&[]), None);
        assert_eq!(warning(&[("cue", INFO)]), None);
        // the display went: said
        assert_eq!(warning(&[("cue", INFO), ("output", WARN)]), Some(1));
        assert_eq!(
            warning(&[("output", WARN), ("cue", INFO), ("perf", INFO)]),
            Some(0)
        );
        // and came back: over, and an older fault shows again
        assert_eq!(warning(&[("output", WARN), ("output", INFO)]), None);
        assert_eq!(
            warning(&[("lights", WARN), ("output", WARN), ("output", INFO)]),
            Some(0)
        );
        // gone again after coming back
        assert_eq!(
            warning(&[("output", WARN), ("output", INFO), ("output", WARN)]),
            Some(2)
        );
        // anything else stays until the next scene
        assert_eq!(warning(&[("stream", WARN), ("output", INFO)]), Some(0));
        assert_eq!(warning(&[("stream", WARN), ("scene", INFO)]), None);
        assert_eq!(warning(&[("output", WARN), ("milkdrop", INFO)]), None);
        assert_eq!(
            warning(&[("scene", INFO), ("milkdrop", WARN), ("cue", INFO)]),
            Some(1)
        );
    }
}
