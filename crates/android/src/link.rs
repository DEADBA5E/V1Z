use crate::bundle::Files;
use hud::link::Target;
use hud::{Action, Hub, HudMode, Level, Listener, Mdns, State};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

const PORT: u16 = 8790;

pub struct Link {
    pub actions: mpsc::Receiver<Action>,
    pub hub: Arc<Hub>,
}

impl Link {
    pub fn start(files: &Files, hidden: Vec<String>) -> anyhow::Result<Self> {
        let name = std::env::var("V1Z_NAME").unwrap_or_else(|_| "Android TV".into());
        let ip = hud::lan_ip().map_or_else(|| "localhost".into(), |ip| ip.to_string());
        let url = format!("http://{ip}:{PORT}/");
        let (hub, actions) = Hub::new(State {
            mode: HudMode::Compact,
            url: url.clone(),
            host: name.clone(),
            engine: "MilkDrop 2.25c".into(),
            scene: "milkdrop".into(),
            audio: "test pulse".into(),
            viz_opacity: 1.0,
            art: true,
            art_opacity: 1.0,
            cut_opacity: hud::CUT_OPACITY,
            art_warp: 0.8,
            art_grade: 0.72,
            art_follow: true,
            hud_opacity: 1.0,
            qr: Some(true),
            lights_on: true,
            lights_level: 1.0,
            palettes: render::art::PALETTES.iter().map(|(name, stops)| hud::protocol::Palette { name: (*name).into(), colors: stops.iter().map(|c| format!("#{c:06x}")).collect() }).collect(),
            ..Default::default()
        });
        hub.art().set_dir(files.root.with_file_name("art"));
        let served = hud::Files { milkdrop_data: files.root.join("data"), milkdrop_textures: files.root.join("textures"), presets: files.presets.clone(), hidden: hidden.into_iter().collect(), art: vec![] };
        hud::spawn(hub.clone(), SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)), served)?;
        let mdns = Mdns::new().map_err(|e| hub.log("mdns", Level::Warn, format!("{e:#}"))).ok();
        if let Some(Err(e)) = mdns.as_ref().map(|m| m.announce(&name, "projector", PORT, &url)) {
            hub.log("mdns", Level::Warn, format!("{e:#}"));
        }
        let listener = Some(Listener::new(program(), "cdj").named(&name));
        let target = match crate::property("debug.v1z.link").as_deref() {
            Some("own") => Target::Discover { mdns: None, listener },
            Some(addr) => Target::Fixed(addr.into()),
            None => Target::Discover { mdns, listener },
        };
        hud::link::spawn(hub.clone(), target)?;
        Ok(Self { actions, hub })
    }
}

fn program() -> PathBuf {
    Path::new(&std::env::var_os("V1Z_LIBS").unwrap_or_default()).join("libl1nk.so")
}
