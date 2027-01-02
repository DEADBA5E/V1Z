//! The scene and cut browser and manager: the afternoon-before screen where
//! every scene, preset and cut is walked by picture, judged on the output,
//! and marked keep or hide. It is an egui page in the same wasm app as the
//! tracker, so it has the tracker's look and code.
//!
//! The manager speaks the library contract (`/api/v1z/…`) for the library
//! itself — pieces, thumbs, states, tags, looks — and hands back what the
//! host does through [`Intent`]: fire a piece on the output, patch a piece,
//! save or delete a look, and ask for a picture it lacks.

use crate::{Control, Setting};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// The tracker's look (mirrors `ui.rs`'s palette so the two pages match).
const BG: egui::Color32 = egui::Color32::from_rgb(0x07, 0x09, 0x0c);
const PANEL: egui::Color32 = egui::Color32::from_rgb(0x0d, 0x11, 0x17);
const RAISED: egui::Color32 = egui::Color32::from_rgb(0x16, 0x1c, 0x25);
const LINE: egui::Color32 = egui::Color32::from_rgb(0x24, 0x2d, 0x39);
const TEXT: egui::Color32 = egui::Color32::from_rgb(0xc8, 0xd3, 0xe0);
const DIM: egui::Color32 = egui::Color32::from_rgb(0x6f, 0x7c, 0x8c);
const TEAL: egui::Color32 = egui::Color32::from_rgb(0x2a, 0xa1, 0x98);
const ORANGE: egui::Color32 = egui::Color32::from_rgb(0xcb, 0x4b, 0x16);
const RED: egui::Color32 = egui::Color32::from_rgb(0xff, 0x45, 0x3a);
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x30, 0xd1, 0x58);
const MAGENTA: egui::Color32 = egui::Color32::from_rgb(0xff, 0x5c, 0x9e);

/// Minimum touch target, in points (dp), as the tracker uses.
const TOUCH: f32 = 48.0;
const GAP: f32 = 6.0;
/// How big a picture is before it is too small to judge.
const TILE: f32 = 150.0;

/// The decision made about a piece. `new` is the default: never decided.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PieceState {
    #[default]
    New,
    Keep,
    Hide,
}

impl PieceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Keep => "keep",
            Self::Hide => "hide",
        }
    }
}

/// The kinds a piece can be: a native WGSL scene, a MilkDrop preset, or a cut.
pub const KINDS: [&str; 3] = ["scene", "preset", "cut"];

/// The manager's two shelves. A scene is what fills the frame (a native scene
/// or a MilkDrop preset); a cut is light laid over it. They are never browsed
/// together: their folders mean different things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Scenes,
    Cuts,
    /// The packs held here, and where more come from.
    Packs,
}

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Tab::Scenes => "SCENES",
            Tab::Cuts => "CUTS",
            Tab::Packs => "PACKS",
        }
    }

    /// Whether a piece of this kind is on this shelf.
    pub fn holds(self, kind: &str) -> bool {
        match self {
            Tab::Scenes => kind == "scene" || kind == "preset",
            Tab::Cuts => kind == "cut",
            Tab::Packs => false,
        }
    }
}

/// One scene, preset or cut, as the library lists it. A name may hold
/// slashes, so it is always carried whole, never as a path segment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub rev: String,
    #[serde(default)]
    pub folder: String,
    pub state: PieceState,
    #[serde(default)]
    pub tags: Vec<String>,
    pub checked: Option<bool>,
    pub thumb: bool,
    pub source: bool,
}

/// The scene half of a look: a native scene or a preset, by kind and name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneRef {
    pub kind: String,
    pub name: String,
}

/// csquared's "preset": the scene on air, the cut on air, the cut text and
/// the drawer's settings, saved under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub name: String,
    pub scene: SceneRef,
    #[serde(default)]
    pub cut: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub settings: BTreeMap<String, serde_json::Value>,
    pub updated: String,
}

/// The whole library: every piece and every look.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub pieces: Vec<Piece>,
    pub looks: Vec<Look>,
}

/// A pack this V1Z holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfPack {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: u32,
    pub cuts: u32,
    pub scenes: u32,
    pub presets: u32,
    pub palettes: u32,
    /// Where it came from; empty when it was made here.
    pub url: String,
    /// What it holds, as kind and name.
    pub pieces: Vec<(String, String)>,
}

/// A pack in the signed-in deadstream account.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountPack {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Packs {
    pub packs: Vec<ShelfPack>,
    /// The packs' palettes: a name and four colors.
    pub palettes: Vec<(String, Vec<String>)>,
    pub signed_in: bool,
}

/// A piece patch, as the contract's PATCH body carries it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub state: Option<PieceState>,
    pub tags: Option<Vec<String>>,
    pub checked: Option<bool>,
}

/// What is on air now, for SAVE LOOK: the scene, the cut, the cut text and
/// the drawer's controls (from which the settings are taken).
#[derive(Clone, Debug, Default)]
pub struct OnAir {
    pub scene: String,
    pub cut: String,
    pub text: String,
    pub controls: Vec<Control>,
}

/// What the manager asked the host to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// Fire this piece on the output (a scene or preset by `Preset`, a cut by `Cut`).
    Fire { kind: String, name: String },
    /// Fire a whole look: its scene, cut, text and settings.
    FireLook(String),
    /// Change a piece's state, tags or checked verdict.
    Patch {
        kind: String,
        name: String,
        patch: Patch,
    },
    /// Save (create or overwrite) a look.
    SaveLook(Look),
    /// Delete a look by name.
    DeleteLook(String),
    /// Ask the host for a piece's picture.
    Thumb { kind: String, name: String },
    AddPack(String),
    RefreshPack(String),
    RemovePack(String),
    SavePack(String),
    DownloadPack(String),
    /// The page where a PNG becomes a cut.
    OpenPng,
    MakePack { name: String, pieces: Vec<(String, String)> },
}

/// The settings half of a look, from the drawer's controls: a switch is a
/// bool, a level or stepper is a number, a pick is a string. A `Press` or
/// `Text` control is not a setting and is left out, and so is the output's
/// (`output.`): the display's mode is the room's, never a look's.
pub fn settings_from_controls(controls: &[Control]) -> BTreeMap<String, serde_json::Value> {
    use serde_json::{json, Value};
    let mut out = BTreeMap::new();
    for c in controls {
        // ! a lane's ON and CYCLE say what the look's scene, cut and pilot already hold
        if c.key.starts_with("output.") || ["scene.on", "cut.on", "scene.cycle", "cut.cycle"].contains(&c.key.as_str()) {
            continue;
        }
        let v = match &c.value {
            Setting::On(on) => Value::Bool(*on),
            Setting::Level(v) => json!(v),
            Setting::Pick(s) => Value::String(s.clone()),
            Setting::Stepper { value, .. } => json!(value),
            Setting::Press | Setting::Text(_) | Setting::Code { .. } => continue,
        };
        out.insert(c.key.clone(), v);
    }
    out
}

/// The setting value a look holds back into the control it came from, using
/// the control's shape to know which kind it is. `None` for a control a look
/// does not carry (a press or a text) or a value that does not fit it.
pub fn setting_for(control: &Control, value: &serde_json::Value) -> Option<Setting> {
    match &control.value {
        Setting::On(_) => value.as_bool().map(Setting::On),
        Setting::Level(_) => value.as_f64().map(|v| Setting::Level(v as f32)),
        Setting::Pick(_) => value.as_str().map(|s| Setting::Pick(s.to_owned())),
        Setting::Stepper { min, max, step, .. } => value.as_u64().map(|v| Setting::Stepper {
            value: v.clamp(u64::from(*min), u64::from(*max)) as u16,
            min: *min,
            max: *max,
            step: *step,
        }),
        Setting::Press | Setting::Text(_) | Setting::Code { .. } => None,
    }
}

/// Where a piece lives for the folder list: the directory of a preset's path,
/// `native` for a native scene, and the family prefix of a cut.
pub fn folder_of(kind: &str, name: &str) -> String {
    match kind {
        "preset" => name.rsplit_once('/').map_or("", |(d, _)| d).to_owned(),
        "cut" => name
            .split_once('-')
            .map(|(family, _)| family)
            .filter(|family| !family.bytes().all(|b| b.is_ascii_digit()))
            .unwrap_or_default()
            .to_owned(),
        _ => name.rsplit_once('/').map_or("", |(d, _)| d).to_owned(),
    }
}

