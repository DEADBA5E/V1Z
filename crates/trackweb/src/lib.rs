//! The tracker in a browser. It is the droid's tracker, the same code: the
//! droid sends the model it draws from, this draws it and sends back what was
//! touched. Cues are the droid's to keep; the two pass them by stamp.
#![cfg(target_arch = "wasm32")]

use eframe::egui;
use eframe::wasm_bindgen::{self, prelude::*};
use std::sync::{Arc, Mutex};
use tracker::manager::{self, Library, OnAir};
use tracker::sync::{Action, CueSync};
use tracker::wire::{Heavy, Live};
use tracker::{CueAction, Intent, Model, Sheet, Thumb, Tracker};

const LIVE_EVERY: f64 = 0.08;

#[derive(Default)]
struct Inbox {
    live: Option<Live>,
    heavy: Option<Heavy>,
    sheet: Option<Sheet>,
    /// The stamp the droid answered our cue post with.
    ack: Option<u64>,
    thumbs: Vec<Thumb>,
    live_out: bool,
    heavy_out: bool,
    sheet_out: bool,
    /// The tape's columns fetched for a range, with the grid version they
    /// were asked under and the index they start at.
    columns: Option<(u64, u32, Vec<[u8; 3]>)>,
    columns_out: bool,
}

struct App {
    tracker: Tracker,
    inbox: Arc<Mutex<Inbox>>,
    live: Live,
    heavy: Heavy,
    model: Model,
    asked: f64,
    /// Keeps this tracker's cues and the droid's the same.
    sync: CueSync,
    thumbs_for: usize,
    /// Scene pictures asked for, once each.
    pictures: std::collections::HashSet<String>,
    /// The tape's waveform, as this tracker holds it: how many of the heavy
    /// detail's columns are heard, and the grid version they belong to.
    tape: u32,
    tape_grid: u64,
}

fn get<T: serde::de::DeserializeOwned + Send + 'static>(
    ctx: &egui::Context,
    url: &str,
    done: impl FnOnce(Option<T>) + Send + 'static,
) {
    let ctx = ctx.clone();
    ehttp::fetch(ehttp::Request::get(url), move |res| {
        let value = res
            .ok()
            .filter(|r| r.ok)
            .and_then(|r| serde_json::from_slice(&r.bytes).ok());
        done(value);
        ctx.request_repaint();
    });
}

/// Fetch a small picture and hand it to the tracker under `name`.
fn fetch_picture(ctx: &egui::Context, to: &Arc<Mutex<Inbox>>, url: String, name: String) {
    let (to, ctx) = (to.clone(), ctx.clone());
    ehttp::fetch(ehttp::Request::get(url), move |res| {
        let Ok(res) = res else { return };
        let Ok(img) = image::load_from_memory(&res.bytes) else {
            return;
        };
        let img = img.thumbnail(160, 90).to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        to.lock().unwrap().thumbs.push(Thumb {
            name,
            size,
            rgba: Arc::new(img.into_raw()),
        });
        ctx.request_repaint();
    });
}

fn post<T: serde::Serialize>(url: &str, value: &T) {
    let Ok(body) = serde_json::to_vec(value) else {
        return;
    };
    let mut req = ehttp::Request::post(url, body);
    req.headers.insert("Content-Type", "application/json");
    ehttp::fetch(req, |_| {});
}

/// Post a sheet and hand the droid's answer — the stamp it produced — back,
/// so an edit stays pending until the droid has acknowledged it.
fn post_sheet(url: &str, value: &Sheet, to: &Arc<Mutex<Inbox>>) {
    let Ok(body) = serde_json::to_vec(value) else {
        return;
    };
    let mut req = ehttp::Request::post(url, body);
    req.headers.insert("Content-Type", "application/json");
    let to = to.clone();
    ehttp::fetch(req, move |res| {
        let stamp = res
            .ok()
            .filter(|r| r.ok)
            .and_then(|r| serde_json::from_slice::<u64>(&r.bytes).ok());
        if let Some(stamp) = stamp {
            to.lock().unwrap().ack = Some(stamp);
        }
    });
}

