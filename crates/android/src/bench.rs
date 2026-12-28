use render::{FrameStats, Gpu};
use std::time::{Duration, Instant};

const SETTLE: Duration = Duration::from_millis(1500);

pub struct Bench {
    busy: Vec<f32>,
    cpu: Vec<f32>,
    finish: bool,
    hold: Duration,
    intervals: Vec<f32>,
    name: String,
    start: Instant,
    worst: f32,
}

fn percentile(v: &mut [f32], p: f32) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(((v.len().saturating_sub(1)) as f32 * p) as usize).copied().unwrap_or(0.0)
}

fn mean(v: &[f32]) -> f32 {
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

impl Bench {
    pub fn from_properties() -> Option<Self> {
        let hold = crate::property("debug.v1z.bench")?.parse::<f32>().ok().filter(|s| *s > 0.0)?;
        Some(Self {
            busy: vec![],
            cpu: vec![],
            finish: crate::property("debug.v1z.finish").as_deref() == Some("1"),
            hold: Duration::from_secs_f32(hold),
            intervals: vec![],
            name: String::new(),
            start: Instant::now(),
            worst: 0.0,
        })
    }

    pub fn start(&mut self, name: String) {
        self.busy.clear();
        self.cpu.clear();
        self.intervals.clear();
        self.name = name;
        self.start = Instant::now();
        self.worst = 0.0;
    }

    pub fn frame(&mut self, gpu: &Gpu, stats: &FrameStats) -> bool {
        let wait = Instant::now();
        if self.finish {
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        }
        let elapsed = self.start.elapsed();
        if elapsed < SETTLE {
            self.worst = self.worst.max(stats.interval_ms);
            return false;
        }
        self.busy.push(stats.cpu_ms + wait.elapsed().as_secs_f32() * 1000.0);
        self.cpu.push(stats.cpu_ms);
        self.intervals.push(stats.interval_ms);
        if elapsed < SETTLE + self.hold {
            return false;
        }
        eprintln!(
            "bench\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.0}\t{}",
            1000.0 / mean(&self.intervals).max(0.001),
            percentile(&mut self.intervals, 0.95),
            mean(&self.cpu),
            mean(&self.busy),
            percentile(&mut self.busy, 0.95),
            self.worst,
            self.name
        );
        true
    }
}