/// A piece's short label: the last path segment, without its extension.
pub fn short_name(name: &str) -> &str {
    let last = name.rsplit('/').next().unwrap_or(name);
    let stem = last
        .strip_suffix(".milk")
        .or_else(|| last.strip_suffix(".wgsl"))
        .or_else(|| last.strip_suffix(".js"))
        .unwrap_or(last);
    if stem.is_empty() {
        name
    } else {
        stem
    }
}

/// The left bar's place for a pack not made yet; no pack's id has a plus.
const NEW_PACK: &str = "+";

/// The manager's own state: the thumb cache, the filters and the cursor.
pub struct Manager {
    /// Pictures, keyed `kind/name`, as egui holds them.
    thumbs: std::collections::HashMap<String, egui::TextureHandle>,
    /// Pictures that have arrived but are not uploaded yet.
    pending: Vec<(String, [usize; 2], Vec<u8>)>,
    /// The folder filter: "" is all.
    folder: String,
    /// The pack filter, by id: `None` is all. A pack or a folder is chosen, never both.
    pack: Option<String>,
    /// The shelf being browsed.
    tab: Tab,
    /// The state filter: `None` is all.
    state: Option<PieceState>,
    /// The tag filter: `None` is all.
    tag: Option<String>,
    /// The search box.
    search: String,
    /// The piece under the arrow-key cursor, as `kind/name`.
    cursor: Option<String>,
    /// SAVE LOOK: the name being typed, and whether the box is open.
    save_name: String,
    save_open: bool,
    /// A look being renamed: its old name and the new name being typed.
    rename: Option<(String, String)>,
    pub packs: Packs,
    pub account: Vec<AccountPack>,
    /// What the last change to the packs answered.
    pub said: String,
    pack_url: String,
    removing: Option<String>,
    /// The pieces picked for a pack being made, as kind and name.
    picked: Option<Vec<(String, String)>>,
    pack_name: String,
    /// A piece is being dragged to a pack.
    dragging: bool,
}

impl Default for Manager {
    fn default() -> Self {
        Self::new()
    }
}

impl Manager {
    pub fn new() -> Self {
        Self {
            thumbs: Default::default(),
            pending: Vec::new(),
            folder: String::new(),
            pack: None,
            tab: Tab::Scenes,
            state: None,
            tag: None,
            search: String::new(),
            cursor: None,
            save_name: String::new(),
            save_open: false,
            rename: None,
            packs: Packs::default(),
            account: vec![],
            said: String::new(),
            pack_url: String::new(),
            removing: None,
            picked: None,
            pack_name: String::new(),
            dragging: false,
        }
    }

    /// A picture has arrived from the host: keep it to upload.
    pub fn push_thumb(&mut self, kind: &str, name: &str, size: [usize; 2], rgba: Vec<u8>) {
        self.pending.push((thumb_key(kind, name), size, rgba));
    }

