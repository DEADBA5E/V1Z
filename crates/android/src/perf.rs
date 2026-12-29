//! Where a frame's time goes: each phase's mean and worst, said to the hub's
//! log every ten seconds. Costs a handful of clock reads a frame.

use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(10);

pub struct Perf {
    since: Instant,
    last: Instant,
    frame: Instant,
    frames: u32,
    /// The longest gap between two frames, and how many ran past 20 ms.
    gap: (Duration, u32),
    phases: Vec<(&'static str, Duration, Duration)>,
    /// Times measured elsewhere (the GPU's own, MilkDrop's step): total and worst, ms.
    gauges: Vec<(&'static str, f64, f32)>,
}

impl Default for Perf {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            since: now,
            last: now,
            frame: now,
            frames: 0,
            gap: (Duration::ZERO, 0),
            phases: vec![],
            gauges: vec![],
        }
    }
}

impl Perf {
    /// A frame begins.
    pub fn start(&mut self) {
        let now = Instant::now();
        let gap = now - self.frame;
        self.gap.0 = self.gap.0.max(gap);
        self.gap.1 += u32::from(gap > Duration::from_millis(20));
        self.frame = now;
        self.last = now;
        self.frames += 1;
    }

    /// The phase named has just ended.
    pub fn mark(&mut self, name: &'static str) {
        let now = Instant::now();
        let took = now - self.last;
        self.last = now;
        match self.phases.iter_mut().find(|p| p.0 == name) {
            Some(p) => {
                p.1 += took;
                p.2 = p.2.max(took);
            }
            None => self.phases.push((name, took, took)),
        }
    }

    /// A time measured elsewhere, in ms a frame.
    pub fn gauge(&mut self, name: &'static str, ms: f32) {
        match self.gauges.iter_mut().find(|g| g.0 == name) {
            Some(g) => {
                g.1 += f64::from(ms);
                g.2 = g.2.max(ms);
            }
            None => self.gauges.push((name, f64::from(ms), ms)),
        }
    }

    /// The ten seconds' account, when they are up.
    pub fn said(&mut self) -> Option<String> {
        let span = self.since.elapsed();
        if span < EVERY || self.frames == 0 {
            return None;
        }
        let n = f64::from(self.frames);
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let mut line = format!(
            "{:.1} fps, worst gap {:.0} ms, {} over 20 ms;",
            n / span.as_secs_f64(),
            ms(self.gap.0),
            self.gap.1
        );
        // the work of a frame: every phase but the wait for the display
        let busy: Duration = self
            .phases
            .iter()
            .filter(|p| p.0 != "wait")
            .map(|p| p.1)
            .sum();
        line += &format!(" busy {:.1} ms a frame;", ms(busy) / n);
        for (name, total, worst) in &self.gauges {
            line += &format!(" {name} {:.1}/{worst:.0}", total / n);
        }
        line += ";";
        for (name, total, worst) in &self.phases {
            line += &format!(" {name} {:.2}/{:.0}", ms(*total) / n, ms(*worst));
        }
        *self = Self::default();
        Some(line)
    }
}
