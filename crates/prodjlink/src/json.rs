//! The snapshot as JSON in the shape L1NK serves at `/api/decks`, written by
//! hand: the crate has no dependencies. A track's `waveform` is its content
//! key, as in L1NK; the bytes are in [`crate::Track::waveform`].

use crate::analysis::Cue;
use crate::sha256;
use crate::store::{Deck, Snapshot, Track};
use std::fmt::Write;

fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// One object being written: keys in the order given, empty values left out
/// where L1NK leaves them out.
struct Object<'a> {
    first: bool,
    out: &'a mut String,
}

impl<'a> Object<'a> {
    fn new(out: &'a mut String) -> Self {
        out.push('{');
        Object { first: true, out }
    }

    fn key(&mut self, k: &str) {
        if !self.first {
            self.out.push(',');
        }
        self.first = false;
        string(self.out, k);
        self.out.push(':');
    }

    fn raw(&mut self, k: &str, v: impl std::fmt::Display) {
        self.key(k);
        let _ = write!(self.out, "{v}");
    }

    fn number(&mut self, k: &str, v: u32) {
        if v != 0 {
            self.raw(k, v);
        }
    }

    fn float(&mut self, k: &str, v: f64) {
        self.raw(k, if v.is_finite() { v } else { 0.0 });
    }

    fn text(&mut self, k: &str, v: &str) {
        if !v.is_empty() {
            self.key(k);
            string(self.out, v);
        }
    }

    fn end(self) {
        self.out.push('}');
    }
}

fn cue(out: &mut String, c: &Cue) {
    let mut o = Object::new(out);
    o.number("beat", c.beat);
    o.text("color", &c.color);
    o.number("end", c.end);
    o.text("hot", &c.hot);
    o.text("name", &c.name);
    o.raw("time", c.time);
    o.end();
}

fn track(out: &mut String, t: &Track) {
    let mut o = Object::new(out);
    o.text("album", &t.album);
    o.text("artist", &t.artist);
    if t.bpm != 0.0 {
        o.float("bpm", t.bpm);
    }
    if !t.cues.is_empty() {
        o.key("cues");
        o.out.push('[');
        for (i, c) in t.cues.iter().enumerate() {
            if i > 0 {
                o.out.push(',');
            }
            cue(o.out, c);
        }
        o.out.push(']');
    }
    o.number("duration", t.duration);
    o.text("genre", &t.genre);
    o.text("key", &t.key);
    o.text("title", &t.title);
    if !t.waveform.is_empty() {
        o.text("waveform", &sha256::key(&t.waveform));
    }
    o.end();
}

fn deck(out: &mut String, d: &Deck) {
    let mut o = Object::new(out);
    o.text("address", &d.address);
    o.text("art", &d.art);
    o.float("audible", d.audible);
    o.float("bpm", d.bpm);
    o.number("beat", d.beat);
    o.number("beatInBar", d.beat_in_bar as u32);
    o.raw("master", d.master);
    o.text("model", &d.model);
    o.raw("onAir", d.on_air);
    o.raw("onAirFlag", d.on_air_flag);
    o.float("pitch", d.pitch);
    o.raw("player", d.player);
    o.raw("playing", d.playing);
    o.number("position", d.position);
    if let Some(p) = d.precise {
        o.raw("precise", p);
    }
    o.number("slot", d.slot as u32);
    o.number("source", d.source as u32);
    o.raw("sync", d.sync);
    if let Some(t) = &d.track {
        o.key("track");
        track(o.out, t);
    }
    o.float("trackBpm", d.track_bpm);
    o.number("trackId", d.track_id);
    o.end();
}

impl Snapshot {
    /// L1NK's `/api/decks` JSON for these decks, on one line. `precise` is
    /// this crate's addition; L1NK's `origin`, `since`, `onAirSource`,
    /// `name` and a track's `artFrom`, `file` and `via` are not written.
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"decks\":[");
        for (i, d) in self.decks.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            deck(&mut out, d);
        }
        let _ = write!(out, "],\"focus\":{}}}", self.focus);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn writes_l1nks_shape() {
        let snap = Snapshot {
            decks: vec![
                Deck {
                    player: 3,
                    model: "CDJ-3000".into(),
                    bpm: 125.0012,
                    track_bpm: 122.0,
                    pitch: 2.46,
                    ..Deck::default()
                },
                Deck {
                    player: 4,
                    address: "192.168.50.64".into(),
                    art: "8cca".into(),
                    audible: 1.0,
                    beat: 515,
                    beat_in_bar: 3,
                    master: true,
                    on_air: true,
                    on_air_flag: true,
                    playing: true,
                    position: 242_000,
                    precise: Some(242_113),
                    slot: 2,
                    source: 3,
                    track_id: 665,
                    track: Some(Arc::new(Track {
                        title: "Go \"x\"\\\n".into(),
                        artist: "Röyksopp".into(),
                        bpm: 127.0,
                        duration: 371,
                        cues: vec![
                            Cue {
                                beat: 65,
                                color: "#ff0017".into(),
                                hot: "A".into(),
                                name: "bar 16".into(),
                                time: 31815,
                                ..Cue::default()
                            },
                            Cue::default(),
                        ],
                        waveform: vec![1, 2, 3],
                        ..Track::default()
                    })),
                    ..Deck::default()
                },
            ],
            focus: 4,
            devices: vec![],
        };
        assert_eq!(
            snap.to_json(),
            concat!(
                r##"{"decks":[{"audible":0,"bpm":125.0012,"master":false,"model":"CDJ-3000","onAir":false,"onAirFlag":false,"pitch":2.46,"player":3,"playing":false,"sync":false,"trackBpm":122},"##,
                r##"{"address":"192.168.50.64","art":"8cca","audible":1,"bpm":0,"beat":515,"beatInBar":3,"master":true,"onAir":true,"onAirFlag":true,"pitch":0,"player":4,"playing":true,"position":242000,"precise":242113,"slot":2,"source":3,"sync":false,"##,
                r##""track":{"artist":"Röyksopp","bpm":127,"cues":[{"beat":65,"color":"#ff0017","hot":"A","name":"bar 16","time":31815},{"time":0}],"duration":371,"title":"Go \"x\"\\\n","waveform":"039058c6f2c0cb492c533b0a4d14ef77"},"##,
                r##""trackBpm":0,"trackId":665}],"focus":4}"##
            )
        );
        assert_eq!(Snapshot::default().to_json(), r#"{"decks":[],"focus":0}"#);
    }
}
