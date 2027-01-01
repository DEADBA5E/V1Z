//! The deadstream sign-in: the device token the droid keeps for the account,
//! claimed with a code DEADSTREAM shows, so the library sync reaches the same
//! account a phone does. The token is kept in the app's files dir, never
//! logged and never served by any route; SIGN OUT forgets it and deletes the
//! device.
//!
//! The claim is `POST /api/devices/claim` with `{"code": "...", "name":
//! "deadsh0w"}` and answers `{"token", "user", "name"}`. The droid has no
//! keyboard: the code is typed in the web tracker, where there is one.
//!
//! An iPhone with DEADSTREAM installed and signed in needs no code: the two
//! apps share an app group ([`APP_GROUP`]), DEADSTREAM keeps its token in the
//! group's keychain, and V1Z asks the server for a code with it (`POST
//! /api/devices`, DEADSTREAM's Add device) and claims that. The token V1Z
//! keeps is its own; DEADSTREAM's is used for that one request and dropped.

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
    /// `deadstream` when the sign-in came from DEADSTREAM on the same iPhone
    /// (the app group), empty when a code was typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub from: String,
}

/// What [`Device::from`] holds for a sign-in the app group gave.
pub const FROM_DEADSTREAM: &str = "deadstream";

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

/// The app group an iPhone's V1Z shares with DEADSTREAM: a container and a
/// keychain access group, which iOS gives only to an app signed with
/// `com.apple.security.application-groups` naming it.
pub const APP_GROUP: &str = "group.app.deadca7.stream";

/// What the app group held when the iPhone app looked.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Group {
    /// Nobody looked: not an iPhone.
    #[default]
    Unasked,
    /// iOS gave no container for the group: the app is signed without it.
    Refused { keychain: i32 },
    /// The group is there and DEADSTREAM left no token in it.
    Empty { keychain: i32 },
    /// DEADSTREAM's session on this phone: its server and its token.
    Session { server: String, token: String },
}

impl Group {
    /// From what the iPhone app read: whether
    /// `containerURL(forSecurityApplicationGroupIdentifier:)` answered, the
    /// keychain query's `OSStatus`, the server DEADSTREAM saved and its token.
    pub fn read(container: bool, keychain: i32, server: &str, token: &str) -> Self {
        if !container {
            Self::Refused { keychain }
        } else if token.is_empty() {
            Self::Empty { keychain }
        } else {
            Self::Session { server: server.to_owned(), token: token.to_owned() }
        }
    }
}

/// A keychain `OSStatus` by the name Security.framework gives it.
pub fn keychain_says(status: i32) -> String {
    match status {
        0 => "errSecSuccess".to_owned(),
        -25300 => "errSecItemNotFound".to_owned(),
        -34018 => "errSecMissingEntitlement".to_owned(),
        n => format!("OSStatus {n}"),
    }
}

/// The DEBUG page's line on the app group: what iOS gave, and whether
/// DEADSTREAM's session was in it. Never the token.
pub fn group_says(group: &Group, default: &str) -> Option<String> {
    Some(match group {
        Group::Unasked => return None,
        Group::Refused { keychain } => format!(
            "none: iOS gave no container for {APP_GROUP}, keychain {}",
            keychain_says(*keychain)
        ),
        Group::Empty { keychain } => format!(
            "{APP_GROUP}, DEADSTREAM not signed in (keychain {})",
            keychain_says(*keychain)
        ),
        Group::Session { server, .. } => {
            format!("{APP_GROUP}, DEADSTREAM signed in to {}", resolve_server(server, default))
        }
    })
}

/// A server address as DEADSTREAM's phone app resolves the one it saved:
/// trimmed, no trailing slash, `https://` when typed without a scheme, the
/// host in lower case, and `default` when nothing is saved.
pub fn resolve_server(saved: &str, default: &str) -> String {
    let s = saved.trim().trim_end_matches('/');
    if s.is_empty() {
        return default.trim_end_matches('/').to_owned();
    }
    let s = if s.contains("://") { s.to_owned() } else { format!("https://{s}") };
    let (scheme, rest) = s.split_once("://").unwrap_or(("https", &s));
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    format!("{scheme}://{}{path}", host.to_lowercase())
}