impl App {
    fn new() -> Self {
        Self {
            tracker: {
                let mut t = Tracker::new(None);
                t.keyboard = true;
                // /play is the controller: the drawers with no lanes
                let path = web_sys::window()
                    .and_then(|w| w.location().pathname().ok())
                    .unwrap_or_default();
                t.set_drawers_only(path.starts_with("/play"));
                t
            },
            inbox: Arc::default(),
            live: Live::default(),
            heavy: Heavy::default(),
            model: Model::default(),
            asked: f64::MIN,
            sync: CueSync::new(),
            thumbs_for: 0,
            pictures: Default::default(),
            tape: 0,
            tape_grid: 0,
        }
    }

    fn take(&mut self, ctx: &egui::Context, now: f64) {
        let (live, heavy, thumbs, columns) = {
            let mut inbox = self.inbox.lock().unwrap();
            (
                inbox.live.take(),
                inbox.heavy.take(),
                std::mem::take(&mut inbox.thumbs),
                inbox.columns.take(),
            )
        };
        let mut changed = !thumbs.is_empty();
        self.model.thumbs.extend(thumbs);
        if let Some(heavy) = heavy {
            self.heavy = heavy;
            // the heavy half is the tape's base: where its waveform stood
            // when the droid wrote it out
            self.tape = self.heavy.tape;
            self.tape_grid = self.heavy.tape_grid;
            changed = true;
        }
        if let Some(live) = live {
            self.live = live;
            changed = true;
        }
        if let Some((grid, from, cols)) = columns {
            // splice them in, unless the tape moved on since they were asked
            if grid == self.tape_grid {
                let full = self.live.shape[1];
                let detail = &mut self.heavy.detail;
                if detail.len() < full {
                    detail.resize(full, [0; 3]);
                }
                let end = ((from as usize) + cols.len()).min(detail.len());
                if (from as usize) < end {
                    detail[from as usize..end].copy_from_slice(&cols[..end - from as usize]);
                }
                self.tape = self.tape.max(end as u32);
                changed = true;
            }
        }
        if changed {
            let thumbs = std::mem::take(&mut self.model.thumbs);
            self.model = self.live.model.clone();
            self.model.thumbs = thumbs;
            // the heavy half, when it is this track's (an older one is better than none for the lists)
            self.model.presets.clone_from(&self.heavy.presets);
            self.model.cuts.clone_from(&self.heavy.cuts);
            if self.heavy.track == self.model.track {
                self.model.columns.clone_from(&self.heavy.columns);
                self.model.detail.clone_from(&self.heavy.detail);
                self.model.grid.clone_from(&self.heavy.grid);
            }
        }

        let mut inbox = self.inbox.lock().unwrap();
        if !inbox.live_out && now - self.asked >= LIVE_EVERY {
            inbox.live_out = true;
            self.asked = now;
            let to = self.inbox.clone();
            get::<Live>(ctx, "/api/tracker/live", move |live| {
                let mut inbox = to.lock().unwrap();
                inbox.live_out = false;
                if live.is_some() {
                    inbox.live = live;
                }
            });
        }
        if !inbox.heavy_out && !self.live.fits(&self.heavy) {
            inbox.heavy_out = true;
            let to = self.inbox.clone();
            get::<Heavy>(ctx, "/api/tracker/heavy", move |heavy| {
                let mut inbox = to.lock().unwrap();
                inbox.heavy_out = false;
                if heavy.is_some() {
                    inbox.heavy = heavy;
                }
            });
        }
        if !inbox.columns_out
            && self.live.model.live
            && self.live.model.tape_grid == self.tape_grid
            && self.live.model.tape > self.tape
        {
            inbox.columns_out = true;
            let grid = self.tape_grid;
            let from = self.tape;
            let to = self.live.model.tape;
            let url = format!("/api/tracker/columns?from={from}&to={to}");
            let inbox = self.inbox.clone();
            get::<Vec<[u8; 3]>>(ctx, &url, move |cols| {
                let mut inbox = inbox.lock().unwrap();
                inbox.columns_out = false;
                if let Some(cols) = cols {
                    inbox.columns = Some((grid, from, cols));
                }
            });
        }
        drop(inbox);

        // a picture for each cut, asked for once the cuts are known
        if self.thumbs_for != self.heavy.cuts.len() {
            self.thumbs_for = self.heavy.cuts.len();
            for name in self.heavy.cuts.clone() {
                fetch_picture(ctx, &self.inbox, format!("/cuts/thumbs/{name}.jpg"), name);
            }
        }
    }

