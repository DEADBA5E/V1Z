use hud::Telemetry;
use render::FrameStats;
use std::collections::VecDeque;
use std::time::Instant;

pub struct Audio {
    pub waveform: Vec<u8>,
    pub spectrum: Vec<u8>,
    pub bass: f32,
    pub mid: f32,
    pub treb: f32,
}

impl Audio {
    pub fn synthetic(t: f64) -> Self {
        let beat = (1.0 - (t * 2.0).fract()).powi(3) as f32;
        let waveform = (0..1024)
            .map(|i| {
                let x = i as f64 / 1024.0;
                let v = (x * 40.0 + t * 9.0).sin() * 0.5 * beat as f64 + (x * 230.0 - t * 30.0).sin() * 0.2;
                ((v * 127.0) as i8) as u8
            })
            .collect();
        let spectrum = (0..512)
            .map(|i| {
                let f = i as f32 / 512.0;
                (255.0 * ((1.0 - f).powi(3) * (0.4 + 0.6 * beat) + 0.1 * ((f * 50.0 + t as f32 * 3.0).sin() * 0.5 + 0.5))).min(255.0) as u8
            })
            .collect();
        Self { waveform, spectrum, bass: 0.6 + beat, mid: 0.8 + 0.2 * (t as f32 * 1.7).sin(), treb: 0.7 + 0.3 * (t as f32 * 3.1).sin() }
    }
}

pub struct Meter {
    intervals: VecDeque<f32>,
    frames: u64,
    start: Instant,
}

impl Default for Meter {
    fn default() -> Self {
        Self { intervals: VecDeque::with_capacity(60), frames: 0, start: Instant::now() }
    }
}

impl Meter {
    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn sample(&mut self, s: &FrameStats, audio: &Audio) -> Telemetry {
        self.frames += 1;
        if s.interval_ms > 0.0 {
            if self.intervals.len() == 60 {
                self.intervals.pop_front();
            }
            self.intervals.push_back(s.interval_ms);
        }
        let avg = self.intervals.iter().sum::<f32>() / self.intervals.len().max(1) as f32;
        Telemetry {
            seq: s.index as u32,
            time: self.start.elapsed().as_secs_f64(),
            frame: s.index as u32,
            fps: if avg > 0.0 { 1000.0 / avg } else { 0.0 },
            cpu_ms: s.cpu_ms,
            gpu_ms: s.gpu_ms,
            missed: s.missed as u32,
            bass: audio.bass,
            mid: audio.mid,
            treb: audio.treb,
            waveform: audio.waveform.clone().into(),
            spectrum: audio.spectrum.clone().into(),
        }
    }
}
