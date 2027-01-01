//! The egui side: header (preview + decks), the scrolling lane, the cue sheet.
//! Everything is painted by hand on one background area so the host only has
//! to run the context; touch targets are at least 48 pt.

use crate::logic::{self, Grid};
use crate::{
    look_name, preset_name, Battery, Control, Cue, CueAction, Deck, Intent, Model, Scope, Setting,
    Tracker, Transition, SCENE_THUMBS,
};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Id, Mesh, Order, Painter, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, TextureId, Ui, UiBuilder, Vec2,
};
use std::collections::HashSet;

const BG: Color32 = Color32::from_rgb(0x07, 0x09, 0x0c);
const PANEL: Color32 = Color32::from_rgb(0x0d, 0x11, 0x17);
const LANE: Color32 = Color32::from_rgb(0x0a, 0x0d, 0x12);
const RAISED: Color32 = Color32::from_rgb(0x16, 0x1c, 0x25);
const LINE: Color32 = Color32::from_rgb(0x24, 0x2d, 0x39);
const TEXT: Color32 = Color32::from_rgb(0xc8, 0xd3, 0xe0);
const DIM: Color32 = Color32::from_rgb(0x6f, 0x7c, 0x8c);
const TEAL: Color32 = Color32::from_rgb(0x2a, 0xa1, 0x98);
/// What is on air, in the drawer: the drawer is the output, and its chosen
/// tile is lit in this. A cue's sheet lights its choice in the cue's colour.
const ON_AIR: Color32 = Color32::WHITE;
const ORANGE: Color32 = Color32::from_rgb(0xcb, 0x4b, 0x16);
const RED: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);
const GREEN: Color32 = Color32::from_rgb(0x30, 0xd1, 0x58);
const STEEL: Color32 = Color32::from_rgb(0x8a, 0x96, 0xa6);
const MAGENTA: Color32 = Color32::from_rgb(0xff, 0x5c, 0x9e);

/// Minimum touch target, in points (dp).
const TOUCH: f32 = 48.0;
const GAP: f32 = 6.0;
/// Where the playhead sits along the lane when live.
const HEAD_AT: f32 = 0.25;
const MIN_MS_PER_PT: f32 = 2.0;
const MAX_MS_PER_PT: f32 = 1500.0;

/// A chip being dragged: which cue, and where on the chip the finger took it.
pub(crate) struct ChipDrag {
    id: u64,
    grab: f32,
}

/// Time runs down the screen in portrait and across it in landscape. `t` is
/// points along time from the lane's start, `c` is points across it.
#[derive(Clone, Copy)]
struct Axis {
    vert: bool,
    rect: Rect,
}

impl Axis {
    fn len(&self) -> f32 {
        if self.vert {
            self.rect.height()
        } else {
            self.rect.width()
        }
    }
    fn cross(&self) -> f32 {
        if self.vert {
            self.rect.width()
        } else {
            self.rect.height()
        }
    }
    fn pt(&self, t: f32, c: f32) -> Pos2 {
        if self.vert {
            pos2(self.rect.left() + c, self.rect.top() + t)
        } else {
            pos2(self.rect.left() + t, self.rect.top() + c)
        }
    }
    fn span(&self, t: (f32, f32), c: (f32, f32)) -> Rect {
        Rect::from_min_max(self.pt(t.0, c.0), self.pt(t.1, c.1))
    }
    fn t_of(&self, p: Pos2) -> f32 {
        if self.vert {
            p.y - self.rect.top()
        } else {
            p.x - self.rect.left()
        }
    }
    fn along(&self, v: Vec2) -> f32 {
        if self.vert {
            v.y
        } else {
            v.x
        }
    }
}

pub(crate) fn draw(
    t: &mut Tracker,
    ctx: &egui::Context,
    model: &Model,
    preview: Option<TextureId>,
    now: f64,
) -> Vec<Intent> {
    t.head
        .feed(model.position_ms, model.playing, model.tempo, now);
    let screen = ctx.content_rect();
    let mut out = Vec::new();
    egui::Area::new(Id::unique("deadsh0w-tracker"))
        .order(Order::Background)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(screen);
            ui.allocate_rect(screen, Sense::hover());
            ui.painter().rect_filled(screen, 0.0, BG);

            let landscape = screen.width() > screen.height();
            if t.drawers_only {
                // the controller: every menu over the whole screen, with no
                // header, no lanes and nothing to close
                t.drawer = true;
                t.selected = None;
                t.sheet_for = None;
                t.preview_at = None;
                drawer_ui(t, ui, screen, landscape, model, &mut out);
                return;
            }
            let short = screen.width().min(screen.height());
            let header_h = (short * 0.28).clamp(96.0, 150.0);
            let (header, rest) = screen.split_top_bottom_at_y(screen.top() + header_h);
            // the newest warning or error, one line, at the header's foot
            let status_h = if model.status.is_empty() { 0.0 } else { 16.0 };
            let (head, status) = header.split_top_bottom_at_y(header.bottom() - status_h);
            header_ui(t, ui, head, model, preview, &mut out);
            if !model.status.is_empty() {
                let p = ui.painter_at(status);
                p.rect_filled(status, 0.0, Color32::from_black_alpha(215));
                p.text(
                    status.left_center() + vec2(8.0, 0.0),
                    Align2::LEFT_CENTER,
                    fit(
                        &p,
                        &model.status,
                        &FontId::monospace(11.0),
                        status.width() - 16.0,
                    ),
                    FontId::monospace(11.0),
                    ORANGE,
                );
            }

            // a cue picked while the drawer is open takes its place
            if t.selected.is_some() && t.drawer_seen_selected != t.selected {
                t.drawer = false;
            }
            t.drawer_seen_selected = t.selected;
            let cue = t
                .selected
                .filter(|_| !t.drawer)
                .and_then(|id| t.cues.iter().find(|c| c.id == id).cloned());
            let (body, sheet) = match (cue.is_some() || t.drawer, landscape) {
                (false, _) => (rest, None),
                (true, true) => {
                    let w = (rest.width() * t.drawer_size[1]).max(260.0);
                    let (a, b) = rest.split_left_right_at_x(rest.right() - w);
                    (a, Some(b))
                }
                (true, false) => {
                    let h = (rest.height() * t.drawer_size[0]).max(160.0);
                    let (a, b) = rest.split_top_bottom_at_y(rest.bottom() - h);
                    (a, Some(b))
                }
            };
            body_ui(t, ui, body, rest, landscape, model, now, &mut out);
            match (sheet, cue) {
                (Some(rect), Some(cue)) => sheet_ui(t, ui, rect, landscape, &cue, model, &mut out),
                (Some(rect), None) => {
                    t.sheet_for = None;
                    drawer_ui(t, ui, rect, landscape, model, &mut out);
                }
                _ => t.sheet_for = None,
            }
            if let Some(rect) = sheet {
                if drawer_frame(t, ui, rect, rest, landscape) {
                    t.drawer = false;
                    t.selected = None;
                }
            }
        });
    if model.playing {
        ctx.request_repaint();
    }
    out
}

// ---------------------------------------------------------------- header

/// What the header says of the host's battery, and whether it is an alarm:
/// quiet while it charges, loud while the show runs it down.
fn battery_label(b: Battery) -> (String, bool) {
    let percent = b.percent.min(100);
    if b.charging {
        (format!("{percent}%"), false)
    } else {
        (format!("BATTERY {percent}%"), true)
    }
}

