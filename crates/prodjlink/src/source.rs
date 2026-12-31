//! A music library read from disk, beside the crate's `.cdb` source: a
//! folder of audio files, or a rekordbox USB export (`PIONEER/rekordbox.xml`
//! and the `USBANLZ/` analysis files). Both build the same
//! [`crate::library::Library`] the serving model hands to a deck — this is
//! the "folder or USB drive" source, where [`crate::cdb`] is the `.cdb` one.
//!
//! Everything here is std-only and pure reading; the model carries the audio
//! and analysis bytes in memory for the NFS server to serve.

pub mod anlz;
pub mod xml;

use crate::library::{nfs_path, Beat, Cue, DirSource, Library, Playlist, Track, Wave};
use crate::tags;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The audio file kinds a folder scan lists.
const AUDIO_EXTENSIONS: [&str; 8] = ["mp3", "m4a", "aac", "flac", "wav", "aiff", "aif", "ogg"];

/// Lowercase, no leading dot.
fn extension_of(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

fn folder_name(root: &Path) -> String {
    root.file_name()
        .map_or_else(|| "music".to_string(), |n| n.to_string_lossy().into_owned())
}

/// The single "All Tracks" playlist a folder or a bare export lists under.
fn all_tracks_playlist(tracks: &[Track]) -> Playlist {
    Playlist {
        id: 1,
        name: "All Tracks".to_string(),
        is_folder: false,
        parent_id: 0,
        position: 0,
        track_ids: tracks.iter().map(|t| t.id).collect(),
    }
}

/// Read a folder of audio files into a library: each file is a track, its
/// tags the metadata. There is no analysis; the audio is served over NFS at
/// `/Contents/{artist}/{file}`.
pub fn folder(root: &Path) -> std::io::Result<Library> {
    let mut walk = Vec::new();
    walk_dir(root, &mut walk)?;
    walk.sort();
    let mut tracks = Vec::new();
    let mut paths = BTreeMap::new();
    let mut sizes = BTreeMap::new();
    let mut artwork = BTreeMap::new();
    for (i, audio) in walk.into_iter().enumerate() {
        let id = i as u32 + 1;
        let file_name = audio
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let size = std::fs::metadata(&audio).map(|m| m.len()).unwrap_or(0);
        let mut meta = tags::Meta::default();
        let mut art: Option<Vec<u8>> = None;
        if let Ok(bytes) = std::fs::read(&audio) {
            meta = tags::meta(&mut &bytes[..]).unwrap_or_default();
            art = tags::artwork(&mut &bytes[..]).ok().flatten();
        }
        if meta.title.is_empty() {
            meta.title = audio
                .file_stem()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        }
        if let Some(a) = art {
            artwork.insert(id, ("image/jpeg".to_string(), a));
        }
        let artist = meta.artist.clone();
        let path = nfs_path(&artist, &file_name);
        paths.insert(path.clone(), audio.clone());
        sizes.insert(path, size);
        tracks.push(Track {
            id,
            title: meta.title,
            artist,
            album: meta.album,
            genre: meta.genre,
            label: String::new(),
            comment: String::new(),
            duration: 0,
            tempo: (meta.bpm * 100.0).round() as u32,
            key: meta.key,
            year: 0,
            rating: 0,
            color: 0,
            file_name: file_name.clone(),
            file_ext: extension_of(&file_name),
            file_size: size,
            bitrate: 0,
            date_added: String::new(),
            remixer: String::new(),
            original_artist: String::new(),
        });
    }
    let playlists = vec![all_tracks_playlist(&tracks)];
    Ok(Library::from_tracks(
        &folder_name(root),
        tracks,
        playlists,
        artwork,
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        sizes,
        Arc::new(DirSource::new(paths)),
    ))
}

/// Read a rekordbox USB export: `pioneer` is the `PIONEER/` directory. The
/// tracks come from `rekordbox.xml`, the analysis from the `USBANLZ/` files,
/// and both the audio and the analysis are served over NFS at their export
/// paths.
pub fn usb(pioneer: &Path) -> std::io::Result<Library> {
    let xml_path = pioneer.join("rekordbox.xml");
    let xml = std::fs::read_to_string(&xml_path)?;
    let drive = pioneer.parent().unwrap_or(pioneer);
    let mut tracks = Vec::new();
    let mut paths = BTreeMap::new();
    let mut sizes = BTreeMap::new();
    let mut artwork = BTreeMap::new();
    let mut beats = BTreeMap::new();
    let mut cues = BTreeMap::new();
    let mut waves = BTreeMap::new();
    for e in xml::elements(&xml)?
        .into_iter()
        .filter(|e| e.name == "TRACK" && e.attr("Location").is_some())
    {
        let id = e
            .attr("TrackID")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let content = content_path(e.attr("Location").unwrap_or_default());
        let file_name = content.rsplit('/').next().unwrap_or(&content).to_string();
        let artist = e.attr("Artist").unwrap_or_default().to_string();
        let audio_fs = drive.join(content.trim_start_matches('/'));
        let audio_size = std::fs::metadata(&audio_fs).map(|m| m.len()).ok();
        if let Ok(bytes) = std::fs::read(&audio_fs) {
            if let Ok(Some(a)) = tags::artwork(&mut &bytes[..]) {
                artwork.insert(id, ("image/jpeg".to_string(), a));
            }
        }
        let path = nfs_path(&artist, &file_name);
        if let Some(size) = audio_size {
            paths.insert(path.clone(), audio_fs.clone());
            sizes.insert(path, size);
        }
        read_analysis(
            pioneer, &content, id, &mut beats, &mut cues, &mut waves, &mut paths, &mut sizes,
        );
        tracks.push(Track {
            id,
            title: e.attr("Name").unwrap_or_default().to_string(),
            artist: artist.clone(),
            album: e.attr("Album").unwrap_or_default().to_string(),
            genre: e.attr("Genre").unwrap_or_default().to_string(),
            label: String::new(),
            comment: String::new(),
            duration: e
                .attr("TotalTime")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            tempo: e
                .attr("AverageBpm")
                .and_then(|s| s.parse::<f64>().ok())
                .map_or(0, |b| (b * 100.0).round() as u32),
            key: e.attr("Tonality").unwrap_or_default().to_string(),
            year: 0,
            rating: 0,
            color: 0,
            file_name: file_name.clone(),
            file_ext: extension_of(&file_name),
            file_size: audio_size.unwrap_or(0),
            bitrate: 0,
            date_added: String::new(),
            remixer: String::new(),
            original_artist: String::new(),
        });
    }
    let playlists = vec![all_tracks_playlist(&tracks)];
    // rekordbox.xml, served over NFS at its export path.
    if let Ok(size) = std::fs::metadata(&xml_path).map(|m| m.len()) {
        let path = "/PIONEER/rekordbox.xml".to_string();
        paths.insert(path.clone(), xml_path.clone());
        sizes.insert(path, size);
    }
    Ok(Library::from_tracks(
        "rekordbox",
        tracks,
        playlists,
        artwork,
        beats,
        cues,
        waves,
        sizes,
        Arc::new(DirSource::new(paths)),
    ))
}

/// The content path from a `file://` `Location` (the host dropped).
fn content_path(location: &str) -> String {
    let Some(rest) = location.strip_prefix("file://") else {
        return location.to_string();
    };
    match rest.find('/') {
        Some(slash) => rest[slash..].to_string(),
        None => rest.to_string(),
    }
}

/// Every audio file under `root`, by path, without following symlinks out.
fn walk_dir(root: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk_dir(&path, out)?;
        } else if is_audio(&path) {
            out.push(path);
        }
    }
    Ok(())
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Read the three analysis files (`.DAT`, `.EXT`, `.2EX`) for a track into
/// its grid, cues and waveform, and into the NFS tree at their export paths
/// (their bytes stay on disk, served by the [`DirSource`]).
fn read_analysis(
    pioneer: &Path,
    content: &str,
    id: u32,
    beats: &mut BTreeMap<u32, Vec<Beat>>,
    cues: &mut BTreeMap<u32, Vec<Cue>>,
    waves: &mut BTreeMap<u32, Wave>,
    paths: &mut BTreeMap<String, PathBuf>,
    sizes: &mut BTreeMap<String, u64>,
) {
    let dir = anlz::usbanlz_directory(content);
    let rel = dir
        .trim_start_matches('/')
        .strip_prefix("PIONEER/")
        .unwrap_or_else(|| dir.trim_start_matches('/'));
    for (name, extension) in [
        ("ANLZ0000.DAT", "DAT"),
        ("ANLZ0000.EXT", "EXT"),
        ("ANLZ0000.2EX", "2EX"),
    ] {
        let path = pioneer.join(rel).join(name);
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        let nfs = format!("{dir}/{name}");
        paths.insert(nfs.clone(), path.clone());
        sizes.insert(nfs, data.len() as u64);
        let Ok(f) = anlz::read_with_extension(&data, extension) else {
            continue;
        };
        if !beats.contains_key(&id) && !f.beats().is_empty() {
            beats.insert(id, f.beats());
        }
        if !cues.contains_key(&id) && !f.cues().is_empty() {
            cues.insert(id, f.cues());
        }
        if let std::collections::btree_map::Entry::Vacant(e) = waves.entry(id) {
            if let Some(w) = f.wave() {
                e.insert(w);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rekordbox/PIONEER")
    }

    #[test]
    fn a_usb_export_reads_tracks_and_analysis() {
        let lib = usb(&fixture_root()).unwrap();
        assert_eq!(lib.name(), "rekordbox");
        assert_eq!(lib.tracks().len(), 2);
        let t = lib.track(1).unwrap();
        assert_eq!(t.title, "Acid Gato");
        assert_eq!(t.artist, "Leo Leonski, Shoao");
        assert_eq!(t.key, "12A");
        assert_eq!(t.tempo, 12500);
        assert_eq!(t.duration, 315);
        // The analysis: a grid, cues and a three-band wave.
        assert!(!lib.beats(1).is_empty());
        assert!(!lib.cues(1).is_empty());
        assert!(lib.wave(1).is_some());
        // The audio and analysis are in the NFS tree at their export paths.
        assert!(lib
            .size("/Contents/Leo Leonski, Shoao/12A - 125 - Leo Leonski, Shoao - Acid Gato .aiff")
            .is_none()); // no audio file in the fixture
        assert!(lib.size("/PIONEER/rekordbox.xml").is_some());
        // The second track has no analysis files.
        let t2 = lib.track(2).unwrap();
        assert_eq!(t2.title, "Windowlicker");
        assert!(lib.beats(2).is_empty());
    }

    #[test]
    fn a_folder_scan_lists_audio_by_name() {
        let dir = TempDir::new();
        fs::write(dir.path().join("a.mp3"), b"ID3\x04\0\0\0\0").unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("sub/c.wav"), b"RIFF\0\0\0\0WAVE").unwrap();
        fs::write(dir.path().join("notes.txt"), b"not audio").unwrap();
        let lib = folder(dir.path()).unwrap();
        assert_eq!(lib.tracks().len(), 2);
        assert_eq!(lib.track(1).unwrap().title, "a");
        assert_eq!(lib.track(2).unwrap().file_name, "c.wav");
        // The audio is served at /Contents/{artist}/{file}.
        assert!(lib.size("/Contents/Unknown Artist/a.mp3").is_some());
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> TempDir {
            let mut p = std::env::temp_dir();
            p.push(format!(
                "prodjlink-source-{}-{:x}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
