//! V1Z's on-screen HUD, drawn into a premultiplied RGBA buffer with no GPU
//! and no platform. The droid publishes the buffer as a compositor layer laid
//! over MilkDrop and the cuts; the same code renders headless for tests and
//! for the report's PNG.
//!
//! The HUD is the page's `display` view: the panel (full mode) or the strip
//! (compact mode) with what is playing and the meters, plus the track IDs
//! when `hud.id` is on. Opacity is `hud.opacity`; the QR is the droid's own
//! native layer, not drawn here.

use ab_glyph::{Font, FontArc, GlyphId, ScaleFont};
use std::sync::LazyLock;

/// The droid's own fonts (OFL, committed in `crates/deadsh0w/assets/fonts`).
const REGULAR: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/JetBrainsMono-Bold.ttf");

static REGULAR_FONT: LazyLock<FontArc> =
    LazyLock::new(|| FontArc::try_from_slice(REGULAR).expect("embedded regular font"));
static BOLD_FONT: LazyLock<FontArc> =
    LazyLock::new(|| FontArc::try_from_slice(BOLD).expect("embedded bold font"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Compact,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub artist: String,
    pub title: String,
}

/// A deck as the track IDs need it: the playing decks' tracks, focus first.
#[derive(Clone, Debug)]
pub struct Deck {
    pub player: u32,
    pub playing: bool,
    pub on_air: bool,
    pub artist: String,
    pub title: String,
}

/// The tracks the page shows as IDs, mirroring V1Z's `tracksOf`: the decks
/// that are playing and named, the on-air ones first (or all when none is on
/// air), focused first; with no decks, the now-playing track when it is named.
pub fn tracks_of(now: &Track, decks: &[Deck], focus: u32) -> Vec<Track> {
    if decks.is_empty() {
        return (!now.title.is_empty() || !now.artist.is_empty())
            .then(|| now.clone())
            .into_iter()
            .collect();
    }
    let playing: Vec<&Deck> = decks
        .iter()
        .filter(|d| d.playing && (!d.title.is_empty() || !d.artist.is_empty()))
        .collect();
    let any_on_air = decks.iter().any(|d| d.on_air);
    let mut heard: Vec<&Deck> = if playing.iter().any(|d| d.on_air) {
        playing.into_iter().filter(|d| d.on_air).collect()
    } else if !any_on_air {
        playing
    } else {
        vec![]
    };
    heard.sort_by_key(|d| (d.player != focus) as u8);
    heard
        .into_iter()
        .map(|d| Track {
            artist: d.artist.clone(),
            title: d.title.clone(),
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub mode: Mode,
    /// `hud.opacity`, 0..1, applied to every part of the HUD.
    pub opacity: f32,
    /// `hud.id`: show the track IDs in the corner.
    pub show_ids: bool,
    /// Show the track on air's artist and title. Off, or with no track, there is no title at all.
    pub show_title: bool,
    pub now: Track,
    pub playing: Vec<Track>,
    /// Bass, mid, treb levels (the meters).
    pub meters: [f32; 3],
}

impl Spec {
    /// Everything but the meters, which move every frame and are throttled.
    /// Nothing is drawn: no panel, no strip, no IDs (or it is fully clear).
    pub fn blank(&self) -> bool {
        self.opacity <= 0.0 || (self.mode == Mode::Hidden && !self.show_ids)
    }

    /// The meters are part of the picture: only the panel and the strip
    /// draw them, so a hidden HUD need not follow them.
    pub fn draws_meters(&self) -> bool {
        self.opacity > 0.0 && self.mode != Mode::Hidden
    }

    pub fn same_content(&self, other: &Spec) -> bool {
        self.mode == other.mode
            && self.show_ids == other.show_ids
            && self.show_title == other.show_title
            && (self.opacity - other.opacity).abs() < 0.001
            && self.now == other.now
            && self.playing == other.playing
    }
}

/// V1Z's display colors (web/hud/style.css and web/ui/src/panel.ts).
const FG: [u8; 3] = [238, 241, 247];
const DIM: [u8; 3] = [154, 163, 184];
const GLASS: [u8; 4] = [12, 14, 21, 184];
const LINE: [u8; 4] = [255, 255, 255, 31];
const BAR_BOTTOM: [u8; 3] = [79, 140, 255];
const BAR_TOP: [u8; 3] = [200, 107, 255];

/// Draw the HUD into `width` x `height` premultiplied RGBA.
pub fn render(spec: &Spec, width: u32, height: u32) -> Vec<u8> {
    let mut canvas = Canvas::new(width, height);
    if width == 0 || height == 0 || spec.opacity <= 0.0 {
        return canvas.premultiply(spec.opacity);
    }
    let vh = height as f32 / 100.0;
    match spec.mode {
        Mode::Full => panel(&mut canvas, spec, vh),
        Mode::Compact => strip(&mut canvas, spec, vh),
        Mode::Hidden => {}
    }
    if spec.show_ids {
        ids(&mut canvas, spec, vh);
    }
    canvas.premultiply(spec.opacity)
}

/// A straight-alpha RGBA canvas, composited source-over, premultiplied once at
/// the end so the compositor's premultiplied blend shows it exactly.
struct Canvas {
    width: u32,
    height: u32,
    px: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            px: vec![0; width as usize * height as usize * 4],
        }
    }

    fn blend(&mut self, x: i32, y: i32, rgb: [u8; 3], a: f32) {
        if a <= 0.0 || x < 0 || y < 0 {
            return;
        }
        let (x, y) = (x as u32, y as u32);
        if x >= self.width || y >= self.height {
            return;
        }
        let i = ((y * self.width + x) * 4) as usize;
        let da = self.px[i + 3] as f32 / 255.0;
        if da <= 0.0 {
            self.px[i] = rgb[0];
            self.px[i + 1] = rgb[1];
            self.px[i + 2] = rgb[2];
            self.px[i + 3] = (a * 255.0).round() as u8;
            return;
        }
        let out_a = a + da * (1.0 - a);
        for (c, &sc_byte) in rgb.iter().enumerate() {
            let sc = sc_byte as f32 / 255.0;
            let dc = self.px[i + c] as f32 / 255.0;
            self.px[i + c] = ((sc * a + dc * da * (1.0 - a)) / out_a * 255.0).round() as u8;
        }
        self.px[i + 3] = (out_a * 255.0).round() as u8;
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 || color[3] == 0 {
            return;
        }
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (x1, y1) = ((x + w).ceil() as i32, (y + h).ceil() as i32);
        let a = color[3] as f32 / 255.0;
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend(px, py, [color[0], color[1], color[2]], a);
            }
        }
    }

    /// A rectangle with rounded corners (V1Z's `.alone .ids v1z-cards` box).
    fn fill_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 || color[3] == 0 {
            return;
        }
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (x1, y1) = ((x + w).ceil() as i32, (y + h).ceil() as i32);
        let a = color[3] as f32 / 255.0;
        for py in y0..y1 {
            for px in x0..x1 {
                if in_rrect(px as f32, py as f32, x, y, w, h, r) {
                    self.blend(px, py, [color[0], color[1], color[2]], a);
                }
            }
        }
    }

    fn premultiply(mut self, opacity: f32) -> Vec<u8> {
        let o = opacity.clamp(0.0, 1.0);
        for p in self.px.as_chunks_mut::<4>().0 {
            let a = p[3] as f32 / 255.0 * o;
            p[0] = (p[0] as f32 * a).round() as u8;
            p[1] = (p[1] as f32 * a).round() as u8;
            p[2] = (p[2] as f32 * a).round() as u8;
            p[3] = (a * 255.0).round() as u8;
        }
        self.px
    }
}

