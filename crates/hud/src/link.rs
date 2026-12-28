use crate::autopilot::Cues;
use crate::hub::Hub;
use crate::lead::{Bands, Tracker};
use crate::listener::Listener;
use crate::mdns::{LINK_SERVICE, Mdns};
use crate::moments::Moment;
use crate::protocol::{self, CuePoint, Level, NowPlaying, Playhead, Waveform};
use anyhow::{Context, bail};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::JoinSet;

const SEARCH: Duration = Duration::from_secs(5);
const SILENCE: Duration = Duration::from_secs(15);
const MAX_ART: usize = 16 << 20;
const MAX_WAVEFORM: usize = 64 << 10;
const BACKOFF: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(30));

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Cue {
    pub beat: u32,
    pub color: String,
    pub end: u32,
    pub hot: String,
    pub name: String,
    pub time: u32,
    #[serde(skip)]
    pub moment: Option<Moment>,
}

impl Cue {
    pub fn counts_bars(&self) -> bool {
        let name = self.name.trim().to_ascii_lowercase();
        name.strip_prefix("bar ").is_some_and(|n| n.trim().parse::<u32>().is_ok())
    }

    pub fn label(&self) -> String {
        [&self.name, &self.hot].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_else(|| format!("at beat {}", self.beat))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub key: String,
    pub bpm: f64,
    pub duration: u32,
    pub cues: Vec<Cue>,
    pub waveform: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Deck {
    pub player: u8,
    pub model: String,
    pub address: String,
    pub playing: bool,
    pub master: bool,
    pub sync: bool,
    pub on_air: bool,
    pub on_air_source: String,
    pub audible: f64,
    pub bpm: f64,
    pub track_bpm: f64,
    pub pitch: f64,
    pub beat: u32,
    pub beat_in_bar: u8,
    pub position: u32,
    pub track_id: u32,
    pub origin: String,
    pub art: String,
    pub track: Option<Track>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub decks: Vec<Deck>,
    pub focus: u8,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    pub deck: Option<Deck>,
    pub focus: u8,
    pub player: u8,
}

#[derive(Default)]
pub struct Sse {
    buf: Vec<u8>,
    event: String,
    data: String,
}

impl Sse {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<(String, String)> {
        self.buf.extend_from_slice(chunk);
        let mut out = vec![];
        while let Some(n) = self.buf.iter().position(|&b| b == b'\n') {
            let raw: Vec<u8> = self.buf.drain(..=n).collect();
            let line = String::from_utf8_lossy(&raw);
            let line = line.trim_end_matches(['\n', '\r']);
            if line.is_empty() {
                let event = std::mem::take(&mut self.event);
                if !self.data.is_empty() {
                    out.push((if event.is_empty() { "message".into() } else { event }, std::mem::take(&mut self.data)));
                }
            } else if let Some(v) = line.strip_prefix("event:") {
                self.event = v.trim().into();
            } else if let Some(v) = line.strip_prefix("data:") {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(v.strip_prefix(' ').unwrap_or(v));
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed {
    pub name: String,
    pub decks: BTreeMap<u8, Deck>,
    pub focus: u8,
}

impl Feed {
    pub fn apply(&mut self, event: &str, data: &str) -> anyhow::Result<()> {
        match event {
            "snapshot" => {
                let snap: Snapshot = serde_json::from_str(data).context("snapshot")?;
                self.name = snap.name;
                self.focus = snap.focus;
                self.decks = snap.decks.into_iter().map(|d| (d.player, d)).collect();
            }
            "deck" | "focus" | "gone" => {
                let e: Event = serde_json::from_str(data).with_context(|| event.to_string())?;
                self.focus = e.focus;
                match (event, e.deck) {
                    ("deck", Some(d)) => {
                        self.decks.insert(d.player, d);
                    }
                    ("gone", _) => {
                        self.decks.remove(&e.player);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn focused(&self) -> Option<&Deck> {
        self.decks.get(&self.focus)
    }

    pub fn lead(&self) -> Option<&Deck> {
        self.decks.values().find(|d| d.master && d.playing).or_else(|| self.focused())
    }

    pub fn decks(&self) -> Vec<protocol::Deck> {
        self.decks
            .values()
            .map(|d| {
                let t = d.track.clone().unwrap_or_default();
                protocol::Deck {
                    player: d.player.into(),
                    model: d.model.clone(),
                    playing: d.playing,
                    master: d.master,
                    sync: d.sync,
                    on_air: d.on_air,
                    audible: d.audible as f32,
                    bpm: d.bpm as f32,
                    pitch: d.pitch as f32,
                    beat_in_bar: d.beat_in_bar.into(),
                    title: t.title,
                    artist: t.artist,
                    album: t.album,
                    key: t.key,
                    art: d.art.clone(),
                }
            })
            .collect()
    }

    pub fn now(&self, art: &str) -> NowPlaying {
        let Some(d) = self.focused() else { return NowPlaying::default() };
        let t = d.track.clone().unwrap_or_default();
        let bpm = if d.bpm > 0.0 { d.bpm } else if d.track_bpm > 0.0 { d.track_bpm } else { t.bpm };
        NowPlaying {
            player: d.player.into(),
            title: t.title,
            artist: t.artist,
            album: t.album,
            key: t.key,
            bpm: bpm as f32,
            art: if d.art == art { art.into() } else { String::new() },
        }
    }

    pub fn waveform(&self, columns: &str) -> Waveform {
        let Some(t) = self.focused().and_then(|d| d.track.as_ref()) else { return Waveform::default() };
        let cue = |c: &Cue| CuePoint { beat: c.beat, color: c.color.clone(), end: c.end, hot: c.hot.clone(), name: c.name.clone(), time: c.time };
        Waveform { columns: columns.into(), cues: t.cues.iter().map(cue).collect(), duration: t.duration }
    }

    pub fn playhead(&self) -> Playhead {
        let Some(d) = self.focused() else { return Playhead::default() };
        let tempo = if d.bpm > 0.0 && d.track_bpm > 0.0 { d.bpm / d.track_bpm } else { 1.0 };
        Playhead { beat: d.beat, playing: d.playing, position: d.position, tempo: tempo as f32 }
    }
}

pub enum Target {
    Fixed(String),
    Discover { mdns: Option<Mdns>, listener: Option<Listener> },
}

struct Source {
    addr: String,
    name: String,
    own: bool,
}

async fn discover(hub: &Arc<Hub>, mdns: Option<&Mdns>, listener: Option<&mut Listener>, quiet: bool) -> anyhow::Result<Source> {
    let Some(listener) = listener else {
        let mdns = mdns.context("no mDNS to find a L1NK watcher with")?;
        if !quiet {
            hub.log("link", Level::Info, "looking for a L1NK watcher on mDNS");
        }
        let p = mdns.find(LINK_SERVICE).await?;
        return Ok(Source { addr: p.addr.to_string(), name: p.name, own: false });
    };
    if let (None, Some(mdns)) = (listener.addr(), mdns) {
        if let Ok(Ok(p)) = tokio::time::timeout(SEARCH, mdns.find(LINK_SERVICE)).await {
            return Ok(Source { addr: p.addr.to_string(), name: p.name, own: false });
        }
        mdns.stop(LINK_SERVICE);
    }
    Ok(Source { addr: listener.start(hub).await?.to_string(), name: String::new(), own: true })
}

pub fn spawn(hub: Arc<Hub>, target: Target) -> anyhow::Result<std::thread::JoinHandle<()>> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    Ok(std::thread::Builder::new().name("link".into()).spawn(move || rt.block_on(run(hub, target)))?)
}

pub async fn run(hub: Arc<Hub>, mut target: Target) {
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(5)).build().expect("http client");
    let mut backoff = BACKOFF.0;
    let mut quiet = false;
    let mut lost = false;
    let mut warned = String::new();
    loop {
        let found = match &mut target {
            Target::Fixed(addr) => Ok(Source { addr: addr.clone(), name: String::new(), own: false }),
            Target::Discover { mdns, listener } => {
                let search = mdns.as_ref().filter(|_| !lost || listener.is_none());
                discover(&hub, search, listener.as_mut(), quiet).await
            }
        };
        let Source { addr, name, own } = match found {
            Ok(source) => source,
            Err(e) => {
                let why = format!("{e:#}");
                if warned != why {
                    hub.log("link", Level::Warn, why.as_str());
                    warned = why;
                }
                if !std::mem::take(&mut lost) {
                    tokio::time::sleep(BACKOFF.1).await;
                }
                continue;
            }
        };
        lost = !own;
        let began = Instant::now();
        let loader = Loader { hub: hub.clone(), client: client.clone(), base: base_url(&addr) };
        let mut session = Session { loader, loads: JoinSet::new(), name, connected: false, art: String::new(), tracker: Tracker::default(), waves: BTreeMap::new() };
        let err = session.follow().await.err();
        let connected = session.connected;
        hub.update(|s| {
            s.link.clear();
            s.decks.clear();
            s.focus = 0;
            s.now = NowPlaying::default();
            s.waveform = Waveform::default();
            s.playhead = Playhead::default();
        });
        hub.set_followed(None);
        hub.set_lead(None);
        if connected && began.elapsed() > BACKOFF.1 {
            backoff = BACKOFF.0;
            quiet = false;
        }
        let why = err.map(|e| format!("{e:#}")).unwrap_or_else(|| "stream ended".into());
        if !quiet {
            let verb = if connected { "lost" } else { "can't reach" };
            hub.log("link", Level::Warn, format!("{verb} L1NK at {addr}: {why}; retrying"));
            quiet = true;
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(BACKOFF.1);
    }
}

fn base_url(addr: &str) -> String {
    if addr.contains("://") { addr.trim_end_matches('/').into() } else { format!("http://{addr}") }
}

enum Loaded {
    Cover(String, anyhow::Result<Arc<render::art::Image>>),
    Wave(String, anyhow::Result<Wave>),
}

#[derive(Clone)]
struct Loader {
    hub: Arc<Hub>,
    client: reqwest::Client,
    base: String,
}

#[derive(Default)]
struct Wave {
    bands: Option<Arc<Bands>>,
    columns: String,
}

fn wave_of(deck: Option<&Deck>) -> &str {
    deck.and_then(|d| d.track.as_ref()).map_or("", |t| &t.waveform)
}

struct Session {
    loader: Loader,
    loads: JoinSet<Loaded>,
    name: String,
    connected: bool,
    art: String,
    tracker: Tracker,
    waves: BTreeMap<String, Wave>,
}

impl Session {
    async fn follow(&mut self) -> anyhow::Result<()> {
        let mut resp = self.loader.client.get(format!("{}/api/events", self.loader.base)).header("accept", "text/event-stream").send().await?.error_for_status()?;
        let mut sse = Sse::default();
        let mut feed = Feed::default();
        let mut cues = Cues::default();
        let mut heard = tokio::time::Instant::now();
        loop {
            let chunk = tokio::select! {
                Some(Ok(loaded)) = self.loads.join_next() => {
                    self.keep(loaded);
                    self.show(&feed);
                    continue;
                }
                chunk = tokio::time::timeout_at(heard + SILENCE, resp.chunk()) => chunk.map_err(|_| anyhow::anyhow!("went silent"))??,
            };
            let Some(chunk) = chunk else { return Ok(()) };
            heard = tokio::time::Instant::now();
            let mut changed = false;
            for (event, data) in sse.push(&chunk) {
                match feed.apply(&event, &data) {
                    Ok(()) => {
                        changed = true;
                        if let Some(cue) = cues.observe(&feed, self.bands(&feed).as_deref(), Instant::now()) {
                            self.loader.hub.cue(cue);
                        }
                    }
                    Err(e) => self.loader.hub.log("link", Level::Warn, format!("bad {e:#}")),
                }
            }
            if !self.connected && changed {
                self.connected = true;
                let name = if feed.name.is_empty() { &self.name } else { &feed.name };
                let label = if name.is_empty() { self.loader.base.trim_start_matches("http://").to_string() } else { format!("{name} · {}", self.loader.base.trim_start_matches("http://")) };
                self.loader.hub.log("link", Level::Info, format!("following L1NK {label}"));
                self.loader.hub.update(|s| s.link = label);
            }
            if changed {
                self.sync(&feed);
            }
        }
    }

    fn sync(&mut self, feed: &Feed) {
        let want = feed.focused().map(|d| d.art.clone()).unwrap_or_default();
        if want != self.art {
            self.art = want.clone();
            self.loader.hub.set_followed(None);
            if !want.is_empty() {
                let loader = self.loader.clone();
                self.loads.spawn(async move {
                    let cover = loader.cover(&want).await;
                    Loaded::Cover(want, cover)
                });
            }
        }
        let wanted = [wave_of(feed.focused()), wave_of(feed.lead())];
        self.waves.retain(|hash, _| wanted.contains(&hash.as_str()));
        for want in wanted.into_iter().filter(|w| !w.is_empty()) {
            if !self.waves.contains_key(want) {
                self.waves.insert(want.into(), Wave::default());
                let (loader, want) = (self.loader.clone(), want.to_string());
                self.loads.spawn(async move {
                    let wave = loader.wave(&want).await;
                    Loaded::Wave(want, wave)
                });
            }
        }
        self.show(feed);
    }

    fn keep(&mut self, loaded: Loaded) {
        let hub = &self.loader.hub;
        match loaded {
            Loaded::Cover(hash, Ok(img)) if hash == self.art => hub.set_followed(Some(img)),
            Loaded::Wave(hash, Ok(wave)) => {
                if let Some(slot) = self.waves.get_mut(&hash) {
                    *slot = wave;
                }
            }
            Loaded::Cover(hash, Err(e)) => hub.log("link", Level::Warn, format!("cover {hash}: {e:#}")),
            Loaded::Wave(hash, Err(e)) => hub.log("link", Level::Warn, format!("waveform {hash}: {e:#}")),
            _ => {}
        }
    }

    fn bands(&self, feed: &Feed) -> Option<Arc<Bands>> {
        self.waves.get(wave_of(feed.lead())).and_then(|w| w.bands.clone())
    }

    fn show(&mut self, feed: &Feed) {
        let hub = &self.loader.hub;
        let bands = self.bands(feed);
        hub.set_lead(self.tracker.follow(feed, bands, Instant::now()));
        let art = if hub.followed().is_some() { self.art.as_str() } else { "" };
        let (decks, focus, now) = (feed.decks(), feed.focus.into(), feed.now(art));
        let (waveform, playhead) = (feed.waveform(self.waves.get(wave_of(feed.focused())).map_or("", |w| &w.columns)), feed.playhead());
        hub.update(|s| {
            s.decks = decks;
            s.focus = focus;
            s.now = now;
            s.waveform = waveform;
            s.playhead = playhead;
        });
    }
}

impl Loader {
    async fn get(&self, path: &str, limit: usize) -> anyhow::Result<Vec<u8>> {
        let resp = self.client.get(format!("{}/{path}", self.base)).timeout(Duration::from_secs(10)).send().await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        if bytes.len() > limit {
            bail!("{} bytes is too big", bytes.len());
        }
        Ok(bytes.to_vec())
    }

    async fn wave(&self, hash: &str) -> anyhow::Result<Wave> {
        let columns = self.get(&format!("waveform/{hash}"), MAX_WAVEFORM).await?;
        Ok(Wave { bands: Bands::new(&columns).map(Arc::new), columns: BASE64_STANDARD.encode(columns) })
    }

    async fn cover(&self, hash: &str) -> anyhow::Result<Arc<render::art::Image>> {
        let bytes = match self.hub.art().get(hash) {
            Some(b) => b,
            None => {
                let bytes: Arc<[u8]> = self.get(&format!("art/{hash}"), MAX_ART).await?.into();
                self.hub.art().put(hash, bytes.clone())?;
                bytes
            }
        };
        let path = Path::new("now").join(hash);
        let img = tokio::task::spawn_blocking(move || render::art::decode(&bytes, &path)).await??;
        self.hub.log("link", Level::Info, format!("cover {hash} {}x{}", img.width, img.height));
        Ok(Arc::new(img))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENTS: &str = include_str!("../tests/fixtures/events.sse");

    #[test]
    fn sse_splits_events_across_chunks() {
        let mut sse = Sse::default();
        let mut events = vec![];
        for chunk in EVENTS.as_bytes().chunks(7) {
            events.extend(sse.push(chunk));
        }
        let kinds: Vec<_> = events.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, ["snapshot", "deck", "deck", "focus", "gone"]);
        assert!(events[0].1.starts_with(r#"{"decks":"#));
    }

    #[test]
    fn sse_handles_crlf_comments_and_multiline_data() {
        let mut sse = Sse::default();
        let out = sse.push(b": hi\r\nevent: focus\r\ndata: {\"focus\":\r\ndata: 3}\r\n\r\ndata: x\n\n");
        assert_eq!(out, [("focus".to_string(), "{\"focus\":\n3}".to_string()), ("message".to_string(), "x".to_string())]);
    }

    #[test]
    fn snapshot_fixture_decodes_l1nk_json() {
        let snap: Snapshot = serde_json::from_str(include_str!("../tests/fixtures/snapshot.json")).unwrap();
        assert_eq!((snap.name.as_str(), snap.focus, snap.decks.len()), ("duo", 1, 2));
        let d = &snap.decks[0];
        assert!(d.playing && d.master && d.on_air && d.sync);
        assert_eq!(d.on_air_source, "mixer");
        assert_eq!(d.track.as_ref().unwrap().title, "Silhouettes (I, II & III)");
        assert_eq!(d.art, "9f86d081884c7d659a2feaa0c55ad015");
    }

    #[test]
    fn feed_applies_snapshot_deck_focus_and_gone() {
        let mut sse = Sse::default();
        let mut feed = Feed::default();
        let mut steps = vec![];
        for (event, data) in sse.push(EVENTS.as_bytes()) {
            feed.apply(&event, &data).unwrap();
            steps.push(feed.clone());
        }
        let now = steps[0].now("9f86d081884c7d659a2feaa0c55ad015");
        assert_eq!((now.player, now.title.as_str(), now.artist.as_str(), now.key.as_str()), (1, "Silhouettes (I, II & III)", "Floating Points", "8A"));
        assert!((now.bpm - 126.04).abs() < 1e-3);
        assert_eq!(now.art, "9f86d081884c7d659a2feaa0c55ad015");
        assert_eq!(steps[0].now("").art, "");

        assert!(steps[1].decks[&2].playing && steps[1].decks[&2].on_air);
        assert!(!steps[2].decks[&1].playing);
        assert_eq!(steps[3].focus, 2);
        assert_eq!(steps[3].now("").title, "Baby");
        assert_eq!(steps[4].decks.keys().copied().collect::<Vec<_>>(), [2]);

        let decks = steps[4].decks();
        assert_eq!(decks.len(), 1);
        assert_eq!((decks[0].player, decks[0].artist.as_str(), decks[0].on_air), (2, "Four Tet", true));
        assert!(feed.apply("deck", "{nope").is_err());
        feed.apply("future", "{}").unwrap();
    }
}
