#![cfg(target_arch = "wasm32")]

mod autopilot;
mod wasi;

use render::{Compositor, FrameInfo, Gpu, Options, Scene, Target};
use stage::{Heard, Kind, Picture, Player, Refused, Registry, Resolution, SKIP, Setup, Tags, Tier, Trouble};
use std::path::Path;
use wasm_bindgen::prelude::*;

const ROOT: &str = "/milkdrop";
const QUIET: &str = "/quiet.milk";
const SLOWEST_HZ: f64 = 50.0;

unsafe extern "C" {
    fn __wasm_call_ctors();
}

fn err(e: anyhow::Error) -> JsError {
    JsError::new(&format!("{e:#}"))
}

#[wasm_bindgen]
pub fn add_file(path: &str, data: Vec<u8>) {
    wasi::add_file(path, data);
}

#[wasm_bindgen]
pub fn has_file(path: &str) -> bool {
    wasi::has_file(path)
}

#[wasm_bindgen]
pub fn window_size() -> usize {
    milkdrop::window_size()
}

struct Air {
    player: Player,
    audio: Option<(Vec<u8>, Vec<u8>)>,
    accents: [[f32; 3]; 3],
    messages: Vec<String>,
    banned: Vec<String>,
}

impl Air {
    fn ban(&mut self, name: &str, why: &str) {
        self.messages.push(format!("{why}, won't play again: {name}"));
        let _ = self.player.registry.avoid(name);
        self.banned.push(name.to_owned());
    }
}

impl Scene for Air {
    fn render(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, info: &FrameInfo) {
        let heard = Heard { audio: self.audio.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice())), accents: self.accents, ..Heard::default() };
        if let Err(e) = self.player.picture.frame(gpu, enc, target, info, &heard) {
            self.messages.push(format!("{e:#}"));
        }
    }

    fn warp(&mut self) -> Option<(&[[f32; 2]], u32, u32)> {
        self.player.picture.warp()
    }
}

fn scene(name: &str) -> stage::Scene {
    let kind = if scene::is_native(name) { Kind::Native } else { Kind::Milkdrop(format!("/presets/{name}.milk").into()) };
    stage::Scene { name: name.to_owned(), kind }
}

fn registry(names: Vec<String>, skipped: Vec<String>, seed: u32) -> Registry {
    let skip = SKIP.map(String::from);
    let tags: Tags = skipped.into_iter().map(|name| (name, vec![skip[0].clone()])).collect();
    Registry::new(names.iter().map(|n| scene(n)).collect(), &tags, &skip, seed.into())
}

#[wasm_bindgen]
pub struct Frame {
    pub cpu_ms: f32,
    pub gpu_ms: f32,
    pub interval_ms: f32,
    pub missed: u32,
    pub bass: f32,
    pub mid: f32,
    pub treb: f32,
    waveform: Vec<u8>,
    spectrum: Vec<u8>,
}