fn in_rrect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h {
        return false;
    }
    if r <= 0.0 {
        return true;
    }
    let corners = [
        (x + r, y + r),
        (x + w - r, y + r),
        (x + r, y + h - r),
        (x + w - r, y + h - r),
    ];
    for (cx, cy) in corners {
        let inside_x = px >= x + r && px <= x + w - r;
        let inside_y = py >= y + r && py <= y + h - r;
        if inside_x || inside_y {
            return true;
        }
        let (dx, dy) = (px - cx, py - cy);
        if dx * dx + dy * dy <= r * r {
            return true;
        }
    }
    false
}

/// Write `text` in black, bold, centred in `rect` (x, y, w, h) of an RGBA
/// frame, shortened with an ellipsis to fit: the title under the QR code.
pub fn label(px: Vec<u8>, width: u32, height: u32, rect: [u32; 4], text_: &str) -> Vec<u8> {
    let mut canvas = Canvas { width, height, px };
    let [x, y, w, h] = rect.map(|v| v as f32);
    let size = (h * 0.62).max(8.0);
    let s = fit(text_.trim(), size, true, w - 12.0);
    let at_x = x + (w - measure(&s, size, true)) / 2.0;
    let at_y = y + (h - line_height(size)) / 2.0;
    text(&mut canvas, at_x, at_y, &s, [0, 0, 0], size, true);
    canvas.px
}

