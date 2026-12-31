//! Reading a rekordbox `master.db`: the SQLCipher decryption, the SQLite
//! b-tree walk, and the queries the library needs, done in Rust instead of
//! SQL. A port of L1NK's `masterdb` package.

pub mod cipher;
pub mod sqlite;

use sqlite::{Table, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

/// The path of `master.db` inside a rekordbox library folder.
pub const DEFAULT_PATH: &str = "Library/Pioneer/rekordbox/master.db";
/// The path of the analysis/artwork share next to it.
pub const DEFAULT_SHARE: &str = "Library/Pioneer/rekordbox/share";
/// A playlist or folder whose parent is the library root.
pub const ROOT_ID: u32 = 0;
/// The SQLCipher 4 passphrase every rekordbox installation shares.
pub const KEY: &str = cipher::KEY;
const ITERATIONS: u32 = 256000;

/// A playlist's kind.
pub mod attribute {
    pub const PLAYLIST: i64 = 0;
    pub const FOLDER: i64 = 1;
    pub const SMART: i64 = 4;
}

fn bad(text: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text.into())
}

/// An id-named row (artist, album, genre, key, label…).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Named {
    pub id: u32,
    pub name: String,
}

/// One row of `djmdContent`, joined to its named columns.
#[derive(Debug, Clone, Default)]
pub struct Track {
    pub album: Named,
    pub analysis_data_path: String,
    pub artist: Named,
    pub bpm: i64,
    pub bit_rate: i64,
    pub color_id: u32,
    pub comment: String,
    pub created_at: String,
    pub date_created: String,
    pub file_size: i64,
    pub file_type: i64,
    pub folder_path: String,
    pub genre: Named,
    pub id: u32,
    pub image_path: String,
    pub key: Named,
    pub label: Named,
    pub length: i64,
    pub original_artist: Named,
    pub play_count: i64,
    pub rating: i64,
    pub release_year: i64,
    pub remixer: Named,
    pub sample_rate: i64,
    pub title: String,
    pub track_no: i64,
}

/// The three analysis files a track keeps, by extension.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnalysisFiles {
    pub dat: String,
    pub ext: String,
    pub two_ex: String,
}