#[wasm_bindgen]
impl Frame {
    #[wasm_bindgen(getter)]
    pub fn waveform(&self) -> Vec<u8> {
        self.waveform.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn spectrum(&self) -> Vec<u8> {
        self.spectrum.clone()
    }
}

#[wasm_bindgen]
pub struct Viz {
    comp: Compositor,
    air: Air,
    seed: u32,
}

#[wasm_bindgen]
impl Viz {
    pub async fn create(canvas: web_sys::HtmlCanvasElement, gpu: &str, touch: bool, seed: u32) -> Result<Viz, JsError> {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| unsafe { __wasm_call_ctors() });
        let resolution = Resolution::new((canvas.width(), canvas.height()), Tier::of_browser(gpu, touch), None);
        let plan = resolution.plan();
        let instance = render::instance();
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| err(e.into()))?;
        let target = Target::Window { instance, surface, refresh_mhz: 60_000 };
        let comp = Compositor::create(Options { target, size: plan.output, scene_size: plan.scene, frame_latency: 1, grade_table: false }).await.map_err(err)?;
        wasi::add_file(QUIET, stage::QUIET.into());
        let setup = Setup { root: ROOT.into(), presets: None, quiet: QUIET.into(), size: plan.scene, seed, mesh: milkdrop::MESH };
        let picture = Picture::new(comp.gpu(), setup).map_err(err)?;
        let player = Player::new(registry(vec![], vec![], seed), picture, resolution, 60.0);
        let accents = render::art::scene_accents("");
        Ok(Viz { comp, air: Air { player, audio: None, accents, messages: vec![], banned: vec![] }, seed })
    }

    pub fn adapter(&self) -> String {
        let info = self.comp.gpu().adapter.get_info();
        format!("{} {}", info.vendor, info.name).trim().to_string()
    }

    /// The scenes to deal from, less the ones to pass over.
    pub fn set_scenes(&mut self, names: Vec<String>, skipped: Vec<String>) {
        self.air.player.registry = registry(names, skipped, self.seed);
    }

    pub fn deal(&mut self) -> Option<String> {
        self.air.player.registry.next().map(|s| s.name)
    }

    /// Play a scene. One that is a shader file comes with its source.
    pub fn load(&mut self, name: &str, blend_seconds: f32, source: Option<String>) -> Result<(), JsError> {
        let scene = scene(name);
        let player = &mut self.air.player;
        let loaded = match &scene.kind {
            Kind::Native => player.picture.load_native(name, source.as_deref()),
            Kind::Milkdrop(path) => player.picture.load_preset(path, blend_seconds),
        };
        if let Err(Refused { why, forever }) = player.took(name, loaded, scene.kind == Kind::Native) {
            if forever {
                self.air.ban(name, "does not compile here");
            }
            return Err(err(why));
        }
        player.registry.add(scene);
        player.registry.played(name);
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.air.player.set_display((width, height), None);
    }

    /// Draw scenes at this size whatever the display, for a page that shows
    /// one it has chosen.
    pub fn pin_scene(&mut self, width: u32, height: u32) {
        self.air.player.pin(None, Some((width, height)));
    }

    /// The sizes it draws at: the output's, then the scene's.
    pub fn sizes(&self) -> Vec<u32> {
        let ((w, h), (sw, sh)) = (self.comp.size(), self.air.player.picture.drawn());
        vec![w, h, sw, sh]
    }

    pub fn learned(&self) -> String {
        self.air.player.resolution().learned().to_owned()
    }

    pub fn recall(&mut self, learned: String) {
        self.air.player.recall(learned);
    }

    pub fn unseen(&mut self) {
        self.air.player.unseen();
    }

    /// After each frame: whether the scene on air has to go. `changing` is
    /// whether scenes change by themselves.
    pub fn tend(&mut self, changing: bool) -> bool {
        let air = &mut self.air;
        let mut over = false;
        for (name, why) in scenes::caught::late() {
            over |= air.player.playing().as_ref() == Some(&name);
            air.ban(&name, &why);
        }
        let Some(trouble) = air.player.tend(changing) else { return over };
        let why = match &trouble {
            Trouble::Reduced(name) => {
                air.messages.push(format!("drawing at a lower resolution: {name}"));
                String::new()
            }
            Trouble::Froze(_, stall) => format!("froze for {:.1} s", stall.as_secs_f32()),
            Trouble::Slow(_) => "too slow here".into(),
            Trouble::Stuck(_) => "takes too long to compile".into(),
            Trouble::Resized => String::new(),
        };
        if let Some(name) = trouble.ban() {
            air.ban(name, &why);
        }
        over || trouble.over()
    }

    /// The scenes it has given up on since the last call.
    pub fn banned(&mut self) -> Vec<String> {
        std::mem::take(&mut self.air.banned)
    }

    pub fn set_period_ms(&mut self, ms: f64) {
        self.comp.set_period_ms(ms);
        self.air.player.set_hz((1000.0 / ms).max(SLOWEST_HZ));
    }

    pub fn palettes() -> Vec<String> {
        render::art::PALETTES.iter().map(|(name, stops)| format!("{name}:{}", stops.map(|c| format!("#{c:06x}")).join(","))).collect()
    }

    pub fn set_look(&mut self, viz: f32, art: f32, warp: f32, grade: f32, effect: i32) {
        self.comp.set_look(render::art::Look { opacity: art, warp, grade, viz, effect, ..Default::default() });
    }

    pub fn set_palette(&mut self, name: &str) {
        self.comp.set_palette(name);
        self.air.accents = render::art::scene_accents(name);
    }

    pub fn accents(&self) -> Vec<String> {
        self.comp.accents().map(render::art::hex).into()
    }

    pub fn add_artwork(&mut self, name: &str, bytes: &[u8]) -> Result<(), JsError> {
        let img = render::art::decode(bytes, Path::new(name)).map_err(err)?;
        self.comp.add_artwork(img);
        Ok(())
    }

    pub fn show_artwork(&mut self, name: &str) -> bool {
        self.comp.show_artwork(Path::new(name))
    }

    pub fn present_artwork(&mut self, name: &str, bytes: &[u8]) -> Result<(), JsError> {
        let img = render::art::decode(bytes, Path::new(name)).map_err(err)?;
        self.comp.present_artwork(&img);
        Ok(())
    }

    pub fn warp_source(&self) -> String {
        self.comp.warp_source().name().to_string()
    }

    pub fn set_audio(&mut self, left: Option<Vec<u8>>, right: Option<Vec<u8>>) {
        self.air.audio = left.zip(right);
    }

    pub fn messages(&mut self) -> Vec<String> {
        let mut out = std::mem::take(&mut self.air.messages);
        out.extend(self.air.player.picture.milkdrop().messages().into_iter().map(|(fatal, m)| if fatal { format!("error: {m}") } else { m }));
        out
    }

    pub fn frame(&mut self) -> Result<Frame, JsError> {
        if let Some(plan) = self.air.player.resized().map_err(err)? {
            self.comp.resize(plan.output.0, plan.output.1);
            self.comp.resize_scene(plan.scene.0, plan.scene.1);
        }
        let stats = self.comp.frame(&mut self.air).map_err(err)?;
        let md = self.air.player.picture.milkdrop();
        let (wave, spec) = md.sound();
        let levels = md.levels();
        self.comp.set_bass(levels[0]);
        Ok(Frame {
            cpu_ms: stats.cpu_ms,
            gpu_ms: stats.gpu_ms,
            interval_ms: stats.interval_ms,
            missed: stats.missed as u32,
            bass: levels[0],
            mid: levels[1],
            treb: levels[2],
            waveform: wave[..480].iter().map(|v| (v.clamp(-128.0, 127.0) as i8) as u8).collect(),
            spectrum: spec.iter().map(|v| (v.max(0.0).sqrt() * 300.0).min(255.0) as u8).collect(),
        })
    }
}