fn header_ui(
    t: &mut Tracker,
    ui: &Ui,
    rect: Rect,
    model: &Model,
    preview: Option<TextureId>,
    out: &mut Vec<Intent>,
) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, PANEL);
    p.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, LINE),
    );

    // left: the renderer output, 16:9
    let h = rect.height() - 2.0 * GAP;
    let w = (h * 16.0 / 9.0).min(rect.width() * 0.5);
    let view = Rect::from_min_size(rect.min + vec2(GAP, GAP), vec2(w, w * 9.0 / 16.0));
    p.rect_filled(view, 2.0, Color32::from_rgb(2, 3, 4));
    t.preview_at = Some(Rect::from_min_max(
        view.min,
        pos2(view.right(), view.bottom() - 17.0),
    ));
    match preview {
        Some(tex) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(tex, view, uv, Color32::WHITE);
        }
        None => {
            p.text(
                view.center(),
                Align2::CENTER_CENTER,
                "NO OUTPUT",
                FontId::monospace(11.0),
                DIM,
            );
        }
    }
    p.rect_stroke(view, 2.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    // the output is the handle of its own controls: tap it for the drawer
    if !model.controls.is_empty() {
        let tap = ui.interact(view, Id::unique("tracker-drawer"), Sense::click());
        if tap.clicked() {
            t.drawer = !t.drawer;
        }
        let tag = Rect::from_min_size(pos2(view.right() - 46.0, view.top()), vec2(46.0, 18.0));
        let fill = if t.drawer {
            TEAL
        } else {
            Color32::from_black_alpha(190)
        };
        p.rect_filled(tag, 0.0, fill);
        p.text(
            tag.center(),
            Align2::CENTER_CENTER,
            "MIX",
            FontId::monospace(11.0),
            Color32::WHITE,
        );
    }
    let small = FontId::proportional(11.0);
    if !model.preset.is_empty() || model.battery.is_some() {
        let strip = Rect::from_min_max(pos2(view.left(), view.bottom() - 17.0), view.max);
        p.rect_filled(strip, 0.0, Color32::from_black_alpha(190));
        // the battery has the strip's right end, and the name what is left
        let mut room = strip.width() - 10.0;
        if let Some(battery) = model.battery {
            let (label, alarm) = battery_label(battery);
            let size = p.layout_no_wrap(label.clone(), small.clone(), TEXT).size();
            if alarm {
                let tag =
                    Rect::from_min_max(pos2(strip.right() - size.x - 10.0, strip.top()), strip.max);
                p.rect_filled(tag, 0.0, RED);
                p.text(
                    tag.center(),
                    Align2::CENTER_CENTER,
                    label,
                    small.clone(),
                    Color32::WHITE,
                );
                room -= tag.width() + 5.0;
            } else {
                p.text(
                    strip.right_center() - vec2(5.0, 0.0),
                    Align2::RIGHT_CENTER,
                    label,
                    small.clone(),
                    DIM,
                );
                room -= size.x + 10.0;
            }
        }
        if !model.preset.is_empty() && room > 0.0 {
            let label = fit(&p, preset_name(&model.preset), &small, room);
            p.text(
                strip.left_center() + vec2(5.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                small.clone(),
                TEXT,
            );
        }
    }
    if !model.cut.is_empty() {
        let label = fit(
            &p,
            &format!("CUT {}", model.cut),
            &small,
            view.width() - 16.0,
        );
        let size = p.layout_no_wrap(label.clone(), small.clone(), TEXT).size();
        let tag = Rect::from_min_size(view.min + vec2(3.0, 3.0), size + vec2(8.0, 3.0));
        p.rect_filled(tag, 2.0, ORANGE);
        p.text(
            tag.center(),
            Align2::CENTER_CENTER,
            label,
            small,
            Color32::WHITE,
        );
    }

    // right: the decks
    let list = Rect::from_min_max(
        pos2(view.right() + GAP, rect.top() + GAP),
        rect.max - vec2(GAP, GAP),
    );
    if model.decks.is_empty() {
        p.text(
            list.center(),
            Align2::CENTER_CENTER,
            "NO DECKS",
            FontId::monospace(12.0),
            DIM,
        );
        return;
    }
    let n = model.decks.len() as f32;
    let gap = 4.0;
    let row_h = ((list.height() - gap * (n - 1.0)) / n).min(58.0);
    for (i, deck) in model.decks.iter().enumerate() {
        let row = Rect::from_min_size(
            pos2(list.left(), list.top() + i as f32 * (row_h + gap)),
            vec2(list.width(), row_h),
        );
        let resp = ui.interact(
            row,
            Id::unique(("tracker-deck", deck.player)),
            Sense::click(),
        );
        if resp.clicked() {
            // the deck in the lane is the handle of its own controls, when it has some
            if deck.player == model.focus && model.controls.iter().any(input_control) {
                t.drawer = true;
                t.tab = Tab::Input;
            }
            out.push(Intent::Focus(deck.player));
        }
        deck_row(&p, row, deck, deck.player == model.focus);
    }
}

fn deck_row(p: &Painter, row: Rect, deck: &Deck, focused: bool) {
    let fill = if focused {
        Color32::from_rgb(0x10, 0x2c, 0x2c)
    } else {
        RAISED
    };
    p.rect_filled(row, 4.0, fill);
    if focused {
        p.rect_stroke(row, 4.0, Stroke::new(1.5, TEAL), StrokeKind::Inside);
    }
    let two_lines = row.height() >= 38.0;

    // player number, with the on-air dot
    let badge_w = 30.0;
    let badge = Rect::from_min_size(row.min, vec2(badge_w, row.height()));
    let ink = if focused { Color32::WHITE } else { TEXT };
    if deck.mic {
        // a microphone: its head, the cradle under it, the stem and the foot
        let s = if two_lines { 1.0 } else { 0.75 };
        let c = badge.center() + vec2(-1.0, -2.0 * s);
        let line = Stroke::new(1.6, ink);
        p.rect_filled(
            Rect::from_center_size(c + vec2(0.0, -2.0 * s), vec2(7.0, 13.0) * s),
            3.5 * s,
            ink,
        );
        let cradle: Vec<Pos2> = (0..=8)
            .map(|i| {
                let a = std::f32::consts::PI * i as f32 / 8.0;
                c + vec2(-a.cos() * 7.0, 1.0 + a.sin() * 7.0) * s
            })
            .collect();
        p.add(Shape::line(cradle, line));
        p.line_segment([c + vec2(0.0, 8.0) * s, c + vec2(0.0, 12.0) * s], line);
        p.line_segment([c + vec2(-4.0, 12.0) * s, c + vec2(4.0, 12.0) * s], line);
    } else {
        p.text(
            badge.center() + vec2(-1.0, 0.0),
            Align2::CENTER_CENTER,
            deck.player,
            FontId::monospace(if two_lines { 20.0 } else { 15.0 }),
            ink,
        );
    }
    let dot = pos2(
        badge.right() + 5.0,
        row.center().y - if two_lines { 8.0 } else { 0.0 },
    );
    if deck.on_air {
        p.circle_filled(dot, 4.5, RED);
    } else {
        p.circle_stroke(dot, 4.0, Stroke::new(1.0, DIM));
    }
    // play state: a triangle or two bars
    let icon = if two_lines {
        pos2(dot.x, row.center().y + 9.0)
    } else {
        pos2(dot.x + 14.0, row.center().y)
    };
    if deck.playing {
        p.add(Shape::convex_polygon(
            vec![
                icon + vec2(-4.0, -5.0),
                icon + vec2(5.0, 0.0),
                icon + vec2(-4.0, 5.0),
            ],
            TEAL,
            Stroke::NONE,
        ));
    } else {
        for dx in [-3.5, 1.5] {
            p.rect_filled(
                Rect::from_min_size(icon + vec2(dx, -4.5), vec2(2.5, 9.0)),
                0.0,
                DIM,
            );
        }
    }

    // bpm on the right, track in the middle
    let bpm_font = FontId::monospace(13.0);
    let bpm = if deck.bpm > 0.0 {
        format!("{:.1}", deck.bpm)
    } else {
        "--.-".to_owned()
    };
    let right = row.right() - 7.0;
    let bpm_w = p
        .layout_no_wrap(bpm.clone(), bpm_font.clone(), TEXT)
        .size()
        .x;
    let text_left = if two_lines {
        dot.x + 11.0
    } else {
        icon.x + 11.0
    };
    let text_w = (right - bpm_w - 8.0 - text_left).max(0.0);
    let title_font = FontId::proportional(13.0);
    let title = if deck.title.is_empty() {
        "(no track)"
    } else {
        &deck.title
    };
    let title_color = if deck.title.is_empty() { DIM } else { TEXT };
    if two_lines {
        let top = row.center().y - 8.0;
        let bottom = row.center().y + 9.0;
        p.text(
            pos2(text_left, top),
            Align2::LEFT_CENTER,
            fit(p, title, &title_font, text_w),
            title_font,
            title_color,
        );
        let sub = FontId::proportional(11.0);
        p.text(
            pos2(text_left, bottom),
            Align2::LEFT_CENTER,
            fit(p, &deck.artist, &sub, text_w),
            sub.clone(),
            DIM,
        );
        p.text(
            pos2(right, top),
            Align2::RIGHT_CENTER,
            bpm,
            bpm_font,
            if deck.master { ORANGE } else { TEXT },
        );
        let tag = match (deck.master, deck.key.is_empty()) {
            (true, true) => "MASTER".to_owned(),
            (true, false) => format!("M {}", deck.key),
            (false, _) => deck.key.clone(),
        };
        p.text(pos2(right, bottom), Align2::RIGHT_CENTER, tag, sub, DIM);
    } else {
        let line = if deck.artist.is_empty() || deck.title.is_empty() {
            title.to_owned()
        } else {
            format!("{title} · {}", deck.artist)
        };
        p.text(
            pos2(text_left, row.center().y),
            Align2::LEFT_CENTER,
            fit(p, &line, &title_font, text_w),
            title_font,
            title_color,
        );
        p.text(
            pos2(right, row.center().y),
            Align2::RIGHT_CENTER,
            bpm,
            bpm_font,
            if deck.master { ORANGE } else { TEXT },
        );
    }
}

// ------------------------------------------------------------------ body

#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn body_ui(
    t: &mut Tracker,
    ui: &Ui,
    body: Rect,
    full: Rect,
    landscape: bool,
    model: &Model,
    now: f64,
    out: &mut Vec<Intent>,
) {
    let ax = Axis {
        vert: !landscape,
        rect: body,
    };
    let p = ui.painter_at(body);
    let len = ax.len();
    let duration = f64::from(model.duration_ms);
    let has_track = duration > 0.0;
    let pos = if has_track {
        t.head.at(now).min(duration)
    } else {
        t.head.at(now)
    };
    let grid = t.grid.clone();

    // the zoom is ms per point; the default shows ~16 bars on the whole lane,
    // measured without the sheet so opening it does not rescale the lane
    let full_len = if landscape {
        full.width()
    } else {
        full.height()
    };
    let default_mpp = logic::default_ms_per_pt(grid.as_ref().map(|g| g.beat_ms), full_len);
    let mut mpp = t
        .zoom
        .unwrap_or(default_mpp)
        .clamp(MIN_MS_PER_PT, MAX_MS_PER_PT);
    let pinching = ui.input(|i| i.multi_touch().is_some());
    let pinch = ui.input(|i| i.zoom_delta());
    if (pinch - 1.0).abs() > f32::EPSILON && (pinching || ui.rect_contains_pointer(body)) {
        mpp = (mpp / pinch).clamp(MIN_MS_PER_PT, MAX_MS_PER_PT);
        t.zoom = Some(mpp);
    }

    // four timelines across: the waveform, V1Z's cues, the cuts' cues, and
    // the lights' cues beside them (three cue lanes, or two when the lights
    // lane is off: the other lanes take its room)
    let cross = ax.cross();
    let split = (cross * 0.40).round();
    let (wc0, wc1) = (0.0, split - 1.0);
    let (cc0, cc1) = (split + 1.0, cross);
    // the cue lanes share what the waveform leaves
    let lanes = usize::from(model.lights) + 2;
    let lane_w = ((cc1 - cc0) - (lanes as f32 - 1.0)) / lanes as f32;
    let vc = (cc0, cc0 + lane_w - 1.0);
    let kc = (
        cc0 + lane_w + 1.0,
        if lanes == 2 { cc1 } else { cc0 + 2.0 * lane_w },
    );
    let lc = (lanes == 3).then_some((cc0 + 2.0 * lane_w + 2.0, cc1));
    let wave_rect = ax.span((0.0, len), (wc0, wc1));
    let cue_rect = ax.span((0.0, len), (cc0, cc1));

    // touches on the lanes: drag scrubs the view, tap/long-press drops a cue
    let wave = ui.interact(
        wave_rect,
        Id::unique("tracker-wave"),
        Sense::click_and_drag(),
    );
    let lane = ui.interact(
        cue_rect,
        Id::unique("tracker-cues"),
        Sense::click_and_drag(),
    );
    if t.live {
        t.view_ms = pos;
    }
    if !pinching {
        for r in [&wave, &lane] {
            let d = ax.along(r.drag_delta());
            if r.dragged() && d != 0.0 {
                t.live = false;
                t.view_ms -= f64::from(d * mpp);
            }
        }
    }
    if has_track {
        t.view_ms = t.view_ms.clamp(0.0, duration);
    }
    // the picture moves in whole device pixels, so nothing shimmers as it scrolls
    let px_ms = f64::from(mpp / ui.ctx().pixels_per_point().max(0.5));
    let view = (t.view_ms / px_ms).round() * px_ms;
    let head_t = (len * HEAD_AT).round();
    let to_t = |ms: f64| head_t + ((ms - view) / f64::from(mpp)) as f32;
    let to_ms = |pt: f32| view + f64::from((pt - head_t) * mpp);

    if let Some(grid) = grid.as_ref().filter(|_| !t.track.is_empty()) {
        let dropped = if lane.clicked() {
            lane.interact_pointer_pos()
        } else if wave.secondary_clicked() {
            wave.interact_pointer_pos()
        } else {
            None
        };
        if let Some(at) = dropped {
            let beat = grid.snap(to_ms(ax.t_of(at)), model.duration_ms);
            let c = if ax.vert {
                at.x - ax.rect.left()
            } else {
                at.y - ax.rect.top()
            };
            // the lane the finger is on says what kind of cue this is
            let action = if lane.clicked() && lc.is_some_and(|(l, _)| c >= l) {
                t.last_lights.clone()
            } else if lane.clicked() && c >= kc.0 {
                let cut = t.last_cut.clone().or_else(|| model.cuts.first().cloned());
                CueAction::Cut(cut.unwrap_or_default())
            } else {
                t.last_action.clone()
            };
            t.selected = t.add_cue(beat, action);
        } else if wave.clicked() {
            t.selected = None;
        }
    }

    // backgrounds: the track's extent is lit, outside it is void
    let (first_ms, last_ms) = (to_ms(0.0).max(0.0), to_ms(len));
    let last_ms = if has_track {
        last_ms.min(duration)
    } else {
        last_ms
    };
    if has_track && last_ms > first_ms {
        let ext = (to_t(first_ms), to_t(last_ms));
        p.rect_filled(ax.span(ext, (wc0, wc1)), 0.0, LANE);
        p.rect_filled(ax.span(ext, vc), 0.0, PANEL);
        p.rect_filled(ax.span(ext, kc), 0.0, PANEL);
        if let Some(lc) = lc {
            p.rect_filled(ax.span(ext, lc), 0.0, PANEL);
        }
        waveform(
            &p,
            ax,
            model,
            pos,
            (first_ms, last_ms),
            (wc0, wc1),
            mpp,
            &to_t,
        );
    } else if !has_track {
        p.text(
            wave_rect.center(),
            Align2::CENTER_CENTER,
            "NO TRACK",
            FontId::monospace(14.0),
            DIM,
        );
    }

    if let (Some(grid), true) = (grid.as_ref(), last_ms > first_ms) {
        grid_lines(&p, ax, grid, (first_ms, last_ms), (wc1, cross), mpp, &to_t);
    }

    // rekordbox cues: a line across the waveform and a flag with letter + name
    let flag_font = FontId::proportional(11.0);
    for c in &model.hot {
        let ct = to_t(f64::from(c.time_ms));
        if ct < -160.0 || ct > len + 2.0 {
            continue;
        }
        let color = parse_hex(&c.color).unwrap_or(if c.hot.is_empty() { RED } else { GREEN });
        p.rect_filled(ax.span((ct - 1.0, ct + 1.0), (wc0, wc1)), 0.0, color);
        let label = match (c.hot.is_empty(), c.name.is_empty()) {
            (true, true) => "cue".to_owned(),
            (false, true) => c.hot.clone(),
            (true, false) => c.name.clone(),
            (false, false) => format!("{} {}", c.hot, c.name),
        };
        let label = fit(&p, &label, &flag_font, 130.0);
        let size = p
            .layout_no_wrap(label.clone(), flag_font.clone(), color)
            .size();
        let flag = Rect::from_min_size(ax.pt(ct, wc0), vec2(size.x + 10.0, 17.0));
        p.rect_filled(flag, 0.0, color);
        p.text(
            flag.left_center() + vec2(5.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            flag_font.clone(),
            ink_on(color),
        );
    }

    // our cues
    if let Some(grid) = grid.as_ref() {
        // a cue on both lines runs across both lanes
        let mut scopes = vec![
            (Scope::V1z, vc),
            (Scope::Cuts, kc),
            (Scope::Both, (vc.0, kc.1)),
        ];
        if let Some(lc) = lc {
            scopes.push((Scope::Lights, lc));
        }
        for (cuts, lane_c) in scopes {
            chips(
                t,
                ui,
                &p,
                ax,
                grid,
                model.duration_ms,
                (cuts, lane_c),
                &to_t,
                &to_ms,
            );
        }
    }
    // each cue lane says what it is, at the end the track is coming from
    let mut labels = vec![("V1Z", vc, TEAL), ("CUTS", kc, ORANGE)];
    if let Some(lc) = lc {
        labels.push(("LIGHTS", lc, MAGENTA));
    }
    for (name, lane_c, color) in labels {
        let tag = if landscape {
            ax.pt(len - 6.0, lane_c.0 + 4.0)
        } else {
            ax.pt(len - 6.0, lane_c.0 + 6.0)
        };
        let align = if landscape {
            Align2::RIGHT_TOP
        } else {
            Align2::LEFT_BOTTOM
        };
        p.text(tag, align, name, FontId::monospace(11.0), scale(color, 0.8));
    }

    // the playhead
    let pt = to_t(pos);
    if (-4.0..=len + 4.0).contains(&pt) {
        p.rect_filled(
            ax.span((pt - 3.0, pt + 3.0), (0.0, cross)),
            0.0,
            Color32::from_rgba_unmultiplied(0xff, 0x45, 0x3a, 70),
        );
        p.rect_filled(
            ax.span((pt - 1.0, pt + 1.0), (0.0, cross)),
            0.0,
            Color32::WHITE,
        );
        let mut label = logic::clock(pos);
        if let Some(g) = grid.as_ref() {
            let (bar, beat) = Grid::bar_of(g.beat_at(pos).floor().max(1.0) as u32);
            label = format!("{label}  {bar}.{beat}");
        }
        let font = FontId::monospace(12.0);
        let size = p.layout_no_wrap(label.clone(), font.clone(), TEXT).size();
        // on the past side of the line, at the far edge of the waveform
        let corner = ax.pt(pt - 3.0, wc1 - 3.0);
        let tag = Rect::from_min_max(corner - size - vec2(10.0, 6.0), corner);
        p.rect_filled(tag, 2.0, Color32::from_black_alpha(215));
        p.text(
            tag.center(),
            Align2::CENTER_CENTER,
            label,
            font,
            Color32::WHITE,
        );
    }

    // zoom and live, at the far end of the waveform lane
    let size = vec2(TOUCH, TOUCH);
    let live_size = vec2(TOUCH + 18.0, TOUCH);
    let (minus, plus, live) = if landscape {
        let y = wave_rect.top() + GAP;
        let live = Rect::from_min_size(pos2(wave_rect.right() - GAP - live_size.x, y), live_size);
        let plus = Rect::from_min_size(pos2(live.left() - GAP - TOUCH, y), size);
        let minus = Rect::from_min_size(pos2(plus.left() - GAP - TOUCH, y), size);
        (minus, plus, live)
    } else {
        let y = wave_rect.bottom() - GAP - TOUCH;
        let minus = Rect::from_min_size(pos2(wave_rect.left() + GAP, y), size);
        let plus = Rect::from_min_size(pos2(minus.right() + GAP, y), size);
        let live = Rect::from_min_size(pos2(plus.right() + GAP, y), live_size);
        (minus, plus, live)
    };
    // the track's delay: true the grid up against the waveform, 5 ms a tap
    if !t.track.is_empty() {
        let label_size = vec2(TOUCH + 34.0, TOUCH);
        let (less, label, more) = if landscape {
            let y = wave_rect.top() + GAP;
            let more = Rect::from_min_size(pos2(minus.left() - GAP * 3.0 - TOUCH, y), size);
            let label = Rect::from_min_size(pos2(more.left() - label_size.x, y), label_size);
            let less = Rect::from_min_size(pos2(label.left() - TOUCH, y), size);
            (less, label, more)
        } else {
            let y = minus.top() - GAP - TOUCH;
            let less = Rect::from_min_size(pos2(wave_rect.left() + GAP, y), size);
            let label = Rect::from_min_size(pos2(less.right(), y), label_size);
            let more = Rect::from_min_size(pos2(label.right(), y), size);
            (less, label, more)
        };
        if body.contains_rect(less.union(more)) {
            if button(ui, less, "tracker-delay-less", "−", Look::Glass, 22.0) {
                t.nudge_delay(-5);
            }
            if button(ui, more, "tracker-delay-more", "+", Look::Glass, 22.0) {
                t.nudge_delay(5);
            }
            p.rect_filled(label, 2.0, Color32::from_black_alpha(190));
            p.text(
                label.center(),
                Align2::CENTER_CENTER,
                format!("{:+} ms", t.delay_ms()),
                FontId::monospace(12.0),
                if t.delay_ms() == 0 {
                    DIM
                } else {
                    Color32::WHITE
                },
            );
        }
    }
    // a live input's tempo: nudge it, or tap it in
    if model.live {
        let label_size = vec2(TOUCH + 34.0, TOUCH);
        let rows = if t.track.is_empty() { 1.0 } else { 2.0 };
        let (less, label, more, tap) = if landscape {
            let y = wave_rect.top() + GAP + (rows - 1.0) * (TOUCH + GAP);
            let tap = Rect::from_min_size(
                pos2(minus.left() - GAP * 3.0 - TOUCH * 1.4, y),
                vec2(TOUCH * 1.4, TOUCH),
            );
            let more = Rect::from_min_size(pos2(tap.left() - GAP - TOUCH, y), size);
            let label = Rect::from_min_size(pos2(more.left() - label_size.x, y), label_size);
            let less = Rect::from_min_size(pos2(label.left() - TOUCH, y), size);
            (less, label, more, tap)
        } else {
            let y = minus.top() - rows * (GAP + TOUCH);
            let less = Rect::from_min_size(pos2(wave_rect.left() + GAP, y), size);
            let label = Rect::from_min_size(pos2(less.right(), y), label_size);
            let more = Rect::from_min_size(pos2(label.right(), y), size);
            let tap = Rect::from_min_size(pos2(more.right() + GAP, y), vec2(TOUCH * 1.4, TOUCH));
            (less, label, more, tap)
        };
        if body.contains_rect(less.union(tap)) {
            let mut press = |key: &str| out.push(Intent::Set(key.into(), Setting::Press));
            if button(ui, less, "tracker-bpm-less", "−", Look::Glass, 22.0) {
                press("live.slower");
            }
            if button(ui, more, "tracker-bpm-more", "+", Look::Glass, 22.0) {
                press("live.faster");
            }
            if button(ui, tap, "tracker-bpm-tap", "TAP", Look::Glass, 13.0) {
                press("live.tap");
            }
            p.rect_filled(label, 2.0, Color32::from_black_alpha(190));
            p.text(
                label.center(),
                Align2::CENTER_CENTER,
                format!("{:.1} bpm", model.bpm),
                FontId::monospace(12.0),
                Color32::WHITE,
            );
        }
    }
    if body.contains_rect(minus.union(live)) {
        if button(ui, minus, "tracker-zoom-out", "−", Look::Glass, 22.0) {
            t.zoom = Some((mpp * 1.5).clamp(MIN_MS_PER_PT, MAX_MS_PER_PT));
        }
        if button(ui, plus, "tracker-zoom-in", "+", Look::Glass, 22.0) {
            t.zoom = Some((mpp / 1.5).clamp(MIN_MS_PER_PT, MAX_MS_PER_PT));
        }
        let look = if t.live { Look::GlassOn } else { Look::Call };
        if button(ui, live, "tracker-live", "LIVE", look, 13.0) {
            t.live = !t.live;
        }
    }
}

/// The three bands mirrored around the lane's center, colored as DEADCA7
/// colors them: at most one rect per band per pixel along time, in buckets
/// fixed to track time so they do not shimmer.
#[allow(clippy::too_many_arguments)]
fn waveform(
    p: &Painter,
    ax: Axis,
    model: &Model,
    pos: f64,
    (first_ms, last_ms): (f64, f64),
    (c0, c1): (f32, f32),
    mpp: f32,
    to_t: &dyn Fn(f64) -> f32,
) {
    // the detailed waveform once the deck has sent it, the preview until then
    let columns = if model.detail.is_empty() {
        &model.columns
    } else {
        &model.detail
    };
    let n = columns.len();
    if n == 0 {
        return;
    }
    let col_ms = f64::from(model.duration_ms) / n as f64;
    // buckets are whole device pixels wide and fixed to track time: each
    // column of pixels shows the same slice of the track on every frame
    let px_ms = f64::from(mpp / p.ctx().pixels_per_point().max(0.5));
    let bucket_ms = px_ms * (col_ms / px_ms).floor().max(1.0);
    let k0 = (first_ms / bucket_ms).floor().max(0.0) as usize;
    let k1 = ((last_ms.min(f64::from(model.duration_ms)) / bucket_ms).ceil()).max(0.0) as usize;
    let peaks = logic::band_peaks(columns);
    let blue = logic::is_blue(columns);
    let mid = (c0 + c1) / 2.0;
    let half = (c1 - c0) / 2.0 - 3.0;
    // one mesh a band, the low at the back and the high in front
    let mut meshes = [Mesh::default(), Mesh::default(), Mesh::default()];
    for k in k0..k1 {
        let a = ((k as f64 * bucket_ms / col_ms) as usize).min(n - 1);
        let b = (((k + 1) as f64 * bucket_ms / col_ms).ceil() as usize).clamp(a + 1, n);
        let heights = if blue {
            [logic::blue_height(&columns[a..b], peaks), 0.0, 0.0]
        } else {
            logic::band_heights(&columns[a..b], peaks)
        };
        let start = k as f64 * bucket_ms;
        // what has played is dimmed
        let dim = if start + bucket_ms / 2.0 < pos { 3 } else { 1 };
        let along = (to_t(start), to_t(start + bucket_ms));
        for (band, mesh) in meshes.iter_mut().enumerate() {
            if heights[band] <= 0.0 {
                continue;
            }
            let [r, g, b] = logic::BAND_COLORS[band].map(|v| v / dim);
            let h = (heights[band] * half).max(0.5);
            mesh.add_colored_rect(ax.span(along, (mid - h, mid + h)), Color32::from_rgb(r, g, b));
        }
    }
    for mesh in meshes {
        p.add(Shape::mesh(mesh));
    }
}

/// A faint line each beat, stronger each bar, strongest and numbered every 4 bars.
fn grid_lines(
    p: &Painter,
    ax: Axis,
    grid: &Grid,
    (first_ms, last_ms): (f64, f64),
    (label_c, cross): (f32, f32),
    mpp: f32,
    to_t: &dyn Fn(f64) -> f32,
) {
    let beat_pt = (grid.beat_ms / f64::from(mpp)) as f32;
    // when zoomed far out, thin the numbered lines so they stay apart
    let mut stride = 1_u32;
    while beat_pt * 16.0 * (stride as f32) < 26.0 && stride < 64 {
        stride *= 2;
    }
    let b0 = grid.beat_at(first_ms).ceil().max(1.0) as u32;
    let b1 = grid.beat_at(last_ms).floor().max(0.0) as u32;
    let font = FontId::monospace(10.0);
    for beat in b0..=b1 {
        let (bar, in_bar) = Grid::bar_of(beat);
        let phrase = (beat - 1) % 16 == 0;
        let alpha = if phrase {
            if ((beat - 1) / 16) % stride != 0 {
                continue;
            }
            120
        } else if in_bar == 1 {
            if beat_pt * 4.0 < 6.0 {
                continue;
            }
            46
        } else {
            if beat_pt < 6.0 {
                continue;
            }
            16
        };
        let bt = to_t(grid.time_of(beat)).round();
        p.line_segment(
            [ax.pt(bt, 0.0), ax.pt(bt, cross)],
            Stroke::new(1.0, Color32::from_white_alpha(alpha)),
        );
        if phrase {
            // just past the line, at the far edge of the waveform
            let (at, align) = if ax.vert {
                (ax.pt(bt + 2.0, label_c - 3.0), Align2::RIGHT_TOP)
            } else {
                (ax.pt(bt + 3.0, label_c - 2.0), Align2::LEFT_BOTTOM)
            };
            p.text(at, align, bar, font.clone(), STEEL);
        }
    }
}

/// The renderer cues: chips in the cue lane, cascading where they are close.
#[allow(clippy::too_many_arguments)]
fn chips(
    t: &mut Tracker,
    ui: &Ui,
    p: &Painter,
    ax: Axis,
    grid: &Grid,
    duration_ms: u32,
    (scope, (c0, c1)): (Scope, (f32, f32)),
    to_t: &dyn Fn(f64) -> f32,
    to_ms: &dyn Fn(f32) -> f64,
) {
    // a cue on both lines takes the whole width, so it reads as both
    let slots: usize = if scope == Scope::Both { 1 } else { 2 };
    let chip_len = if ax.vert { 40.0 } else { 116.0 };
    let len = ax.len();
    let mut order: Vec<Cue> = t
        .cues
        .iter()
        .filter(|c| c.scope() == scope)
        .cloned()
        .collect();
    order.sort_by_key(|c| (c.beat, c.id));
    let mut slot_end = [f32::MIN; 2];
    let font = FontId::proportional(12.0);
    for cue in order {
        let t0 = to_t(grid.time_of(cue.beat));
        let slot = (0..slots).find(|k| slot_end[*k] <= t0).unwrap_or_else(|| {
            (0..slots)
                .min_by(|a, b| slot_end[*a].total_cmp(&slot_end[*b]))
                .unwrap_or(0)
        });
        slot_end[slot] = t0 + chip_len + 2.0;
        if t0 > len || t0 + chip_len < 0.0 {
            continue;
        }
        let from = c0 + slot as f32 * ((c1 - c0) / slots as f32) + 2.0;
        // portrait: a chip runs to the lane's edge, later ones overlap it;
        // landscape: chips sit in rows
        let to = if ax.vert {
            c1 - 3.0
        } else {
            from + (c1 - c0) / slots as f32 - 4.0
        };
        let rect = ax.span((t0, t0 + chip_len), (from, to));
        let grow = ((TOUCH - rect.width()) / 2.0).max(0.0);
        let grow_y = ((TOUCH - rect.height()) / 2.0).max(0.0);
        let hit = rect.expand2(vec2(grow, grow_y)).intersect(ax.rect);
        let resp = ui.interact(
            hit,
            Id::unique(("tracker-chip", cue.id)),
            Sense::click_and_drag(),
        );
        if resp.drag_started() {
            if let Some(at) = resp.interact_pointer_pos() {
                t.drag = Some(ChipDrag {
                    id: cue.id,
                    grab: ax.t_of(at) - t0,
                });
            }
        }
        if resp.dragged() {
            if let (Some(drag), Some(at)) = (&t.drag, resp.interact_pointer_pos()) {
                if drag.id == cue.id {
                    let beat = grid.snap(to_ms(ax.t_of(at) - drag.grab), duration_ms);
                    if let Some(c) = t.cue_mut(cue.id) {
                        c.beat = beat;
                    }
                }
            }
        }
        if resp.drag_stopped() {
            t.drag = None;
            t.commit();
        }
        if resp.clicked() {
            t.selected = if t.selected == Some(cue.id) {
                None
            } else {
                Some(cue.id)
            };
        }

        let color = cue_color(&cue);
        let selected = t.selected == Some(cue.id);
        let held = resp.dragged() || resp.is_pointer_button_down_on();
        // the beat itself: a tick across the lane, then the chip after it
        p.rect_filled(ax.span((t0 - 1.0, t0 + 1.0), (c0, c1)), 0.0, color);
        let fill = if selected {
            color
        } else {
            scale(color, if held { 0.6 } else { 0.38 })
        };
        p.rect_filled(rect, 3.0, fill);
        let outline = if selected {
            Stroke::new(2.0, Color32::WHITE)
        } else if cue.copilot {
            Stroke::new(1.5, Color32::from_rgb(0x9f, 0xff, 0xe8))
        } else {
            Stroke::new(1.0, color)
        };
        p.rect_stroke(rect, 3.0, outline, StrokeKind::Inside);
        if cue.copilot && !selected {
            // the co-pilot's own cues wear a double outline, so csquared can
            // tell them apart from the cues they placed themselves
            p.rect_stroke(
                rect.shrink(2.5),
                2.0,
                Stroke::new(1.0, outline.color),
                StrokeKind::Inside,
            );
        }
        let label = fit(p, &cue.label(), &font, rect.width() - 12.0);
        let ink = if selected {
            ink_on(color)
        } else {
            Color32::WHITE
        };
        p.text(
            rect.left_center() + vec2(7.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            font.clone(),
            ink,
        );
    }
}

// ---------------------------------------------------------------- drawer

/// The drawer's pages.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    /// Switches and levels.
    Mix,
    /// V1Z's scenes (the presets), by folder and picture.
    Scenes,
    /// The cuts, by picture.
    Cuts,
    /// The input in the lane (the microphone), when it has controls.
    Input,
    /// The code in the output's corner: what it opens, and its title.
    Qr,
    /// The stream: on or off, and what it is encoded as.
    Stream,
    /// The display the picture goes to: what it is doing, and its mode.
    Output,
    /// What the phone is plugged into and what the app does with it, to set
    /// up and to find the leg that is not there.
    Link,
    Debug,
}

/// A control of the CUTS page: the cut on air, the word the type cuts set,
/// and the transition the cut changes use.
fn cuts_control(c: &Control) -> bool {
    c.key == "cut"
        || c.key.starts_with("cut.text")
        || c.key.starts_with("cut.transition")
        || c.key.starts_with("cut.length")
}

/// A lane's own buttons, the same for the scenes and the cuts: on air or
/// off, back, a random one, on, and whether the pilot changes it (CYCLE) or
/// leaves it (STAY). They stay at the top of the SCENES and the CUTS page
/// while the pictures scroll under them, and open the MIX page, where each
/// lane is a row under its name (RANDOM there is one button for both).
const SCENES_LANE: [&str; 5] = ["scene.on", "v1z.prev", "scene.random", "v1z.next", "scene.cycle"];
const CUTS_LANE: [&str; 5] = ["cut.on", "cut.prev", "cut.random", "cut.next", "cut.cycle"];

/// A control drawn only in a lane's row, never in a page's list. BLACKOUT is
/// the scenes' OFF by its older name: kept for a look and a remote's key.
fn row_only(c: &Control) -> bool {
    let key = c.key.as_str();
    SCENES_LANE.contains(&key) || CUTS_LANE.contains(&key) || key == "v1z.blackout"
}

/// A lane's row: the controls the host offers of `keys`, side by side in `at`.
fn lane_row(ui: &mut Ui, at: Rect, keys: &[&str], model: &Model, out: &mut Vec<Intent>) {
    let row: Vec<&Control> = keys
        .iter()
        .filter_map(|key| model.controls.iter().find(|c| c.key == *key))
        .collect();
    let n = row.len().max(1) as f32;
    let bw = (at.width() - GAP * (n - 1.0)) / n;
    for (j, c) in row.iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(at.left() + j as f32 * (bw + GAP), at.top()),
            vec2(bw, at.height()),
        );
        let (look, next) = match c.value {
            Setting::On(true) => (Look::On, Setting::On(false)),
            Setting::On(false) => (Look::Plain, Setting::On(true)),
            _ => (Look::Call, Setting::Press),
        };
        if button(ui, cell, ("tracker-lane", &c.key), &c.label, look, 12.0) {
            out.push(Intent::Set(c.key.clone(), next));
        }
    }
}