    /// Draw the manager and hand back what was asked for.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        library: &Library,
        on_air: Option<&OnAir>,
    ) -> Vec<Intent> {
        for (key, size, rgba) in std::mem::take(&mut self.pending) {
            if rgba.len() == size[0] * size[1] * 4 && !self.thumbs.contains_key(&key) {
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                let tex = ctx.load_texture(key.clone(), image, egui::TextureOptions::LINEAR);
                self.thumbs.insert(key, tex);
            }
        }

        let screen = ctx.content_rect();
        let landscape = screen.width() > screen.height();
        let mut out = Vec::new();
        egui::Area::new(egui::Id::unique("deadsh0w-manager"))
            .order(egui::Order::Background)
            .fixed_pos(screen.min)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                ui.allocate_rect(screen, egui::Sense::hover());
                let p = ui.painter_at(screen);
                p.rect_filled(screen, 0.0, BG);
                self.frame(ui, screen, landscape, library, on_air, &mut out);
            });
        out
    }

    fn frame(
        &mut self,
        ui: &mut egui::Ui,
        screen: egui::Rect,
        landscape: bool,
        library: &Library,
        on_air: Option<&OnAir>,
        out: &mut Vec<Intent>,
    ) {
        let held = egui::DragAndDrop::payload::<(String, String)>(ui.ctx());
        self.dragging = held.is_some();
        if let (Some(piece), Some(at)) = (held, ui.input(|i| i.pointer.interact_pos())) {
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("manager-drag")));
            let tag = egui::Rect::from_min_size(at + egui::vec2(12.0, 8.0), egui::vec2(170.0, 28.0));
            p.rect_filled(tag, 4.0, TEAL);
            let font = egui::FontId::proportional(12.0);
            p.text(tag.center(), egui::Align2::CENTER_CENTER, fit(&p, short_name(&piece.1), &font, 156.0), font, egui::Color32::WHITE);
        }
        let (new_c, keep_c, hide_c) = counts(&library.pieces);
        let visible: Vec<usize> = self.filter(library);

        let screen = match self.picked {
            Some(_) => {
                let colors = if self.packs.palettes.is_empty() { 0.0 } else { TOUCH + GAP };
                let (rest, bar) = screen.split_top_bottom_at_y(screen.bottom() - TOUCH - GAP * 2.0 - colors);
                let (chips, bar) = bar.split_top_bottom_at_y(bar.top() + colors);
                self.palettes_ui(ui, chips);
                self.picking_ui(ui, bar, out);
                rest
            }
            None => screen,
        };

        // the header: title, counts, search, SAVE LOOK, and what is on air
        let header_h: f32 = if landscape { 104.0 } else { 176.0 };
        let header = egui::Rect::from_min_size(
            screen.min,
            egui::vec2(screen.width(), header_h.min(screen.height())),
        );
        self.header(
            ui, header, landscape, new_c, keep_c, hide_c, library, on_air, out,
        );

        if self.tab == Tab::Packs {
            let below = egui::Rect::from_min_max(egui::pos2(screen.left() + GAP, header.bottom() + GAP), screen.max - egui::vec2(GAP, 0.0));
            let (chips, list) = below.split_top_bottom_at_y(below.top() + 40.0);
            self.filters_ui(ui, chips, library);
            self.packs_ui(ui, list, out);
            return;
        }

        // the folder list: a side list on a desk, a top strip on a phone
        let folders: Vec<String> = self.folders(library);
        let nav_w = if landscape { 176.0 } else { 0.0 };
        let nav = if landscape {
            egui::Rect::from_min_max(
                egui::pos2(screen.left(), header.bottom()),
                egui::pos2(screen.left() + nav_w, screen.bottom()),
            )
        } else {
            egui::Rect::from_min_size(
                egui::pos2(screen.left(), header.bottom()),
                egui::vec2(screen.width(), 40.0),
            )
        };
        let packs = self.packs_here(library);
        self.folders_ui(ui, nav, landscape, &packs, &folders, out);

        // the filters: kind, state, tag, as one row of chips
        let filters = if landscape {
            egui::Rect::from_min_max(
                egui::pos2(nav.right() + GAP, header.bottom()),
                egui::pos2(screen.right(), header.bottom() + 40.0),
            )
        } else {
            egui::Rect::from_min_max(
                egui::pos2(screen.left(), nav.bottom() + GAP),
                egui::pos2(screen.right(), nav.bottom() + GAP + 40.0),
            )
        };
        self.filters_ui(ui, filters, library);
        if !self.said.is_empty() {
            let font = egui::FontId::proportional(12.0);
            let p = ui.painter_at(filters);
            p.text(filters.right_center() - egui::vec2(GAP * 2.0, 0.0), egui::Align2::RIGHT_CENTER, fit(&p, &self.said, &font, filters.width() * 0.45), font, ORANGE);
        }

        // the grid of pictures, and the looks below it
        let grid = if landscape {
            egui::Rect::from_min_max(
                egui::pos2(nav.right() + GAP, filters.bottom() + GAP),
                egui::pos2(screen.right(), screen.bottom()),
            )
        } else {
            egui::Rect::from_min_max(
                egui::pos2(screen.left(), filters.bottom() + GAP),
                egui::pos2(screen.right(), screen.bottom()),
            )
        };
        self.arrow_keys(ui.ctx(), &visible, library, out);
        self.grid(ui, grid, library, &visible, on_air, out);
    }

    #[allow(clippy::too_many_arguments)]
    fn header(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        landscape: bool,
        new_c: usize,
        keep_c: usize,
        hide_c: usize,
        library: &Library,
        on_air: Option<&OnAir>,
        out: &mut Vec<Intent>,
    ) {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, PANEL);
        let inner = rect.shrink(GAP);

        // title and the counts, one line
        let title = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), 30.0));
        p.text(
            title.left_center(),
            egui::Align2::LEFT_CENTER,
            "DIG",
            egui::FontId::proportional(16.0),
            TEAL,
        );
        let counts = format!("{new_c} new · {keep_c} kept · {hide_c} hidden");
        p.text(
            title.right_center(),
            egui::Align2::RIGHT_CENTER,
            counts,
            egui::FontId::monospace(12.0),
            DIM,
        );

        // the second row: search box, SAVE LOOK, and what is on air
        let row =
            egui::Rect::from_min_max(egui::pos2(inner.left(), title.bottom() + 4.0), inner.max);
        let save_w = 96.0;
        let search_w = (row.width() - save_w - GAP).min(if landscape {
            320.0
        } else {
            row.width() - save_w - GAP
        });
        let search = egui::Rect::from_min_size(row.min, egui::vec2(search_w, TOUCH));
        let save = egui::Rect::from_min_size(
            egui::pos2(row.right() - save_w, row.top()),
            egui::vec2(save_w, TOUCH),
        );

        ui.put(
            search,
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("search")
                .font(egui::FontId::proportional(15.0)),
        );
        if button(
            ui,
            save,
            ("manager", "save-look"),
            "SAVE LOOK",
            BtnLook::Call,
            12.0,
        ) {
            self.save_open = !self.save_open;
            if self.save_open {
                self.save_name.clear();
            }
        }

        // SAVE LOOK's name box, and the rename box, take the header's third line
        let mut y = row.bottom() + GAP;
        if self.save_open {
            let line = egui::Rect::from_min_size(
                egui::pos2(inner.left(), y),
                egui::vec2(inner.width(), TOUCH),
            );
            let field =
                egui::Rect::from_min_size(line.min, egui::vec2(line.width() - TOUCH - GAP, TOUCH));
            let ok = egui::Rect::from_min_size(
                egui::pos2(line.right() - TOUCH, line.top()),
                egui::vec2(TOUCH, TOUCH),
            );
            ui.put(
                field,
                egui::TextEdit::singleline(&mut self.save_name)
                    .hint_text("look name")
                    .font(egui::FontId::proportional(15.0)),
            );
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if button(ui, ok, ("manager", "save-look-ok"), "✓", BtnLook::On, 16.0) || entered {
                if let Some(look) = self.make_look(on_air) {
                    out.push(Intent::SaveLook(look));
                }
                self.save_open = false;
            }
            y += TOUCH + GAP;
        }
        if self.rename.is_some() {
            let line = egui::Rect::from_min_size(
                egui::pos2(inner.left(), y),
                egui::vec2(inner.width(), TOUCH),
            );
            let field =
                egui::Rect::from_min_size(line.min, egui::vec2(line.width() - TOUCH - GAP, TOUCH));
            let ok = egui::Rect::from_min_size(
                egui::pos2(line.right() - TOUCH, line.top()),
                egui::vec2(TOUCH, TOUCH),
            );
            ui.put(
                field,
                egui::TextEdit::singleline(&mut self.rename.as_mut().unwrap().1)
                    .hint_text("rename")
                    .font(egui::FontId::proportional(15.0)),
            );
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if button(ui, ok, ("manager", "rename-ok"), "✓", BtnLook::On, 16.0) || entered {
                let (from, to) = self.rename.take().unwrap();
                if !to.is_empty() && to != from {
                    out.push(Intent::SaveLook(renamed(library, &from, &to)));
                    out.push(Intent::DeleteLook(from));
                }
            }
            y += TOUCH + GAP;
        }

        // what is on air now
        if y < rect.bottom() - 20.0 {
            if let Some(air) = on_air {
                let text = format!(
                    "ON AIR · {} · {}",
                    short_name(&air.scene),
                    if air.cut.is_empty() {
                        "cut off"
                    } else {
                        short_name(&air.cut)
                    }
                );
                p.text(
                    egui::pos2(inner.left(), rect.bottom() - 8.0),
                    egui::Align2::LEFT_BOTTOM,
                    fit(&p, &text, &egui::FontId::monospace(11.0), inner.width()),
                    egui::FontId::monospace(11.0),
                    MAGENTA,
                );
            }
        }
    }

    /// The look SAVE LOOK takes: what is on air, under the typed name.
    fn make_look(&self, on_air: Option<&OnAir>) -> Option<Look> {
        let name = self.save_name.trim();
        if name.is_empty() {
            return None;
        }
        let air = on_air?;
        // the scene's kind: a native scene, else a preset
        let kind = if air.scene.starts_with("native/") {
            "scene"
        } else {
            "preset"
        };
        Some(Look {
            name: name.to_owned(),
            scene: SceneRef {
                kind: kind.to_owned(),
                name: air.scene.clone(),
            },
            cut: air.cut.clone(),
            text: air.text.clone(),
            settings: settings_from_controls(&air.controls),
            updated: String::new(),
        })
    }

    /// Change shelf. The folder chosen belonged to the old one, so it is let go.
    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.set_folder("");
            self.cursor = None;
        }
    }

    /// Choose a folder of this shelf ("" is all of it).
    pub fn set_folder(&mut self, folder: &str) {
        self.folder = folder.to_owned();
        self.pack = None;
    }

    /// Choose a pack, by its id.
    pub fn set_pack(&mut self, id: &str) {
        self.folder.clear();
        self.pack = Some(id.to_owned());
    }

    /// Which pack each piece is in, by its place on the shelf: the first with a name has it.
    fn owners(&self) -> std::collections::HashMap<(&str, &str), usize> {
        let mut owners = std::collections::HashMap::new();
        for (i, pack) in self.packs.packs.iter().enumerate() {
            for (kind, name) in &pack.pieces {
                owners.entry((kind.as_str(), name.as_str())).or_insert(i);
            }
        }
        owners
    }

    /// The packs with a piece on the shelf being browsed, as id and name.
    pub fn packs_here(&self, library: &Library) -> Vec<(String, String)> {
        let here: std::collections::HashSet<(&str, &str)> = library.pieces.iter().filter(|p| self.tab.holds(&p.kind)).map(|p| (p.kind.as_str(), p.name.as_str())).collect();
        // ! while a piece is dragged every pack is a place to drop it
        let packs = self.packs.packs.iter().filter(|p| self.dragging || p.pieces.iter().any(|(kind, name)| here.contains(&(kind.as_str(), name.as_str()))));
        packs.map(|p| (p.id.clone(), p.name.clone())).collect()
    }

    /// Put a piece in a pack made here: that pack's next version, asked of the host.
    pub fn drop_on(&mut self, id: &str, piece: (String, String)) -> Option<Intent> {
        let pack = self.packs.packs.iter().find(|p| p.id == id)?;
        let what = short_name(&piece.1);
        if !pack.url.is_empty() {
            self.said = format!("{} comes from a link; drop on a pack made here", pack.name);
            return None;
        }
        if pack.pieces.contains(&piece) {
            self.said = format!("{what} is already in {}", pack.name);
            return None;
        }
        self.said = format!("adding {what} to {}…", pack.name);
        let pieces = pack.pieces.iter().cloned().chain([piece]).collect();
        Some(Intent::MakePack { name: pack.name.clone(), pieces })
    }

    /// The folders of the shelf being browsed, each holding a piece no pack has.
    pub fn folders(&self, library: &Library) -> Vec<String> {
        let owners = self.owners();
        let mut dirs: Vec<String> = library
            .pieces
            .iter()
            .filter(|p| self.tab.holds(&p.kind) && !p.folder.is_empty())
            .filter(|p| !owners.contains_key(&(p.kind.as_str(), p.name.as_str())))
            .map(|p| p.folder.clone())
            .collect();
        dirs.sort();
        dirs.dedup();
        dirs
    }

    fn folders_ui(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        landscape: bool,
        packs: &[(String, String)],
        folders: &[String],
        out: &mut Vec<Intent>,
    ) {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, PANEL);
        let chip = |ui: &mut egui::Ui, at: egui::Rect, what: &str, label: &str, on: bool| -> bool {
            let look = match (on, what) {
                (true, _) => BtnLook::On,
                (_, "pack") => BtnLook::Call,
                _ => BtnLook::Plain,
            };
            button(ui, at, ("manager", what, label), label, look, 12.0)
        };
        // the "all" folder
        let all = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(if landscape { rect.width() } else { 64.0 }, 40.0),
        );
        if chip(ui, all, "folder", "all", self.folder.is_empty() && self.pack.is_none()) {
            self.set_folder("");
        }
        // the packs first, by name, then the folders of what is in none: the pack's id, and the label
        let names: Vec<(Option<&str>, &str)> = packs.iter().map(|(id, name)| (Some(id.as_str()), name.as_str())).chain([(Some(NEW_PACK), "+ pack")]).chain(folders.iter().map(|f| (None, f.as_str()))).collect();
        if landscape {
            // the list is longer than the desk is tall: it scrolls
            let list =
                egui::Rect::from_min_max(egui::pos2(rect.left(), all.bottom() + GAP), rect.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                ui.set_clip_rect(list);
                egui::ScrollArea::vertical()
                    .id_salt("manager-folders-side")
                    .show(ui, |ui| {
                        let top = ui.cursor().top();
                        for (i, (id, name)) in names.iter().enumerate() {
                            let at = egui::Rect::from_min_size(
                                egui::pos2(list.left(), top + i as f32 * (34.0 + GAP)),
                                egui::vec2(list.width(), 34.0),
                            );
                            let tapped = |what: &str, on: bool| chip(ui, at, what, name, on);
                            self.place(*id, name, tapped);
                            if let Some(id) = id {
                                self.take_drop(ui, at, id, out);
                            }
                        }
                        let rows = names.len() as f32;
                        ui.allocate_space(egui::vec2(list.width(), rows * (34.0 + GAP)));
                    });
            });
        } else {
            // a top strip: one horizontal scroll of folder chips
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.set_clip_rect(rect);
                egui::ScrollArea::horizontal()
                    .id_salt("manager-folders")
                    .show(ui, |ui| {
                        let mut x = all.right() + GAP;
                        for (id, name) in &names {
                            let w = (name.len() as f32 * 8.0 + 24.0).clamp(56.0, 140.0);
                            let at = egui::Rect::from_min_size(
                                egui::pos2(x, rect.top()),
                                egui::vec2(w, 40.0),
                            );
                            let tapped = |what: &str, on: bool| chip(ui, at, what, name, on);
                            self.place(*id, name, tapped);
                            if let Some(id) = id {
                                self.take_drop(ui, at, id, out);
                            }
                            x += w + GAP;
                        }
                    });
            });
        }
    }

    /// One row of the left bar, a pack by its id or a folder: `chip` draws it and says if it was tapped.
    fn place(&mut self, id: Option<&str>, folder: &str, chip: impl FnOnce(&str, bool) -> bool) {
        match id {
            Some(NEW_PACK) => {
                if chip("new", false) {
                    self.pick_for("", vec![]);
                }
            }
            Some(id) => {
                if chip("pack", self.pack.as_deref() == Some(id)) {
                    self.set_pack(id);
                }
            }
            None => {
                if chip("folder", self.folder == folder) {
                    self.set_folder(folder);
                }
            }
        }
    }

    /// A pack in the left bar, as somewhere to drop the piece being dragged.
    fn take_drop(&mut self, ui: &egui::Ui, at: egui::Rect, id: &str, out: &mut Vec<Intent>) {
        let over = ui.input(|i| i.pointer.interact_pos()).is_some_and(|to| at.contains(to) && ui.clip_rect().contains(to));
        if !over || !self.dragging {
            return;
        }
        ui.painter().rect_stroke(at, 2.0, egui::Stroke::new(3.0, GREEN), egui::StrokeKind::Inside);
        if !ui.input(|i| i.pointer.any_released()) {
            return;
        }
        let Some(piece) = egui::DragAndDrop::take_payload::<(String, String)>(ui.ctx()) else { return };
        if id == NEW_PACK {
            self.pick_for("", vec![(*piece).clone()]);
        } else {
            out.extend(self.drop_on(id, (*piece).clone()));
        }
    }

    fn filters_ui(&mut self, ui: &mut egui::Ui, rect: egui::Rect, library: &Library) {
        // a tag is never created here; the tags on pieces are the choices
        let mut tags: Vec<String> = library
            .pieces
            .iter()
            .flat_map(|p| p.tags.iter().cloned())
            .collect();
        tags.sort();
        tags.dedup();

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            egui::ScrollArea::horizontal()
                .id_salt("manager-filters")
                .show(ui, |ui| {
                    let mut x = rect.left();
                    let mut chip = |ui: &mut egui::Ui, label: &str, on: bool| {
                        let w = (label.len() as f32 * 7.0 + 22.0).clamp(48.0, 120.0);
                        let at = egui::Rect::from_min_size(
                            egui::pos2(x, rect.top()),
                            egui::vec2(w, 34.0),
                        );
                        let pressed = button(
                            ui,
                            at,
                            ("manager", "filter", label),
                            label,
                            if on { BtnLook::On } else { BtnLook::Plain },
                            11.0,
                        );
                        x += w + GAP;
                        pressed
                    };
                    // the two shelves: one is always chosen
                    let mut go = None;
                    for tab in [Tab::Scenes, Tab::Cuts, Tab::Packs] {
                        if chip(ui, tab.label(), self.tab == tab) {
                            go = Some(tab);
                        }
                    }
                    if let Some(tab) = go {
                        self.set_tab(tab);
                    }
                    if self.tab == Tab::Packs {
                        return;
                    }
                    // state chips
                    for state in [PieceState::New, PieceState::Keep, PieceState::Hide] {
                        if chip(ui, state.as_str(), self.state == Some(state)) {
                            self.state = if self.state == Some(state) {
                                None
                            } else {
                                Some(state)
                            };
                        }
                    }
                    for tag in &tags {
                        if chip(ui, &format!("#{tag}"), self.tag.as_deref() == Some(tag)) {
                            self.tag = if self.tag.as_deref() == Some(tag.as_str()) {
                                None
                            } else {
                                Some(tag.clone())
                            };
                        }
                    }
                });
        });
    }

    /// Start picking pieces for a pack, from those it holds already.
    fn pick_for(&mut self, name: &str, pieces: Vec<(String, String)>) {
        self.pack_name = name.to_owned();
        self.picked = Some(pieces);
        self.set_tab(Tab::Cuts);
    }

    /// The packs' palettes, to pick beside the cuts and scenes.
    fn palettes_ui(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let Some(picked) = &mut self.picked else { return };
        if rect.height() < 1.0 {
            return;
        }
        ui.painter().rect_filled(rect, 0.0, PANEL);
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(GAP, GAP * 0.5))), |ui| {
            egui::ScrollArea::horizontal().id_salt("manager-palettes").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (name, colors) in &self.packs.palettes {
                        let (rect, hit) = ui.allocate_exact_size(egui::vec2(132.0, TOUCH), egui::Sense::click());
                        let this = ("palette".to_owned(), name.clone());
                        if hit.clicked() {
                            match picked.iter().position(|p| *p == this) {
                                Some(at) => drop(picked.remove(at)),
                                None => picked.push(this.clone()),
                            }
                        }
                        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                        for (i, color) in colors.iter().enumerate() {
                            let w = rect.width() / colors.len() as f32;
                            let at = egui::Rect::from_min_size(rect.min + egui::vec2(w * i as f32, 0.0), egui::vec2(w, rect.height() * 0.5));
                            p.rect_filled(at, 0.0, egui::Color32::from_hex(color).unwrap_or(DIM));
                        }
                        p.text(rect.left_bottom() + egui::vec2(6.0, -4.0), egui::Align2::LEFT_BOTTOM, name, egui::FontId::proportional(12.0), TEXT);
                        let edge = if picked.contains(&this) { egui::Stroke::new(3.0, TEAL) } else { egui::Stroke::new(1.0, DIM) };
                        p.rect_stroke(rect, 2.0, edge, egui::StrokeKind::Inside);
                    }
                });
            });
        });
    }

    /// The bar under the shelves while a pack is being picked.
    fn picking_ui(&mut self, ui: &mut egui::Ui, bar: egui::Rect, out: &mut Vec<Intent>) {
        ui.painter().rect_filled(bar, 0.0, PANEL);
        let inner = bar.shrink(GAP);
        let pieces = self.picked.clone().unwrap_or_default();
        let (rest, cancel) = inner.split_left_right_at_x(inner.right() - 76.0);
        let (rest, make) = rest.split_left_right_at_x(rest.right() - 96.0);
        let (count, field) = rest.split_left_right_at_x(rest.left() + 74.0);
        ui.painter().text(count.left_center(), egui::Align2::LEFT_CENTER, format!("{} picked", pieces.len()), egui::FontId::proportional(13.0), TEAL);
        ui.put(field, egui::TextEdit::singleline(&mut self.pack_name).hint_text("name the pack").font(egui::FontId::proportional(15.0)));
        let ready = !pieces.is_empty() && !self.pack_name.trim().is_empty();
        let look = if ready { BtnLook::On } else { BtnLook::Plain };
        if button(ui, make.shrink2(egui::vec2(GAP, 0.0)), ("manager", "pack-make"), "MAKE", look, 13.0) && ready {
            self.said = "making…".into();
            self.picked = None;
            self.set_tab(Tab::Packs);
            out.push(Intent::MakePack { name: self.pack_name.trim().to_owned(), pieces });
        }
        if button(ui, cancel, ("manager", "pack-cancel"), "CANCEL", BtnLook::Plain, 12.0) {
            self.picked = None;
            self.set_tab(Tab::Packs);
        }
    }

    fn packs_ui(&mut self, ui: &mut egui::Ui, rect: egui::Rect, out: &mut Vec<Intent>) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            egui::ScrollArea::vertical().id_salt("manager-packs").auto_shrink(false).show(ui, |ui| {
                let w = ui.available_width();
                let (row, _) = ui.allocate_exact_size(egui::vec2(w, TOUCH), egui::Sense::hover());
                let (field, add) = row.split_left_right_at_x(row.right() - 84.0);
                ui.put(field.with_max_x(field.right() - GAP), egui::TextEdit::singleline(&mut self.pack_url).hint_text("paste a pack's URL").font(egui::FontId::proportional(15.0)));
                let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let url = self.pack_url.trim().to_owned();
                if (button(ui, add, ("manager", "pack-add"), "ADD", BtnLook::Call, 13.0) || entered) && !url.is_empty() {
                    self.said = "adding…".into();
                    self.pack_url.clear();
                    out.push(Intent::AddPack(url));
                }
                ui.add_space(GAP);
                let (row, _) = ui.allocate_exact_size(egui::vec2(w, TOUCH), egui::Sense::hover());
                let (new, png) = row.split_left_right_at_fraction(0.5);
                if button(ui, new.with_max_x(new.right() - GAP * 0.5), ("manager", "pack-new"), "MAKE A PACK", BtnLook::Plain, 13.0) {
                    self.pick_for("", vec![]);
                }
                if button(ui, png.with_min_x(png.left() + GAP * 0.5), ("manager", "pack-png"), "PNG TO CUT", BtnLook::Plain, 13.0) {
                    out.push(Intent::OpenPng);
                }
                ui.add_space(GAP);
                if !self.said.is_empty() {
                    ui.label(egui::RichText::new(&self.said).color(ORANGE).size(13.0));
                }
                ui.add_space(GAP);
                ui.label(egui::RichText::new("HERE · THE FIRST WITH A NAME PLAYS IT").color(TEAL).size(12.0));
                if self.packs.packs.is_empty() {
                    ui.label(egui::RichText::new("no packs yet").color(DIM).size(13.0));
                }
                for pack in self.packs.packs.clone() {
                    let by = if pack.author.is_empty() { String::new() } else { format!(" · {}", pack.author) };
                    let of = |n: u32, what: &str| if n == 0 { String::new() } else { format!(" · {n} {what}{}", if n == 1 { "" } else { "s" }) };
                    let about = format!("v{}{by}{}{}{}{}", pack.version, of(pack.cuts, "cut"), of(pack.scenes, "scene"), of(pack.presets, "preset"), of(pack.palettes, "palette"));
                    let sure = self.removing.as_deref() == Some(&pack.id);
                    let remove = if sure { "SURE?" } else { "REMOVE" };
                    let mut buttons = vec![(if pack.url.is_empty() { "CHANGE" } else { "REFRESH" }, BtnLook::Plain), ("DOWNLOAD", BtnLook::Plain)];
                    if self.packs.signed_in && self.account.iter().all(|a| a.id != pack.id) {
                        buttons.push(("SAVE", BtnLook::Call));
                    }
                    buttons.push((remove, BtnLook::Danger));
                    match pack_row(ui, &pack.id, &pack.name, &about, &buttons) {
                        Some("CHANGE") => self.pick_for(&pack.name, pack.pieces),
                        Some("DOWNLOAD") => out.push(Intent::DownloadPack(pack.id)),
                        Some("REFRESH") => {
                            self.said = "refreshing…".into();
                            out.push(Intent::RefreshPack(pack.id));
                        }
                        Some("SAVE") => {
                            self.said = "saving to deadstream…".into();
                            out.push(Intent::SavePack(pack.id));
                        }
                        Some(_) if sure => {
                            self.removing = None;
                            out.push(Intent::RemovePack(pack.id));
                        }
                        Some(_) => self.removing = Some(pack.id),
                        None => {}
                    }
                }
                ui.add_space(GAP * 2.0);
                ui.label(egui::RichText::new("DEADSTREAM").color(TEAL).size(12.0));
                let more: Vec<AccountPack> = self.account.iter().filter(|a| self.packs.packs.iter().all(|p| p.id != a.id)).cloned().collect();
                if more.is_empty() {
                    let why = if self.packs.signed_in { "nothing more in this account" } else { "signed out; a URL needs no account" };
                    ui.label(egui::RichText::new(why).color(DIM).size(13.0));
                }
                for pack in more {
                    if pack_row(ui, &pack.id, &pack.name, &format!("v{}", pack.version), &[("ADD", BtnLook::Call)]).is_some() {
                        self.said = "adding…".into();
                        out.push(Intent::AddPack(pack.url));
                    }
                }
            });
        });
    }

    /// The pieces shown now, as indices into the library: each pack's together, then the rest.
    pub fn filter(&self, library: &Library) -> Vec<usize> {
        let search = self.search.to_lowercase();
        let owners = self.owners();
        let owner = |p: &Piece| owners.get(&(p.kind.as_str(), p.name.as_str())).copied();
        // ! a pack removed while it was chosen lets every piece back
        let chosen = self.pack.as_ref().and_then(|id| self.packs.packs.iter().position(|p| p.id == *id));
        let mut shown: Vec<usize> = library
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| self.tab.holds(&p.kind))
            .filter(|(_, p)| self.folder.is_empty() || p.folder == self.folder)
            .filter(|(_, p)| chosen.is_none_or(|i| self.packs.packs[i].pieces.iter().any(|(kind, name)| *kind == p.kind && *name == p.name)))
            .filter(|(_, p)| self.state.is_none() || p.state == self.state.unwrap())
            .filter(|(_, p)| {
                self.tag
                    .as_ref()
                    .is_none_or(|t| p.tags.iter().any(|tag| tag == t))
            })
            .filter(|(_, p)| search.is_empty() || p.name.to_lowercase().contains(&search))
            .map(|(i, _)| i)
            .collect();
        if chosen.is_none() {
            shown.sort_by_key(|i| owner(&library.pieces[*i]).unwrap_or(usize::MAX));
        }
        shown
    }

    /// Arrow keys walk the grid and fire each piece reached.
    fn arrow_keys(
        &mut self,
        ctx: &egui::Context,
        visible: &[usize],
        library: &Library,
        out: &mut Vec<Intent>,
    ) {
        if visible.is_empty() {
            self.cursor = None;
            return;
        }
        let (right, left, down, up) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowUp),
            )
        });
        if !(right || left || down || up) {
            return;
        }
        let here = self.cursor.as_ref().and_then(|k| {
            visible
                .iter()
                .position(|i| piece_key(&library.pieces[*i]) == *k)
        });
        let next = match (here, right || down, left || up) {
            (Some(i), true, _) => (i + 1).min(visible.len() - 1),
            (Some(i), _, true) => i.saturating_sub(1),
            (Some(_), false, false) | (None, _, _) => {
                return;
            }
        };
        let piece = &library.pieces[visible[next]];
        self.cursor = Some(piece_key(piece));
        out.push(Intent::Fire {
            kind: piece.kind.clone(),
            name: piece.name.clone(),
        });
    }

    fn grid(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        library: &Library,
        visible: &[usize],
        on_air: Option<&OnAir>,
        out: &mut Vec<Intent>,
    ) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            egui::ScrollArea::vertical()
                .id_salt("manager-grid")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let w = ui.available_width();
                    let per = ((w + GAP) / (TILE + GAP)).floor().max(1.0) as usize;
                    let tile = (w - GAP * (per as f32 - 1.0)) / per as f32;
                    let tall = tile * 9.0 / 16.0 + 34.0;

                    // the looks first: they are the saved scenes, fired with one tap
                    if !library.looks.is_empty() {
                        ui.label(egui::RichText::new("LOOKS").color(TEAL).size(12.0));
                        ui.add_space(GAP);
                        self.looks(ui, w, per, tile, library, on_air, out);
                        ui.add_space(GAP);
                    }
                    let owned: Vec<Option<usize>> = {
                        let owners = self.owners();
                        let chosen = self.pack.as_ref().and_then(|id| self.packs.packs.iter().position(|p| p.id == *id));
                        visible.iter().map(|i| &library.pieces[*i]).map(|p| chosen.or_else(|| owners.get(&(p.kind.as_str(), p.name.as_str())).copied())).collect()
                    };
                    let mut from = 0;
                    for run in owned.chunk_by(|a, b| a == b) {
                        let these = &visible[from..from + run.len()];
                        from += run.len();
                        let pack = run[0].map(|i| self.packs.packs[i].name.clone());
                        let (title, color) = pack.as_ref().map_or(("PIECES", DIM), |name| (name.as_str(), TEAL));
                        ui.label(egui::RichText::new(title).color(color).size(12.0));
                        ui.add_space(GAP);
                        for row in these.chunks(per) {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(w, tall + GAP), egui::Sense::hover());
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        for (j, idx) in row.iter().enumerate() {
                            let piece = &library.pieces[*idx];
                            let at = egui::Rect::from_min_size(
                                egui::pos2(r.left() + j as f32 * (tile + GAP), r.top()),
                                egui::vec2(tile, tall),
                            );
                            self.tile(ui, at, piece, pack.as_deref(), out);
                        }
                        }
                        ui.add_space(GAP);
                    }
                });
        });
    }

    /// The saved looks: a tile each, with the scene's picture, fired with one
    /// tap, renamed and deleted.
    #[allow(clippy::too_many_arguments)]
    fn looks(
        &mut self,
        ui: &mut egui::Ui,
        w: f32,
        per: usize,
        tile: f32,
        library: &Library,
        _on_air: Option<&OnAir>,
        out: &mut Vec<Intent>,
    ) {
        let tall = tile * 9.0 / 16.0 + 34.0;
        for row in library.looks.chunks(per) {
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, tall + GAP), egui::Sense::hover());
            for (j, look) in row.iter().enumerate() {
                let at = egui::Rect::from_min_size(
                    egui::pos2(r.left() + j as f32 * (tile + GAP), r.top()),
                    egui::vec2(tile, tall),
                );
                let hit = ui.interact(
                    at,
                    egui::Id::unique(("manager-look", &look.name)),
                    egui::Sense::click(),
                );
                if hit.clicked() {
                    out.push(Intent::FireLook(look.name.clone()));
                }
                let p = ui.painter();
                p.rect_filled(at, 2.0, egui::Color32::from_rgb(2, 3, 4));
                let pic = egui::Rect::from_min_size(at.min, egui::vec2(tile, tile * 9.0 / 16.0));
                let key = thumb_key(&look.scene.kind, &look.scene.name);
                if let Some(tex) = self.thumbs.get(&key) {
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    p.image(tex.id(), pic, uv, egui::Color32::WHITE);
                } else {
                    out.push(Intent::Thumb {
                        kind: look.scene.kind.clone(),
                        name: look.scene.name.clone(),
                    });
                }
                let font = egui::FontId::proportional(10.0);
                p.text(
                    egui::pos2(at.left() + 3.0, at.bottom() - 24.0),
                    egui::Align2::LEFT_CENTER,
                    fit(p, &look.name, &font, tile - 6.0),
                    font,
                    egui::Color32::WHITE,
                );
                p.rect_stroke(
                    at,
                    2.0,
                    egui::Stroke::new(2.0, MAGENTA),
                    egui::StrokeKind::Inside,
                );
                // rename and delete
                let half = (tile - GAP) / 2.0;
                let ren = egui::Rect::from_min_size(
                    egui::pos2(at.left() + 2.0, at.bottom() - 20.0),
                    egui::vec2(half, 16.0),
                );
                let del = egui::Rect::from_min_size(
                    egui::pos2(ren.right() + GAP, at.bottom() - 20.0),
                    egui::vec2(half, 16.0),
                );
                if button(
                    ui,
                    ren,
                    ("manager", "look-rename", &look.name),
                    "RENAME",
                    BtnLook::Plain,
                    9.0,
                ) {
                    self.rename = Some((look.name.clone(), look.name.clone()));
                }
                if button(
                    ui,
                    del,
                    ("manager", "look-delete", &look.name),
                    "DELETE",
                    BtnLook::Danger,
                    9.0,
                ) {
                    out.push(Intent::DeleteLook(look.name.clone()));
                }
            }
        }
    }

    /// One piece: its picture (tap to fire), its name, and its state badge.
    fn tile(&mut self, ui: &mut egui::Ui, at: egui::Rect, piece: &Piece, pack: Option<&str>, out: &mut Vec<Intent>) {
        let can = piece.kind == "cut" || (piece.kind == "scene" && piece.source);
        let hit = ui.interact(
            at,
            egui::Id::unique(("manager-piece", &piece.kind, &piece.name)),
            // ! on a touch screen a drag scrolls
            if can && !ui.input(|i| i.has_touch_screen()) { egui::Sense::click_and_drag() } else { egui::Sense::click() },
        );
        let this = (piece.kind.clone(), piece.name.clone());
        hit.dnd_set_drag_payload(this.clone());
        if let Some(picked) = &mut self.picked {
            if hit.clicked() && can {
                match picked.iter().position(|p| *p == this) {
                    Some(at) => drop(picked.remove(at)),
                    None => picked.push(this.clone()),
                }
            }
        } else if hit.clicked() {
            out.push(Intent::Fire {
                kind: piece.kind.clone(),
                name: piece.name.clone(),
            });
        }
        let p = ui.painter();
        p.rect_filled(at, 2.0, egui::Color32::from_rgb(2, 3, 4));
        let pic =
            egui::Rect::from_min_size(at.min, egui::vec2(at.width(), at.width() * 9.0 / 16.0));
        let key = thumb_key(&piece.kind, &piece.name);
        if let Some(tex) = self.thumbs.get(&key) {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            p.image(tex.id(), pic, uv, egui::Color32::WHITE);
        } else if piece.thumb {
            out.push(Intent::Thumb {
                kind: piece.kind.clone(),
                name: piece.name.clone(),
            });
            p.rect_filled(pic, 0.0, RAISED);
            p.text(
                pic.center(),
                egui::Align2::CENTER_CENTER,
                short_name(&piece.name),
                egui::FontId::proportional(11.0),
                DIM,
            );
        } else {
            p.rect_filled(pic, 0.0, RAISED);
            p.text(
                pic.center(),
                egui::Align2::CENTER_CENTER,
                "no picture",
                egui::FontId::proportional(11.0),
                DIM,
            );
        }

        // the name, and the state badge it cycles through
        let font = egui::FontId::proportional(10.0);
        p.text(
            egui::pos2(at.left() + 3.0, pic.bottom() + 10.0),
            egui::Align2::LEFT_CENTER,
            fit(p, short_name(&piece.name), &font, at.width() - 34.0),
            font,
            egui::Color32::WHITE,
        );
        // its pack, or its folder, dimmer, under the name
        let from = pack.unwrap_or(&piece.folder);
        if !from.is_empty() {
            p.text(
                egui::pos2(at.left() + 3.0, pic.bottom() + 22.0),
                egui::Align2::LEFT_CENTER,
                fit(
                    p,
                    from,
                    &egui::FontId::proportional(9.0),
                    at.width() - 34.0,
                ),
                egui::FontId::proportional(9.0),
                if pack.is_some() { TEAL } else { DIM },
            );
        }

        let badge = egui::Rect::from_min_size(
            egui::pos2(at.right() - 30.0, pic.bottom() + 2.0),
            egui::vec2(26.0, 26.0),
        );
        let (color, mark) = match piece.state {
            PieceState::New => (LINE, "·"),
            PieceState::Keep => (GREEN, "✓"),
            PieceState::Hide => (RED, "✕"),
        };
        if let Some(picked) = &self.picked {
            let p = ui.painter();
            if picked.contains(&this) {
                p.rect_stroke(at, 2.0, egui::Stroke::new(3.0, TEAL), egui::StrokeKind::Inside);
                p.rect_filled(badge, 4.0, TEAL);
                p.text(badge.center(), egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(14.0), egui::Color32::WHITE);
            } else if !can {
                p.rect_filled(at, 2.0, egui::Color32::from_black_alpha(170));
            }
            return;
        }
        let resp = ui.interact(
            badge,
            egui::Id::unique(("manager-state", &piece.kind, &piece.name)),
            egui::Sense::click(),
        );
        let p = ui.painter();
        p.rect_filled(badge, 4.0, color);
        p.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            mark,
            egui::FontId::proportional(14.0),
            egui::Color32::WHITE,
        );
        if resp.clicked() {
            // one tap keeps, the next hides, the next is new again
            let next = match piece.state {
                PieceState::New => PieceState::Keep,
                PieceState::Keep => PieceState::Hide,
                PieceState::Hide => PieceState::New,
            };
            out.push(Intent::Patch {
                kind: piece.kind.clone(),
                name: piece.name.clone(),
                patch: Patch {
                    state: Some(next),
                    tags: None,
                    checked: None,
                },
            });
        }
    }
}

