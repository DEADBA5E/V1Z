//! DEADSH0W on Android. The droid's own screen draws the tracker (egui); the
//! renderer (V1Z's MilkDrop) never draws there: its finished frame goes to
//! the external display, to the stream, and into the tracker's small preview.
//! The decks are read in-process by `prodjlink`.
//!
//! Built for the phone (`--target aarch64-linux-android`) this is the whole
//! app. Type-checked on a host (`crates/android/check/Cargo.toml` points back
//! here), the android-only system calls below fall back to `None`, so the
//! crate's own code compiles against the stub crates in `check/stubs/` and the
//! gate sees a rename or a changed return type in `crates/droid` before the
//! phone does.

mod battery;
mod bundle;
mod controls;
mod copilot;
mod cores;
mod cuts;
mod debug;
mod display;
mod hotspot;
mod huddraw;
mod input;
mod library;
mod lights;
mod link;
mod mic;
mod model;
mod native;
mod net;
mod output;
mod paint;
mod perf;
mod qr;
mod remote;
mod scenes;
mod show;
mod source;
mod stream;
mod sync;
mod tls;
mod transition;
mod webcuts;
mod wire;
mod words;

use android_activity::input::InputEvent;
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags};
use ndk::native_window::NativeWindow;
use paint::{Blit, Painter};
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use render::{Compositor, Options, Target};
use show::Show;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tracker::{CueAction, Intent, Tracker};

/// The renderer's finished frame: what the display and the stream are cut from.
const OUTPUT: (u32, u32) = (1920, 1080);
/// What MilkDrop itself draws at, before it is scaled up.
const SCENE: (u32, u32) = (1280, 720);
const POLL_UNPACKING: Duration = Duration::from_millis(50);

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let code = match run(&app) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("deadsh0w: {e:#}");
            1
        }
    };
    // ! MilkDrop allows one instance per process, and Android would start the next activity in this one.
    std::process::exit(code);
}

/// The newest warning or error from the hub, one line: what the tracker's
/// header shows, so a fault reaches the operator at the phone.
fn newest_warning(logs: &[hud::protocol::LogLine]) -> Option<String> {
    // which line that is (a fault is history once another scene has loaded,
    // the output's once the display is back) is `droid::display::warning`
    let lines: Vec<(&str, bool)> = logs
        .iter()
        .map(|l| (l.source.as_str(), l.level == hud::Level::Info))
        .collect();
    droid::display::warning(&lines).map(|i| format!("{}: {}", logs[i].source, logs[i].text))
}

/// An Android system property (a debug knob like `debug.deadsh0w.output`).
/// Only Android has these; on a host the check falls back to the defaults.
#[cfg(target_os = "android")]
pub(crate) fn property(name: &str) -> Option<String> {
    let name = std::ffi::CString::new(name).ok()?;
    let mut buf = [0u8; libc::PROP_VALUE_MAX as usize];
    let n = unsafe { libc::__system_property_get(name.as_ptr(), buf.as_mut_ptr().cast()) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

#[cfg(not(target_os = "android"))]
pub(crate) fn property(_name: &str) -> Option<String> {
    None
}

#[cfg(target_os = "android")]
fn size_property(name: &str) -> Option<(u32, u32)> {
    property(name).and_then(|s| {
        s.split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
    })
}

#[cfg(not(target_os = "android"))]
fn size_property(_name: &str) -> Option<(u32, u32)> {
    None
}

fn surface_on(
    instance: &wgpu::Instance,
    window: &NativeWindow,
) -> anyhow::Result<wgpu::Surface<'static>> {
    let raw = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(window.ptr().cast()));
    Ok(unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
            raw_window_handle: raw,
        })
    }?)
}

/// A window the app presents to: the droid's screen or the external display.
struct Screen {
    config: wgpu::SurfaceConfiguration,
    surface: wgpu::Surface<'static>,
    _window: NativeWindow,
}