/// Whether a control is shown on a page of the drawer.
fn on_tab(tab: Tab, c: &Control) -> bool {
    if row_only(c) {
        return false;
    }
    match tab {
        Tab::Mix => {
            !input_control(c)
                && !cuts_control(c)
                && !qr_control(c)
                && !stream_control(c)
                && !output_control(c)
                && !c.key.starts_with("debug.")
                && !c.key.starts_with("link.")
        }
        Tab::Stream => stream_control(c),
        Tab::Output => output_control(c),
        Tab::Link => c.key.starts_with("link."),
        Tab::Debug => c.key.starts_with("debug."),
        Tab::Cuts => cuts_control(c),
        Tab::Input => input_control(c),
        Tab::Qr => qr_control(c),
        Tab::Scenes => false,
    }
}

/// A control of the QR page: the corner code's mode, link and title.
/// A control of the stream: what it is encoded as.
fn stream_control(c: &Control) -> bool {
    c.key == "stream" || c.key.starts_with("stream.")
}

/// A control of the output: the display the picture goes to (`output.`).
fn output_control(c: &Control) -> bool {
    c.key.starts_with("output.")
}

fn qr_control(c: &Control) -> bool {
    c.key == "qr" || c.key.starts_with("qr.")
}

/// A control of what comes in: the DEVICE deck in the lane (the host names
/// those `mic.`, `live.` or `device.`), the networks the phone is on (`net.`),
/// and the deadstream sync (`sync.`).
fn input_control(c: &Control) -> bool {
    c.key.starts_with("mic.")
        || c.key.starts_with("live.")
        || c.key.starts_with("device.")
        || c.key.starts_with("net.")
        || c.key.starts_with("sync.")
}

