//! The library a device serves to a deck: L1NK's `library` and `catalog`
//! packages over a `.cdb` source. Given a [`cdb::Catalog`] it builds the
//! model a CDJ browses — tracks, playlists, menus, metadata — and frames the
//! per-track analysis (beat grid, cues, waveforms, artwork) the way rekordbox
//! does, byte for byte. Everything here is pure: no sockets, no threads.
//!
//! The reference is two implementations run against real CDJ-3000s and held
//! to each other on the wire: L1NK (`DEADBA5E/L1NK`, Go) and its Swift port
//! in cdj10k. This is that port in std-only Rust.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::cdb;
use crate::dbserver::{kind, msg, Field, Message};

// MARK: - the model

/// One track as a server presents it to a CDJ.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub label: String,
    pub comment: String,
    pub duration: u32,
    /// BPM × 100.
    pub tempo: u32,
    /// Camelot key (`1A`…`12B`), empty when unknown.
    pub key: String,
    pub year: u32,
    pub rating: u32,
    /// 1…8, 0 when the catalog names no colour.
    pub color: u32,
    /// File name with its extension, ASCII-safe.
    pub file_name: String,
    /// Lowercase, no leading dot.
    pub file_ext: String,
    pub file_size: u64,
    pub bitrate: u32,
    /// YYYY-MM-DD.
    pub date_added: String,
    pub remixer: String,
    pub original_artist: String,
}

/// A playlist or folder row in the browse tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: u32,
    pub name: String,
    pub is_folder: bool,
    /// 0 = root.
    pub parent_id: u32,
    pub position: u32,
    pub track_ids: Vec<u32>,
}

/// A hot cue (slot 1…8 = A…H) or memory cue (slot 0).
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub slot: u8,
    pub time_ms: u32,
    pub loop_end_ms: Option<u32>,
    pub color: Option<[u8; 3]>,
}

/// One beat of an expanded beat grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beat {
    pub beat_in_bar: u8,
    pub tempo_x100: u16,
    pub time_ms: u32,
}

/// A three-band waveform: 3 bytes a column (low, mid, high, 0…127), `rate`
/// columns a second.
#[derive(Debug, Clone, PartialEq)]
pub struct Wave {
    pub rate: u32,
    pub bands: Vec<u8>,
}

impl Wave {
    pub fn columns(&self) -> usize {
        self.bands.len() / 3
    }
}

/// One menu row: the sixteen arguments of a `0x4101` item.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    pub number: u32,
    pub id: u32,
    pub label: String,
    pub label2: String,
    pub item_type: u32,
    pub flags: u32,
    pub artwork: u32,
    pub position: u32,
    pub unknown: u32,
    pub number2: u32,
    pub number3: u32,
    pub label3: String,
    pub number4: u32,
}

/// The answer to one request (everything but setup, teardown and render,
/// which are the connection's).
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// A menu: the count goes out now (`0x4000`), the rows when rendered.
    Menu(Vec<Item>),
    /// One message, written as it is.
    Message { kind: u16, args: Vec<Field> },
    /// Nothing known for this request type.
    Unknown,
}

/// A source of a library's file bytes, asked for as a deck reads them over
/// NFS. The library calls it with an NFS path, an offset and a length, and it
/// returns that range of bytes or an I/O error the deck sees for that one
/// read. It may block (a fetch from the network, a slow disk), so the host
/// decides how slow is too slow; a size is always known without a read.
pub trait FileSource: Send + Sync {
    /// The size of the file served at `path`, or `None` when this source does
    /// not hold it. Asked without reading the file.
    fn size(&self, path: &str) -> Option<u64>;

    /// `length` bytes from `offset` of the file served at `path`, or an I/O
    /// error for that one read. The path is the library's NFS path, with its
    /// leading slash (`/Contents/…`).
    fn read(&self, path: &str, offset: u64, length: usize) -> io::Result<Vec<u8>>;
}

/// A [`FileSource`] whose files are already in memory: a catalog whose blobs
/// were read whole, or a host that keeps a booth's worth cached.
#[derive(Debug, Clone, Default)]
pub struct MemorySource {
    files: BTreeMap<String, Vec<u8>>,
}

impl MemorySource {
    /// A source over these bytes, keyed by the library's NFS path.
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> MemorySource {
        MemorySource { files }
    }

    /// A source that holds no files.
    pub fn empty() -> MemorySource {
        MemorySource::default()
    }
}

impl FileSource for MemorySource {
    fn size(&self, path: &str) -> Option<u64> {
        self.files.get(path).map(|b| b.len() as u64)
    }

    fn read(&self, path: &str, offset: u64, length: usize) -> io::Result<Vec<u8>> {
        let data = self
            .files
            .get(path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no file for {path}"))?;
        let start = (offset as usize).min(data.len());
        let end = (start + length).min(data.len());
        Ok(data[start..end].to_vec())
    }
}

/// A [`FileSource`] that reads each file from disk as a deck asks: the
/// library's NFS path mapped to the file on disk. Sizes come from the file's
/// metadata, never from reading it.
#[derive(Debug, Clone, Default)]
pub struct DirSource {
    files: BTreeMap<String, PathBuf>,
}

impl DirSource {
    /// A source over these files, keyed by the library's NFS path.
    pub fn new(files: BTreeMap<String, PathBuf>) -> DirSource {
        DirSource { files }
    }

    /// A source that holds no files.
    pub fn empty() -> DirSource {
        DirSource::default()
    }

    /// Add a file, at the NFS path it is served under.
    pub fn insert(&mut self, path: impl Into<String>, file: impl Into<PathBuf>) {
        self.files.insert(path.into(), file.into());
    }

    /// The directory source for a catalog whose audio sits under `root`,
    /// keyed by the NFS path each track is served at.
    pub fn for_catalog(catalog: &cdb::Catalog, root: &Path) -> DirSource {
        let mut files = BTreeMap::new();
        if let Ok(tracks) = catalog.tracks() {
            for t in &tracks {
                files.insert(
                    nfs_path(&t.artist, &nfs_component(&t.file_name)),
                    root.join(&t.file_path),
                );
            }
        }
        DirSource::new(files)
    }
}

impl FileSource for DirSource {
    fn size(&self, path: &str) -> Option<u64> {
        let file = self.files.get(path)?;
        std::fs::metadata(file).map(|m| m.len()).ok()
    }

    fn read(&self, path: &str, offset: u64, length: usize) -> io::Result<Vec<u8>> {
        let file = self
            .files
            .get(path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no file for {path}"))?;
        let f = std::fs::File::open(file)?;
        let mut buf = vec![0u8; length];
        let n = read_at(&f, &mut buf, offset)?;
        buf.truncate(n);
        Ok(buf)
    }
}

/// A read at an offset that does not move the file's cursor, so one file may
/// serve reads from several threads at once.
fn read_at(file: &std::fs::File, buf: &mut [u8], offset: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.read_at(buf, offset)
}

// MARK: - the library

/// The serving model: tracks and playlists by u32 id, and each track's
/// artwork, beat grid, cues, waveform and NFS path.
pub struct Library {
    name: String,
    tracks: Vec<Track>,
    by_id: BTreeMap<u32, Track>,
    playlists: Vec<Playlist>,
    artwork: BTreeMap<u32, (String, Vec<u8>)>,
    beats: BTreeMap<u32, Vec<Beat>>,
    cues: BTreeMap<u32, Vec<Cue>>,
    waves: BTreeMap<u32, Wave>,
    /// Every NFS path this library serves, with its size. The sizes are
    /// known up front (a catalog's own, or a source's metadata), so a deck
    /// asks for them without a read.
    sizes: BTreeMap<String, u64>,
    /// Small blobs served whole from memory (a catalog's embedded exports
    /// and artwork), ahead of the source.
    embedded: BTreeMap<String, Vec<u8>>,
    /// The bytes of everything else, asked for as a deck reads them.
    source: Arc<dyn FileSource>,
}

impl Library {
    /// Open a `.cdb` from a path and build the model, named as the catalog
    /// names itself. Its audio is served from `audio_dir` when one is given
    /// (the directory its tracks' `file_path`s sit under); a catalog whose
    /// audio is fetched another way uses [`Library::open_cdb_with`].
    pub fn open_cdb(path: &Path, audio_dir: Option<&Path>) -> cdb::Result<Library> {
        let catalog = cdb::Catalog::open(path)?;
        let source: Arc<dyn FileSource> = match audio_dir {
            Some(dir) => Arc::new(DirSource::for_catalog(&catalog, dir)),
            None => Arc::new(MemorySource::empty()),
        };
        Library::open_cdb_with(path, source)
    }

    /// Open a `.cdb` from a path with the audio supplied by a source the
    /// host owns (a fetch, a cache). The source is keyed by the NFS path
    /// each track is served at, which [`Library::nfs_path`] names.
    pub fn open_cdb_with(path: &Path, source: Arc<dyn FileSource>) -> cdb::Result<Library> {
        let catalog = cdb::Catalog::open(path)?;
        let name = catalog.name()?;
        Library::from_catalog(&name, &catalog, source)
    }

