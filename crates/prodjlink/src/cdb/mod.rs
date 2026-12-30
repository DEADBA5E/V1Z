//! The deadcatalog `.cdb` reader.
//!
//! A `.cdb` is deadcatalog's SQLite database — the library deadbea7 writes a
//! device's whole collection into (tracks, playlists, analysis, artwork, and
//! the rekordbox export files a CDJ browses). This module reads one with the
//! pure-Rust [`sqlite`] reader and turns it into the values a serving device
//! works with. It reads schema 1 as deadcatalog lays it out; it never writes.
//!
//! This is the CDB half of L1NK's `cdbsource`/`library` pair, the reading
//! L1NK does through DEADBA5E/CDB re-done std-only, ported from DEADCA7's
//! Swift reference parser (deadca7-macos/Sources/Cdb).

pub mod sqlite;

use std::collections::BTreeMap;
use std::path::Path;

use sqlite::{Database, Table, Value};

pub use sqlite::Error;

/// A cdb read error: the underlying SQLite reader's error.
pub type Result<T> = std::result::Result<T, Error>;

/// A canonical track: one `tracks` row, the identity playlists point at.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub uuid: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Tempo in BPM × 100 (`11702` = 117.02 BPM).
    pub tempo: i64,
    /// The Camelot key (`8A`, `3B`, …), as the deck reports it.
    pub key: String,
    /// Length in seconds.
    pub duration: i64,
    pub genre: String,
    pub year: i64,
    /// The record label, as the catalog stores it.
    pub label: String,
    pub comment: String,
    pub rating: i64,
    /// The colour name (`Red`, `Green`, …) or empty.
    pub color: String,
    pub date_added: String,
    pub bitrate: i64,
    pub file_name: String,
    pub file_path: String,
    pub file_size: i64,
    /// Who remixed it and who first recorded it, empty when the catalog
    /// does not say.
    pub remixer: String,
    pub original_artist: String,
}

impl Track {
    /// Tempo in BPM.
    pub fn bpm(&self) -> f32 {
        self.tempo as f32 / 100.0
    }
}

/// A playlist or folder in the catalog tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub catalog_uuid: String,
    pub kind: PlaylistKind,
    pub name: String,
    pub parent_uuid: Option<String>,
    pub position: i64,
    pub uuid: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistKind {
    Folder,
    Playlist,
}

impl PlaylistKind {
    fn from_kind(kind: &str) -> PlaylistKind {
        match kind {
            "folder" => PlaylistKind::Folder,
            _ => PlaylistKind::Playlist,
        }
    }
}

/// One beat of a track's grid, as `beats_json` carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beat {
    /// Which beat of the bar, 1…4.
    pub beat_in_bar: u16,
    /// Tempo at this beat, BPM × 100.
    pub tempo_x100: u16,
    /// Milliseconds from the start of the track.
    pub time_ms: u32,
}

/// One cue point of a track's analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    /// Hot-cue pad 1…8 (A…H), 0 for a memory cue.
    pub slot: i64,
    /// Milliseconds from the start of the track.
    pub time_ms: i64,
    /// `cue` or `loop`.
    pub kind: String,
    pub comment: String,
    /// The loop's end, milliseconds; 0 for a plain cue.
    pub loop_time_ms: i64,
    /// RGB, when the catalog names a colour.
    pub color: Option<[u8; 3]>,
}

/// One waveform band the catalog keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct Wave {
    pub kind: String,
    /// Columns per second (0 for the preview-sized bands).
    pub rate: i64,
    pub entry_count: i64,
    pub entry_bytes: i64,
    pub data: Vec<u8>,
}

/// What one track's analysis holds, straight from the catalog.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Analysis {
    pub beats: Vec<Beat>,
    pub cues: Vec<Cue>,
    /// The 1-based beat number of each phrase marker.
    pub phrases: Vec<i64>,
    pub waves: Vec<Wave>,
    /// The variable-bit-rate seek table, when the catalog kept one.
    pub vbr: Vec<u8>,
}