/// Words broken into lines no wider than `max`; a word wider than that is shortened.
fn wrap(s: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for word in s.split_whitespace() {
        if let Some(line) = lines.last_mut()
            && measure(&format!("{line} {word}"), size, true) <= max
        {
            line.push(' ');
            line.push_str(word);
            continue;
        }
        lines.push(fit(word, size, true, max));
    }
    lines
}

/// A track's title, as large as fits, over its artist: centred on clear pixels.
pub fn card(track: &Track, width: u32, height: u32, tint: [u8; 3]) -> Vec<u8> {
    let mut canvas = Canvas::new(width, height);
    let (w, h) = (width as f32 * 0.9, height as f32 * 0.9);
    let small = h * 0.11;
    let room = h - line_height(small) * 1.3;
    let whole = |size: f32| track.title.split_whitespace().all(|word| measure(word, size, true) <= w);
    let fits = |size: &f32| whole(*size) && wrap(&track.title, *size, w).len() as f32 * size * 1.1 <= room;
    let size = (4..=14).rev().map(|n| h * n as f32 * 0.02).find(fits).unwrap_or(h * 0.1);
    let mut lines = wrap(&track.title, size, w);
    lines.truncate(((room / (size * 1.1)) as usize).max(1));
    let tall = lines.len() as f32 * size * 1.1 + line_height(small) * 1.3;
    let mut y = (height as f32 - tall) / 2.0;
    let mut centred = |s: &str, y: f32, rgb, size, bold| {
        text(&mut canvas, (width as f32 - measure(s, size, bold)) / 2.0, y, s, rgb, size, bold);
    };
    for line in &lines {
        centred(line, y, [255; 3], size, true);
        y += size * 1.1;
    }
    centred(&fit(&track.artist, small, false, w), y + line_height(small) * 0.3, tint, small, false);
    canvas.premultiply(1.0)
}

/// A hairline, in vh, that stays at least a pixel on small outputs.
fn hairline(vh: f32) -> f32 {
    (vh * 0.093).max(1.0)
}

/// Draw text with its top-left at `(x, y)`; returns the advance width.
fn text(canvas: &mut Canvas, x: f32, y: f32, s: &str, rgb: [u8; 3], size: f32, bold: bool) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let font: &FontArc = if bold { &BOLD_FONT } else { &REGULAR_FONT };
    let scaled = font.as_scaled(size);
    let baseline = y + scaled.ascent();
    let mut pen = x;
    let mut prev: Option<GlyphId> = None;
    for ch in s.chars() {
        let glyph = scaled.scaled_glyph(ch);
        let id = glyph.id;
        if let Some(p) = prev {
            pen += scaled.kern(p, id);
        }
        prev = Some(id);
        if let Some(out) = scaled.outline_glyph(glyph) {
            let b = out.px_bounds();
            out.draw(|gx, gy, cov| {
                canvas.blend(
                    (pen + b.min.x + gx as f32) as i32,
                    (baseline + b.min.y + gy as f32) as i32,
                    rgb,
                    cov,
                );
            });
        }
        pen += scaled.h_advance(id);
    }
    pen - x
}

