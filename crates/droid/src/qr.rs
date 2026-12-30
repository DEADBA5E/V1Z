//! The QR code of the tracker's address, as a clear RGBA frame: black on
//! white, at the output's bottom right. The android crate holds this frame's
//! `render::LayerSlot`; the pixels themselves are pure and host-testable.

/// The code's side, quiet zone included, and its gap from the frame's edge.
const SIDE: u32 = 232;
const INSET: u32 = 40;

/// The code of `text` as cells, for a screen that draws its own: the side in
/// modules, and each module dark or not, row by row. `None` when `text` is
/// too long for a code.
pub fn cells(text: &str) -> Option<(u16, Vec<bool>)> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let dark = code
        .to_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Some((code.width() as u16, dark))
}

/// A clear frame of `frame` with the code of `url`, black on white, at its
/// bottom right. `None` when the code cannot be made or the frame is too
/// small to hold it.
pub fn picture(url: &str, frame: (u32, u32)) -> Option<Vec<u8>> {
    titled(url, frame, 0).map(|(px, _)| px)
}

/// [`picture`] with a white strip `strip` pixels tall under the code, for a
/// title: the frame, and the strip's place in it as (x, y, w, h).
pub fn titled(url: &str, frame: (u32, u32), strip: u32) -> Option<(Vec<u8>, [u32; 4])> {
    // nothing to say is no code: an empty string still encodes, as a code
    // that opens nothing, and QR off would leave it on the output
    if url.is_empty() {
        return None;
    }
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let n = code.width() as u32;
    let colors = code.to_colors();
    // whole pixels a module, with a quiet zone of four modules
    let scale = (SIDE / (n + 8)).max(1);
    let side = (n + 8) * scale;
    if frame.0 <= INSET + side || frame.1 <= INSET + side + strip {
        return None;
    }
    let (x0, y0) = (frame.0 - INSET - side, frame.1 - INSET - side - strip);
    let mut out = vec![0u8; (frame.0 * frame.1 * 4) as usize];
    for y in 0..side + strip {
        for x in 0..side {
            let (mx, my) = ((x / scale).wrapping_sub(4), (y / scale).wrapping_sub(4));
            let dark = y < side
                && mx < n
                && my < n
                && colors[(my * n + mx) as usize] == qrcode::Color::Dark;
            let at = (((y0 + y) * frame.0 + x0 + x) * 4) as usize;
            let v = if dark { 0 } else { 255 };
            out[at..at + 4].copy_from_slice(&[v, v, v, 255]);
        }
    }
    Some((out, [x0, y0 + side, side, strip]))
}

/// What the corner code says: nothing, the tracker's own address, or a link
/// of csquared's (their site, while they play).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Off,
    /// The tracker's own address (droid/tracker).
    Tracker,
    /// The controller: the drawers with no lanes (droid/play).
    Controls,
    /// A link of csquared's.
    Custom,
}

/// The custom link until another is typed.
pub const LINK: &str = "http://justsayless.xyz";

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Tracker, Mode::Controls, Mode::Custom, Mode::Off];

    pub fn label(self) -> &'static str {
        match self {
            Mode::Off => "OFF",
            Mode::Tracker => "TRACKER",
            Mode::Controls => "CONTROLS",
            Mode::Custom => "CUSTOM",
        }
    }

    pub fn named(s: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.label() == s)
    }
}

/// The corner code's settings, kept as three lines: the mode, the link, its title.
#[derive(Clone, Debug, PartialEq)]
pub struct Corner {
    pub mode: Mode,
    pub link: String,
    pub title: String,
}

impl Default for Corner {
    fn default() -> Self {
        Corner::parse("")
    }
}

impl Corner {
    pub fn parse(text: &str) -> Corner {
        let mut lines = text.lines();
        Corner {
            mode: lines.next().and_then(Mode::named).unwrap_or_default(),
            link: lines
                .next()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .unwrap_or(LINK)
                .to_owned(),
            title: lines.next().unwrap_or("").trim().to_owned(),
        }
    }

    pub fn format(&self) -> String {
        format!("{}\n{}\n{}\n", self.mode.label(), self.link, self.title)
    }