impl Screen {
    fn new(
        instance: &wgpu::Instance,
        gpu: &render::Gpu,
        window: NativeWindow,
        size: (u32, u32),
        smooth: bool,
    ) -> anyhow::Result<Self> {
        let surface = surface_on(instance, &window)?;
        let caps = surface.get_capabilities(&gpu.adapter);
        anyhow::ensure!(
            !caps.formats.is_empty(),
            "the GPU can't present to this window"
        );
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() == *f)
            .unwrap_or(caps.formats[0]);
        // ! Only the output waits for its display's refresh; the tracker must never hold the renderer back.
        let present_mode = if smooth || !caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Fifo
        } else {
            wgpu::PresentMode::Mailbox
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: Default::default(),
        };
        surface.configure(&gpu.device, &config);
        Ok(Self {
            config,
            surface,
            _window: window,
        })
    }

    fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if size != (self.config.width, self.config.height) && size.0 > 0 && size.1 > 0 {
            (self.config.width, self.config.height) = size;
            self.surface.configure(device, &self.config);
        }
    }

    fn frame(&self, device: &wgpu::Device) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            _ => {
                self.surface.configure(device, &self.config);
                None
            }
        }
    }
}

/// Everything that exists once the bundle is unpacked and the GPU is up.
struct Stage {
    blit: Blit,
    comp: Compositor,
    frame: wgpu::BindGroup,
    hud: huddraw::Hud,
    model: model::Builder,
    painter: Option<Painter>,
    preview: Option<egui::TextureId>,
    previews: std::sync::mpsc::Receiver<(String, [usize; 2], Vec<u8>)>,
    web: webcuts::WebCuts,
    scenes: scenes::Scenes,
    qr: qr::Qr,
    library_skips: std::sync::mpsc::Receiver<(String, bool)>,
    remote: remote::Publisher,
    show: Show,
    stream: Option<stream::Stream>,
    tracker: Tracker,
    /// Whether the co-pilot was on last frame: a switch-off removes its cues.
    copilot_on: bool,
    /// Follows the deck on air when the lane shows another; see `frame`.
    air: droid::air::Air,
    perf: perf::Perf,
    /// The deadstream sync's command handle (sign in, sign out, tick).
    sync: sync::Sync,
    /// Events the sync thread sends the frame loop (pieces that appeared, ...).
    sync_events: std::sync::mpsc::Receiver<sync::Event>,
    /// The bundle root, for re-reading the cut names after a download.
    root: std::path::PathBuf,
}

