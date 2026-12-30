mod audio;
mod engine;
mod pointer;
mod place;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod window;

#[derive(Default)]
struct Shown {
    resize: std::sync::Mutex<Option<(u32, u32)>>,
    hidden: AtomicBool,
}

use clap::{Parser, ValueEnum};
use hud::{Action, Hub, Level, State};
use engine::{Engine, MilkScene};
use render::{Compositor, Mailbox, Options, OverlaySink, Placeholder, Target};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Visual {
    Milkdrop,
    Placeholder,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Output {
    Kms,
    Window,
    Headless,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum LinkMode {
    Cdj,
    Rekordbox,
}

impl LinkMode {
    fn name(self) -> &'static str {
        match self {
            LinkMode::Cdj => "cdj",
            LinkMode::Rekordbox => "rekordbox",
        }
    }
}

#[derive(Parser, Debug, Clone)]
#[command(about = "V1Z visualizer: renders to the projector with the HUD on top")]
struct Args {
    #[arg(long, value_enum, default_value_t = if cfg!(target_os = "linux") { Output::Kms } else { Output::Window })]
    output: Output,
    #[arg(long)]
    connector: Option<String>,
    #[arg(long, value_parser = size, default_value = "3840x2160")]
    size: (u32, u32),
    #[arg(long, value_parser = size, help = "Draw the scenes at this size (default: what this GPU keeps up with)")]
    scene: Option<(u32, u32)>,
    #[arg(long, default_value_t = 8790)]
    port: u16,
    #[arg(long, help = "Remote URL for the HUD QR code (default: http://<LAN IP>:<port>/)")]
    url: Option<String>,
    #[arg(long, default_value_t = 2.0)]
    hud_scale: f64,
    #[arg(long, default_value_t = 2, help = "Frames the renderer may queue ahead of the display")]
    frame_latency: u32,
    #[arg(long)]
    no_webview: bool,
    #[arg(long)]
    frames: Option<u64>,
    #[arg(long, default_value_os_t = place::shots())]
    shots: PathBuf,
    #[arg(long, value_enum, default_value_t = Visual::Milkdrop)]
    engine: Visual,
    #[arg(long, default_value_os_t = place::presets())]
    presets: PathBuf,
    #[arg(long, help = "MilkDrop textures (default: Textures next to the presets)")]
    textures: Option<PathBuf>,
    #[arg(long, default_value_os_t = place::home().join("Music/DEADCA7/onair/pcm.sock"))]
    pcm: PathBuf,
    #[arg(long, help = "Start on this input device (name substring) instead of the DEADCA7 recorder (macOS, Linux) or system audio (Windows); the HUD can switch it later")]
    audio_device: Option<String>,
    #[arg(long, value_name = "MONITOR", help = "Window output: borderless fullscreen, on the primary monitor or the given index")]
    fullscreen: Option<Option<usize>>,
    #[arg(long, default_value_t = 30.0)]
    switch_seconds: f32,
    #[arg(long, default_value_t = 2.7)]
    blend: f32,
    #[arg(long, help = "Start in autopilot: change the preset and the look when the master deck plays a cue point (needs L1NK)")]
    autopilot: bool,
    #[arg(long, help = "Artwork image or directory of images (repeatable)", default_values_os_t = vec![place::artwork()])]
    art: Vec<PathBuf>,
    #[arg(long, help = "Preset tags from the survey, used to keep presets out of auto-switch", default_value_os_t = place::preset_tags())]
    preset_tags: PathBuf,
    #[arg(long, value_delimiter = ',', default_value = "strobe,empty,broken,transition,slow", help = "Tags that keep a preset out of auto-switch and the HUD picker; open the HUD with ?all to pick one by hand")]
    skip: Vec<String>,
    #[arg(long, help = "Fixed seed for the preset order (default: random)")]
    preset_seed: Option<u64>,
    #[arg(long, help = "L1NK now-playing watcher as host:port (default: the first one found over mDNS, or our own)")]
    link: Option<String>,
    #[arg(long, conflicts_with = "link", help = "Don't follow a L1NK now-playing watcher")]
    no_link: bool,
    #[arg(long, help = "Don't join Pro DJ Link when no L1NK watcher is found, such as when rekordbox runs on this computer")]
    no_listen: bool,
    #[arg(long, value_enum, default_value_t = LinkMode::Cdj, help = "How to join Pro DJ Link: cdj, or rekordbox for an OMNIS-DUO")]
    link_mode: LinkMode,
    #[arg(long, help = "Don't advertise the hub over mDNS")]
    no_mdns: bool,
    #[arg(long, default_value_os_t = place::cache().join("art"), help = "Where to keep cover art fetched from L1NK")]
    art_cache: PathBuf,
    #[arg(long = "layer", value_name = "URL", help = "Web page to draw over the visuals, such as https://deadv1z.com/play/?embed&layers=rings (repeatable; needs the cef feature)")]
    layers: Vec<String>,
}

impl Output {
    fn role(self) -> &'static str {
        match self {
            Output::Kms => "projector",
            Output::Window => "window",
            Output::Headless => "headless",
        }
    }
}

