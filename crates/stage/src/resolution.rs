use std::collections::BTreeMap;
use std::path::PathBuf;

const STEPS: [(u32, u32); 6] = [(640, 360), (960, 540), (1280, 720), (1600, 900), (1920, 1080), (2560, 1440)];
const SLOW_SCENES: usize = 3;
const FORGIVEN_AFTER: u32 = 2;
const CLEAN_SCENES: u32 = 8;
/// Above this step a scene has to keep the display's full rate; at it or below, half will do.
const SHARP: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Low,
    Mid,
    High,
}

impl Tier {
    pub fn of(info: &wgpu::AdapterInfo) -> Self {
        Self::named(&info.name, info.device_type, cfg!(target_pointer_width = "32") && cfg!(not(target_arch = "wasm32")))
    }

    fn named(name: &str, kind: wgpu::DeviceType, narrow: bool) -> Self {
        const LOW: [&str; 7] = ["Mali-4", "Mali-T", "Mali-G31", "Mali-G51", "Mali-G52", "PowerVR", "VideoCore"];
        const HIGH: [&str; 5] = ["Apple", "Immortalis", "Mali-G7", "Adreno (TM) 7", "Adreno (TM) 8"];
        if narrow || kind == wgpu::DeviceType::Cpu || LOW.iter().any(|n| name.contains(n)) {
            Tier::Low
        } else if kind == wgpu::DeviceType::DiscreteGpu || HIGH.iter().any(|n| name.contains(n)) {
            Tier::High
        } else {
            Tier::Mid
        }
    }

    /// From the vendor and architecture a browser gives, which are all it says.
    pub fn of_browser(gpu: &str, touch: bool) -> Self {
        const STRONG: [&str; 3] = ["apple", "nvidia", "amd"];
        if gpu.contains("swiftshader") {
            Tier::Low
        } else if !touch && STRONG.iter().any(|n| gpu.contains(n)) {
            Tier::High
        } else {
            Tier::Mid
        }
    }

    fn output(self) -> (u32, u32) {
        match self {
            Tier::Low => (1280, 720),
            Tier::Mid => (1920, 1080),
            Tier::High => (3840, 2160),
        }
    }