/// A picture: its MIME and bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Artwork {
    pub mime: String,
    pub data: Vec<u8>,
}

/// An opened catalog file.
pub struct Catalog {
    db: Database,
}

impl Catalog {
    /// Open a catalog from the bytes of a `.cdb` file.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Catalog> {
        let db = Database::open(bytes)?;
        Ok(Catalog { db })
    }

    /// Open a catalog from a path on disk.
    pub fn open(path: &Path) -> Result<Catalog> {
        let bytes =
            std::fs::read(path).map_err(|e| Error::new(format!("open {}: {e}", path.display())))?;
        Self::from_bytes(bytes)
    }

    /// Every canonical track, in `tracks` row order.
    pub fn tracks(&self) -> Result<Vec<Track>> {
        let tracks = self.db.read_table("tracks")?;
        let artists = self.db.read_table("artists")?;
        let albums = self.db.read_table("albums")?;
        Ok(tracks
            .rows
            .iter()
            .map(|row| track_from_row(&tracks, &artists, &albums, row))
            .collect())
    }

    /// Every playlist and folder, ordered by catalog, then parent, then position.
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let table = self.db.read_table("catalog_playlists")?;
        let mut out: Vec<Playlist> = table
            .rows
            .iter()
            .map(|row| Playlist {
                catalog_uuid: text(&table, row, "catalog_uuid"),
                kind: PlaylistKind::from_kind(&text(&table, row, "kind")),
                name: text(&table, row, "name"),
                parent_uuid: {
                    let p = text(&table, row, "parent_uuid");
                    if p.is_empty() {
                        None
                    } else {
                        Some(p)
                    }
                },
                position: int(&table, row, "position"),
                uuid: text(&table, row, "uuid"),
            })
            .collect();
        out.sort_by(|a, b| {
            (
                &a.catalog_uuid,
                a.parent_uuid.as_deref().unwrap_or(""),
                a.position,
                a.uuid.as_str(),
            )
                .cmp(&(
                    &b.catalog_uuid,
                    b.parent_uuid.as_deref().unwrap_or(""),
                    b.position,
                    b.uuid.as_str(),
                ))
        });
        Ok(out)
    }

    /// The tracks of one playlist, in the playlist's order (`position`).
    pub fn playlist_tracks(&self, playlist_uuid: &str) -> Result<Vec<Track>> {
        let members = self.db.read_table("catalog_playlist_tracks")?;
        let catalog_tracks = self.db.read_table("catalog_tracks")?;
        let tracks = self.db.read_table("tracks")?;
        let artists = self.db.read_table("artists")?;
        let albums = self.db.read_table("albums")?;

        let mut members: Vec<(i64, String)> = members
            .rows
            .iter()
            .filter(|row| text(&members, row, "playlist_uuid") == playlist_uuid)
            .map(|row| {
                (
                    int(&members, row, "position"),
                    text(&members, row, "catalog_track_uuid"),
                )
            })
            .collect();
        members.sort_by_key(|(position, _)| *position);

        let mut out = Vec::with_capacity(members.len());
        for (_, catalog_track_uuid) in members {
            let Some(catalog_row) = catalog_tracks
                .rows
                .iter()
                .find(|row| text(&catalog_tracks, row, "uuid") == catalog_track_uuid)
            else {
                continue;
            };
            let track_uuid = text(&catalog_tracks, catalog_row, "track_uuid");
            let Some(track_row) = tracks
                .rows
                .iter()
                .find(|row| text(&tracks, row, "uuid") == track_uuid)
            else {
                continue;
            };
            out.push(track_from_row(&tracks, &artists, &albums, track_row));
        }
        Ok(out)
    }

    /// The analysis of one track, or `None` when the track has none.
    pub fn analysis(&self, track_uuid: &str) -> Result<Option<Analysis>> {
        let analyses = self.db.read_table("analyses")?;
        let Some(analysis_id) = selected_analysis(&analyses, track_uuid) else {
            return Ok(None);
        };

        let beats = self.db.read_table("beats")?;
        let cues = self.db.read_table("cues")?;
        let phrases = self.db.read_table("phrases")?;
        let waveforms = self.db.read_table("waveforms")?;
        let vbr = self.db.read_table("vbr_info")?;

        let beats_json = beats
            .rows
            .iter()
            .find(|row| int(&beats, row, "analysis_id") == analysis_id)
            .map(|row| text(&beats, row, "beats_json"))
            .unwrap_or_default();
        let beats = decode_grid(&beats_json);

        let mut cues_out = Vec::new();
        for row in cues
            .rows
            .iter()
            .filter(|row| int(&cues, row, "analysis_id") == analysis_id)
        {
            cues_out.push(Cue {
                slot: int(&cues, row, "hot_cue"),
                time_ms: int(&cues, row, "time_ms"),
                kind: text(&cues, row, "kind"),
                comment: text(&cues, row, "comment"),
                loop_time_ms: int(&cues, row, "loop_time_ms"),
                color: cue_color(&cues, row),
            });
        }
        cues_out.sort_by_key(|c| (c.slot, c.time_ms));

        let mut phrase_beats: Vec<i64> = phrases
            .rows
            .iter()
            .filter(|row| int(&phrases, row, "analysis_id") == analysis_id)
            .map(|row| int(&phrases, row, "beat"))
            .collect();
        phrase_beats.sort_unstable();
        phrase_beats.dedup();

        let mut waves = Vec::new();
        for row in waveforms
            .rows
            .iter()
            .filter(|row| int(&waveforms, row, "analysis_id") == analysis_id)
        {
            waves.push(Wave {
                kind: text(&waveforms, row, "kind"),
                rate: int(&waveforms, row, "rate"),
                entry_count: int(&waveforms, row, "entry_count"),
                entry_bytes: int(&waveforms, row, "entry_bytes"),
                data: blob(&waveforms, row, "data"),
            });
        }

        let vbr = vbr
            .rows
            .iter()
            .find(|row| int(&vbr, row, "analysis_id") == analysis_id)
            .map(|row| blob(&vbr, row, "entries"))
            .unwrap_or_default();

        Ok(Some(Analysis {
            beats,
            cues: cues_out,
            phrases: phrase_beats,
            waves,
            vbr,
        }))
    }

    /// The cover art of one track: the largest picture the catalog keeps.
    pub fn artwork(&self, track_uuid: &str) -> Result<Option<Artwork>> {
        let table = self.db.read_table("artwork_files")?;
        let mut best: Option<Artwork> = None;
        for row in table
            .rows
            .iter()
            .filter(|row| text(&table, row, "track_uuid") == track_uuid)
        {
            let data = blob(&table, row, "data");
            if data.is_empty() {
                continue;
            }
            let art = Artwork {
                mime: text(&table, row, "mime"),
                data,
            };
            if best.as_ref().is_none_or(|b| art.data.len() > b.data.len()) {
                best = Some(art);
            }
        }
        Ok(best)
    }

    /// A file the catalog embeds (a rekordbox export, an ANLZ file, …), by
    /// its path on the exported media.
    pub fn embedded_file(&self, path: &str) -> Result<Option<Vec<u8>>> {
        for (p, data) in self.embedded_files()? {
            if p == path {
                return Ok(Some(data));
            }
        }
        Ok(None)
    }

    /// Every file the catalog embeds — the rekordbox exports, the ANLZ
    /// analysis files and the artwork — as `(path, data)` pairs, only the
    /// ones that carry bytes.
    pub fn embedded_files(&self) -> Result<Vec<(String, Vec<u8>)>> {
        let mut out = Vec::new();
        for name in ["catalog_files", "analysis_files", "artwork_files"] {
            let table = self.db.read_table(name)?;
            for row in &table.rows {
                let data = blob(&table, row, "data");
                if data.is_empty() {
                    continue;
                }
                out.push((text(&table, row, "path"), data));
            }
        }
        Ok(out)
    }

    /// The audio root the main catalog names (`source_audio_path`), the
    /// directory its tracks' `file_path`s sit under; empty when none.
    pub fn audio_root(&self) -> Result<String> {
        let catalogs = self.db.read_table("catalogs")?;
        for row in &catalogs.rows {
            if text(&catalogs, row, "kind") == "main" {
                return Ok(text(&catalogs, row, "source_audio_path"));
            }
        }
        Ok(String::new())
    }

    /// The library's name, as the main catalog names it; "deadcatalog" when
    /// it names none.
    pub fn name(&self) -> Result<String> {
        let catalogs = self.db.read_table("catalogs")?;
        for row in &catalogs.rows {
            if text(&catalogs, row, "kind") == "main" {
                let name = text(&catalogs, row, "name");
                if !name.is_empty() && name != "main" {
                    return Ok(name);
                }
            }
        }
        Ok("deadcatalog".to_string())
    }
}

