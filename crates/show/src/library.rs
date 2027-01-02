//! The manager's library: the files that hold the decisions and the looks,
//! and the routes that serve the `/api/v1z/…` contract. The pure logic (the
//! state file, the looks file, the listing, the bounds) is in `droid` and
//! tested there; this is the droid's glue to the files on its storage.
//!
//! One list for hiding: `skipped.txt` is the single list of what NEXT,
//! RANDOM and the autopilot never deal. A piece's `hide` is being in it; the
//! rest of what the manager decides (keep, tags, the harness's checked
//! verdict) lives in a state file, keyed by kind then name.

use axum::Json;
use axum::extract::Query;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use droid::library::{self, Entry, State as Pieces};
use droid::looks::{self, Looks};
use droid::sync::Decisions;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tracker::manager::{Look, Patch, Piece, PieceState};

/// A source over 256 KB, or a thumb over 512 KB, is refused.
const MAX_SOURCE: usize = 256 * 1024;
const MAX_THUMB: usize = 512 * 1024;

/// The library listing the contract answers.
#[derive(serde::Serialize)]
pub struct Listing {
    pieces: Vec<Piece>,
    looks: Vec<Look>,
}

/// One piece's fixed facts: what it is, where its source lives (if it has
/// one), and whether it has a picture.
struct Meta {
    kind: String,
    name: String,
    source: Option<PathBuf>,
    thumb: bool,
}

/// The store: the files and the in-memory decisions, shared across the routes.
pub struct Store {
    root: PathBuf,
    presets: PathBuf,
    skipped: PathBuf,
    state_file: PathBuf,
    looks_file: PathBuf,
    /// Tells the frame loop a piece was hidden or unhidden, so it applies now.
    skip_tx: Option<std::sync::mpsc::Sender<(String, bool)>>,
    inner: Mutex<Inner>,
}

struct Inner {
    state: Pieces,
    skipped: BTreeSet<String>,
    looks: Looks,
    /// Every piece's fixed facts, built once and added to by the sync.
    meta: Vec<Meta>,
    /// The entries with their revs, built on the first listing.
    entries: Option<Vec<Entry>>,
}

/// Every piece's fixed facts, by kind then name.
fn metas(root: &Path, presets: &Path, preset_names: Vec<String>, cut_names: Vec<String>) -> Vec<Meta> {
    let mut meta = Vec::with_capacity(preset_names.len() + cut_names.len());
    for name in preset_names {
        let kind = if scene::is_native(&name) {
            "scene"
        } else {
            "preset"
        };
        // a native scene's source is its .wgsl, when it has one (a kernel
        // scene is compiled in and has none); a preset's is its .milk.
        let source = match kind {
            "scene" => scene::file(root, &name).filter(|p| p.exists()),
            _ => Some(presets.join(&name)).filter(|p| p.exists()),
        };
        let thumb = crate::scenes::has(&name);
        meta.push(Meta {
            kind: kind.to_owned(),
            name,
            source,
            thumb,
        });
    }
    for name in cut_names {
        let source = ["js", "ts"]
            .iter()
            .map(|ext| root.join("cuts").join(format!("{name}.{ext}")))
            .find(|p| p.exists());
        let thumb = packed("cut", &name) || root.join("cuts").join(format!("{name}.jpg")).exists();
        meta.push(Meta {
            kind: "cut".to_owned(),
            name,
            source,
            thumb,
        });
    }
    meta.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    meta
}

/// A piece's source: a pack's, else the file this app holds.
fn source_of(m: &Meta) -> Option<Vec<u8>> {
    pack::Kind::parse(&m.kind)
        .and_then(|kind| pack::shelf().source(kind, &m.name))
        .or_else(|| std::fs::read(m.source.as_ref()?).ok())
}

/// A piece's rev. A pack's preset goes by its pack: there can be thousands, and
/// the sync never compares a packed piece.
fn rev_of(m: &Meta) -> String {
    match pack::Kind::parse(&m.kind).filter(|k| *k == pack::Kind::Preset).and_then(|k| pack::shelf().owner(k, &m.name)) {
        Some(pack) => pack.sha256[..12].to_owned(),
        None => source_of(m).map(|bytes| library::rev(&bytes)).unwrap_or_default(),
    }
}

