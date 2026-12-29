//! The library's pure logic: what the manager's decisions mean, how they are
//! kept in a state file, and how the listing the `/api/v1z/library` contract
//! answers is built from what the server has.
//!
//! One list for hiding: the droid's `skipped.txt` (a name a line) is the
//! single list of what NEXT, RANDOM and the autopilot never deal. A piece's
//! `hide` state is being in that list. Everything else the manager decides —
//! `keep`, tags, and the harness's `checked` verdict — lives in a state file,
//! keyed by kind then name, so a name may hold slashes.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use tracker::manager::{folder_of, Patch, Piece, PieceState, KINDS};

/// A name the contract refuses: empty, "..", a leading "/", over 200 bytes,
/// or a path that could walk out of its folder (a backslash, an empty or
/// `.`/`..` segment).
pub fn bad_name(name: &str) -> bool {
    name.is_empty()
        || name == ".."
        || name.starts_with('/')
        || name.len() > 200
        || name.contains('\\')
        || name
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
}

/// Whether `kind` is one of the contract's kinds.
pub fn valid_kind(kind: &str) -> bool {
    KINDS.contains(&kind)
}

/// The first 12 hex of the sha256 of a source, the piece's `rev`. Empty when
/// there is no source (e.g. a kernel scene compiled into the app).
pub fn rev(source: &[u8]) -> String {
    let digest = Sha256::digest(source);
    let hex = hex::encode(digest);
    hex.chars().take(12).collect()
}

/// One piece's decision, as the state file stores it: whether it is kept, its
/// tags, and the harness's verdict. Hidden is not here — it is the skipped
/// list itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub keep: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
}

/// The state file: the decisions by kind, then name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub pieces: BTreeMap<String, BTreeMap<String, Record>>,
}

impl State {
    /// Read a state file; a missing or broken file is an empty decision.
    pub fn parse(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn format(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn record(&self, kind: &str, name: &str) -> &Record {
        self.pieces
            .get(kind)
            .and_then(|m| m.get(name))
            .map_or(&EMPTY, |r| r)
    }
}

/// A stand-in for the absent record, so `record` can return a reference.
static EMPTY: Record = Record {
    keep: false,
    tags: Vec::new(),
    checked: None,
};

/// The state a piece is in: hidden wins over kept, else kept, else new.
pub fn state_of(skipped: bool, keep: bool) -> PieceState {
    if skipped {
        PieceState::Hide
    } else if keep {
        PieceState::Keep
    } else {
        PieceState::New
    }
}

/// Apply a patch to a piece: the skipped list takes the hide, the state file
/// takes the keep, the tags and the checked verdict. An empty record is
/// pruned so the file stays small.
pub fn apply_patch(
    state: &mut State,
    skipped: &mut BTreeSet<String>,
    kind: &str,
    name: &str,
    patch: &Patch,
) {
    let record = state
        .pieces
        .entry(kind.to_owned())
        .or_default()
        .entry(name.to_owned())
        .or_default();
    if let Some(s) = patch.state {
        match s {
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
    }
    if let Some(tags) = &patch.tags {
        record.tags = clean_tags(tags);
    }
    if let Some(checked) = patch.checked {
        record.checked = Some(checked);
    }
    // a record that decides nothing is not worth keeping
    if !record.keep && record.tags.is_empty() && record.checked.is_none() {
        if let Some(map) = state.pieces.get_mut(kind) {
            map.remove(name);
            if map.is_empty() {
                state.pieces.remove(kind);
            }
        }
    }
}

/// A tag as it is kept: lower case, one word, at most 24 characters.
pub fn clean_tag(tag: &str) -> Option<String> {
    let t: String = tag
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect();
    let t = t.to_lowercase();
    (!t.is_empty() && t.chars().count() <= 24).then_some(t)
}

/// Tags as they are kept: cleaned, de-duplicated, at most 16.
pub fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        if let Some(c) = clean_tag(t) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        if out.len() >= 16 {
            break;
        }
    }
    out
}

/// What the server has of one piece, before any decision: its kind and name,
/// its `rev` (empty when it has no source, e.g. a kernel scene compiled into
/// the app), whether GET piece answers, and whether it has a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: String,
    pub name: String,
    pub rev: String,
    pub source: bool,
    pub thumb: bool,
}

