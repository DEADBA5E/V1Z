use crate::color::{self, Color};
use crate::fixture::{Beams, Look, Switches};
use crate::sender::Universe;
use std::time::{Duration, Instant};

const DECAY: f32 = 3.0;
const HOLD: Duration = Duration::from_secs(2);
const RECOLOR: f32 = 2.0;
const RESTING: f32 = 0.35;
const LIT: f32 = 0.4;
const BPM: f32 = 120.0;

#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub level: f32,
    pub on: bool,
    pub strobe: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Music {
    pub beats: f64,
    pub bpm: f32,
    pub low: f32,
    pub playing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Beam {
    Off,
    Match,
    Trade,
}

#[derive(Clone, Copy, Debug)]
struct Scene {
    ball: bool,
    beam: Beam,
    glow: f32,
    pulse: f32,
    steps: bool,
    uv: bool,
}

const SCENES: [Scene; 6] = [
    Scene { ball: false, beam: Beam::Off, glow: 0.3, pulse: 0.7, steps: false, uv: false },
    Scene { ball: false, beam: Beam::Match, glow: 0.2, pulse: 0.3, steps: false, uv: false },
    Scene { ball: true, beam: Beam::Off, glow: 0.35, pulse: 0.15, steps: true, uv: false },
    Scene { ball: false, beam: Beam::Trade, glow: 0.15, pulse: 0.85, steps: true, uv: false },
    Scene { ball: false, beam: Beam::Off, glow: 0.12, pulse: 0.3, steps: false, uv: true },
    Scene { ball: true, beam: Beam::Match, glow: 0.3, pulse: 0.7, steps: true, uv: false },
];

#[derive(Debug)]
struct Fade {
    from: Color,
    seconds: f32,
    start: Instant,
}

#[derive(Debug, Default)]
pub struct Rig {
    colors: [Color; color::COUNT],
    fade: Option<Fade>,
    held: Option<(i64, Instant)>,
    palette: Vec<Color>,
    par: Color,
    switches: Switches,
    turn: usize,
}

fn beams(c: Color) -> Beams {
    let [r, g, b] = c.map(|v| v >= LIT);
    Beams { red: [r; 2], green: g, blue: b }
}

impl Rig {
    fn scene(&self) -> Scene {
        SCENES[self.turn % SCENES.len()]
    }

    fn fade(&mut self, seconds: f32, now: Instant) {
        self.fade = Some(Fade { from: self.par, seconds, start: now });
    }

    pub fn advance(&mut self, seconds: f32, now: Instant) {
        self.turn += 1;
        self.fade(seconds, now);
    }

    pub fn paint(&mut self, palette: &[Color], now: Instant) {
        if self.palette != palette {
            self.palette = palette.to_vec();
            self.colors = color::vivid(palette);
            self.fade(RECOLOR, now);
        }
    }

    fn color(&self, bar: i64) -> Color {
        let step = if self.scene().steps { bar } else { 0 };
        self.colors[(self.turn as i64 + step).rem_euclid(color::COUNT as i64) as usize]
    }

    fn wanted(&self, bar: i64, playing: bool) -> Switches {
        let scene = self.scene();
        if !playing {
            return Switches::default();
        }
        let beams = match scene.beam {
            Beam::Off => Beams::default(),
            Beam::Match => beams(self.color(bar)),
            Beam::Trade => {
                let side = bar.rem_euclid(2) == 0;
                let all = beams(self.color(bar));
                Beams { red: [all.red[0] && side, all.red[1] && !side], ..all }
            }
        };
        Switches { ball: scene.ball, beams, uv: scene.uv }
    }

    fn switch(&mut self, bar: i64, counting: bool, playing: bool, now: Instant) {
        let due = self.held.is_none_or(|(held, at)| if counting { held != bar && now.duration_since(at) >= HOLD / 2 } else { now.duration_since(at) >= HOLD });
        if due {
            let wanted = self.wanted(bar, playing);
            if wanted != self.switches || self.held.is_none() {
                self.switches = wanted;
                self.held = Some((bar, now));
            }
        }
    }

    pub fn light(&mut self, music: Option<Music>, controls: Controls, now: Instant) -> Universe {
        if !controls.on || controls.level <= 0.0 {
            (self.held, self.par, self.switches) = (None, [0.0; 3], Switches::default());
            return [0; 512];
        }
        let scene = self.scene();
        let beats = music.map_or(0.0, |m| m.beats);
        let bar = (beats / 4.0).floor() as i64;
        let playing = music.is_none_or(|m| m.playing);
        let level = match music {
            Some(m) if m.playing => scene.glow + scene.pulse * m.low * (-DECAY * beats.rem_euclid(1.0) as f32).exp(),
            Some(_) => scene.glow * RESTING,
            None => scene.glow + scene.pulse * RESTING,
        };
        let target = self.color(bar).map(|v| v * level);
        self.par = match &self.fade {
            Some(f) => {
                let k = now.saturating_duration_since(f.start).as_secs_f32() / f.seconds.max(0.01);
                color::mix(f.from, target, k.min(1.0))
            }
            None => target,
        };
        self.switch(bar, music.is_some_and(|m| m.playing), playing, now);
        let bpm = music.map_or(BPM, |m| m.bpm);
        Look { bpm, par: self.par.map(|v| v * controls.level), strobe: controls.strobe, switches: self.switches }.universe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = [0.9, 0.1, 0.1];
    const BLUE: Color = [0.1, 0.1, 0.9];
    const ON: Controls = Controls { level: 1.0, on: true, strobe: false };

    fn at(beats: f64) -> Option<Music> {
        Some(Music { beats, bpm: 120.0, low: 1.0, playing: true })
    }

    fn after(t0: Instant, beats: f64) -> Instant {
        t0 + Duration::from_secs_f64(beats / 2.0)
    }

    fn rig(turn: usize, t0: Instant) -> Rig {
        let mut rig = Rig { turn, ..Default::default() };
        rig.paint(&[RED, BLUE], t0);
        rig.fade = None;
        rig
    }

    #[test]
    fn pulses_on_the_beat_with_the_lows() {
        let t0 = Instant::now();
        let red = |beats: f64, low: f32| rig(0, t0).light(at(beats).map(|m| Music { low, ..m }), ON, t0)[6];
        assert_eq!(red(4.0, 1.0), 255);
        assert!(red(4.0, 1.0) > red(4.3, 1.0) && red(4.3, 1.0) > red(4.9, 1.0));
        assert_eq!(red(4.0, 0.0), red(4.9, 0.0), "steady in a breakdown");
        assert!(red(4.0, 0.0) > 0);
    }

    #[test]
    fn beams_and_ball_change_once_a_bar_at_most() {
        let t0 = Instant::now();
        for turn in 0..SCENES.len() {
            let mut rig = rig(turn, t0);
            let mut last: Option<(Vec<u8>, f64)> = None;
            for i in 0..3200 {
                let beats = i as f64 / 50.0;
                if i % 170 == 0 && i > 0 {
                    rig.advance(0.5, after(t0, beats));
                }
                let u = rig.light(at(beats), ON, after(t0, beats));
                let lit: Vec<u8> = [&u[1..5], &u[9..11]].concat();
                if let Some((before, changed)) = &last
                    && *before != lit
                {
                    assert!(beats - changed >= 2.0, "scene {turn}: changed at beats {changed} and {beats}");
                    last = Some((lit, beats));
                } else if last.is_none() {
                    last = Some((lit, beats));
                }
                assert_eq!((u[0], u[12], u[13]), (0, 0, 0), "manual mode, no strobe");
            }
        }
    }

    #[test]
    fn every_scene_looks_different_and_none_is_dark() {
        let t0 = Instant::now();
        let looks: Vec<_> = (0..SCENES.len()).map(|turn| rig(turn, t0).light(at(0.0), ON, t0)).collect();
        for (i, a) in looks.iter().enumerate() {
            assert!(a[6..9].iter().any(|&v| v > 40), "scene {i} is dark");
            assert!(looks[i + 1..].iter().all(|b| a != b), "scene {i} repeats");
        }
    }

    #[test]
    fn fades_to_the_next_scene_over_the_blend() {
        let t0 = Instant::now();
        let mut rig = rig(0, t0);
        let start = rig.light(at(0.0), ON, t0);
        rig.advance(2.0, t0);
        let frames: Vec<_> = [0.0, 1.0, 2.0, 3.0].iter().map(|s| rig.light(at(0.0), ON, t0 + Duration::from_secs_f32(*s))).collect();
        assert_eq!(frames[0][6..9], start[6..9]);
        assert!(frames[1][6] < frames[0][6] && frames[1][8] > frames[0][8] && frames[1][8] < frames[2][8]);
        assert_eq!(frames[2][6..9], frames[3][6..9]);
    }

    #[test]
    fn goes_dark_at_once_and_strobes_only_when_asked() {
        let t0 = Instant::now();
        let mut rig = rig(5, t0);
        assert!(rig.light(at(0.0), ON, t0)[10] > 0);
        assert_eq!(rig.light(at(0.1), Controls { on: false, ..ON }, t0), [0; 512]);
        assert_eq!(rig.light(at(0.1), Controls { level: 0.0, ..ON }, t0), [0; 512]);
        assert!(rig.light(at(0.2), ON, t0)[10] > 0, "back at once");
        assert!(rig.light(at(0.2), Controls { strobe: true, ..ON }, t0)[12..14].iter().all(|&v| v > 0));
    }

    #[test]
    fn changes_scenes_without_a_beat() {
        let t0 = Instant::now();
        let mut rig = rig(1, t0);
        assert_eq!(rig.light(None, ON, t0)[10], 0);
        rig.advance(0.0, t0);
        assert_eq!(rig.light(None, ON, t0 + HOLD)[10], 255);
    }

    #[test]
    fn rests_when_the_deck_stops() {
        let t0 = Instant::now();
        let mut rig = rig(5, t0);
        let playing = rig.light(at(0.0), ON, t0);
        let stopped = at(1.0).map(|m| Music { playing: false, ..m });
        let u = rig.light(stopped, ON, t0 + HOLD);
        assert!(u[6] < playing[6] && u[6] > 0);
        assert_eq!((u[1], u[10]), (0, 0));
    }
}
