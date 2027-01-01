//! The DMX adapter, as Java hands it over (`Dmx.java`): V1Z's own lights, lit
//! from the show by `hud`. Taken from V1Z (MIT).

use hud::protocol::LightsStatus;
use hud::{Hub, Level};
use std::io;
use std::net::Ipv4Addr;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const RETRY: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Again,
    Permission,
}

enum Plugged {
    Blocked,
    Usb(io::Result<OwnedFd>),
}

static ASKED: (Mutex<Option<Ask>>, Condvar) = (Mutex::new(None), Condvar::new());
static PLUGGED: Mutex<Option<Plugged>> = Mutex::new(None);

fn wake(ask: Ask) {
    ASKED.0.lock().unwrap().replace(ask);
    ASKED.1.notify_one();
}

pub fn ask() {
    wake(Ask::Permission);
}

// ------------------------------------------------------------- settings
//
// The lights' settings, kept in one small file in the app's storage, like the
// microphone's and Art-Net's: the lane switch, the fixture's DMX start
// address, the Art-Net universe, and whether the USB adapter sends the frame.

static SETTINGS: Mutex<Option<tracker::Lights>> = Mutex::new(None);
static KEPT: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Take up the last run's settings, and keep them in `file` from now on.
pub fn restore(file: std::path::PathBuf) {
    let kept = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str::<tracker::Lights>(&text).ok())
        .unwrap_or_default()
        .clamped();
    let _ = KEPT.set(file);
    *SETTINGS.lock().unwrap() = Some(kept);
}

fn settings() -> tracker::Lights {
    SETTINGS
        .lock()
        .unwrap()
        .get_or_insert_with(tracker::Lights::default)
        .clone()
}

fn set_settings(f: impl FnOnce(&mut tracker::Lights)) {
    {
        let mut s = SETTINGS.lock().unwrap();
        f(s.get_or_insert_with(tracker::Lights::default));
    }
    keep();
}

fn keep() {
    let Some(file) = KEPT.get() else { return };
    let text = serde_json::to_string_pretty(&settings()).unwrap_or_default();
    let _ = std::fs::write(file, text);
}

/// The lights lane is on: the switch, or, unset, whether lights are in use —
/// the USB adapter is connected (and its output on) or Art-Net is on.
pub fn lane_on(state: &hud::State) -> bool {
    let s = settings();
    let in_use = artnet() || (s.usb && state.lights == LightsStatus::Connected);
    s.lane_on(in_use)
}

/// The fixture's DMX start address, 1..=512.
pub fn address() -> u16 {
    settings().address
}

/// The Art-Net universe, 0..=15.
pub fn universe() -> u16 {
    settings().universe
}

/// Whether the USB adapter sends the frame.
pub fn usb_on() -> bool {
    settings().usb
}

/// Set the lights lane's switch, and remember it.
pub fn set_lane(on: bool) {
    set_settings(|s| s.lane = Some(on));
}

/// Set the fixture's DMX start address, clamped to 1..=512, and remember it.
pub fn set_address(address: u16) {
    set_settings(|s| s.address = address.clamp(1, 512));
}

/// Set the Art-Net universe, clamped to 0..=15, and remember it.
pub fn set_universe(universe: u16) {
    set_settings(|s| s.universe = universe.min(15));
}

/// Turn the USB adapter's output on or off, and remember it. Off stops the
/// sender at once; on asks for the adapter again.
pub fn set_usb(on: bool) {
    set_settings(|s| s.usb = on);
    if on {
        wake(Ask::Again);
    } else {
        SENDER.lock().unwrap().take();
    }
}

#[derive(Default)]
pub struct Plug {
    lost: Option<Instant>,
}

impl Plug {
    pub fn check(&mut self, hub: &Arc<Hub>) {
        if let Some(plugged) = PLUGGED.lock().unwrap().take() {
            connect(hub, plugged);
        }
        if hub.read(|s| s.lights) != LightsStatus::Unplugged {
            self.lost = None;
        } else if self.lost.get_or_insert_with(Instant::now).elapsed() >= RETRY {
            self.lost = None;
            wake(Ask::Again);
        }
    }
}

