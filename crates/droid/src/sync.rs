//! The library sync between the droid and deadstream: the pure decision of
//! what a pass must do, from the two sides' manifests, and the pass itself
//! run against abstract transport and files, so it is host-testable.
//!
//! The contract is one, served by both (the droid's own `/api/v1z/…` and
//! deadstream's). A piece is a scene (kind `scene`, WGSL), a MilkDrop preset
//! (kind `preset`, `.milk`) or a cut (kind `cut`, `.js`). Names hold slashes,
//! so a name is always a query parameter. A piece's `rev` is the first 12 hex
//! of the sha256 of its source ("" when the server has none).
//!
//! The rules a pass enforces:
//!
//! - **pieces by kind+name and rev.** The server has one the phone lacks:
//!   download its source (scene into the native loader's folder, cut into the
//!   WebView's) and its thumb. The phone has one the server lacks (a bundled
//!   piece counts): upload source and thumb. Presets never move their source
//!   (the MilkDrop library lives on the phones); they sync state and thumb.
//!   Both have a scene or cut at different revs: the server's copy is the
//!   newer (its store is append-by-arrival), so the phone downloads it and
//!   keeps its own beside it as `<name>.conflict`, never dropped silently.
//! - **state and looks: last write wins.** A piece's keep/hide/tags/checked
//!   travel together as one decision; the phone wins when it holds a write
//!   the server has not seen (`dirty`), else the server wins. A look wins by
//!   its `updated` timestamp, which both sides keep. A look the phone deleted
//!   is a tombstone, so a delete wins over an older look and never resurrects
//!   it from the server.
//! - **a download is atomic**: a source or thumb is written to a temp file
//!   and renamed, so an interrupted pass leaves no half file in its place.

use std::collections::{BTreeMap, BTreeSet};
use tracker::manager::{Look, PieceState};

pub use crate::looks::Tombstone;

/// The decisions about a piece that travel together: keep/hide, tags, and the
/// harness's `checked` verdict. `new` with no tags and no verdict is the
/// contract's default: a piece nobody has decided on.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Decisions {
    pub state: PieceState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
}

/// One piece as a side of the sync sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub kind: String,
    pub name: String,
    pub rev: String,
    /// Whether GET piece answers on this side.
    pub source: bool,
    /// Whether GET thumb answers on this side.
    pub thumb: bool,
    pub decisions: Decisions,
    /// The phone holds a write to this piece's decisions the server has not
    /// seen. Only meaningful on the phone's manifest.
    pub dirty: bool,
}

/// A look the phone deleted, kept as a tombstone so the delete wins over an
/// older copy and is not resurrected by a later sync. (Defined in `looks`,
/// where it is stored; re-exported here for the sync's manifests.)
///
/// What one side holds: its pieces, its looks, and (the phone's) tombstones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub pieces: Vec<Piece>,
    pub looks: Vec<Look>,
    pub tombstones: Vec<Tombstone>,
}

/// The sync base: the decisions the phone last agreed with the server for each
/// piece, kept in a small file beside the library, so a change made before a
/// crash still counts as the phone's on the next pass.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Base {
    pub pieces: BTreeMap<String, BTreeMap<String, Decisions>>,
    /// The last inbox version the phone saw (for `GET /api/inbox/wait`).
    #[serde(default)]
    pub inbox: u64,
}