    /// What to encode and the title under it, given the tracker's address.
    /// A link typed without its scheme gets https, so a phone opens it.
    pub fn shown(&self, tracker: &str) -> Option<(String, String)> {
        match self.mode {
            Mode::Off => None,
            Mode::Tracker => Some((tracker.to_owned(), "TRACKER".to_owned())),
            // the controller is served beside the tracker, at /play
            Mode::Controls => Some((
                match tracker.strip_suffix("/tracker") {
                    Some(base) => format!("{base}/play"),
                    None => tracker.to_owned(),
                },
                "CONTROLS".to_owned(),
            )),
            Mode::Custom => {
                let url = if self.link.contains("://") {
                    self.link.clone()
                } else {
                    format!("https://{}", self.link)
                };
                // untitled, it is named by where it goes
                let title = if self.title.is_empty() {
                    url.split("://")
                        .nth(1)
                        .unwrap_or(&url)
                        .trim_end_matches('/')
                        .to_owned()
                } else {
                    self.title.clone()
                };
                Some((url, title))
            }
        }
        .filter(|(url, _)| !url.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_a_square_with_finder_corners() {
        let (side, dark) = cells("WIFI:T:WPA;S:x;P:y;;").expect("a code");
        assert_eq!(dark.len(), usize::from(side) * usize::from(side));
        // the three finder patterns' corner modules are dark
        let at = |x: u16, y: u16| dark[usize::from(y) * usize::from(side) + usize::from(x)];
        assert!(at(0, 0) && at(side - 1, 0) && at(0, side - 1));
        assert!(cells(&"x".repeat(10_000)).is_none());
    }

    const FRAME: (u32, u32) = (1920, 1080);

    #[test]
    fn a_code_draws_in_the_bottom_right_corner() {
        let px = picture("http://droid:1337/tracker", FRAME).expect("a QR can be made");
        assert_eq!(px.len(), (FRAME.0 * FRAME.1 * 4) as usize);
        let at = |x: u32, y: u32| -> (u8, u8, u8, u8) {
            let i = ((y * FRAME.0 + x) * 4) as usize;
            (px[i], px[i + 1], px[i + 2], px[i + 3])
        };
        // outside the code box the frame is clear (transparent)
        assert_eq!(at(0, 0), (0, 0, 0, 0));
        // the bottom-right corner holds the code: dark and light modules
        let mut dark = 0;
        let mut light = 0;
        for y in (FRAME.1 - 300)..FRAME.1 {
            for x in (FRAME.0 - 300)..FRAME.0 {
                match at(x, y) {
                    (0, 0, 0, _) => dark += 1,
                    (255, 255, 255, _) => light += 1,
                    _ => {}
                }
            }
        }
        assert!(dark > 0 && light > 0, "the code has dark and light modules");
    }

    #[test]
    fn the_same_url_is_deterministic() {
        assert_eq!(picture("abc", FRAME), picture("abc", FRAME));
        assert_ne!(picture("abc", FRAME), picture("abd", FRAME));
    }

    #[test]
    fn too_much_data_is_no_frame() {
        assert!(picture(&"x".repeat(10_000), FRAME).is_none());
    }

    #[test]
    fn a_small_frame_is_no_code() {
        assert!(picture("abc", (10, 10)).is_none());
        assert!(picture("abc", (300, 10)).is_none());
        assert!(picture("abc", (300, 300)).is_some());
    }

    #[test]
    fn no_address_is_no_code() {
        assert!(picture("", (1920, 1080)).is_none());
        assert!(picture("http://10.0.0.1:1337/tracker", (1920, 1080)).is_some());
    }

    #[test]
    fn a_title_strip_sits_under_the_code() {
        let (px, [x, y, w, h]) = titled("https://sayless.example", (1920, 1080), 40).unwrap();
        assert_eq!(h, 40);
        assert_eq!(y + h, 1080 - INSET);
        assert_eq!(x + w, 1920 - INSET);
        // the strip is white all through
        let at = (((y + 20) * 1920 + x + w / 2) * 4) as usize;
        assert_eq!(&px[at..at + 4], &[255, 255, 255, 255]);
    }

    #[test]
    fn the_corner_says_the_tracker_the_controls_a_link_or_nothing() {
        let t = "http://10.0.0.1:1337/tracker";
        let mut c = Corner::default();
        assert_eq!(c.shown(t), None);
        c.mode = Mode::Tracker;
        assert_eq!(c.shown(t).unwrap(), (t.into(), "TRACKER".into()));
        c.mode = Mode::Controls;
        assert_eq!(
            c.shown(t).unwrap(),
            ("http://10.0.0.1:1337/play".into(), "CONTROLS".into())
        );
        // custom opens on csquared's site, named by where it goes
        c.mode = Mode::Custom;
        assert_eq!(c.shown(t).unwrap(), (LINK.into(), "justsayless.xyz".into()));
        c.link = "sayless.example/live".into();
        c.title = "SAYLESS".into();
        assert_eq!(
            c.shown(t).unwrap(),
            ("https://sayless.example/live".into(), "SAYLESS".into())
        );
        assert_eq!(Corner::parse(&c.format()), c);
        // every mode is found again by its label
        for m in Mode::ALL {
            assert_eq!(Mode::named(m.label()), Some(m));
        }
    }
}
