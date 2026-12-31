//! Finding out what a track is: a port of L1NK's `feed/resolve.go` as it runs
//! for a player's own media. The title, artist, key, tempo and length, the
//! beat grid, the cue list and the waveform overview come from the player's
//! dbserver; the cover art from the audio file's own tags, read off the
//! player's media over NFS, else the thumbnail the dbserver has.

use crate::analysis::{
    self, on_grid, parse_reply_cues, parse_reply_grid, waveform, Analysis, DETAIL_RATE,
};
use crate::dbserver::{four_cc, msg, rmst, Client, Field, Message};
use crate::link::{Tcp, Udp};
use crate::store::{Key, Resolved, Track};
use crate::tags::{self, Blocks, Source};
use crate::{nfs, sha256};
use std::collections::BTreeMap;
use std::io;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ANALYSIS_TIMEOUT: Duration = Duration::from_secs(2);
const ART_LIMIT: usize = 256;
const DETAIL_TIMEOUT: Duration = Duration::from_secs(10);
const ITEM_ALBUM: u32 = 0x02;
const ITEM_ARTIST: u32 = 0x07;
const ITEM_DURATION: u32 = 0x0b;
const ITEM_GENRE: u32 = 0x06;
const ITEM_KEY: u32 = 0x0f;
const ITEM_PATH: u32 = 0x00;
const ITEM_TEMPO: u32 = 0x0d;
const ITEM_TITLE: u32 = 0x04;
const MENU_ANALYSIS: u8 = 8;
const MENU_ARTWORK: u8 = 8;
const MENU_DATA: u8 = 2;
const REKORDBOX_PORTMAP: u16 = 50111;
const REPLY_LENGTH: usize = 4;
pub(crate) const SLOT_REKORDBOX: u8 = 4;
const SLOT_SD: u8 = 2;
const SLOT_USB: u8 = 3;
const TIMEOUT: Duration = Duration::from_secs(5);
const TRACK_TYPE_AUDIO: u8 = 1;

pub(crate) type Trace = Arc<dyn Fn(&str) + Send + Sync>;

/// Cover art by content key, the least recently used forgotten first.
#[derive(Default)]
pub(crate) struct Art {
    images: BTreeMap<String, Arc<[u8]>>,
    order: Vec<String>,
}

impl Art {
    pub(crate) fn put(&mut self, data: Vec<u8>) -> String {
        let key = sha256::key(&data);
        if self.images.contains_key(&key) {
            self.touch(&key);
            return key;
        }
        self.images.insert(key.clone(), data.into());
        self.order.push(key.clone());
        while self.order.len() > ART_LIMIT {
            let old = self.order.remove(0);
            self.images.remove(&old);
        }
        key
    }

    pub(crate) fn get(&mut self, key: &str) -> Option<Arc<[u8]>> {
        let img = self.images.get(key).cloned();
        if img.is_some() {
            self.touch(key);
        }
        img
    }

    fn touch(&mut self, key: &str) {
        if let Some(i) = self.order.iter().position(|k| k == key) {
            let k = self.order.remove(i);
            self.order.push(k);
        }
    }
}

/// What the metadata menu says of a track.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Metadata {
    pub(crate) artwork: u32,
    pub(crate) track: Track,
}

/// Read the rows of a dbserver metadata menu.
pub(crate) fn metadata(items: &[Message]) -> Metadata {
    let mut m = Metadata::default();
    let t = &mut m.track;
    for it in items.iter().filter(|it| it.args.len() >= 9) {
        let label = it.args[3].string.clone();
        match it.arg(6) {
            ITEM_TITLE => {
                t.title = label;
                m.artwork = it.arg(8);
            }
            ITEM_ARTIST => t.artist = label,
            ITEM_ALBUM => t.album = label,
            ITEM_GENRE => t.genre = label,
            ITEM_KEY => t.key = label,
            ITEM_DURATION => t.duration = it.arg(1),
            ITEM_TEMPO => t.bpm = it.arg(1) as f64 / 100.0,
            _ => {}
        }
    }
    m
}

/// The audio file's path in the rows of a track-info menu.
pub(crate) fn file_path(items: &[Message]) -> String {
    let mut file = String::new();
    for it in items.iter().filter(|it| it.args.len() > 6) {
        if it.arg(6) == ITEM_PATH && it.args[3].string.starts_with('/') {
            file = it.args[3].string.clone();
        }
    }
    file
}

fn reply_blob(msgs: io::Result<Vec<Message>>) -> io::Result<Vec<u8>> {
    Ok(msgs?
        .into_iter()
        .find(|m| m.args.len() > 3)
        .map(|mut m| std::mem::take(&mut m.args[3].blob))
        .unwrap_or_default())
}