/// The pieces' counts by state.
fn counts(pieces: &[Piece]) -> (usize, usize, usize) {
    let mut new_c = 0;
    let mut keep_c = 0;
    let mut hide_c = 0;
    for p in pieces {
        match p.state {
            PieceState::New => new_c += 1,
            PieceState::Keep => keep_c += 1,
            PieceState::Hide => hide_c += 1,
        }
    }
    (new_c, keep_c, hide_c)
}

fn thumb_key(kind: &str, name: &str) -> String {
    format!("{kind}/{name}")
}

fn piece_key(piece: &Piece) -> String {
    thumb_key(&piece.kind, &piece.name)
}

/// A look under a new name (the rename half before the old name is deleted).
fn renamed(library: &Library, from: &str, to: &str) -> Look {
    let mut look = library
        .looks
        .iter()
        .find(|l| l.name == from)
        .cloned()
        .unwrap_or_else(|| Look {
            name: to.to_owned(),
            scene: SceneRef {
                kind: String::new(),
                name: String::new(),
            },
            cut: String::new(),
            text: String::new(),
            settings: Default::default(),
            updated: String::new(),
        });
    look.name = to.to_owned();
    look
}

// ----------------------------------------------------------------- helpers
// The tracker's button and fit, mirrored so the two pages draw the same.

