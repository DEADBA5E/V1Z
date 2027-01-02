//! What the stream is encoded as: the settings a receiver that is picky about
//! video may need changed. Kept as lines of `key=value`; each setting is one
//! of a short list, so a drawer can show it as a pick.

/// Which codec a viewer is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefer {
    /// H.264 when the viewer offers it, VP8 when it does not.
    Auto,
    H264,
    Vp8,
}

/// The H.264 profile the encoder makes and the answer names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Baseline,
    Main,
    High,
}

impl Profile {
    /// Android's MediaCodec constant for it.
    pub fn media_codec(self) -> i32 {
        match self {
            Profile::Baseline => 1,
            Profile::Main => 2,
            Profile::High => 8,
        }
    }

    /// The `profile-level-id` an SDP answer names for it (level 3.1, as
    /// browsers offer; receivers take higher levels under it).
    pub fn level_id(self) -> u32 {
        match self {
            Profile::Baseline => 0x42e01f,
            Profile::Main => 0x4d001f,
            Profile::High => 0x64001f,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub on: bool,
    pub codec: Prefer,
    pub height: u32,
    pub fps: u32,
    pub mbps: u32,
    /// Seconds between keyframes.
    pub keyframe: u32,
    pub profile: Profile,
}

impl Default for Config {
    /// 1080p30 H.264 baseline, 7 Mbps, a keyframe a second: what a WHEP
    /// receiver set up for OBS expects.
    fn default() -> Self {
        Self {
            on: true,
            codec: Prefer::Auto,
            height: 1080,
            fps: 30,
            mbps: 7,
            keyframe: 1,
            profile: Profile::Baseline,
        }
    }
}

pub const CODECS: [&str; 3] = ["AUTO", "H.264", "VP8"];
pub const SIZES: [&str; 3] = ["1080P", "720P", "540P"];
pub const RATES: [&str; 4] = ["60 FPS", "30 FPS", "25 FPS", "24 FPS"];
pub const BITRATES: [&str; 6] = ["2 MBPS", "4 MBPS", "6 MBPS", "7 MBPS", "8 MBPS", "12 MBPS"];
pub const KEYFRAMES: [&str; 3] = ["1 S", "2 S", "4 S"];
pub const PROFILES: [&str; 3] = ["BASELINE", "MAIN", "HIGH"];

const SOFTWARE_HEIGHT: u32 = 540;

fn in_software(encoder: &str) -> bool {
    encoder.starts_with("c2.android.") || encoder.starts_with("OMX.google.")
}

/// A keyframe a viewer can start on: H.264's has the stream's parameters (SPS,
/// PPS) ahead of it. Not every encoder can be asked to put them there.
pub fn whole_keyframe(parameters: &[u8], data: &[u8]) -> Vec<u8> {
    let has_sps = data.windows(4).take(64).any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 7);
    if has_sps { data.to_vec() } else { [parameters, data].concat() }
}

/// The number a pick starts with ("720P", "30 FPS").
fn number(pick: &str) -> Option<u32> {
    let digits: String = pick.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

impl Config {
    /// The frame's size: 16:9 at the height picked.
    pub fn size(&self) -> (u32, u32) {
        (self.height * 16 / 9, self.height)
    }

    /// The frame's size on this encoder: one the CPU runs is kept small, so the
    /// stream does not take the show's frames.
    pub fn size_on(&self, encoder: &str) -> (u32, u32) {
        let height = if in_software(encoder) { self.height.min(SOFTWARE_HEIGHT) } else { self.height };
        Self { height, ..self.clone() }.size()
    }

    pub fn codec_pick(&self) -> &'static str {
        CODECS[self.codec as usize]
    }

    pub fn profile_pick(&self) -> &'static str {
        PROFILES[self.profile as usize]
    }

    /// Take a pick for `key` (the part after `stream.`); false when the key or
    /// the pick is not one of ours.
    pub fn pick(&mut self, key: &str, pick: &str) -> bool {
        let known = |list: &[&str]| list.contains(&pick);
        match key {
            "codec" if known(&CODECS) => {
                self.codec = [Prefer::Auto, Prefer::H264, Prefer::Vp8]
                    [CODECS.iter().position(|c| *c == pick).unwrap_or(0)];
            }
            "size" if known(&SIZES) => self.height = number(pick).unwrap_or(1080),
            "fps" if known(&RATES) => self.fps = number(pick).unwrap_or(30),
            "bitrate" if known(&BITRATES) => self.mbps = number(pick).unwrap_or(7),
            "keyframe" if known(&KEYFRAMES) => self.keyframe = number(pick).unwrap_or(1),
            "profile" if known(&PROFILES) => {
                self.profile = [Profile::Baseline, Profile::Main, Profile::High]
                    [PROFILES.iter().position(|c| *c == pick).unwrap_or(0)];
            }
            _ => return false,
        }
        true
    }

    pub fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key == "on" {
                c.on = value != "false";
            } else {
                c.pick(key, value);
            }
        }
        c
    }

    pub fn format(&self) -> String {
        format!(
            "on={}\ncodec={}\nsize={}P\nfps={} FPS\nbitrate={} MBPS\nkeyframe={} S\nprofile={}\n",
            self.on,
            self.codec_pick(),
            self.height,
            self.fps,
            self.mbps,
            self.keyframe,
            self.profile_pick()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyframe_gets_its_parameters_once() {
        let parameters = [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2];
        let idr = [0, 0, 0, 1, 0x65, 3];
        let whole = [&parameters[..], &idr[..]].concat();
        assert_eq!(whole_keyframe(&parameters, &idr), whole);
        assert_eq!(whole_keyframe(&parameters, &whole), whole);
        assert_eq!(whole_keyframe(&[], &idr), idr);
    }

    #[test]
    fn a_software_encoder_is_given_a_small_frame() {
        let c = Config::default();
        assert_eq!(c.size_on("c2.android.avc.encoder"), (960, 540));
        assert_eq!(c.size_on("OMX.google.h264.encoder"), (960, 540));
        assert_eq!(c.size_on("c2.google.avc.encoder"), (1920, 1080));
    }

    #[test]
    fn the_default_is_what_a_whep_receiver_expects() {
        let c = Config::default();
        assert_eq!(
            (c.size(), c.fps, c.mbps, c.keyframe),
            ((1920, 1080), 30, 7, 1)
        );
        assert_eq!(c.profile.level_id(), 0x42e01f);
    }

    #[test]
    fn every_pick_is_taken_and_kept() {
        let mut c = Config::default();
        for (key, list) in [
            ("codec", &CODECS[..]),
            ("size", &SIZES[..]),
            ("fps", &RATES[..]),
            ("bitrate", &BITRATES[..]),
            ("keyframe", &KEYFRAMES[..]),
            ("profile", &PROFILES[..]),
        ] {
            for pick in list {
                assert!(c.pick(key, pick), "{key} {pick}");
                assert_eq!(Config::parse(&c.format()), c, "{key} {pick}");
            }
        }
        assert_eq!(
            (c.size(), c.fps, c.mbps, c.keyframe),
            ((960, 540), 24, 12, 4)
        );
        assert_eq!((c.codec, c.profile), (Prefer::Vp8, Profile::High));
    }

    #[test]
    fn a_pick_that_is_not_listed_changes_nothing() {
        let mut c = Config::default();
        assert!(!c.pick("size", "4K"));
        assert!(!c.pick("colour", "RED"));
        assert_eq!(c, Config::default());
        assert!(!Config::parse("size=4K\nnonsense\non=false\n").on);
    }
}