/// What V1Z does with the group while it is signed out.
#[derive(Clone, Debug, PartialEq)]
pub enum Offer<'a> {
    /// Nothing to take: the code prompt, as before.
    None,
    /// DEADSTREAM's token is for another server than the one V1Z syncs with.
    OtherServer(String),
    /// A session for V1Z's server: ask it for a code with this token.
    Take(&'a str),
}

/// DEADSTREAM's token is only ever sent to the server DEADSTREAM uses it on.
pub fn offer<'a>(group: &'a Group, base: &str, default: &str) -> Offer<'a> {
    let Group::Session { server, token } = group else {
        return Offer::None;
    };
    let theirs = resolve_server(server, default);
    if theirs == resolve_server(base, default) {
        Offer::Take(token)
    } else {
        Offer::OtherServer(theirs)
    }
}

/// The code in the answer to `POST /api/devices` (`{"code", "expires"}`).
pub fn code_in(answer: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(answer).ok()?;
    let code = v.get("code")?.as_str()?;
    (!code.is_empty()).then(|| code.to_owned())
}

/// Where a signed-out V1Z stands with DEADSTREAM's session.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Standing {
    /// Nothing tried yet, or nothing to try.
    #[default]
    Idle,
    /// SIGN OUT was pressed: the session waits for SIGN IN WITH DEADSTREAM.
    Left,
    /// The server could not be reached; tried again.
    Offline,
    /// The server refused the session, in its words.
    Refused(String),
}

const TYPE_A_CODE: &str = "TYPE A CODE FROM DEADSTREAM'S ADD DEVICE";

/// The INPUT page's sync lines: whose account it is and where the sign-in
/// came from; signed out on an iPhone, what the app group gave and why a
/// code is still asked for.
pub fn status(
    device: Option<&Device>,
    online: bool,
    group: &Group,
    offer: &Offer,
    standing: &Standing,
) -> String {
    if let Some(d) = device {
        let mut line = account_line(Some(d));
        if !online {
            line += " · OFFLINE";
        }
        if d.from == FROM_DEADSTREAM {
            line += &format!("\nFROM DEADSTREAM ON THIS PHONE (APP GROUP {APP_GROUP})");
        }
        return line;
    }
    let why = match (group, offer, standing) {
        (Group::Unasked, ..) => return account_line(None),
        (Group::Refused { keychain }, ..) => format!(
            "NO APP GROUP: iOS GAVE NO CONTAINER FOR {APP_GROUP}\nKEYCHAIN: {}\n{TYPE_A_CODE}",
            keychain_says(*keychain)
        ),
        (Group::Empty { keychain }, ..) => format!(
            "APP GROUP {APP_GROUP}: DEADSTREAM IS NOT SIGNED IN ON THIS PHONE\nKEYCHAIN: {}\n{TYPE_A_CODE}",
            keychain_says(*keychain)
        ),
        (_, Offer::OtherServer(theirs), _) => format!(
            "DEADSTREAM ON THIS PHONE IS SIGNED IN TO {theirs}, ANOTHER SERVER\n{TYPE_A_CODE}"
        ),
        (_, _, Standing::Left) => {
            "DEADSTREAM IS SIGNED IN ON THIS PHONE: SIGN IN WITH DEADSTREAM, BELOW".to_owned()
        }
        (_, _, Standing::Refused(said)) => {
            format!("DEADSTREAM'S SESSION ON THIS PHONE WAS REFUSED: {said}\n{TYPE_A_CODE}")
        }
        (_, _, Standing::Offline) => {
            "DEADSTREAM IS SIGNED IN ON THIS PHONE: OFFLINE, TRYING AGAIN".to_owned()
        }
        (_, _, Standing::Idle) => "SIGNING IN WITH DEADSTREAM ON THIS PHONE".to_owned(),
    };
    format!("{}\n{why}", account_line(None))
}