fn avoid(args: &Args, hub: &Hub) -> engine::Avoid {
    engine::Avoid::load(&args.preset_tags, args.skip.clone()).unwrap_or_else(|e| {
        hub.log("milkdrop", Level::Warn, format!("no preset tags from {}: {e:#}", args.preset_tags.display()));
        engine::Avoid::default()
    })
}

fn hostname() -> Option<String> {
    let name = if cfg!(windows) {
        std::env::var("COMPUTERNAME").ok()?.to_lowercase()
    } else {
        std::fs::read_to_string("/etc/hostname").ok().or_else(|| String::from_utf8(std::process::Command::new("hostname").arg("-s").output().ok()?.stdout).ok())?
    };
    Some(name.trim().to_string()).filter(|n| !n.is_empty())
}

fn size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s.split_once('x').ok_or("expected WxH")?;
    Ok((w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?))
}

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "cef")]
    if let Some(code) = weblayer::subprocess() {
        std::process::exit(code);
    }
    let args = Args::parse_from(std::env::args_os().filter(|a| !a.to_string_lossy().starts_with("-psn_")));
    if !args.layers.is_empty() && !cfg!(feature = "cef") {
        anyhow::bail!("--layer needs v1z built with the cef feature");
    }
    if args.fullscreen.is_some() && !matches!(args.output, Output::Window) {
        anyhow::bail!("--fullscreen needs --output window");
    }
    #[cfg(feature = "cef")]
    let display = if args.layers.is_empty() { weblayer::Display::default() } else { weblayer::prepare()? };
    let ip = hud::lan_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "localhost".into());
    let host = hostname().unwrap_or_else(|| ip.clone());
    let url = args.url.clone().unwrap_or_else(|| format!("http://{ip}:{}/", args.port));
    let (hub, actions) = Hub::new(State {
        url: url.clone(),
        host: host.clone(),
        scene: "placeholder".into(),
        engine: "placeholder".into(),
        audio: audio::TEST_PULSE.into(),
        viz_opacity: 1.0,
        art_opacity: 1.0,
        art_warp: 0.8,
        art_grade: 0.72,
        hud_opacity: 1.0,
        qr: Some(true),
        art_follow: true,
        palettes: render::art::PALETTES.iter().map(|(name, stops)| hud::protocol::Palette { name: (*name).into(), colors: stops.iter().map(|c| format!("#{c:06x}")).collect() }).collect(),
        web: true,
        mode: if cfg!(target_os = "macos") { hud::HudMode::Full } else { hud::HudMode::default() },
        web_layers: args.layers.len() as u32,
        ..Default::default()
    });
    hub.set_cuts(hud::bundled_cuts(engine::seed()?));
    hub.art().set_dir(args.art_cache.clone());
    let avoid = avoid(&args, &hub);
    let files = hud::Files {
        milkdrop_data: place::milkdrop().join("data"),
        milkdrop_textures: textures(&args),
        presets: args.presets.clone(),
        native: stage::native::names(&place::scenes()),
        scenes: place::scenes(),
        hidden: avoid.hidden(),
        art: art_files(&args.art),
    };
    hud::spawn(hub.clone(), SocketAddr::from(([0, 0, 0, 0], args.port)), files)?;
    hub.log("v1z", Level::Info, format!("HUD at http://{ip}:{}/", args.port));
    #[cfg(feature = "cef")]
    if let Some(name) = display.started() {
        hub.log("web", Level::Info, format!("started Xwayland on {name} for web layers"));
    }
    let mdns = (!args.no_mdns || (args.link.is_none() && !args.no_link)).then(hud::Mdns::new).transpose().unwrap_or_else(|e| {
        hub.log("mdns", Level::Warn, format!("{e:#}"));
        None
    });
    if let Some(m) = mdns.as_ref().filter(|_| !args.no_mdns) {
        match m.announce(&host, args.output.role(), args.port, &url) {
            Ok(()) => hub.log("mdns", Level::Info, format!("advertising {host} as {}", hud::mdns::HUB_SERVICE)),
            Err(e) => hub.log("mdns", Level::Warn, format!("{e:#}")),
        }
    }
    let listener = (!args.no_listen).then(|| hud::Listener::bundled(args.link_mode.name()));
    let link = match (&args.link, args.no_link) {
        (Some(addr), _) => Some(hud::link::Target::Fixed(addr.clone())),
        (None, false) if mdns.is_some() || listener.is_some() => Some(hud::link::Target::Discover { mdns, listener }),
        _ => None,
    };
    if let Some(target) = link {
        hud::link::spawn(hub.clone(), target)?;
    }

    let quit = Arc::new(AtomicBool::new(false));
    let webview = cfg!(all(feature = "wpe", target_os = "linux")) && !args.no_webview && matches!(args.output, Output::Kms);
    let mailbox = Mailbox::new();
    let (ready_tx, ready_rx) = mpsc::channel::<Vec<u64>>();
    {
        let quit = quit.clone();
        signals(move || {
            quit.store(true, Ordering::Relaxed);
            stop_webview(webview);
        })?;
    }

    let overlay = overlay(webview, &mailbox);
    #[cfg(feature = "cef")]
    let web = (!args.layers.is_empty() && !matches!(args.output, Output::Window)).then(|| weblayer::Host::init(&web_log(&hub))).transpose()?;
    let shown: Arc<Shown> = Arc::default();
    let start = {
        let (args, hub, quit, shown) = (args.clone(), hub.clone(), quit.clone(), shown.clone());
        move |target: Target, size: (u32, u32)| {
            std::thread::Builder::new()
                .name("render".into())
                .spawn(move || {
                    if let Err(e) = run(&args, &hub, &avoid, actions, overlay, ready_tx, &quit, target, size, &shown) {
                        eprintln!("v1z: {e:#}");
                        hub.log("v1z", Level::Error, format!("render stopped: {e:#}"));
                    }
                    quit.store(true, Ordering::Relaxed);
                    stop_webview(webview);
                })
                .expect("spawn render thread")
        }
    };
    let render = match args.output {
        Output::Kms => start(Target::Kms { connector: args.connector.clone() }, args.size),
        Output::Headless => start(Target::Headless, args.size),
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        Output::Window => return window::run(quit, shown, window::Look { fullscreen: args.fullscreen, page: (!args.no_webview).then(|| format!("http://127.0.0.1:{}/?view=display", args.port)) }, web_host(&args, &hub), start),
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        Output::Window => anyhow::bail!("--output window is only available on macOS and Windows"),
    };

    #[cfg(all(feature = "wpe", target_os = "linux"))]
    if webview {
        if let Ok(mods) = ready_rx.recv() {
            hud::webview::Webview::set_formats(render::DRM_FORMAT_ARGB8888, &mods);
            let (w, h) = args.size;
            let logical = ((w as f64 / args.hud_scale) as u32, (h as f64 / args.hud_scale) as u32);
            let hub = hub.clone();
            let url = format!("http://127.0.0.1:{}/?view=display", args.port);
            hud::webview::Webview::run(&url, logical, args.hud_scale, mailbox, move |e| hub.log("webview", Level::Info, e));
        }
    }
    drop(ready_rx);
    #[cfg(feature = "cef")]
    if let Some(web) = &web {
        while !render.is_finished() {
            web.pump();
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    }
    let _ = render.join();
    #[cfg(feature = "cef")]
    if let Some(web) = web {
        web.shutdown();
    }
    Ok(())
}

