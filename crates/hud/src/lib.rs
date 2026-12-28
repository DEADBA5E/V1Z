mod art;
mod files;
mod hub;
pub mod link;
mod listener;
pub mod mdns;
pub mod protocol;
mod server;
#[cfg(all(feature = "wpe", target_os = "linux"))]
pub mod webview;

pub use files::Files;
pub use art::ArtCache;
pub use hub::{Hub, LOG_LINES};
pub use listener::Listener;
pub use mdns::Mdns;
pub use protocol::{Action, HudMode, Level, State, Telemetry};
pub use server::{downsample, router, spawn};

pub fn lan_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip())
}