/// The rig, and the thread that sends it. V1Z's hub has a rig of its own, but
/// that one only hears a deck and only changes scene under autopilot; this
/// one also hears the microphone's tape, and turns with every scene and cut.
///
/// The droid's lights lane can hold the lights: a cue sets a look or a state
/// that stands until the next lights cue, and FOLLOW hands the lights back to
/// the visuals. V1Z's `Rig` only advances its scene, so the held scene and the
/// forced dark live here, around the rig it wraps.
struct Lights {
    rig: dmx::Rig,
    /// Follow the visuals (advance on scene and cut change). A lights cue
    /// holds by turning this off; FOLLOW turns it back on.
    follow: bool,
    /// Forced dark: LIGHTS OFF.
    dark: bool,
    /// A held strobe, when a strobe cue set one; else the MIX drawer's.
    strobe: Option<bool>,
    /// The scene the rig is on, 0..6, kept in step with its turn.
    scene: usize,
}

/// The six looks of V1Z's rig, in the rig's scene order (LOOK 1 = scene 0).
const SCENES: usize = 6;

impl Default for Lights {
    fn default() -> Self {
        Self {
            rig: Default::default(),
            follow: true,
            dark: false,
            strobe: None,
            scene: 0,
        }
    }
}

impl Lights {
    fn advance(&mut self, seconds: f32, now: Instant) {
        if !self.follow {
            return;
        }
        self.rig.advance(seconds, now);
        self.scene = (self.scene + 1) % SCENES;
    }

    fn set_look(&mut self, look: u8, seconds: f32, now: Instant) {
        self.follow = false;
        self.dark = false;
        self.strobe = None;
        let target = usize::from(look.saturating_sub(1)) % SCENES;
        let delta = (target + SCENES - self.scene) % SCENES;
        for _ in 0..delta {
            self.rig.advance(seconds, now);
        }
        self.scene = target;
    }

    fn next_look(&mut self, seconds: f32, now: Instant) {
        self.follow = false;
        self.dark = false;
        self.strobe = None;
        self.rig.advance(seconds, now);
        self.scene = (self.scene + 1) % SCENES;
    }

    fn follow(&mut self) {
        self.follow = true;
        self.dark = false;
        self.strobe = None;
    }

    fn off(&mut self) {
        self.follow = false;
        self.dark = true;
    }

    fn on(&mut self) {
        self.follow = false;
        self.dark = false;
        self.strobe = None;
    }

    fn strobe(&mut self, on: bool) {
        self.follow = false;
        self.dark = false;
        self.strobe = Some(on);
    }
}

static RIG: Mutex<Option<Lights>> = Mutex::new(None);
static SENDER: Mutex<Option<dmx::Sender>> = Mutex::new(None);

/// The visuals changed: the lights take their next scene, over `seconds`,
/// while they follow. A held cue stops this.
pub fn advance(seconds: f32) {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .advance(seconds, Instant::now());
}

/// A lights cue: hold a named look (LOOK 1..6).
pub fn set_look(look: u8, seconds: f32) {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .set_look(look, seconds, Instant::now());
}

/// A lights cue: hold the next look (NEXT LOOK).
pub fn next_look(seconds: f32) {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .next_look(seconds, Instant::now());
}

/// A lights cue: back to changing with the visuals (FOLLOW).
pub fn follow() {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .follow();
}

/// A lights cue: dark, and stay dark (LIGHTS OFF).
pub fn off() {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .off();
}

/// A lights cue: back to lit (LIGHTS ON).
pub fn on() {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .on();
}

/// A lights cue: the strobe on or off, and held.
pub fn strobe(on: bool) {
    RIG.lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .strobe(on);
}

