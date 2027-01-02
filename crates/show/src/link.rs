//! The decks, read natively by `prodjlink`, published into the hub that the
//! web admin and the tracker both read. No sidecar.

use crate::files::Files;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use hud::link::{Feed, Show as _};
use hud::{Action, Hub, HudMode, Level, Mdns, State};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

pub const PORT: u16 = 1337;
const POLL: Duration = Duration::from_millis(33);
const IP_REFRESH: Duration = Duration::from_secs(1);

pub struct Link {
    pub actions: mpsc::Receiver<Action>,
    pub decks: Option<Arc<prodjlink::Link>>,
    pub hub: Arc<Hub>,
    pub remote: crate::remote::Remote,
    /// The tracker's address as last published.
    ip: String,
    checked: Option<Instant>,
}

impl Link {
    pub fn start(files: &Files, hidden: Vec<String>) -> anyhow::Result<Self> {
        let name = std::env::var("DEADSH0W_NAME").unwrap_or_else(|_| "DEADSH0W".into());
        let ip = crate::net::station().map_or_else(|| "localhost".into(), |ip| ip.to_string());
        let url = format!("http://{ip}:{PORT}/tracker");
        let (hub, actions) = Hub::new(State {
            mode: HudMode::Hidden,
            url: url.clone(),
            host: name.clone(),
            engine: "MilkDrop 2.25c".into(),
            scene: "milkdrop".into(),
            audio: "test pulse".into(),
            viz_opacity: 1.0,
            art: true,
            art_opacity: 1.0,
            art_warp: 0.8,
            art_grade: 0.72,
            art_follow: true,
            hud_opacity: 1.0,
            lights_on: true,
            lights_level: 1.0,
            qr: Some(true),
            palettes: render::art::PALETTES
                .iter()
                .map(|(name, stops)| hud::protocol::Palette {
                    name: (*name).into(),
                    colors: stops.iter().map(|c| format!("#{c:06x}")).collect(),
                })
                .collect(),
            ..Default::default()
        });
        hub.art().set_dir(files.root.with_file_name("art"));
        let served = hud::Files {
            milkdrop_data: files.root.join("data"),
            milkdrop_textures: files.root.join("textures"),
            presets: files.presets.clone(),
            native: stage::native::scan(&files.root),
            scenes: files.root.join(scene::DIR),
            hidden: hidden.into_iter().collect(),
            art: vec![],
        };
        let remote = crate::remote::Remote::default();
        crate::remote::spawn(
            hub.clone(),
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)),
            served,
            &remote,
        )?;
        match Mdns::new().and_then(|m| m.announce(&name, "projector", PORT, &url).map(|()| m)) {
            Ok(mdns) => std::mem::forget(mdns),
            Err(e) => hub.log("mdns", Level::Warn, format!("{e:#}")),
        }
        crate::wire::keep_tracks_in(files.root.join("link-tracks"));
        // on the decks' network this is DEADVIZ, not a rekordbox
        prodjlink::announce::set_model("DEADVIZ");
        let decks = match prodjlink::Link::spawn_with(crate::wire::config(&name, &hub)) {
            Ok(link) => {
                let link = Arc::new(link);
                let (follow, to) = (link.clone(), hub.clone());
                std::thread::Builder::new()
                    .name("decks".into())
                    .spawn(move || publish(&follow, &to))?;
                if cfg!(target_os = "ios") {
                    try_broadcasts(link.clone())?;
                }
                hub.log("link", Level::Info, "reading the decks with prodjlink");
                hub.update(|s| s.link = "prodjlink".into());
                Some(link)
            }
            Err(e) => {
                hub.log(
                    "link",
                    Level::Warn,
                    format!("can't join the decks' network: {e}"),
                );
                None
            }
        };
        Ok(Self {
            actions,
            decks,
            hub,
            remote,
            ip,
            checked: Some(Instant::now()),
        })
    }

    /// Re-find the wifi interface's address and, when it has moved (the phone
    /// joined another network), republish the tracker's URL: the QR is drawn
    /// from it, so it follows the phone.
    pub fn refresh_ip(&mut self) {
        if self.checked.is_some_and(|t| t.elapsed() < IP_REFRESH) {
            return;
        }
        self.checked = Some(Instant::now());
        let ip = crate::net::station().map_or_else(|| "localhost".into(), |ip| ip.to_string());
        if ip != self.ip {
            self.ip.clone_from(&ip);
            let url = format!("http://{ip}:{PORT}/tracker");
            self.hub.update(|s| s.url = url);
        }
    }
}