    fn fetch_scenes(&mut self, ctx: &egui::Context, names: Vec<String>) {
        for name in names {
            if !self.pictures.insert(name.clone()) {
                continue;
            }
            let path: String = name
                .bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                        (b as char).to_string()
                    }
                    b => format!("%{b:02X}"),
                })
                .collect();
            fetch_picture(ctx, &self.inbox, format!("/tracker/scene/{path}.jpg"), name);
        }
    }

    /// Keep this tracker's cues and the droid's the same: an edit here goes
    /// to the droid, a change there comes here.
    fn sync_cues(&mut self, ctx: &egui::Context, now: f64) {
        let (theirs, ack) = {
            let mut inbox = self.inbox.lock().unwrap();
            (inbox.sheet.take(), inbox.ack.take())
        };

        let actions = self.sync.step(
            &mut self.tracker,
            now,
            self.live.stamp,
            &self.live.model.track,
            theirs,
            ack,
        );

        let mut fetch = false;
        for action in actions {
            match action {
                Action::Fetch => fetch = true,
                Action::Post(sheet) => post_sheet("/api/tracker/cues", &sheet, &self.inbox),
            }
        }
        if fetch {
            let mut inbox = self.inbox.lock().unwrap();
            if !inbox.sheet_out {
                inbox.sheet_out = true;
                let to = self.inbox.clone();
                get::<Sheet>(ctx, "/api/tracker/cues", move |sheet| {
                    let mut inbox = to.lock().unwrap();
                    inbox.sheet_out = false;
                    inbox.sheet = sheet;
                });
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.take(&ctx, now);
        for intent in self.tracker.ui(&ctx, &self.model, None, now) {
            match intent {
                // pictures are fetched here: the droid serves each beside its preset
                tracker::Intent::Thumbs(names) => self.fetch_scenes(&ctx, names),
                intent => post("/api/tracker/intent", &intent),
            }
        }
        self.sync_cues(&ctx, now);
        place_preview(self.tracker.preview_rect());
        ctx.request_repaint();
    }
}

// ----------------------------------------------------------------- manager
// The scene and cut browser, at /manager. It speaks the library contract
// (`/api/v1z/…`, one base constant) for the library, and the tracker's own
// routes for what only the droid has: what is on air (to SAVE LOOK) and the
// fire intents (to judge on the projector).

/// The library contract's base. One constant, so the same page can be served
/// against another server that speaks the contract.
const LIBRARY_API: &str = "/api/v1z";

/// A name as a query parameter: percent-encoded, so a slash or a space in a
/// preset's path survives the trip.
fn enc(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect()
}

fn patch_json<T: serde::Serialize>(url: String, value: &T) {
    let Ok(body) = serde_json::to_vec(value) else {
        return;
    };
    let mut req = ehttp::Request::post(url, body);
    req.method = "PATCH".to_owned();
    req.headers.insert("Content-Type", "application/json");
    ehttp::fetch(req, |_| {});
}

fn put_json<T: serde::Serialize>(url: String, value: &T) {
    let Ok(body) = serde_json::to_vec(value) else {
        return;
    };
    let mut req = ehttp::Request::post(url, body);
    req.method = "PUT".to_owned();
    req.headers.insert("Content-Type", "application/json");
    ehttp::fetch(req, |_| {});
}

fn delete_json(url: String) {
    let mut req = ehttp::Request::post(url, vec![]);
    req.method = "DELETE".to_owned();
    ehttp::fetch(req, |_| {});
}

#[derive(serde::Deserialize, Default)]
struct CutText {
    #[serde(default)]
    text: String,
}

#[derive(Default)]
struct ManagerInbox {
    library: Option<Library>,
    live: Option<Live>,
    text: Option<String>,
    thumbs: Vec<(String, String, [usize; 2], Vec<u8>)>,
    library_out: bool,
    live_out: bool,
    text_out: bool,
    packs: Option<manager::Packs>,
    account: Option<Vec<manager::AccountPack>>,
    said: Option<String>,
}

struct ManagerApp {
    manager: manager::Manager,
    inbox: Arc<Mutex<ManagerInbox>>,
    library: Library,
    live: Option<Live>,
    cut_text: String,
    asked_library: f64,
    asked_live: f64,
    asked_text: f64,
    thumbs: std::collections::HashSet<String>,
    asked_packs: f64,
}

impl ManagerApp {
    fn new() -> Self {
        Self {
            manager: manager::Manager::new(),
            inbox: Arc::default(),
            library: Library::default(),
            live: None,
            cut_text: String::new(),
            asked_library: f64::MIN,
            asked_live: f64::MIN,
            asked_text: f64::MIN,
            thumbs: Default::default(),
            asked_packs: f64::MIN,
        }
    }

    fn on_air(&self) -> Option<OnAir> {
        self.live.as_ref().map(|live| OnAir {
            scene: live.model.preset.clone(),
            cut: live.model.cut.clone(),
            text: self.cut_text.clone(),
            controls: live.model.controls.clone(),
        })
    }

    /// The packs here, often; the account's, which are far away, once.
    fn poll_packs(&mut self, ctx: &egui::Context, now: f64) {
        let first = self.asked_packs == f64::MIN;
        if now - self.asked_packs >= 1.0 {
            self.asked_packs = now;
            let to = self.inbox.clone();
            get(ctx, "/api/packs", move |packs| to.lock().unwrap().packs = packs);
        }
        if first {
            self.ask_account(ctx);
        }
        let (packs, account, said) = {
            let mut inbox = self.inbox.lock().unwrap();
            (inbox.packs.take(), inbox.account.take(), inbox.said.take())
        };
        if let Some(packs) = packs {
            self.manager.packs = packs;
        }
        if let Some(account) = account {
            self.manager.account = account;
        }
        if let Some(said) = said {
            self.manager.said = said;
            self.ask_account(ctx);
            self.thumbs.clear();
        }
    }

    fn ask_account(&self, ctx: &egui::Context) {
        let to = self.inbox.clone();
        get(ctx, "/api/packs/account", move |packs| to.lock().unwrap().account = packs);
    }

    fn pack(&self, method: &str, url: String, body: Vec<u8>) {
        #[derive(serde::Deserialize)]
        struct Said {
            said: String,
        }
        let mut req = ehttp::Request::post(url, body);
        req.method = method.to_owned();
        req.headers.insert("Content-Type", "application/json");
        let to = self.inbox.clone();
        ehttp::fetch(req, move |res| {
            let said = res.ok().and_then(|r| serde_json::from_slice::<Said>(&r.bytes).ok());
            to.lock().unwrap().said = Some(said.map_or("V1Z did not answer".into(), |s| s.said));
        });
    }

    fn poll(&mut self, ctx: &egui::Context, now: f64) {
        self.poll_packs(ctx, now);
        {
            let mut inbox = self.inbox.lock().unwrap();
            if !inbox.library_out && now - self.asked_library >= 0.5 {
                inbox.library_out = true;
                self.asked_library = now;
                let to = self.inbox.clone();
                get::<Library>(ctx, &format!("{LIBRARY_API}/library"), move |lib| {
                    let mut inbox = to.lock().unwrap();
                    inbox.library_out = false;
                    inbox.library = lib;
                });
            }
            if !inbox.live_out && now - self.asked_live >= 0.5 {
                inbox.live_out = true;
                self.asked_live = now;
                let to = self.inbox.clone();
                get::<Live>(ctx, "/api/tracker/live", move |live| {
                    let mut inbox = to.lock().unwrap();
                    inbox.live_out = false;
                    inbox.live = live;
                });
            }
            if !inbox.text_out && now - self.asked_text >= 1.0 {
                inbox.text_out = true;
                self.asked_text = now;
                let to = self.inbox.clone();
                get::<CutText>(ctx, "/api/cut-text", move |text| {
                    let mut inbox = to.lock().unwrap();
                    inbox.text_out = false;
                    inbox.text = text.map(|t| t.text);
                });
            }
        }
        let (library, live, text, thumbs) = {
            let mut inbox = self.inbox.lock().unwrap();
            (
                inbox.library.take(),
                inbox.live.take(),
                inbox.text.take(),
                std::mem::take(&mut inbox.thumbs),
            )
        };
        if let Some(library) = library {
            self.library = library;
        }
        if let Some(live) = live {
            self.live = Some(live);
        }
        if let Some(text) = text {
            self.cut_text = text;
        }
        for (kind, name, size, rgba) in thumbs {
            self.manager.push_thumb(&kind, &name, size, rgba);
        }
    }

    fn act(&mut self, intents: Vec<manager::Intent>) {
        for intent in intents {
            match intent {
                manager::Intent::Fire { kind, name } => {
                    let fire = if kind == "cut" {
                        Intent::Fire(CueAction::Cut(name))
                    } else {
                        Intent::Fire(CueAction::Preset(name))
                    };
                    post("/api/tracker/intent", &fire);
                }
                manager::Intent::FireLook(name) => {
                    post("/api/tracker/intent", &Intent::FireLook(name));
                }
                manager::Intent::Patch { kind, name, patch } => {
                    let url = format!(
                        "{LIBRARY_API}/piece?kind={}&name={}",
                        enc(&kind),
                        enc(&name)
                    );
                    patch_json(url, &patch);
                }
                manager::Intent::SaveLook(look) => {
                    let url = format!("{LIBRARY_API}/look?name={}", enc(&look.name));
                    put_json(url, &look);
                }
                manager::Intent::DeleteLook(name) => {
                    let url = format!("{LIBRARY_API}/look?name={}", enc(&name));
                    delete_json(url);
                }
                manager::Intent::Thumb { kind, name } => self.fetch_thumb(kind, name),
                manager::Intent::AddPack(url) => self.pack("POST", "/api/packs".into(), serde_json::json!({ "url": url }).to_string().into_bytes()),
                manager::Intent::RefreshPack(id) => self.pack("POST", format!("/api/packs/{id}/refresh"), vec![]),
                manager::Intent::MakePack { name, pieces } => self.pack("POST", "/api/packs/make".into(), serde_json::json!({ "name": name, "pieces": pieces }).to_string().into_bytes()),
                manager::Intent::DownloadPack(id) => {
                    let _ = web_sys::window().map(|w| w.location().set_href(&format!("/packs/{id}.zip")));
                }
                manager::Intent::OpenPng => {
                    let _ = web_sys::window().map(|w| w.location().set_href("/dig/png"));
                }
                manager::Intent::SavePack(id) => self.pack("POST", format!("/api/packs/{id}/save"), vec![]),
                manager::Intent::RemovePack(id) => self.pack("DELETE", format!("/api/packs/{id}"), vec![]),
            }
        }
    }

    fn fetch_thumb(&mut self, kind: String, name: String) {
        if !self.thumbs.insert(format!("{kind}/{name}")) {
            return;
        }
        let url = format!(
            "{LIBRARY_API}/thumb?kind={}&name={}",
            enc(&kind),
            enc(&name)
        );
        let to = self.inbox.clone();
        ehttp::fetch(ehttp::Request::get(url), move |res| {
            let Ok(res) = res else { return };
            let Ok(img) = image::load_from_memory(&res.bytes) else {
                return;
            };
            let img = img.thumbnail(320, 180).to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            to.lock()
                .unwrap()
                .thumbs
                .push((kind, name, size, img.into_raw()));
        });
    }
}

impl eframe::App for ManagerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.poll(&ctx, now);
        let on_air = self.on_air();
        let intents = self.manager.ui(&ctx, &self.library, on_air.as_ref());
        self.act(intents);
        ctx.request_repaint();
    }
}