/// The folder a scene is in: "" at the top.
fn scene_dir(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The renderer's controls: switches first, then levels and choices.
fn drawer_ui(
    t: &mut Tracker,
    ui: &mut Ui,
    rect: Rect,
    landscape: bool,
    model: &Model,
    out: &mut Vec<Intent>,
) {
    const PER: usize = 3;
    let mut visible: HashSet<String> = HashSet::new();
    ui.interact(
        rect,
        Id::unique("tracker-drawer-bg"),
        Sense::click_and_drag(),
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, PANEL);
    let edge = if landscape {
        Rect::from_min_size(rect.min, vec2(2.0, rect.height()))
    } else {
        Rect::from_min_size(rect.min, vec2(rect.width(), 2.0))
    };
    p.rect_filled(edge, 0.0, TEAL);
    let inner = rect.shrink(8.0);
    let has_input = model.controls.iter().any(input_control);
    let has_output = model.controls.iter().any(output_control);
    if (t.tab == Tab::Input && !has_input) || (t.tab == Tab::Output && !has_output) {
        t.tab = Tab::Mix;
    }
    let tabs = [
        (Tab::Mix, "MIX"),
        (Tab::Scenes, "SCENES"),
        (Tab::Cuts, "CUTS"),
        (Tab::Input, "INPUT"),
        (Tab::Qr, "QR"),
        (Tab::Stream, "STREAM"),
        (Tab::Output, "OUTPUT"),
        (Tab::Link, "LINK"),
        (Tab::Debug, "DEBUG"),
    ];
    let tab_w = ((inner.width() - GAP * 8.0) / 9.0).min(110.0);
    // seven on a narrow phone: the widest name is 44 wide at 11, and is
    // drawn smaller sooner than cut short
    let tab_font = (11.0 * (tab_w - 6.0) / 52.0).clamp(7.0, 11.0);
    for (i, (tab, label)) in tabs.into_iter().enumerate() {
        if tab == Tab::Input && !has_input {
            continue;
        }
        // the page is there when the host has an output to say something of
        if tab == Tab::Output && !has_output {
            continue;
        }
        let at = Rect::from_min_size(
            pos2(inner.left() + i as f32 * (tab_w + GAP), inner.top()),
            vec2(tab_w, 34.0),
        );
        let look = if t.tab == tab { Look::On } else { Look::Plain };
        if button(ui, at, ("tracker-tab", label), label, look, tab_font) {
            t.tab = tab;
        }
    }
    let tab = t.tab;
    let mut nav = scene_nav(t, model);
    let mut wanted: Vec<String> = vec![];
    let set =
        |out: &mut Vec<Intent>, c: &Control, v: Setting| out.push(Intent::Set(c.key.clone(), v));
    // the lane's own row, fixed under the tabs while its pictures scroll
    let lane: &[&str] = match tab {
        Tab::Scenes => &SCENES_LANE,
        Tab::Cuts => &CUTS_LANE,
        _ => &[],
    };
    let offered = |key: &str| model.controls.iter().any(|c| c.key == key);
    let mut top = inner.top() + 34.0 + GAP;
    if lane.iter().any(|key| offered(key)) {
        let at = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), TOUCH));
        lane_row(ui, at, lane, model, out);
        top += TOUCH + GAP;
    }
    // with ON and OFF in the row, the cuts' pictures are the cuts alone
    let cut_off_in_row = tab == Tab::Cuts && offered("cut.on");
    let list = Rect::from_min_max(pos2(inner.left(), top), inner.max);
    ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
        ui.set_clip_rect(list);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        egui::ScrollArea::vertical()
            .id_salt("tracker-drawer-list")
            .auto_shrink(false)
            .show(ui, |ui| {
                let w = ui.available_width();
                let bw = (w - GAP * (PER as f32 - 1.0)) / PER as f32;
                let cell = |r: Rect, j: usize| {
                    Rect::from_min_size(r.min + vec2(j as f32 * (bw + GAP), 0.0), vec2(bw, TOUCH))
                };
                // MIX opens with the two lanes, a row each under its name: the
                // same buttons as their pages, less RANDOM (one for both, below)
                if tab == Tab::Mix {
                    for (name, keys) in [("SCENES", &SCENES_LANE), ("CUTS", &CUTS_LANE)] {
                        let keys: Vec<&str> =
                            keys.iter().copied().filter(|k| !k.ends_with(".random")).collect();
                        if !keys.iter().any(|key| model.controls.iter().any(|c| c.key == *key)) {
                            continue;
                        }
                        let (h, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
                        ui.painter().text(
                            h.left_bottom() + vec2(2.0, -4.0),
                            Align2::LEFT_BOTTOM,
                            name,
                            FontId::monospace(11.0),
                            DIM,
                        );
                        let (r, _) = ui.allocate_exact_size(vec2(w, TOUCH + GAP), Sense::hover());
                        lane_row(ui, Rect::from_min_size(r.min, vec2(w, TOUCH)), &keys, model, out);
                    }
                }
                // what to do now comes first, then the switches
                let switches: Vec<&Control> = model
                    .controls
                    .iter()
                    .filter(|c| on_tab(tab, c))
                    .filter(|c| matches!(c.value, Setting::Press))
                    .chain(
                        model
                            .controls
                            .iter()
                            .filter(|c| on_tab(tab, c))
                            .filter(|c| matches!(c.value, Setting::On(_))),
                    )
                    .collect();
                for row in switches.chunks(PER) {
                    let (r, _) = ui.allocate_exact_size(vec2(w, TOUCH + GAP), Sense::hover());
                    for (j, c) in row.iter().enumerate() {
                        let (on, next) = match c.value {
                            Setting::On(on) => (on, Setting::On(!on)),
                            _ => (false, Setting::Press),
                        };
                        let look = match (&c.value, on) {
                            (Setting::Press, _) => Look::Call,
                            (_, true) => Look::On,
                            _ => Look::Plain,
                        };
                        if button(
                            ui,
                            cell(r, j),
                            ("tracker-switch", &c.key),
                            &c.label,
                            look,
                            12.0,
                        ) {
                            set(out, c, next);
                        }
                    }
                }
                // the cuts have a page of their own, the scenes another; on the
                // cuts' page the word comes before the pictures
                let mut listed: Vec<&Control> =
                    model.controls.iter().filter(|c| on_tab(tab, c)).collect();
                listed.sort_by_key(|c| c.key == "cut");
                for c in listed {
                    match &c.value {
                        Setting::On(_) | Setting::Press => {}
                        Setting::Level(v) => {
                            let (r, _) =
                                ui.allocate_exact_size(vec2(w, TOUCH + GAP), Sense::hover());
                            let bar = Rect::from_min_size(r.min, vec2(w, TOUCH));
                            let resp = ui.interact(
                                bar,
                                Id::unique(("tracker-level", &c.key)),
                                Sense::click_and_drag(),
                            );
                            let mut v = v.clamp(0.0, 1.0);
                            // A slider is moved sideways. A drag that sets out
                            // up or down is the drawer's scroll, so a page of
                            // nothing but sliders can still be scrolled; which
                            // it is is settled once, SLOP into the drag.
                            const SLOP: f32 = 6.0;
                            let mine = Id::unique(("tracker-level-axis", &c.key));
                            if resp.drag_started() {
                                ui.data_mut(|d| d.remove::<bool>(mine));
                            }
                            let mut sideways = ui.data(|d| d.get_temp::<bool>(mine));
                            if resp.dragged() && sideways.is_none() {
                                let from = ui.input(|i| i.pointer.press_origin());
                                if let (Some(from), Some(at)) = (from, resp.interact_pointer_pos())
                                {
                                    let moved = at - from;
                                    if moved.length() > SLOP {
                                        let is = moved.x.abs() >= moved.y.abs();
                                        ui.data_mut(|d| d.insert_temp(mine, is));
                                        sideways = Some(is);
                                    }
                                }
                            }
                            if resp.dragged() && sideways == Some(false) {
                                ui.scroll_with_delta(vec2(0.0, resp.drag_delta().y));
                            }
                            let held = resp.clicked() || (resp.dragged() && sideways == Some(true));
                            if let (true, Some(at)) = (held, resp.interact_pointer_pos()) {
                                let to = ((at.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                                if (to - v).abs() > 0.004 {
                                    v = to;
                                    set(out, c, Setting::Level(to));
                                }
                            }
                            let p = ui.painter();
                            p.rect_filled(bar, 3.0, RAISED);
                            let fill =
                                Rect::from_min_size(bar.min, vec2(bar.width() * v, bar.height()));
                            p.rect_filled(fill, 3.0, scale(TEAL, 0.55));
                            p.rect_stroke(bar, 3.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
                            p.text(
                                bar.left_center() + vec2(12.0, 0.0),
                                Align2::LEFT_CENTER,
                                &c.label,
                                FontId::proportional(13.0),
                                Color32::WHITE,
                            );
                            // a tempo's label says its value itself
                            if !c.key.ends_with(".bpm") {
                                p.text(
                                    bar.right_center() - vec2(12.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    format!("{:.0}", v * 100.0),
                                    FontId::monospace(12.0),
                                    TEXT,
                                );
                            }
                        }
                        Setting::Pick(now) => {
                            let (h, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
                            ui.painter().text(
                                h.left_bottom() + vec2(2.0, -5.0),
                                Align2::LEFT_BOTTOM,
                                &c.label,
                                FontId::monospace(11.0),
                                DIM,
                            );
                            // the cuts are picked by their picture
                            if c.key == "cut" {
                                let names: Vec<&String> = c
                                    .options
                                    .iter()
                                    .filter(|o| !(cut_off_in_row && o.is_empty()))
                                    .collect();
                                let on = |o: &str| o == now;
                                if let Some(o) = tiles(
                                    t, ui, w, PER, &names, &on, ON_AIR, model, None, None, "cut",
                                ) {
                                    set(out, c, Setting::Pick(o));
                                }
                                continue;
                            }
                            for row in c.options.chunks(PER) {
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(w, TOUCH + GAP), Sense::hover());
                                for (j, o) in row.iter().enumerate() {
                                    let look = if o == now { Look::On } else { Look::Plain };
                                    let name = if o.is_empty() { "off" } else { o.as_str() };
                                    if button(
                                        ui,
                                        cell(r, j),
                                        ("tracker-pick", &c.key, o),
                                        name,
                                        look,
                                        12.0,
                                    ) {
                                        set(out, c, Setting::Pick(o.clone()));
                                    }
                                }
                            }
                        }
                        Setting::Code { side, dark } => {
                            // the caption, a line to a row, then the code on white
                            for line in c.label.lines() {
                                let (h, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
                                ui.painter().text(
                                    h.left_center() + vec2(2.0, 0.0),
                                    Align2::LEFT_CENTER,
                                    line,
                                    FontId::monospace(12.0),
                                    TEXT,
                                );
                            }
                            let n = usize::from(*side);
                            if n > 0 && dark.len() == n * n {
                                // whole pixels a module, a quiet zone of four
                                let px = ((w.min(300.0)) / (n as f32 + 8.0)).floor().max(1.0);
                                let size = px * (n as f32 + 8.0);
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(size, size), Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(r, 4.0, Color32::WHITE);
                                let o = r.min + vec2(px * 4.0, px * 4.0);
                                for y in 0..n {
                                    let mut x = 0;
                                    while x < n {
                                        if !dark[y * n + x] {
                                            x += 1;
                                            continue;
                                        }
                                        // a run of dark modules is one rect
                                        let from = x;
                                        while x < n && dark[y * n + x] {
                                            x += 1;
                                        }
                                        p.rect_filled(
                                            Rect::from_min_size(
                                                o + vec2(from as f32 * px, y as f32 * px),
                                                vec2((x - from) as f32 * px, px),
                                            ),
                                            0.0,
                                            Color32::BLACK,
                                        );
                                    }
                                }
                            }
                            ui.add_space(GAP);
                        }
                        Setting::Text(_) => {
                            if !t.keyboard {
                                continue;
                            }
                            let (h, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
                            ui.painter().text(
                                h.left_bottom() + vec2(2.0, -5.0),
                                Align2::LEFT_BOTTOM,
                                &c.label,
                                FontId::monospace(11.0),
                                DIM,
                            );
                            let typed = t.typing.entry(c.key.clone()).or_default();
                            let field = ui.add_sized(
                                vec2(w, TOUCH),
                                egui::TextEdit::singleline(typed)
                                    .hint_text("type it, then enter")
                                    .font(FontId::monospace(15.0))
                                    .char_limit(40),
                            );
                            let entered =
                                field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if entered && !typed.trim().is_empty() {
                                let line = std::mem::take(typed);
                                set(out, c, Setting::Text(line));
                            }
                            ui.add_space(GAP);
                        }
                        Setting::Stepper {
                            value,
                            min,
                            max,
                            step,
                        } => {
                            let (r, _) =
                                ui.allocate_exact_size(vec2(w, TOUCH + GAP), Sense::hover());
                            let row = Rect::from_min_size(r.min, vec2(w, TOUCH));
                            let minus = Rect::from_min_size(row.min, vec2(TOUCH, TOUCH));
                            let plus = Rect::from_min_size(
                                pos2(row.right() - TOUCH, row.top()),
                                vec2(TOUCH, TOUCH),
                            );
                            let mid = Rect::from_min_max(
                                pos2(minus.right(), row.top()),
                                pos2(plus.left(), row.bottom()),
                            );
                            if button(
                                ui,
                                minus,
                                ("tracker-stepper-", &c.key),
                                "−",
                                Look::Glass,
                                22.0,
                            ) {
                                let value = value.saturating_sub(*step).max(*min);
                                set(
                                    out,
                                    c,
                                    Setting::Stepper {
                                        value,
                                        min: *min,
                                        max: *max,
                                        step: *step,
                                    },
                                );
                            }
                            if button(
                                ui,
                                plus,
                                ("tracker-stepper+", &c.key),
                                "+",
                                Look::Glass,
                                22.0,
                            ) {
                                let value = value.saturating_add(*step).min(*max);
                                set(
                                    out,
                                    c,
                                    Setting::Stepper {
                                        value,
                                        min: *min,
                                        max: *max,
                                        step: *step,
                                    },
                                );
                            }
                            let p = ui.painter();
                            p.rect_filled(mid, 3.0, RAISED);
                            p.rect_stroke(mid, 3.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
                            p.text(
                                mid.left_center() + vec2(12.0, 0.0),
                                Align2::LEFT_CENTER,
                                &c.label,
                                FontId::proportional(13.0),
                                Color32::WHITE,
                            );
                            p.text(
                                mid.right_center() - vec2(12.0, 0.0),
                                Align2::RIGHT_CENTER,
                                format!("{}", *value),
                                FontId::monospace(12.0),
                                TEXT,
                            );
                        }
                    }
                }
                if tab == Tab::Scenes {
                    let on = model.preset.clone();
                    if let Some(name) = scenes_browser(
                        t,
                        ui,
                        w,
                        PER,
                        model,
                        &mut nav,
                        &on,
                        ON_AIR,
                        &mut wanted,
                        &mut visible,
                    ) {
                        out.push(Intent::Fire(CueAction::Preset(name)));
                    }
                }
            });
    });
    scene_done(t, model, nav, wanted, visible, out);
}

// ----------------------------------------------------------------- sheet

/// Where the scenes browser is: every folder, the one chosen, whether it is open.
struct SceneNav {
    dirs: Vec<String>,
    dir: String,
    open: bool,
}

/// Every folder of scenes (found once per list), and where the browser stands.
fn scene_nav(t: &mut Tracker, model: &Model) -> SceneNav {
    if t.scene_dirs.0 != model.presets.len() {
        let mut dirs: Vec<String> = model
            .presets
            .iter()
            .map(|n| scene_dir(n).to_owned())
            .collect();
        dirs.sort();
        dirs.dedup();
        t.scene_dirs = (model.presets.len(), dirs);
        if !t.scene_dirs.1.contains(&t.scene_dir) {
            t.scene_dir = scene_dir(&model.preset).to_owned();
        }
    }
    SceneNav {
        dirs: t.scene_dirs.1.clone(),
        dir: t.scene_dir.clone(),
        open: t.scene_open,
    }
}

/// Keep where the browser stands, and ask for the pictures it lacked.
fn scene_done(
    t: &mut Tracker,
    model: &Model,
    nav: SceneNav,
    wanted: Vec<String>,
    visible: HashSet<String>,
    out: &mut Vec<Intent>,
) {
    t.scene_dir = nav.dir;
    t.scene_open = nav.open;
    // One coherent, bounded cache of scene textures: let go of scenes off
    // screen only (and never a cut), so what is on screen stays up and is
    // never re-uploaded. An evicted name is asked for again when it returns.
    let held = t
        .thumbs
        .keys()
        .filter(|n| !model.cuts.iter().any(|c| c == *n))
        .count();
    if held > SCENE_THUMBS {
        let off: Vec<String> = t
            .thumbs
            .keys()
            .filter(|n| !model.cuts.iter().any(|c| c == *n) && !visible.contains(*n))
            .cloned()
            .collect();
        for n in off.into_iter().take(held - SCENE_THUMBS) {
            t.thumbs.remove(&n);
        }
        // more scenes on screen than the bound (it does not happen, but be
        // sure the cache stays bounded)
        let still = t
            .thumbs
            .keys()
            .filter(|n| !model.cuts.iter().any(|c| c == *n))
            .count();
        if still > SCENE_THUMBS {
            let extra: Vec<String> = t
                .thumbs
                .keys()
                .filter(|n| !model.cuts.iter().any(|c| c == *n))
                .take(still - SCENE_THUMBS)
                .cloned()
                .collect();
            for n in extra {
                t.thumbs.remove(&n);
            }
        }
    }
    if !wanted.is_empty() {
        out.push(Intent::Thumbs(wanted));
    }
}

/// Picture tiles, `per` a row: returns the name tapped. A name with no
/// picture goes on `wanted`, when someone can send it; every name drawn goes
/// on `visible`, when the caller bounds a cache by what is on screen.
#[allow(clippy::too_many_arguments)]
fn tiles(
    t: &mut Tracker,
    ui: &mut Ui,
    w: f32,
    per: usize,
    names: &[&String],
    on: &dyn Fn(&str) -> bool,
    lit: Color32,
    model: &Model,
    mut wanted: Option<&mut Vec<String>>,
    mut visible: Option<&mut HashSet<String>>,
    salt: &'static str,
) -> Option<String> {
    let mut picked = None;
    let tile = (w - GAP * (per as f32 - 1.0)) / per as f32;
    let tall = tile * 9.0 / 16.0 + 18.0;
    for row in names.chunks(per) {
        let (r, _) = ui.allocate_exact_size(vec2(w, tall + GAP), Sense::hover());
        if !ui.is_rect_visible(r) {
            continue;
        }
        for (j, name) in row.iter().enumerate() {
            let at = Rect::from_min_size(
                pos2(r.left() + j as f32 * (tile + GAP), r.top()),
                vec2(tile, tall),
            );
            let hit = ui.interact(
                at,
                Id::unique(("tracker-tile", salt, *name)),
                Sense::click(),
            );
            if hit.clicked() {
                picked = Some((*name).clone());
            }
            let p = ui.painter();
            p.rect_filled(at, 2.0, Color32::from_rgb(2, 3, 4));
            let pic = Rect::from_min_size(at.min, vec2(tile, tile * 9.0 / 16.0));
            if let Some(visible) = visible.as_deref_mut() {
                visible.insert((*name).clone());
            }
            match thumb_texture(t, ui, model, name) {
                Some(tex) => {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    p.image(tex, pic, uv, Color32::WHITE);
                }
                None => {
                    if let Some(wanted) = wanted.as_deref_mut() {
                        if !name.is_empty() {
                            wanted.push((*name).clone());
                        }
                    }
                }
            }
            let font = FontId::proportional(10.0);
            let label = match name.rsplit('/').next() {
                Some("") | None => "off",
                Some(last) => last,
            };
            // the chosen tile is lit: its name on a strip of the colour, and
            // a heavy edge of it
            let chosen = on(name);
            if chosen {
                let strip = Rect::from_min_max(pos2(at.left(), pic.bottom()), at.max);
                p.rect_filled(strip, 0.0, lit);
            }
            p.text(
                pos2(at.left() + 3.0, at.bottom() - 9.0),
                Align2::LEFT_CENTER,
                fit(p, label, &font, tile - 6.0),
                font,
                if chosen { ink_on(lit) } else { Color32::WHITE },
            );
            let edge = if chosen {
                Stroke::new(3.0, lit)
            } else {
                Stroke::new(1.0, LINE)
            };
            p.rect_stroke(at, 2.0, edge, StrokeKind::Inside);
        }
    }
    picked
}

/// The scenes: their folders, or the open folder's scenes by picture.
/// Returns the scene tapped.
#[allow(clippy::too_many_arguments)]
fn scenes_browser(
    t: &mut Tracker,
    ui: &mut Ui,
    w: f32,
    per: usize,
    model: &Model,
    nav: &mut SceneNav,
    on: &str,
    lit: Color32,
    wanted: &mut Vec<String>,
    visible: &mut HashSet<String>,
) -> Option<String> {
    let chips = |ui: &mut Ui, names: &[(String, String)], on: &str, per: usize| {
        let mut picked = None;
        let cw = (w - GAP * (per as f32 - 1.0)) / per as f32;
        for row in names.chunks(per) {
            let (r, _) = ui.allocate_exact_size(vec2(w, 36.0 + GAP), Sense::hover());
            for (j, (path, label)) in row.iter().enumerate() {
                let at = Rect::from_min_size(
                    pos2(r.left() + j as f32 * (cw + GAP), r.top()),
                    vec2(cw, 36.0),
                );
                let look = if path == on { Look::On } else { Look::Plain };
                let font = FontId::proportional(11.0);
                let text = fit(ui.painter(), label, &font, cw - 10.0);
                if button(ui, at, ("tracker-scene-dir", path), &text, look, 11.0) {
                    picked = Some(path.clone());
                }
            }
        }
        picked
    };
    // a folder is open on its scenes, or the folders show: the top ones,
    // then those inside the one chosen
    let top = nav.dir.split('/').next().unwrap_or("").to_owned();
    if nav.open {
        let (r, _) = ui.allocate_exact_size(vec2(w, 36.0 + GAP), Sense::hover());
        let at = Rect::from_min_size(r.min, vec2(w, 36.0));
        let font = FontId::proportional(12.0);
        let name = if nav.dir.is_empty() { "top" } else { &nav.dir };
        let text = fit(ui.painter(), &format!("<  {name}"), &font, w - 12.0);
        if button(ui, at, "tracker-scene-up", &text, Look::Plain, 12.0) {
            nav.open = false;
        }
    } else {
        let mut tops: Vec<(String, String)> = nav
            .dirs
            .iter()
            .map(|d| d.split('/').next().unwrap_or("").to_owned())
            .map(|d| (d.clone(), if d.is_empty() { "top".into() } else { d }))
            .collect();
        tops.dedup();
        if let Some(to) = chips(ui, &tops, &top, 4) {
            // a folder that holds scenes itself opens; else its folders show
            nav.open = nav.dirs.contains(&to)
                && !nav.dirs.iter().any(|d| d.starts_with(&format!("{to}/")));
            nav.dir = to;
        }
        let top = nav.dir.split('/').next().unwrap_or("").to_owned();
        let subs: Vec<(String, String)> = nav
            .dirs
            .iter()
            .filter(|d| !top.is_empty() && d.starts_with(&format!("{top}/")))
            .map(|d| (d.clone(), d[top.len() + 1..].to_owned()))
            .collect();
        if !subs.is_empty() {
            ui.allocate_exact_size(vec2(w, GAP), Sense::hover());
            if let Some(to) = chips(ui, &subs, &nav.dir, 3) {
                nav.dir = to;
                nav.open = true;
            }
        }
    }
    ui.allocate_exact_size(vec2(w, GAP), Sense::hover());
    let here: Vec<&String> = model
        .presets
        .iter()
        .filter(|n| nav.open && scene_dir(n) == nav.dir)
        .collect();
    let chosen = |name: &str| name == on;
    tiles(
        t,
        ui,
        w,
        per,
        &here,
        &chosen,
        lit,
        model,
        Some(wanted),
        Some(visible),
        "scene",
    )
}

/// The drawer's frame, drawn over it and what is beside it: a grip on its
/// free edge that resizes it, and an X box outside its corner that closes it.
/// Returns true when it is to close.
fn drawer_frame(t: &mut Tracker, ui: &Ui, rect: Rect, rest: Rect, landscape: bool) -> bool {
    let x = if landscape {
        Rect::from_min_size(
            pos2(rect.left() - TOUCH, rect.top() + GAP),
            vec2(TOUCH, TOUCH),
        )
    } else {
        Rect::from_min_size(
            pos2(rect.right() - TOUCH - GAP, rect.top() - TOUCH),
            vec2(TOUCH, TOUCH),
        )
    };
    let grip = if landscape {
        Rect::from_min_max(
            pos2(rect.left() - 12.0, x.bottom() + GAP),
            pos2(rect.left() + 12.0, rect.bottom()),
        )
    } else {
        Rect::from_min_max(
            pos2(rect.left(), rect.top() - 14.0),
            pos2(x.left() - GAP, rect.top() + 10.0),
        )
    };
    let drag = ui.interact(grip, Id::unique("tracker-drawer-grip"), Sense::drag());
    if drag.dragged() {
        let i = usize::from(landscape);
        let (by, whole) = if landscape {
            (-drag.drag_delta().x, rest.width())
        } else {
            (-drag.drag_delta().y, rest.height())
        };
        t.drawer_size[i] = (t.drawer_size[i] + by / whole.max(1.0)).clamp(0.2, 0.9);
    }
    let p = ui.painter();
    let bar = if landscape {
        Rect::from_center_size(pos2(rect.left(), rect.center().y), vec2(4.0, 44.0))
    } else {
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 1.0), vec2(44.0, 4.0))
    };
    p.rect_filled(bar.expand(2.0), 3.0, PANEL);
    p.rect_filled(bar, 2.0, if drag.dragged() { Color32::WHITE } else { DIM });
    button(ui, x, "tracker-drawer-x", "X", Look::Glass, 18.0)
}

/// Upload a picture the model holds, once: the tracker keeps the texture and
/// never re-uploads what it holds. `None` when the model has no picture.
fn thumb_texture(t: &mut Tracker, ui: &Ui, model: &Model, name: &str) -> Option<TextureId> {
    if let Some(tex) = t.thumbs.get(name) {
        return Some(tex.id());
    }
    let th = model.thumbs.iter().find(|t| t.name == name)?;
    if th.rgba.len() != th.size[0] * th.size[1] * 4 {
        return None;
    }
    let image = egui::ColorImage::from_rgba_unmultiplied(th.size, &th.rgba);
    let handle = ui
        .ctx()
        .load_texture(format!("cut-{name}"), image, egui::TextureOptions::LINEAR);
    let id = handle.id();
    t.thumbs.insert(name.to_owned(), handle);
    Some(id)
}

#[derive(Clone)]
enum Act {
    Set(CueAction),
    Scope(Scope),
    Transition,
    Delete,
}

/// A cue's sheet: one line of buttons (which line the cue is on, the quick
/// choices, delete), then the choices by picture. Moving a cue is done in the
/// lane, by dragging it.
fn sheet_ui(
    t: &mut Tracker,
    ui: &mut Ui,
    rect: Rect,
    landscape: bool,
    cue: &Cue,
    model: &Model,
    out: &mut Vec<Intent>,
) {
    const PER: usize = 3;
    const LINE_H: f32 = 40.0;
    // swallow touches so nothing under the sheet reacts
    ui.interact(rect, Id::unique("tracker-sheet"), Sense::click_and_drag());
    let mut visible: HashSet<String> = HashSet::new();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, PANEL);
    let (color, scope) = (cue_color(cue), cue.scope());
    let edge = if landscape {
        Rect::from_min_size(rect.min, vec2(2.0, rect.height()))
    } else {
        Rect::from_min_size(rect.min, vec2(rect.width(), 2.0))
    };
    p.rect_filled(edge, 0.0, color);
    let inner = rect.shrink(8.0);

    let line: Vec<(&'static str, Act)> = if scope == Scope::Lights {
        // a lights cue can move to another line, or be deleted
        vec![
            ("V1Z", Act::Scope(Scope::V1z)),
            ("CUTS", Act::Scope(Scope::Cuts)),
            ("BOTH", Act::Scope(Scope::Both)),
            ("DEL", Act::Delete),
        ]
    } else {
        let mut line = vec![
            ("V1Z", Act::Scope(Scope::V1z)),
            ("CUTS", Act::Scope(Scope::Cuts)),
            ("BOTH", Act::Scope(Scope::Both)),
        ];
        // the lights lane is only on offer while it is on
        if model.lights {
            line.push(("LIGHTS", Act::Scope(Scope::Lights)));
        }
        if scope == Scope::Cuts {
            line.push(("OFF", Act::Set(CueAction::Cut(String::new()))));
        } else {
            line.extend([
                ("NEXT", Act::Set(CueAction::PresetNext)),
                ("RAND", Act::Set(CueAction::PresetRandom)),
                ("BLACK", Act::Set(CueAction::Blackout)),
            ]);
        }
        // a cue with a cut half carries its own transition, else the drawer's
        if matches!(scope, Scope::Cuts | Scope::Both) {
            line.push((transition_label(cue.transition), Act::Transition));
        }
        line.push(("DEL", Act::Delete));
        line
    };
    let mut hit: Option<Act> = None;
    let n = line.len() as f32;
    let bw = (inner.width() - GAP * (n - 1.0)) / n;
    for (j, (label, act)) in line.iter().enumerate() {
        let r = Rect::from_min_size(
            inner.min + vec2(j as f32 * (bw + GAP), 0.0),
            vec2(bw, LINE_H),
        );
        let look = match act {
            Act::Set(a) if *a == cue.action => Look::On,
            Act::Scope(s) if *s == scope => Look::On,
            Act::Transition if cue.transition.is_some() => Look::On,
            Act::Delete => Look::Danger,
            _ => Look::Plain,
        };
        if button(ui, r, ("tracker-sheet-btn", j), label, look, 11.0) {
            hit = Some(act.clone());
        }
    }

    // when the cue fires, the sheet's one caption
    const WHEN_H: f32 = 18.0;
    let (bar, beat) = Grid::bar_of(cue.beat.max(1));
    p.text(
        pos2(
            inner.left() + 2.0,
            inner.top() + LINE_H + GAP + WHEN_H / 2.0,
        ),
        Align2::LEFT_CENTER,
        format!("BAR {bar}.{beat}"),
        FontId::monospace(12.0),
        color,
    );
    let list = Rect::from_min_max(
        pos2(inner.left(), inner.top() + LINE_H + GAP + WHEN_H),
        inner.max,
    );
    if scope == Scope::Lights {
        // the lights lane's actions, as text buttons: no pictures
        let mut actions: Vec<(String, CueAction)> = vec![("NEXT LOOK".into(), CueAction::NextLook)];
        for n in 1..=6_u8 {
            actions.push((format!("LOOK {n} · {}", look_name(n)), CueAction::Look(n)));
        }
        actions.extend([
            ("STROBE ON".into(), CueAction::StrobeOn),
            ("STROBE OFF".into(), CueAction::StrobeOff),
            ("LIGHTS OFF".into(), CueAction::LightsOff),
            ("LIGHTS ON".into(), CueAction::LightsOn),
            ("FOLLOW".into(), CueAction::Follow),
        ]);
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical()
                .id_salt(("tracker-sheet-list", scope as u8))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let w = ui.available_width();
                    let per = 3;
                    let cw = (w - GAP * (per as f32 - 1.0)) / per as f32;
                    for row in actions.chunks(per) {
                        let (r, _) = ui.allocate_exact_size(vec2(w, TOUCH + GAP), Sense::hover());
                        for (j, (label, action)) in row.iter().enumerate() {
                            let at = Rect::from_min_size(
                                pos2(r.left() + j as f32 * (cw + GAP), r.top()),
                                vec2(cw, TOUCH),
                            );
                            let look = if *action == cue.action {
                                Look::On
                            } else {
                                Look::Plain
                            };
                            if button(ui, at, ("tracker-lights", label), label, look, 12.0) {
                                hit = Some(Act::Set(action.clone()));
                            }
                        }
                    }
                });
        });
    } else {
        let mut nav = scene_nav(t, model);
        let mut wanted: Vec<String> = vec![];
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical()
                .id_salt(("tracker-sheet-list", scope as u8))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let w = ui.available_width();
                    if scope != Scope::V1z {
                        let off = String::new();
                        let names: Vec<&String> = (scope == Scope::Both)
                            .then_some(&off)
                            .into_iter()
                            .chain(&model.cuts)
                            .collect();
                        let on = |name: &str| {
                            matches!(&cue.action, CueAction::Cut(c) if c == name)
                                || cue.cut.as_deref() == Some(name)
                        };
                        if let Some(name) = tiles(
                            t, ui, w, PER, &names, &on, color, model, None, None, "cue-cut",
                        ) {
                            hit = Some(Act::Set(CueAction::Cut(name)));
                        }
                    }
                    if scope != Scope::Cuts {
                        let on = match &cue.action {
                            CueAction::Preset(name) => name.clone(),
                            _ => String::new(),
                        };
                        if let Some(name) = scenes_browser(
                            t,
                            ui,
                            w,
                            PER,
                            model,
                            &mut nav,
                            &on,
                            color,
                            &mut wanted,
                            &mut visible,
                        ) {
                            hit = Some(Act::Set(CueAction::Preset(name)));
                        }
                    }
                });
        });
        scene_done(t, model, nav, wanted, visible, out);
    }

    match hit {
        Some(Act::Set(action)) => {
            match &action {
                CueAction::Cut(name) => t.last_cut = Some(name.clone()),
                a if a.is_lights() => t.last_lights = a.clone(),
                _ => t.last_action = action.clone(),
            }
            if let Some(c) = t.cue_mut(cue.id) {
                match (action, c.scope()) {
                    // on a cue on both lines a cut is its cut half
                    (CueAction::Cut(name), Scope::Both) => c.cut = Some(name),
                    (action, _) => c.action = action,
                }
            }
            t.commit();
        }
        Some(Act::Scope(to)) => {
            let last_cut = t.last_cut.clone().or_else(|| model.cuts.first().cloned());
            let last_v1z = t.last_action.clone();
            let last_lights = t.last_lights.clone();
            if let Some(c) = t.cue_mut(cue.id) {
                // a lights cue has no V1Z/cut half: moving it takes the last
                // action used on the line it goes to. A V1Z or cut cue keeps
                // what it has, and the missing half is filled from the last
                // one used.
                let (v1z, cut) = if c.action.is_lights() {
                    (last_v1z.clone(), None)
                } else {
                    match (&c.action, &c.cut) {
                        (CueAction::Cut(name), _) => (last_v1z.clone(), Some(name.clone())),
                        (a, cut) => (a.clone(), cut.clone()),
                    }
                };
                (c.action, c.cut) = match to {
                    Scope::Lights => (last_lights, None),
                    Scope::V1z => (v1z, None),
                    Scope::Cuts => (CueAction::Cut(cut.or(last_cut).unwrap_or_default()), None),
                    // a blackout on both lines takes the cut off too
                    Scope::Both if v1z == CueAction::Blackout => {
                        (v1z, Some(cut.unwrap_or_default()))
                    }
                    Scope::Both => (v1z, Some(cut.or(last_cut).unwrap_or_default())),
                };
            }
            t.commit();
        }
        Some(Act::Transition) => {
            if let Some(c) = t.cue_mut(cue.id) {
                c.transition = match c.transition {
                    None => Some(Transition::Cut),
                    Some(Transition::Cut) => Some(Transition::Fade),
                    Some(Transition::Fade) => Some(Transition::Dip),
                    Some(Transition::Dip) => Some(Transition::Wipe),
                    Some(Transition::Wipe) => Some(Transition::Iris),
                    Some(Transition::Iris) => Some(Transition::Flash),
                    Some(Transition::Flash) => None,
                };
            }
            t.commit();
        }
        Some(Act::Delete) => t.remove_cue(cue.id),
        None => {}
    }
}