fn feed(snap: &prodjlink::Snapshot) -> Feed {
    let deck = |d: &prodjlink::Deck| hud::link::Deck {
        player: d.player,
        model: d.model.clone(),
        address: d.address.clone(),
        playing: d.playing,
        master: d.master,
        sync: d.sync,
        on_air: d.on_air,
        audible: d.audible,
        bpm: d.bpm,
        track_bpm: d.track_bpm,
        pitch: d.pitch,
        beat: d.beat,
        beat_in_bar: d.beat_in_bar,
        position: d.position,
        track_id: d.track_id,
        art: d.art.clone(),
        track: d.track.as_ref().map(|t| hud::link::Track {
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            genre: t.genre.clone(),
            key: t.key.clone(),
            bpm: t.bpm,
            duration: t.duration,
            cues: t
                .cues
                .iter()
                .map(|c| hud::link::Cue {
                    beat: c.beat,
                    color: c.color.clone(),
                    end: c.end,
                    hot: c.hot.clone(),
                    name: c.name.clone(),
                    time: c.time,
                    moment: None,
                })
                .collect(),
            waveform: String::new(),
        }),
        ..Default::default()
    };
    Feed {
        name: "prodjlink".into(),
        decks: snap.decks.iter().map(|d| (d.player, deck(d))).collect(),
        focus: snap.focus,
    }
}

/// The LINK page's text, refreshed each second: the link's report and its
/// last words.
static PAGE: std::sync::Mutex<(Vec<String>, Vec<String>)> =
    std::sync::Mutex::new((Vec::new(), Vec::new()));

/// The link's report and its last log lines, for the drawer.
pub fn page() -> (Vec<String>, Vec<String>) {
    PAGE.lock().unwrap().clone()
}

fn refresh_page(link: &prodjlink::Link, hub: &Hub) {
    let logs = hub.logs();
    let mut said: Vec<String> = logs
        .iter()
        .rev()
        .filter(|l| l.source == "link")
        .take(8)
        .map(|l| l.text.clone())
        .collect();
    said.reverse();
    let report = report(link);
    if std::env::var_os(CONSOLE).is_some() {
        say_to_console(&report, &said);
    }
    *PAGE.lock().unwrap() = (report, said);
}

/// Set in the app's environment (`devicectl device process launch --console
/// --environment-variables`), the LINK page down to its decks, its log and
/// the ART-NET switch's name go to stderr whenever they change: how a Mac
/// with the phone on a cable reads what the drawer says.
const CONSOLE: &str = "V1Z_CONSOLE";

fn say_to_console(report: &[String], log: &[String]) {
    static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut now: Vec<String> =
        report.iter().take_while(|l| *l != "DECKS").cloned().collect();
    now.push("LOG".into());
    now.extend(log.iter().map(|l| format!("  {l}")));
    now.push(crate::lights::artnet_label());
    let mut said = SAID.lock().unwrap();
    if *said != now {
        for line in &now {
            eprintln!("drawer: {line}");
        }
        *said = now;
    }
}

/// How often an iPhone that has not announced yet asks iOS what it does with
/// a broadcast.
const TRY_BROADCAST: Duration = Duration::from_secs(5);

/// What iOS did with the last broadcast sent to find out.
static TRIED: std::sync::Mutex<Option<(Ipv4Addr, prodjlink::Announce)>> = std::sync::Mutex::new(None);

/// Until the link announces, send a broadcast every [`TRY_BROADCAST`] and
/// keep what iOS did with it. On a thread of its own: iOS can hold a send,
/// and the decks' state must not wait on it.
fn try_broadcasts(link: Arc<prodjlink::Link>) -> std::io::Result<()> {
    std::thread::Builder::new().name("broadcast-check".into()).spawn(move || loop {
        if link.announce() == prodjlink::Announce::Unsent {
            let tried = crate::net::try_broadcast();
            *TRIED.lock().unwrap() = tried;
        }
        std::thread::sleep(TRY_BROADCAST);
    })?;
    Ok(())
}