impl Base {
    pub fn parse(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn format(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn decisions(&self, kind: &str, name: &str) -> Option<&Decisions> {
        self.pieces.get(kind).and_then(|m| m.get(name))
    }

    /// Whether the phone holds a write to this piece's decisions the server
    /// has not seen: before a first sync, any non-default decision is a write;
    /// after, a decision that differs from what was last agreed is one.
    pub fn dirty(&self, kind: &str, name: &str, local: &Decisions) -> bool {
        match self.decisions(kind, name) {
            None => *local != Decisions::default(),
            Some(base) => *local != *base,
        }
    }

    /// Record the decisions both sides now agree on. A default record is
    /// pruned, so the base stays small.
    pub fn mark_agreed(&mut self, kind: &str, name: &str, decisions: &Decisions) {
        if *decisions == Decisions::default() {
            if let Some(map) = self.pieces.get_mut(kind) {
                map.remove(name);
                if map.is_empty() {
                    self.pieces.remove(kind);
                }
            }
            return;
        }
        self.pieces
            .entry(kind.to_owned())
            .or_default()
            .insert(name.to_owned(), decisions.clone());
    }
}

/// What a pass will do, in the order it must happen.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Download the server's source and/or thumb into the phone's library.
    Download {
        kind: String,
        name: String,
        rev: String,
        source: bool,
        thumb: bool,
    },
    /// Upload the phone's source and/or thumb to the server.
    Upload {
        kind: String,
        name: String,
        rev: String,
        source: bool,
        thumb: bool,
    },
    /// Save the phone's current source beside the winner as `<name>.conflict`
    /// (the loser of a rev conflict, kept, never dropped silently).
    KeepConflict { kind: String, name: String },
    /// Push the phone's decisions to the server.
    PushState {
        kind: String,
        name: String,
        decisions: Decisions,
    },
    /// Adopt the server's decisions locally.
    TakeState {
        kind: String,
        name: String,
        decisions: Decisions,
    },
    /// Put the phone's look on the server.
    PushLook(Look),
    /// Adopt the server's look locally.
    TakeLook(Look),
    /// Delete a look on the server (the phone holds a newer tombstone).
    DeleteLook(String),
}

fn key(kind: &str, name: &str) -> (String, String) {
    (kind.to_owned(), name.to_owned())
}

fn is_later(a: &str, b: &str) -> bool {
    // Both sides write RFC3339 in UTC with a `Z` (the droid's `looks::now`
    // and the server's `now()`), so the strings order chronologically.
    a > b
}

/// The pure decision: the two manifests in, the list of actions out.
pub fn plan(phone: &Manifest, server: &Manifest) -> Vec<Action> {
    let mut actions = Vec::new();
    let phone_pieces: BTreeMap<(String, String), &Piece> = phone
        .pieces
        .iter()
        .map(|p| (key(&p.kind, &p.name), p))
        .collect();
    let server_pieces: BTreeMap<(String, String), &Piece> = server
        .pieces
        .iter()
        .map(|p| (key(&p.kind, &p.name), p))
        .collect();

    let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
    keys.extend(phone_pieces.keys().cloned());
    keys.extend(server_pieces.keys().cloned());
    for (kind, name) in keys {
        match (
            phone_pieces.get(&(kind.clone(), name.clone())),
            server_pieces.get(&(kind, name)),
        ) {
            (Some(p), None) => actions.extend(upload_piece(p)),
            (None, Some(s)) => actions.extend(download_piece(s)),
            (Some(p), Some(s)) => actions.extend(reconcile(p, s)),
            (None, None) => {}
        }
    }

    plan_looks(phone, server, &mut actions);
    actions
}

/// A piece only the phone has: upload its source and thumb, then its state.
fn upload_piece(p: &Piece) -> Vec<Action> {
    let mut out = Vec::new();
    // a preset's source never leaves the phone (the server refuses it)
    let source = p.source && p.kind != "preset";
    let thumb = p.thumb;
    if source || thumb {
        out.push(Action::Upload {
            kind: p.kind.clone(),
            name: p.name.clone(),
            rev: p.rev.clone(),
            source,
            thumb,
        });
    }
    // the upload above creates the piece (source for scene/cut, thumb for any
    // kind); with neither there is nothing on the server to patch, so a state
    // of its own would have nowhere to go.
    if (source || thumb) && p.decisions != Decisions::default() {
        out.push(Action::PushState {
            kind: p.kind.clone(),
            name: p.name.clone(),
            decisions: p.decisions.clone(),
        });
    }
    out
}

/// A piece only the server has: download its source and thumb, then its state.
fn download_piece(s: &Piece) -> Vec<Action> {
    let mut out = Vec::new();
    if s.source || s.thumb {
        out.push(Action::Download {
            kind: s.kind.clone(),
            name: s.name.clone(),
            rev: s.rev.clone(),
            source: s.source,
            thumb: s.thumb,
        });
    }
    if s.decisions != Decisions::default() {
        out.push(Action::TakeState {
            kind: s.kind.clone(),
            name: s.name.clone(),
            decisions: s.decisions.clone(),
        });
    }
    out
}

/// A piece both sides have: reconcile source, thumb and decisions.
fn reconcile(p: &Piece, s: &Piece) -> Vec<Action> {
    let mut out = Vec::new();
    let mut download_source = false;
    let mut upload_source = false;

    if p.kind != "preset" {
        if s.source {
            if p.source && p.rev != s.rev {
                // both hold a source, at different revs: the server's is the
                // newer (its store is append-by-arrival), so the phone keeps
                // its own beside the winner and adopts the server's.
                out.push(Action::KeepConflict {
                    kind: p.kind.clone(),
                    name: p.name.clone(),
                });
                download_source = true;
            } else if !p.source {
                download_source = true;
            }
        } else if p.source {
            // the server lost its source; the phone restores it
            upload_source = true;
        }
    }

    let download_thumb = s.thumb && !p.thumb;
    let upload_thumb = p.thumb && !s.thumb;
    if download_source || download_thumb {
        out.push(Action::Download {
            kind: p.kind.clone(),
            name: p.name.clone(),
            rev: s.rev.clone(),
            source: download_source,
            thumb: download_thumb,
        });
    }
    if upload_source || upload_thumb {
        out.push(Action::Upload {
            kind: p.kind.clone(),
            name: p.name.clone(),
            rev: p.rev.clone(),
            source: upload_source,
            thumb: upload_thumb,
        });
    }

    if p.decisions != s.decisions {
        if p.dirty {
            out.push(Action::PushState {
                kind: p.kind.clone(),
                name: p.name.clone(),
                decisions: p.decisions.clone(),
            });
        } else {
            out.push(Action::TakeState {
                kind: p.kind.clone(),
                name: p.name.clone(),
                decisions: s.decisions.clone(),
            });
        }
    }
    out
}

fn plan_looks(phone: &Manifest, server: &Manifest, actions: &mut Vec<Action>) {
    let phone_looks: BTreeMap<&str, &Look> =
        phone.looks.iter().map(|l| (l.name.as_str(), l)).collect();
    let server_looks: BTreeMap<&str, &Look> =
        server.looks.iter().map(|l| (l.name.as_str(), l)).collect();
    let tombstones: BTreeMap<&str, &Tombstone> = phone
        .tombstones
        .iter()
        .map(|t| (t.name.as_str(), t))
        .collect();

    let mut names: BTreeSet<String> = BTreeSet::new();
    names.extend(phone_looks.keys().map(|n| n.to_string()));
    names.extend(server_looks.keys().map(|n| n.to_string()));
    names.extend(tombstones.keys().map(|n| n.to_string()));
    for name in names {
        let p = phone_looks.get(name.as_str());
        let s = server_looks.get(name.as_str());
        let tomb = tombstones.get(name.as_str());
        match (p, s, tomb) {
            (Some(pl), Some(sl), _) => {
                if pl.updated != sl.updated {
                    if is_later(&pl.updated, &sl.updated) {
                        actions.push(Action::PushLook((*pl).clone()));
                    } else {
                        actions.push(Action::TakeLook((*sl).clone()));
                    }
                }
            }
            (Some(pl), None, None) => actions.push(Action::PushLook((*pl).clone())),
            (Some(_), None, Some(_)) => {
                // a look both saved and deleted locally is inconsistent; the
                // delete (tombstone) wins, and there is nothing on the server
                // to delete
            }
            (None, Some(sl), None) => actions.push(Action::TakeLook((*sl).clone())),
            (None, Some(sl), Some(t)) => {
                if is_later(&t.updated, &sl.updated) {
                    actions.push(Action::DeleteLook(name.clone()));
                } else {
                    actions.push(Action::TakeLook((*sl).clone()));
                }
            }
            (None, None, Some(_)) | (None, None, None) => {}
        }
    }
}

/// Why a pass failed, or a single step of it.
#[derive(Debug, PartialEq)]
pub enum Error {
    /// A GET answered 404 (the piece or thumb is gone since the listing).
    NotFound,
    /// A write was refused (a rev mismatch, a read-only token).
    Refused,
    /// The transport or the filesystem failed.
    Io(String),
}

type Result<T> = std::result::Result<T, Error>;

/// The server half of a pass: the library contract over HTTP.
pub trait Transport {
    fn library(&mut self) -> Result<Manifest>;
    fn get_source(&mut self, kind: &str, name: &str) -> Result<Vec<u8>>;
    fn get_thumb(&mut self, kind: &str, name: &str) -> Result<Vec<u8>>;
    fn put_source(&mut self, kind: &str, name: &str, rev: &str, bytes: &[u8]) -> Result<()>;
    fn put_thumb(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<()>;
    fn patch(&mut self, kind: &str, name: &str, decisions: &Decisions) -> Result<()>;
    fn put_look(&mut self, look: &Look) -> Result<()>;
    fn delete_look(&mut self, name: &str) -> Result<()>;
}

/// The phone half of a pass: the files the library lives in.
pub trait Files {
    /// Build the phone's manifest from its files, marking each piece's state
    /// `dirty` where it differs from what the phone last agreed with the
    /// server (or, before a first sync, from the contract's default).
    fn manifest(&self) -> Manifest;
    /// Whether a cut pack holds this piece, so it is the pack's and never synced alone.
    fn packed(&self, _kind: &str, _name: &str) -> bool {
        false
    }
    fn source(&self, kind: &str, name: &str) -> Option<Vec<u8>>;
    fn thumb(&self, kind: &str, name: &str) -> Option<Vec<u8>>;
    /// Atomically write a source: temp file then rename, so a failure leaves
    /// no half file in the source's place.
    fn write_source(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<()>;
    fn write_thumb(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<()>;
    /// Save the piece's current source beside the winner as `<name>.conflict`.
    fn keep_conflict(&mut self, kind: &str, name: &str) -> Result<()>;
    /// Apply decisions locally (the state file and the skipped list).
    fn apply_decisions(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<()>;
    /// Save a look locally.
    fn upsert_look(&mut self, look: &Look) -> Result<()>;
    /// Remove a look locally and record a tombstone, so the delete wins.
    fn delete_look_local(&mut self, name: &str) -> Result<()>;
    /// Mark a piece's decisions as agreed with the server (the sync base).
    fn mark_agreed(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<()>;
}

/// Write bytes to `path` atomically: a temp file beside it, then a rename,
/// so an interrupted write leaves no half file at `path` (the temp is removed
/// best-effort on a failed rename).
pub fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!("{name}.tmp"));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&tmp, bytes)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Run one pass: read the phone's manifest, fetch the server's, plan, and do
/// every action in order. The first failure ends the pass; the next pass (on
/// launch, on an inbox tick, or after a local change) retries.
pub fn pass(files: &mut dyn Files, transport: &mut dyn Transport) -> Result<()> {
    let mut phone = files.manifest();
    let mut server = transport.library()?;
    for side in [&mut phone, &mut server] {
        side.pieces.retain(|p| !files.packed(&p.kind, &p.name));
    }
    run(&phone, &server, files, transport)
}

/// Do the planned actions, in order, against the transport and the files.
pub fn run(
    phone: &Manifest,
    server: &Manifest,
    files: &mut dyn Files,
    transport: &mut dyn Transport,
) -> Result<()> {
    for action in plan(phone, server) {
        match action {
            Action::Download {
                kind,
                name,
                rev: _rev,
                source,
                thumb,
            } => {
                if source {
                    match transport.get_source(&kind, &name) {
                        Ok(bytes) => {
                            files.write_source(&kind, &name, &bytes)?;
                        }
                        // a source deleted between the listing and the GET is
                        // not an error: leave the phone's copy as it is
                        Err(Error::NotFound) => {}
                        Err(e) => return Err(e),
                    }
                }
                if thumb {
                    match transport.get_thumb(&kind, &name) {
                        Ok(bytes) => files.write_thumb(&kind, &name, &bytes)?,
                        Err(Error::NotFound) => {}
                        Err(e) => return Err(e),
                    }
                }
            }
            Action::Upload {
                kind,
                name,
                rev,
                source,
                thumb,
            } => {
                if source {
                    if let Some(bytes) = files.source(&kind, &name) {
                        transport.put_source(&kind, &name, &rev, &bytes)?;
                    }
                }
                if thumb {
                    if let Some(bytes) = files.thumb(&kind, &name) {
                        transport.put_thumb(&kind, &name, &bytes)?;
                    }
                }
            }
            Action::KeepConflict { kind, name } => files.keep_conflict(&kind, &name)?,
            Action::PushState {
                kind,
                name,
                decisions,
            } => {
                transport.patch(&kind, &name, &decisions)?;
                files.mark_agreed(&kind, &name, &decisions)?;
            }
            Action::TakeState {
                kind,
                name,
                decisions,
            } => {
                files.apply_decisions(&kind, &name, &decisions)?;
                files.mark_agreed(&kind, &name, &decisions)?;
            }
            Action::PushLook(look) => transport.put_look(&look)?,
            Action::TakeLook(look) => files.upsert_look(&look)?,
            Action::DeleteLook(name) => transport.delete_look(&name)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn p(
        kind: &str,
        name: &str,
        rev: &str,
        source: bool,
        thumb: bool,
        state: PieceState,
        tags: &[&str],
        checked: Option<bool>,
    ) -> Piece {
        Piece {
            kind: kind.into(),
            name: name.into(),
            rev: rev.into(),
            source,
            thumb,
            decisions: Decisions {
                state,
                tags: tags.iter().map(|t| t.to_string()).collect(),
                checked,
            },
            dirty: false,
        }
    }

    fn scene(name: &str, rev: &str) -> Piece {
        p("scene", name, rev, true, true, PieceState::New, &[], None)
    }

    fn look(name: &str, updated: &str) -> Look {
        Look {
            name: name.into(),
            scene: tracker::manager::SceneRef {
                kind: "scene".into(),
                name: "native/bz".into(),
            },
            cut: String::new(),
            text: String::new(),
            settings: Default::default(),
            updated: updated.into(),
        }
    }

    #[test]
    fn server_has_what_the_phone_lacks_downloads_it() {
        let phone = Manifest::default();
        let server = Manifest {
            pieces: vec![p(
                "scene",
                "native/wave",
                "abc123",
                true,
                true,
                PieceState::Keep,
                &["slow"],
                Some(true),
            )],
            looks: vec![],
            tombstones: vec![],
        };
        assert_eq!(
            plan(&phone, &server),
            vec![
                Action::Download {
                    kind: "scene".into(),
                    name: "native/wave".into(),
                    rev: "abc123".into(),
                    source: true,
                    thumb: true,
                },
                Action::TakeState {
                    kind: "scene".into(),
                    name: "native/wave".into(),
                    decisions: Decisions {
                        state: PieceState::Keep,
                        tags: vec!["slow".into()],
                        checked: Some(true),
                    },
                },
            ]
        );
    }

    #[test]
    fn phone_has_what_the_server_lacks_uploads_it() {
        let phone = Manifest {
            pieces: vec![p(
                "scene",
                "native/mandelbrot",
                "def456",
                true,
                true,
                PieceState::Hide,
                &[],
                None,
            )],
            looks: vec![],
            tombstones: vec![],
        };
        let server = Manifest::default();
        assert_eq!(
            plan(&phone, &server),
            vec![
                Action::Upload {
                    kind: "scene".into(),
                    name: "native/mandelbrot".into(),
                    rev: "def456".into(),
                    source: true,
                    thumb: true,
                },
                Action::PushState {
                    kind: "scene".into(),
                    name: "native/mandelbrot".into(),
                    decisions: Decisions {
                        state: PieceState::Hide,
                        tags: vec![],
                        checked: None,
                    },
                },
            ]
        );
    }

    #[test]
    fn a_kernel_scene_with_no_source_and_no_thumb_moves_nothing() {
        // compiled into the app: no source, no thumb, no decisions
        let phone = Manifest {
            pieces: vec![p(
                "scene",
                "native/sandplate",
                "",
                false,
                false,
                PieceState::New,
                &[],
                None,
            )],
            looks: vec![],
            tombstones: vec![],
        };
        assert_eq!(plan(&phone, &Manifest::default()), vec![]);
    }

    #[test]
    fn a_preset_never_moves_its_source() {
        let phone = Manifest {
            pieces: vec![p(
                "preset",
                "Geiss/Geiss - X",
                "rev",
                true, // the .milk is bundled
                true,
                PieceState::New,
                &[],
                None,
            )],
            looks: vec![],
            tombstones: vec![],
        };
        let server = Manifest::default();
        assert_eq!(
            plan(&phone, &server),
            vec![Action::Upload {
                kind: "preset".into(),
                name: "Geiss/Geiss - X".into(),
                rev: "rev".into(),
                source: false, // never the .milk
                thumb: true,
            }]
        );
    }

    #[test]
    fn a_rev_conflict_keeps_the_phone_side_beside_the_winner() {
        let mut phone = scene("native/bz", "old");
        let mut server = scene("native/bz", "new");
        phone.decisions = Decisions::default();
        server.decisions = Decisions::default();
        let actions = plan(
            &Manifest {
                pieces: vec![phone],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![server],
                ..Default::default()
            },
        );
        assert_eq!(
            actions,
            vec![
                Action::KeepConflict {
                    kind: "scene".into(),
                    name: "native/bz".into(),
                },
                Action::Download {
                    kind: "scene".into(),
                    name: "native/bz".into(),
                    rev: "new".into(),
                    source: true,
                    thumb: false, // both have a thumb
                },
            ]
        );
    }

    #[test]
    fn the_server_losing_its_source_is_restored_from_the_phone() {
        let phone = scene("native/bz", "abc");
        let mut server = scene("native/bz", "");
        server.source = false;
        server.rev = String::new();
        let actions = plan(
            &Manifest {
                pieces: vec![phone],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![server],
                ..Default::default()
            },
        );
        assert!(actions
            .iter()
            .any(|a| matches!(a, Action::Upload { source: true, .. })));
        assert!(!actions.iter().any(|a| matches!(a, Action::Download { .. })));
    }

    #[test]
    fn the_phone_lacking_a_source_downloads_it_without_a_conflict() {
        let mut phone = scene("native/bz", "");
        phone.source = false;
        phone.rev = String::new();
        let server = scene("native/bz", "abc");
        let actions = plan(
            &Manifest {
                pieces: vec![phone],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![server],
                ..Default::default()
            },
        );
        assert_eq!(
            actions,
            vec![Action::Download {
                kind: "scene".into(),
                name: "native/bz".into(),
                rev: "abc".into(),
                source: true,
                thumb: false,
            }]
        );
    }

    #[test]
    fn state_last_write_wins() {
        let mk = |dirty: bool, state: PieceState| {
            let mut side = p("scene", "native/bz", "abc", true, true, state, &[], None);
            side.dirty = dirty;
            side
        };
        // phone has an unpushed write: it wins
        let actions = plan(
            &Manifest {
                pieces: vec![mk(true, PieceState::Hide)],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![mk(false, PieceState::Keep)],
                ..Default::default()
            },
        );
        assert!(actions
            .iter()
            .any(|a| matches!(a, Action::PushState { .. })));
        assert!(!actions
            .iter()
            .any(|a| matches!(a, Action::TakeState { .. })));
        // no phone write: the server wins
        let actions = plan(
            &Manifest {
                pieces: vec![mk(false, PieceState::Keep)],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![mk(false, PieceState::Hide)],
                ..Default::default()
            },
        );
        assert!(!actions
            .iter()
            .any(|a| matches!(a, Action::PushState { .. })));
        assert!(actions
            .iter()
            .any(|a| matches!(a, Action::TakeState { .. })));
        // in agreement: nothing
        let actions = plan(
            &Manifest {
                pieces: vec![mk(false, PieceState::Keep)],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![mk(false, PieceState::Keep)],
                ..Default::default()
            },
        );
        assert!(actions.is_empty());
    }

    #[test]
    fn a_thumb_missing_on_one_side_moves() {
        let mut phone = scene("native/bz", "abc");
        phone.thumb = false;
        let server = scene("native/bz", "abc");
        let actions = plan(
            &Manifest {
                pieces: vec![phone],
                ..Default::default()
            },
            &Manifest {
                pieces: vec![server],
                ..Default::default()
            },
        );
        assert_eq!(
            actions,
            vec![Action::Download {
                kind: "scene".into(),
                name: "native/bz".into(),
                rev: "abc".into(),
                source: false,
                thumb: true,
            }]
        );
    }

    #[test]
    fn looks_last_write_wins_by_timestamp() {
        let phone = Manifest {
            looks: vec![look("one", "2026-01-02T00:00:00Z")],
            ..Default::default()
        };
        let server = Manifest {
            looks: vec![look("one", "2026-01-01T00:00:00Z")],
            ..Default::default()
        };
        assert_eq!(
            plan(&phone, &server),
            vec![Action::PushLook(look("one", "2026-01-02T00:00:00Z"))]
        );
        assert_eq!(
            plan(&server, &phone),
            vec![Action::TakeLook(look("one", "2026-01-02T00:00:00Z"))]
        );
    }

    #[test]
    fn looks_only_on_one_side_move() {
        let phone = Manifest {
            looks: vec![look("mine", "2026-01-01T00:00:00Z")],
            ..Default::default()
        };
        let server = Manifest {
            looks: vec![look("theirs", "2026-01-01T00:00:00Z")],
            ..Default::default()
        };
        assert_eq!(
            plan(&phone, &server),
            vec![
                Action::PushLook(look("mine", "2026-01-01T00:00:00Z")),
                Action::TakeLook(look("theirs", "2026-01-01T00:00:00Z"))
            ]
        );
    }

    #[test]
    fn a_delete_beats_an_older_look_and_yields_to_a_newer_one() {
        let phone = Manifest {
            tombstones: vec![Tombstone {
                name: "gone".into(),
                updated: "2026-01-03T00:00:00Z".into(),
            }],
            ..Default::default()
        };
        // the tombstone is newer than the server's copy: delete it
        let server = Manifest {
            looks: vec![look("gone", "2026-01-02T00:00:00Z")],
            ..Default::default()
        };
        assert_eq!(
            plan(&phone, &server),
            vec![Action::DeleteLook("gone".into())]
        );
        // the server's copy is newer than the tombstone: re-adopt it
        let server = Manifest {
            looks: vec![look("gone", "2026-01-04T00:00:00Z")],
            ..Default::default()
        };
        assert_eq!(
            plan(&phone, &server),
            vec![Action::TakeLook(look("gone", "2026-01-04T00:00:00Z"))]
        );
    }

    #[test]
    fn the_base_tracks_what_was_agreed() {
        let mut base = Base::default();
        let d = Decisions {
            state: PieceState::Keep,
            tags: vec!["slow".into()],
            checked: None,
        };
        assert!(
            base.dirty("scene", "native/bz", &d),
            "a first write is dirty"
        );
        assert!(!base.dirty("scene", "native/bz", &Decisions::default()));
        base.mark_agreed("scene", "native/bz", &d);
        assert!(!base.dirty("scene", "native/bz", &d), "agreed is not dirty");
        // a new write differs from the base: dirty again
        let mut d2 = d.clone();
        d2.state = PieceState::Hide;
        assert!(base.dirty("scene", "native/bz", &d2));
        // agreeing the default prunes the entry
        base.mark_agreed("scene", "native/bz", &Decisions::default());
        assert!(base.decisions("scene", "native/bz").is_none());
        // the base round-trips through its file
        base.mark_agreed("scene", "native/bz", &d);
        let text = base.format();
        assert_eq!(Base::parse(&text), base);
        assert_eq!(Base::parse("not json"), Base::default());
    }

    #[test]
    fn atomic_write_leaves_no_half_file() {
        let dir = std::env::temp_dir().join(format!("deadsh0w-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("native").join("wave.wgsl");
        atomic_write(&file, b"fn fs() {}").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"fn fs() {}");
        // no temp file is left behind
        let leftovers = std::fs::read_dir(file.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(leftovers, vec!["wave.wgsl"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ----- the pass, run against a fake server and a fake phone -----

    /// A fake server speaking the contract: pieces with source/thumb blobs,
    /// looks, and a log of every write.
    #[derive(Default)]
    struct FakeServer {
        pieces: Vec<(Piece, Vec<u8>, Vec<u8>)>,
        looks: Vec<Look>,
        fail_source_get: bool,
        log: Vec<String>,
    }

    impl FakeServer {
        fn entry(&self, kind: &str, name: &str) -> Option<&(Piece, Vec<u8>, Vec<u8>)> {
            self.pieces
                .iter()
                .find(|(p, _, _)| p.kind == kind && p.name == name)
        }
    }

    impl Transport for FakeServer {
        fn library(&mut self) -> Result<Manifest> {
            Ok(Manifest {
                pieces: self.pieces.iter().map(|(p, _, _)| p.clone()).collect(),
                looks: self.looks.clone(),
                tombstones: vec![],
            })
        }
        fn get_source(&mut self, kind: &str, name: &str) -> Result<Vec<u8>> {
            if self.fail_source_get {
                return Err(Error::Io("interrupted".into()));
            }
            self.entry(kind, name)
                .map(|(_, s, _)| s.clone())
                .filter(|s| !s.is_empty())
                .ok_or(Error::NotFound)
        }
        fn get_thumb(&mut self, kind: &str, name: &str) -> Result<Vec<u8>> {
            self.entry(kind, name)
                .map(|(_, _, t)| t.clone())
                .filter(|t| !t.is_empty())
                .ok_or(Error::NotFound)
        }
        fn put_source(&mut self, kind: &str, name: &str, _rev: &str, bytes: &[u8]) -> Result<()> {
            self.log.push(format!("put {kind}/{name}"));
            self.pieces.push((
                p(kind, name, _rev, true, false, PieceState::New, &[], None),
                bytes.to_vec(),
                vec![],
            ));
            Ok(())
        }
        fn put_thumb(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<()> {
            self.log.push(format!("thumb {kind}/{name}"));
            self.pieces.push((
                p(kind, name, "", false, true, PieceState::New, &[], None),
                vec![],
                bytes.to_vec(),
            ));
            Ok(())
        }
        fn patch(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<()> {
            self.log.push(format!("patch {kind}/{name}"));
            if let Some((p, _, _)) = self
                .pieces
                .iter_mut()
                .find(|(p, _, _)| p.kind == kind && p.name == name)
            {
                p.decisions = d.clone();
            }
            Ok(())
        }
        fn put_look(&mut self, look: &Look) -> Result<()> {
            self.log.push(format!("put look {}", look.name));
            self.looks.retain(|l| l.name != look.name);
            self.looks.push(look.clone());
            Ok(())
        }
        fn delete_look(&mut self, name: &str) -> Result<()> {
            self.log.push(format!("delete look {name}"));
            self.looks.retain(|l| l.name != name);
            Ok(())
        }
    }

    /// A fake phone whose writes are atomic (a write commits only on success),
    /// so a failed pass leaves no half file.
    #[derive(Default)]
    struct FakeFiles {
        pieces: Vec<Piece>,
        sources: std::collections::HashMap<String, Vec<u8>>,
        thumbs: std::collections::HashMap<String, Vec<u8>>,
        looks: Vec<Look>,
        tombstones: Vec<Tombstone>,
        base: Base,
        fail_write: bool,
        log: Vec<String>,
        packed: Vec<String>,
    }

    impl Files for FakeFiles {
        fn packed(&self, _kind: &str, name: &str) -> bool {
            self.packed.iter().any(|p| p == name)
        }
        fn manifest(&self) -> Manifest {
            Manifest {
                pieces: self
                    .pieces
                    .iter()
                    .map(|p| {
                        let mut p = p.clone();
                        p.dirty = self.base.dirty(&p.kind, &p.name, &p.decisions);
                        p
                    })
                    .collect(),
                looks: self.looks.clone(),
                tombstones: self.tombstones.clone(),
            }
        }
        fn source(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
            self.sources.get(&format!("{kind}\0{name}")).cloned()
        }
        fn thumb(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
            self.thumbs.get(&format!("{kind}\0{name}")).cloned()
        }
        fn write_source(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<()> {
            if self.fail_write {
                return Err(Error::Io("interrupted write".into()));
            }
            self.sources
                .insert(format!("{kind}\0{name}"), bytes.to_vec());
            Ok(())
        }
        fn write_thumb(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<()> {
            if self.fail_write {
                return Err(Error::Io("interrupted write".into()));
            }
            self.thumbs
                .insert(format!("{kind}\0{name}"), bytes.to_vec());
            Ok(())
        }
        fn keep_conflict(&mut self, kind: &str, name: &str) -> Result<()> {
            self.log.push(format!("conflict {kind}/{name}"));
            Ok(())
        }
        fn apply_decisions(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<()> {
            match self
                .pieces
                .iter_mut()
                .find(|p| p.kind == kind && p.name == name)
            {
                Some(p) => p.decisions = d.clone(),
                None => self.pieces.push(Piece {
                    kind: kind.into(),
                    name: name.into(),
                    decisions: d.clone(),
                    rev: String::new(),
                    source: false,
                    thumb: false,
                    dirty: false,
                }),
            }
            Ok(())
        }
        fn upsert_look(&mut self, look: &Look) -> Result<()> {
            self.looks.retain(|l| l.name != look.name);
            self.looks.push(look.clone());
            Ok(())
        }
        fn delete_look_local(&mut self, name: &str) -> Result<()> {
            self.looks.retain(|l| l.name != name);
            Ok(())
        }
        fn mark_agreed(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<()> {
            self.base.mark_agreed(kind, name, d);
            Ok(())
        }
    }

    #[test]
    fn a_packs_pieces_are_neither_downloaded_nor_uploaded() {
        let piece = |name: &str| p("cut", name, "abc", true, true, PieceState::New, &[], None);
        let mut server = FakeServer { pieces: vec![(piece("theirs"), b"1".to_vec(), b"jpg".to_vec())], ..Default::default() };
        let mut files = FakeFiles { packed: vec!["theirs".into(), "ours".into()], pieces: vec![piece("ours")], ..Default::default() };
        pass(&mut files, &mut server).unwrap();
        assert!(files.source("cut", "theirs").is_none());
        assert_eq!(server.pieces.len(), 1);
    }

    #[test]
    fn a_pass_downloads_a_missing_piece() {
        let mut server = FakeServer {
            pieces: vec![(
                p(
                    "scene",
                    "native/wave",
                    "abc",
                    true,
                    true,
                    PieceState::Keep,
                    &[],
                    None,
                ),
                b"fn fs() {}".to_vec(),
                b"jpg".to_vec(),
            )],
            ..Default::default()
        };
        let mut files = FakeFiles::default();
        let phone = files.manifest();
        run(&phone, &server.library().unwrap(), &mut files, &mut server).unwrap();
        assert_eq!(files.source("scene", "native/wave").unwrap(), b"fn fs() {}");
        assert_eq!(files.thumb("scene", "native/wave").unwrap(), b"jpg");
        // the server's state is adopted locally
        let piece = files
            .pieces
            .iter()
            .find(|p| p.name == "native/wave")
            .unwrap();
        assert_eq!(piece.decisions.state, PieceState::Keep);
    }

    #[test]
    fn an_interrupted_download_leaves_no_half_file() {
        let mut server = FakeServer {
            pieces: vec![(
                p(
                    "scene",
                    "native/wave",
                    "abc",
                    true,
                    true,
                    PieceState::New,
                    &[],
                    None,
                ),
                b"fn fs() {}".to_vec(),
                b"jpg".to_vec(),
            )],
            fail_source_get: true,
            ..Default::default()
        };
        let mut files = FakeFiles::default();
        let phone = files.manifest();
        assert!(run(&phone, &server.library().unwrap(), &mut files, &mut server).is_err());
        assert_eq!(files.source("scene", "native/wave"), None, "no half file");
        // a write that fails partway also leaves nothing
        let mut server = FakeServer {
            pieces: vec![(
                p(
                    "scene",
                    "native/wave",
                    "abc",
                    true,
                    true,
                    PieceState::New,
                    &[],
                    None,
                ),
                b"fn fs() {}".to_vec(),
                b"jpg".to_vec(),
            )],
            ..Default::default()
        };
        let mut files = FakeFiles {
            fail_write: true,
            ..Default::default()
        };
        let phone = files.manifest();
        assert!(run(&phone, &server.library().unwrap(), &mut files, &mut server).is_err());
        assert_eq!(files.source("scene", "native/wave"), None, "no half file");
    }

    #[test]
    fn a_pass_uploads_a_piece_the_server_lacks() {
        let mut files = FakeFiles {
            pieces: vec![p(
                "scene",
                "native/mandelbrot",
                "def",
                true,
                true,
                PieceState::Hide,
                &[],
                None,
            )],
            sources: [(
                "scene\0native/mandelbrot".to_owned(),
                b"fn fs() {}".to_vec(),
            )]
            .into(),
            thumbs: [("scene\0native/mandelbrot".to_owned(), b"jpg".to_vec())].into(),
            ..Default::default()
        };
        let mut server = FakeServer::default();
        let phone = files.manifest();
        run(&phone, &server.library().unwrap(), &mut files, &mut server).unwrap();
        assert!(
            server.entry("scene", "native/mandelbrot").is_some(),
            "uploaded"
        );
        assert!(
            server
                .log
                .iter()
                .any(|l| l == "patch scene/native/mandelbrot"),
            "state pushed"
        );
    }
}
