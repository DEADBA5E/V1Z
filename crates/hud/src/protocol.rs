use autopilot::Dials;
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use typeshare::typeshare;

pub const PROTOCOL_VERSION: u32 = 1;

#[typeshare]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HudMode {
    #[default]
    Full,
    Compact,
    Hidden,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub mode: HudMode,
    pub url: String,
    pub host: String,
    pub output: String,
    pub scene: String,
    pub engine: String,
    pub preset: String,
    pub presets: u32,
    pub auto_switch: bool,
    pub switch_seconds: f32,
    pub switch_on_track: bool,
    pub autopilot: bool,
    pub audio: String,
    pub audio_source: String,
    pub audio_sources: Vec<AudioSource>,
    pub art: bool,
    pub art_image: String,
    pub art_images: u32,
    pub art_effect: ArtEffect,
    pub art_warp_source: String,
    pub viz_opacity: f32,
    pub art_opacity: f32,
    pub art_warp: f32,
    pub art_grade: f32,
    pub hud_opacity: f32,
    pub qr: Option<bool>,
    pub id: bool,
    pub art_follow: bool,
    pub art_palette: String,
    pub palettes: Vec<Palette>,
    pub colors: Vec<String>,
    pub web: bool,
    pub web_layers: u32,
    pub cut: String,
    pub cut_opacity: f32,
    pub cuts: u32,
    pub link: String,
    pub decks: Vec<Deck>,
    pub focus: u32,
    pub now: NowPlaying,
    pub waveform: Waveform,
    pub playhead: Playhead,
    pub lights: LightsStatus,
    pub lights_on: bool,
    pub lights_level: f32,
    pub lights_strobe: bool,
}

impl State {
    pub fn turn<T>(&mut self, f: impl FnOnce(&mut Dials) -> T) -> T {
        let art = self.art && !self.art_image.is_empty();
        let mut d = Dials { art, art_opacity: self.art_opacity, art_warp: self.art_warp, auto_switch: self.auto_switch, autopilot: self.autopilot, viz_opacity: self.viz_opacity };
        let out = f(&mut d);
        (self.art_opacity, self.art_warp, self.autopilot, self.viz_opacity) = (d.art_opacity, d.art_warp, d.autopilot, d.viz_opacity);
        out
    }
}

pub fn track_key(now: &NowPlaying) -> Option<String> {
    (!now.title.is_empty() || !now.artist.is_empty()).then(|| format!("{}\u{1f}{}", now.artist, now.title))
}

impl State {
    pub fn look(&self) -> render::art::Look {
        render::art::Look {
            opacity: if self.art { self.art_opacity } else { 0.0 },
            warp: self.art_warp,
            grade: self.art_grade,
            viz: self.viz_opacity,
            effect: self.art_effect.index(),
            ..Default::default()
        }
    }
}