/// The link's report. An iPhone adds what iOS did with its broadcasts: iOS
/// refuses them to an app signed without the multicast entitlement, and the
/// person setting the link up reads that here instead of a number no deck lists.
fn report(link: &prodjlink::Link) -> Vec<String> {
    let report = link.report();
    if !cfg!(target_os = "ios") {
        return report;
    }
    let tried = crate::net::broadcast_held().or_else(|| TRIED.lock().unwrap().clone());
    droid::net::ios_report(report, &link.announce(), tried.as_ref())
}

/// The player the show runs on, as the tracker's model last had it; 0 until
/// it says (the link's own choice then).
pub static SHOWN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Mirror the decks into the hub until the process ends.
fn publish(link: &prodjlink::Link, hub: &Hub) {
    let mut lead = hud::LeadTracker::default();
    let (mut art, mut wave): (String, (usize, String)) = (String::new(), (0, String::new()));
    let mut paged: Option<Instant> = None;
    loop {
        std::thread::sleep(POLL);
        if paged.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            paged = Some(Instant::now());
            refresh_page(link, hub);
        }
        let mut snap = link.snapshot();
        // The show runs on the tracker's deck (the pick there, else the
        // link's own choice). The DEVICE deck is no deck of the link's: with
        // it picked no deck leads, and its clock does (below).
        let shown = SHOWN.load(std::sync::atomic::Ordering::Relaxed);
        if u32::from(shown) == droid::mic::PLAYER || snap.decks.iter().any(|d| d.player == shown) {
            snap.focus = shown;
        }
        let feed = feed(&snap);
        let focused = snap.decks.iter().find(|d| d.player == snap.focus);

        let song = crate::spotify::song().filter(|_| !focused.is_some_and(|d| d.playing));
        let want = song.as_ref().map_or_else(|| focused.map(|d| d.art.clone()).unwrap_or_default(), |s| s.cover.as_ref().map(|_| s.art.clone()).unwrap_or_default());
        if want != art {
            hub.set_followed(None);
            let found = match &song {
                Some(song) => song.cover.clone().map(Ok),
                None => cover(link, hub, &want).map(|img| img.map(Arc::new)),
            };
            match found {
                Some(Ok(img)) => hub.set_followed(Some(img)),
                Some(Err(e)) => hub.log("link", Level::Warn, format!("cover {want}: {e:#}")),
                None if want.is_empty() => {}
                None => continue,
            }
            art = want;
        }

        let track = focused.and_then(|d| d.track.as_ref());
        let key = track.map_or(0, |t| Arc::as_ptr(t) as usize);
        if key != wave.0 {
            wave = (
                key,
                track
                    .map(|t| BASE64_STANDARD.encode(&t.waveform))
                    .unwrap_or_default(),
            );
        }

        let shown = if hub.followed().is_some() {
            art.as_str()
        } else {
            ""
        };
        hub.set_lead(lead.follow(&feed, None, std::time::Instant::now()));
        let (decks, focus) = (feed.decks(), feed.focus.into());
        let now = match &song {
            Some(song) => hud::protocol::NowPlaying {
                title: song.title.clone(),
                artist: song.artist.clone(),
                album: song.album.clone(),
                art: shown.into(),
                ..Default::default()
            },
            None => feed.now(shown),
        };
        let (waveform, mut playhead) = (feed.waveform(&wave.1), feed.playhead());
        // ! With no deck playing the cuts run on the wall clock: V1Z's page does that when it is given no beat.
        if !playhead.playing {
            // ! The DEVICE deck's clock has a grid of its own (CLOCK and MIC
            // both): its beat leads when no deck plays, listening or not.
            let live = crate::mic::live();
            playhead = hud::protocol::Playhead {
                beat: live.beat,
                playing: true,
                position: live.position_ms,
                tempo: 1.0,
            };
        }
        hub.update(|s| {
            s.decks = decks;
            s.focus = focus;
            s.now = now;
            s.waveform = waveform;
            s.playhead = playhead;
        });
    }
}

/// The focused deck's cover, decoded for the renderer: `None` while the bytes
/// are still on their way from the deck.
fn cover(
    link: &prodjlink::Link,
    hub: &Hub,
    key: &str,
) -> Option<anyhow::Result<render::art::Image>> {
    if key.is_empty() {
        return None;
    }
    let bytes = hub.art().get(key).or_else(|| {
        let bytes = link.art(key)?;
        let _ = hub.art().put(key, bytes.clone());
        Some(bytes)
    })?;
    Some(render::art::decode(&bytes, &Path::new("now").join(key)))
}