// --------------------------------------------------------------- helpers

#[derive(Clone, Copy)]
enum Look {
    /// A normal choice.
    Plain,
    /// The choice that is on.
    On,
    /// Asks to be pressed.
    Call,
    Danger,
    /// Floating over the lane.
    Glass,
    /// Floating over the lane, and on.
    GlassOn,
}

fn button(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    look: Look,
    size: f32,
) -> bool {
    let resp = ui.interact(rect, Id::unique(id), Sense::click());
    let down = resp.is_pointer_button_down_on();
    let (fill, line, ink) = match look {
        Look::Plain => (RAISED, LINE, TEXT),
        Look::On => (TEAL, TEAL, Color32::WHITE),
        Look::Call => (scale(ORANGE, 0.35), ORANGE, Color32::WHITE),
        Look::Danger => (scale(RED, 0.22), scale(RED, 0.7), TEXT),
        Look::Glass => (Color32::from_black_alpha(200), LINE, TEXT),
        Look::GlassOn => (Color32::from_black_alpha(200), TEAL, TEAL),
    };
    let fill = if down { lighten(fill) } else { fill };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, fill);
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, line), StrokeKind::Inside);
    let font = FontId::proportional(size);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        fit(p, label, &font, rect.width() - 6.0),
        font,
        ink,
    );
    resp.clicked()
}