    /// Build the model from a catalog. Track and playlist u32 ids are
    /// assigned deterministically (FNV-1a of the uuid, collision-resolved),
    /// so the same catalog always yields the same ids. `source` supplies
    /// the audio bytes as a deck reads them.
    pub fn from_catalog(
        name: &str,
        catalog: &cdb::Catalog,
        source: Arc<dyn FileSource>,
    ) -> cdb::Result<Library> {
        let cdb_tracks = catalog.tracks()?;
        let cdb_playlists = catalog.playlists()?;

        let track_ids = assign(cdb_tracks.iter().map(|t| t.uuid.as_str()));
        let playlist_ids = assign(cdb_playlists.iter().map(|p| p.uuid.as_str()));

        let tracks: Vec<Track> = cdb_tracks
            .iter()
            .map(|t| Track {
                id: track_ids[t.uuid.as_str()],
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                genre: t.genre.clone(),
                label: t.label.clone(),
                comment: t.comment.clone(),
                duration: clamp_u32(t.duration),
                tempo: clamp_u32(t.tempo),
                key: t.key.clone(),
                year: clamp_u32(t.year),
                rating: clamp_u32(t.rating),
                color: color_id(&t.color),
                file_name: nfs_component(&t.file_name),
                file_ext: extension_of(&t.file_name),
                file_size: t.file_size.max(0) as u64,
                bitrate: clamp_u32(t.bitrate),
                date_added: t.date_added.clone(),
                remixer: t.remixer.clone(),
                original_artist: t.original_artist.clone(),
            })
            .collect();

        let mut playlists = Vec::with_capacity(cdb_playlists.len());
        let uuid_to_id: BTreeMap<&str, u32> = cdb_playlists
            .iter()
            .map(|p| (p.uuid.as_str(), playlist_ids[p.uuid.as_str()]))
            .collect();
        let track_uuid_to_id: BTreeMap<&str, u32> = cdb_tracks
            .iter()
            .map(|t| (t.uuid.as_str(), track_ids[t.uuid.as_str()]))
            .collect();
        for p in &cdb_playlists {
            let member_uuids: Vec<String> = catalog
                .playlist_tracks(&p.uuid)?
                .iter()
                .map(|t| t.uuid.clone())
                .collect();
            playlists.push(Playlist {
                id: playlist_ids[p.uuid.as_str()],
                name: p.name.clone(),
                is_folder: p.kind == cdb::PlaylistKind::Folder,
                parent_id: p
                    .parent_uuid
                    .as_deref()
                    .and_then(|u| uuid_to_id.get(u).copied())
                    .unwrap_or(0),
                position: p.position.max(0) as u32,
                track_ids: member_uuids
                    .iter()
                    .filter_map(|u| track_uuid_to_id.get(u.as_str()).copied())
                    .collect(),
            });
        }

        let mut library = Library {
            name: name.to_string(),
            by_id: tracks.iter().map(|t| (t.id, t.clone())).collect(),
            tracks,
            playlists,
            artwork: BTreeMap::new(),
            beats: BTreeMap::new(),
            cues: BTreeMap::new(),
            waves: BTreeMap::new(),
            sizes: BTreeMap::new(),
            embedded: BTreeMap::new(),
            source,
        };

        for t in &cdb_tracks {
            let id = track_ids[t.uuid.as_str()];
            if let Some(art) = catalog.artwork(&t.uuid)? {
                library.artwork.insert(id, (art.mime, art.data));
            }
            if let Some(a) = catalog.analysis(&t.uuid)? {
                library.beats.insert(
                    id,
                    a.beats
                        .iter()
                        .map(|b| Beat {
                            beat_in_bar: b.beat_in_bar.clamp(1, 4) as u8,
                            tempo_x100: b.tempo_x100,
                            time_ms: b.time_ms,
                        })
                        .collect(),
                );
                let cues: Vec<Cue> = a
                    .cues
                    .iter()
                    .map(|c| Cue {
                        slot: c.slot.clamp(0, 8) as u8,
                        time_ms: c.time_ms.max(0) as u32,
                        loop_end_ms: (c.kind == "loop" && c.loop_time_ms > 0)
                            .then_some(c.loop_time_ms.max(0) as u32),
                        color: c.color,
                    })
                    .collect();
                library.cues.insert(id, cues);
                if let Some(wave) = three_band_detail(&a.waves) {
                    library.waves.insert(id, wave);
                }
            }
            // The audio file's size, from the source, without reading it.
            let path = nfs_path(&library.by_id[&id].artist, &library.by_id[&id].file_name);
            if let Some(size) = library.source.size(&path) {
                library.sizes.insert(path, size);
            }
        }

        // The embedded files (rekordbox exports, ANLZ, artwork) are the NFS
        // tree's own files, held in memory: they are a catalog's own small
        // blobs, not the audio a deck streams.
        for (path, data) in catalog.embedded_files()? {
            library.sizes.entry(path.clone()).or_insert(data.len() as u64);
            library.embedded.insert(path, data);
        }

        Ok(library)
    }