/// Ask for the grid, the cues and the overview. Players from before the
/// CDJ-2000NXS2 don't know the requests for named cues and color waveforms,
/// so this gives up early and returns what it has by then.
fn db_analysis(c: &mut Client, device: u8, k: Key) -> (Analysis, io::Result<()>) {
    c.set_deadline(Some(Instant::now() + ANALYSIS_TIMEOUT));
    let mut a = Analysis::default();
    let rmst = Field::number(rmst(device, MENU_ANALYSIS, k.slot, TRACK_TYPE_AUDIO));
    let track = Field::number(k.track);
    let mut run = || -> io::Result<()> {
        let b = reply_blob(c.request(msg::BEAT_GRID, vec![rmst.clone(), track.clone()]))?;
        a.grid = parse_reply_grid(&b);
        let b = reply_blob(c.request(
            msg::CUES_NXS2,
            vec![rmst.clone(), track.clone(), Field::number(0)],
        ))?;
        a.cues = on_grid(parse_reply_cues(&b), &a.grid);
        for (tag, file) in [("PWV4", "EXT"), ("PWAV", "DAT")] {
            let b = reply_blob(c.request(
                msg::ANLZ_TAG,
                vec![rmst.clone(), track.clone(), four_cc(tag), four_cc(file)],
            ))?;
            if b.len() > REPLY_LENGTH {
                if let Some(w) = waveform(&b[REPLY_LENGTH..]) {
                    a.waveform = w;
                    break;
                }
            }
        }
        Ok(())
    };
    let done = run();
    // The three-band overview a CDJ-3000 draws, in place of the color one. A
    // player or a track without it leaves what the color one gave.
    if done.is_ok() {
        let args = vec![rmst, track, four_cc("PWV6"), four_cc("2EX")];
        if let Ok(b) = reply_blob(c.request(msg::ANLZ_TAG, args)) {
            if let Some(w) = b.get(REPLY_LENGTH..).and_then(analysis::bands) {
                a.waveform = w;
            }
        }
    }
    (a, done)
}

struct NfsFile<'a> {
    client: &'a mut nfs::Client,
    entry: nfs::Entry,
}

impl Source for NfsFile<'_> {
    fn size(&self) -> u64 {
        self.entry.size()
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.client.read_at(&self.entry, offset, buf)
    }
}

type Mounts = BTreeMap<(Ipv4Addr, u8), Arc<Mutex<nfs::Client>>>;

pub(crate) struct Resolver {
    pub(crate) art: Mutex<Art>,
    mounts: Mutex<Mounts>,
    /// The host's way to make the dbserver's connections, when it has one.
    tcp: Option<Tcp>,
    trace: Trace,
    /// Told of each mount's socket.
    udp: Option<Udp>,
    /// Set when the link stops: a lookup in flight abandons itself.
    stop: Arc<AtomicBool>,
}

