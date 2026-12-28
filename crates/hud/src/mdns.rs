use anyhow::Context;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::net::SocketAddr;

pub const HUB_SERVICE: &str = "_v1z._tcp.local.";
pub const LINK_SERVICE: &str = "_l1nk._tcp.local.";

#[derive(Clone)]
pub struct Mdns(ServiceDaemon);

#[derive(Clone, Debug)]
pub struct Peer {
    pub name: String,
    pub addr: SocketAddr,
}

impl Mdns {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self(ServiceDaemon::new().context("start mDNS")?))
    }

    pub fn announce(&self, name: &str, role: &str, port: u16, url: &str) -> anyhow::Result<()> {
        let host = format!("{}-v1z.local.", name.split('.').next().unwrap_or(name));
        let txt = [("name", name), ("role", role), ("version", env!("CARGO_PKG_VERSION")), ("url", url)];
        let info = ServiceInfo::new(HUB_SERVICE, name, &host, "", port, &txt[..]).context("describe the hub for mDNS")?.enable_addr_auto();
        self.0.register(info).context("advertise the hub on mDNS")
    }

    pub fn stop(&self, service: &str) {
        let _ = self.0.stop_browse(service);
    }

    pub async fn find(&self, service: &str) -> anyhow::Result<Peer> {
        let events = self.0.browse(service).context("browse mDNS")?;
        let found = async {
            while let Ok(event) = events.recv_async().await {
                let ServiceEvent::ServiceResolved(s) = event else { continue };
                let Some(ip) = s.get_addresses_v4().into_iter().next() else { continue };
                let name = s.get_property_val_str("name").map(str::to_string).unwrap_or_else(|| s.get_fullname().trim_end_matches(service).trim_end_matches('.').to_string());
                return Some(Peer { name, addr: SocketAddr::from((ip, s.get_port())) });
            }
            None
        }
        .await;
        self.stop(service);
        found.context("mDNS browse ended")
    }
}