    fn step(self) -> usize {
        match self {
            Tier::Low => 1,
            Tier::Mid => 2,
            Tier::High => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub output: (u32, u32),
    pub scene: (u32, u32),
}

pub struct Resolution {
    display: (u32, u32),
    tier: Tier,
    step: usize,
    ceiling: usize,
    clean: u32,
    slow: Vec<String>,
    kept: Option<PathBuf>,
    learned: String,
    scene: String,
    scenes: BTreeMap<String, (usize, usize)>,
    pinned: [Option<(u32, u32)>; 2],
}

fn pixels((w, h): (u32, u32)) -> u64 {
    u64::from(w) * u64::from(h)
}

fn fit(display: (u32, u32), budget: (u32, u32)) -> (u32, u32) {
    if pixels(display) <= pixels(budget) {
        return display;
    }
    let k = (pixels(budget) as f64 / pixels(display) as f64).sqrt();
    let side = |n: u32| ((f64::from(n) * k / 2.0).round() as u32 * 2).max(16);
    (side(display.0), side(display.1))
}

impl Resolution {
    pub fn new(display: (u32, u32), tier: Tier, kept: Option<PathBuf>) -> Self {
        let learned = kept.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let mut me = Self { display: (display.0.max(1), display.1.max(1)), tier, step: 0, ceiling: 0, clean: 0, slow: vec![], kept, learned, scene: String::new(), scenes: BTreeMap::new(), pinned: [None; 2] };
        me.recall();
        me
    }

    /// What it has found out about each display, for a caller with no files.
    pub fn learned(&self) -> &str {
        &self.learned
    }

    pub fn recall_from(&mut self, learned: String) {
        self.learned = learned;
        self.recall();
    }

    fn top(&self) -> usize {
        STEPS.iter().position(|s| pixels(*s) >= pixels(self.display)).unwrap_or(STEPS.len() - 1)
    }

    fn key(&self) -> String {
        format!("{}x{}", self.display.0, self.display.1)
    }

    fn recall(&mut self) {
        let top = self.top();
        let key = self.key();
        let mut display = None;
        self.scenes.clear();
        for line in self.learned.lines() {
            let mut words = line.splitn(4, ' ');
            if words.next() != Some(&key) {
                continue;
            }
            let mut number = || words.next()?.parse::<usize>().ok();
            let (Some(step), Some(ceiling)) = (number(), number()) else { continue };
            match words.next() {
                Some(scene) => _ = self.scenes.insert(scene.to_owned(), (step, ceiling)),
                None => display = Some((step, ceiling)),
            }
        }
        let learned = if self.by_scene() { self.scenes.get(&self.scene).copied() } else { display };
        let (step, ceiling) = learned.unwrap_or((self.tier.step(), top));
        self.ceiling = ceiling.min(top);
        self.step = step.min(self.ceiling);
        self.clean = 0;
        self.slow.clear();
    }

    fn keep(&mut self) {
        let key = self.key();
        let scene = if self.by_scene() { Some(self.scene.as_str()) } else { None };
        let mut lines: Vec<&str> = self
            .learned
            .lines()
            .filter(|l| {
                let mut words = l.splitn(4, ' ');
                words.next() != Some(&key) || words.nth(2) != scene
            })
            .collect();
        let line = match scene {
            Some(scene) => format!("{key} {} {} {scene}", self.step, self.ceiling),
            None => format!("{key} {} {}", self.step, self.ceiling),
        };
        lines.push(&line);
        self.learned = lines.join("\n") + "\n";
        if let Some(file) = &self.kept {
            let _ = std::fs::write(file, &self.learned);
        }
    }

    /// A weak device draws each scene as sharp as that scene allows, so a heavy one never blurs the rest.
    pub fn by_scene(&self) -> bool {
        self.tier == Tier::Low && self.pinned[1].is_none()
    }

    /// The scene on air from now on; whether it is drawn at another size than the last.
    pub fn enter(&mut self, name: &str) -> bool {
        if !self.by_scene() || self.scene == name {
            return false;
        }
        let was = self.step;
        name.clone_into(&mut self.scene);
        self.recall();
        self.step != was
    }

    /// Whether the scene on air is drawn sharper than it may be at half the display's rate.
    pub fn wants_full_rate(&self) -> bool {
        self.by_scene() && self.step > SHARP
    }

    pub fn set_display(&mut self, display: (u32, u32)) -> bool {
        if display == self.display || display.0 == 0 || display.1 == 0 {
            return false;
        }
        self.display = display;
        self.recall();
        true
    }

    pub fn plan(&self) -> Plan {
        let [output, scene] = self.pinned;
        let output = output.unwrap_or_else(|| fit(self.display, self.tier.output()));
        Plan { output, scene: scene.unwrap_or_else(|| fit(output, STEPS[self.step])) }
    }

    pub fn pin(&mut self, output: Option<(u32, u32)>, scene: Option<(u32, u32)>) {
        self.pinned = [output, scene];
    }

    /// Lower the resolution once enough different scenes were too slow at it.
    pub fn slow_scene(&mut self, name: &str) -> bool {
        self.clean = 0;
        if self.by_scene() {
            return self.step_down();
        }
        if !self.slow.iter().any(|n| n == name) {
            self.slow.push(name.to_owned());
        }
        if self.slow.len() < SLOW_SCENES || self.step == 0 || self.pinned[1].is_some() {
            return false;
        }
        self.step_down()
    }

    fn step_down(&mut self) -> bool {
        if self.step == 0 {
            return false;
        }
        self.step -= 1;
        self.ceiling = self.step;
        self.slow.clear();
        self.keep();
        true
    }

    pub fn clean_scene(&mut self) -> bool {
        self.clean += 1;
        if self.clean >= FORGIVEN_AFTER {
            self.slow.clear();
        }
        let enough = if self.by_scene() { 1 } else { CLEAN_SCENES };
        if self.clean < enough || self.step >= self.ceiling || self.pinned[1].is_some() {
            return false;
        }
        self.step += 1;
        self.clean = 0;
        self.keep();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other};

    #[test]
    fn knows_a_weak_gpu_from_a_strong_one() {
        for (name, kind, narrow, want) in [
            ("Apple M1 Pro", IntegratedGpu, false, Tier::High),
            ("Apple A17 Pro GPU", IntegratedGpu, false, Tier::High),
            ("Mali-G31", IntegratedGpu, false, Tier::Low),
            ("Mali-G715", IntegratedGpu, true, Tier::Low),
            ("Mali-G715", IntegratedGpu, false, Tier::High),
            ("Adreno (TM) 619", IntegratedGpu, false, Tier::Mid),
            ("Adreno (TM) 740", IntegratedGpu, false, Tier::High),
            ("Intel(R) Arc(tm) Graphics", IntegratedGpu, false, Tier::Mid),
            ("NVIDIA GeForce RTX 4070", DiscreteGpu, false, Tier::High),
            ("llvmpipe", Cpu, false, Tier::Low),
            ("", Other, false, Tier::Mid),
        ] {
            assert_eq!(Tier::named(name, kind, narrow), want, "{name}");
        }
    }

    #[test]
    fn plans_for_the_display_in_its_own_shape() {
        for (display, tier, output, scene) in [
            ((3840, 2160), Tier::High, (3840, 2160), (1920, 1080)),
            ((1920, 1080), Tier::High, (1920, 1080), (1920, 1080)),
            ((1920, 1080), Tier::Mid, (1920, 1080), (1280, 720)),
            ((1920, 1080), Tier::Low, (1280, 720), (960, 540)),
            ((854, 480), Tier::Low, (854, 480), (854, 480)),
        ] {
            assert_eq!(Resolution::new(display, tier, None).plan(), Plan { output, scene }, "{display:?} {tier:?}");
        }
        let phone = Resolution::new((1179, 2556), Tier::High, None).plan();
        assert_eq!(phone.output, (1179, 2556));
        let aspect = |(w, h): (u32, u32)| f64::from(w) / f64::from(h);
        assert!((aspect(phone.scene) - aspect(phone.output)).abs() < 0.005, "{phone:?}");
        assert!(pixels(phone.scene) <= pixels((1920, 1080)) * 101 / 100);
    }

    #[test]
    fn steps_down_when_scenes_keep_being_slow() {
        let mut r = Resolution::new((1920, 1080), Tier::Mid, None);
        assert!(!r.slow_scene("a") && !r.slow_scene("b"));
        assert!(r.slow_scene("c"));
        assert_eq!(r.plan().scene, (960, 540));
        for _ in 0..30 {
            assert!(!r.clean_scene(), "a step that was too slow is not tried again");
        }
    }

    #[test]
    fn one_slow_scene_among_good_ones_changes_nothing() {
        let mut r = Resolution::new((1920, 1080), Tier::High, None);
        for i in 0..10 {
            assert!(!r.slow_scene(&i.to_string()));
            assert!(!r.clean_scene() && !r.clean_scene());
        }
    }

    #[test]
    fn one_slow_scene_held_on_air_changes_nothing() {
        let mut r = Resolution::new((1920, 1080), Tier::High, None);
        assert!((0..50).all(|_| !r.slow_scene("held")));
    }

    #[test]
    fn steps_up_after_a_run_of_good_scenes_to_the_display_at_most() {
        let mut r = Resolution::new((1920, 1080), Tier::Mid, None);
        let ups = (0..100).filter(|_| r.clean_scene()).count();
        assert_eq!((ups, r.plan().scene), (2, (1920, 1080)));
    }

    #[test]
    fn remembers_each_display() {
        let file = std::env::temp_dir().join(format!("stage-resolution-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut r = Resolution::new((1920, 1080), Tier::Mid, Some(file.clone()));
        for name in ["a", "b", "c"] {
            r.slow_scene(name);
        }
        assert!(r.set_display((3840, 2160)));
        assert_eq!(r.plan().scene, (1280, 720));
        let again = Resolution::new((1920, 1080), Tier::Mid, Some(file.clone()));
        assert_eq!(again.plan().scene, (960, 540));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_weak_device_learns_each_scene_by_itself() {
        let mut r = Resolution::new((1920, 1080), Tier::Low, None);
        r.enter("heavy");
        assert!(r.slow_scene("heavy"));
        assert_eq!(r.plan().scene, (640, 360));
        assert!(!r.slow_scene("heavy"), "nothing lower to try");
        assert!(!r.clean_scene(), "a step that was too slow is not tried again");
        assert!(r.enter("light"));
        assert_eq!(r.plan().scene, (960, 540));
        assert!(!r.wants_full_rate());
        assert!(r.clean_scene());
        assert_eq!(r.plan().scene, (1280, 720));
        assert!(r.wants_full_rate());
        assert!(r.enter("heavy"));
        let mut again = Resolution::new((1920, 1080), Tier::Low, None);
        again.recall_from(r.learned().to_owned());
        again.enter("light");
        assert_eq!(again.plan().scene, (1280, 720));
        again.enter("heavy");
        assert_eq!(again.plan().scene, (640, 360));
    }

    #[test]
    fn a_weak_device_forgets_the_one_size_it_once_kept_for_every_scene() {
        let mut r = Resolution::new((1920, 1080), Tier::Low, None);
        r.recall_from("1920x1080 0 0\n1920x1080 2 4 native/a scene with spaces\n".into());
        r.enter("other");
        assert_eq!(r.plan().scene, (960, 540));
        r.enter("native/a scene with spaces");
        assert_eq!(r.plan().scene, (1280, 720));
    }
}