/// The page's video of the output goes where the tracker drew its preview.
fn place_preview(at: Option<egui::Rect>) {
    let Some(video) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("preview"))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let style = video.style();
    let css = match at {
        Some(r) => format!(
            "display:block;left:{}px;top:{}px;width:{}px;height:{}px",
            r.left(),
            r.top(),
            r.width(),
            r.height()
        ),
        None => "display:none".into(),
    };
    if style.css_text() != css {
        style.set_css_text(&css);
    }
}

#[wasm_bindgen(start)]
pub async fn start() -> Result<(), JsValue> {
    let path = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .unwrap_or_default();
    if path.starts_with("/dig") || path.starts_with("/manager") {
        start_manager().await
    } else {
        start_tracker().await
    }
}

async fn start_tracker() -> Result<(), JsValue> {
    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("tracker"))
        .ok_or("no tracker canvas")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|_cc| Ok(Box::new(App::new()))),
        )
        .await
}

async fn start_manager() -> Result<(), JsValue> {
    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("manager"))
        .ok_or("no manager canvas")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|_cc| Ok(Box::new(ManagerApp::new()))),
        )
        .await
}

/// The headless-browser check drives this: prove, in a real browser against a
/// fake droid that drops the first POST, that a cue edit is retried until the
/// droid acknowledges it. `scripts/check-trackweb-sync.mjs` builds the wasm,
/// serves a fake droid and calls [`sync_check_start`], then reads
/// [`sync_check_result`]. Not part of the tracker's UI.
mod sync_check {
    use super::*;
    use std::sync::OnceLock;