/// The analysis a track reads: selected first, then the latest.
fn selected_analysis(analyses: &Table, track_uuid: &str) -> Option<i64> {
    let mut rows: Vec<&[Value]> = analyses
        .rows
        .iter()
        .map(Vec::as_slice)
        .filter(|row| text(analyses, row, "track_uuid") == track_uuid)
        .collect();
    rows.sort_by_key(|row| (int(analyses, row, "selected"), int(analyses, row, "id")));
    rows.last().map(|row| int(analyses, row, "id"))
}

fn track_from_row(tracks: &Table, artists: &Table, albums: &Table, row: &[Value]) -> Track {
    let artist_id = int(tracks, row, "artist_id");
    let album_id = int(tracks, row, "album_id");
    let remixer_id = int(tracks, row, "remixer_id");
    let original_id = int(tracks, row, "original_artist_id");
    Track {
        uuid: text(tracks, row, "uuid"),
        title: text(tracks, row, "title"),
        artist: lookup_name(artists, artist_id),
        album: lookup_album(albums, album_id),
        tempo: int(tracks, row, "tempo"),
        key: text(tracks, row, "key"),
        duration: int(tracks, row, "duration"),
        genre: text(tracks, row, "genre"),
        year: int(tracks, row, "year"),
        label: text(tracks, row, "record_label"),
        comment: text(tracks, row, "comment"),
        rating: int(tracks, row, "rating"),
        color: text(tracks, row, "color"),
        date_added: text(tracks, row, "date_added"),
        bitrate: int(tracks, row, "bitrate"),
        file_name: text(tracks, row, "file_name"),
        file_path: text(tracks, row, "file_path"),
        file_size: int(tracks, row, "file_size"),
        remixer: lookup_name(artists, remixer_id),
        original_artist: lookup_name(artists, original_id),
    }
}