/// A cue's color says its line: V1Z teal, cuts orange, both violet.
fn cue_color(cue: &Cue) -> Color32 {
    match cue.scope() {
        Scope::Both => Color32::from_rgb(0x9b, 0x6d, 0xff),
        _ => action_color(&cue.action),
    }
}

/// The cue sheet's TRANSITION button: the cue's own transition, or AUTO for
/// the drawer's setting.
fn transition_label(t: Option<Transition>) -> &'static str {
    match t {
        None => "AUTO",
        Some(Transition::Cut) => "CUT",
        Some(Transition::Fade) => "FADE",
        Some(Transition::Dip) => "DIP",
        Some(Transition::Wipe) => "WIPE",
        Some(Transition::Iris) => "IRIS",
        Some(Transition::Flash) => "FLASH",
    }
}

fn action_color(a: &CueAction) -> Color32 {
    match a {
        CueAction::PresetNext | CueAction::PresetRandom | CueAction::Preset(_) => TEAL,
        CueAction::Cut(_) => ORANGE,
        CueAction::Blackout => STEEL,
        CueAction::NextLook
        | CueAction::Look(_)
        | CueAction::StrobeOn
        | CueAction::StrobeOff
        | CueAction::LightsOff
        | CueAction::LightsOn
        | CueAction::Follow => MAGENTA,
    }
}