#[cfg(feature = "cef")]
fn web_log(hub: &Arc<Hub>) -> weblayer::Log {
    let hub = hub.clone();
    Arc::new(move |m| hub.log("web", Level::Info, m))
}

#[cfg(all(feature = "cef", any(target_os = "macos", target_os = "windows")))]
fn web_host(args: &Args, hub: &Arc<Hub>) -> Option<window::WebHost> {
    let log = web_log(hub);
    (!args.layers.is_empty()).then(|| Box::new(move || weblayer::Host::init(&log)) as window::WebHost)
}

#[cfg(all(not(feature = "cef"), any(target_os = "macos", target_os = "windows")))]
fn web_host(_: &Args, _: &Arc<Hub>) -> Option<window::WebHost> {
    None
}

#[cfg(all(feature = "wpe", target_os = "linux"))]
fn overlay(webview: bool, mailbox: &Arc<Mailbox>) -> Option<(Arc<Mailbox>, Arc<dyn OverlaySink>)> {
    webview.then(|| (mailbox.clone(), Arc::new(hud::webview::Webview) as Arc<dyn OverlaySink>))
}

#[cfg(not(all(feature = "wpe", target_os = "linux")))]
fn overlay(_: bool, _: &Arc<Mailbox>) -> Option<(Arc<Mailbox>, Arc<dyn OverlaySink>)> {
    None
}