impl Stage {
    fn new(
        app: &AndroidApp,
        instance: &wgpu::Instance,
        files: &bundle::Files,
    ) -> anyhow::Result<Self> {
        let size = size_property("debug.deadsh0w.output").unwrap_or(OUTPUT);
        let scene = size_property("debug.deadsh0w.scene").unwrap_or(SCENE);
        let mut comp = Compositor::new(Options {
            target: Target::Offscreen {
                instance: instance.clone(),
            },
            size,
            scene_size: scene,
            frame_latency: 2,
            grade_table: true,
        })?;
        eprintln!(
            "deadsh0w: output {}x{}, scene {:?}",
            size.0,
            size.1,
            comp.scene_size()
        );
        let show = Show::new(&comp, files)?;
        let blit = Blit::new(&comp.gpu().device);
        let out = comp
            .output_texture()
            .ok_or_else(|| anyhow::anyhow!("the compositor has no offscreen frame"))?;
        let frame = blit.bind(&comp.gpu().device, out);
        let stream = match stream::Stream::start() {
            Ok(s) => Some(s),
            Err(e) => {
                show.hub()
                    .log("stream", hud::Level::Warn, format!("no stream: {e:#}"));
                None
            }
        };
        let cues = app
            .external_data_path()
            .or_else(|| app.internal_data_path())
            .map(|p| p.join("cues"));
        if let Some(dir) = app
            .external_data_path()
            .or_else(|| app.internal_data_path())
        {
            mic::restore(dir.join("mic"));
            copilot::restore(dir.join("copilot"));
            let pilot = copilot::kept_mode();
            copilot::set(pilot == "CUES");
            show.hub().update(|s| s.autopilot = pilot == "AUTO");
            words::restore(dir.join("cut-text"));
            qr::restore(dir.join("qr"));
            stream::restore(dir.join("stream"));
            if let Err(e) = tls::spawn(&dir, link::PORT) {
                eprintln!("https: not served: {e:#}");
            }
            display::restore(dir.join("output"));
            transition::restore(dir.join("cut-transition"));
            lights::restore(dir.join("lights"));
            lights::start_artnet(show.hub_arc(), dir.join("artnet"));
            source::restore(dir.join("source"));
        }
        let presets = show.presets();
        let names = cuts::web_names(&files.root);
        // the manager's library: decisions and looks, kept in the app's own
        // files dir; hide and keep reach the show through a small channel.
        let (skip_tx, library_skips) = std::sync::mpsc::channel();
        let sync_dir = app
            .external_data_path()
            .or_else(|| app.internal_data_path())
            .unwrap_or_else(|| files.root.clone());
        if let Some(dir) = app
            .external_data_path()
            .or_else(|| app.internal_data_path())
        {
            library::init(std::sync::Arc::new(library::Store::new(
                files.root.clone(),
                files.presets.clone(),
                files.skipped.clone(),
                dir.join("library.json"),
                dir.join("looks.json"),
                presets.clone(),
                names.clone(),
                Some(skip_tx),
            )));
        }
        // the deadstream sync: uploads and downloads, on its own thread, after
        // the store is built so its first pass sees the phone's library
        let (sync, sync_events) = sync::start(sync_dir, files.root.clone());
        // V1Z's cuts: the page the WebView runs draws them, the hub deals them.
        let web = webcuts::WebCuts::new();
        comp.add_layer(web.slot.clone());
        // V1Z's HUD, drawn natively over the cuts: real alpha, exact colors.
        let hud = huddraw::Hud::new();
        comp.add_layer(hud.slot.clone());
        let qr = qr::Qr::new();
        comp.add_layer(qr.slot.clone());
        // the cuts are dealt from a bag shuffled by the clock: no two launches
        // deal them in the same order
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        show.hub().set_cuts(hud::bundled_cuts(seed));
        let (pictures, previews) = std::sync::mpsc::channel();
        cuts::web_previews(pictures.clone(), files.root.clone());
        let _ = scenes::BUNDLED.set(files.root.join("native-pictures"));
        let scenes = scenes::Scenes::new(
            &comp.gpu().device,
            files.pictures.clone(),
            files.pushed_pictures.clone(),
            pictures,
            &presets,
        );
        show.hub().update(|s| s.cut_opacity = 1.0);
        Ok(Self {
            blit,
            comp,
            frame,
            hud,
            model: model::Builder::new(presets, names),
            painter: None,
            preview: None,
            previews,
            scenes,
            qr,
            library_skips,
            web,
            remote: show.remote().publisher(),
            show,
            stream,
            copilot_on: false,
            air: droid::air::Air::new(cues.clone()),
            perf: Default::default(),
            sync,
            sync_events,
            root: files.root.clone(),
            tracker: Tracker::new(cues),
        })
    }