    /// Build the model from already-read parts: a folder or rekordbox USB
    /// export assembled by [`crate::source`], which owns its own id
    /// assignment and file reading. The tracks, playlists, artwork, analysis
    /// and files go straight in — the same shape [`Library::from_catalog`]
    /// builds from a `.cdb`.
    /// Build the model from already-read parts: a folder or rekordbox USB
    /// export assembled by [`crate::source`], which owns its own id
    /// assignment and file reading. The tracks, playlists, artwork and
    /// analysis go straight in; `sizes` and `source` serve the files, the
    /// same shape [`Library::from_catalog`] builds from a `.cdb`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_tracks(
        name: &str,
        tracks: Vec<Track>,
        playlists: Vec<Playlist>,
        artwork: BTreeMap<u32, (String, Vec<u8>)>,
        beats: BTreeMap<u32, Vec<Beat>>,
        cues: BTreeMap<u32, Vec<Cue>>,
        waves: BTreeMap<u32, Wave>,
        sizes: BTreeMap<String, u64>,
        source: Arc<dyn FileSource>,
    ) -> Library {
        Library {
            name: name.to_string(),
            by_id: tracks.iter().map(|t| (t.id, t.clone())).collect(),
            tracks,
            playlists,
            artwork,
            beats,
            cues,
            waves,
            sizes,
            embedded: BTreeMap::new(),
            source,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn playlists(&self) -> &[Playlist] {
        &self.playlists
    }

    pub fn track(&self, id: u32) -> Option<&Track> {
        self.by_id.get(&id)
    }

    /// JPEG artwork bytes by track id.
    pub fn artwork(&self, id: u32) -> Option<&[u8]> {
        self.artwork.get(&id).map(|(_, data)| data.as_slice())
    }

    pub fn beats(&self, id: u32) -> &[Beat] {
        self.beats.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn cues(&self, id: u32) -> &[Cue] {
        self.cues.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn wave(&self, id: u32) -> Option<&Wave> {
        self.waves.get(&id)
    }

    /// The path a CDJ reads over NFS for a track's audio.
    pub fn nfs_path(&self, id: u32) -> String {
        self.track(id)
            .map(|t| nfs_path(&t.artist, &t.file_name))
            .unwrap_or_default()
    }

    /// The bytes at an NFS path, asked for as a deck reads them. Embedded
    /// blobs come from memory; everything else from the source, which may
    /// block.
    pub fn read(&self, nfs_path: &str, offset: u64, length: usize) -> io::Result<Vec<u8>> {
        if let Some(data) = self.embedded.get(nfs_path) {
            let start = (offset as usize).min(data.len());
            let end = (start + length).min(data.len());
            return Ok(data[start..end].to_vec());
        }
        self.source.read(nfs_path, offset, length)
    }

    /// The size of a file at an NFS path, without reading it.
    pub fn size(&self, nfs_path: &str) -> Option<u64> {
        self.sizes.get(nfs_path).copied()
    }

    /// Every NFS path this library serves, with its size.
    pub fn files(&self) -> impl Iterator<Item = (&str, u64)> {
        self.sizes.iter().map(|(p, s)| (p.as_str(), *s))
    }
}

/// The three-band detail waveform a CDJ draws from (`three_band_detail`).
fn three_band_detail(waves: &[cdb::Wave]) -> Option<Wave> {
    waves
        .iter()
        .find(|w| w.kind == "three_band_detail")
        .map(|w| Wave {
            rate: w.rate.max(0) as u32,
            bands: w.data.clone(),
        })
}

// MARK: - ids, names, keys

/// FNV-1a 32-bit hash of a UTF-8 string.
fn fnv1a(s: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in s.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Deterministic ids from opaque source ids (L1NK's `hashID`), kept to 31
/// bits with collisions resolved by sorting and linear probing.
fn assign<'a>(source_ids: impl Iterator<Item = &'a str>) -> BTreeMap<String, u32> {
    let sorted: Vec<&str> = {
        let set: BTreeSet<&str> = source_ids.collect();
        set.into_iter().collect()
    };
    let mut used = BTreeSet::new();
    let mut out = BTreeMap::new();
    for id in sorted {
        let mut candidate = fnv1a(id) & 0x7fff_ffff;
        if candidate == 0 {
            candidate = 1;
        }
        while used.contains(&candidate) {
            candidate = (candidate + 1) & 0x7fff_ffff;
            if candidate == 0 {
                candidate = 1;
            }
        }
        used.insert(candidate);
        out.insert(id.to_string(), candidate);
    }
    out
}

/// The id of an artist, album, genre, label or key: FNV-1a of its kind and
/// lowercased name, kept positive and off zero (L1NK's `named`).
fn name_id(kind: &str, name: &str) -> u32 {
    if name.is_empty() {
        return 0;
    }
    let mut hash: u32 = 0x811c_9dc5;
    for byte in kind.bytes().chain([0]).chain(name.to_lowercase().bytes()) {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    (hash & 0x7fff_ffff).max(1)
}

/// The key code (1…24) of a Camelot key, 0 when it is not recognised.
fn key_id(camelot: &str) -> u32 {
    let s = camelot.trim().to_uppercase();
    let Some(mode) = s.as_bytes().last().copied() else {
        return 0;
    };
    let mode = match mode {
        b'A' => 1,
        b'B' => 2,
        _ => return 0,
    };
    let num: u32 = match s[..s.len() - 1].parse() {
        Ok(n) if (1..=12).contains(&n) => n,
        _ => return 0,
    };
    (num - 1) * 2 + mode
}

/// The Camelot name of a 1…24 key code (`13` → `"7A"`), empty when out of range.
fn camelot_name(code: u32) -> String {
    if !(1..=24).contains(&code) {
        return String::new();
    }
    let wheel = code.div_ceil(2);
    let mode = if code % 2 == 1 { "A" } else { "B" };
    format!("{wheel}{mode}")
}

/// The keys within `distance` of `code` (0 is itself, 1 adds its relative
/// major or minor, 2 adds the keys a fifth either side in the same mode).
fn key_neighbors(code: u32, distance: u32) -> Vec<u32> {
    let mut out = vec![code];
    if distance >= 1 {
        out.push(if code % 2 == 1 { code + 1 } else { code - 1 });
    }
    if distance >= 2 {
        out.push((code + 21) % 24 + 1);
        out.push((code + 1) % 24 + 1);
    }
    out
}

/// The colour name → its 1…8 id (Pink 1 … Purple 8), 0 unknown.
fn color_id(name: &str) -> u32 {
    const COLORS: [&str; 8] = [
        "pink", "red", "orange", "yellow", "green", "aqua", "blue", "purple",
    ];
    let lower = name.to_lowercase();
    COLORS
        .iter()
        .position(|c| *c == lower)
        .map_or(0, |i| i as u32 + 1)
}

/// rekordbox's number for a file's kind.
fn file_type(ext: &str) -> u32 {
    match ext {
        "mp3" => 1,
        "m4a" => 4,
        "flac" => 5,
        "wav" => 11,
        "aif" | "aiff" => 12,
        _ => 0,
    }
}

/// Lowercase, no leading dot.
fn extension_of(file_name: &str) -> String {
    let mut e = file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default();
    while e.starts_with('.') {
        e.remove(0);
    }
    e
}

/// An ASCII-safe NFS path component: non-ASCII dropped, `/` and `\` become `_`.
fn nfs_component(s: &str) -> String {
    s.chars()
        .filter(|&c| c.is_ascii())
        .map(|c| if c == '/' || c == '\\' { '_' } else { c })
        .collect()
}

/// The path a track's audio is served under.
pub fn nfs_path(artist: &str, file_name: &str) -> String {
    let artist = nfs_component(if artist.is_empty() {
        "Unknown Artist"
    } else {
        artist
    });
    format!("/Contents/{artist}/{file_name}")
}

fn clamp_u32(v: i64) -> u32 {
    v.clamp(0, u32::MAX as i64) as u32
}

// MARK: - order

/// How rekordbox orders names: ASCII letters first (case ignored), then
/// digits, then other ASCII such as spaces and punctuation, then everything
/// else by code point.
fn name_rank(c: char) -> (u32, u32) {
    let v = c as u32;
    match v {
        0x61..=0x7a => (0, v - 0x20),
        0x41..=0x5a => (0, v),
        0x30..=0x39 => (1, v),
        0..=0x7f => (2, v),
        _ => (3, v),
    }
}

fn compare_names(a: &str, b: &str) -> Ordering {
    let mut j = b.chars();
    for x in a.chars() {
        let Some(y) = j.next() else {
            return Ordering::Greater;
        };
        let rx = name_rank(x);
        let ry = name_rank(y);
        let c = rx.cmp(&ry);
        if c != Ordering::Equal {
            return c;
        }
    }
    if j.next().is_none() {
        Ordering::Equal
    } else {
        Ordering::Less
    }
}

/// rekordbox's ids are text keys, so rows it does not order come back in the
/// id's text order: 10 before 9.
fn compare_id_text(a: u32, b: u32) -> Ordering {
    compare_names(&a.to_string(), &b.to_string())
}

// MARK: - the catalog

/// What a request is answered with, as L1NK's `library` serves it.
impl Library {
    /// The root menu of a library that is not rekordbox's own.
    fn root(&self) -> Vec<Item> {
        [
            (2u32, "ARTIST", 0x81),
            (3, "ALBUM", 0x82),
            (4, "TRACK", 0x83),
            (12, "KEY", 0x8b),
            (5, "PLAYLIST", 0x84),
            (22, "HISTORY", 0x95),
            (18, "SEARCH", 0x91),
            (26, "MATCHING", 0xaa),
        ]
        .into_iter()
        .map(|(id, label, item_type)| Item {
            id,
            label: bracket(label),
            item_type,
            ..Item::default()
        })
        .collect()
    }

    fn sort_menu(&self) -> Vec<Item> {
        [
            (0u32, "DEFAULT", 0xa1),
            (1, "ALPHABET", 0xa2),
            (2, "ARTIST", 0x81),
            (3, "ALBUM", 0x82),
            (4, "BPM", 0x85),
            (5, "RATING", 0x86),
            (12, "KEY", 0x8b),
        ]
        .into_iter()
        .map(|(id, label, item_type)| Item {
            id,
            label: bracket(label),
            item_type,
            ..Item::default()
        })
        .collect()
    }

    fn artist_id(&self, t: &Track) -> u32 {
        name_id("artist", &t.artist)
    }
    fn album_id(&self, t: &Track) -> u32 {
        name_id("album", &t.album)
    }
    fn genre_id(&self, t: &Track) -> u32 {
        name_id("genre", &t.genre)
    }
    fn label_id(&self, t: &Track) -> u32 {
        name_id("label", &t.label)
    }
    fn remixer_id(&self, t: &Track) -> u32 {
        name_id("remixer", &t.remixer)
    }
    fn original_artist_id(&self, t: &Track) -> u32 {
        name_id("originalartist", &t.original_artist)
    }
    fn key_code(&self, t: &Track) -> u32 {
        key_id(&t.key)
    }
    fn key_name(&self, t: &Track) -> String {
        camelot_name(self.key_code(t))
    }
    fn key_name_id(&self, t: &Track) -> u32 {
        name_id("key", &self.key_name(t))
    }

    fn track_row(&self, t: &Track, flags: u32, position: u32) -> Item {
        Item {
            id: t.id,
            label: t.title.clone(),
            item_type: 0x04,
            flags,
            artwork: t.id,
            position,
            unknown: 0x100 | u32::from(file_type(&t.file_ext) == 5),
            number2: self.key_code(t),
            number3: self.key_name_id(t),
            label3: self.key_name(t),
            number4: t.tempo,
            ..Item::default()
        }
    }

    fn rows(&self, tracks: &[&Track], flags: u32) -> Vec<Item> {
        tracks.iter().map(|t| self.track_row(t, flags, 0)).collect()
    }

    /// The tracks sorted by `sort` (0 = title order).
    fn sorted<'a>(&self, tracks: Vec<&'a Track>, sort: u32) -> Vec<&'a Track> {
        let mut v = tracks;
        v.sort_by(|a, b| self.track_order(sort)(a, b));
        v
    }

    fn track_order(&self, sort: u32) -> impl Fn(&Track, &Track) -> Ordering + '_ {
        let by_title = |a: &Track, b: &Track| {
            let c = compare_names(&a.title, &b.title);
            if c != Ordering::Equal {
                c
            } else {
                compare_names(&a.date_added, &b.date_added)
            }
        };
        move |a: &Track, b: &Track| {
            let first = match sort {
                0 => return by_title(a, b),
                2 => compare_names(&a.artist, &b.artist),
                3 => compare_names(&a.album, &b.album),
                4 => a.tempo.cmp(&b.tempo),
                5 => b.rating.cmp(&a.rating),
                12 => self.key_code(a).cmp(&self.key_code(b)),
                _ => Ordering::Equal,
            };
            if first != Ordering::Equal {
                return first;
            }
            let c = compare_names(&a.title, &b.title);
            if c != Ordering::Equal {
                c
            } else {
                compare_id_text(a.id, b.id)
            }
        }
    }

    fn sort_flags(&self, sort: u32) -> u32 {
        if sort == 0 {
            0
        } else {
            0x0100_0000
        }
    }

    /// The distinct names of the tracks kept, each once, in name order.
    fn named(
        &self,
        kind: &str,
        pick: impl Fn(&Track) -> String,
        item_type: u32,
        artwork: bool,
        keep: impl Fn(&Track) -> bool,
    ) -> Vec<Item> {
        let mut seen = BTreeSet::new();
        let mut items: Vec<Item> = Vec::new();
        for t in &self.tracks {
            if !keep(t) {
                continue;
            }
            let name = pick(t);
            let id = name_id(kind, &name);
            if id == 0 || !seen.insert(id) {
                continue;
            }
            items.push(Item {
                id,
                label: name,
                item_type,
                artwork: if artwork { id } else { 0 },
                ..Item::default()
            });
        }
        items.sort_by(|a, b| {
            let c = compare_names(&a.label, &b.label);
            if c != Ordering::Equal {
                c
            } else {
                compare_id_text(a.id, b.id)
            }
        });
        items
    }

    fn distinct(
        &self,
        values: impl Iterator<Item = u32>,
        item_type: u32,
        descending: bool,
    ) -> Vec<Item> {
        let mut sorted: Vec<u32> = values.collect::<BTreeSet<_>>().into_iter().collect();
        if descending {
            sorted.reverse();
        }
        sorted
            .into_iter()
            .map(|id| Item {
                id,
                item_type,
                ..Item::default()
            })
            .collect()
    }

    /// The answer to one request (everything but setup, teardown and render).
    pub fn handle(&self, req: &Message) -> Reply {
        if let Some(items) = self.menu(req) {
            return Reply::Menu(items);
        }
        self.data(req)
    }

    fn menu(&self, req: &Message) -> Option<Vec<Item>> {
        let sort = req.arg(1);
        let arg = |i: usize| req.arg(i);
        let tracks: Vec<&Track> = self.tracks.iter().collect();
        match req.kind {
            msg::ROOT_MENU => Some(self.root()),
            msg::GENRE_MENU => {
                Some(self.named("genre", |t| t.genre.clone(), 0x06, false, |_| true))
            }
            msg::ARTIST_MENU => {
                Some(self.named("artist", |t| t.artist.clone(), 0x07, false, |_| true))
            }
            msg::ALBUM_MENU => Some(self.named("album", |t| t.album.clone(), 0x02, true, |_| true)),
            msg::ALL_TRACKS => Some(self.rows(&self.sorted(tracks, sort), self.sort_flags(sort))),
            msg::BPM_MENU => Some(self.distinct(
                self.tracks.iter().map(|t| (t.tempo + 50) / 100 * 100),
                0x0d,
                false,
            )),
            msg::RATING_MENU => {
                Some(self.distinct(self.tracks.iter().map(|t| t.rating), 0x0a, false))
            }
            msg::YEAR_MENU => Some(
                self.distinct(
                    self.tracks
                        .iter()
                        .filter(|t| t.year > 0)
                        .map(|t| t.year / 10 * 10),
                    0x11,
                    true,
                ),
            ),
            msg::LABEL_MENU => {
                Some(self.named("label", |t| t.label.clone(), 0x0e, false, |_| true))
            }
            msg::COLOR_MENU => Some(
                [
                    "Pink", "Red", "Orange", "Yellow", "Green", "Aqua", "Blue", "Purple",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, name)| Item {
                    id: i as u32 + 1,
                    label: name.to_string(),
                    item_type: 0x13 + i as u32 + 1,
                    ..Item::default()
                })
                .collect(),
            ),
            msg::DURATION_MENU => {
                Some(self.distinct(self.tracks.iter().map(|t| t.duration / 60), 0x0b, true))
            }
            msg::BITRATE_MENU => {
                Some(self.distinct(self.tracks.iter().map(|t| t.bitrate), 0x10, true))
            }
            msg::HISTORY_MENU => Some(Vec::new()),
            msg::FILENAME_MENU => {
                let mut by_name = self.tracks.clone();
                by_name.sort_by(|a, b| {
                    let c = compare_names(&a.file_name, &b.file_name);
                    if c != Ordering::Equal {
                        c
                    } else {
                        compare_names(&a.date_added, &b.date_added)
                    }
                });
                Some(
                    by_name
                        .iter()
                        .map(|t| {
                            let mut item = self.track_row(t, self.sort_flags(sort), 0);
                            item.label = t.file_name.clone();
                            item
                        })
                        .collect(),
                )
            }
            msg::KEY_MENU => {
                let present: BTreeSet<u32> = self.tracks.iter().map(|t| self.key_code(t)).collect();
                Some(
                    (1..=24)
                        .filter(|code| present.contains(code))
                        .map(|code| Item {
                            id: code,
                            label: camelot_name(code),
                            item_type: 0x0f,
                            ..Item::default()
                        })
                        .collect(),
                )
            }
            msg::ARTISTS_FOR_GENRE => {
                let genre = arg(2);
                Some(self.named(
                    "artist",
                    |t| t.artist.clone(),
                    0x07,
                    false,
                    |t| self.genre_id(t) == genre,
                ))
            }
            msg::ALBUMS_FOR_ARTIST => {
                let artist = arg(2);
                let albums = self.named(
                    "album",
                    |t| t.album.clone(),
                    0x02,
                    true,
                    |t| self.artist_id(t) == artist,
                );
                if albums.is_empty() && self.tracks.iter().any(|t| self.artist_id(t) == artist) {
                    Some(vec![Item {
                        id: 0xffff_ffff,
                        label: "ALL".into(),
                        item_type: 0xa0,
                        ..Item::default()
                    }])
                } else {
                    Some(albums)
                }
            }
            msg::TRACKS_FOR_ALBUM => {
                let album = arg(2);
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| self.album_id(t) == album)
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0x0100_0000))
            }
            msg::PLAYLIST_ROOT => self.playlist(sort, 0, true),
            msg::BPM_RANGES => Some(
                (0..=6)
                    .map(|i| Item {
                        id: i,
                        item_type: 0x0d,
                        ..Item::default()
                    })
                    .collect(),
            ),
            msg::TRACKS_FOR_RATING => {
                let rating = arg(2);
                let kept: Vec<&Track> = self.tracks.iter().filter(|t| t.rating == rating).collect();
                Some(self.rows(&self.sorted(kept, 0), 0))
            }
            msg::YEARS_FOR_DECADE => {
                let asked = arg(2);
                Some(
                    self.distinct(
                        self.tracks
                            .iter()
                            .filter(|t| t.year > 0 && t.year / 10 * 10 == asked)
                            .map(|t| t.year),
                        0x11,
                        true,
                    ),
                )
            }
            msg::ARTISTS_FOR_LABEL => {
                let label = arg(2);
                Some(self.named(
                    "artist",
                    |t| t.artist.clone(),
                    0x07,
                    false,
                    |t| self.label_id(t) == label,
                ))
            }
            msg::TRACKS_FOR_COLOR => {
                let color = arg(2);
                let kept: Vec<&Track> = self.tracks.iter().filter(|t| t.color == color).collect();
                Some(self.rows(&self.sorted(kept, 0), 0))
            }
            msg::TRACKS_FOR_DURATION => {
                let asked = arg(2);
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| t.duration / 60 == asked)
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0))
            }
            msg::TRACKS_FOR_BITRATE => {
                let asked = arg(2);
                let kept: Vec<&Track> = self.tracks.iter().filter(|t| t.bitrate == asked).collect();
                Some(self.rows(&self.sorted(kept, 0), 0))
            }
            msg::PLAYLIST => self.playlist(sort, arg(2), arg(3) != 0),
            msg::HISTORY_TRACKS => Some(Vec::new()),
            msg::KEY_DISTANCES => {
                let code = arg(2);
                if !(1..=24).contains(&code) {
                    return Some(Vec::new());
                }
                Some(
                    (0..=2)
                        .map(|d| {
                            let names: Vec<String> = key_neighbors(code, d)
                                .iter()
                                .map(|&c| camelot_name(c))
                                .collect();
                            Item {
                                number: d,
                                id: code,
                                label: names.join(", "),
                                item_type: 0x0f,
                                ..Item::default()
                            }
                        })
                        .collect(),
                )
            }
            msg::TRACKS_FOR_ARTIST_ALBUM => {
                let (artist, album) = (arg(2), arg(3));
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        self.artist_id(t) == artist
                            && (album == 0xffff_ffff || self.album_id(t) == album)
                    })
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0x0100_0000))
            }
            msg::ALBUMS_FOR_GENRE => {
                let (genre, artist) = (arg(2), arg(3));
                Some(self.named(
                    "album",
                    |t| t.album.clone(),
                    0x02,
                    true,
                    |t| {
                        self.genre_id(t) == genre
                            && (artist == 0xffff_ffff || self.artist_id(t) == artist)
                    },
                ))
            }
            msg::TRACKS_FOR_BPM => {
                let (target, percent) = (arg(2), arg(3).min(100));
                let lower = target * (100 - percent);
                let upper = target * (100 + percent);
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| t.tempo * 100 >= lower && t.tempo * 100 <= upper)
                    .collect();
                Some(self.rows(&self.sorted(kept, 4), 0x0100_0000))
            }
            msg::TRACKS_FOR_YEAR => {
                let (asked, year) = (arg(2), arg(3));
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        t.year > 0
                            && t.year / 10 * 10 == asked
                            && (year == 0xffff_ffff || t.year == year)
                    })
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0))
            }
            msg::ALBUMS_FOR_LABEL => {
                let (label, artist) = (arg(2), arg(3));
                Some(self.named(
                    "album",
                    |t| t.album.clone(),
                    0x02,
                    true,
                    |t| {
                        self.label_id(t) == label
                            && (artist == 0xffff_ffff || self.artist_id(t) == artist)
                    },
                ))
            }
            msg::TRACKS_FOR_KEY => {
                let (code, distance) = (arg(2), arg(3).min(2));
                if !(1..=24).contains(&code) {
                    return Some(Vec::new());
                }
                let keys = key_neighbors(code, distance);
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| keys.contains(&self.key_code(t)))
                    .collect();
                Some(self.rows(&self.sorted(kept, sort), self.sort_flags(sort)))
            }
            msg::TRACKS_FOR_GENRE => {
                let (genre, artist, album) = (arg(2), arg(3), arg(4));
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        self.genre_id(t) == genre
                            && (artist == 0xffff_ffff || self.artist_id(t) == artist)
                            && (album == 0xffff_ffff || self.album_id(t) == album)
                    })
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0x0100_0000))
            }
            msg::TRACKS_FOR_LABEL => {
                let (label, artist, album) = (arg(2), arg(3), arg(4));
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        self.label_id(t) == label
                            && (artist == 0xffff_ffff || self.artist_id(t) == artist)
                            && (album == 0xffff_ffff || self.album_id(t) == album)
                    })
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0x0100_0000))
            }
            msg::ORIGINAL_ARTIST_MENU => Some(self.named(
                "originalartist",
                |t| t.original_artist.clone(),
                0x28,
                false,
                |_| true,
            )),
            msg::ALBUMS_FOR_ORIGINAL_ARTIST => {
                let who = arg(2);
                Some(self.named(
                    "album",
                    |t| t.album.clone(),
                    0x02,
                    true,
                    |t| self.original_artist_id(t) == who,
                ))
            }
            msg::TRACKS_FOR_ORIGINAL_ARTIST => {
                let (who, album) = (arg(2), arg(3));
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        self.original_artist_id(t) == who
                            && (album == 0xffff_ffff || self.album_id(t) == album)
                    })
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0x0100_0000))
            }
            msg::REMIXER_MENU => {
                Some(self.named("remixer", |t| t.remixer.clone(), 0x29, false, |_| true))
            }
            msg::ALBUMS_FOR_REMIXER => {
                let who = arg(2);
                Some(self.named(
                    "album",
                    |t| t.album.clone(),
                    0x02,
                    true,
                    |t| self.remixer_id(t) == who,
                ))
            }
            msg::TRACKS_FOR_REMIXER => {
                let (who, album) = (arg(2), arg(3));
                let kept: Vec<&Track> = self
                    .tracks
                    .iter()
                    .filter(|t| {
                        self.remixer_id(t) == who
                            && (album == 0xffff_ffff || self.album_id(t) == album)
                    })
                    .collect();
                Some(self.rows(&self.sorted(kept, 0), 0x0100_0000))
            }
            msg::SEARCH | msg::OMNIS_SEARCH => Some(self.search(req)),
            msg::SORT_MENU => Some(self.sort_menu()),
            msg::FOLDER => Some(self.folder(arg(2))),
            msg::METADATA => self.track(arg(1)).map(|t| self.metadata(t)),
            msg::TRACK_INFO => self.track(arg(1)).map(|t| self.track_info(t)),
            _ => None,
        }
    }

    /// A folder's playlists and folders in the catalog's order, or a
    /// playlist's tracks, each numbered by its place in the playlist.
    fn playlist(&self, sort: u32, id: u32, folder: bool) -> Option<Vec<Item>> {
        if folder {
            let mut children: Vec<&Playlist> = self
                .playlists
                .iter()
                .filter(|p| p.parent_id == id)
                .collect();
            children.sort_by_key(|p| p.position);
            return Some(
                children
                    .into_iter()
                    .map(|p| Item {
                        id: p.id,
                        label: p.name.clone(),
                        item_type: if p.is_folder { 0x01 } else { 0x08 },
                        position: p.position,
                        ..Item::default()
                    })
                    .collect(),
            );
        }
        let list = self.playlists.iter().find(|p| p.id == id && !p.is_folder)?;
        let mut entries: Vec<(u32, &Track)> = Vec::new();
        for (i, track_id) in list.track_ids.iter().enumerate() {
            if let Some(t) = self.track(*track_id) {
                entries.push((i as u32 + 1, t));
            }
        }
        if sort != 0 {
            let order = |a: &(u32, &Track), b: &(u32, &Track)| self.track_order(sort)(a.1, b.1);
            entries.sort_by(order);
        }
        Some(
            entries
                .into_iter()
                .map(|(position, t)| self.track_row(t, 0x0100_0000, position))
                .collect(),
        )
    }

    /// The files as their paths lay them out (a player's FOLDER menu).
    fn folder(&self, id: u32) -> Vec<Item> {
        let mut folders: BTreeMap<u32, String> = BTreeMap::new();
        let mut files: Vec<(String, &Track)> = Vec::new();
        for t in &self.tracks {
            let path = self.nfs_path(t.id);
            let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
            let Some(file) = parts.last().copied() else {
                continue;
            };
            let mut chain: Vec<u32> = vec![0];
            let mut here_path = String::new();
            for part in parts.iter().take(parts.len() - 1) {
                here_path.push('/');
                here_path.push_str(part);
                let here = name_id("folder", &here_path);
                if chain.last() == Some(&id) {
                    folders.insert(here, (*part).to_string());
                }
                chain.push(here);
            }
            if chain.last() == Some(&id) {
                files.push((file.to_string(), t));
            }
        }
        let mut folder_items: Vec<Item> = folders
            .into_iter()
            .map(|(id, label)| Item {
                id,
                label,
                item_type: 0x01,
                ..Item::default()
            })
            .collect();
        folder_items.sort_by(|a, b| {
            let c = compare_names(&a.label, &b.label);
            if c != Ordering::Equal {
                c
            } else {
                compare_id_text(a.id, b.id)
            }
        });
        files.sort_by(|a, b| compare_names(&a.0, &b.0));
        let mut out = folder_items;
        for (name, t) in files {
            let mut item = self.track_row(t, 0, 0);
            item.label = name;
            out.push(item);
        }
        out
    }

    /// rekordbox searches every artist and album and the tracks in the order
    /// they were added, keeps the first 1000 matching tracks.
    fn search(&self, req: &Message) -> Vec<Item> {
        let asked = req
            .args
            .iter()
            .find_map(|a| {
                if a.kind == kind::STRING {
                    Some(a.string.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let text = asked.to_uppercase();
        if text.is_empty() {
            return Vec::new();
        }
        let matches = |s: &str| s.to_uppercase().contains(&text);
        let mut artists = self.named("artist", |t| t.artist.clone(), 0x07, false, |_| true);
        artists.retain(|i| matches(&i.label));
        let mut albums = self.named("album", |t| t.album.clone(), 0x02, true, |_| true);
        albums.retain(|i| matches(&i.label));
        let mut tracks: Vec<&Track> = self.tracks.iter().filter(|t| matches(&t.title)).collect();
        tracks.truncate(1000);
        tracks.sort_by(|a, b| compare_id_text(a.id, b.id));
        artists.sort_by(|a, b| {
            let ai = a.id as i32;
            let bi = b.id as i32;
            ai.cmp(&bi)
        });
        albums.sort_by(|a, b| {
            let ai = a.id as i32;
            let bi = b.id as i32;
            ai.cmp(&bi)
        });
        let mut out = artists;
        out.extend(albums);
        out.extend(self.rows(&tracks, 0));
        out
    }

    /// The sixteen rows of a track's details (what the deck shows under INFO).
    fn metadata(&self, t: &Track) -> Vec<Item> {
        let named = |id: u32, name: String, item_type: u32| Item {
            number: if name.is_empty() { 0 } else { 1 },
            id,
            label: name,
            item_type,
            ..Item::default()
        };
        vec![
            self.track_row(t, 0, 0),
            named(self.artist_id(t), t.artist.clone(), 0x07),
            named(self.album_id(t), t.album.clone(), 0x02),
            Item {
                id: t.duration,
                item_type: 0x0b,
                ..Item::default()
            },
            Item {
                id: t.tempo,
                item_type: 0x0d,
                ..Item::default()
            },
            named(self.key_name_id(t), self.key_name(t), 0x0f),
            Item {
                id: t.rating,
                item_type: 0x0a,
                ..Item::default()
            },
            Item {
                id: 0,
                item_type: 0x13 + t.color.min(8),
                ..Item::default()
            },
            Item {
                id: self.genre_id(t),
                label: t.genre.clone(),
                item_type: 0x06,
                ..Item::default()
            },
            Item {
                number: 1,
                id: t.id,
                label: t.date_added.clone(),
                item_type: 0x2e,
                ..Item::default()
            },
            Item {
                id: t.id,
                label: t.comment.clone(),
                item_type: 0x23,
                ..Item::default()
            },
            Item {
                id: t.bitrate,
                item_type: 0x10,
                ..Item::default()
            },
            Item {
                id: t.year,
                item_type: 0x11,
                ..Item::default()
            },
            Item {
                id: self.label_id(t),
                label: t.label.clone(),
                item_type: 0x0e,
                ..Item::default()
            },
            Item {
                item_type: 0x28,
                ..Item::default()
            },
            Item {
                item_type: 0x29,
                ..Item::default()
            },
        ]
    }

    /// The seven rows a deck asks for as it loads a track: the path row is
    /// what it then reads over NFS, and carries the file's size.
    fn track_info(&self, t: &Track) -> Vec<Item> {
        vec![
            Item {
                id: file_type(&t.file_ext).max(1),
                item_type: 0x04,
                ..Item::default()
            },
            Item {
                id: t.duration,
                item_type: 0x0b,
                ..Item::default()
            },
            Item {
                id: t.tempo,
                item_type: 0x0d,
                ..Item::default()
            },
            Item {
                id: t.id,
                label: t.comment.clone(),
                item_type: 0x23,
                ..Item::default()
            },
            Item {
                number: t.file_size as u32,
                id: t.id,
                label: self.nfs_path(t.id),
                item_type: 0x00,
                ..Item::default()
            },
            Item {
                id: 1,
                item_type: 0x2f,
                ..Item::default()
            },
            Item {
                id: self.key_name_id(t),
                label: self.key_name(t),
                item_type: 0x0f,
                ..Item::default()
            },
        ]
    }

    // MARK: data

    fn available(&self, kind: u16, value: u32) -> Reply {
        Reply::Message {
            kind: msg::AVAILABLE,
            args: vec![Field::number(kind as u32), Field::number(value)],
        }
    }

    fn blob(&self, req: &Message, kind: u16, bytes: Option<Vec<u8>>, extra: &[u32]) -> Reply {
        let Some(bytes) = bytes.filter(|b| !b.is_empty()) else {
            return Reply::Message {
                kind,
                args: std::iter::once(Field::number(req.kind as u32))
                    .chain([
                        Field::number(0x32),
                        Field::number(0),
                        Field::blob(Vec::new()),
                    ])
                    .chain(extra.iter().map(|_| Field::number(0)))
                    .collect(),
            };
        };
        Reply::Message {
            kind,
            args: std::iter::once(Field::number(req.kind as u32))
                .chain([
                    Field::number(0),
                    Field::number(bytes.len() as u32),
                    Field::blob(bytes),
                ])
                .chain(extra.iter().map(|&e| Field::number(e)))
                .collect(),
        }
    }

    fn data(&self, req: &Message) -> Reply {
        let id = req.arg(1);
        match req.kind {
            msg::ARTWORK => self.blob(
                req,
                msg::ARTWORK_REPLY,
                (id != 0)
                    .then(|| self.artwork(id))
                    .flatten()
                    .map(|b| b.to_vec()),
                &[],
            ),
            msg::WAVE_PREVIEW => {
                let wave = self.wave(req.arg(2)).filter(|w| w.columns() > 0);
                self.blob(
                    req,
                    msg::WAVE_PREVIEW_REPLY,
                    wave.map(rekordbox_preview),
                    &[],
                )
            }
            msg::CUES => self.available(msg::CUES, 0),
            msg::VBR => self.blob(req, msg::VBR_REPLY, None, &[]),
            msg::WAVE_DETAIL => {
                let wave = self.wave(id).filter(|w| w.columns() > 0);
                self.blob(req, msg::WAVE_DETAIL_REPLY, wave.map(rekordbox_detail), &[])
            }
            msg::BEAT_GRID => self.blob(
                req,
                msg::BEAT_GRID_REPLY,
                Some(beat_grid_blob(self.beats(id))),
                &[0],
            ),
            msg::CUES_NXS2 => {
                let ordered = rekordbox_cues(self.cues(id));
                let count = ordered.len() as u32;
                self.blob(
                    req,
                    msg::CUES_EXT_REPLY,
                    Some(extended_cue_blob(&ordered)),
                    &[count],
                )
            }
            msg::ANLZ_TAG | msg::ANLZ_TAG2 => {
                let tag = four_cc(req.arg(2));
                let bytes = self.anlz_tag(id, &tag);
                self.blob(req, msg::ANLZ_TAG_REPLY, bytes.map(|b| tag_blob(&b)), &[1])
            }
            msg::DJ_PLAY_COUNT => Reply::Message {
                kind: msg::DJ_REPLY,
                args: vec![
                    Field::number(0x3006),
                    Field::number(0),
                    Field::number(0xa0),
                    Field::blob(vec![0; 0xa0]),
                ],
            },
            msg::DETAIL_UNUSED | 0x2302 | 0x2402 | 0x2502 => Reply::Message {
                kind: msg::UNAVAILABLE,
                args: vec![Field::number(req.kind as u32)],
            },
            _ => Reply::Unknown,
        }
    }

    /// The letters of a tag as a request numbers them: the first in the low byte.
    fn anlz_tag(&self, id: u32, tag: &str) -> Option<Vec<u8>> {
        match tag {
            "PWV4" | "PWV5" => {
                let wave = self.wave(id).filter(|w| w.columns() > 0)?;
                let body = if tag == "PWV4" {
                    color_preview(wave)
                } else {
                    color_detail(wave)
                };
                Some(anlz_tag_bytes(
                    tag,
                    if tag == "PWV4" { 6 } else { 2 },
                    &body,
                ))
            }
            "PWV6" | "PWV7" | "PWVC" => {
                let wave = self.wave(id).filter(|w| w.columns() > 0)?;
                three_band_tag(tag, wave)
            }
            "PQT2" => {
                let tag = pqt2_tag(self.beats(id));
                if tag.is_empty() {
                    None
                } else {
                    Some(tag)
                }
            }
            _ => None,
        }
    }
}

/// The letters of a tag as a request numbers them: the first in the low byte.
pub fn four_cc(n: u32) -> String {
    let b = [
        (n & 0xff) as u8,
        (n >> 8 & 0xff) as u8,
        (n >> 16 & 0xff) as u8,
        (n >> 24) as u8,
    ];
    String::from_utf8_lossy(&b).into_owned()
}

/// A label the deck replaces with its own word for it.
fn bracket(s: &str) -> String {
    format!("\u{fffa}{s}\u{fffb}")
}

// MARK: - the menu row's wire shape

/// A label is at most this many UTF-16 units.
const MAX_LABEL: usize = 255;

impl Item {
    /// The sixteen arguments, in wire order.
    pub fn fields(&self) -> Vec<Field> {
        let (a, b, c) = (clip(&self.label), clip(&self.label2), clip(&self.label3));
        vec![
            Field::number(self.number),
            Field::number(self.id),
            Field::number(label_len(&a)),
            Field::string(a),
            Field::number(label_len(&b)),
            Field::string(b),
            Field::number(self.item_type),
            Field::number(self.flags),
            Field::number(self.artwork),
            Field::number(self.position),
            Field::number(self.unknown),
            Field::number(self.number2),
            Field::number(self.number3),
            Field::number(label_len(&c)),
            Field::string(c),
            Field::number(self.number4),
        ]
    }
}

fn clip(s: &str) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= MAX_LABEL {
        return s.to_string();
    }
    let mut kept = &units[..MAX_LABEL];
    if let Some(&last) = kept.last() {
        if (0xd800..=0xdbff).contains(&last) || (0xdc00..=0xdfff).contains(&last) {
            kept = &kept[..kept.len() - 1];
        }
    }
    String::from_utf16_lossy(kept)
}

fn label_len(s: &str) -> u32 {
    (s.encode_utf16().count() as u32 + 1) * 2
}

// MARK: - the encoders

/// The beat grid blob a dbserver serves for 0x4602: a 20-byte little-endian
/// preamble then one 16-byte little-endian entry per beat.
pub fn beat_grid_blob(beats: &[Beat]) -> Vec<u8> {
    if beats.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(20 + beats.len() * 16);
    out.extend(0x0008_0000u32.to_le_bytes());
    out.extend((beats.len() as u32).to_le_bytes());
    out.extend(((beats.len() * 16) as u32).to_le_bytes());
    out.extend(1u32.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    for beat in beats {
        out.extend((beat.beat_in_bar as u16).to_le_bytes());
        out.extend(beat.tempo_x100.to_le_bytes());
        out.extend(beat.time_ms.to_le_bytes());
        out.extend([0xff; 8]);
    }
    out
}

/// The PQT2 extended beat-grid ANLZ tag. Empty for fewer than two beats.
pub fn pqt2_tag(beats: &[Beat]) -> Vec<u8> {
    if beats.len() < 2 {
        return Vec::new();
    }
    let num_beats = beats.len();
    let header_size = 56usize;
    let tag_len = header_size + num_beats * 2;
    let downbeat = beats.iter().position(|b| b.beat_in_bar == 1).unwrap_or(0);

    let beat_number = |index: usize| -> u16 {
        let bib = (index as isize - downbeat as isize).rem_euclid(4);
        (bib as u16) + 1
    };

    let mut out = Vec::with_capacity(tag_len);
    out.extend_from_slice(b"PQT2");
    out.extend((header_size as u32).to_be_bytes());
    out.extend((tag_len as u32).to_be_bytes());
    out.extend(0u32.to_be_bytes());
    out.extend(0x0100_0002u32.to_be_bytes());
    out.extend(0u32.to_be_bytes());

    let (first, last) = (&beats[0], &beats[num_beats - 1]);
    out.extend(beat_number(0).to_be_bytes());
    out.extend(first.tempo_x100.to_be_bytes());
    out.extend(first.time_ms.to_be_bytes());
    out.extend(beat_number(num_beats - 1).to_be_bytes());
    out.extend(last.tempo_x100.to_be_bytes());
    out.extend(last.time_ms.to_be_bytes());
    out.extend((num_beats as u32).to_be_bytes());
    out.extend(0u32.to_be_bytes());
    out.extend(0u32.to_be_bytes());
    out.extend(0u32.to_be_bytes());

    for beat in beats {
        out.extend(((beat.time_ms % 1000) as u16).to_be_bytes());
    }
    out
}

/// The hot-cue pad colours, pad A first (L1NK `hotCueColors`).
const HOT_CUE_COLORS: [[u8; 3]; 8] = [
    [0xff, 0x00, 0x17],
    [0x00, 0xc4, 0xff],
    [0x33, 0xff, 0x00],
    [0x4d, 0x00, 0xff],
    [0x00, 0xff, 0x30],
    [0xff, 0x5e, 0x00],
    [0x00, 0x00, 0xff],
    [0xff, 0xe8, 0x00],
];

/// The cues a rekordbox answers 0x2b04 with: hot cues by pad, then memory
/// cues by where they are in the track.
pub fn rekordbox_cues(cues: &[Cue]) -> Vec<Cue> {
    let mut hot: Vec<&Cue> = cues.iter().filter(|c| c.slot > 0).collect();
    hot.sort_by_key(|c| (c.slot, c.time_ms));
    let mut memory: Vec<&Cue> = cues.iter().filter(|c| c.slot == 0).collect();
    memory.sort_by_key(|c| c.time_ms);
    hot.into_iter().chain(memory).cloned().collect()
}

/// The 124-byte NXS2 extended records, concatenated.
pub fn extended_cue_blob(cues: &[Cue]) -> Vec<u8> {
    let mut out = Vec::with_capacity(cues.len() * 124);
    for cue in cues {
        out.extend(extended_cue_record(cue));
    }
    out
}

fn extended_cue_record(cue: &Cue) -> [u8; 124] {
    let mut e = [0u8; 124];
    let slot = cue.slot.min(8);
    let put32 = |e: &mut [u8; 124], at: usize, v: u32| {
        e[at..at + 4].copy_from_slice(&v.to_le_bytes());
    };
    put32(&mut e, 0x00, 124);
    e[0x04] = slot;
    e[0x06] = if cue.loop_end_ms.is_some() { 2 } else { 1 };
    e[0x0a..0x0c].copy_from_slice(&1000u16.to_le_bytes());
    put32(&mut e, 0x0c, cue.time_ms);
    put32(&mut e, 0x10, cue.loop_end_ms.unwrap_or(0xffff_ffff));
    put32(&mut e, 0x20, 0xffff_ffff);
    if slot == 0 {
        e[0x22] = 0;
    }
    if cue.loop_end_ms.is_none() {
        put32(&mut e, 0x28, 0xffff_ffff);
        put32(&mut e, 0x30, 0xffff_ffff);
    }
    put32(&mut e, 0x34, 0x56);
    e[0x4a..0x4c].copy_from_slice(&0x2cu16.to_le_bytes());
    if slot > 0 {
        let color = cue.color.unwrap_or(HOT_CUE_COLORS[(slot - 1) as usize % 8]);
        e[0x4f..0x52].copy_from_slice(&color);
    }
    e
}

/// The monochrome waveform preview served for 0x4402 in rekordbox mode: 904
/// bytes, an ANLZ file's PWAV and PWV2 tags laid end to end.
pub fn rekordbox_preview(wave: &Wave) -> Vec<u8> {
    let h400 = heights(wave, 400, 31);
    let h100 = heights(wave, 100, 15);
    let mut out = Vec::with_capacity(904);
    for h in &h400 {
        out.push(*h);
        out.push(if *h >= 25 { 3 } else { 5 });
    }
    out.extend(&h100);
    out.extend([0u8; 4]);
    out
}

/// The detail a rekordbox answers 0x2904 with: five little-endian words and
/// then the detail bytes. Empty for a wave of no columns.
pub fn rekordbox_detail(wave: &Wave) -> Vec<u8> {
    let entries = detail(wave);
    if entries.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(20 + entries.len());
    for word in [
        entries.len() as u32,
        1,
        entries.len() as u32,
        wave.rate.max(1),
        1,
    ] {
        out.extend(word.to_le_bytes());
    }
    out.extend(entries);
    out
}

/// The monochrome detail: one byte per column, `(whiteness << 5) | height`.
fn detail(wave: &Wave) -> Vec<u8> {
    let columns = wave.columns();
    if columns == 0 {
        return Vec::new();
    }
    let (mut max_amp, mut max_high) = (1i32, 1i32);
    for c in 0..columns {
        let (low, mid, high) = bands(wave, c);
        max_amp = max_amp.max(low as i32).max(mid as i32).max(high as i32);
        max_high = max_high.max(high as i32);
    }
    let mut out = Vec::with_capacity(columns);
    for c in 0..columns {
        let (low, mid, high) = bands(wave, c);
        let amp = low.max(mid).max(high) as i32;
        let height = (amp * 31 / max_amp).min(31) as u8;
        let whiteness = (high as i32 * 7 / max_high).min(7) as u8;
        out.push((whiteness << 5) | height);
    }
    out
}

fn bands(wave: &Wave, c: usize) -> (u8, u8, u8) {
    (
        wave.bands[c * 3],
        wave.bands[c * 3 + 1],
        wave.bands[c * 3 + 2],
    )
}

/// Raw PWV4 colour preview body: 1200 entries × 6 bytes.
fn color_preview(wave: &Wave) -> Vec<u8> {
    let columns = wave.columns();
    if columns == 0 {
        return Vec::new();
    }
    const BUCKETS: usize = 1200;
    let low = resample_band(wave, 0, BUCKETS);
    let mid = resample_band(wave, 1, BUCKETS);
    let high = resample_band(wave, 2, BUCKETS);
    let max_amp = (0..BUCKETS)
        .map(|i| low[i].max(mid[i]).max(high[i]))
        .max()
        .unwrap_or(1)
        .max(1);
    let mut out = Vec::with_capacity(BUCKETS * 6);
    for i in 0..BUCKETS {
        let amp = low[i].max(mid[i]).max(high[i]);
        let norm = amp as f64 / max_amp as f64;
        let d1 = if norm > 0.0 {
            (norm.powf(0.3) * 240.0).min(255.0) as u8
        } else {
            0
        };
        out.extend([0, d1, low[i], low[i], mid[i], high[i]]);
    }
    out
}

/// Raw PWV5 colour detail body: one 2-byte big-endian word per column.
#[allow(clippy::needless_range_loop)]
fn color_detail(wave: &Wave) -> Vec<u8> {
    let columns = wave.columns();
    if columns == 0 {
        return Vec::new();
    }
    let mut amp_per_column = vec![0i32; columns];
    let mut max_amp = 0i32;
    for c in 0..columns {
        let (low, mid, high) = bands(wave, c);
        let amp = low.max(mid).max(high) as i32;
        amp_per_column[c] = amp;
        max_amp = max_amp.max(amp);
    }
    if max_amp == 0 {
        let mut out = vec![0u8; columns * 2];
        for c in 0..columns {
            out[c * 2] = 0xff;
            out[c * 2 + 1] = 0x80;
        }
        return out;
    }
    let mut out = vec![0u8; columns * 2];
    for c in 0..columns {
        let (low, mid, high) = bands(wave, c);
        let ratio = (low as f64 + mid as f64 + high as f64) / 127.0;
        let height = ((ratio * ratio * 16.1).min(31.0)) as u8;
        let band_max = low.max(mid).max(high);
        let (mut r, mut g, mut b) = (0u8, 0u8, 0u8);
        if band_max > 0 {
            r = (low as u16 * 7 / band_max as u16) as u8;
            g = (mid as u16 * 7 / band_max as u16) as u8;
            b = (high as u16 * 7 / band_max as u16) as u8;
        }
        if r == 0 && g == 0 && b == 0 && height == 0 {
            r = 7;
        }
        let word = (u16::from(r & 7) << 13)
            | (u16::from(g & 7) << 10)
            | (u16::from(b & 7) << 7)
            | (u16::from(height & 0x1f) << 2);
        out[c * 2] = (word >> 8) as u8;
        out[c * 2 + 1] = (word & 0xff) as u8;
    }
    // Pre/post-roll: silent columns outside the first/last audible one.
    let mut first_audio = columns;
    let mut last_audio = columns;
    for c in 0..columns {
        if amp_per_column[c] as f64 / max_amp as f64 >= 0.01 {
            first_audio = c;
            break;
        }
    }
    for c in (0..columns).rev() {
        if amp_per_column[c] as f64 / max_amp as f64 >= 0.01 {
            last_audio = c;
            break;
        }
    }
    if first_audio < columns {
        for i in 0..first_audio {
            out[i * 2] = 0xff;
            out[i * 2 + 1] = 0x80;
        }
        for i in (last_audio + 1)..columns {
            out[i * 2] = 0xff;
            out[i * 2 + 1] = 0x80;
        }
    }
    out
}

/// One of the three-band tags of an ANLZ0000.2EX (PWV6 / PWV7 / PWVC).
fn three_band_tag(tag: &str, wave: &Wave) -> Option<Vec<u8>> {
    if wave.columns() == 0 {
        return None;
    }
    match tag {
        "PWV7" => Some(anlz_tag_bytes(tag, 3, &three_band_body(wave))),
        "PWV6" => Some(anlz_tag_bytes(tag, 3, &three_band_preview(wave))),
        "PWVC" => Some(anlz_tag_bytes(tag, 0, &[0, 111, 0, 147, 1, 167])),
        _ => None,
    }
}

/// Raw PWV7 body: three bytes a column, each within 127.
fn three_band_body(wave: &Wave) -> Vec<u8> {
    wave.bands
        .iter()
        .take(wave.columns() * 3)
        .map(|&b| b.min(127))
        .collect()
}

/// Raw PWV6 body: 1200 columns of three bytes, scaled to a mean of 19.5.
#[allow(clippy::needless_range_loop)]
fn three_band_preview(wave: &Wave) -> Vec<u8> {
    let columns = wave.columns();
    if columns == 0 {
        return Vec::new();
    }
    const BUCKETS: usize = 1200;
    let mut means = [[0f64; BUCKETS]; 3];
    let mut totals = [0f64; 3];
    for i in 0..BUCKETS {
        let a = i * columns / BUCKETS;
        let b = ((i + 1) * columns / BUCKETS).max(a + 1).min(columns);
        for band in 0..3 {
            let sum: usize = (a..b).map(|c| wave.bands[c * 3 + band] as usize).sum();
            means[band][i] = sum as f64 / (b - a) as f64;
            totals[band] += means[band][i];
        }
    }
    let mut out = vec![0u8; BUCKETS * 3];
    for band in 0..3 {
        if totals[band] > 0.0 {
            let scale = 19.5 * BUCKETS as f64 / totals[band];
            for i in 0..BUCKETS {
                out[i * 3 + band] = (means[band][i] * scale).min(127.0) as u8;
            }
        }
    }
    out
}

/// A tag as it stands in an ANLZ file: the four letters, the header's length,
/// the tag's length, the header's own fields and the entries.
fn anlz_tag_bytes(four_cc: &str, entry_size: usize, body: &[u8]) -> Vec<u8> {
    let len_header: u32 = match four_cc {
        "PWV6" => 20,
        "PWVC" => 14,
        _ => 24,
    };
    let len_tag = len_header as usize + body.len();
    let num_entries = body.len().checked_div(entry_size).unwrap_or(0);
    let mut out = Vec::with_capacity(len_tag);
    for b in four_cc.bytes().take(4) {
        out.push(b);
    }
    while out.len() < 4 {
        out.push(0);
    }
    out.extend(len_header.to_be_bytes());
    out.extend((len_tag as u32).to_be_bytes());
    match four_cc {
        "PWV5" => {
            out.extend((entry_size as u32).to_be_bytes());
            out.extend((num_entries as u32).to_be_bytes());
            out.extend(0x0096_0305u32.to_be_bytes());
        }
        "PWV4" => {
            out.extend((entry_size as u32).to_be_bytes());
            out.extend((num_entries as u32).to_be_bytes());
            out.extend(0u32.to_be_bytes());
        }
        "PWV7" => {
            out.extend((entry_size as u32).to_be_bytes());
            out.extend((num_entries as u32).to_be_bytes());
            out.extend(0x0096_0000u32.to_be_bytes());
        }
        "PWV6" => {
            out.extend((entry_size as u32).to_be_bytes());
            out.extend((num_entries as u32).to_be_bytes());
        }
        "PWVC" => {
            out.extend(0u16.to_be_bytes());
        }
        _ => {
            out.extend((entry_size as u32).to_be_bytes());
            out.extend((num_entries as u32).to_be_bytes());
        }
    }
    out.extend(body);
    out
}

/// A tag as a rekordbox answers 0x2c04 with it: its length rounded up to a
/// multiple of four, little-endian, the tag, and zeros up to that length.
fn tag_blob(tag: &[u8]) -> Vec<u8> {
    let padded = (tag.len() + 3) & !3;
    let mut out = Vec::with_capacity(4 + padded);
    out.extend((padded as u32).to_le_bytes());
    out.extend(tag);
    out.extend(vec![0u8; padded - tag.len()]);
    out
}

/// Peak heights for `buckets` columns, normalised to the track peak.
#[allow(clippy::needless_range_loop)]
fn heights(wave: &Wave, buckets: usize, max_height: u8) -> Vec<u8> {
    let mut result = vec![0u8; buckets];
    let columns = wave.columns();
    if columns == 0 || buckets == 0 {
        return result;
    }
    let mut peaks = vec![0i32; buckets];
    let mut global_max = 0i32;
    for i in 0..buckets {
        let a = i * columns / buckets;
        let b = (i + 1) * columns / buckets;
        if a >= columns {
            continue;
        }
        let end = b.max(a + 1).min(columns);
        let mut peak = 0i32;
        for c in a..end {
            let (low, mid, high) = bands(wave, c);
            peak = peak.max(low as i32).max(mid as i32).max(high as i32);
        }
        peaks[i] = peak;
        global_max = global_max.max(peak);
    }
    if global_max == 0 {
        return result;
    }
    for i in 0..buckets {
        if peaks[i] > 0 {
            let norm = peaks[i] as f64 / global_max as f64;
            let mut scaled = norm.powf(2.3) * max_height as f64;
            if scaled > max_height as f64 {
                scaled = max_height as f64;
            }
            let mut height = scaled as u8;
            if height == 0 {
                height = 1;
            }
            result[i] = height;
        }
    }
    result
}

/// Resamples one band into `buckets` columns, taking the peak of each bucket.
#[allow(clippy::needless_range_loop)]
fn resample_band(wave: &Wave, band: usize, buckets: usize) -> Vec<u8> {
    let mut result = vec![0u8; buckets];
    let columns = wave.columns();
    if columns == 0 || buckets == 0 {
        return result;
    }
    for i in 0..buckets {
        let a = i * columns / buckets;
        let b = (i + 1) * columns / buckets;
        if a >= columns {
            continue;
        }
        let end = b.max(a + 1).min(columns);
        let mut peak = 0u8;
        for c in a..end {
            peak = peak.max(wave.bands[c * 3 + band]);
        }
        result[i] = peak;
    }
    result
}

// MARK: - tests

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Library {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fixture.cdb");
        let catalog = cdb::Catalog::open(std::path::Path::new(path)).unwrap();
        Library::from_catalog("fixture", &catalog, Arc::new(MemorySource::empty())).unwrap()
    }

    fn req(kind: u16, args: &[u32]) -> Message {
        Message {
            args: args.iter().map(|&a| Field::number(a)).collect(),
            txid: 1,
            kind,
        }
    }

    #[test]
    fn ids_are_deterministic_and_keyed_by_uuid() {
        let lib = fixture();
        // The same library twice gives the same ids.
        let ids: Vec<u32> = lib.tracks().iter().map(|t| t.id).collect();
        let ids2: Vec<u32> = fixture().tracks().iter().map(|t| t.id).collect();
        assert_eq!(ids, ids2);
        assert_eq!(ids.len(), 3);
        assert!(ids.iter().all(|&i| i != 0 && i < 0x8000_0000));
    }

    #[test]
    fn key_round_trips() {
        assert_eq!(key_id("7A"), 13);
        assert_eq!(key_id("12B"), 24);
        assert_eq!(key_id("1A"), 1);
        assert_eq!(key_id("nope"), 0);
        assert_eq!(camelot_name(13), "7A");
        assert_eq!(camelot_name(24), "12B");
        assert_eq!(camelot_name(0), "");
        assert_eq!(key_neighbors(13, 0), [13]);
        assert_eq!(key_neighbors(13, 1), [13, 14]);
        assert_eq!(key_neighbors(13, 2).len(), 4);
    }

    #[test]
    fn the_root_menu_names_the_tabs() {
        let lib = fixture();
        let root = lib.root();
        assert_eq!(root.len(), 8);
        assert_eq!(root[0].label, "\u{fffa}ARTIST\u{fffb}");
        assert_eq!(root[0].item_type, 0x81);
        assert_eq!(root[4].label, "\u{fffa}PLAYLIST\u{fffb}");
    }

    #[test]
    fn tracks_and_metadata_round_trip_through_the_model() {
        let lib = fixture();
        assert_eq!(lib.tracks().len(), 3);
        let by_title: BTreeMap<&str, &Track> =
            lib.tracks().iter().map(|t| (t.title.as_str(), t)).collect();
        let rapture = by_title["The Rapture - Sister Saviour (Blackstrobe Remix)"];
        assert_eq!(rapture.key, "7A");
        assert_eq!(rapture.tempo, 11702);
        assert_eq!(rapture.duration, 425);
        assert_eq!(rapture.file_ext, "mp3");
        assert!(lib.nfs_path(rapture.id).starts_with("/Contents/"));
        assert!(lib.artwork(rapture.id).is_some());
        assert_eq!(lib.beats(rapture.id).len(), 830);
        assert_eq!(lib.cues(rapture.id).len(), 4);
        assert_eq!(lib.wave(rapture.id).unwrap().columns(), 63823);
    }

    #[test]
    fn the_all_tracks_menu_lists_every_track() {
        let lib = fixture();
        let menu = lib.menu(&req(msg::ALL_TRACKS, &[0])).unwrap();
        assert_eq!(menu.len(), 3);
        assert_eq!(menu[0].item_type, 0x04);
        assert_eq!(menu[0].number4, 11702); // tempo
    }

    #[test]
    fn the_artist_menu_deduplicates_names() {
        let lib = fixture();
        let menu = lib.menu(&req(msg::ARTIST_MENU, &[0])).unwrap();
        // "Various Artists" and "Spinal Tap".
        assert_eq!(menu.len(), 2);
        assert!(menu.iter().all(|i| i.item_type == 0x07));
    }

    #[test]
    fn playlists_hold_their_tracks_in_order() {
        let lib = fixture();
        let jazz = lib
            .playlists()
            .iter()
            .find(|p| p.name == "Jazz Odyssey")
            .unwrap();
        assert!(!jazz.is_folder);
        assert_eq!(jazz.track_ids.len(), 2);
        let menu = lib.menu(&req(msg::PLAYLIST, &[0, 0, jazz.id, 0])).unwrap();
        assert_eq!(menu.len(), 2);
        assert_eq!(menu[0].position, 1);
        assert_eq!(menu[1].position, 2);
    }

    #[test]
    fn the_beat_grid_blob_matches_the_wire_layout() {
        let beats = [
            Beat {
                beat_in_bar: 1,
                tempo_x100: 11702,
                time_ms: 140,
            },
            Beat {
                beat_in_bar: 2,
                tempo_x100: 11702,
                time_ms: 653,
            },
        ];
        let blob = beat_grid_blob(&beats);
        assert_eq!(blob.len(), 20 + 32);
        assert_eq!(&blob[0..4], &0x0008_0000u32.to_le_bytes());
        assert_eq!(&blob[4..8], &2u32.to_le_bytes());
        assert_eq!(&blob[8..12], &32u32.to_le_bytes());
        assert_eq!(&blob[20..22], &1u16.to_le_bytes()); // beat-in-bar
        assert_eq!(&blob[22..24], &11702u16.to_le_bytes());
        assert_eq!(&blob[24..28], &140u32.to_le_bytes());
        assert_eq!(&blob[28..36], &[0xff; 8]);
        assert_eq!(&blob[36..38], &2u16.to_le_bytes());
        assert_eq!(&blob[38..40], &11702u16.to_le_bytes());
        assert_eq!(&blob[40..44], &653u32.to_le_bytes());
    }

    #[test]
    fn the_extended_cue_record_matches_the_layout() {
        let cue = Cue {
            slot: 1,
            time_ms: 142,
            loop_end_ms: None,
            color: Some([255, 0, 23]),
        };
        let e = extended_cue_record(&cue);
        assert_eq!(&e[0..4], &124u32.to_le_bytes());
        assert_eq!(e[0x04], 1);
        assert_eq!(e[0x06], 1);
        assert_eq!(&e[0x0c..0x10], &142u32.to_le_bytes());
        assert_eq!(&e[0x10..0x14], &0xffff_ffffu32.to_le_bytes());
        assert_eq!(&e[0x34..0x38], &0x56u32.to_le_bytes());
        assert_eq!(&e[0x4f..0x52], &[255, 0, 23]);
    }

    #[test]
    fn the_metadata_menu_is_sixteen_rows() {
        let lib = fixture();
        let rapture = lib
            .tracks()
            .iter()
            .find(|t| t.title.contains("Sister Saviour"))
            .unwrap();
        let meta = lib.metadata(rapture);
        assert_eq!(meta.len(), 16);
        assert_eq!(meta[0].label, rapture.title);
        assert_eq!(meta[0].item_type, 0x04);
        assert_eq!(meta[1].label, rapture.artist);
        assert_eq!(meta[2].label, rapture.album);
        assert_eq!(meta[5].label, "7A");
    }

    #[test]
    fn the_track_info_menu_carries_the_nfs_path() {
        let lib = fixture();
        let rapture = lib
            .tracks()
            .iter()
            .find(|t| t.title.contains("Sister Saviour"))
            .unwrap();
        let info = lib.track_info(rapture);
        assert_eq!(info.len(), 7);
        let path_row = info.iter().find(|i| i.item_type == 0x00).unwrap();
        assert_eq!(path_row.label, lib.nfs_path(rapture.id));
        assert_eq!(path_row.number, rapture.file_size as u32);
    }

    #[test]
    fn search_finds_an_artist_by_name() {
        let lib = fixture();
        let msg = Message {
            args: vec![Field::string("spinal".into())],
            txid: 1,
            kind: msg::SEARCH,
        };
        let items = lib.search(&msg);
        assert!(!items.is_empty());
        assert!(items.iter().any(|i| i.label == "Spinal Tap"));
    }

    #[test]
    fn an_unknown_request_is_unknown() {
        let lib = fixture();
        assert_eq!(lib.handle(&req(0x9999, &[0])), Reply::Unknown);
    }

    #[test]
    fn memory_and_dir_sources_serve_ranges_without_reading_whole_files() {
        let mut memory = BTreeMap::new();
        memory.insert("/a.mp3".to_string(), b"0123456789".to_vec());
        let mem = MemorySource::new(memory);
        assert_eq!(mem.size("/a.mp3"), Some(10));
        assert_eq!(mem.read("/a.mp3", 3, 4).unwrap(), b"3456");
        assert!(mem.read("/missing", 0, 1).is_err());

        // A directory source reports its size from metadata and reads a
        // range from disk.
        let file = std::env::temp_dir().join(format!(
            "prodjlink-dir-source-{}-{:x}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&file, b"0123456789").unwrap();
        let mut paths = BTreeMap::new();
        paths.insert("/a.mp3".to_string(), file.clone());
        let dirsrc = DirSource::new(paths);
        assert_eq!(dirsrc.size("/a.mp3"), Some(10));
        assert_eq!(dirsrc.read("/a.mp3", 2, 5).unwrap(), b"23456");
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn the_waveform_preview_is_nine_hundred_and_four_bytes() {
        let lib = fixture();
        let rapture = lib
            .tracks()
            .iter()
            .find(|t| t.title.contains("Sister Saviour"))
            .unwrap();
        let wave = lib.wave(rapture.id).unwrap();
        assert_eq!(rekordbox_preview(wave).len(), 904);
        let detail = rekordbox_detail(wave);
        assert_eq!(&detail[0..4], &(detail.len() as u32 - 20).to_le_bytes());
    }
}