fn packed(kind: &str, name: &str) -> bool {
    pack::Kind::parse(kind).is_some_and(|kind| pack::shelf().has(kind, name))
}

impl Store {
    /// `preset_names` is the show's scenes and presets (full names, `native/`
    /// for a native scene); `cut_names` is V1Z's cuts. The rest are files.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        root: PathBuf,
        presets: PathBuf,
        skipped: PathBuf,
        state_file: PathBuf,
        looks_file: PathBuf,
        preset_names: Vec<String>,
        cut_names: Vec<String>,
        skip_tx: Option<std::sync::mpsc::Sender<(String, bool)>>,
    ) -> Self {
        let meta = metas(&root, &presets, preset_names, cut_names);
        let state = Pieces::parse(&std::fs::read_to_string(&state_file).unwrap_or_default());
        let skipped_set: BTreeSet<String> = std::fs::read_to_string(&skipped)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .filter(|l| !l.is_empty())
            .collect();
        let looks = Looks::parse(&std::fs::read_to_string(&looks_file).unwrap_or_default());
        Self {
            root,
            presets,
            skipped,
            state_file,
            looks_file,
            skip_tx,
            inner: Mutex::new(Inner {
                state,
                skipped: skipped_set,
                looks,
                meta,
                entries: None,
            }),
        }
    }

    /// The app's files dir (where the state and looks files live).
    fn dir(&self) -> &Path {
        self.state_file.parent().unwrap_or(&self.root)
    }

    /// The full listing: every piece with its rev, and every look.
    fn listing(&self) -> Listing {
        let mut inner = self.inner.lock().unwrap();
        if inner.entries.is_none() {
            inner.entries = Some(
                inner
                    .meta
                    .iter()
                    .map(|m| Entry {
                        kind: m.kind.to_owned(),
                        name: m.name.clone(),
                        rev: rev_of(m),
                        source: m.source.is_some() || packed(&m.kind, &m.name),
                        // asked now, not at the store's making: the picture
                        // folders are placed after it, and pictures arrive later
                        thumb: match m.kind.as_str() {
                            "cut" => m.thumb,
                            _ => crate::scenes::has(&m.name),
                        },
                    })
                    .collect(),
            );
        }
        let entries = inner.entries.as_ref().unwrap();
        Listing {
            pieces: library::listing(entries, &inner.state, &inner.skipped),
            looks: inner.looks.looks.clone(),
        }
    }

    fn source(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        self.inner
            .lock()
            .unwrap()
            .meta
            .iter()
            .find(|m| m.kind == kind && m.name == name)
            .and_then(source_of)
    }

    /// List these scenes, presets and cuts, as when a pack comes or goes.
    pub fn relist(&self, preset_names: Vec<String>, cut_names: Vec<String>) {
        let meta = metas(&self.root, &self.presets, preset_names, cut_names);
        let mut inner = self.inner.lock().unwrap();
        inner.meta = meta;
        inner.entries = None;
    }

    /// Add a piece the sync downloaded, so it appears in the listing without
    /// a restart (the source and thumb are already on the filesystem).
    pub fn sync_add_piece(&self, kind: &str, name: &str) {
        let mut inner = self.inner.lock().unwrap();
        if inner.meta.iter().any(|m| m.kind == kind && m.name == name) {
            return;
        }
        let source = match kind {
            "scene" => scene::file(&self.root, name).filter(|p| p.exists()),
            "cut" => ["js", "ts"]
                .iter()
                .map(|ext| self.root.join("cuts").join(format!("{name}.{ext}")))
                .find(|p| p.exists()),
            "preset" => Some(self.root.join("presets").join(name)).filter(|p| p.exists()),
            _ => None,
        };
        let thumb = match kind {
            "cut" => self.root.join("cuts").join(format!("{name}.jpg")).exists(),
            _ => crate::scenes::has(name),
        };
        inner.meta.push(Meta {
            kind: kind.to_owned(),
            name: name.to_owned(),
            source,
            thumb,
        });
        inner
            .meta
            .sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
        inner.entries = None;
    }

    fn thumb(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        match kind {
            "cut" => crate::cuts::thumb(&self.root, name),
            _ => crate::scenes::jpeg(name),
        }
    }

    /// A cut's or scene's source and picture, to go in a pack.
    pub fn for_pack(&self, kind: pack::Kind, name: &str) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let of = kind.as_str();
        let shipped = || std::fs::read(self.root.join("cut-sources").join(format!("{name}.js"))).ok().filter(|_| of == "cut" && scene::is_safe(name));
        if kind == pack::Kind::Palette {
            return Some((pack::shelf().source(kind, name)?, None));
        }
        Some((self.source(of, name).or_else(shipped)?, self.thumb(of, name)))
    }

    /// The source bytes the sync reads, for upload.
    pub fn source_bytes(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        self.source(kind, name)
    }

    /// The thumb bytes the sync reads, for upload.
    pub fn thumb_bytes(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        self.thumb(kind, name)
    }

    /// The pieces as the sync sees them, rev and thumb read fresh from the
    /// filesystem. `dirty` is left false; the caller sets it from the base.
    pub fn sync_pieces(&self) -> Vec<droid::sync::Piece> {
        let inner = self.inner.lock().unwrap();
        inner
            .meta
            .iter()
            .map(|m| {
                let rev = m
                    .source
                    .as_ref()
                    .and_then(|p| std::fs::read(p).ok())
                    .map(|bytes| library::rev(&bytes))
                    .unwrap_or_default();
                let thumb = match m.kind.as_str() {
                    "cut" => self
                        .root
                        .join("cuts")
                        .join(format!("{}.jpg", m.name))
                        .exists(),
                    _ => crate::scenes::has(&m.name),
                };
                let rec = inner.state.record(&m.kind, &m.name);
                droid::sync::Piece {
                    kind: m.kind.clone(),
                    name: m.name.clone(),
                    rev,
                    source: m.source.is_some(),
                    thumb,
                    decisions: Decisions {
                        state: library::state_of(inner.skipped.contains(&m.name), rec.keep),
                        tags: rec.tags.clone(),
                        checked: rec.checked,
                    },
                    dirty: false,
                }
            })
            .collect()
    }

    /// The looks and tombstones as the sync sees them.
    pub fn sync_looks(&self) -> Looks {
        self.inner.lock().unwrap().looks.clone()
    }

    /// Apply a full set of decisions locally (a state the server won): the
    /// skipped list takes the hide, the state file the keep/tags/checked
    /// (including a cleared verdict), and the frame loop is told.
    pub fn apply_decisions(&self, kind: &str, name: &str, d: &Decisions) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let was_hidden = inner.skipped.contains(name);
        {
            let Inner {
                state,
                skipped,
                entries,
                ..
            } = &mut *inner;
            let record = state
                .pieces
                .entry(kind.to_owned())
                .or_default()
                .entry(name.to_owned())
                .or_default();
            match d.state {
                PieceState::Hide => {
                    skipped.insert(name.to_owned());
                    record.keep = false;
                }
                PieceState::Keep => {
                    skipped.remove(name);
                    record.keep = true;
                }
                PieceState::New => {
                    skipped.remove(name);
                    record.keep = false;
                }
            }
            record.tags = library::clean_tags(&d.tags);
            record.checked = d.checked;
            if !record.keep
                && record.tags.is_empty()
                && record.checked.is_none()
                && let Some(map) = state.pieces.get_mut(kind)
            {
                map.remove(name);
                if map.is_empty() {
                    state.pieces.remove(kind);
                }
            }
            *entries = None;
        }
        let is_hidden = inner.skipped.contains(name);
        let _ = std::fs::write(&self.state_file, inner.state.format());
        match (was_hidden, is_hidden) {
            (false, true) => append_line(&self.skipped, name),
            (true, false) => remove_line(&self.skipped, name),
            _ => {}
        }
        if was_hidden != is_hidden
            && let Some(tx) = &self.skip_tx
        {
            let _ = tx.send((name.to_owned(), is_hidden));
        }
        was_hidden != is_hidden
    }

    /// Save a look from the server, keeping its `updated` timestamp (the
    /// manager's own save stamps it `now`; a synced one already has one).
    pub fn sync_upsert_look(&self, look: Look) {
        let mut inner = self.inner.lock().unwrap();
        inner.looks.upsert(look);
        let _ = std::fs::write(&self.looks_file, inner.looks.format());
    }

    /// Delete a look locally and record a tombstone (the manager's delete).
    pub fn delete_look_local(&self, name: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.looks.delete(name);
        let _ = std::fs::write(&self.looks_file, inner.looks.format());
    }

    /// Patch a piece: the skipped list takes the hide, the state file takes
    /// the keep, the tags and the checked verdict; both are written down, and
    /// the frame loop is told so the hide or unhide applies at once.
    fn patch(&self, kind: &str, name: &str, patch: &Patch) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let was_hidden = inner.skipped.contains(name);
        {
            let Inner {
                state,
                skipped,
                entries,
                ..
            } = &mut *inner;
            library::apply_patch(state, skipped, kind, name, patch);
            *entries = None;
        }
        let is_hidden = inner.skipped.contains(name);
        let _ = std::fs::write(&self.state_file, inner.state.format());
        match (was_hidden, is_hidden) {
            (false, true) => append_line(&self.skipped, name),
            (true, false) => remove_line(&self.skipped, name),
            _ => {}
        }
        if was_hidden != is_hidden
            && let Some(tx) = &self.skip_tx
        {
            let _ = tx.send((name.to_owned(), is_hidden));
        }
        was_hidden != is_hidden
    }

    fn save_look(&self, mut look: Look) -> Option<&'static str> {
        if let Some(reason) = looks::valid_look(&look) {
            return Some(reason);
        }
        look.updated = looks::now();
        let mut inner = self.inner.lock().unwrap();
        inner.looks.upsert(look);
        let _ = std::fs::write(&self.looks_file, inner.looks.format());
        None
    }

    fn delete_look(&self, name: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.looks.delete(name);
        let _ = std::fs::write(&self.looks_file, inner.looks.format());
    }

    /// Delete a piece: its thumb and its decision. The bundled source is the
    /// library's own and stays; removing a contributed or synced source is
    /// the sync job's.
    fn delete_piece(&self, kind: &str, name: &str) {
        if kind == "cut" {
            let _ = std::fs::remove_file(self.root.join("cuts").join(format!("{name}.jpg")));
        }
        let mut inner = self.inner.lock().unwrap();
        if let Some(map) = inner.state.pieces.get_mut(kind) {
            map.remove(name);
        }
        inner.skipped.remove(name);
        inner.entries = None;
        let _ = std::fs::write(&self.state_file, inner.state.format());
        remove_line(&self.skipped, name);
    }

    /// Write a contributed or synced source (a scene or a cut).
    fn put_source(&self, kind: &str, name: &str, bytes: &[u8]) -> bool {
        let path = match kind {
            "scene" => scene::file(&self.root, name),
            "cut" => Some(self.root.join("cuts").join(format!("{name}.js"))),
            _ => None,
        };
        let Some(path) = path else {
            return false;
        };
        std::fs::write(path, bytes).is_ok()
    }

    /// Write a thumb (a jpeg) for a piece.
    fn put_thumb(&self, kind: &str, name: &str, bytes: &[u8]) -> bool {
        let path = if kind == "cut" {
            self.root.join("cuts").join(format!("{name}.jpg"))
        } else {
            return crate::scenes::keep_jpeg(name, bytes);
        };
        std::fs::write(path, bytes).is_ok()
    }
}

