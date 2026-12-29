//! A real H.264 test stream from ffmpeg, cut into access units; shared by the
//! integration test and the `serve` example.

use std::process::Command;
use std::time::{Duration, Instant};

use whep::annexb::{access_units, AccessUnit};
use whep::{Feed, Unit};

pub const FFMPEG: &str = "/opt/homebrew/bin/ffmpeg";
pub const FPS: u32 = 30;

/// `seconds` of ffmpeg's test pattern: baseline, no B-frames, an IDR a second
/// with SPS/PPS in front of each — the shape the Android encoder produces.
pub fn encode(size: &str, seconds: u32, bitrate: &str) -> Vec<AccessUnit> {
    let ffmpeg = if std::path::Path::new(FFMPEG).exists() {
        FFMPEG
    } else {
        "ffmpeg"
    };
    let source = format!("testsrc2=size={size}:rate={FPS}");
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i"])
        .arg(&source)
        .args(["-t", &seconds.to_string(), "-c:v", "libx264"])
        .args(["-profile:v", "baseline", "-pix_fmt", "yuv420p", "-bf", "0"])
        .args(["-g", &FPS.to_string(), "-keyint_min", &FPS.to_string()])
        .args(["-preset", "veryfast", "-tune", "zerolatency"])
        .args(["-b:v", bitrate, "-maxrate", bitrate, "-bufsize", bitrate])
        .args(["-bsf:v", "h264_mp4toannexb", "-f", "h264", "-"])
        .output()
        .expect("run ffmpeg");
    assert!(
        out.status.success(),
        "ffmpeg: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let units = access_units(&out.stdout);
    assert_eq!(units.len() as u32, seconds * FPS, "one unit per frame");
    assert!(units[0].keyframe);
    units
}

/// Push the units at the frame rate, looping, until `stop` says so.
pub fn play(feed: &Feed, units: &[AccessUnit], stop: impl Fn() -> bool) {
    let frame = Duration::from_secs(1) / FPS;
    let start = Instant::now();
    let mut n = 0u32;
    while !stop() {
        let unit = &units[n as usize % units.len()];
        feed.push(Unit {
            codec: Default::default(),
            data: unit.data.clone(),
            keyframe: unit.keyframe,
            duration: frame,
        });
        n += 1;
        if let Some(wait) = (frame * n).checked_sub(start.elapsed()) {
            std::thread::sleep(wait);
        }
    }
}