fn lookup_name(artists: &Table, id: i64) -> String {
    artists
        .rows
        .iter()
        .find(|row| int(artists, row, "id") == id)
        .map(|row| text(artists, row, "name"))
        .unwrap_or_default()
}

fn lookup_album(albums: &Table, id: i64) -> String {
    albums
        .rows
        .iter()
        .find(|row| int(albums, row, "id") == id)
        .map(|row| text(albums, row, "name"))
        .unwrap_or_default()
}

/// A cue's RGB, when the catalog names all three colour columns.
fn cue_color(cues: &Table, row: &[Value]) -> Option<[u8; 3]> {
    let r = int(cues, row, "color_red");
    let g = int(cues, row, "color_green");
    let b = int(cues, row, "color_blue");
    if r == 0 && g == 0 && b == 0 {
        return None;
    }
    Some([clamp8(r), clamp8(g), clamp8(b)])
}

fn clamp8(v: i64) -> u8 {
    v.clamp(0, 255) as u8
}

/// The grid's beats, decoded from `beats_json` (`[[number, bpm×100, ms], …]`).
/// An unparsable or empty grid is an empty list, as the reference's `try?`
/// read leaves it.
fn decode_grid(beats_json: &str) -> Vec<Beat> {
    json_int_arrays(beats_json)
        .into_iter()
        .filter(|beat| beat.len() == 3 && beat[0] >= 0 && beat[1] >= 0 && beat[2] >= 0)
        .map(|beat| Beat {
            beat_in_bar: beat[0] as u16,
            tempo_x100: beat[1] as u16,
            time_ms: beat[2] as u32,
        })
        .collect()
}

