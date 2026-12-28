use crate::{Cue, Moment};
use serde::{Deserialize, Serialize};
use web_time::{Duration, Instant};

pub const CUE_BLEND: f32 = 0.5;
const LATE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Dials {
    pub art: bool,
    pub art_opacity: f32,
    pub art_warp: f32,
    pub auto_switch: bool,
    pub autopilot: bool,
    pub viz_opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mix {
    viz: f32,
    art: f32,
    warp: f32,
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
    fn of(s: &Dials) -> Self {
        Self { viz: s.viz_opacity, art: s.art_opacity, warp: s.art_warp }
    }

    fn apply(self, s: &mut Dials) {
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
    pub fn set(&mut self, on: bool, s: &mut Dials) -> Option<bool> {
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

    pub fn mix(&mut self, s: &mut Dials, moment: Option<Moment>) {
        let mut mix = match moment {
            Some(Moment::Breakdown) => CALM,
            Some(Moment::Drop) => FULL,
            _ => {
                self.turn += 1;
                MIXES[(self.turn - 1) % MIXES.len()]
            }
        };
        if !s.art {
            mix.viz = 1.0;
        }
        mix.apply(s);
        self.mixed = Some(mix);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_on_cues_and_gives_the_faders_back() {
        let mut s = Dials { art: true, viz_opacity: 0.9, art_opacity: 0.7, art_warp: 0.2, ..Default::default() };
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
            let mut s = Dials { auto_switch: auto, ..Default::default() };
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
        let mut s = Dials { viz_opacity: 1.0, ..Default::default() };
        let mut a = Autopilot::default();
        a.set(true, &mut s);
        for _ in 0..MIXES.len() {
            a.mix(&mut s, None);
            assert_eq!(s.viz_opacity, 1.0);
        }
    }

    #[test]
    fn a_breakdown_is_calmer_than_a_drop() {
        let mut s = Dials { art: true, ..Default::default() };
        let mut a = Autopilot::default();
        a.set(true, &mut s);
        a.mix(&mut s, Some(Moment::Breakdown));
        assert_eq!(Mix::of(&s), CALM);
        a.mix(&mut s, Some(Moment::Drop));
        assert_eq!(Mix::of(&s), FULL);
    }
}
