mod art;
mod autopilot;
mod cuts;
mod files;
mod hub;
mod lead;
mod lights;
pub mod link;
mod listener;
pub mod meter;
pub mod mdns;
mod moments;
mod pace;
pub mod protocol;
mod rotation;
mod server;
mod synth;
#[cfg(all(feature = "wpe", target_os = "linux"))]
pub mod webview;

pub use files::Files;
pub use art::ArtCache;
pub use autopilot::CUE_BLEND;
pub use cuts::Cuts;
pub use hub::{CUT_OPACITY, Hub, LOG_LINES};
pub use lead::Lead;
pub use listener::Listener;
pub use mdns::Mdns;
pub use meter::{Meter, Sound};
pub use pace::Pace;
pub use protocol::{Action, HudMode, Level, State, Telemetry};
pub use rotation::{Rotation, froze, track_key};
pub use server::{downsample, router, spawn};
pub use synth::Synth;

pub fn lan_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip())
}