fn art_name(p: &std::path::Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn textures(args: &Args) -> PathBuf {
    args.textures.clone().unwrap_or_else(|| args.presets.with_file_name("Textures"))
}

fn art_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = vec![];
    for p in paths {
        match std::fs::read_dir(p) {
            Ok(dir) => files.extend(dir.flatten().map(|e| e.path())),
            Err(_) => files.push(p.clone()),
        }
    }
    files.retain(|f| f.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|x| e.eq_ignore_ascii_case(x))));
    files.sort();
    files
}

fn load_artwork(comp: &mut Compositor, paths: &[PathBuf], hub: &Hub) {
    for f in art_files(paths) {
        let t0 = Instant::now();
        match render::art::load(&f) {
            Ok(img) => {
                hub.log("art", Level::Info, format!("{} {}x{} ({:.0} ms)", art_name(&f), img.width, img.height, t0.elapsed().as_secs_f64() * 1000.0));
                comp.add_artwork(img);
            }
            Err(e) => hub.log("art", Level::Warn, format!("{}: {e:#}", f.display())),
        }
    }
    let (current, count) = comp.artwork();
    let name = current.map(art_name).unwrap_or_default();
    hub.update(|s| {
        s.art_image = name;
        s.art_images = count as u32;
        s.art = count > 0;
    });
}

#[cfg(all(feature = "wpe", target_os = "linux"))]
fn forward_pointer(e: pointer::Event, scale: f32) {
    use hud::webview::{Pointer, Webview};
    let (x, y, p) = match e {
        pointer::Event::Move(x, y) => (x, y, Pointer::Move),
        pointer::Event::Down(x, y) => (x, y, Pointer::Down),
        pointer::Event::Up(x, y) => (x, y, Pointer::Up),
    };
    Webview.pointer((x / scale) as f64, (y / scale) as f64, p);
}

#[cfg(all(not(feature = "wpe"), target_os = "linux"))]
fn forward_pointer(_: pointer::Event, _: f32) {}

fn signals(stop: impl Fn() + Send + 'static) -> anyhow::Result<()> {
    ctrlc::set_handler(stop)?;
    Ok(())
}