/// What the lights move to: the lead deck, else the microphone's tape.
fn music(hub: &Hub, now: Instant) -> Option<dmx::Music> {
    let lead = hub.lead().map(|l| droid::lights::Music {
        beats: l.beats(now),
        bpm: l.bpm as f32,
        low: l.levels(now)[0],
        playing: l.playing,
    });
    let mic = Some(crate::mic::live()).map(|live| {
        // on CLOCK the generator's low band drives the lights, not the mic
        let low = crate::mic::generated().map_or_else(crate::mic::low, |g| g.low);
        droid::lights::mic_music(
            droid::mic::beats(live.bpm, live.anchor, f64::from(live.position_ms)),
            live.bpm,
            low,
        )
    });
    droid::lights::music(lead, mic).map(|m| dmx::Music {
        beats: m.beats,
        bpm: m.bpm,
        low: m.low,
        playing: m.playing,
    })
}

/// V1Z's rig always paints its fixture at address 1 (the fixture is fixed
/// there upstream); move its 14 channels to the start address the operator
/// set, truncating at the end of the universe.
fn place(mut universe: dmx::Universe, address: u16) -> dmx::Universe {
    if address == 1 {
        return universe;
    }
    let fixture: [u8; 14] = universe[..14].try_into().unwrap();
    universe.fill(0);
    let start = (address - 1) as usize;
    let n = 14.min(512 - start);
    universe[start..start + n].copy_from_slice(&fixture[..n]);
    universe
}

/// The lights' next frame, worked out from the show, and kept for whoever
/// else sends it.
fn frame(hub: &Hub) -> dmx::Universe {
    let now = Instant::now();
    let (mut controls, colors) = hub.read(|s| {
        (
            dmx::Controls {
                level: s.lights_level,
                on: s.lights_on,
                strobe: s.lights_strobe,
            },
            hub.accents(s),
        )
    });
    let music = music(hub, now);
    let universe = {
        let mut rig = RIG.lock().unwrap();
        let lights = rig.get_or_insert_with(Default::default);
        // a held lights cue overrides the MIX drawer
        if lights.dark {
            controls.on = false;
            controls.level = 0.0;
        }
        if let Some(strobe) = lights.strobe {
            controls.strobe = strobe;
        }
        lights.rig.paint(colors, now);
        let universe = lights.rig.light(music, controls, now);
        place(universe, address())
    };
    *LAST.lock().unwrap() = universe;
    universe
}

/// The frame last worked out.
static LAST: Mutex<dmx::Universe> = Mutex::new([0; 512]);

// ---------------------------------------------------------------- Art-Net
//
// The same frame over the network: ArtDmx packets (Art-Net 4, OpCode 0x5000),
// the universe the operator set, broadcast at 40 a second on every network
// the phone is on (the venue's wifi, its hotspot, the wire). A node
// at the fixtures turns them back into DMX, so the lights need no cable to the
// droid.

const ARTNET_PORT: u16 = 6454;
const ARTNET_EVERY: Duration = Duration::from_millis(25);
/// How often the Art-Net sender looks at which networks the phone is on.
const ARTNET_LOOK: Duration = Duration::from_secs(2);

static ARTNET: AtomicBool = AtomicBool::new(false);
static ARTNET_KEPT: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

pub fn artnet() -> bool {
    ARTNET.load(Ordering::Relaxed)
}

pub fn set_artnet(on: bool) {
    ARTNET.store(on, Ordering::Relaxed);
    if let Some(file) = &*ARTNET_KEPT.lock().unwrap() {
        let _ = std::fs::write(file, if on { "on" } else { "off" });
    }
}

/// An ArtDmx packet for the universe.
fn art_dmx(sequence: u8, universe: u16, data: &dmx::Universe) -> Vec<u8> {
    let mut p = Vec::with_capacity(18 + data.len());
    p.extend_from_slice(b"Art-Net\0");
    p.extend_from_slice(&0x5000u16.to_le_bytes());
    p.extend_from_slice(&14u16.to_be_bytes());
    p.push(sequence);
    p.push(0);
    p.extend_from_slice(&universe.to_le_bytes());
    p.extend_from_slice(&(data.len() as u16).to_be_bytes());
    p.extend_from_slice(data);
    p
}

