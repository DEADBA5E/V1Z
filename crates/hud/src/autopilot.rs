use crate::lead::Bands;
use crate::link::{Cue, Feed};
use crate::moments::{self, Moment};
use crate::protocol::State;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

pub const CUE_BLEND: f32 = 0.5;
const LATE: Duration = Duration::from_secs(1);
const GAP: Duration = Duration::from_secs(2);
const REARM: Duration = Duration::from_secs(10);
const STEP: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub viz: f32,
    pub art: f32,
    pub warp: f32,
}

const MIXES: [Mix; 6] = [
    Mix { viz: 1.0, art: 0.4, warp: 0.3 },
    Mix { viz: 0.5, art: 1.0, warp: 1.0 },
    Mix { viz: 1.0, art: 0.0, warp: 0.0 },
    Mix { viz: 0.35, art: 0.9, warp: 0.4 },
    Mix { viz: 1.0, art: 1.0, warp: 0.8 },
    Mix { viz: 0.8, art: 0.6, warp: 1.0 },
];

const CALM: Mix = MIXES[3];
const FULL: Mix = MIXES[4];

impl Mix {
    fn of(s: &State) -> Self {
        Self { viz: s.viz_opacity, art: s.art_opacity, warp: s.art_warp }
    }

    fn apply(self, s: &mut State) {
        (s.viz_opacity, s.art_opacity, s.art_warp) = (self.viz, self.art, self.warp);
    }
}

#[derive(Debug, Default)]
pub struct Autopilot {
    cue: Option<(Cue, Instant)>,
    held: bool,
    manual: Option<Mix>,
    mixed: Option<Mix>,
    turn: usize,
}

impl Autopilot {
    pub fn set(&mut self, on: bool, s: &mut State) -> Option<bool> {
        if on == s.autopilot {
            return None;
        }
        s.autopilot = on;
        if on {
            *self = Self { held: !s.auto_switch, manual: Some(Mix::of(s)), turn: self.turn, ..Self::default() };
            return self.held.then_some(true);
        }
        if let (Some(manual), Some(mixed)) = (self.manual, self.mixed) {
            let now = Mix::of(s);
            let back = |now: f32, mixed: f32, manual: f32| if now == mixed { manual } else { now };
            Mix { viz: back(now.viz, mixed.viz, manual.viz), art: back(now.art, mixed.art, manual.art), warp: back(now.warp, mixed.warp, manual.warp) }.apply(s);
        }
        self.cue = None;
        std::mem::take(&mut self.held).then_some(false)
    }

    pub fn hit(&mut self, cue: Cue, now: Instant) {
        self.cue = Some((cue, now));
    }

    pub fn take(&mut self, now: Instant) -> Option<Cue> {
        self.cue.take().filter(|(_, at)| now.duration_since(*at) < LATE).map(|(cue, _)| cue)
    }

    pub fn mix(&mut self, s: &mut State, moment: Option<Moment>) {
        let mut mix = match moment {
            Some(Moment::Breakdown) => CALM,
            Some(Moment::Drop) => FULL,
            _ => {
                self.turn += 1;
                MIXES[(self.turn - 1) % MIXES.len()]
            }
        };
        if !s.art || s.art_image.is_empty() {
            mix.viz = 1.0;
        }
        mix.apply(s);
        self.mixed = Some(mix);
    }
}

#[derive(Clone, Copy, Debug)]
struct Head {
    beat: u32,
    playing: bool,
    track: u32,
}

impl Head {
    fn played(self, now: Head) -> Option<RangeInclusive<u32>> {
        if self.track != now.track || !now.playing || now.beat == 0 {
            return None;
        }
        match now.beat.checked_sub(self.beat) {
            Some(n) if n <= STEP && !self.playing => Some(self.beat..=now.beat),
            Some(0) => None,
            Some(n) if n <= STEP => Some(self.beat + 1..=now.beat),
            _ => Some(now.beat - 1..=now.beat),
        }
    }
}

type Song = (u8, u32, bool);

#[derive(Debug, Default)]
pub struct Cues {
    auto: Option<(Song, Vec<Cue>)>,
    fired: Option<Instant>,
    heads: BTreeMap<u8, Head>,
    hits: BTreeMap<(u8, u32, u32), Instant>,
}