#[derive(Clone, Copy)]
enum BtnLook {
    Plain,
    On,
    Call,
    Danger,
}

/// One pack's line, its buttons beneath on a phone; the button pressed.
fn pack_row(ui: &mut egui::Ui, id: &str, name: &str, about: &str, buttons: &[(&'static str, BtnLook)]) -> Option<&'static str> {
    let narrow = ui.available_width() < 640.0 && buttons.len() > 1;
    let tall = (TOUCH + GAP * 2.0) * if narrow { 2.0 } else { 1.0 };
    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tall), egui::Sense::hover());
    let row = row.shrink2(egui::vec2(0.0, GAP / 2.0));
    ui.painter().rect_filled(row, 4.0, PANEL);
    let (words, line) = if narrow { row.split_top_bottom_at_fraction(0.5) } else { (row, row) };
    let mut right = row.right() - GAP;
    let mut pressed = None;
    for (i, (label, look)) in buttons.iter().enumerate().rev() {
        let at = egui::Rect::from_min_max(egui::pos2(right - 80.0, line.top() + 3.0), egui::pos2(right, line.bottom() - 3.0));
        if button(ui, at, ("manager", "pack", id, i), label, *look, 12.0) {
            pressed = Some(*label);
        }
        right = at.left() - GAP;
    }
    if narrow {
        right = row.right();
    }
    let p = ui.painter();
    let (big, small) = (egui::FontId::proportional(15.0), egui::FontId::monospace(11.0));
    let left = row.left() + GAP * 1.5;
    p.text(egui::pos2(left, words.center().y - 1.0), egui::Align2::LEFT_BOTTOM, fit(p, name, &big, right - left), big, TEXT);
    p.text(egui::pos2(left, words.center().y + 4.0), egui::Align2::LEFT_TOP, fit(p, about, &small, right - left), small, DIM);
    pressed
}

fn button(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    look: BtnLook,
    size: f32,
) -> bool {
    let resp = ui.interact(rect, egui::Id::unique(id), egui::Sense::click());
    let down = resp.is_pointer_button_down_on();
    let (fill, line, ink) = match look {
        BtnLook::Plain => (RAISED, LINE, TEXT),
        BtnLook::On => (TEAL, TEAL, egui::Color32::WHITE),
        BtnLook::Call => (scale(ORANGE, 0.35), ORANGE, egui::Color32::WHITE),
        BtnLook::Danger => (scale(RED, 0.22), scale(RED, 0.7), TEXT),
    };
    let fill = if down { lighten(fill) } else { fill };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, fill);
    p.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, line),
        egui::StrokeKind::Inside,
    );
    let font = egui::FontId::proportional(size);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        fit(p, label, &font, rect.width() - 6.0),
        font,
        ink,
    );
    resp.clicked()
}