/// The store, set once the show is built (it needs the scene and cut names).
static STORE: OnceLock<Arc<Store>> = OnceLock::new();
/// The app's files dir (library.json's parent), for the token and sync base.
static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Hand the store to the routes, once the show knows its scenes and cuts.
pub fn init(store: Arc<Store>) {
    let _ = DIR.set(store.dir().to_path_buf());
    let _ = STORE.set(store);
}

/// The app's files dir, once the store is built.
pub fn state_dir() -> Option<PathBuf> {
    DIR.get().cloned()
}

/// The library contract's routes, served beside the tracker's.
pub fn router() -> axum::Router {
    axum::Router::new()
        .route("/api/v1z/library", axum::routing::get(listing_route))
        .route(
            "/api/v1z/piece",
            axum::routing::get(piece_route)
                .put(put_piece)
                .patch(patch_route)
                .delete(delete_piece),
        )
        .route(
            "/api/v1z/thumb",
            axum::routing::get(thumb_route).put(put_thumb),
        )
        .route(
            "/api/v1z/look",
            axum::routing::put(put_look).delete(delete_look),
        )
}

pub(crate) fn store() -> Option<Arc<Store>> {
    STORE.get().cloned()
}

/// The saved look by name, for the frame loop to fire it.
pub fn look(name: &str) -> Option<Look> {
    store().and_then(|s| s.inner.lock().unwrap().looks.get(name).cloned())
}