impl Cues {
    pub fn observe(&mut self, feed: &Feed, bands: Option<&Bands>, now: Instant) -> Option<Cue> {
        let lead = feed.lead().map(|d| d.player);
        self.listen(feed, bands);
        self.heads.retain(|player, _| feed.decks.contains_key(player));
        self.hits.retain(|_, at| now.duration_since(*at) < REARM);
        let mut played = None;
        for d in feed.decks.values() {
            let head = Head { beat: d.beat, playing: d.playing, track: d.track_id };
            let Some(beats) = self.heads.insert(d.player, head).and_then(|before| before.played(head)) else { continue };
            if lead == Some(d.player) {
                let auto = self.auto.iter().flat_map(|(_, cues)| cues);
                let cues = d.track.iter().flat_map(|t| &t.cues).filter(|c| !c.counts_bars()).chain(auto);
                played = cues.filter(|c| c.beat > 0 && beats.contains(&c.beat)).max_by_key(|c| c.beat).map(|c| ((d.player, d.track_id, c.beat), c.clone()));
            }
        }
        let (key, cue) = played?;
        let looped = self.hits.insert(key, now).is_some();
        if looped || self.fired.is_some_and(|at| now.duration_since(at) < GAP) {
            return None;
        }
        self.fired = Some(now);
        Some(cue)
    }