fn fit(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let width = |s: String| {
        p.layout_no_wrap(s, font.clone(), egui::Color32::WHITE)
            .size()
            .x
    };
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

fn scale(c: egui::Color32, f: f32) -> egui::Color32 {
    let s = |v: u8| (f32::from(v) * f).round().clamp(0.0, 255.0) as u8;
    egui::Color32::from_rgb(s(c.r()), s(c.g()), s(c.b()))
}

fn lighten(c: egui::Color32) -> egui::Color32 {
    let s = |v: u8| v.saturating_add(38);
    egui::Color32::from_rgba_premultiplied(s(c.r()), s(c.g()), s(c.b()), c.a())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_derived_by_kind() {
        assert_eq!(folder_of("preset", "Geiss/Geiss - X.milk"), "Geiss");
        assert_eq!(folder_of("preset", "plain.milk"), "");
        assert_eq!(folder_of("scene", "native/bz"), "native");
        assert_eq!(folder_of("cut", "dead-bz"), "dead");
        assert_eq!(folder_of("cut", "gasket-1"), "gasket");
        assert_eq!(folder_of("cut", "plain"), "");
        assert_eq!(folder_of("cut", "10-sand-plate"), "");
    }

    #[test]
    fn short_names_lose_the_path_and_extension() {
        assert_eq!(short_name("Geiss/Geiss - X.milk"), "Geiss - X");
        assert_eq!(short_name("native/bz"), "bz");
        assert_eq!(short_name("dead-bz"), "dead-bz");
    }

    #[test]
    fn settings_take_the_drawer_and_leave_the_rest() {
        use serde_json::{json, Value};
        let controls = vec![
            Control {
                key: "art".into(),
                label: "ART".into(),
                value: Setting::On(true),
                options: vec![],
            },
            Control {
                key: "viz.opacity".into(),
                label: "V1Z".into(),
                value: Setting::Level(0.8),
                options: vec![],
            },
            Control {
                key: "cut".into(),
                label: "CUT".into(),
                value: Setting::Pick("strobe".into()),
                options: vec![],
            },
            Control {
                key: "lights.address".into(),
                label: "ADDRESS".into(),
                value: Setting::Stepper {
                    value: 47,
                    min: 1,
                    max: 512,
                    step: 1,
                },
                options: vec![],
            },
            Control {
                key: "v1z.next".into(),
                label: "NEXT".into(),
                value: Setting::Press,
                options: vec![],
            },
            Control {
                key: "output.mode".into(),
                label: "MODE".into(),
                value: Setting::Pick("1280x720 60".into()),
                options: vec![],
            },
        ];
        let settings = settings_from_controls(&controls);
        assert!(!settings.contains_key("output.mode"));
        assert_eq!(settings["art"], Value::Bool(true));
        assert_eq!(settings["viz.opacity"].as_f64().unwrap() as f32, 0.8);
        assert_eq!(settings["cut"], Value::String("strobe".into()));
        assert_eq!(settings["lights.address"], json!(47));
        assert!(!settings.contains_key("v1z.next"));
        // and back, through the control's shape
        for c in &controls {
            if let Some(v) = settings.get(&c.key) {
                assert_eq!(setting_for(c, v), Some(c.value.clone()));
            }
        }
    }

    #[test]
    fn state_round_trips_the_contract() {
        for (state, word) in [
            (PieceState::New, "new"),
            (PieceState::Keep, "keep"),
            (PieceState::Hide, "hide"),
        ] {
            assert_eq!(
                serde_json::to_string(&state).unwrap(),
                format!("\"{word}\"")
            );
            let back: PieceState = serde_json::from_str(&format!("\"{word}\"")).unwrap();
            assert_eq!(back, state);
        }
    }
    fn piece(kind: &str, name: &str) -> Piece {
        Piece {
            kind: kind.to_owned(),
            name: name.to_owned(),
            rev: String::new(),
            folder: folder_of(kind, name),
            state: PieceState::New,
            tags: Vec::new(),
            checked: None,
            thumb: false,
            source: false,
        }
    }

    fn shelf() -> Library {
        Library {
            pieces: vec![
                piece("scene", "native/bz"),
                piece("scene", "native/mandelbrot"),
                piece("preset", "Dancer/Aurora/a.milk"),
                piece("preset", "Dancer/Aurora/b.milk"),
                piece("preset", "Fractal/c.milk"),
                piece("preset", "loose.milk"),
                piece("cut", "dead-bz"),
                piece("cut", "dead-helix"),
                piece("cut", "gasket-1"),
                piece("cut", "plain"),
            ],
            looks: Vec::new(),
        }
    }

    fn names(m: &Manager, l: &Library) -> Vec<String> {
        m.filter(l)
            .into_iter()
            .map(|i| l.pieces[i].name.clone())
            .collect()
    }

    #[test]
    fn a_shelf_shows_only_its_own_kinds() {
        let (l, mut m) = (shelf(), Manager::new());
        // it opens on the scenes: native scenes and presets, never a cut
        assert_eq!(names(&m, &l).len(), 6);
        assert!(m.filter(&l).iter().all(|i| l.pieces[*i].kind != "cut"));
        m.set_tab(Tab::Cuts);
        assert_eq!(
            names(&m, &l),
            ["dead-bz", "dead-helix", "gasket-1", "plain"]
        );
    }

    #[test]
    fn folders_belong_to_the_shelf() {
        let (l, mut m) = (shelf(), Manager::new());
        assert_eq!(m.folders(&l), ["Dancer/Aurora", "Fractal", "native"]);
        m.set_tab(Tab::Cuts);
        assert_eq!(m.folders(&l), ["dead", "gasket"]);
    }

    #[test]
    fn a_pack_is_a_place_on_both_shelves() {
        let (l, mut m) = (shelf(), Manager::new());
        let pack = |id: &str, pieces: &[(&str, &str)]| ShelfPack { id: id.into(), name: id.to_uppercase(), pieces: pieces.iter().map(|(k, n)| ((*k).into(), (*n).into())).collect(), ..Default::default() };
        m.packs.packs = vec![pack("one", &[("cut", "plain"), ("scene", "native/mandelbrot")]), pack("two", &[("cut", "gasket-1"), ("cut", "plain")])];
        let place = |id: &str| (id.to_owned(), id.to_uppercase());
        assert_eq!(m.packs_here(&l), [place("one")]);
        assert_eq!(names(&m, &l)[0], "native/mandelbrot");
        m.set_tab(Tab::Cuts);
        assert_eq!(m.packs_here(&l), [place("one"), place("two")]);
        assert_eq!(names(&m, &l), ["plain", "gasket-1", "dead-bz", "dead-helix"]);
        assert_eq!(m.folders(&l), ["dead"]);
        m.set_pack("one");
        assert_eq!(names(&m, &l), ["plain"]);
        m.set_folder("dead");
        assert_eq!(names(&m, &l), ["dead-bz", "dead-helix"]);
        m.set_pack("two");
        assert_eq!(names(&m, &l), ["gasket-1", "plain"]);
        m.set_pack("one");
        m.packs.packs.remove(0);
        assert_eq!(names(&m, &l).len(), 4);
    }

    #[test]
    fn a_piece_dropped_on_a_pack_made_here_is_its_next_version() {
        let mut m = Manager::new();
        let (a, b) = (("cut".to_owned(), "a".to_owned()), ("scene".to_owned(), "native/b".to_owned()));
        let pack = |id: &str, url: &str| ShelfPack { id: id.into(), name: id.to_uppercase(), url: url.into(), pieces: vec![a.clone()], ..Default::default() };
        m.packs.packs = vec![pack("net", "http://a/net.zip"), pack("nye", "")];
        assert_eq!(m.drop_on("nye", b.clone()), Some(Intent::MakePack { name: "NYE".into(), pieces: vec![a.clone(), b.clone()] }));
        assert_eq!(m.drop_on("nye", a.clone()), None);
        assert!(m.said.contains("already in NYE"), "{}", m.said);
        assert_eq!(m.drop_on("net", b.clone()), None);
        assert!(m.said.contains("NET comes from a link"), "{}", m.said);
        m.tab = Tab::Scenes;
        assert!(m.packs_here(&shelf()).is_empty());
        m.dragging = true;
        assert_eq!(m.packs_here(&shelf()).len(), 2);
    }

    #[test]
    fn every_folder_listed_opens_on_something() {
        let l = shelf();
        for tab in [Tab::Scenes, Tab::Cuts] {
            let mut m = Manager::new();
            m.set_tab(tab);
            for folder in m.folders(&l) {
                m.set_folder(&folder);
                let shown = names(&m, &l);
                assert!(!shown.is_empty(), "{folder} is empty on {tab:?}");
                assert!(m
                    .filter(&l)
                    .iter()
                    .all(|i| l.pieces[*i].folder == folder && tab.holds(&l.pieces[*i].kind)));
            }
            // and "all" is the whole shelf again, loose pieces included
            m.set_folder("");
            assert_eq!(names(&m, &l).len(), if tab == Tab::Scenes { 6 } else { 4 });
        }
    }

    #[test]
    fn changing_shelf_lets_the_folder_go() {
        let (l, mut m) = (shelf(), Manager::new());
        m.set_folder("Fractal");
        assert_eq!(names(&m, &l), ["Fractal/c.milk"]);
        // the cuts have no Fractal folder: staying in it would show nothing
        m.set_tab(Tab::Cuts);
        assert_eq!(names(&m, &l).len(), 4);
        // choosing the shelf already open keeps the folder
        m.set_folder("dead");
        m.set_tab(Tab::Cuts);
        assert_eq!(names(&m, &l), ["dead-bz", "dead-helix"]);
    }

    #[test]
    fn search_and_state_narrow_within_the_shelf() {
        let (mut l, mut m) = (shelf(), Manager::new());
        l.pieces[2].state = PieceState::Keep;
        m.state = Some(PieceState::Keep);
        assert_eq!(names(&m, &l), ["Dancer/Aurora/a.milk"]);
        m.state = None;
        m.search = "BZ".into();
        assert_eq!(names(&m, &l), ["native/bz"]);
        m.set_tab(Tab::Cuts);
        assert_eq!(names(&m, &l), ["dead-bz"]);
    }
}
