//! The pure, host-testable logic of the DEADSH0W droid (the android app).
//!
//! The android crate is `#![cfg(target_os = "android")]` and pulls V1Z's
//! `hud`/`dmx`/`render` crates and the Android NDK, so none of its logic can
//! run on a host. What can be reasoned about without a phone or a GPU lives
//! here: the tracker's model of the decks and the microphone tape, the tape's
//! clock and beat math, the lights' choice of what to move to, the QR code of
//! the tracker's address, the scene-picture name check, and the rule that only
//! the deck on air fires cues.

pub mod air;
pub mod device;
pub mod display;
pub mod library;
pub mod lights;
pub mod pace;
pub mod looks;
pub mod mic;
pub mod model;
pub mod net;
pub mod pilot;
pub mod qr;
pub mod scenes;
pub mod spectrum;
pub mod stream;
pub mod streamcfg;
pub mod sync;
pub mod transition;
pub mod uvc;
pub mod words;
