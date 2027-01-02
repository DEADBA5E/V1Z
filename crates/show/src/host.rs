use crate::files::Files;
use crate::paint::{Blit, Painter};
use crate::show::Show;
use crate::{
    controls, copilot, cuts, display, huddraw, library, lights, link, mic, model, perf, qr, remote,
    scenes, show, source, stream, sync, tls, transition, webcuts, words,
};
use egui::{Event, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};
use render::{Compositor, Options, Target};
use std::any::Any;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tracker::{CueAction, Intent, Tracker};

/// The display to draw for until there is one.
const NO_DISPLAY: (u32, u32) = (1920, 1080);
const POLL_UNPACKING: Duration = Duration::from_millis(50);
/// How often a frame is drawn when no display's refresh sets the pace.
const UNPACED: Duration = Duration::from_micros(16_400);
/// The loop was not run for this long: the app was in the background.
const AWAY: Duration = Duration::from_millis(500);

/// A window of the device's: its own screen, or an external display.
pub struct Window {
    pub surface: wgpu::Surface<'static>,
    pub size: (u32, u32),
    pub hz: Option<f64>,
    /// What the surface draws on, held for as long as the surface is.
    pub keep: Box<dyn Any>,
}

/// Where the tracker may draw on the device's screen: pixels per point, and
/// the points clear of the system's bars and cutouts.
pub struct View {
    pub scale: f32,
    pub content: egui::Rect,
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

/// A window the app presents to: the droid's screen or the external display.
struct Screen {
    config: wgpu::SurfaceConfiguration,
    surface: wgpu::Surface<'static>,
    _keep: Box<dyn Any>,
}

impl Screen {
    fn new(gpu: &render::Gpu, window: Window, smooth: bool) -> anyhow::Result<Self> {
        let Window {
            surface,
            size,
            keep,
            ..
        } = window;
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
            _keep: keep,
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
    /// The size of the frame `frame` and `preview` show.
    bound: (u32, u32),
    comp: Compositor,
    frame: wgpu::BindGroup,
    mapping: crate::mapping::Mapping,
    scan: crate::scan::Patterns,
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
        instance: &wgpu::Instance,
        files: &Files,
        display: (u32, u32),
        start: stream::Start,
    ) -> anyhow::Result<Self> {
        let mut comp = Compositor::new(Options {
            target: Target::Offscreen {
                instance: instance.clone(),
            },
            size: display,
            scene_size: display,
            frame_latency: 2,
            grade_table: true,
        })?;
        let mut resolution = show::resolution(files, &comp.gpu().adapter.get_info(), display);
        resolution.pin(
            crate::size_property("debug.deadsh0w.output"),
            crate::size_property("debug.deadsh0w.scene"),
        );
        let stage::Plan {
            output: size,
            scene,
        } = resolution.plan();
        comp.resize(size.0, size.1);
        comp.resize_scene(scene.0, scene.1);
        eprintln!(
            "deadsh0w: output {}x{}, scene {:?}",
            size.0,
            size.1,
            comp.scene_size()
        );
        let show = Show::new(&comp, files, resolution)?;
        let blit = Blit::new(&comp.gpu().device);
        let out = comp
            .output_texture()
            .ok_or_else(|| anyhow::anyhow!("the compositor has no offscreen frame"))?;
        let frame = blit.bind(&comp.gpu().device, out);
        let stream = match stream::Stream::start(start) {
            Ok(s) => Some(s),
            Err(e) => {
                show.hub()
                    .log("stream", hud::Level::Warn, format!("no stream: {e:#}"));
                None
            }
        };
        let dir = &files.dir;
        let cues = Some(dir.join("cues"));
        mic::restore(dir.join("mic"));
        copilot::restore(dir.join("copilot"));
        let pilot = copilot::kept_mode();
        copilot::set(pilot == "CUES");
        show.hub().update(|s| s.autopilot = pilot == "AUTO");
        words::restore(dir.join("cut-text"));
        qr::restore(dir.join("qr"));
        stream::restore(dir.join("stream"));
        if let Err(e) = tls::spawn(dir, link::PORT) {
            eprintln!("https: not served: {e:#}");
        }
        display::restore(dir.join("output"));
        transition::restore(dir.join("cut-transition"));
        lights::restore(dir.join("lights"));
        lights::start_artnet(show.hub_arc(), dir.join("artnet"));
        source::restore(dir.join("source"));
        if let Some(private) = files.skipped.parent() {
            crate::spotify::start(show.hub_arc(), dir, private)?;
        }
        let mapping = crate::mapping::Mapping::new(&comp.gpu().device, dir);
        let scan = crate::scan::Patterns::new(&comp.gpu().device);
        let presets = show.presets();
        let names = cuts::web_names(&files.root);
        // the manager's library: decisions and looks, kept in the app's own
        // files dir; hide and keep reach the show through a small channel.
        let (skip_tx, library_skips) = std::sync::mpsc::channel();
        library::init(Arc::new(library::Store::new(
            files.root.clone(),
            files.presets.clone(),
            files.skipped.clone(),
            dir.join("library.json"),
            dir.join("looks.json"),
            presets.clone(),
            names.clone(),
            Some(skip_tx),
        )));
        // the deadstream sync: uploads and downloads, on its own thread, after
        // the store is built so its first pass sees the phone's library
        let (sync, sync_events) = sync::start(dir.clone(), files.root.clone());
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
        for name in std::fs::read_to_string(&files.skipped).unwrap_or_default().lines() {
            show.hub().hide_cut(name, true);
        }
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
            bound: comp.size(),
            comp,
            frame,
            mapping,
            scan,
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

    /// The renderer's frame may be another texture after its size changed.
    fn rebind(&mut self) {
        if self.comp.size() == self.bound {
            return;
        }
        self.bound = self.comp.size();
        let device = &self.comp.gpu().device;
        if let Some(out) = self.comp.output_texture() {
            self.frame = self.blit.bind(device, out);
            if let Some(painter) = &mut self.painter {
                self.preview = Some(painter.preview(device, out));
            }
        }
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
pub enum Press {
    Next,
    Back,
    Hud,
    Hold,
}

pub struct Setup {
    pub instance: wgpu::Instance,
    /// A device whose one screen is the picture: a projector or a TV running
    /// the app itself (no touch, nobody holding it). With no external display
    /// the show fills its screen, and the tracker is the web one, by the QR.
    pub solo: bool,
    /// The picture on the device's screen even with an external display: only
    /// for trying the solo mode on a phone that has one plugged in.
    pub solo_always: bool,
    pub files: JoinHandle<anyhow::Result<Files>>,
    pub encoder: stream::Start,
}

pub struct Host {
    instance: wgpu::Instance,
    solo: bool,
    solo_always: bool,
    files: Option<JoinHandle<anyhow::Result<Files>>>,
    encoder: Option<stream::Start>,
    pressed: Vec<Press>,
    display: Option<Screen>,
    new_display: Option<Window>,
    /// The warning that there is no display has been said.
    display_lost: bool,
    egui: egui::Context,
    events: Vec<Event>,
    finger: Option<u64>,
    screen: Option<Screen>,
    new_screen: Option<Window>,
    stage: Option<Stage>,
    start: Instant,
    stepped: Instant,
}

impl Host {
    pub fn new(setup: Setup) -> Self {
        let Setup {
            instance,
            solo,
            solo_always,
            files,
            encoder,
        } = setup;
        display::set_solo(solo);
        Self {
            instance,
            solo,
            solo_always,
            files: Some(files),
            encoder: Some(encoder),
            pressed: vec![],
            display: None,
            new_display: None,
            display_lost: false,
            egui: egui::Context::default(),
            events: vec![],
            finger: None,
            screen: None,
            new_screen: None,
            stage: None,
            start: Instant::now(),
            stepped: Instant::now(),
        }
    }

    pub fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    pub fn has_screen(&self) -> bool {
        self.screen.is_some() || self.new_screen.is_some()
    }

    /// The device's own screen, or `None` once it is gone.
    pub fn set_screen(&mut self, window: Option<Window>) {
        self.screen = None;
        self.new_screen = window;
    }

    pub fn resize_screen(&mut self, size: (u32, u32)) {
        if let Some(window) = &mut self.new_screen {
            window.size = size;
        }
        if let (Some(stage), Some(screen)) = (&self.stage, &mut self.screen) {
            screen.resize(&stage.comp.gpu().device, size);
        }
    }

    /// The external display, or `None` once it is gone.
    pub fn set_display(&mut self, window: Option<Window>) {
        self.display = None;
        self.new_display = window;
    }

    pub fn press(&mut self, press: Press) {
        self.pressed.push(press);
    }

    /// A finger on the device's screen, in points. The first one down is the
    /// pointer; all of them are touches, so egui sees pinches.
    pub fn touch(&mut self, id: u64, phase: TouchPhase, pos: Pos2) {
        self.events.push(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        });
        if self.finger.is_none() && phase == TouchPhase::Start {
            self.finger = Some(id);
        }
        if self.finger != Some(id) {
            return;
        }
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        match phase {
            TouchPhase::Start => self.events.extend([Event::PointerMoved(pos), button(true)]),
            TouchPhase::Move => self.events.push(Event::PointerMoved(pos)),
            TouchPhase::End | TouchPhase::Cancel => {
                self.events.extend([button(false), Event::PointerGone]);
                self.finger = None;
            }
        }
    }

    /// Draw one frame everywhere it goes. Answers how long to wait before the
    /// next, which is nothing when a display's refresh sets the pace.
    pub fn step(&mut self, view: &View) -> anyhow::Result<Duration> {
        self.build()?;
        self.windows();
        self.remote();
        if let Some(stage) = &mut self.stage
            && self.stepped.elapsed() > AWAY
        {
            stage.show.unseen();
        }
        let began = Instant::now();
        let wait = self.frame(view);
        self.stepped = Instant::now();
        wait.map(|(wait, paced)| {
            if paced {
                wait
            } else {
                wait.max(UNPACED.saturating_sub(began.elapsed()))
            }
        })
    }

    fn picture_size(&self) -> (u32, u32) {
        let size = |new: &Option<Window>, now: &Option<Screen>| {
            new.as_ref()
                .map(|w| w.size)
                .or_else(|| now.as_ref().map(|s| (s.config.width, s.config.height)))
        };
        let own = || {
            self.solo
                .then(|| size(&self.new_screen, &self.screen))
                .flatten()
        };
        size(&self.new_display, &self.display)
            .or_else(own)
            .unwrap_or(NO_DISPLAY)
    }

    fn build(&mut self) -> anyhow::Result<()> {
        if self.stage.is_some() || !self.files.as_ref().is_some_and(JoinHandle::is_finished) {
            return Ok(());
        }
        let (Some(files), Some(encoder)) = (self.files.take(), self.encoder.take()) else {
            return Ok(());
        };
        let files = files
            .join()
            .map_err(|_| anyhow::anyhow!("unpacking panicked"))??;
        self.stage = Some(Stage::new(
            &self.instance,
            &files,
            self.picture_size(),
            encoder,
        )?);
        Ok(())
    }

    /// Take up the windows the device has given or changed.
    fn windows(&mut self) {
        let picture = self.picture_size();
        let Some(stage) = &mut self.stage else { return };
        let gpu = stage.comp.gpu();
        let mut hz = None;
        if let Some(window) = self.new_screen.take() {
            hz = window.hz.filter(|_| self.solo);
            match Screen::new(gpu, window, self.solo) {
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
                            .map(|t| painter.preview(&gpu.device, t));
                        stage.painter = Some(painter);
                        // ! A new painter has none of egui's textures, so egui must send them all again.
                        self.egui = egui::Context::default();
                    }
                    self.screen = Some(screen);
                }
                Err(e) => eprintln!("deadsh0w: the device's screen: {e:#}"),
            }
        }
        if let Some(window) = self.new_display.take() {
            let (w, h) = window.size;
            hz = window.hz.or(hz);
            match Screen::new(gpu, window, true) {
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
        stage.show.set_display(&mut stage.comp, picture, hz);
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

    fn remote(&mut self) {
        let Some(stage) = &mut self.stage else {
            self.pressed.clear();
            return;
        };
        for press in self.pressed.drain(..) {
            let (mode, auto) = stage.show.hub().read(|s| (s.mode, s.autopilot));
            match press {
                Press::Next => stage.show.next(),
                Press::Back => {
                    stage.show.back();
                }
                Press::Hud => {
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
                Press::Hold => {
                    controls::apply(&mut stage.show, "autopilot", tracker::Setting::On(!auto));
                }
            }
        }
    }

    fn frame(&mut self, view: &View) -> anyhow::Result<(Duration, bool)> {
        let scale = view.scale;
        let Some(stage) = &mut self.stage else {
            return Ok((POLL_UNPACKING, false));
        };
        stage.perf.start();
        stage.show.frame(&mut stage.comp)?;
        stage.rebind();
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

        if let Some(stream) = &mut stage.stream {
            for said in stream.tend(stage.comp.gpu()) {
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

        let mut encoding = vec![];
        for running in stage
            .stream
            .iter_mut()
            .flat_map(|s| s.encoders.iter_mut().flatten())
        {
            if running.due(Instant::now())
                && let Some((view, format)) = running.encoder.target()
            {
                stage
                    .blit
                    .draw(&gpu.device, &mut enc, &stage.frame, &view, format);
                encoding.push(&mut running.encoder);
            }
        }

        stage.perf.mark("blits");
        let mut intents: Vec<Intent> = vec![];
        let solo = self.solo && self.screen.is_some();
        if self.solo && (self.display.is_none() || self.solo_always) {
            // the one screen is the picture
            if let Some(screen) = &self.screen
                && let Some(tex) = screen.frame(&gpu.device)
            {
                let (w, h) = (screen.config.width, screen.config.height);
                match stage.mapping.tend(&gpu.device, w as f32 / h as f32) {
                    Some(Ok(said)) => stage.show.hub().log("mapping", hud::Level::Info, said),
                    Some(Err(e)) => stage.show.hub().log("mapping", hud::Level::Warn, format!("{e:#}")),
                    None => {}
                }
                stage.show.art_height = stage.mapping.artwork();
                let target = tex.texture.create_view(&Default::default());
                let format = screen.config.format;
                let scanning = stage.scan.draw(gpu, &mut enc, &target, format, (w, h));
                if !scanning
                    && stage.mapping.on()
                    && let Some(picture) = stage.comp.output_texture()
                {
                    let track = stage.show.hub().read(|s| hudlayer::Track {
                        artist: s.now.artist.clone(),
                        title: s.now.title.clone(),
                    });
                    let sources = crate::mapping::Sources {
                        track,
                        picture,
                        cover: stage.show.hub().followed(),
                        meters: stage.show.meters(),
                        colors: stage.comp.accents(),
                    };
                    stage.mapping.draw(gpu, &mut enc, &sources, &target, format, (w, h));
                } else if !scanning {
                    stage.blit.draw(&gpu.device, &mut enc, &stage.frame, &target, format);
                }
                presents.push(tex);
            }
            self.events.clear();
            stage.perf.mark("paint");
        } else if let (Some(screen), Some(painter)) = (&self.screen, &mut stage.painter)
            && let Some(tex) = screen.frame(&gpu.device)
        {
            let size = [screen.config.width, screen.config.height];
            let inset = view.content;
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
        for encoder in encoding {
            encoder.submitted(&gpu.queue);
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
                    ("sync.deadstream", _) => stage.sync.deadstream(),
                    ("v1z.next", _) => stage.fire(
                        tracker::Fired {
                            action: CueAction::PresetNext,
                            transition: None,
                        },
                        false,
                    ),
                    // ! MIX's RANDOM deals a scene and a cut; a RANDOM cue on the grid, a scene.
                    ("v1z.random", _) => {
                        stage.fire(
                            tracker::Fired {
                                action: CueAction::PresetRandom,
                                transition: None,
                            },
                            false,
                        );
                        let cuts = stage.model.cuts();
                        stage.show.random_cut(&cuts);
                    }
                    ("v1z.prev", _) => stage.show.act(hud::Action::PresetPrev),
                    // ! the lanes' own rows: SCENES' RANDOM is a scene alone, CUTS' a cut alone
                    ("scene.random", _) => stage.fire(
                        tracker::Fired {
                            action: CueAction::PresetRandom,
                            transition: None,
                        },
                        false,
                    ),
                    ("cut.random", _) => {
                        let cuts = stage.model.cuts();
                        stage.show.random_cut(&cuts);
                    }
                    ("cut.prev", _) => {
                        let cuts = stage.model.cuts();
                        stage.show.step_cut(&cuts, -1);
                    }
                    ("cut.next", _) => {
                        let cuts = stage.model.cuts();
                        stage.show.step_cut(&cuts, 1);
                    }
                    ("cut.on", tracker::Setting::On(on)) => {
                        let cuts = stage.model.cuts();
                        stage.show.cut_off(!on, &cuts);
                    }
                    // ! fire's BLACKOUT is a toggle: fired only when it would change
                    ("scene.on", tracker::Setting::On(on)) if stage.show.blackout() == on => stage.fire(
                        tracker::Fired {
                            action: CueAction::Blackout,
                            transition: None,
                        },
                        false,
                    ),
                    ("scene.on", _) => {}
                    ("scene.cycle", tracker::Setting::On(on)) => {
                        stage.show.set_cycle(crate::show::Lane::Scenes, on);
                    }
                    ("cut.cycle", tracker::Setting::On(on)) => {
                        stage.show.set_cycle(crate::show::Lane::Cuts, on);
                    }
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
        Ok((if paced { Duration::ZERO } else { wait }, paced || solo))
    }
}