    /// Fire a cue or a direct action. `from_cue` is true when it came from a
    /// cue laid on the grid (a yes for the pilot), false for a hand pick now
    /// (a strong yes).
    fn fire(&mut self, fired: tracker::Fired, from_cue: bool) {
        use hud::Action;
        let tracker::Fired { action, transition } = fired;
        self.show.hub().log("cue", hud::Level::Info, action.label());
        // ! Blackout is V1Z's: it leaves the cut on air, and only a V1Z cue lifts it.
        if self.show.blackout()
            && action != CueAction::Blackout
            && !action.is_cut()
            && !action.is_lights()
        {
            self.show.set_blackout(false);
        }
        match action {
            CueAction::PresetNext => self.show.act(Action::PresetNext),
            CueAction::PresetRandom => self.show.act(Action::PresetRandom),
            CueAction::Preset(name) => self.show.load_scene_named(name, from_cue),
            CueAction::Cut(name) => {
                crate::transition::note(transition);
                self.show.load_cut_named(name, from_cue);
                lights::advance(hud::CUE_BLEND);
            }
            CueAction::Blackout => {
                let on = !self.show.blackout();
                self.show.set_blackout(on);
            }
            CueAction::NextLook => lights::next_look(hud::CUE_BLEND),
            CueAction::Look(look) => lights::set_look(look, hud::CUE_BLEND),
            CueAction::StrobeOn => lights::strobe(true),
            CueAction::StrobeOff => lights::strobe(false),
            CueAction::LightsOff => lights::off(),
            CueAction::LightsOn => lights::on(),
            CueAction::Follow => lights::follow(),
        }
    }
}

/// A press on a TV remote.
enum Remote {
    Next,
    Back,
    Hud,
    Hold,
}

struct Host {
    app: AndroidApp,
    /// Remote presses taken in, not yet acted on.
    pressed: Vec<Remote>,
    display: Option<Screen>,
    display_seen: u64,
    /// The warning that there is no display has been said.
    display_lost: bool,
    egui: egui::Context,
    events: Vec<egui::Event>,
    finger: Option<i32>,
    instance: wgpu::Instance,
    screen: Option<Screen>,
    /// A device whose one screen is the picture: a projector or a TV running
    /// the app itself (no touch, nobody holding it). With no external display
    /// the show fills its screen, and the tracker is the web one, by the QR.
    solo: bool,
    /// The picture on the device's screen even with an external display: only
    /// for trying the solo mode on a phone that has one plugged in.
    solo_always: bool,
    stage: Option<Stage>,
    start: Instant,
    unpacking: Option<JoinHandle<anyhow::Result<bundle::Files>>>,
    window: bool,
}

impl Host {
    fn scale(&self) -> f32 {
        (self.app.config().density().unwrap_or(420) as f32 / 160.0).clamp(1.0, 4.0)
    }

    fn build(&mut self) -> anyhow::Result<()> {
        if self.stage.is_some() || !self.unpacking.as_ref().is_some_and(JoinHandle::is_finished) {
            return Ok(());
        }
        let files = self
            .unpacking
            .take()
            .unwrap()
            .join()
            .map_err(|_| anyhow::anyhow!("unpacking panicked"))??;
        self.stage = Some(Stage::new(&self.app, &self.instance, &files)?);
        Ok(())
    }