fn measure(s: &str, size: f32, bold: bool) -> f32 {
    let font: &FontArc = if bold { &BOLD_FONT } else { &REGULAR_FONT };
    let scaled = font.as_scaled(size);
    let mut pen = 0.0;
    let mut prev: Option<GlyphId> = None;
    for ch in s.chars() {
        let glyph = scaled.scaled_glyph(ch);
        if let Some(p) = prev {
            pen += scaled.kern(p, glyph.id);
        }
        prev = Some(glyph.id);
        pen += scaled.h_advance(glyph.id);
    }
    pen
}

/// Truncate to `max` pixels with an ellipsis.
fn fit(s: &str, size: f32, bold: bool, max: f32) -> String {
    if measure(s, size, bold) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let candidate = format!("{out}{ch}…");
        if measure(&candidate, size, bold) <= max {
            out.push(ch);
        } else {
            break;
        }
    }
    if out.is_empty() {
        "…".into()
    } else {
        format!("{out}…")
    }
}

fn line_height(size: f32) -> f32 {
    size * 1.3
}

/// The full-mode panel: V1Z's right-hand `v1z-panel`, the audience part of it.
fn panel(canvas: &mut Canvas, spec: &Spec, vh: f32) {
    let font = vh * 2.0;
    let pad = vh * 1.6;
    let panel_w = vh * 47.0;
    let x0 = canvas.width as f32 - panel_w;
    canvas.fill_rect(x0, 0.0, panel_w, canvas.height as f32, GLASS);
    canvas.fill_rect(x0, 0.0, hairline(vh), canvas.height as f32, LINE);

    let mut y = pad;
    let text_w = panel_w - pad * 2.0;
    if spec.show_title && !spec.now.artist.is_empty() {
        text(
            canvas,
            x0 + pad,
            y,
            &fit(&spec.now.artist, font * 0.85, false, text_w),
            DIM,
            font * 0.85,
            false,
        );
        y += line_height(font * 0.85);
    }
    // no track, or the title switched off: no words (V1Z says "untitled")
    let title = if spec.show_title {
        spec.now.title.as_str()
    } else {
        ""
    };
    text(
        canvas,
        x0 + pad,
        y,
        &fit(title, font * 1.15, true, text_w),
        FG,
        font * 1.15,
        true,
    );
    y += line_height(font * 1.15) + vh;

    meter_bars(canvas, x0 + pad, y, font, spec.meters);
}

/// The compact-mode strip: V1Z's bottom `v1z-strip`.
fn strip(canvas: &mut Canvas, spec: &Spec, vh: f32) {
    let font = vh * 1.6;
    let pad_x = vh * 2.0;
    let pad_y = vh * 1.2;
    let bar_h = font * 2.6;
    let strip_h = pad_y * 2.0 + bar_h.max(line_height(font) * 2.0);
    let y0 = canvas.height as f32 - strip_h;
    canvas.fill_rect(0.0, y0, canvas.width as f32, strip_h, GLASS);
    canvas.fill_rect(0.0, y0, canvas.width as f32, hairline(vh), LINE);

    let indent = if spec.show_ids { vh * 48.0 } else { pad_x };
    let bars_w = font * (3.0 * 1.3 + 2.0 * 0.5);
    let text_w = (canvas.width as f32 - indent - pad_x - bars_w - font).max(font);

    let mut y = y0 + pad_y;
    if spec.show_title && !spec.now.artist.is_empty() {
        text(
            canvas,
            indent,
            y,
            &fit(&spec.now.artist, font * 0.8, false, text_w),
            DIM,
            font * 0.8,
            false,
        );
        y += line_height(font * 0.8);
    }
    // no track, or the title switched off: no words (V1Z says "untitled")
    let title = if spec.show_title {
        spec.now.title.as_str()
    } else {
        ""
    };
    text(
        canvas,
        indent,
        y,
        &fit(title, font, true, text_w),
        FG,
        font,
        true,
    );

    let bars_x = canvas.width as f32 - pad_x - bars_w;
    meter_bars(canvas, bars_x, y0 + pad_y + bar_h, font, spec.meters);
}

