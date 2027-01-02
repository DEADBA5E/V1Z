//! DEADSH0W, the show a phone or a TV runs by itself: the tracker (egui) on
//! the device's own screen, the renderer's finished frame on an external
//! display, in the stream and in the tracker's preview. The decks are read
//! in-process by `prodjlink`. The `android` and `apple` crates give it
//! windows, touches, sound and an encoder.

pub mod battery;
mod controls;
mod copilot;
pub mod cores;
pub mod cuts;
pub mod debug;
pub mod display;
mod files;
pub mod host;
pub mod hotspot;
mod huddraw;
mod library;
pub mod lights;
mod link;
mod mapping;
pub mod mic;
mod model;
mod net;
mod paint;
mod perf;
mod qr;
mod remote;
pub mod scan;
mod scenes;
mod show;
mod source;
mod spotify;
pub mod stream;
pub mod sync;
mod tls;
mod transition;
pub mod webcuts;
pub mod wire;
mod words;

pub use files::Files;
pub use host::{Host, Setup, Window};

/// A debug knob like `debug.deadsh0w.output`: an Android system property, or
/// elsewhere the environment variable of that name with `_` for the dots.
#[cfg(target_os = "android")]
pub(crate) fn property(name: &str) -> Option<String> {
    let name = std::ffi::CString::new(name).ok()?;
    let mut buf = [0u8; libc::PROP_VALUE_MAX as usize];
    let n = unsafe { libc::__system_property_get(name.as_ptr(), buf.as_mut_ptr().cast()) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

#[cfg(not(target_os = "android"))]
pub(crate) fn property(name: &str) -> Option<String> {
    std::env::var(name.replace('.', "_").to_uppercase()).ok()
}

pub(crate) fn size_property(name: &str) -> Option<(u32, u32)> {
    let (w, h) = property(name)?
        .split_once('x')
        .map(|(w, h)| (w.parse().ok(), h.parse().ok()))?;
    Some((w?, h?))
}