/// Start the Art-Net sender; whether it sends is the switch, remembered in `file`.
pub fn start_artnet(hub: Arc<Hub>, file: std::path::PathBuf) {
    ARTNET.store(
        std::fs::read_to_string(&file).is_ok_and(|s| s.trim() == "on"),
        Ordering::Relaxed,
    );
    *ARTNET_KEPT.lock().unwrap() = Some(file);
    let _ = std::thread::Builder::new()
        .name("artnet".into())
        .spawn(move || {
            // a socket for each network the phone is on, bound to its address
            // there: a broadcast leaves by the interface that owns the address
            // it is sent from, so a node on the hotspot or the wire hears it
            // as one on the venue's wifi does
            let mut sockets: Vec<(Ipv4Addr, std::net::UdpSocket)> = Vec::new();
            let mut looked: Option<Instant> = None;
            let mut sequence = 0u8;
            let mut said: Option<Vec<Sent>> = None;
            let mut next = Instant::now();
            loop {
                // ! By the clock, not a sleep after the work: 40 packets a second, not 38.
                next = (next + ARTNET_EVERY).max(Instant::now());
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
                if !artnet() {
                    sockets.clear();
                    said = None;
                    looked = None;
                    ARTNET_SENT.lock().unwrap().clear();
                    continue;
                }
                // the adapter's thread works the frame out when there is one
                let frame = if SENDER.lock().unwrap().is_some() {
                    *LAST.lock().unwrap()
                } else {
                    frame(&hub)
                };
                if looked.is_none_or(|t| t.elapsed() >= ARTNET_LOOK) {
                    looked = Some(Instant::now());
                    let on = droid::net::reachable(&crate::net::interfaces());
                    sockets.retain(|(ip, _)| on.contains(ip));
                    for ip in on {
                        if sockets.iter().any(|(have, _)| *have == ip) {
                            continue;
                        }
                        if let Ok(socket) = artnet_socket(ip) {
                            sockets.push((ip, socket));
                        }
                    }
                }
                // 0 is "no sequence" in Art-Net: count 1..=255
                sequence = sequence % 255 + 1;
                let packet = art_dmx(sequence, universe(), &frame);
                let sent: Vec<Sent> = sockets
                    .iter()
                    .map(|(ip, socket)| (*ip, artnet_send(socket, &packet, ARTNET_PORT)))
                    .collect();
                if said.as_ref() != Some(&sent) {
                    for line in droid::lights::artnet_said(universe(), &sent) {
                        let level = if line.contains("refused") { Level::Warn } else { Level::Info };
                        hub.log("lights", level, line);
                    }
                    ARTNET_SENT.lock().unwrap().clone_from(&sent);
                    said = Some(sent);
                }
            }
        });
}

/// An address Art-Net leaves from, and the refusal when the system would not
/// take the last packet sent from it.
type Sent = (Ipv4Addr, Option<prodjlink::Refusal>);

static ARTNET_SENT: Mutex<Vec<Sent>> = Mutex::new(Vec::new());
static ARTNET_SENDING: prodjlink::Sending = prodjlink::Sending::new();

fn artnet_socket(ip: Ipv4Addr) -> io::Result<std::net::UdpSocket> {
    let socket = std::net::UdpSocket::bind((ip, 0))?;
    socket.set_broadcast(true)?;
    Ok(socket)
}

/// One packet to everyone on the socket's network: the refusal, when the
/// system gave one (an iPhone without the multicast entitlement: EHOSTUNREACH).
fn artnet_send(socket: &std::net::UdpSocket, packet: &[u8], port: u16) -> Option<prodjlink::Refusal> {
    ARTNET_SENDING
        .send(|| socket.send_to(packet, (Ipv4Addr::BROADCAST, port)))
        .err()
        .map(|e| prodjlink::Refusal::of(&e))
}