/// The track IDs: V1Z's `.ids` corner cards, shown whenever `hud.id` is on.
fn ids(canvas: &mut Canvas, spec: &Spec, vh: f32) {
    if spec.playing.is_empty() {
        return;
    }
    let alone = spec.mode != Mode::Compact;
    let font = if alone { vh * 3.0 } else { vh * 2.0 };
    let gap = font * 0.5;
    let box_pad = if alone { font * 0.6 } else { 0.0 };
    let artist_h = line_height(font * 0.85);
    let title_h = line_height(font);

    let card_h = || {
        let lines = artist_h + title_h;
        if alone { box_pad * 2.0 + lines } else { lines }
    };
    let total: f32 = (0..spec.playing.len()).map(|_| card_h()).sum::<f32>()
        + gap * (spec.playing.len() as f32 - 1.0);

    let left = vh * 2.0;
    let bottom = vh * 1.5;
    let mut y = canvas.height as f32 - bottom - total;
    let max_w = vh * 44.0;

    for t in &spec.playing {
        let h = card_h();
        let inner_y = y + box_pad;
        if alone {
            canvas.fill_rrect(left, y, max_w, h, font * 0.6, GLASS);
        }
        text(
            canvas,
            left + box_pad,
            inner_y,
            &fit(&t.artist, font * 0.85, false, max_w - box_pad * 2.0),
            DIM,
            font * 0.85,
            false,
        );
        text(
            canvas,
            left + box_pad,
            inner_y + artist_h,
            &fit(&t.title, font, true, max_w - box_pad * 2.0),
            FG,
            font,
            true,
        );
        y += h + gap;
    }
}

/// Three level bars, labeled bass/mid/treb like V1Z's scope.
fn meter_bars(canvas: &mut Canvas, x: f32, y_bottom: f32, em: f32, levels: [f32; 3]) {
    let w = em * 1.3;
    let h = em * 2.6;
    let gap = em * 0.5;
    for (i, label) in ["B", "M", "T"].iter().enumerate() {
        let bx = x + i as f32 * (w + gap);
        canvas.fill_rect(bx, y_bottom - h, w, h, [255, 255, 255, 20]);
        let fill = (levels[i] / 2.0).clamp(0.0, 1.0) * h;
        if fill > 0.0 {
            for row in 0..fill.ceil() as i32 {
                let t = (fill - row as f32) / fill.max(1.0);
                let rgb = lerp3(BAR_BOTTOM, BAR_TOP, t);
                canvas.fill_rect(
                    bx,
                    y_bottom - row as f32,
                    w,
                    1.0,
                    [rgb[0], rgb[1], rgb[2], 255],
                );
            }
        }
        text(
            canvas,
            bx + (w - measure(label, em * 0.7, false)) / 2.0,
            y_bottom - h + h * 0.08,
            label,
            DIM,
            em * 0.7,
            false,
        );
    }
}

