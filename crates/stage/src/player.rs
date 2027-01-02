use crate::pace::Pace;
use crate::picture::Picture;
use crate::registry::{Registry, Scene, Slow};
use crate::resolution::{Plan, Resolution};
use web_time::{Duration, Instant};

const CLEAN: Duration = Duration::from_secs(12);

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Reduced(String),
    Slow(String),
    Stuck(String),
    Froze(String, Duration),
    Resized,
}

impl Trouble {
    /// The scene that must never be dealt again.
    pub fn ban(&self) -> Option<&str> {
        match self {
            Trouble::Slow(name) | Trouble::Stuck(name) | Trouble::Froze(name, _) => Some(name),
            Trouble::Reduced(_) | Trouble::Resized => None,
        }
    }

    /// Whether the scene on air has to go now.
    pub fn over(&self) -> bool {
        matches!(self, Trouble::Slow(_) | Trouble::Stuck(_))
    }
}

/// Every platform's show: the scenes, the picture, and what to do about a
/// scene this device is too slow for.
pub struct Player {
    pub registry: Registry,
    pub picture: Picture,
    resolution: Resolution,
    pace: Pace,
    loaded: Instant,
    sized: Instant,
    drawn: Option<Instant>,
    abandoned: u32,
    struggled: bool,
    resize: bool,
}

impl Player {
    pub fn new(registry: Registry, picture: Picture, resolution: Resolution, hz: f64) -> Self {
        let now = Instant::now();
        Self {
            registry,
            picture,
            resolution,
            pace: Pace::new(Duration::from_secs_f64(1.0 / hz), now),
            loaded: now,
            sized: now,
            drawn: None,
            abandoned: 0,
            struggled: false,
            resize: false,
        }
    }

    /// Play a scene; `Err` says why it cannot, and whether it never will.
    pub fn play(&mut self, scene: &Scene, blend: f32) -> Result<(), Refused> {
        self.load(scene, blend)?;
        self.registry.played(&scene.name);
        Ok(())
    }

    /// Play the scene before this one; if it is refused, this one stays.
    pub fn back(&mut self, blend: f32) -> Option<(Scene, Result<(), Refused>)> {
        let scene = self.registry.before()?;
        let loaded = self.load(&scene, blend);
        match loaded {
            Ok(()) => self.registry.forget_current(),
            Err(_) => self.registry.forget_before(),
        }
        Some((scene, loaded))
    }

    fn load(&mut self, scene: &Scene, blend: f32) -> Result<(), Refused> {
        let loaded = self.picture.load(scene, blend);
        self.took(&scene.name, loaded, scene.kind == crate::Kind::Native)
    }

    /// Note a scene the caller has loaded into the picture itself.
    pub fn took(&mut self, name: &str, loaded: anyhow::Result<()>, native: bool) -> Result<(), Refused> {
        let now = Instant::now();
        let easy = self.sized.elapsed() >= CLEAN && !self.struggled && !self.pace.held();
        self.pace.restart(now);
        if let Err(why) = loaded {
            return Err(Refused { why, forever: self.gave_up() || native });
        }
        if easy && self.resolution.clean_scene() {
            self.resize = true;
        }
        self.resize |= self.resolution.enter(name);
        self.struggled = false;
        self.loaded = now;
        self.sized = now;
        self.picture.set_reduced(self.registry.is_heavy(name));
        Ok(())
    }

    pub fn since_loaded(&self) -> Duration {
        self.loaded.elapsed()
    }

    pub fn playing(&self) -> Option<String> {
        self.registry.current().map(|s| s.name.clone())
    }

    pub fn wait(&mut self) -> Duration {
        self.pace.wait(Instant::now())
    }

    pub fn set_hz(&mut self, hz: f64) {
        self.pace = Pace::new(Duration::from_secs_f64(1.0 / hz), Instant::now());
    }

    pub fn resolution(&self) -> &Resolution {
        &self.resolution
    }

    pub fn pin(&mut self, output: Option<(u32, u32)>, scene: Option<(u32, u32)>) {
        self.resolution.pin(output, scene);
        self.resize = true;
    }

    /// Start from what an earlier run learned about each display.
    pub fn recall(&mut self, learned: String) {
        self.resolution.recall_from(learned);
        self.resize = true;
    }

    pub fn set_display(&mut self, size: (u32, u32), hz: Option<f64>) -> bool {
        if let Some(hz) = hz.filter(|hz| *hz > 1.0) {
            self.set_hz(hz);
        }
        let changed = self.resolution.set_display(size);
        self.resize |= changed;
        changed
    }

    /// Nobody can see the picture, so how fast it is drawn says nothing.
    pub fn unseen(&mut self) {
        let now = Instant::now();
        self.pace.restart(now);
        self.drawn = Some(now);
    }