/// Whether the drawer offers SIGN IN WITH DEADSTREAM: signed out, a session
/// for V1Z's server in the group, and V1Z not already taking it by itself.
pub fn can_ask(device: Option<&Device>, offer: &Offer, standing: &Standing) -> bool {
    device.is_none()
        && matches!(offer, Offer::Take(_))
        && matches!(standing, Standing::Left | Standing::Refused(_))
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
            from: String::new(),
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
                from: String::new(),
            })),
            "SIGNED IN AS x@y.z"
        );
    }

    const BASE: &str = "https://stream.deadca7.app";

    fn session(server: &str) -> Group {
        Group::read(true, 0, server, "theirs")
    }

    fn device(from: &str) -> Device {
        Device { token: "t".into(), user: "u-1a2b".into(), name: DEVICE_NAME.into(), from: from.into() }
    }

    #[test]
    fn a_typed_sign_in_keeps_the_old_token_file() {
        assert!(!device("").format().contains("from"));
        let d = device(FROM_DEADSTREAM);
        assert_eq!(Device::parse(&d.format()), Some(d));
    }

    #[test]
    fn no_container_is_the_missing_entitlement_whatever_the_keychain_said() {
        assert_eq!(Group::read(false, -34018, "", ""), Group::Refused { keychain: -34018 });
        assert_eq!(Group::read(false, -25300, "", ""), Group::Refused { keychain: -25300 });
        assert_eq!(Group::read(false, 0, "", "tok"), Group::Refused { keychain: 0 });
    }

    #[test]
    fn a_group_without_a_token_is_deadstream_signed_out() {
        assert_eq!(Group::read(true, -25300, "", ""), Group::Empty { keychain: -25300 });
        assert_eq!(
            Group::read(true, 0, "", "tok"),
            Group::Session { server: String::new(), token: "tok".into() }
        );
    }

    #[test]
    fn servers_resolve_as_deadstream_resolves_them() {
        assert_eq!(resolve_server("", BASE), BASE);
        assert_eq!(resolve_server("  ", BASE), BASE);
        assert_eq!(resolve_server("stream.deadca7.app/", BASE), BASE);
        assert_eq!(resolve_server("https://Stream.DEADCA7.app//", BASE), BASE);
        assert_eq!(resolve_server("http://10.0.0.5:8462", BASE), "http://10.0.0.5:8462");
        assert_eq!(resolve_server("Example.com/Deadstream/", BASE), "https://example.com/Deadstream");
    }

    #[test]
    fn the_token_goes_only_to_the_server_deadstream_uses() {
        assert_eq!(offer(&session(""), BASE, BASE), Offer::Take("theirs"));
        assert_eq!(offer(&session("stream.deadca7.app"), BASE, BASE), Offer::Take("theirs"));
        assert_eq!(
            offer(&session("http://10.0.0.5:8462"), BASE, BASE),
            Offer::OtherServer("http://10.0.0.5:8462".into())
        );
        assert_eq!(
            offer(&session(""), "http://127.0.0.1:8462", BASE),
            Offer::OtherServer(BASE.into())
        );
        assert_eq!(offer(&session("http://127.0.0.1:8462/"), "http://127.0.0.1:8462", BASE), Offer::Take("theirs"));
        for g in [Group::Unasked, Group::Refused { keychain: -34018 }, Group::Empty { keychain: -25300 }] {
            assert_eq!(offer(&g, BASE, BASE), Offer::None);
        }
    }

    #[test]
    fn the_code_is_read_from_the_servers_answer() {
        assert_eq!(code_in(br#"{"code":"ABCD-EFGH","expires":"2026-12-31T00:00:00Z"}"#), Some("ABCD-EFGH".into()));
        assert_eq!(code_in(br#"{"code":""}"#), None);
        assert_eq!(code_in(br#"{"expires":"x"}"#), None);
        assert_eq!(code_in(b"demo is read-only"), None);
    }

    #[test]
    fn signed_in_says_whose_account_and_that_deadstream_gave_it() {
        let g = session("");
        let o = offer(&g, BASE, BASE);
        assert_eq!(
            status(Some(&device(FROM_DEADSTREAM)), true, &g, &o, &Standing::Idle),
            "SIGNED IN AS u-1a2b\nFROM DEADSTREAM ON THIS PHONE (APP GROUP group.app.deadca7.stream)"
        );
        assert_eq!(
            status(Some(&device(FROM_DEADSTREAM)), false, &g, &o, &Standing::Idle),
            "SIGNED IN AS u-1a2b · OFFLINE\nFROM DEADSTREAM ON THIS PHONE (APP GROUP group.app.deadca7.stream)"
        );
        assert_eq!(status(Some(&device("")), true, &g, &o, &Standing::Idle), "SIGNED IN AS u-1a2b");
        assert_eq!(
            status(Some(&device("")), false, &Group::Unasked, &Offer::None, &Standing::Idle),
            "SIGNED IN AS u-1a2b · OFFLINE"
        );
    }

    #[test]
    fn signed_out_off_an_iphone_reads_as_before() {
        assert_eq!(status(None, false, &Group::Unasked, &Offer::None, &Standing::Idle), "SIGNED OUT");
    }

    #[test]
    fn without_the_entitlement_the_code_prompt_says_why() {
        let g = Group::read(false, -34018, "", "");
        assert_eq!(
            status(None, false, &g, &Offer::None, &Standing::Idle),
            "SIGNED OUT\nNO APP GROUP: iOS GAVE NO CONTAINER FOR group.app.deadca7.stream\nKEYCHAIN: errSecMissingEntitlement\nTYPE A CODE FROM DEADSTREAM'S ADD DEVICE"
        );
        assert!(!can_ask(None, &Offer::None, &Standing::Idle));
    }

    #[test]
    fn with_the_group_and_no_deadstream_session_it_says_that() {
        let g = Group::read(true, -25300, "", "");
        assert_eq!(
            status(None, true, &g, &Offer::None, &Standing::Idle),
            "SIGNED OUT\nAPP GROUP group.app.deadca7.stream: DEADSTREAM IS NOT SIGNED IN ON THIS PHONE\nKEYCHAIN: errSecItemNotFound\nTYPE A CODE FROM DEADSTREAM'S ADD DEVICE"
        );
    }

    #[test]
    fn a_session_says_where_the_sign_in_stands() {
        let g = session("");
        let o = offer(&g, BASE, BASE);
        let says = |s: Standing| status(None, false, &g, &o, &s);
        assert_eq!(says(Standing::Idle), "SIGNED OUT\nSIGNING IN WITH DEADSTREAM ON THIS PHONE");
        assert_eq!(says(Standing::Offline), "SIGNED OUT\nDEADSTREAM IS SIGNED IN ON THIS PHONE: OFFLINE, TRYING AGAIN");
        assert_eq!(
            says(Standing::Left),
            "SIGNED OUT\nDEADSTREAM IS SIGNED IN ON THIS PHONE: SIGN IN WITH DEADSTREAM, BELOW"
        );
        assert_eq!(
            says(Standing::Refused("HTTP 403 demo is read-only".into())),
            "SIGNED OUT\nDEADSTREAM'S SESSION ON THIS PHONE WAS REFUSED: HTTP 403 demo is read-only\nTYPE A CODE FROM DEADSTREAM'S ADD DEVICE"
        );
        let other = offer(&g, "http://127.0.0.1:8462", BASE);
        assert_eq!(
            status(None, false, &g, &other, &Standing::Idle),
            "SIGNED OUT\nDEADSTREAM ON THIS PHONE IS SIGNED IN TO https://stream.deadca7.app, ANOTHER SERVER\nTYPE A CODE FROM DEADSTREAM'S ADD DEVICE"
        );
    }

    #[test]
    fn the_button_shows_only_when_v1z_is_not_taking_the_session_itself() {
        let g = session("");
        let o = offer(&g, BASE, BASE);
        assert!(can_ask(None, &o, &Standing::Left));
        assert!(can_ask(None, &o, &Standing::Refused("HTTP 401".into())));
        assert!(!can_ask(None, &o, &Standing::Idle));
        assert!(!can_ask(None, &o, &Standing::Offline));
        assert!(!can_ask(Some(&device("")), &o, &Standing::Left));
        assert!(!can_ask(None, &Offer::OtherServer("x".into()), &Standing::Left));
    }

    #[test]
    fn the_debug_line_says_what_the_group_gave_and_never_the_token() {
        assert_eq!(group_says(&Group::Unasked, BASE), None);
        assert_eq!(
            group_says(&Group::read(false, -34018, "", ""), BASE).unwrap(),
            "none: iOS gave no container for group.app.deadca7.stream, keychain errSecMissingEntitlement"
        );
        assert_eq!(
            group_says(&Group::read(true, -25300, "", ""), BASE).unwrap(),
            "group.app.deadca7.stream, DEADSTREAM not signed in (keychain errSecItemNotFound)"
        );
        assert_eq!(
            group_says(&session(""), BASE).unwrap(),
            "group.app.deadca7.stream, DEADSTREAM signed in to https://stream.deadca7.app"
        );
    }

    #[test]
    fn keychain_statuses_have_their_names() {
        assert_eq!(keychain_says(0), "errSecSuccess");
        assert_eq!(keychain_says(-25291), "OSStatus -25291");
    }
}