    static RESULT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    pub(super) fn slot() -> &'static Mutex<Option<String>> {
        RESULT.get_or_init(|| Mutex::new(None))
    }

    /// The sheet the check posts: one cue the droid should end up holding.
    fn sheet() -> Sheet {
        Sheet {
            track: "check".into(),
            cues: vec![tracker::Cue {
                id: 1,
                beat: 5,
                action: tracker::CueAction::PresetNext,
                cut: None,
                transition: None,
                copilot: false,
            }],
            delay_ms: 0,
        }
    }

    pub(super) fn post(attempt: u32) {
        let body = serde_json::to_vec(&sheet()).unwrap();
        let mut req = ehttp::Request::post("/api/tracker/cues", body);
        req.headers.insert("Content-Type", "application/json");
        ehttp::fetch(req, move |res| {
            let ack = res
                .ok()
                .filter(|r| r.ok)
                .and_then(|r| serde_json::from_slice::<u64>(&r.bytes).ok());
            match ack {
                Some(stamp) => {
                    *slot().lock().unwrap() = Some(format!("ack {stamp} after {attempt} post(s)"));
                }
                None if attempt < 4 => retry(attempt + 1),
                None => {
                    *slot().lock().unwrap() = Some(format!("no ack after {attempt} posts"));
                }
            }
        });
    }

    fn retry(attempt: u32) {
        let again = Closure::wrap(Box::new(move || post(attempt)) as Box<dyn FnMut()>);
        let _ = web_sys::window().and_then(|w| {
            w.set_timeout_with_callback_and_timeout_and_arguments_0(
                again.as_ref().unchecked_ref(),
                150,
            )
            .ok()
        });
        again.forget();
    }
}

/// Start the headless-browser check's scenario (see [`sync_check_result`]).
#[wasm_bindgen]
pub fn sync_check_start() {
    *sync_check::slot().lock().unwrap() = None;
    sync_check::post(1);
}

/// The check's result once it has run: `Some("ack <stamp> after N post(s)")`.
#[wasm_bindgen]
pub fn sync_check_result() -> Option<String> {
    sync_check::slot().lock().unwrap().clone()
}