    /// Keep the two windows in step with what Android has given us.
    fn windows(&mut self) {
        let Some(stage) = &mut self.stage else { return };
        let gpu = stage.comp.gpu();
        match (self.window, &mut self.screen, self.app.native_window()) {
            (true, None, Some(window)) => {
                let size = (window.width() as u32, window.height() as u32);
                match Screen::new(&self.instance, gpu, window, size, self.solo) {
                    Ok(screen) => {
                        if stage
                            .painter
                            .as_ref()
                            .is_none_or(|p| p.format() != screen.config.format)
                        {
                            let mut painter = Painter::new(&gpu.device, screen.config.format);
                            stage.preview = stage
                                .comp
                                .output_texture()
                                .map(|t| painter.register(&gpu.device, t));
                            stage.painter = Some(painter);
                            // ! A new painter has none of egui's textures, so egui must send them all again.
                            self.egui = egui::Context::default();
                        }
                        self.screen = Some(screen);
                    }
                    Err(e) => eprintln!("deadsh0w: the droid screen: {e:#}"),
                }
            }
            (true, Some(screen), Some(window)) => {
                screen.resize(&gpu.device, (window.width() as u32, window.height() as u32))
            }
            (false, _, _) | (_, _, None) => self.screen = None,
        }
        if let Some(change) = output::changed(&mut self.display_seen) {
            self.display = None;
            output::released(self.display_seen);
            if let Some((window, w, h)) = change {
                match Screen::new(&self.instance, gpu, window, (w, h), true) {
                    Ok(d) => {
                        stage.show.hub().log(
                            "output",
                            hud::Level::Info,
                            format!("external display {w}x{h}"),
                        );
                        self.display = Some(d);
                    }
                    Err(e) => stage.show.hub().log(
                        "output",
                        hud::Level::Warn,
                        format!("external display: {e:#}"),
                    ),
                }
            }
        }
        // With no display the picture goes nowhere: said once each time it
        // is so, as a warning, so the tracker's header shows it. A device
        // whose own screen is the picture has nothing to miss.
        let lost = !self.solo && !display::there();
        if lost && !self.display_lost {
            stage.show.hub().log(
                "output",
                hud::Level::Warn,
                "no display to send the picture to",
            );
        }
        self.display_lost = lost;
    }

    fn input(&mut self) {
        let scale = self.scale();
        let Ok(mut events) = self.app.input_events_iter() else {
            return;
        };
        while events.next(|event| match event {
            InputEvent::MotionEvent(motion) => {
                input::touch(motion, scale, &mut self.finger, &mut self.events);
                InputStatus::Handled
            }
            // Back would leave the app, and the room dark: it does nothing here.
            InputEvent::KeyEvent(key)
                if key.key_code() == android_activity::input::Keycode::Back =>
            {
                InputStatus::Handled
            }
            // a TV remote: left and right change the scene, up and down the
            // HUD, OK holds the scene (or lets the scenes change again)
            InputEvent::KeyEvent(key) => {
                use android_activity::input::{KeyAction, Keycode};
                let press = match key.key_code() {
                    Keycode::DpadRight | Keycode::MediaNext => Remote::Next,
                    Keycode::DpadLeft | Keycode::MediaPrevious => Remote::Back,
                    Keycode::DpadUp | Keycode::DpadDown | Keycode::Menu | Keycode::Info => {
                        Remote::Hud
                    }
                    Keycode::DpadCenter | Keycode::Enter | Keycode::MediaPlayPause => Remote::Hold,
                    _ => return InputStatus::Unhandled,
                };
                if key.action() == KeyAction::Down && key.repeat_count() == 0 {
                    self.pressed.push(press);
                }
                InputStatus::Handled
            }
            _ => InputStatus::Unhandled,
        }) {}
        let Some(stage) = &mut self.stage else {
            self.pressed.clear();
            return;
        };
        for press in self.pressed.drain(..) {
            let (mode, auto) = stage.show.hub().read(|s| (s.mode, s.autopilot));
            match press {
                Remote::Next => stage.show.next(),
                Remote::Back => stage.show.back(),
                Remote::Hud => {
                    let next = match mode {
                        hud::HudMode::Hidden => "compact",
                        hud::HudMode::Compact => "full",
                        hud::HudMode::Full => "hidden",
                    };
                    controls::apply(
                        &mut stage.show,
                        "hud.mode",
                        tracker::Setting::Pick(next.into()),
                    );
                }
                Remote::Hold => {
                    controls::apply(&mut stage.show, "autopilot", tracker::Setting::On(!auto));
                }
            }
        }
    }

