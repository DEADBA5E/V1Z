//! The DEBUG page of the drawer: what the phone is plugged into (Debug.java
//! reads power, displays, USB and networks every few seconds) and what the
//! app is doing with it (the link, the stream, the wire), as lines of text.

use std::sync::Mutex;
use tracker::{Control, Setting};

static REPORT: Mutex<String> = Mutex::new(String::new());

/// What the device says it is plugged into, as lines of text.
pub fn report(report: String) {
    *REPORT.lock().unwrap() = report;
}

/// The LINK page: where this device stands on the decks' network, the
/// devices announcing, each deck's track and where it came from, then the
/// link's last words.
pub fn link(report: &[String], log: &[String]) -> Vec<Control> {
    let mut text = report.join("\n");
    if report.is_empty() {
        text += "the link did not start: see DEBUG";
    }
    text += "\nLOG\n";
    for line in log {
        text += &format!("  {line}\n");
    }
    vec![Control {
        key: "link.report".into(),
        label: text,
        value: Setting::Code {
            side: 0,
            dark: Vec::new(),
        },
        options: Vec::new(),
    }]
}

/// The page: the app's own lines, then the phone's.
pub fn controls(decks: usize, link: &[String]) -> Vec<Control> {
    let mut text = String::from("V1Z\n");
    text += &format!("  decks heard: {decks}\n");
    // the link in short: this device's line, and any track it cannot name
    for line in link {
        let own = link.get(1) == Some(line);
        if own || line.contains("unknown:") || line.contains("kept copy") {
            text += &format!("  link: {}\n", line.trim());
        }
    }
    text += &format!(
        "  stream {}, {} watching\n",
        if crate::stream::config().on {
            "on"
        } else {
            "off"
        },
        crate::stream::watching(),
    );
    if let Some(group) = crate::sync::group_says() {
        text += &format!("  app group: {group}\n");
    }
    text += if crate::wire::up() {
        "  ethernet: a router's network\n"
    } else {
        "  ethernet: tethered, or none\n"
    };
    text += &REPORT.lock().unwrap();
    vec![Control {
        key: "debug.report".into(),
        label: text,
        value: Setting::Code {
            side: 0,
            dark: Vec::new(),
        },
        options: Vec::new(),
    }]
}