impl Track {
    /// The analysis files of a track, joined onto the share folder.
    pub fn analysis_files(&self, share: &str) -> Option<AnalysisFiles> {
        if self.analysis_data_path.is_empty() {
            return None;
        }
        let dat = std::path::Path::new(share).join(&self.analysis_data_path);
        let dat = dat.to_string_lossy().into_owned();
        let base = std::path::Path::new(&dat)
            .extension()
            .map(|e| dat[..dat.len() - e.len() - 1].to_string())
            .unwrap_or_else(|| dat.clone());
        Some(AnalysisFiles {
            ext: format!("{base}.EXT"),
            two_ex: format!("{base}.2EX"),
            dat,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Category {
    pub class: i64,
    pub disable: i64,
    pub id: u32,
    pub name: String,
    pub seq: i64,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    pub attribute: i64,
    pub id: u32,
    pub name: String,
    pub parent_id: u32,
    pub seq: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Color {
    pub comment: String,
    pub id: u32,
    pub sort_key: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Playlist {
    pub attribute: i64,
    pub id: u32,
    pub name: String,
    pub parent_id: u32,
    pub seq: i64,
    pub smart_list: String,
}

#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub content_id: u32,
    pub playlist_id: u32,
    pub track_no: i64,
}

#[derive(Debug, Clone)]
pub struct Cue {
    pub active_loop: i64,
    pub color: i64,
    pub color_table_index: i64,
    pub comment: String,
    pub content_id: u32,
    pub id: u32,
    pub in_frame: i64,
    pub in_mpeg_abs: i64,
    pub in_mpeg_frame: i64,
    pub in_msec: i64,
    pub kind: i64,
    pub out_frame: i64,
    pub out_mpeg_abs: i64,
    pub out_mpeg_frame: i64,
    pub out_msec: i64,
}

impl Default for Cue {
    /// A cue that is not a loop: `out_msec` is -1, as rekordbox stores it.
    fn default() -> Cue {
        Cue {
            active_loop: 0,
            color: 0,
            color_table_index: 0,
            comment: String::new(),
            content_id: 0,
            id: 0,
            in_frame: 0,
            in_mpeg_abs: 0,
            in_mpeg_frame: 0,
            in_msec: 0,
            kind: 0,
            out_frame: 0,
            out_mpeg_abs: 0,
            out_mpeg_frame: 0,
            out_msec: -1,
        }
    }
}

/// A decrypted database, opened read-only.
pub struct Database {
    db: sqlite::Database,
}

impl Database {
    /// Open, decrypt and parse the database at `path`, plus its `-wal`.
    pub fn open(path: &str) -> io::Result<Database> {
        Self::open_with(path, KEY, ITERATIONS)
    }

    /// The same, with a passphrase and round count for tests.
    pub fn open_with(path: &str, passphrase: &str, rounds: u32) -> io::Result<Database> {
        let db = std::fs::read(path)?;
        let wal = std::fs::read(format!("{path}-wal")).unwrap_or_default();
        let plain = cipher::decrypt_file(&db, &wal, passphrase, rounds)?;
        Self::open_bytes(&plain)
    }

    /// Parse an already-decrypted database.
    pub fn open_bytes(plain: &[u8]) -> io::Result<Database> {
        Ok(Database {
            db: sqlite::Database::open(plain)?,
        })
    }

    fn table(&self, name: &str) -> io::Result<Table> {
        self.db.table(name)
    }

    /// A column's text, empty for NULL.
    fn text<'a>(t: &'a Table, row: &'a [Value], name: &str) -> String {
        t.get(row, name)
            .and_then(Value::as_text)
            .unwrap_or("")
            .to_string()
    }

    /// A column's number, 0 for NULL; text that holds a number is read.
    fn number(t: &Table, row: &[Value], name: &str) -> i64 {
        match t.get(row, name) {
            Some(Value::Int(i)) => *i,
            Some(Value::Real(r)) => *r as i64,
            Some(Value::Text(s)) => s.trim().parse().unwrap_or(0),
            _ => 0,
        }
    }

    fn id(t: &Table, row: &[Value], name: &str) -> u32 {
        match t.get(row, name) {
            Some(Value::Int(i)) => *i as u32,
            Some(Value::Text(s)) => parse_id(s),
            _ => 0,
        }
    }

    /// A named table (djmdArtist, djmdAlbum…) as id → name, deleted rows out.
    fn named_map(&self, table: &str, name_col: &str) -> io::Result<BTreeMap<u32, String>> {
        let t = self.table(table)?;
        let mut map = BTreeMap::new();
        for row in &t.rows {
            if !not_deleted(&t, row) {
                continue;
            }
            map.insert(Self::id(&t, row, "ID"), Self::text(&t, row, name_col));
        }
        Ok(map)
    }

    fn track_row(
        t: &Table,
        row: &[Value],
        artist: &BTreeMap<u32, String>,
        album: &BTreeMap<u32, String>,
        genre: &BTreeMap<u32, String>,
        key: &BTreeMap<u32, String>,
        label: &BTreeMap<u32, String>,
    ) -> Track {
        let named = |id: u32, map: &BTreeMap<u32, String>| Named {
            id,
            name: map.get(&id).cloned().unwrap_or_default(),
        };
        let artist_id = Self::id(t, row, "ArtistID");
        let album_id = Self::id(t, row, "AlbumID");
        let genre_id = Self::id(t, row, "GenreID");
        let key_id = Self::id(t, row, "KeyID");
        let label_id = Self::id(t, row, "LabelID");
        let remixer_id = Self::id(t, row, "RemixerID");
        let original_id = Self::id(t, row, "OrgArtistID");
        Track {
            album: named(album_id, album),
            analysis_data_path: Self::text(t, row, "AnalysisDataPath"),
            artist: named(artist_id, artist),
            bpm: Self::number(t, row, "BPM"),
            bit_rate: Self::number(t, row, "BitRate"),
            color_id: Self::id(t, row, "ColorID"),
            comment: Self::text(t, row, "Commnt"),
            created_at: Self::text(t, row, "created_at"),
            date_created: Self::text(t, row, "DateCreated"),
            file_size: Self::number(t, row, "FileSize"),
            file_type: Self::number(t, row, "FileType"),
            folder_path: Self::text(t, row, "FolderPath"),
            genre: named(genre_id, genre),
            id: Self::id(t, row, "ID"),
            image_path: Self::text(t, row, "ImagePath"),
            key: named(key_id, key),
            label: named(label_id, label),
            length: Self::number(t, row, "Length"),
            original_artist: named(original_id, artist),
            play_count: Self::number(t, row, "DJPlayCount"),
            rating: Self::number(t, row, "Rating"),
            release_year: Self::number(t, row, "ReleaseYear"),
            remixer: named(remixer_id, artist),
            sample_rate: Self::number(t, row, "SampleRate"),
            title: Self::text(t, row, "Title"),
            track_no: Self::number(t, row, "TrackNo"),
        }
    }

    pub fn tracks(&self) -> io::Result<Vec<Track>> {
        let content = self.table("djmdContent")?;
        let artist = self.named_map("djmdArtist", "Name")?;
        let album = self.named_map("djmdAlbum", "Name")?;
        let genre = self.named_map("djmdGenre", "Name")?;
        let key = self.named_map("djmdKey", "ScaleName")?;
        let label = self.named_map("djmdLabel", "Name")?;
        let mut out = Vec::new();
        for row in &content.rows {
            if !not_deleted(&content, row) {
                continue;
            }
            out.push(Self::track_row(
                &content, row, &artist, &album, &genre, &key, &label,
            ));
        }
        out.sort_by_key(|t| t.id);
        Ok(out)
    }

    pub fn playlists(&self) -> io::Result<Vec<Playlist>> {
        let t = self.table("djmdPlaylist")?;
        let mut out = Vec::new();
        for row in &t.rows {
            if !not_deleted(&t, row) {
                continue;
            }
            out.push(Playlist {
                id: Self::id(&t, row, "ID"),
                parent_id: Self::id(&t, row, "ParentID"),
                name: Self::text(&t, row, "Name"),
                seq: Self::number(&t, row, "Seq"),
                attribute: Self::number(&t, row, "Attribute"),
                smart_list: Self::text(&t, row, "SmartList"),
            });
        }
        out.sort_by_key(|p| (p.parent_id, p.seq, p.id));
        Ok(out)
    }

    pub fn entries(&self, playlist_id: u32) -> io::Result<Vec<Entry>> {
        let songs = self.table("djmdSongPlaylist")?;
        let content = self.table("djmdContent")?;
        let live: BTreeSet<u32> = content
            .rows
            .iter()
            .filter(|row| not_deleted(&content, row))
            .map(|row| Self::id(&content, row, "ID"))
            .collect();
        let mut out = Vec::new();
        for row in &songs.rows {
            if !not_deleted(&songs, row) || Self::id(&songs, row, "PlaylistID") != playlist_id {
                continue;
            }
            let content_id = Self::id(&songs, row, "ContentID");
            if !live.contains(&content_id) {
                continue;
            }
            out.push((
                Self::id(&songs, row, "ID"),
                Entry {
                    content_id,
                    playlist_id,
                    track_no: Self::number(&songs, row, "TrackNo"),
                },
            ));
        }
        out.sort_by_key(|(own, e)| (e.track_no, *own));
        Ok(out.into_iter().map(|(_, e)| e).collect())
    }

    pub fn categories(&self) -> io::Result<Vec<Category>> {
        let cats = self.table("djmdCategory")?;
        let items = self.table("djmdMenuItems")?;
        let live: BTreeMap<u32, (i64, String)> = items
            .rows
            .iter()
            .filter(|row| not_deleted(&items, row))
            .map(|row| {
                (
                    Self::id(&items, row, "ID"),
                    (
                        Self::number(&items, row, "Class"),
                        Self::text(&items, row, "Name"),
                    ),
                )
            })
            .collect();
        let mut out = Vec::new();
        for row in &cats.rows {
            if !not_deleted(&cats, row) {
                continue;
            }
            let (class, name) = live
                .get(&Self::id(&cats, row, "MenuItemID"))
                .cloned()
                .unwrap_or((0, String::new()));
            out.push(Category {
                id: Self::id(&cats, row, "ID"),
                seq: Self::number(&cats, row, "Seq"),
                disable: Self::number(&cats, row, "Disable"),
                class,
                name,
            });
        }
        out.sort_by_key(|c| (c.seq, c.id));
        Ok(out)
    }

    pub fn histories(&self) -> io::Result<Vec<History>> {
        let t = self.table("djmdHistory")?;
        let mut out = Vec::new();
        for row in &t.rows {
            if !not_deleted(&t, row) {
                continue;
            }
            out.push(History {
                id: Self::id(&t, row, "ID"),
                parent_id: Self::id(&t, row, "ParentID"),
                name: Self::text(&t, row, "Name"),
                seq: Self::number(&t, row, "Seq"),
                attribute: Self::number(&t, row, "Attribute"),
            });
        }
        out.sort_by_key(|h| (h.seq, h.id));
        Ok(out)
    }

    pub fn history_entries(&self, history_id: u32) -> io::Result<Vec<Entry>> {
        let songs = self.table("djmdSongHistory")?;
        let content = self.table("djmdContent")?;
        let live: BTreeSet<u32> = content
            .rows
            .iter()
            .filter(|row| not_deleted(&content, row))
            .map(|row| Self::id(&content, row, "ID"))
            .collect();
        let mut out = Vec::new();
        for row in &songs.rows {
            if !not_deleted(&songs, row) || Self::id(&songs, row, "HistoryID") != history_id {
                continue;
            }
            let content_id = Self::id(&songs, row, "ContentID");
            if !live.contains(&content_id) {
                continue;
            }
            out.push((
                Self::id(&songs, row, "ID"),
                Entry {
                    content_id,
                    playlist_id: history_id,
                    track_no: Self::number(&songs, row, "TrackNo"),
                },
            ));
        }
        out.sort_by_key(|(own, e)| (e.track_no, *own));
        Ok(out.into_iter().map(|(_, e)| e).collect())
    }

    pub fn colors(&self) -> io::Result<Vec<Color>> {
        let t = self.table("djmdColor")?;
        let mut out = Vec::new();
        for row in &t.rows {
            if !not_deleted(&t, row) {
                continue;
            }
            out.push(Color {
                id: Self::id(&t, row, "ID"),
                comment: Self::text(&t, row, "Commnt"),
                sort_key: Self::number(&t, row, "SortKey"),
            });
        }
        out.sort_by_key(|c| (c.sort_key, c.id));
        Ok(out)
    }

    pub fn all(&self, table: &str) -> io::Result<Vec<Named>> {
        let name_col = match table {
            "djmdAlbum" | "djmdArtist" => "Name",
            other => return Err(bad(format!("masterdb: no names in {other}"))),
        };
        let t = self.table(table)?;
        let mut out = Vec::new();
        for row in &t.rows {
            if !not_deleted(&t, row) {
                continue;
            }
            out.push(Named {
                id: Self::id(&t, row, "ID"),
                name: Self::text(&t, row, name_col),
            });
        }
        Ok(out)
    }

    pub fn image_path(&self, table: &str, id: u32) -> io::Result<String> {
        if !matches!(table, "djmdAlbum" | "djmdArtist" | "djmdContent") {
            return Err(bad(format!("masterdb: no images in {table}")));
        }
        let t = self.table(table)?;
        for row in &t.rows {
            if not_deleted(&t, row) && Self::id(&t, row, "ID") == id {
                return Ok(Self::text(&t, row, "ImagePath"));
            }
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "masterdb: not found",
        ))
    }

    pub fn all_cues(&self, track_id: u32) -> io::Result<Vec<Cue>> {
        let t = self.table("djmdCue")?;
        let mut out = Vec::new();
        for row in &t.rows {
            if !not_deleted(&t, row) || Self::id(&t, row, "ContentID") != track_id {
                continue;
            }
            let out_msec = match t.get(row, "OutMsec") {
                Some(Value::Null) | None => -1,
                _ => Self::number(&t, row, "OutMsec"),
            };
            let id = Self::id(&t, row, "ID");
            out.push((
                id,
                Cue {
                    active_loop: Self::number(&t, row, "ActiveLoop"),
                    color: Self::number(&t, row, "Color"),
                    color_table_index: Self::number(&t, row, "ColorTableIndex"),
                    comment: Self::text(&t, row, "Comment"),
                    content_id: track_id,
                    id,
                    in_frame: Self::number(&t, row, "InFrame"),
                    in_mpeg_abs: Self::number(&t, row, "InMpegAbs"),
                    in_mpeg_frame: Self::number(&t, row, "InMpegFrame"),
                    in_msec: Self::number(&t, row, "InMsec"),
                    kind: Self::number(&t, row, "Kind"),
                    out_frame: Self::number(&t, row, "OutFrame"),
                    out_mpeg_abs: Self::number(&t, row, "OutMpegAbs"),
                    out_mpeg_frame: Self::number(&t, row, "OutMpegFrame"),
                    out_msec,
                },
            ));
        }
        out.sort_by_key(|(id, c)| (c.kind, c.in_msec, *id));
        Ok(out.into_iter().map(|(_, c)| c).collect())
    }
}

/// A row is "not deleted" when its `rb_local_deleted` is NULL or 0.
fn not_deleted(t: &Table, row: &[Value]) -> bool {
    matches!(
        t.get(row, "rb_local_deleted"),
        None | Some(Value::Null) | Some(Value::Int(0))
    )
}

fn parse_id(s: &str) -> u32 {
    if s.is_empty() || s == "root" {
        ROOT_ID
    } else {
        s.parse().unwrap_or(ROOT_ID)
    }
}

/// The serving model of a rekordbox library: the [`crate::library::Library`]
/// a device serves, built from a `master.db` and its share folder (the
/// analysis, artwork and the audio each track's `FolderPath` points at).
/// Smart playlists are not served; regular playlists and folders are.
pub fn into_library(path: &str, share: &str) -> io::Result<crate::library::Library> {
    into_library_with(&Database::open(path)?, share)
}

/// The same, from an already-opened database.
pub fn into_library_with(db: &Database, share: &str) -> io::Result<crate::library::Library> {
    use crate::library::{self, DirSource, Library, Playlist, Track};
    use std::path::PathBuf;
    use std::sync::Arc;

    let tracks = db.tracks()?;
    let playlists = db.playlists()?;
    let colors = db.colors()?;

    let mut color_rank = BTreeMap::new();
    for c in &colors {
        color_rank.insert(c.id, color_rank_of(&c.comment));
    }

    let mut lib_tracks = Vec::new();
    let mut artwork = BTreeMap::new();
    let mut beats = BTreeMap::new();
    let mut cues = BTreeMap::new();
    let mut waves = BTreeMap::new();
    let mut paths = BTreeMap::new();
    let mut sizes = BTreeMap::new();

    for t in &tracks {
        let file_name = nfs_component(&file_base(&t.folder_path));
        // The audio, served over NFS at its library path, read from disk as
        // a deck asks.
        if let Ok(size) = std::fs::metadata(&t.folder_path).map(|m| m.len()) {
            let path = library::nfs_path(&t.artist.name, &file_name);
            paths.insert(path.clone(), PathBuf::from(&t.folder_path));
            sizes.insert(path, size);
        }
        // The cover art, served over the dbserver.
        if let Some(bytes) = read_artwork(db, share, t) {
            artwork.insert(t.id, ("image/jpeg".to_string(), bytes));
        }
        // The analysis, from the same ANLZ files the USB source reads.
        if let Some(afs) = t.analysis_files(share) {
            read_analysis_files(&afs, t.id, &mut beats, &mut cues, &mut waves);
        }
        lib_tracks.push(Track {
            id: t.id,
            title: t.title.clone(),
            artist: t.artist.name.clone(),
            album: t.album.name.clone(),
            genre: t.genre.name.clone(),
            label: t.label.name.clone(),
            comment: t.comment.clone(),
            duration: t.length.max(0) as u32,
            tempo: t.bpm.max(0) as u32,
            key: t.key.name.clone(),
            year: t.release_year.max(0) as u32,
            rating: t.rating.max(0) as u32,
            color: color_rank.get(&t.color_id).copied().unwrap_or(0),
            file_name,
            file_ext: extension_of(&t.folder_path),
            file_size: t.file_size.max(0) as u64,
            bitrate: t.bit_rate.max(0) as u32,
            date_added: date_of(&t.created_at).unwrap_or_else(|| t.date_created.clone()),
            remixer: t.remixer.name.clone(),
            original_artist: t.original_artist.name.clone(),
        });
    }

    let mut lib_playlists = Vec::new();
    for p in &playlists {
        if p.attribute == attribute::SMART {
            continue;
        }
        let is_folder = p.attribute == attribute::FOLDER;
        let track_ids = if is_folder {
            Vec::new()
        } else {
            db.entries(p.id)?.iter().map(|e| e.content_id).collect()
        };
        lib_playlists.push(Playlist {
            id: p.id,
            name: p.name.clone(),
            is_folder,
            parent_id: p.parent_id,
            position: p.seq.max(0) as u32,
            track_ids,
        });
    }

    Ok(Library::from_tracks(
        "rekordbox",
        lib_tracks,
        lib_playlists,
        artwork,
        beats,
        cues,
        waves,
        sizes,
        Arc::new(DirSource::new(paths)),
    ))
}

/// A file name's last component.
fn file_base(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// An ASCII-safe NFS path component, as [`crate::library`] writes them.
fn nfs_component(s: &str) -> String {
    s.chars()
        .filter(|&c| c.is_ascii())
        .map(|c| if c == '/' || c == '\\' { '_' } else { c })
        .collect()
}

/// Lowercase, no leading dot.
fn extension_of(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

/// A rekordbox colour name → its 1…8 id, 0 unknown.
fn color_rank_of(comment: &str) -> u32 {
    const NAMES: [&str; 8] = [
        "pink", "red", "orange", "yellow", "green", "aqua", "blue", "purple",
    ];
    let lower = comment.to_lowercase();
    NAMES
        .iter()
        .position(|n| *n == lower)
        .map_or(0, |i| i as u32 + 1)
}

/// The date part of a `YYYY-MM-DD …` timestamp, `None` otherwise.
fn date_of(created_at: &str) -> Option<String> {
    let b = created_at.as_bytes();
    (b.len() >= 10 && b[4] == b'-' && b[7] == b'-').then(|| created_at[..10].to_string())
}

/// The cover art: the medium thumbnail, else the full image, from the share.
fn read_artwork(db: &Database, share: &str, t: &Track) -> Option<Vec<u8>> {
    for (table, id) in [("djmdContent", t.id), ("djmdAlbum", t.album.id)] {
        let Ok(image) = db.image_path(table, id) else {
            continue;
        };
        if image.is_empty() {
            continue;
        }
        if let Some(bytes) = read_image(share, &image) {
            return Some(bytes);
        }
    }
    None
}

fn read_image(share: &str, image: &str) -> Option<Vec<u8>> {
    let ext = std::path::Path::new(image)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = if ext.is_empty() {
        image.to_string()
    } else {
        image[..image.len() - ext.len() - 1].to_string()
    };
    std::fs::read(std::path::Path::new(share).join(format!("{stem}_m.{ext}")))
        .or_else(|_| std::fs::read(std::path::Path::new(share).join(image)))
        .ok()
}

/// Read the three analysis files into the grid, cues and waveform model.
fn read_analysis_files(
    afs: &AnalysisFiles,
    id: u32,
    beats: &mut BTreeMap<u32, Vec<crate::library::Beat>>,
    cues: &mut BTreeMap<u32, Vec<crate::library::Cue>>,
    waves: &mut BTreeMap<u32, crate::library::Wave>,
) {
    for (path, extension) in [(&afs.dat, "DAT"), (&afs.ext, "EXT"), (&afs.two_ex, "2EX")] {
        let Ok(data) = std::fs::read(path) else {
            continue;
        };
        let Ok(file) = crate::source::anlz::read_with_extension(&data, extension) else {
            continue;
        };
        if !beats.contains_key(&id) && !file.beats().is_empty() {
            beats.insert(id, file.beats());
        }
        if !cues.contains_key(&id) && !file.cues().is_empty() {
            cues.insert(id, file.cues());
        }
        if let std::collections::btree_map::Entry::Vacant(e) = waves.entry(id) {
            if let Some(wave) = file.wave() {
                e.insert(wave);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plaintext SQLite library with the rekordbox schema (no SQLCipher),
    /// so the query layer can be exercised on any host.
    #[test]
    fn reads_a_rekordbox_library() {
        let db = Database::open_bytes(include_bytes!("../../tests/fixtures/rekordbox.db")).unwrap();
        let tracks = db.tracks().unwrap();
        assert_eq!(tracks.len(), 2); // the deleted track is out
        let go = &tracks[0];
        assert_eq!(go.title, "Go (Anfisa Letyago Remix)");
        assert_eq!(go.artist.name, "Moby");
        assert_eq!(go.album.name, "Go");
        assert_eq!(go.genre.name, "Techno");
        assert_eq!(go.key.name, "9A");
        assert_eq!(go.label.name, "Mute");
        assert_eq!(go.bpm, 12700);
        assert_eq!(go.length, 371);
        assert_eq!(go.folder_path, "/Contents/Moby/Go.flac");
        assert_eq!(go.track_no, 1);
        let files = go.analysis_files("/share").unwrap();
        assert_eq!(files.dat, "/share/PIONEER/USANL/101/101.DAT");
        assert_eq!(files.ext, "/share/PIONEER/USANL/101/101.EXT");
        assert_eq!(files.two_ex, "/share/PIONEER/USANL/101/101.2EX");

        let playlists = db.playlists().unwrap();
        assert_eq!(playlists.len(), 4);
        assert_eq!(playlists[0].name, "My Playlist");
        assert_eq!(playlists[1].name, "Folder");
        assert_eq!(playlists[1].attribute, attribute::FOLDER);
        assert_eq!(playlists[2].attribute, attribute::SMART);
        assert_eq!(playlists[3].name, "Nested");

        let entries = db.entries(1).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].content_id, 101);

        let cues = db.all_cues(101).unwrap();
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].kind, 0); // the memory cue, then the hot cue
        assert_eq!(cues[1].kind, 1);
        assert_eq!(cues[1].in_msec, 1000);

        let cats = db.categories().unwrap();
        assert_eq!(cats.len(), 1);
        assert_eq!(cats[0].name, "Track");
        assert_eq!(cats[0].class, 1);

        let colors = db.colors().unwrap();
        assert_eq!(colors.len(), 1);
        assert_eq!(colors[0].comment, "Red");

        assert_eq!(db.image_path("djmdAlbum", 1).unwrap(), "");
        assert!(db.image_path("djmdAlbum", 99).is_err());
    }

    #[test]
    fn builds_the_serving_model() {
        let db = Database::open_bytes(include_bytes!("../../tests/fixtures/rekordbox.db")).unwrap();
        let lib = into_library_with(&db, "/nonexistent").unwrap();
        assert_eq!(lib.tracks().len(), 2);
        let go = lib.track(101).unwrap();
        assert_eq!(go.title, "Go (Anfisa Letyago Remix)");
        assert_eq!(go.artist, "Moby");
        assert_eq!(go.album, "Go");
        assert_eq!(go.genre, "Techno");
        assert_eq!(go.key, "9A");
        assert_eq!(go.tempo, 12700);
        assert_eq!(go.duration, 371);
        assert_eq!(go.file_name, "Go.flac");
        assert_eq!(go.file_ext, "flac");
        // The playlists: the smart one is skipped, the folder is a folder.
        let playlists = lib.playlists();
        assert_eq!(playlists.len(), 3);
        let my = &playlists[0];
        assert_eq!(my.name, "My Playlist");
        assert_eq!(my.track_ids, [101, 102]);
        let folder = playlists.iter().find(|p| p.is_folder).unwrap();
        assert_eq!(folder.name, "Folder");
        // No audio or analysis files exist on disk for the fixture.
        assert!(lib.files().next().is_none());
        assert!(lib.beats(101).is_empty());
    }
}