    fn frame(&mut self) -> anyhow::Result<()> {
        let scale = self.scale();
        let Some(stage) = &mut self.stage else {
            return Ok(());
        };
        stage.perf.start();
        stage.show.frame(&mut stage.comp)?;
        stage.perf.mark("show");
        stage.perf.gauge("gpu", stage.show.gpu_ms());
        let [hear, md, native] = stage.show.cost();
        stage.perf.gauge("hear", hear);
        stage.perf.gauge("md", md);
        stage.perf.gauge("native", native);
        // the manager hid or kept a piece: make it so now, not after a restart
        while let Ok((name, hidden)) = stage.library_skips.try_recv() {
            stage.show.set_skipped(&name, hidden);
        }
        // the sync downloaded a piece: join it to the lists without a restart
        while let Ok(sync::Event::Piece { kind, name }) = stage.sync_events.try_recv() {
            if kind == "scene" {
                stage.show.add_scene(&name);
            }
            stage.model.set_presets(stage.show.presets());
            stage.model.set_cuts(crate::cuts::web_names(&stage.root));
        }
        crate::mic::tend();
        stage.perf.mark("mic");

        let state = stage.show.hub().state();
        while let Ok((name, size, pixels)) = stage.previews.try_recv() {
            stage.model.thumb(name, size, pixels);
        }
        {
            let gpu = stage.comp.gpu();
            stage
                .web
                .tend(&gpu.device, &gpu.queue, stage.comp.palette());
            stage.perf.mark("cutup");
            let meters = stage.show.meters();
            stage.hud.tend(&gpu.device, &gpu.queue, &state, meters);
            let code = qr::corner().shown(&state.url);
            let code = code.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));
            stage
                .qr
                .tend(&gpu.device, &gpu.queue, code, stage.comp.size());
            stage.perf.mark("hudqr");
            stage.scenes.tend(
                &gpu.device,
                &gpu.queue,
                &mut stage.blit,
                stage.comp.scene_texture(),
                &state.preset,
                stage.show.blackout(),
            );
        }
        stage.perf.mark("pics");
        let skipped = stage.show.skipped();
        let mut model =
            stage
                .model
                .build(&state, stage.show.decks(), stage.show.blackout(), skipped);
        link::SHOWN.store(stage.model.shown(), std::sync::atomic::Ordering::Relaxed);
        stage.perf.mark("model");
        if let Some(status) = newest_warning(&stage.show.hub().logs()) {
            Arc::make_mut(&mut model).status = status;
        }
        // Only the deck on air fires cues. When it is the one in the lane the
        // lane's tracker fires them; when the lane shows another deck (cues
        // being laid for what comes next) a second tracker follows the air.
        let now = self.start.elapsed().as_secs_f64();
        let aired = stage
            .air
            .fire(&mut stage.tracker, &model, stage.model.on_air(), now);
        for fired in aired {
            stage.fire(fired, true);
        }

        // The co-pilot writes cues ahead of the lane's playhead; it never
        // changes anything on air. Switching it off removes only its own
        // untouched cues.
        let copilot = crate::copilot::on();
        if copilot != stage.copilot_on {
            if !copilot {
                stage.tracker.remove_copilot_cues();
            }
            stage.copilot_on = copilot;
        }
        if copilot {
            stage.show.top_up_copilot(&mut stage.tracker, &model);
        }

        let instance = &self.instance;
        if let Some(stream) = &mut stage.stream {
            let gpu = stage.comp.gpu();
            for said in stream.tend(&gpu.device, &gpu.adapter, |w| surface_on(instance, w)) {
                stage.show.hub().log("stream", hud::Level::Info, said);
            }
        }

        stage.perf.mark("cues+stream");
        let gpu = stage.comp.gpu();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let mut presents = vec![];
        let mut paced = false;

        // taking the output's next buffer is where the loop waits for the
        // display's refresh: time spent idle, counted apart from the work
        let shown = self
            .display
            .as_ref()
            .and_then(|d| d.frame(&gpu.device).map(|tex| (d.config.format, tex)));
        stage.perf.mark("wait");
        if let Some((format, tex)) = shown {
            stage.blit.draw(
                &gpu.device,
                &mut enc,
                &stage.frame,
                &tex.texture.create_view(&Default::default()),
                format,
            );
            presents.push(tex);
            paced = true;
        }

        for encoder in stage
            .stream
            .iter_mut()
            .flat_map(|s| s.encoders.iter_mut().flatten())
        {
            if encoder.due(Instant::now())
                && let Some(surface) = &encoder.surface
                && let wgpu::CurrentSurfaceTexture::Success(tex)
                | wgpu::CurrentSurfaceTexture::Suboptimal(tex) = surface.get_current_texture()
            {
                stage.blit.draw(
                    &gpu.device,
                    &mut enc,
                    &stage.frame,
                    &tex.texture.create_view(&Default::default()),
                    encoder.format,
                );
                presents.push(tex);
            }
        }

        stage.perf.mark("blits");
        let mut intents: Vec<Intent> = vec![];
        if self.solo && (self.display.is_none() || self.solo_always) {
            // the one screen is the picture
            if let Some(screen) = &self.screen
                && let Some(tex) = screen.frame(&gpu.device)
            {
                stage.blit.draw(
                    &gpu.device,
                    &mut enc,
                    &stage.frame,
                    &tex.texture.create_view(&Default::default()),
                    screen.config.format,
                );
                presents.push(tex);
            }
            self.events.clear();
            stage.perf.mark("paint");
        } else if let (Some(screen), Some(painter)) = (&self.screen, &mut stage.painter)
            && let Some(tex) = screen.frame(&gpu.device)
        {
            let size = [screen.config.width, screen.config.height];
            let content = self.app.content_rect();
            let inset = egui::Rect::from_min_max(
                egui::pos2(content.left as f32 / scale, content.top as f32 / scale),
                egui::pos2(content.right as f32 / scale, content.bottom as f32 / scale),
            );
            let full = egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size[0] as f32 / scale, size[1] as f32 / scale),
            );
            let now = self.start.elapsed().as_secs_f64();
            let mut raw = egui::RawInput {
                screen_rect: Some(if inset.is_positive() {
                    inset.intersect(full)
                } else {
                    full
                }),
                time: Some(now),
                events: std::mem::take(&mut self.events),
                ..Default::default()
            };
            raw.viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(scale);
            let (tracker, preview) = (&mut stage.tracker, stage.preview);
            let out = self
                .egui
                .run_pass(raw, |ctx| intents = tracker.ui(ctx, &model, preview, now));
            stage.perf.mark("ui");
            let jobs = self.egui.tessellate(out.shapes, out.pixels_per_point);
            stage.perf.mark("tessellate");
            painter.paint(
                &gpu.device,
                &gpu.queue,
                &mut enc,
                &tex.texture.create_view(&Default::default()),
                size,
                out.pixels_per_point,
                &jobs,
                &out.textures_delta,
            );
            presents.push(tex);
            stage.perf.mark("paint");
        } else {
            self.events.clear();
        }

        gpu.queue.submit([enc.finish()]);
        stage.perf.mark("submit");
        for tex in presents {
            gpu.queue.present(tex);
        }
        stage.perf.mark("present");

        // what the tracker on another screen touched is done here, the same way
        for msg in stage.remote.tend(&model, &stage.tracker, Instant::now()) {
            match msg {
                remote::Msg::Intent(intent) => intents.push(intent),
                remote::Msg::Sheet(sheet) => _ = stage.tracker.import(sheet),
            }
        }
        for intent in intents {
            match intent {
                Intent::Focus(player) => stage.model.focus(player),
                Intent::Fire(action) => stage.fire(
                    tracker::Fired {
                        action,
                        transition: None,
                    },
                    false,
                ),
                Intent::FireLook(name) => {
                    let state = stage.show.hub().state();
                    let cuts = stage.model.cuts();
                    let (blackout, skipped) = (stage.show.blackout(), stage.show.skipped());
                    let controls = controls::list(&state, &cuts, blackout, skipped);
                    controls::apply_look(&mut stage.show, &name, &controls);
                }
                Intent::Thumbs(names) => stage.scenes.want(names),
                Intent::Set(key, value) => match (key.as_str(), value) {
                    ("sync.claim", tracker::Setting::Text(code)) => stage.sync.claim(code),
                    ("sync.signout", _) => stage.sync.sign_out(),
                    ("v1z.next", _) => stage.fire(
                        tracker::Fired {
                            action: CueAction::PresetNext,
                            transition: None,
                        },
                        false,
                    ),
                    ("v1z.random", _) => stage.fire(
                        tracker::Fired {
                            action: CueAction::PresetRandom,
                            transition: None,
                        },
                        false,
                    ),
                    ("v1z.prev", _) => stage.show.act(hud::Action::PresetPrev),
                    ("v1z.blackout", _) => stage.fire(
                        tracker::Fired {
                            action: CueAction::Blackout,
                            transition: None,
                        },
                        false,
                    ),
                    ("cut", tracker::Setting::Pick(name)) => stage.fire(
                        tracker::Fired {
                            action: CueAction::Cut(name),
                            transition: None,
                        },
                        false,
                    ),
                    (key, value) => controls::apply(&mut stage.show, key, value),
                },
            }
        }
        stage.perf.mark("intents");
        if let Some(said) = stage.perf.said() {
            stage.show.hub().log("perf", hud::Level::Info, said);
        }
        // ! The external display's refresh paces the loop when there is one; otherwise the show's own clock does.
        let wait = stage.show.wait();
        if !paced {
            std::thread::sleep(wait);
        }
        Ok(())
    }
}