/// Append a name to `skipped.txt` once (the show's own runtime avoids share
/// the same list, so the file is never rewritten whole).
fn append_line(file: &std::path::Path, name: &str) {
    let have = std::fs::read_to_string(file).unwrap_or_default();
    if have.lines().any(|l| l == name) {
        return;
    }
    let mut text = have;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(name);
    text.push('\n');
    let _ = std::fs::write(file, text);
}

/// Remove one name from `skipped.txt`, keeping every other line (the show's
/// runtime avoids among them).
fn remove_line(file: &std::path::Path, name: &str) {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let kept: String = text
        .lines()
        .filter(|l| *l != name)
        .fold(String::new(), |mut s, l| {
            s.push_str(l);
            s.push('\n');
            s
        });
    let _ = std::fs::write(file, kept);
}

#[derive(Deserialize)]
struct PieceQuery {
    kind: String,
    name: String,
}

#[derive(Deserialize)]
struct LookQuery {
    name: String,
}

async fn listing_route() -> Response {
    match store() {
        Some(s) => Json(s.listing()).into_response(),
        None => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn piece_route(Query(q): Query<PieceQuery>) -> Response {
    if !library::valid_kind(&q.kind) || library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match store().and_then(|s| s.source(&q.kind, &q.name)) {
        Some(bytes) => typed("text/plain; charset=utf-8", bytes),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn thumb_route(Query(q): Query<PieceQuery>) -> Response {
    if !library::valid_kind(&q.kind) || library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match store().and_then(|s| s.thumb(&q.kind, &q.name)) {
        Some(bytes) => ([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn patch_route(Query(q): Query<PieceQuery>, Json(patch): Json<Patch>) -> Response {
    if !library::valid_kind(&q.kind) || library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if let Some(s) = store() {
        s.patch(&q.kind, &q.name, &patch);
    }
    crate::sync::tick();
    StatusCode::NO_CONTENT.into_response()
}

async fn put_piece(
    Query(q): Query<PieceQuery>,
    _rev: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    // a contribution or a sync: kinds scene and cut only, a source bounded in
    // size. The X-Rev header names the source's rev, checked by the sync job.
    if !matches!(q.kind.as_str(), "scene" | "cut") || library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if body.len() > MAX_SOURCE {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let _ = _rev;
    let wrote = matches!(store(), Some(s) if s.put_source(&q.kind, &q.name, &body));
    if wrote {
        crate::sync::tick();
    }
    if wrote {
        StatusCode::NO_CONTENT.into_response()
    } else {
        StatusCode::BAD_REQUEST.into_response()
    }
}

async fn put_thumb(Query(q): Query<PieceQuery>, body: axum::body::Bytes) -> Response {
    if !library::valid_kind(&q.kind) || library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if body.len() > MAX_THUMB {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let wrote = matches!(store(), Some(s) if s.put_thumb(&q.kind, &q.name, &body));
    if wrote {
        crate::sync::tick();
    }
    if wrote {
        StatusCode::NO_CONTENT.into_response()
    } else {
        StatusCode::BAD_REQUEST.into_response()
    }
}

async fn delete_piece(Query(q): Query<PieceQuery>) -> Response {
    if !library::valid_kind(&q.kind) || library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if let Some(s) = store() {
        s.delete_piece(&q.kind, &q.name);
    }
    crate::sync::tick();
    StatusCode::NO_CONTENT.into_response()
}

async fn put_look(Query(q): Query<LookQuery>, Json(look): Json<Look>) -> Response {
    if library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut look = look;
    look.name = q.name;
    match store() {
        Some(s) => match s.save_look(look) {
            Some(_) => StatusCode::BAD_REQUEST.into_response(),
            None => {
                crate::sync::tick();
                StatusCode::NO_CONTENT.into_response()
            }
        },
        None => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn delete_look(Query(q): Query<LookQuery>) -> Response {
    if library::bad_name(&q.name) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if let Some(s) = store() {
        s.delete_look(&q.name);
    }
    crate::sync::tick();
    StatusCode::NO_CONTENT.into_response()
}

fn typed(mime: &'static str, body: impl IntoResponse) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}
