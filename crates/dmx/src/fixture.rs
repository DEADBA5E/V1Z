use crate::color::Color;
use crate::sender::Universe;

pub const ADDRESS: usize = 1;
const SLOWEST: (f32, f32) = (60.0, 40.0);
const FASTEST: (f32, f32) = (180.0, 160.0);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beams {
    pub red: [bool; 2],
    pub green: bool,
    pub blue: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Switches {
    pub ball: bool,
    pub beams: Beams,
    pub uv: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub bpm: f32,
    pub par: Color,
    pub strobe: bool,
    pub switches: Switches,
}

fn speed(bpm: f32) -> u8 {
    let k = ((bpm - SLOWEST.0) / (FASTEST.0 - SLOWEST.0)).clamp(0.0, 1.0);
    (SLOWEST.1 + (FASTEST.1 - SLOWEST.1) * k) as u8
}

impl Look {
    pub fn channels(&self) -> [u8; 14] {
        let on = |on: bool| if on { 255 } else { 0 };
        let turn = |on: bool| if on { speed(self.bpm) } else { 0 };
        let [r, g, b] = self.par.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let Switches { ball, beams, uv } = self.switches;
        [
            0,
            on(beams.red[0]),
            on(beams.red[1]),
            on(beams.green),
            on(beams.blue),
            turn(beams != Beams::default()),
            r,
            g,
            b,
            on(uv),
            on(ball),
            turn(ball),
            on(self.strobe),
            turn(self.strobe),
        ]
    }

    pub fn universe(&self) -> Universe {
        let mut out = [0; 512];
        out[ADDRESS - 1..][..14].copy_from_slice(&self.channels());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_channel_chart() {
        let par = Look { par: [1.0, 0.5, 0.0], ..Default::default() };
        assert_eq!(par.channels(), [0, 0, 0, 0, 0, 0, 255, 128, 0, 0, 0, 0, 0, 0]);
        let beams = Beams { red: [true, false], green: false, blue: true };
        let all = Look { bpm: 120.0, par: [0.0; 3], strobe: true, switches: Switches { ball: true, beams, uv: true } };
        assert_eq!(all.channels(), [0, 255, 0, 0, 255, 100, 0, 0, 0, 255, 255, 100, 255, 100]);
        assert_eq!(all.universe()[14..], [0; 498]);
    }

    #[test]
    fn motors_never_stop_while_lit() {
        assert_eq!([0.0, 60.0, 180.0, 999.0].map(speed), [40, 40, 160, 160]);
    }
}