/// A minimal JSON array-of-arrays-of-numbers reader, enough for `beats_json`
/// (`[[number, bpm×100, ms], …]`). Each element must be a non-negative integer
/// array; anything else ends the list (the reference's `try?` semantics).
fn json_int_arrays(s: &str) -> Vec<Vec<i64>> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = skip_ws(b, 0);
    if i >= b.len() || b[i] != b'[' {
        return out;
    }
    i += 1; // the outer array's `[`
    loop {
        i = skip_ws(b, i);
        if i >= b.len() || b[i] == b']' {
            break;
        }
        if b[i] == b',' {
            i += 1;
            continue;
        }
        if b[i] != b'[' {
            break;
        }
        i += 1;
        let Some(nums) = read_int_array(b, &mut i) else {
            break;
        };
        out.push(nums);
    }
    out
}

/// Read `n, n, …]` starting just after an opening `[`, leaving `i` past `]`.
fn read_int_array(b: &[u8], i: &mut usize) -> Option<Vec<i64>> {
    let mut nums = Vec::new();
    loop {
        *i = skip_ws(b, *i);
        if *i >= b.len() {
            return None;
        }
        match b[*i] {
            b']' => {
                *i += 1;
                return Some(nums);
            }
            b',' => *i += 1,
            c if c.is_ascii_digit() => {
                let mut n: i64 = 0;
                while *i < b.len() && b[*i].is_ascii_digit() {
                    n = n * 10 + (b[*i] - b'0') as i64;
                    *i += 1;
                }
                nums.push(n);
            }
            _ => return None,
        }
    }
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

// Row accessors, in the reference's shapes.

fn text(table: &Table, row: &[Value], column: &str) -> String {
    table
        .get(row, column)
        .map(Value::as_string)
        .unwrap_or_default()
}

fn int(table: &Table, row: &[Value], column: &str) -> i64 {
    table.get(row, column).and_then(Value::as_i64).unwrap_or(0)
}

fn blob(table: &Table, row: &[Value], column: &str) -> Vec<u8> {
    table
        .get(row, column)
        .and_then(Value::as_blob)
        .unwrap_or(&[])
        .to_vec()
}

/// All tracks and playlists of a catalog, keyed by their uuids, for callers
/// that join them by hand.
pub fn track_map(tracks: &[Track]) -> BTreeMap<&str, &Track> {
    tracks.iter().map(|t| (t.uuid.as_str(), t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Catalog {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fixture.cdb");
        Catalog::open(Path::new(path)).expect("open fixture.cdb")
    }

    const RAPTURE: &str = "01a10eed-a2a3-745a-9d76-f685f50502c9";

    #[test]
    fn reads_every_canonical_track() {
        let catalog = fixture();
        let tracks = catalog.tracks().unwrap();
        assert_eq!(tracks.len(), 3);
        let by_title: BTreeMap<&str, &Track> =
            tracks.iter().map(|t| (t.title.as_str(), t)).collect();

        let rapture = by_title["The Rapture - Sister Saviour (Blackstrobe Remix)"];
        assert_eq!(rapture.uuid, RAPTURE);
        assert_eq!(rapture.artist, "Various Artists");
        assert_eq!(rapture.album, "The WIRED CD : Rip. Sample. Mash. Share.");
        assert_eq!(rapture.tempo, 11702);
        assert!((rapture.bpm() - 117.02).abs() < 0.001);
        assert_eq!(rapture.key, "7A");
        assert_eq!(rapture.duration, 425);
        assert_eq!(
            rapture.file_name,
            "12 - The Rapture - Sister Saviour (Blackstrobe Remix).mp3"
        );

        let stonehenge = by_title["Stonehenge"];
        assert_eq!(stonehenge.artist, "Spinal Tap");
        assert_eq!(stonehenge.album, "This Is Spinal Tap");
        assert_eq!(stonehenge.genre, "Mock Rock");
        assert_eq!(stonehenge.label, "");
    }

    #[test]
    fn reads_playlists_and_their_tracks() {
        let catalog = fixture();
        let playlists = catalog.playlists().unwrap();
        assert_eq!(playlists.len(), 7);

        let jazz = playlists.iter().find(|p| p.name == "Jazz Odyssey").unwrap();
        let jazz_tracks = catalog.playlist_tracks(&jazz.uuid).unwrap();
        assert_eq!(jazz_tracks.len(), 2);
        assert_eq!(jazz_tracks[0].title, "Tonight I'm Gonna Rock You Tonight");
        assert_eq!(jazz_tracks[1].title, "Stonehenge");
    }

    #[test]
    fn reads_the_analyzed_track_into_beats_cues_and_waves() {
        let catalog = fixture();
        let analysis = catalog.analysis(RAPTURE).unwrap().expect("an analysis");

        assert_eq!(analysis.beats.len(), 830);
        assert_eq!(analysis.beats[0].beat_in_bar, 1);
        assert_eq!(analysis.beats[0].tempo_x100, 11702);
        assert_eq!(analysis.beats[0].time_ms, 140);
        assert_eq!(analysis.beats[829].time_ms, 425_205);

        assert_eq!(analysis.cues.len(), 4);
        assert_eq!(analysis.cues[0].slot, 1);
        assert_eq!(analysis.cues[0].time_ms, 142);
        assert_eq!(analysis.cues[0].color, Some([255, 0, 23]));

        assert_eq!(analysis.phrases.len(), 20);
        assert_eq!(analysis.phrases[0], 1);

        let detail = analysis
            .waves
            .iter()
            .find(|w| w.kind == "three_band_detail")
            .unwrap();
        assert_eq!(detail.rate, 150);
        assert_eq!(detail.entry_count, 63823);
        assert_eq!(detail.data.len(), 191_469);
    }

    #[test]
    fn tracks_without_an_analysis_have_none() {
        let catalog = fixture();
        let tracks = catalog.tracks().unwrap();
        for track in tracks.iter().filter(|t| t.uuid != RAPTURE) {
            assert!(catalog.analysis(&track.uuid).unwrap().is_none());
        }
    }

    #[test]
    fn artwork_keeps_the_largest_picture() {
        let catalog = fixture();
        let art = catalog.artwork(RAPTURE).unwrap().expect("artwork");
        assert_eq!(art.mime, "image/jpeg");
        assert_eq!(art.data.len(), 10950);
        // Stonehenge names a picture but embeds no bytes for it.
        let stonehenge = catalog
            .tracks()
            .unwrap()
            .into_iter()
            .find(|t| t.title == "Stonehenge")
            .unwrap();
        assert!(catalog.artwork(&stonehenge.uuid).unwrap().is_none());
    }

    #[test]
    fn embedded_files_are_found_by_path() {
        let catalog = fixture();
        let pdb = catalog
            .embedded_file("/PIONEER/rekordbox/export.pdb")
            .unwrap()
            .expect("export.pdb");
        assert_eq!(pdb.len(), 167_936);
        assert!(catalog.embedded_file("/no/such/file").unwrap().is_none());
    }

    #[test]
    fn decode_grid_reads_beat_triples_and_refuses_junk() {
        let beats = decode_grid("[[1,11702,140],[2,11702,653]]");
        assert_eq!(beats.len(), 2);
        assert_eq!(
            beats[1],
            Beat {
                beat_in_bar: 2,
                tempo_x100: 11702,
                time_ms: 653
            }
        );
        assert!(decode_grid("").is_empty());
        assert!(decode_grid("not json").is_empty());
        assert!(decode_grid("[[1,2]]").is_empty()); // too short
    }
}