/// The text, cut with an ellipsis to fit `max_w`.
fn fit(p: &Painter, text: &str, font: &FontId, max_w: f32) -> String {
    let width = |s: String| p.layout_no_wrap(s, font.clone(), Color32::WHITE).size().x;
    if width(text.to_owned()) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |n: usize| -> String {
        let mut s: String = chars[..n].iter().collect();
        s.truncate(s.trim_end().len());
        s.push('…');
        s
    };
    // the longest prefix that fits
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width(cut(mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        String::new()
    } else {
        cut(lo)
    }
}

fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Black or white, whichever reads on the color (the web's rule).
fn ink_on(c: Color32) -> Color32 {
    let luma = 0.3 * f32::from(c.r()) + 0.59 * f32::from(c.g()) + 0.11 * f32::from(c.b());
    if luma > 110.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn scale(c: Color32, f: f32) -> Color32 {
    let s = |v: u8| (f32::from(v) * f).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(s(c.r()), s(c.g()), s(c.b()))
}

fn lighten(c: Color32) -> Color32 {
    let s = |v: u8| v.saturating_add(38);
    Color32::from_rgba_premultiplied(s(c.r()), s(c.g()), s(c.b()), c.a())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors() {
        assert_eq!(parse_hex("#cb4b16"), Some(ORANGE));
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("cb4b16"), None);
        assert_eq!(parse_hex("#cb4b1"), None);
        assert_eq!(parse_hex("#zzzzzz"), None);
    }

    #[test]
    fn ink_reads_on_its_color() {
        assert_eq!(ink_on(GREEN), Color32::BLACK);
        assert_eq!(ink_on(Color32::from_rgb(0x20, 0x20, 0x80)), Color32::WHITE);
    }

    #[test]
    fn axis_turns_with_the_screen() {
        let rect = Rect::from_min_size(pos2(10.0, 100.0), vec2(400.0, 800.0));
        let down = Axis { vert: true, rect };
        assert_eq!(down.len(), 800.0);
        assert_eq!(down.pt(50.0, 7.0), pos2(17.0, 150.0));
        assert_eq!(down.t_of(pos2(17.0, 150.0)), 50.0);
        assert_eq!(down.along(vec2(3.0, 9.0)), 9.0);
        let across = Axis { vert: false, rect };
        assert_eq!(across.len(), 400.0);
        assert_eq!(across.pt(50.0, 7.0), pos2(60.0, 107.0));
        assert_eq!(across.t_of(pos2(60.0, 107.0)), 50.0);
        assert_eq!(across.along(vec2(3.0, 9.0)), 3.0);
    }

    #[test]
    fn the_battery_is_loud_only_off_the_charger() {
        let b = |percent, charging| Battery { percent, charging };
        assert_eq!(battery_label(b(72, true)), ("72%".into(), false));
        assert_eq!(battery_label(b(72, false)), ("BATTERY 72%".into(), true));
        assert_eq!(battery_label(b(0, false)), ("BATTERY 0%".into(), true));
        assert_eq!(battery_label(b(250, true)), ("100%".into(), false));
    }

    #[test]
    fn a_lane_row_control_is_in_no_page_list() {
        let c = |key: &str| Control {
            key: key.into(),
            label: String::new(),
            value: Setting::Press,
            options: vec![],
        };
        let tabs = [Tab::Mix, Tab::Scenes, Tab::Cuts, Tab::Input, Tab::Qr, Tab::Stream, Tab::Output, Tab::Link, Tab::Debug];
        for key in SCENES_LANE.iter().chain(&CUTS_LANE).chain(&["v1z.blackout"]) {
            for tab in tabs {
                assert!(!on_tab(tab, &c(key)), "{key}");
            }
        }
        // MIX keeps RANDOM for both, and the cut's picker stays CUTS'
        assert!(on_tab(Tab::Mix, &c("v1z.random")));
        assert!(on_tab(Tab::Cuts, &c("cut")) && !on_tab(Tab::Mix, &c("cut")));
        // the two lanes are the same row: on, back, random, on, cycle
        let shape = |lane: &[&str; 5]| lane.map(|k| k.rsplit('.').next().unwrap().to_owned());
        assert_eq!(shape(&SCENES_LANE), shape(&CUTS_LANE));
    }

    #[test]
    fn the_output_has_a_page_of_its_own() {
        let c = |key: &str| Control {
            key: key.into(),
            label: String::new(),
            value: Setting::Press,
            options: vec![],
        };
        for key in ["output.where", "output.mode", "output.again"] {
            assert!(on_tab(Tab::Output, &c(key)), "{key}");
            for tab in [Tab::Mix, Tab::Stream, Tab::Input, Tab::Qr, Tab::Cuts] {
                assert!(!on_tab(tab, &c(key)), "{key}");
            }
        }
        for key in ["stream", "stream.codec", "art", "net.where", "qr"] {
            assert!(!on_tab(Tab::Output, &c(key)), "{key}");
        }
    }

    /// The whole screen runs headless, both ways up, with the sheet open,
    /// with the lights lane on and off, and with a battery on the charger,
    /// off it, and none.
    #[test]
    fn draws_headless() {
        let battery = |charging| {
            Some(Battery {
                percent: 72,
                charging,
            })
        };
        let cases = [
            (true, None, ""),
            (false, None, ""),
            (
                true,
                battery(false),
                "pack/a preset with a name too long for the strip.milk",
            ),
            (false, battery(true), "pack/preset 1.milk"),
            (true, battery(false), ""),
        ];
        for (lights, battery, preset) in cases {
            let model = Model {
                battery,
                preset: preset.into(),
                decks: vec![Deck {
                    player: 1,
                    playing: true,
                    bpm: 125.0,
                    title: "A very long title that must be cut to fit the row".into(),
                    ..Default::default()
                }],
                focus: 1,
                track: "t".into(),
                columns: (0..4800_u32).map(|i| [(i % 200) as u8, 40, 90]).collect(),
                duration_ms: 360_000,
                position_ms: 30_000,
                beat: 60,
                playing: true,
                tempo: 1.0,
                bpm: 120.0,
                cuts: vec!["strobe".into()],
                presets: (0..300).map(|i| format!("pack/preset {i}.milk")).collect(),
                lights,
                ..Default::default()
            };
            for size in [vec2(432.0, 970.0), vec2(970.0, 432.0)] {
                let ctx = egui::Context::default();
                let mut t = Tracker::new(None);
                t.due(&model);
                let id = t.add_cue(65, CueAction::PresetNext);
                t.select(id);
                for frame in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut intents = Vec::new();
                    let mut full = ctx.run_ui(input, |ui| {
                        intents = t.ui(ui.ctx(), &model, None, f64::from(frame) / 60.0);
                    });
                    // a preset with a name may have its picture asked for, no more
                    assert!(intents.iter().all(|i| matches!(i, Intent::Thumbs(_))));
                    assert!(!full.shapes.is_empty());
                    full.textures_delta.clear();
                }
            }
        }
    }
}