fn lerp3(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(artist: &str, title: &str) -> Track {
        Track {
            artist: artist.into(),
            title: title.into(),
        }
    }

    #[test]
    fn a_long_title_is_wrapped_and_stays_on_the_card() {
        let long = track("An Artist", "Money (Hope Ain't Gone) Supercalifragilisticexpialidocious Remix");
        for t in [long, track("A", "Hi"), track("", "")] {
            let px = card(&t, 384, 336, [255, 0, 0]);
            let lit = |x: usize, y: usize| px[(y * 384 + x) * 4 + 3] > 0;
            assert_eq!((0..336 * 384).any(|i| lit(i % 384, i / 384)), !t.title.is_empty());
            assert!((0..336).all(|y| !lit(2, y) && !lit(381, y)) && (0..384).all(|x| !lit(x, 1) && !lit(x, 334)));
        }
        assert_eq!(wrap("one two", 20.0, measure("one two", 20.0, true) - 1.0), ["one", "two"]);
    }

    #[test]
    fn tracks_of_prefers_the_on_air_deck_then_focus() {
        let now = track("N", "Now");
        let decks = vec![
            Deck {
                player: 1,
                playing: true,
                on_air: false,
                artist: "A".into(),
                title: "One".into(),
            },
            Deck {
                player: 2,
                playing: true,
                on_air: true,
                artist: "B".into(),
                title: "Two".into(),
            },
            Deck {
                player: 3,
                playing: false,
                on_air: false,
                artist: "C".into(),
                title: "Three".into(),
            },
        ];
        assert_eq!(tracks_of(&now, &decks, 1), vec![track("B", "Two")]);

        let no_air = vec![
            Deck {
                player: 1,
                playing: true,
                on_air: false,
                artist: "A".into(),
                title: "One".into(),
            },
            Deck {
                player: 2,
                playing: true,
                on_air: false,
                artist: "B".into(),
                title: "Two".into(),
            },
        ];
        assert_eq!(
            tracks_of(&now, &no_air, 2),
            vec![track("B", "Two"), track("A", "One")]
        );
    }

    #[test]
    fn tracks_of_falls_back_to_now_with_no_decks() {
        assert_eq!(
            tracks_of(&track("A", "Now"), &[], 0),
            vec![track("A", "Now")]
        );
        assert!(tracks_of(&track("", ""), &[], 0).is_empty());
    }

    #[test]
    fn hidden_without_ids_is_a_clear_frame() {
        let spec = Spec {
            mode: Mode::Hidden,
            opacity: 1.0,
            show_ids: false,
            show_title: true,
            now: track("A", "B"),
            playing: vec![],
            meters: [0.0; 3],
        };
        assert!(render(&spec, 64, 36).iter().all(|&b| b == 0));
    }

    #[test]
    fn opacity_scales_the_alpha_only() {
        let spec = Spec {
            mode: Mode::Full,
            opacity: 0.5,
            show_ids: false,
            show_title: true,
            now: track("A", "B"),
            playing: vec![],
            meters: [0.0; 3],
        };
        let pixels = render(&spec, 1920, 1080);
        // The panel is glass at 0.72 alpha; at half opacity any drawn pixel's
        // alpha is exactly half of what full opacity would give.
        let at = |x: u32, y: u32| {
            let i = ((y * 1920 + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        let inside = at(1919, 540);
        let outside = at(0, 540);
        assert_eq!(outside, [0, 0, 0, 0]);
        assert!(
            inside[3] > 0 && inside[3] < 255,
            "panel alpha: {:?}",
            inside
        );
        // Premultiplied: no channel exceeds its alpha.
        for p in pixels.as_chunks::<4>().0 {
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
        }
    }

    #[test]
    fn the_same_hud_redraws_only_when_content_moves() {
        let a = Spec {
            mode: Mode::Compact,
            opacity: 1.0,
            show_ids: true,
            show_title: true,
            now: track("A", "B"),
            playing: vec![track("A", "B")],
            meters: [0.1, 0.2, 0.3],
        };
        let mut b = a.clone();
        b.meters = [0.9, 0.9, 0.9];
        assert!(a.same_content(&b), "meters are not content");
        b.mode = Mode::Hidden;
        assert!(!a.same_content(&b));
    }

    #[test]
    fn a_hidden_hud_draws_nothing_and_ignores_the_meters() {
        let mut spec = Spec {
            mode: Mode::Hidden,
            opacity: 1.0,
            show_ids: false,
            show_title: true,
            now: Track {
                artist: String::new(),
                title: String::new(),
            },
            playing: vec![],
            meters: [0.5; 3],
        };
        assert!(spec.blank() && !spec.draws_meters());
        assert!(render(&spec, 64, 36).iter().all(|&b| b == 0));
        spec.show_ids = true;
        assert!(!spec.blank() && !spec.draws_meters());
        spec.mode = Mode::Compact;
        assert!(!spec.blank() && spec.draws_meters());
        spec.opacity = 0.0;
        assert!(spec.blank() && !spec.draws_meters());
    }
}