fn stop_webview(webview: bool) {
    #[cfg(all(feature = "wpe", target_os = "linux"))]
    if webview {
        hud::webview::Webview.quit();
    }
    let _ = webview;
}

#[allow(clippy::too_many_arguments)]
fn run(
    args: &Args,
    hub: &Arc<Hub>,
    avoid: &engine::Avoid,
    actions: mpsc::Receiver<Action>,
    overlay: Option<(Arc<Mailbox>, Arc<dyn OverlaySink>)>,
    ready: mpsc::Sender<Vec<u64>>,
    quit: &AtomicBool,
    target: Target,
    size: (u32, u32),
    shown: &Shown,
) -> anyhow::Result<()> {
    let mut comp = Compositor::new(Options { target, size, scene_size: args.scene.unwrap_or((1920, 1080)), frame_latency: args.frame_latency, grade_table: false })?;
    let _ = ready.send(comp.dmabuf_modifiers().to_vec());
    #[cfg(target_os = "linux")]
    let has_overlay = overlay.is_some();
    if let Some((mailbox, sink)) = overlay {
        comp.attach_overlay(mailbox, sink);
    }
    let (w, h) = comp.size();
    let hz = 1000.0 / comp.period_ms();

    let mut scene = match args.engine {
        Visual::Placeholder => Engine::Placeholder(Placeholder::new()),
        Visual::Milkdrop => {
            let pcm = audio::Pcm::start(hub.clone(), args.pcm.clone(), args.audio_device.as_deref());
            hub.update(|s| s.audio = audio::TEST_PULSE.into());
            let library = engine::Library { presets: args.presets.clone(), textures: textures(args), milkdrop: place::milkdrop(), scenes: place::scenes(), state: place::state() };
            let opts = engine::Options { library: &library, avoid, scene: args.scene, switch_seconds: args.switch_seconds, blend: args.blend, seed: args.preset_seed };
            Engine::Milkdrop(Box::new(MilkScene::new(&mut comp, opts, pcm, hub.clone())?))
        }
    };
    let mut sizes = ((0, 0), (0, 0));
    if args.autopilot {
        hub.set_autopilot(true);
    }
    load_artwork(&mut comp, &args.art, hub);
    #[cfg(feature = "cef")]
    let layers: Vec<weblayer::Layer> = args
        .layers
        .iter()
        .map(|url| {
            let slot = render::LayerSlot::new();
            comp.add_layer(slot.clone());
            let spec = weblayer::Spec { log: web_log(hub), scale: args.hud_scale as f32, size: comp.size(), url: url.clone() };
            weblayer::Layer::open(spec, comp.gpu().device.clone(), comp.gpu().queue.clone(), slot)
        })
        .collect();
    #[cfg(feature = "cef")]
    let mut levels = [1.0f32; 3];
    let pointer = pointer::Pointer::new((w, h));
    #[cfg(target_os = "linux")]
    if !matches!(args.output, Output::Headless) {
        let log_hub = hub.clone();
        let scale = args.hud_scale as f32;
        pointer::spawn(pointer.clone(), (w, h), move |m| log_hub.log("input", Level::Info, m), move |e| {
            if has_overlay {
                forward_pointer(e, scale)
            }
        });
    }
    let mut meter = hud::Meter::default();
    let mut warp_source = "";
    let mut followed: Option<PathBuf> = None;
    let mut palette = String::new();
    let headless = matches!(args.output, Output::Headless);
    let mut deadline = Instant::now();
    while !quit.load(Ordering::Relaxed) && args.frames.is_none_or(|n| meter.frames() < n) {
        while let Ok(a) = actions.try_recv() {
            match (a, &mut scene) {
                (Action::Screenshot, _) => {
                    std::fs::create_dir_all(&args.shots)?;
                    let path = args.shots.join(format!("shot-{}.png", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs()));
                    comp.screenshot(&path)?;
                    hub.log("render", Level::Info, format!("screenshot {}", path.display()));
                }
                (Action::ArtNext, _) => {
                    let name = comp.next_artwork().map(art_name).unwrap_or_default();
                    followed = None;
                    hub.update(|s| {
                        s.art_image = name;
                        s.art_follow = false;
                    });
                }
                (Action::PresetNext, Engine::Milkdrop(m)) => m.step(1),
                (Action::PresetPrev, Engine::Milkdrop(m)) => m.step(-1),
                (Action::PresetRandom, Engine::Milkdrop(m)) => m.switch(true, m.blend),
                (Action::PresetLoad(name), Engine::Milkdrop(m)) => m.load_named(name.trim_end_matches(".milk")),
                (Action::PresetAuto(on), Engine::Milkdrop(m)) => m.set_auto(on),
                (Action::AudioSource(id), Engine::Milkdrop(m)) => m.pcm.choose(&id),
                (other, _) => hub.log("v1z", Level::Warn, format!("{other:?} needs MilkDrop")),
            }
        }
        let time = meter.frames() as f64 / hz;
        if let Engine::Placeholder(p) = &mut scene {
            p.level = hud::meter::synthetic(time).levels[0];
        }
        if let Some((w, h)) = shown.resize.lock().unwrap().take() {
            comp.resize(w, h);
            #[cfg(feature = "cef")]
            for layer in &layers {
                layer.resize(comp.size());
            }
        }
        let cue = hub.fly();
        let state = hub.state();
        if let Engine::Milkdrop(m) = &mut scene {
            if shown.hidden.load(Ordering::Relaxed) {
                m.unseen();
            }
            m.resize(&mut comp);
            m.tick(hud::track_key(&state.now).as_deref());
            if cue && m.rotation.auto {
                m.switch(false, hud::CUE_BLEND);
            }
        }
        let drawn = match &scene {
            Engine::Milkdrop(m) => m.drawn(),
            Engine::Placeholder(_) => comp.scene_size(),
        };
        if (comp.size(), drawn) != sizes {
            sizes = (comp.size(), drawn);
            let ((w, h), (sw, sh)) = sizes;
            hub.update(|s| s.output = format!("{w}x{h}@{hz:.0} · scene {sw}x{sh}"));
            hub.log("render", Level::Info, format!("output {w}x{h}@{hz:.2}, scene {sw}x{sh}"));
        }
        let want = state.art_follow.then(|| hub.followed()).flatten();
        if want.as_ref().map(|i| &i.path) != followed.as_ref() {
            match &want {
                Some(img) => comp.present_artwork(img),
                None => comp.release_artwork(),
            }
            followed = want.map(|i| i.path.clone());
            let name = match &followed {
                Some(p) => p.to_string_lossy().into_owned(),
                None => comp.artwork().0.map(art_name).unwrap_or_default(),
            };
            hub.update(|s| s.art_image = name);
        }
        #[cfg(feature = "cef")]
        for layer in layers.iter().filter(|_| state.web) {
            layer.frame(levels[0], levels[1], levels[2]);
        }
        comp.set_layers_visible(state.web);
        if state.art_palette != palette {
            palette = state.art_palette.clone();
            comp.set_palette(&palette);
        }
        comp.set_look(state.look());
        let (cursor, alpha) = pointer.cursor();
        comp.set_cursor(cursor, alpha);
        let stats = comp.frame(&mut scene)?;
        let source = comp.warp_source().name();
        if source != warp_source {
            warp_source = source;
            hub.update(|s| s.art_warp_source = source.into());
        }
        if let Engine::Milkdrop(m) = &mut scene {
            m.observe(stats.missed);
            std::thread::sleep(m.tend());
        }
        let sound = scene.sound(time);
        #[cfg(feature = "cef")]
        {
            levels = sound.levels;
        }
        comp.set_bass(sound.levels[0]);
        hub.publish(meter.sample(&stats, sound));
        if headless {
            deadline += Duration::from_secs_f64(1.0 / hz);
            match deadline.checked_duration_since(Instant::now()) {
                Some(d) => std::thread::sleep(d),
                None => deadline = Instant::now(),
            }
        }
    }
    Ok(())
}
