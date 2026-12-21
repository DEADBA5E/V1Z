use anyhow::{Context, bail};
use drm::control::{Device as _, Mode, ModeTypeFlags, connector};
use std::fs::File;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};

pub struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl drm::Device for Card {}
impl drm::control::Device for Card {}

pub struct Kms {
    pub card: Card,
    pub connector: connector::Handle,
    pub width: u32,
    pub height: u32,
    pub refresh_mhz: u32,
    crtc_index: Option<u32>,
}

fn refresh_mhz(m: &Mode) -> u32 {
    let (_, _, htotal) = m.hsync();
    let (_, _, vtotal) = m.vsync();
    let hz = m.clock() as f64 * 1000.0 / (htotal as f64 * vtotal as f64);
    (hz * 1000.0 + 0.5) as u32
}

fn connector_name(info: &connector::Info) -> String {
    let iface = match info.interface() {
        connector::Interface::HDMIA => "HDMI-A".to_string(),
        connector::Interface::HDMIB => "HDMI-B".to_string(),
        connector::Interface::DisplayPort => "DP".to_string(),
        connector::Interface::EmbeddedDisplayPort => "eDP".to_string(),
        other => format!("{other:?}"),
    };
    format!("{iface}-{}", info.interface_id())
}

#[repr(C)]
#[derive(Default)]
struct WaitVblank {
    kind: u32,
    sequence: u32,
    tval_sec: i64,
    tval_usec: i64,
}

const DRM_IOCTL_DROP_MASTER: libc::c_ulong = 0x641f;
const DRM_IOCTL_WAIT_VBLANK: libc::c_ulong = 0xC018_643A;

impl Kms {
    pub fn open(want: Option<&str>, width: u32, height: u32) -> anyhow::Result<Self> {
        let mut last_err = None;
        for n in 0..4 {
            let path = format!("/dev/dri/card{n}");
            let Ok(file) = std::fs::OpenOptions::new().read(true).write(true).open(&path) else { continue };
            let card = Card(file);
            match pick(&card, want, width, height) {
                Ok((connector, mode, name)) => {
                    let rc = unsafe { libc::ioctl(card.0.as_raw_fd(), DRM_IOCTL_DROP_MASTER) };
                    let (w, h) = mode.size();
                    eprintln!("kms: {path} {name} {w}x{h}@{} (dropped master rc={rc})", mode.vrefresh());
                    return Ok(Self {
                        card,
                        connector,
                        width: w as u32,
                        height: h as u32,
                        refresh_mhz: refresh_mhz(&mode),
                        crtc_index: None,
                    });
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no DRM card")))
    }

    pub fn fd(&self) -> i32 {
        self.card.0.as_raw_fd()
    }

    pub fn period_ms(&self) -> f64 {
        1e6 / self.refresh_mhz as f64
    }

    pub fn resolve_crtc(&mut self) {
        let crtc = (|| {
            let info = self.card.get_connector(self.connector, false).ok()?;
            let enc = self.card.get_encoder(info.current_encoder()?).ok()?;
            let crtc = enc.crtc()?;
            let res = self.card.resource_handles().ok()?;
            res.crtcs().iter().position(|&c| c == crtc)
        })();
        self.crtc_index = crtc.map(|i| i as u32);
    }

    pub fn vblank_seq(&self) -> Option<u32> {
        let idx = self.crtc_index?;
        let mut kind = 0x1u32;
        if idx == 1 {
            kind |= 0x2000_0000;
        } else if idx > 1 {
            kind |= (idx << 1) & 0x3e;
        }
        let mut req = WaitVblank { kind, ..Default::default() };
        let r = unsafe { libc::ioctl(self.card.0.as_raw_fd(), DRM_IOCTL_WAIT_VBLANK, &mut req as *mut WaitVblank) };
        (r == 0).then_some(req.sequence)
    }
}

fn pick(card: &Card, want: Option<&str>, w: u32, h: u32) -> anyhow::Result<(connector::Handle, Mode, String)> {
    let res = card.resource_handles().context("resource handles")?;
    for &c in res.connectors() {
        let info = card.get_connector(c, true)?;
        let name = connector_name(&info);
        if want.is_some_and(|want| !name.eq_ignore_ascii_case(want)) {
            continue;
        }
        if info.state() != connector::State::Connected {
            continue;
        }
        let best = info
            .modes()
            .iter()
            .filter(|m| m.size() == (w as u16, h as u16) && m.vrefresh() == 60)
            .max_by_key(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED));
        if let Some(m) = best {
            return Ok((c, *m, name));
        }
        let modes: Vec<String> = info.modes().iter().map(|m| format!("{}x{}@{}", m.size().0, m.size().1, m.vrefresh())).collect();
        bail!("{name} has no {w}x{h}@60 mode (has {})", modes.join(" "));
    }
    bail!("no connected connector{} with {w}x{h}@60", want.map(|w| format!(" named {w}")).unwrap_or_default())
}