    fn listen(&mut self, feed: &Feed, bands: Option<&Bands>) {
        let Some(d) = feed.lead().filter(|d| d.track.as_ref().is_some_and(|t| t.cues.iter().all(Cue::counts_bars))) else {
            self.auto = None;
            return;
        };
        let song = (d.player, d.track_id, bands.is_some());
        if self.auto.as_ref().is_none_or(|(known, _)| *known != song) {
            self.auto = (d.beat > 0).then(|| (song, moments::find(d, bands)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::{Deck, Track};

    fn feed(player: u8, beat: u32, playing: bool) -> Feed {
        let cues = [(1, "Intro"), (33, "Drop"), (65, "")].map(|(beat, name)| Cue { beat, name: name.into(), hot: "B".into(), ..Default::default() }).to_vec();
        let deck = |p| Deck { player: p, playing: p != player || playing, master: p == 1, beat: if p == player { beat } else { 500 }, track_id: p.into(), track: Some(Track { cues: cues.clone(), ..Default::default() }), ..Default::default() };
        Feed { decks: [1, 2].map(|p| (p, deck(p))).into(), ..Default::default() }
    }

    fn run(player: u8, steps: &[(f64, u32, bool)]) -> Vec<(f64, String)> {
        let t0 = Instant::now();
        let mut cues = Cues::default();
        steps.iter().filter_map(|&(at, beat, playing)| Some((at, cues.observe(&feed(player, beat, playing), None, t0 + Duration::from_secs_f64(at))?.label()))).collect()
    }

    #[test]
    fn fires_when_the_master_plays_a_cue() {
        let on = |at: f64, name: &str| vec![(at, name.to_string())];
        for (name, player, steps, want) in [
            ("reached", 1, vec![(0.0, 31, true), (0.5, 32, true), (1.0, 33, true), (1.5, 34, true)], on(1.0, "Drop")),
            ("missed beats", 1, vec![(0.0, 31, true), (1.5, 34, true)], on(1.5, "Drop")),
            ("joined on a cue", 1, vec![(0.0, 33, true), (0.1, 33, true)], vec![]),
            ("started from a cue", 1, vec![(0.0, 33, false), (5.0, 33, true)], on(5.0, "Drop")),
            ("started just after", 1, vec![(0.0, 33, false), (5.0, 34, true)], on(5.0, "Drop")),
            ("paused on a cue", 1, vec![(0.0, 32, true), (0.5, 33, false)], vec![]),
            ("hot cue", 1, vec![(0.0, 10, true), (0.5, 65, true)], on(0.5, "B")),
            ("jumped past", 1, vec![(0.0, 10, true), (0.5, 40, true)], vec![]),
            ("not the master", 2, vec![(0.0, 32, true), (0.5, 33, true)], vec![]),
        ] {
            assert_eq!(run(player, &steps), want, "{name}");
        }
    }

    #[test]
    fn a_loop_on_a_cue_fires_once() {
        let mut steps = vec![(0.0, 32, true)];
        steps.extend((0..80).map(|i| (0.5 + i as f64 * 0.5, 33 + i % 4, true)));
        assert_eq!(run(1, &steps), [(0.5, "Drop".to_string())]);
        steps.extend([(60.0, 32, true), (60.5, 33, true)]);
        assert_eq!(run(1, &steps).len(), 2, "played again later");
    }

    #[test]
    fn juggled_cues_leave_a_gap() {
        assert_eq!(run(1, &[(0.0, 10, true), (0.5, 33, true), (1.0, 65, true), (3.0, 1, true)]).len(), 2);
    }

    #[test]
    fn mixes_on_cues_and_gives_the_faders_back() {
        let mut s = State { art: true, art_image: "cover".into(), viz_opacity: 0.9, art_opacity: 0.7, art_warp: 0.2, ..Default::default() };
        let manual = Mix::of(&s);
        let mut a = Autopilot::default();
        a.set(true, &mut s);
        assert_eq!(Mix::of(&s), manual, "nothing changes before a cue");
        let mut last = manual;
        for _ in 0..12 {
            a.mix(&mut s, None);
            assert_ne!(Mix::of(&s), last);
            assert!(s.viz_opacity >= 0.35 && s.viz_opacity.max(s.art_opacity) >= 0.8, "never dark");
            last = Mix::of(&s);
        }
        a.set(false, &mut s);
        assert_eq!(Mix::of(&s), manual);

        a.set(true, &mut s);
        a.mix(&mut s, None);
        s.art_warp = 0.55;
        a.set(false, &mut s);
        assert_eq!(Mix::of(&s), Mix { warp: 0.55, ..manual }, "a fader moved by hand stays");
    }

    #[test]
    fn a_held_preset_is_held_again() {
        for (auto, on, off) in [(true, None, None), (false, Some(true), Some(false))] {
            let mut s = State { auto_switch: auto, ..Default::default() };
            let mut a = Autopilot::default();
            assert_eq!(a.set(true, &mut s), on);
            s.auto_switch = true;
            assert_eq!(a.set(true, &mut s), None, "already on");
            assert_eq!(a.set(false, &mut s), off);
            assert_eq!(a.set(false, &mut s), None, "already off");
        }
    }

    #[test]
    fn drops_a_cue_that_a_stalled_frame_held_up() {
        let t0 = Instant::now();
        let mut a = Autopilot::default();
        let drop = Cue { name: "Drop".into(), ..Default::default() };
        a.hit(drop.clone(), t0);
        assert_eq!(a.take(t0 + Duration::from_secs(7)), None);
        a.hit(drop.clone(), t0);
        assert_eq!(a.take(t0 + Duration::from_millis(100)), Some(drop));
    }

    #[test]
    fn keeps_the_visuals_bright_without_artwork() {
        let mut s = State { viz_opacity: 1.0, ..Default::default() };
        let mut a = Autopilot::default();
        a.set(true, &mut s);
        for _ in 0..MIXES.len() {
            a.mix(&mut s, None);
            assert_eq!(s.viz_opacity, 1.0);
        }
    }

    #[test]
    fn a_track_without_cues_gets_its_own() {
        let t0 = Instant::now();
        let mut cues = Cues::default();
        let mut play = |at: f64, beat: u32, own: &[Cue]| {
            let track = Track { duration: 320, cues: own.to_vec(), ..Default::default() };
            let deck = Deck { player: 1, playing: true, beat, beat_in_bar: ((beat + 3) % 4 + 1) as u8, position: (beat - 1) * 500, track_bpm: 120.0, track_id: 1 + own.len() as u32, track: Some(track), ..Default::default() };
            let feed = Feed { decks: [(1, deck)].into(), focus: 1, ..Default::default() };
            cues.observe(&feed, None, t0 + Duration::from_secs_f64(at)).map(|c| c.moment)
        };
        assert_eq!([play(0.0, 255, &[]), play(0.5, 256, &[]), play(1.0, 257, &[])], [None, None, Some(Some(Moment::Steady))]);
        let bars = [Cue { beat: 200, name: "bar 50".into(), ..Default::default() }];
        assert_eq!([play(10.0, 199, &bars), play(10.5, 200, &bars), play(15.0, 256, &bars), play(15.5, 257, &bars)], [None, None, None, Some(Some(Moment::Steady))], "bar numbers aren't cues");
        let own = [bars[0].clone(), Cue { beat: 300, ..Default::default() }];
        assert_eq!([play(20.0, 256, &own), play(20.5, 257, &own), play(30.0, 299, &own), play(30.5, 300, &own)], [None, None, None, Some(None)], "its own cues win");
    }

    #[test]
    fn a_breakdown_is_calmer_than_a_drop() {
        let mut s = State { art: true, art_image: "cover".into(), ..Default::default() };
        let mut a = Autopilot::default();
        a.set(true, &mut s);
        a.mix(&mut s, Some(Moment::Breakdown));
        assert_eq!(Mix::of(&s), CALM);
        a.mix(&mut s, Some(Moment::Drop));
        assert_eq!(Mix::of(&s), FULL);
    }
}
