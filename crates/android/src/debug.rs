//! The DEBUG page of the drawer: what the phone is plugged into (Debug.java
//! reads power, displays, USB and networks every few seconds) and what the
//! app is doing with it (the link, the stream, the wire), as lines of text.

use std::sync::Mutex;
use tracker::{Control, Setting};

static REPORT: Mutex<String> = Mutex::new(String::new());

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Debug_debug(
    env: *mut jni_sys::JNIEnv,
    _class: *mut std::ffi::c_void,
    report: jni_sys::jstring,
) {
    *REPORT.lock().unwrap() = crate::hotspot::string(env, report);
}

/// The page: the app's own lines, then the phone's.
pub fn controls(decks: usize) -> Vec<Control> {
    let mut text = String::from("V1Z\n");
    text += &format!("  decks heard: {decks}\n");
    text += &format!(
        "  stream {}, {} watching\n  stream sent over {}\n",
        if crate::stream::config().on {
            "on"
        } else {
            "off"
        },
        crate::stream::watching(),
        crate::wire::over_now(),
    );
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
