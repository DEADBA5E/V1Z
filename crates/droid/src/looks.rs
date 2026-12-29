//! The looks: csquared's presets made in the manager — the scene on air, the
//! cut on air, the cut text and the drawer's settings, saved under a name.
//! This is the file they live in, and the bounds a look must pass.

use crate::library::bad_name;
use serde::{Deserialize, Serialize};
use tracker::manager::Look;

/// The server's now, as the contract's RFC3339 `updated`.
pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

/// A look the phone deleted, kept as a tombstone so a delete wins over an
/// older copy and is not resurrected by a later sync.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tombstone {
    pub name: String,
    pub updated: String,
}

/// The looks file: every saved look, in the order they were saved, and the
/// tombstones of the ones deleted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    pub looks: Vec<Look>,
    pub deleted: Vec<Tombstone>,
}

impl Looks {
    /// Read a looks file; a missing or broken file is no looks.
    pub fn parse(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn format(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn get(&self, name: &str) -> Option<&Look> {
        self.looks.iter().find(|l| l.name == name)
    }

    /// Save a look under its name: a new one joins the end, an existing one
    /// is replaced in place, and a tombstone of the same name is lifted (the
    /// look is saved again).
    pub fn upsert(&mut self, look: Look) {
        self.deleted.retain(|t| t.name != look.name);
        if let Some(at) = self.looks.iter().position(|l| l.name == look.name) {
            self.looks[at] = look;
        } else {
            self.looks.push(look);
        }
    }

    /// Delete a look and record a tombstone, so the delete wins over an older
    /// copy on the other side and never resurrects it.
    pub fn delete(&mut self, name: &str) {
        self.looks.retain(|l| l.name != name);
        if !self.deleted.iter().any(|t| t.name == name) {
            self.deleted.push(Tombstone {
                name: name.to_owned(),
                updated: now(),
            });
        }
    }

    /// The tombstone of a deleted look, if the phone has one.
    pub fn tombstone(&self, name: &str) -> Option<&Tombstone> {
        self.deleted.iter().find(|t| t.name == name)
    }
}

/// Whether a look is fit to keep: its name and scene are the contract's names
/// and kinds, and every setting is a number, a bool or a string. `None` is
/// the ok case; `Some(reason)` says why not.
pub fn valid_look(look: &Look) -> Option<&'static str> {
    if bad_name(&look.name) {
        return Some("bad look name");
    }
    if !matches!(look.scene.kind.as_str(), "scene" | "preset") {
        return Some("bad scene kind");
    }
    if bad_name(&look.scene.name) {
        return Some("bad scene name");
    }
    if !look.cut.is_empty() && bad_name(&look.cut) {
        return Some("bad cut name");
    }
    if look.text.chars().count() > 200 {
        return Some("cut text too long");
    }
    if look
        .settings
        .values()
        .any(|v| !(v.is_number() || v.is_boolean() || v.is_string()))
    {
        return Some("bad setting");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tracker::manager::SceneRef;

    fn look(name: &str) -> Look {
        Look {
            name: name.into(),
            scene: SceneRef {
                kind: "scene".into(),
                name: "native/bz".into(),
            },
            cut: String::new(),
            text: String::new(),
            settings: [("art".into(), json!(true))].into(),
            updated: String::new(),
        }
    }

    #[test]
    fn looks_round_trip_and_upsert() {
        let mut looks = Looks::default();
        looks.upsert(look("one"));
        looks.upsert(look("two"));
        let text = looks.format();
        assert_eq!(Looks::parse(&text), looks);
        // replace in place, not append
        let mut three = look("two");
        three.cut = "strobe".into();
        looks.upsert(three);
        assert_eq!(looks.looks.len(), 2);
        assert_eq!(looks.get("two").unwrap().cut, "strobe");
        looks.delete("one");
        assert_eq!(looks.looks.len(), 1);
        assert!(looks.get("one").is_none());
    }

    #[test]
    fn a_look_is_bounded() {
        assert_eq!(valid_look(&look("fine")), None);
        assert_eq!(valid_look(&look("")), Some("bad look name"));
        assert_eq!(valid_look(&look("..")), Some("bad look name"));
        assert_eq!(valid_look(&look(&"x".repeat(201))), Some("bad look name"));
        let mut bad_scene = look("x");
        bad_scene.scene.kind = "video".into();
        assert_eq!(valid_look(&bad_scene), Some("bad scene kind"));
        let mut bad_setting = look("x");
        bad_setting.settings.insert("art".into(), json!([1, 2]));
        assert_eq!(valid_look(&bad_setting), Some("bad setting"));
    }
}