#[typeshare]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LightsStatus {
    #[default]
    None,
    Blocked,
    Connected,
    Unplugged,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSource {
    pub id: String,
    pub name: String,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<String>,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deck {
    pub player: u32,
    pub model: String,
    pub playing: bool,
    pub master: bool,
    pub sync: bool,
    pub on_air: bool,
    pub audible: f32,
    pub bpm: f32,
    pub pitch: f32,
    pub beat_in_bar: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub key: String,
    pub art: String,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NowPlaying {
    pub player: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub key: String,
    pub bpm: f32,
    pub art: String,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CuePoint {
    pub beat: u32,
    pub color: String,
    pub end: u32,
    pub hot: String,
    pub name: String,
    pub time: u32,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waveform {
    pub columns: String,
    pub cues: Vec<CuePoint>,
    pub duration: u32,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playhead {
    pub beat: u32,
    pub playing: bool,
    pub position: u32,
    pub tempo: f32,
}

#[typeshare]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtEffect {
    #[default]
    None,
    Vinyl,
    Vhs,
    Bounce,
    Pixel,
    Ascii,
}

impl ArtEffect {
    pub fn index(self) -> i32 {
        self as i32
    }
}

#[typeshare]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[default]
    Info,
    Warn,
    Error,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogLine {
    pub seq: u32,
    pub time: f64,
    pub source: String,
    pub level: Level,
    pub text: String,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Telemetry {
    pub seq: u32,
    pub time: f64,
    pub frame: u32,
    pub fps: f32,
    pub cpu_ms: f32,
    pub gpu_ms: f32,
    pub missed: u32,
    pub bass: f32,
    pub mid: f32,
    pub treb: f32,
    #[typeshare(serialized_as = "Uint8Array")]
    pub waveform: ByteBuf,
    #[typeshare(serialized_as = "Uint8Array")]
    pub spectrum: ByteBuf,
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioWindow {
    #[typeshare(serialized_as = "Uint8Array")]
    pub left: ByteBuf,
    #[typeshare(serialized_as = "Uint8Array")]
    pub right: ByteBuf,
}

#[typeshare]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
#[allow(clippy::large_enum_variant)]
pub enum ServerMessage {
    Hello { version: u32 },
    State(State),
    Patch(#[typeshare(serialized_as = "Partial<State>")] serde_json::Value),
    Logs(Vec<LogLine>),
    Log(LogLine),
    Telemetry(Telemetry),
    Audio(AudioWindow),
}

#[typeshare]
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subscribe {
    pub rate: f32,
    pub points: u32,
}

#[typeshare]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", content = "value")]
pub enum Action {
    #[serde(rename = "hud.mode")]
    HudMode(HudMode),
    #[serde(rename = "telemetry.subscribe")]
    TelemetrySubscribe(Subscribe),
    #[serde(rename = "telemetry.unsubscribe")]
    TelemetryUnsubscribe,
    #[serde(rename = "audio.subscribe")]
    AudioSubscribe(bool),
    #[serde(rename = "preset.next")]
    PresetNext,
    #[serde(rename = "preset.prev")]
    PresetPrev,
    #[serde(rename = "preset.random")]
    PresetRandom,
    #[serde(rename = "preset.auto")]
    PresetAuto(bool),
    #[serde(rename = "autopilot")]
    Autopilot(bool),
    #[serde(rename = "preset.load")]
    PresetLoad(String),
    #[serde(rename = "audio.source")]
    AudioSource(String),
    #[serde(rename = "screenshot")]
    Screenshot,
    #[serde(rename = "art.next")]
    ArtNext,
    #[serde(rename = "art.enabled")]
    ArtEnabled(bool),
    #[serde(rename = "web.enabled")]
    WebEnabled(bool),
    #[serde(rename = "cut.load")]
    CutLoad(String),
    #[serde(rename = "cut.opacity")]
    CutOpacity(f32),
    #[serde(rename = "cut.skip")]
    CutSkip(String),
    #[serde(rename = "art.palette")]
    ArtPalette(String),
    #[serde(rename = "art.follow")]
    ArtFollow(bool),
    #[serde(rename = "art.effect")]
    ArtEffect(ArtEffect),
    #[serde(rename = "viz.opacity")]
    VizOpacity(f32),
    #[serde(rename = "art.opacity")]
    ArtOpacity(f32),
    #[serde(rename = "art.warp")]
    ArtWarp(f32),
    #[serde(rename = "art.grade")]
    ArtGrade(f32),
    #[serde(rename = "hud.opacity")]
    HudOpacity(f32),
    #[serde(rename = "lights.access")]
    LightsAccess,
    #[serde(rename = "lights.enabled")]
    LightsEnabled(bool),
    #[serde(rename = "lights.level")]
    LightsLevel(f32),
    #[serde(rename = "lights.strobe")]
    LightsStrobe(bool),
    #[serde(rename = "hud.qr")]
    HudQr(bool),
    #[serde(rename = "hud.id")]
    HudId(bool),
}

#[typeshare]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogPost {
    pub source: String,
    pub level: Level,
    pub text: String,
}

pub fn encode(msg: &ServerMessage) -> Vec<u8> {
    rmp_serde::to_vec_named(msg).expect("encode server message")
}

pub fn decode_action(bytes: &[u8]) -> Result<Action, rmp_serde::decode::Error> {
    rmp_serde::from_slice(bytes)
}

pub fn patch(old: &State, new: &State) -> Option<serde_json::Value> {
    let (serde_json::Value::Object(a), serde_json::Value::Object(b)) = (serde_json::to_value(old).ok()?, serde_json::to_value(new).ok()?) else {
        return None;
    };
    let changed: serde_json::Map<_, _> = b.into_iter().filter(|(k, v)| a.get(k) != Some(v)).collect();
    (!changed.is_empty()).then_some(serde_json::Value::Object(changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_round_trips_with_binary_waveform() {
        let t = Telemetry {
            seq: 7,
            time: 1.5,
            fps: 60.0,
            waveform: ByteBuf::from(vec![0x80, 0x7f, 0]),
            spectrum: ByteBuf::from(vec![1, 2, 3]),
            ..Default::default()
        };
        let bytes = encode(&ServerMessage::Telemetry(t.clone()));
        assert!(bytes.windows(5).any(|w| w == [0xc4, 3, 0x80, 0x7f, 0]), "waveform is msgpack bin8");
        let back: ServerMessage = rmp_serde::from_slice(&bytes).unwrap();
        assert_eq!(back, ServerMessage::Telemetry(t));
    }

    #[test]
    fn actions_decode_from_json_and_msgpack() {
        let a: Action = serde_json::from_str(r#"{"action":"hud.mode","value":"compact"}"#).unwrap();
        assert_eq!(a, Action::HudMode(HudMode::Compact));
        let s: Action = serde_json::from_str(r#"{"action":"telemetry.subscribe","value":{"rate":30,"points":256}}"#).unwrap();
        assert_eq!(s, Action::TelemetrySubscribe(Subscribe { rate: 30.0, points: 256 }));
        let bytes = rmp_serde::to_vec_named(&s).unwrap();
        assert_eq!(decode_action(&bytes).unwrap(), s);
        assert!(serde_json::from_str::<Action>(r#"{"action":"future.thing","value":1}"#).is_err());
    }

    pub fn fixture() -> Vec<ServerMessage> {
        vec![
            ServerMessage::Hello { version: PROTOCOL_VERSION },
            ServerMessage::State(State {
                mode: HudMode::Compact,
                preset: "Geiss - Cosmic Dust".into(),
                presets: 12,
                link: "duo".into(),
                decks: vec![Deck { player: 1, playing: true, on_air: true, bpm: 126.0, title: "Silhouettes".into(), ..Default::default() }],
                focus: 1,
                now: NowPlaying { player: 1, title: "Silhouettes".into(), artist: "Floating Points".into(), bpm: 126.0, art: "9f86d081884c7d659a2feaa0c55ad015".into(), ..Default::default() },
                waveform: Waveform { columns: "AX8K".into(), cues: vec![CuePoint { beat: 33, color: "#ff0000".into(), hot: "A".into(), name: "Drop".into(), time: 16_000, end: 0 }], duration: 372 },
                playhead: Playhead { beat: 32, playing: true, position: 15_500, tempo: 1.0 },
                ..Default::default()
            }),
            ServerMessage::Patch(serde_json::json!({"preset": "x", "auto_switch": true})),
            ServerMessage::Log(LogLine { seq: 3, time: 2.5, source: "agent".into(), level: Level::Warn, text: "hi".into() }),
            ServerMessage::Telemetry(Telemetry {
                seq: 42,
                time: 12.25,
                frame: 735,
                fps: 59.5,
                cpu_ms: 1.25,
                gpu_ms: 2.5,
                missed: 1,
                bass: 0.5,
                mid: 0.25,
                treb: 0.125,
                waveform: ByteBuf::from([-128i8, -1, 0, 1, 127].map(|v| v as u8).to_vec()),
                spectrum: ByteBuf::from(vec![0, 128, 255]),
            }),
        ]
    }

    #[test]
    fn web_fixture_is_current() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/ui/src/gen/fixture.msgpack");
        let bytes = rmp_serde::to_vec_named(&fixture()).unwrap();
        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            std::fs::write(&path, &bytes).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "run with UPDATE_FIXTURES=1 and commit {}", path.display());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let s: State = serde_json::from_str(r#"{"mode":"hidden","later":true}"#).unwrap();
        assert_eq!(s.mode, HudMode::Hidden);
    }

    #[test]
    fn patch_carries_only_changed_fields() {
        let a = State::default();
        let b = State { preset: "x".into(), ..a.clone() };
        assert_eq!(patch(&a, &b), Some(serde_json::json!({"preset": "x"})));
        assert_eq!(patch(&a, &a), None);
    }
}
