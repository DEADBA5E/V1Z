//! Tracks kept on disk, a file each: what a lookup found, so a track stays
//! named after the player it came from leaves the link (rekordbox closed, a
//! phone asleep) and after this host restarts. A cached track is shown only
//! when the lookup itself fails, and only if its tempo agrees with what the
//! deck says of the track it has loaded.

use crate::analysis::Cue;
use crate::store::{Key, Resolved, Track};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"PDL1";
/// The most tracks kept; the oldest go first.
const KEEP: usize = 256;

fn file(dir: &Path, k: Key) -> PathBuf {
    dir.join(format!("{}-{}-{}.trk", k.source, k.slot, k.track))
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend((b.len() as u32).to_le_bytes());
    out.extend(b);
}

fn encode(r: &Resolved, art: &[u8]) -> Vec<u8> {
    let t = &r.track;
    let mut out = MAGIC.to_vec();
    for s in [&t.title, &t.artist, &t.album, &t.genre, &t.key] {
        put_bytes(&mut out, s.as_bytes());
    }
    out.extend(t.bpm.to_le_bytes());
    out.extend(t.duration.to_le_bytes());
    out.extend(t.detail_rate.to_le_bytes());
    put_bytes(&mut out, &t.waveform);
    put_bytes(&mut out, &t.detail);
    put_bytes(&mut out, art);
    out.extend((t.grid.len() as u32).to_le_bytes());
    for g in &t.grid {
        out.extend(g.to_le_bytes());
    }
    out.extend((t.cues.len() as u32).to_le_bytes());
    for c in &t.cues {
        for n in [c.beat, c.end, c.time] {
            out.extend(n.to_le_bytes());
        }
        for s in [&c.color, &c.hot, &c.name] {
            put_bytes(&mut out, s.as_bytes());
        }
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u32()? as usize;
        Some(self.take(n)?.to_vec())
    }
    fn string(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?).ok()
    }
}

fn decode(b: &[u8]) -> Option<(Track, Vec<u8>)> {
    let mut r = Reader(b);
    if r.take(4)? != MAGIC {
        return None;
    }
    let mut t = Track {
        title: r.string()?,
        artist: r.string()?,
        album: r.string()?,
        genre: r.string()?,
        key: r.string()?,
        ..Track::default()
    };
    t.bpm = f64::from_le_bytes(r.take(8)?.try_into().ok()?);
    t.duration = r.u32()?;
    t.detail_rate = r.u32()?;
    t.waveform = r.bytes()?;
    t.detail = r.bytes()?;
    let art = r.bytes()?;
    for _ in 0..r.u32()? {
        t.grid.push(r.u32()?);
    }
    for _ in 0..r.u32()? {
        let (beat, end, time) = (r.u32()?, r.u32()?, r.u32()?);
        t.cues.push(Cue {
            beat,
            end,
            time,
            color: r.string()?,
            hot: r.string()?,
            name: r.string()?,
        });
    }
    Some((t, art))
}

/// Keep what a lookup found, with its cover's bytes.
pub(crate) fn put(dir: &Path, k: Key, r: &Resolved, art: &[u8]) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let _ = std::fs::write(file(dir, k), encode(r, art));
    // bounded: the oldest files go
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = read
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() > KEEP {
        files.sort();
        for (_, old) in &files[..files.len() - KEEP] {
            let _ = std::fs::remove_file(old);
        }
    }
}

/// The track kept for `k` and its cover's bytes, if its tempo agrees with
/// `deck_bpm` (the track tempo the deck reports; 0 when it reports none).
pub(crate) fn get(dir: &Path, k: Key, deck_bpm: f64) -> Option<(Track, Vec<u8>)> {
    let (t, art) = decode(&std::fs::read(file(dir, k)).ok()?)?;
    if deck_bpm > 0.0 && t.bpm > 0.0 && (deck_bpm - t.bpm).abs() > 0.5 {
        return None; // the same id in another library
    }
    Some((t, art))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Resolved {
        Resolved {
            art: "k".into(),
            partial: false,
            track: Track {
                title: "Bassline".into(),
                artist: "BRK".into(),
                bpm: 127.0,
                duration: 301,
                waveform: vec![1, 2, 3],
                grid: vec![10, 482, 955],
                detail: vec![9; 12],
                detail_rate: 150,
                cues: vec![Cue {
                    beat: 33,
                    color: "#ff0000".into(),
                    hot: "A".into(),
                    time: 15_000,
                    ..Cue::default()
                }],
                ..Track::default()
            },
        }
    }

    #[test]
    fn a_track_comes_back_as_it_was_kept() {
        let dir = std::env::temp_dir().join(format!("pdl-cache-{}", std::process::id()));
        let k = Key {
            slot: 4,
            source: 17,
            track: 99,
        };
        let r = sample();
        put(&dir, k, &r, b"jpeg");
        let (t, art) = get(&dir, k, 127.0).expect("kept");
        assert_eq!(t, r.track);
        assert_eq!(art, b"jpeg");
        assert!(get(&dir, k, 0.0).is_some(), "a deck that says no tempo");
        assert!(get(&dir, k, 140.0).is_none(), "another library's track");
        assert!(get(&dir, Key { track: 5, ..k }, 127.0).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cut_short_file_is_no_track() {
        let bytes = encode(&sample(), b"jpeg");
        assert!(decode(&bytes[..bytes.len() - 3]).is_none());
        assert!(decode(b"nope").is_none());
    }
}
