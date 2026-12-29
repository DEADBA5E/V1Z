mod art;
mod cuts;
mod files;
mod hub;
mod lead;
mod lights;
pub mod link;
mod listener;
pub mod meter;
pub mod mdns;
mod pace;
pub mod protocol;
mod server;
mod synth;
#[cfg(all(feature = "wpe", target_os = "linux"))]
pub mod webview;

pub use files::Files;
pub use art::ArtCache;
pub use autopilot::{CUE_BLEND, Rotation, froze};
pub use cuts::bundled as bundled_cuts;
pub use hub::{CUT_OPACITY, Hub, LOG_LINES};
pub use lead::{Lead, Tracker as LeadTracker};
pub use listener::Listener;
pub use mdns::Mdns;
pub use meter::{Meter, Sound};
pub use pace::Pace;
pub use protocol::{Action, HudMode, Level, State, Telemetry, track_key};
pub use server::{downsample, router, spawn};
pub use synth::Synth;

pub fn lan_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip())
}