/// Whether this device's own screen is the picture: a TV or projector (Android
/// says so), or anything with no touchscreen. A file named `solo` in the
/// app's folder forces it, for trying it on a phone.
fn solo(app: &AndroidApp) -> bool {
    use ndk::configuration::{Touchscreen, UiModeType};
    let config = app.config();
    config.ui_mode_type() == UiModeType::Television
        || config.touchscreen() == Touchscreen::NoTouch
        || app
            .external_data_path()
            .is_some_and(|dir| dir.join("solo").exists())
}

fn run(app: &AndroidApp) -> anyhow::Result<()> {
    eprintln!("deadsh0w: {}", cores::prefer_fast());
    app.set_window_flags(
        WindowManagerFlags::KEEP_SCREEN_ON | WindowManagerFlags::FULLSCREEN,
        WindowManagerFlags::empty(),
    );
    display::set_solo(solo(app));
    let unpacker = app.clone();
    let mut host = Host {
        app: app.clone(),
        display: None,
        pressed: vec![],
        solo: solo(app),
        solo_always: app.external_data_path().is_some_and(|dir| {
            std::fs::read_to_string(dir.join("solo")).is_ok_and(|s| s.trim() == "always")
        }),
        display_seen: 0,
        display_lost: false,
        egui: egui::Context::default(),
        events: vec![],
        finger: None,
        instance: render::instance(),
        screen: None,
        stage: None,
        start: Instant::now(),
        unpacking: Some(std::thread::spawn(move || bundle::unpack(&unpacker))),
        window: false,
    };
    loop {
        let mut quit = false;
        let wait = if host.stage.is_some() {
            Duration::ZERO
        } else {
            POLL_UNPACKING
        };
        app.poll_events(Some(wait), |event| {
            if let PollEvent::Main(event) = event {
                match event {
                    MainEvent::InitWindow { .. } => host.window = true,
                    MainEvent::TerminateWindow { .. } => {
                        host.window = false;
                        host.screen = None;
                    }
                    MainEvent::Destroy => quit = true,
                    _ => {}
                }
            }
        });
        if quit {
            return Ok(());
        }
        host.build()?;
        host.windows();
        host.input();
        host.frame()?;
    }
}
