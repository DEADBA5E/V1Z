//! Renderer cues on disk: one JSON file per track key.

use crate::Cue;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct File {
    track: String,
    cues: Vec<Cue>,
    /// The track's delay in ms: how much later than its grid the beats really land.
    #[serde(default)]
    delay_ms: i32,
}

/// A track key as a safe file name: the readable part, then a hash of the
/// whole key so two keys never share a file.
pub fn file_name(track: &str) -> String {
    let safe: String = track
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let safe = safe.trim_matches('.');
    // FNV-1a, 64 bit
    let hash = track.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{safe}-{hash:016x}.json")
}

pub fn path(dir: &Path, track: &str) -> PathBuf {
    dir.join(file_name(track))
}

/// The cues of a track, sorted by beat. Missing or unreadable is empty.
pub fn load(dir: &Path, track: &str) -> Vec<Cue> {
    load_all(dir, track).0
}

/// The cues of a track and its delay in ms.
pub fn load_all(dir: &Path, track: &str) -> (Vec<Cue>, i32) {
    let Ok(text) = std::fs::read_to_string(path(dir, track)) else {
        return (Vec::new(), 0);
    };
    let (mut cues, delay) = serde_json::from_str::<File>(&text)
        .map(|f| (f.cues, f.delay_ms))
        .unwrap_or_default();
    cues.sort_by_key(|c| (c.beat, c.id));
    (cues, delay)
}

/// Write through a temp file and a rename, so a reader never sees half a file.
pub fn save(dir: &Path, track: &str, cues: &[Cue]) -> io::Result<()> {
    save_all(dir, track, cues, 0)
}

pub fn save_all(dir: &Path, track: &str, cues: &[Cue], delay_ms: i32) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let file = File {
        track: track.to_owned(),
        cues: cues.to_vec(),
        delay_ms,
    };
    let text = serde_json::to_string_pretty(&file).map_err(io::Error::other)?;
    let to = path(dir, track);
    let tmp = to.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CueAction;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tracker-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn names_are_safe_and_distinct() {
        let a = file_name("usb:/Contents/Artist/Track 01.mp3");
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
        assert!(a.ends_with(".json"));
        assert!(!a.starts_with('.'));
        assert_ne!(a, file_name("usb:/Contents/Artist/Track?01.mp3"));
        assert_eq!(a, file_name("usb:/Contents/Artist/Track 01.mp3"));
        assert!(file_name(&"x".repeat(500)).len() < 110);
        assert!(!file_name("../../etc/passwd").contains('/'));
    }

    #[test]
    fn the_delay_is_kept_with_the_cues() {
        let dir = scratch("delay");
        let cues = vec![Cue {
            id: 1,
            beat: 17,
            action: CueAction::PresetNext,
            cut: None,
            transition: None,
            copilot: false,
        }];
        save_all(&dir, "track/d", &cues, -15).unwrap();
        assert_eq!(load_all(&dir, "track/d"), (cues, -15));
        assert_eq!(load_all(&dir, "none"), (Vec::new(), 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trip() {
        let dir = scratch("round");
        let cues = vec![
            Cue {
                id: 2,
                beat: 65,
                action: CueAction::Cut("strobe".into()),
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 1,
                beat: 17,
                action: CueAction::PresetNext,
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 3,
                beat: 129,
                action: CueAction::Preset("geiss/tunnel.milk".into()),
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 4,
                beat: 130,
                action: CueAction::Blackout,
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 5,
                beat: 131,
                action: CueAction::PresetRandom,
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 6,
                beat: 132,
                action: CueAction::Cut(String::new()),
                cut: None,
                transition: None,
                copilot: false,
            },
        ];
        save(&dir, "track/one", &cues).unwrap();
        let back = load(&dir, "track/one");
        assert_eq!(back.len(), 6);
        assert_eq!(back[0].id, 1, "sorted by beat");
        for c in &cues {
            assert!(back.contains(c));
        }
        assert!(load(&dir, "track/two").is_empty());
        // no temp file left behind
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(left.len(), 1);
        // saving again replaces
        save(&dir, "track/one", &cues[..1]).unwrap();
        assert_eq!(load(&dir, "track/one"), vec![cues[0].clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn garbage_is_empty() {
        let dir = scratch("garbage");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(path(&dir, "t"), "not json").unwrap();
        assert!(load(&dir, "t").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lights_cues_round_trip_alongside_old_ones() {
        let dir = scratch("lights");
        let cues = vec![
            Cue {
                id: 1,
                beat: 5,
                action: CueAction::Look(3),
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 2,
                beat: 6,
                action: CueAction::StrobeOn,
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 3,
                beat: 7,
                action: CueAction::LightsOff,
                cut: None,
                transition: None,
                copilot: false,
            },
            Cue {
                id: 4,
                beat: 8,
                action: CueAction::Follow,
                cut: None,
                transition: None,
                copilot: false,
            },
            // an old V1Z cue still sits beside them
            Cue {
                id: 5,
                beat: 9,
                action: CueAction::PresetNext,
                cut: None,
                transition: None,
                copilot: false,
            },
        ];
        save(&dir, "track/one", &cues).unwrap();
        let back = load(&dir, "track/one");
        assert_eq!(back, cues);

        // an old file (written before the lights lane) still reads, and a
        // lights cue written into it survives a save + load
        std::fs::write(
            path(&dir, "track/old"),
            r#"{"track":"track/old","cues":[{"id":1,"beat":5,"action":"PresetNext"},{"id":2,"beat":9,"action":"Blackout"}]}"#,
        )
        .unwrap();
        let old = load(&dir, "track/old");
        assert_eq!(old.len(), 2);
        assert_eq!(old[0].action, CueAction::PresetNext);
        assert_eq!(old[1].action, CueAction::Blackout);
        let mut merged = old.clone();
        merged.push(Cue {
            id: 3,
            beat: 12,
            action: CueAction::NextLook,
            cut: None,
            transition: None,
            copilot: false,
        });
        save(&dir, "track/old", &merged).unwrap();
        let again = load(&dir, "track/old");
        assert_eq!(again.len(), 3);
        assert_eq!(again[2].action, CueAction::NextLook);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