/// What the ART-NET switch is called: where it sends from, or the refusal.
pub fn artnet_label() -> String {
    droid::lights::artnet_label(
        artnet(),
        &ARTNET_SENT.lock().unwrap(),
        ARTNET_SENDING.held(Instant::now()),
    )
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn light(hub: &Arc<Hub>, port: impl dmx::Port) -> io::Result<()> {
    let mut sender = SENDER.lock().unwrap();
    sender.take();
    let (feed, lost) = (hub.clone(), hub.clone());
    *sender = Some(dmx::Sender::spawn(
        port,
        move || frame(&feed),
        move |e| {
            lost.log("lights", Level::Warn, format!("lost the DMX adapter: {e}"));
            lost.update(|s| s.lights = LightsStatus::Unplugged);
        },
    )?);
    hub.log("lights", Level::Info, "DMX adapter connected");
    hub.update(|s| s.lights = LightsStatus::Connected);
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn light_usb(hub: &Arc<Hub>, usb: OwnedFd) -> std::io::Result<()> {
    light(hub, dmx::OpenDmx::new(usb)?)
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn light_usb(_hub: &Arc<Hub>, _usb: OwnedFd) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

fn connect(hub: &Arc<Hub>, plugged: Plugged) {
    let connected = match plugged {
        Plugged::Blocked => {
            hub.log(
                "lights",
                Level::Warn,
                "V1Z needs permission to use the DMX adapter",
            );
            return hub.update(|s| s.lights = LightsStatus::Blocked);
        }
        Plugged::Usb(_) if !usb_on() => {
            hub.log(
                "lights",
                Level::Info,
                "DMX adapter connected but the USB output is off",
            );
            return;
        }
        Plugged::Usb(usb) => usb.and_then(|usb| light_usb(hub, usb)),
    };
    if let Err(e) = connected {
        hub.log(
            "lights",
            Level::Warn,
            format!("can't use the DMX adapter: {e}"),
        );
        hub.update(|s| s.lights = LightsStatus::Unplugged);
    }
}

/// Wait for the show to ask for the DMX adapter: whether it may ask the user
/// for permission.
pub fn await_ask() -> bool {
    ASKED
        .1
        .wait_while(ASKED.0.lock().unwrap(), |asked| asked.is_none())
        .unwrap()
        .take()
        == Some(Ask::Permission)
}

/// Android's prompt for the adapter is up and not yet answered.
static ASKING: AtomicBool = AtomicBool::new(false);

/// The prompt went up: the lights wait on an answer at the phone.
pub fn asking() {
    ASKING.store(true, Ordering::Relaxed);
}

/// What the drawer's LIGHTS switch is called: where the lights stand.
pub fn label(state: &hud::State) -> &'static str {
    use droid::lights::Adapter;
    let adapter = match state.lights {
        LightsStatus::None => Adapter::None,
        LightsStatus::Blocked => Adapter::Blocked,
        LightsStatus::Connected => Adapter::Connected,
        LightsStatus::Unplugged => Adapter::Unplugged,
    };
    droid::lights::label(adapter, usb_on(), ASKING.load(Ordering::Relaxed), artnet())
}

/// The DMX adapter's open device, or `None` when the user refused it.
pub fn plug(usb: Option<std::io::Result<OwnedFd>>) {
    ASKING.store(false, Ordering::Relaxed);
    *PLUGGED.lock().unwrap() = Some(usb.map_or(Plugged::Blocked, Plugged::Usb));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artnet_keeps_the_refusal_the_system_gave() {
        let heard = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = heard.local_addr().unwrap().port();
        let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        // ! Without SO_BROADCAST the system refuses a broadcast: EHOSTUNREACH on a Mac, EACCES on Linux.
        let refusal = artnet_send(&socket, &art_dmx(1, 0, &[0; 512]), port).unwrap();
        assert!(refusal.name().is_some(), "{refusal}");
        let label = droid::lights::artnet_label(true, &[(Ipv4Addr::LOCALHOST, Some(refusal.clone()))], None);
        assert_eq!(label, format!("ART-NET: REFUSED, {refusal}").to_uppercase());
    }

    #[test]
    fn an_art_dmx_packet_is_530_bytes_for_the_universe() {
        let packet = art_dmx(7, 3, &[9; 512]);
        assert_eq!(packet.len(), 530);
        assert_eq!(&packet[..12], b"Art-Net\0\x00\x50\x00\x0e");
        assert_eq!(packet[12..18], [7, 0, 3, 0, 2, 0]);
    }
}