impl Resolver {
    pub(crate) fn new(
        trace: Trace,
        udp: Option<Udp>,
        tcp: Option<Tcp>,
        stop: Arc<AtomicBool>,
    ) -> Resolver {
        Resolver {
            art: Mutex::new(Art::default()),
            mounts: Mutex::new(BTreeMap::new()),
            tcp,
            trace,
            udp,
            stop,
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub(crate) fn resolve(&self, k: Key, addr: Ipv4Addr) -> io::Result<Resolved> {
        if self.stopped() {
            return Err(io::Error::other("stopped"));
        }
        // CDJ-3000s answer a device that asks as the player itself.
        let device = k.source;
        let mut c = Client::dial_with_stop(addr, device, TIMEOUT, self.tcp.as_ref(), Some(self.stop.clone()))?;
        let menu = rmst(device, MENU_DATA, k.slot, TRACK_TYPE_AUDIO);
        let items = c.menu(msg::METADATA, &[menu, k.track])?;
        let Metadata { artwork, mut track } = metadata(&items);
        if track.title.is_empty() {
            return Err(io::Error::other(format!("no metadata for {k}")));
        }
        let file = c
            .menu(msg::TRACK_INFO, &[menu, k.track])
            .map(|info| file_path(&info))
            .unwrap_or_default();
        let mut blob = Vec::new();
        if artwork != 0 {
            let art_menu = rmst(device, MENU_ARTWORK, k.slot, TRACK_TYPE_AUDIO);
            let args = vec![Field::number(art_menu), Field::number(artwork)];
            if let Ok(msgs) = c.request(msg::ARTWORK, args) {
                for mut m in msgs {
                    if m.kind == msg::ARTWORK_REPLY
                        && m.args.len() > 3
                        && !m.args[3].blob.is_empty()
                    {
                        blob = std::mem::take(&mut m.args[3].blob);
                    }
                }
            }
        }
        let (a, done) = db_analysis(&mut c, device, k);
        drop(c);
        let partial = done.is_err();
        if let Err(e) = done {
            (self.trace)(&format!("analysis of {k}: {e}"));
        }
        track.grid = a.grid.iter().map(|b| b.at).collect();
        track.cues = a.cues;
        track.waveform = a.waveform;
        let (art, from) = self.artwork(k, addr, &file, blob);
        (self.trace)(&format!(
            "resolved {k} via dbserver: {} - {} art {from}, {} cues",
            track.artist,
            track.title,
            track.cues.len()
        ));
        Ok(Resolved {
            art,
            partial,
            track,
        })
    }

    /// The track's detail waveform, asked for on its own once the rest is
    /// shown: it is a hundred times the size of the overview.
    pub(crate) fn detail(&self, k: Key, addr: Ipv4Addr) -> io::Result<(Vec<u8>, u32)> {
        if self.stopped() {
            return Err(io::Error::other("stopped"));
        }
        // Three bands first (what a CDJ-3000 draws), else the color detail:
        // each on a connection of its own, so one a player won't answer
        // costs the other nothing.
        type Parse = fn(&[u8]) -> Option<Vec<u8>>;
        let asks: [(&str, &str, Parse); 2] = [
            ("PWV7", "2EX", analysis::bands),
            ("PWV5", "EXT", analysis::detail),
        ];
        let mut last = None;
        for (tag, file, parse) in asks {
            let found = self.detail_tag(k, addr, tag, file).map(|b| b.get(REPLY_LENGTH..).and_then(parse));
            match found {
                Ok(Some(d)) => return Ok((d, DETAIL_RATE)),
                Ok(None) => {}
                Err(e) => last = Some(e),
            }
            if self.stopped() {
                break;
            }
        }
        Err(last.unwrap_or_else(|| io::Error::other(format!("no detail waveform for {k}"))))
    }

    fn detail_tag(&self, k: Key, addr: Ipv4Addr, tag: &str, file: &str) -> io::Result<Vec<u8>> {
        let device = k.source;
        let mut c = Client::dial_with_stop(addr, device, TIMEOUT, self.tcp.as_ref(), Some(self.stop.clone()))?;
        c.set_deadline(Some(Instant::now() + DETAIL_TIMEOUT));
        let args = vec![
            Field::number(rmst(device, MENU_ANALYSIS, k.slot, TRACK_TYPE_AUDIO)),
            Field::number(k.track),
            four_cc(tag),
            four_cc(file),
        ];
        reply_blob(c.request(msg::ANLZ_TAG, args))
    }

    fn artwork(&self, k: Key, addr: Ipv4Addr, file: &str, blob: Vec<u8>) -> (String, &'static str) {
        if !file.is_empty() {
            match self.tag_artwork(addr, k.slot, file) {
                Ok(Some(b)) => return (self.keep(b), "tag"),
                Ok(None) => {}
                Err(e) => (self.trace)(&format!("tag artwork for {k}: {e}")),
            }
        }
        if tags::image_size(&blob).is_some() {
            return (self.keep(blob), "dbserver");
        }
        (String::new(), "none")
    }

    /// Hold a cover's bytes; its key.
    pub(crate) fn keep_art(&self, b: Vec<u8>) -> String {
        self.keep(b)
    }

    fn keep(&self, b: Vec<u8>) -> String {
        self.art.lock().unwrap_or_else(|e| e.into_inner()).put(b)
    }

    fn mounted(&self, addr: Ipv4Addr, slot: u8) -> io::Result<Arc<Mutex<nfs::Client>>> {
        let (port, dir) = match slot {
            SLOT_SD => (nfs::PLAYER_PORTMAP, "/B/"),
            SLOT_USB => (nfs::PLAYER_PORTMAP, "/C/"),
            SLOT_REKORDBOX => (REKORDBOX_PORTMAP, "/"),
            _ => return Err(io::Error::other(format!("slot {slot} has no NFS export"))),
        };
        let mut mounts = self.mounts.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = mounts.get(&(addr, slot)) {
            return Ok(m.clone());
        }
        let m = Arc::new(Mutex::new(nfs::Client::mount_with_stop(
            addr,
            port,
            dir,
            self.udp.as_ref(),
            self.stop.clone(),
        )?));
        mounts.insert((addr, slot), m.clone());
        Ok(m)
    }

    /// Read the art in the audio file's tags. A mount that fails is dropped
    /// and made again once: media that was swapped has new file handles.
    fn tag_artwork(&self, addr: Ipv4Addr, slot: u8, file: &str) -> io::Result<Option<Vec<u8>>> {
        let mut last = None;
        for _ in 0..2 {
            let mount = self.mounted(addr, slot)?;
            let mut client = mount.lock().unwrap_or_else(|e| e.into_inner());
            let got = client.lookup(file).and_then(|entry| {
                let mut src = Blocks::new(NfsFile {
                    client: &mut client,
                    entry,
                });
                tags::artwork(&mut src)
            });
            match got {
                Ok(art) => return Ok(art),
                Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(e),
                Err(e) => last = Some(e),
            }
            drop(client);
            self.mounts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(addr, slot));
        }
        Err(last.unwrap_or_else(|| io::Error::other("nfs")))
    }
}

/// One track looked up outside a [`crate::Link`].
#[derive(Debug, Clone, PartialEq)]
pub struct Lookup {
    /// The cover art, and the key L1NK would keep it under.
    pub art: Option<(String, Arc<[u8]>)>,
    /// The player gave no whole analysis.
    pub partial: bool,
    pub track: Track,
}

/// Ask the player at `address` what track `track` is on `slot` (2 SD, 3 USB)
/// of player `source`'s media: the same questions a [`crate::Link`] asks when
/// a deck loads it. Read-only, and needs no place on the link.
pub fn lookup(address: Ipv4Addr, source: u8, slot: u8, track: u32) -> io::Result<Lookup> {
    let r = Resolver::new(Arc::new(|_| {}), None, None, Arc::new(AtomicBool::new(false)));
    let key = Key {
        slot,
        source,
        track,
    };
    let mut found = r.resolve(key, address)?;
    if let Ok((detail, rate)) = r.detail(key, address) {
        found.track.detail = detail;
        found.track.detail_rate = rate;
    }
    let art = r
        .art
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&found.art)
        .map(|b| (found.art.clone(), b));
    Ok(Lookup {
        art,
        partial: found.partial,
        track: found.track,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbserver::kind;

    fn item(kind_: u32, number: u32, label: &str, artwork: u32) -> Message {
        let mut args = vec![Field::number(0); 12];
        args[1] = Field::number(number);
        args[3] = Field {
            kind: kind::STRING,
            string: label.into(),
            ..Field::default()
        };
        args[6] = Field::number(kind_);
        args[8] = Field::number(artwork);
        Message {
            args,
            txid: 3,
            kind: msg::ITEM,
        }
    }

    #[test]
    fn metadata_menu_rows_become_a_track() {
        let items = [
            item(ITEM_TITLE, 665, "Go (Anfisa Letyago Remix)", 4411),
            item(ITEM_ARTIST, 12, "Moby", 0),
            item(ITEM_ALBUM, 9, "Go (Anfisa Letyago Remix)", 0),
            item(ITEM_DURATION, 371, "", 0),
            item(ITEM_TEMPO, 12700, "", 0),
            item(ITEM_KEY, 5, "9A", 0),
            item(ITEM_GENRE, 2, "Techno", 0),
            item(0x13, 4, "ignored", 0),
            Message::default(),
        ];
        let m = metadata(&items);
        assert_eq!(m.artwork, 4411);
        assert_eq!(
            m.track,
            Track {
                title: "Go (Anfisa Letyago Remix)".into(),
                artist: "Moby".into(),
                album: "Go (Anfisa Letyago Remix)".into(),
                genre: "Techno".into(),
                key: "9A".into(),
                bpm: 127.0,
                duration: 371,
                ..Track::default()
            }
        );
        let info = [
            item(ITEM_PATH, 0, "not a path", 0),
            item(ITEM_PATH, 0, "/Contents/Moby/Go.flac", 0),
            item(ITEM_TITLE, 0, "/title", 0),
        ];
        assert_eq!(file_path(&info), "/Contents/Moby/Go.flac");
    }

    #[test]
    fn art_is_kept_by_content_and_the_oldest_forgotten() {
        let mut art = Art::default();
        let first = art.put(vec![0]);
        assert_eq!(first, sha256::key(&[0]));
        assert_eq!(art.put(vec![0]), first);
        for i in 1..ART_LIMIT as u32 {
            art.put(i.to_be_bytes().to_vec());
        }
        assert!(art.get(&first).is_some()); // and is now the newest
        art.put(b"one more".to_vec());
        assert!(art.get(&first).is_some());
        assert!(art.get(&sha256::key(&1u32.to_be_bytes())).is_none());
        assert_eq!(art.order.len(), ART_LIMIT);
    }
}