    /// The sizes to draw at from now on, once after each change.
    pub fn resized(&mut self) -> anyhow::Result<Option<Plan>> {
        if !self.resize {
            return Ok(None);
        }
        let plan = self.resolution.plan();
        let taken = self.picture.set_size(plan.scene);
        if matches!(taken, Ok(false)) {
            return Ok(None);
        }
        self.resize = false;
        self.sized = Instant::now();
        self.pace.restart(self.sized);
        taken.map(|_| Some(plan))
    }

    fn gave_up(&mut self) -> bool {
        let abandoned = self.picture.milkdrop().abandoned();
        std::mem::replace(&mut self.abandoned, abandoned) != abandoned
    }

    /// After each frame: what is wrong with the scene on air, if anything.
    /// `changing` is whether scenes change by themselves; one picked by hand
    /// stays, however slow.
    pub fn tend(&mut self, changing: bool) -> Option<Trouble> {
        let now = Instant::now();
        if self.picture.milkdrop().loading() {
            self.loaded = now;
            self.pace.restart(now);
        }
        if self.gave_up() {
            let name = self.playing()?;
            self.registry.forget_current();
            return Some(Trouble::Stuck(name));
        }
        let stall = self.drawn.replace(now).and_then(|drawn| autopilot::froze(self.loaded, drawn, now));
        if let (Some(stall), Some(name)) = (stall, self.playing()) {
            return Some(Trouble::Froze(name, stall));
        }
        if !self.pace.too_slow(now) && !(self.pace.held() && self.resolution.wants_full_rate()) {
            if self.resolution.by_scene() && !self.pace.held() && !self.struggled && now - self.sized >= CLEAN {
                self.sized = now;
                self.resize |= self.resolution.clean_scene();
            }
            return None;
        }
        let (scene, verdict) = self.registry.slow()?;
        self.struggled = true;
        if self.resolution.slow_scene(&scene.name) {
            self.registry.forgive_heavy();
            self.picture.set_reduced(false);
            self.resize = true;
            return Some(Trouble::Resized);
        }
        match verdict {
            Slow::Drop if changing => {
                self.registry.forget_current();
                Some(Trouble::Slow(scene.name))
            }
            Slow::Drop => {
                self.pace.restart(now);
                None
            }
            Slow::Reduce => {
                self.picture.set_reduced(true);
                self.pace.restart(now);
                Some(Trouble::Reduced(scene.name))
            }
        }
    }
}

#[derive(Debug)]
pub struct Refused {
    pub why: anyhow::Error,
    pub forever: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{QUIET, Setup};
    use crate::registry::{Kind, Tags};
    use crate::resolution::Tier;

    #[test]
    fn a_refused_scene_leaves_the_one_on_air() {
        let dir = std::env::temp_dir().join(format!("stage-player-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let scenes = ["a", "b", "gone", "native/gone"].map(|name| Scene {
            name: name.into(),
            kind: if scene::is_native(name) { Kind::Native } else { Kind::Milkdrop(dir.join(name).with_extension("milk")) },
        });
        for name in ["a", "b"] {
            std::fs::write(dir.join(name).with_extension("milk"), QUIET).unwrap();
        }
        let gpu = render::Gpu::headless().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../milkdrop/root");
        let size = (64, 36);
        let setup = Setup { root, presets: Some(dir.clone()), quiet: dir.join("quiet.milk"), size, seed: 1, mesh: 16 };
        let picture = Picture::new(&gpu, setup).unwrap();
        let mut player = Player::new(Registry::new(scenes.to_vec(), &Tags::new(), &[], 1), picture, Resolution::new(size, Tier::Low, None), 60.0);
        let [a, b, gone, native] = &scenes;
        let piece = pack::Piece { kind: pack::Kind::Preset, name: "deep/quiet one".into(), file: "presets/q.milk".into(), thumb: None };
        let manifest = pack::Manifest { is: pack::TYPE.into(), id: "stage-test".into(), name: "T".into(), author: String::new(), version: 1, pieces: vec![piece] };
        pack::shelf().open(&dir.join("packs"));
        pack::shelf().add(&pack::build(manifest, &[("presets/q.milk", QUIET.as_bytes())]).unwrap(), "", "").unwrap();
        let packed = |name: &str| Scene { name: name.into(), kind: Kind::Milkdrop(Default::default()) };
        player.play(&packed("deep/quiet one"), 0.0).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("on-air.1.milk")).unwrap(), QUIET);
        assert!(player.play(&packed("not held"), 0.0).is_err());
        pack::shelf().remove("stage-test").unwrap();
        player.play(a, 0.0).unwrap();
        assert!(!player.play(gone, 0.0).unwrap_err().forever);
        assert!(player.play(native, 0.0).unwrap_err().forever);
        assert_eq!(player.playing().as_deref(), Some("a"));
        player.registry.played("gone");
        player.play(b, 0.0).unwrap();
        let (tried, went) = player.back(0.0).unwrap();
        assert_eq!((tried.name.as_str(), went.is_err(), player.playing().as_deref()), ("gone", true, Some("b")));
        assert!(player.back(0.0).unwrap().1.is_ok());
        assert_eq!(player.playing().as_deref(), Some("a"));
        assert!(player.back(0.0).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
