use crate::Moment;
use anyhow::Context;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Cue {
    pub beat: u32,
    pub color: String,
    pub end: u32,
    pub hot: String,
    pub name: String,
    pub time: u32,
    #[serde(skip)]
    pub moment: Option<Moment>,
}

impl Cue {
    pub fn counts_bars(&self) -> bool {
        let name = self.name.trim().to_ascii_lowercase();
        name.strip_prefix("bar ").is_some_and(|n| n.trim().parse::<u32>().is_ok())
    }

    pub fn label(&self) -> String {
        [&self.name, &self.hot].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_else(|| format!("at beat {}", self.beat))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub key: String,
    pub bpm: f64,
    pub duration: u32,
    pub cues: Vec<Cue>,
    pub waveform: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Deck {
    pub player: u8,
    pub model: String,
    pub address: String,
    pub playing: bool,
    pub master: bool,
    pub sync: bool,
    pub on_air: bool,
    pub on_air_source: String,
    pub audible: f64,
    pub bpm: f64,
    pub track_bpm: f64,
    pub pitch: f64,
    pub beat: u32,
    pub beat_in_bar: u8,
    pub position: u32,
    pub track_id: u32,
    pub origin: String,
    pub art: String,
    pub track: Option<Track>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub decks: Vec<Deck>,
    pub focus: u8,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    pub deck: Option<Deck>,
    pub focus: u8,
    pub player: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed {
    pub name: String,
    pub decks: BTreeMap<u8, Deck>,
    pub focus: u8,
}

impl Feed {
    pub fn apply(&mut self, event: &str, data: &str) -> anyhow::Result<()> {
        match event {
            "snapshot" => {
                let snap: Snapshot = serde_json::from_str(data).context("snapshot")?;
                self.name = snap.name;
                self.focus = snap.focus;
                self.decks = snap.decks.into_iter().map(|d| (d.player, d)).collect();
            }
            "deck" | "focus" | "gone" => {
                let e: Event = serde_json::from_str(data).with_context(|| event.to_string())?;
                self.focus = e.focus;
                match (event, e.deck) {
                    ("deck", Some(d)) => {
                        self.decks.insert(d.player, d);
                    }
                    ("gone", _) => {
                        self.decks.remove(&e.player);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn focused(&self) -> Option<&Deck> {
        self.decks.get(&self.focus)
    }

    pub fn lead(&self) -> Option<&Deck> {
        self.decks.values().find(|d| d.master && d.playing).or_else(|| self.focused())
    }
}
