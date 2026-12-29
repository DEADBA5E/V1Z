//! The deadstream sign-in: the device token the droid keeps for the account,
//! claimed with a code DEADSTREAM shows, so the library sync reaches the same
//! account a phone does. The token is kept in the app's files dir, never
//! logged and never served by any route; SIGN OUT forgets it and deletes the
//! device.
//!
//! The claim is `POST /api/devices/claim` with `{"code": "...", "name":
//! "deadsh0w"}` and answers `{"token", "user", "name"}`. The droid has no
//! keyboard: the code is typed in the web tracker, where there is one.

use serde::{Deserialize, Serialize};

/// The device name the droid claims under. When the account already holds the
/// name, the server hands back the next free one (`deadsh0w 2`); the answer's
/// `name` is what we keep, and what SIGN OUT deletes.
pub const DEVICE_NAME: &str = "deadsh0w";

/// A claimed device: the token, the account (email), and the device name the
/// server actually assigned.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub token: String,
    pub user: String,
    pub name: String,
}

impl Device {
    /// Read a token file; a missing, broken or token-less file is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let d: Device = serde_json::from_str(text).ok()?;
        (!d.token.is_empty()).then_some(d)
    }

    /// The token file's text.
    pub fn format(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// The claim body for a code: the code as typed (case, spaces and dashes are
/// ignored by the server), under the droid's device name.
pub fn claim_body(code: &str) -> serde_json::Value {
    serde_json::json!({ "code": code, "name": DEVICE_NAME })
}

/// The account a device is signed in as, one line for the INPUT page.
pub fn account_line(device: Option<&Device>) -> String {
    match device {
        Some(d) if !d.user.is_empty() => format!("SIGNED IN AS {}", d.user),
        Some(_) => "SIGNED IN".to_owned(),
        None => "SIGNED OUT".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_file_round_trips() {
        let d = Device {
            token: "tok".into(),
            user: "csquared@deadca7.app".into(),
            name: DEVICE_NAME.into(),
        };
        let text = d.format();
        assert_eq!(Device::parse(&text), Some(d));
    }

    #[test]
    fn a_missing_or_broken_token_is_no_signin() {
        assert_eq!(Device::parse("not json"), None);
        assert_eq!(Device::parse(r#"{"user":"u","name":"deadsh0w"}"#), None);
        assert_eq!(
            Device::parse(r#"{"token":"","user":"u","name":"deadsh0w"}"#),
            None
        );
    }

    #[test]
    fn an_old_file_without_new_fields_reads() {
        let d = Device::parse(r#"{"token":"tok"}"#).unwrap();
        assert_eq!(d.token, "tok");
        assert_eq!(d.user, "");
        assert_eq!(d.name, "");
    }

    #[test]
    fn the_claim_uses_the_droid_name() {
        assert_eq!(
            claim_body("abcd efgh"),
            serde_json::json!({"code":"abcd efgh","name":"deadsh0w"})
        );
    }

    #[test]
    fn the_account_line_names_the_account() {
        assert_eq!(account_line(None), "SIGNED OUT");
        assert_eq!(
            account_line(Some(&Device {
                token: "t".into(),
                user: "x@y.z".into(),
                name: DEVICE_NAME.into(),
            })),
            "SIGNED IN AS x@y.z"
        );
    }
}