/// The library listing: every entry with its folder, rev, state, tags and
/// checked verdict, as the contract's `pieces`.
pub fn listing(entries: &[Entry], state: &State, skipped: &BTreeSet<String>) -> Vec<Piece> {
    entries
        .iter()
        .map(|e| {
            let record = state.record(&e.kind, &e.name);
            Piece {
                kind: e.kind.clone(),
                name: e.name.clone(),
                rev: e.rev.clone(),
                folder: folder_of(&e.kind, &e.name),
                state: state_of(skipped.contains(&e.name), record.keep),
                tags: record.tags.clone(),
                checked: record.checked,
                thumb: e.thumb,
                source: e.source,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_bounded() {
        assert!(!bad_name("geiss/tunnel"));
        assert!(!bad_name("a"));
        assert!(bad_name(""));
        assert!(bad_name(".."));
        assert!(bad_name("/etc"));
        assert!(bad_name("a/../b"));
        assert!(bad_name("a\\b"));
        assert!(bad_name("a//b"));
        assert!(bad_name("a/."));
        assert!(bad_name(&"x".repeat(201)));
    }

    #[test]
    fn kinds_are_the_contracts() {
        assert!(valid_kind("scene"));
        assert!(valid_kind("preset"));
        assert!(valid_kind("cut"));
        assert!(!valid_kind("look"));
    }

    #[test]
    fn rev_is_the_first_twelve_hex_of_sha256() {
        // the known sha256 of the empty string
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(rev(b""), &empty[..12]);
        assert_eq!(rev(b"a"), &hex_like(b"a")[..12]);
        assert_eq!(rev(b"").len(), 12);
    }

    // a hand-rolled sha256 helper for the "a" case, to hold rev to the wire
    fn hex_like(data: &[u8]) -> String {
        hex::encode(Sha256::digest(data))
    }

    #[test]
    fn a_hidden_piece_is_skipped_a_kept_one_is_kept() {
        assert_eq!(state_of(true, false), PieceState::Hide);
        assert_eq!(state_of(true, true), PieceState::Hide);
        assert_eq!(state_of(false, true), PieceState::Keep);
        assert_eq!(state_of(false, false), PieceState::New);
    }

    #[test]
    fn a_patch_hides_keeps_and_clears() {
        let mut state = State::default();
        let mut skipped = BTreeSet::new();
        apply_patch(
            &mut state,
            &mut skipped,
            "scene",
            "native/bz",
            &Patch {
                state: Some(PieceState::Hide),
                tags: None,
                checked: None,
            },
        );
        assert!(skipped.contains("native/bz"));
        apply_patch(
            &mut state,
            &mut skipped,
            "scene",
            "native/bz",
            &Patch {
                state: Some(PieceState::Keep),
                tags: Some(vec![" Slow ".into(), "slow".into(), "KEEP".into()]),
                checked: Some(true),
            },
        );
        assert!(!skipped.contains("native/bz"));
        let rec = state.record("scene", "native/bz");
        assert!(rec.keep);
        assert_eq!(rec.tags, vec!["slow", "keep"]);
        assert_eq!(rec.checked, Some(true));
        // clear it
        apply_patch(
            &mut state,
            &mut skipped,
            "scene",
            "native/bz",
            &Patch {
                state: Some(PieceState::New),
                tags: Some(vec![]),
                checked: None,
            },
        );
        assert!(!skipped.contains("native/bz"));
        assert!(!state.record("scene", "native/bz").keep);
        assert!(state.record("scene", "native/bz").tags.is_empty());
        // checked is not cleared by a patch that leaves it out
        assert_eq!(state.record("scene", "native/bz").checked, Some(true));
    }

    #[test]
    fn the_state_file_round_trips() {
        let mut state = State::default();
        state.pieces.entry("scene".into()).or_default().insert(
            "native/bz".into(),
            Record {
                keep: true,
                tags: vec!["wave".into()],
                checked: Some(true),
            },
        );
        let text = state.format();
        assert_eq!(State::parse(&text), state);
        assert_eq!(State::parse("not json"), State::default());
    }

    #[test]
    fn the_listing_joins_what_the_server_has_with_what_was_decided() {
        let entries = vec![
            Entry {
                kind: "scene".into(),
                name: "native/bz".into(),
                rev: String::new(), // a kernel scene: no source, no rev
                source: false,
                thumb: true,
            },
            Entry {
                kind: "preset".into(),
                name: "Geiss/Geiss - X.milk".into(),
                rev: rev(b"milk"),
                source: true,
                thumb: false,
            },
            Entry {
                kind: "cut".into(),
                name: "dead-bz".into(),
                rev: rev(b"js"),
                source: true,
                thumb: true,
            },
        ];
        let mut state = State::default();
        state.pieces.entry("preset".into()).or_default().insert(
            "Geiss/Geiss - X.milk".into(),
            Record {
                keep: true,
                tags: vec!["milk".into()],
                checked: None,
            },
        );
        let skipped = BTreeSet::from(["native/bz".to_owned()]);
        let pieces = listing(&entries, &state, &skipped);
        assert_eq!(pieces.len(), 3);
        let scene = &pieces[0];
        assert_eq!(scene.rev, "", "no source, no rev");
        assert!(!scene.source);
        assert!(scene.thumb);
        assert_eq!(scene.folder, "native");
        assert_eq!(scene.state, PieceState::Hide);
        let preset = &pieces[1];
        assert_eq!(preset.rev, rev(b"milk"));
        assert!(preset.source);
        assert_eq!(preset.folder, "Geiss");
        assert_eq!(preset.state, PieceState::Keep);
        assert_eq!(preset.tags, vec!["milk"]);
        let cut = &pieces[2];
        assert_eq!(cut.folder, "dead");
        assert_eq!(cut.state, PieceState::New);
    }
}
