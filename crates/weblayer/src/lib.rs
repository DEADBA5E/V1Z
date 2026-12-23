mod import;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "linux")]
mod x11;

use cef::{args::Args, *};
use render::LayerSlot;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub type Log = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Default)]
pub struct Display {
    #[cfg(target_os = "linux")]
    display: Option<x11::Display>,
}

impl Display {
    pub fn started(&self) -> Option<&str> {
        #[cfg(target_os = "linux")]
        return self.display.as_ref().map(|d| d.name.as_str());
        #[cfg(not(target_os = "linux"))]
        None
    }
}

pub fn prepare() -> anyhow::Result<Display> {
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    anyhow::bail!("web layers only run on Linux and macOS");
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_none() {
        let d = x11::Display::spawn()?;
        unsafe { std::env::set_var("DISPLAY", &d.name) };
        return Ok(Display { display: Some(d) });
    }
    #[allow(unreachable_code)]
    Ok(Display::default())
}

pub fn subprocess() -> Option<i32> {
    if !std::env::args().any(|a| a.starts_with("--type=")) {
        return None;
    }
    #[cfg(target_os = "macos")]
    let _loader = {
        let loader = library_loader::LibraryLoader::new(&std::env::current_exe().ok()?, true);
        if !loader.load() {
            return Some(1);
        }
        loader
    };
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = Args::new();
    let mut app = AppBuilder::new(LayerApp);
    Some(execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut()))
}

pub struct Host {
    #[cfg(target_os = "macos")]
    _loader: library_loader::LibraryLoader,
}

impl Host {
    pub fn init(log: &Log) -> anyhow::Result<Self> {
        #[cfg(target_os = "linux")]
        anyhow::ensure!(std::env::var_os("DISPLAY").is_some(), "web layers need an X display: call weblayer::prepare before starting threads");
        #[cfg(target_os = "macos")]
        let loader = {
            let loader = library_loader::LibraryLoader::new(&std::env::current_exe()?, false);
            anyhow::ensure!(loader.load(), "couldn't load the Chromium Embedded Framework (run v1z from its .app bundle)");
            mac::adopt_app();
            loader
        };
        let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
        let args = Args::new();
        let mut app = AppBuilder::new(LayerApp);
        let _ = execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
        sweep_caches();
        let (resources_dir_path, locales_dir_path) = resource_dirs();
        let settings = Settings {
            windowless_rendering_enabled: 1,
            no_sandbox: 1,
            multi_threaded_message_loop: cfg!(target_os = "linux") as _,
            external_message_pump: cfg!(target_os = "macos") as _,
            root_cache_path: CefString::from(cache_dir().to_string_lossy().as_ref()),
            resources_dir_path,
            locales_dir_path,
            ..Default::default()
        };
        anyhow::ensure!(initialize(Some(args.as_main_args()), Some(&settings), Some(&mut app), std::ptr::null_mut()) == 1, "CEF didn't initialize");
        log("Chromium ready for web layers".into());
        Ok(Self {
            #[cfg(target_os = "macos")]
            _loader: loader,
        })
    }

    pub fn pump(&self) {
        if cfg!(target_os = "macos") {
            do_message_loop_work();
        }
    }

    pub fn shutdown(self) {
        let closed = Arc::new(AtomicBool::new(false));
        {
            let closed = closed.clone();
            post_ui(move || {
                BROWSERS.with_borrow_mut(|b| {
                    for (_, browser) in b.drain() {
                        if let Some(host) = browser.host() {
                            host.close_browser(1);
                        }
                    }
                });
                closed.store(true, Ordering::Relaxed);
            });
        }
        for _ in 0..50 {
            self.pump();
            std::thread::sleep(Duration::from_millis(10));
            if closed.load(Ordering::Relaxed) {
                break;
            }
        }
        for _ in 0..20 {
            self.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
        shutdown();
    }
}

fn cache_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("v1z-web-{}", std::process::id()))
}

#[cfg(unix)]
fn sweep_caches() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(cache_pid) else { continue };
        let gone = unsafe { libc::kill(pid, 0) } != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
        if gone && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(not(unix))]
fn sweep_caches() {}

fn cache_pid(name: &str) -> Option<i32> {
    name.strip_prefix("v1z-web-")?.parse().ok().filter(|&pid| pid > 0)
}

#[cfg(test)]
mod tests {
    use super::cache_pid;

    #[test]
    fn cache_names() {
        for (name, want) in [
            ("v1z-web-8426", Some(8426)),
            ("v1z-web-8426.log", None),
            ("v1z-web", None),
            ("v1z-web-0", None),
            ("v1z-web--1", None),
            ("other-8426", None),
        ] {
            assert_eq!(cache_pid(name), want, "{name}");
        }
    }
}

#[cfg(target_os = "linux")]
fn resource_dirs() -> (CefString, CefString) {
    let resources = std::env::var("CEF_RESOURCES").unwrap_or_else(|_| env!("CEF_DIR").to_string());
    (CefString::from(resources.as_str()), CefString::from(format!("{resources}/locales").as_str()))
}

#[cfg(not(target_os = "linux"))]
fn resource_dirs() -> (CefString, CefString) {
    Default::default()
}

pub struct Spec {
    pub log: Log,
    pub scale: f32,
    pub size: (u32, u32),
    pub url: String,
}

pub struct Layer {
    id: u32,
    pending: Arc<AtomicBool>,
    size: Arc<Mutex<(u32, u32)>>,
}

static NEXT: AtomicU32 = AtomicU32::new(1);

thread_local! {
    static BROWSERS: RefCell<HashMap<u32, Browser>> = RefCell::new(HashMap::new());
}

impl Layer {
    pub fn open(spec: Spec, device: wgpu::Device, queue: wgpu::Queue, slot: Arc<LayerSlot>) -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let size = Arc::new(Mutex::new(spec.size));
        let shared = size.clone();
        post_ui(move || {
            let log = spec.log.clone();
            let handler = Handler { device, failed: Arc::default(), log: log.clone(), queue, scale: spec.scale, size: shared, slot };
            let window = WindowInfo { windowless_rendering_enabled: 1, shared_texture_enabled: 1, external_begin_frame_enabled: 1, ..Default::default() };
            let settings = BrowserSettings { windowless_frame_rate: 60, background_color: 0, ..Default::default() };
            let mut client = ClientBuilder::new(RenderHandlerBuilder::new(handler), log.clone());
            match browser_host_create_browser_sync(Some(&window), Some(&mut client), Some(&spec.url.as_str().into()), Some(&settings), None, None) {
                Some(browser) => {
                    log(format!("web layer {id}: {}", spec.url));
                    BROWSERS.with_borrow_mut(|b| b.insert(id, browser));
                }
                None => log(format!("web layer {id}: couldn't open {}", spec.url)),
            }
        });
        Self { id, pending: Arc::default(), size }
    }

    pub fn resize(&self, size: (u32, u32)) {
        if std::mem::replace(&mut *self.size.lock().unwrap(), size) == size {
            return;
        }
        let id = self.id;
        post_ui(move || {
            BROWSERS.with_borrow(|b| {
                if let Some(host) = b.get(&id).and_then(|browser| browser.host()) {
                    host.was_resized();
                }
            });
        });
    }

    pub fn frame(&self, bass: f32, mid: f32, treb: f32) {
        if self.pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let (id, pending) = (self.id, self.pending.clone());
        post_ui(move || {
            pending.store(false, Ordering::Release);
            BROWSERS.with_borrow(|b| {
                let Some(browser) = b.get(&id) else { return };
                if let Some(host) = browser.host() {
                    host.send_external_begin_frame();
                }
                if let Some(frame) = browser.main_frame() {
                    let js = format!("window.__play?.feed?.({{bass:{bass:.4},mid:{mid:.4},treb:{treb:.4}}})");
                    frame.execute_java_script(Some(&js.as_str().into()), None, 0);
                }
            });
        });
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        let id = self.id;
        post_ui(move || {
            if let Some(browser) = BROWSERS.with_borrow_mut(|b| b.remove(&id))
                && let Some(host) = browser.host()
            {
                host.close_browser(1);
            }
        });
    }
}

type Job = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

wrap_task! {
    struct RunTask {
        job: Job,
    }

    impl Task {
        fn execute(&self) {
            if let Some(job) = self.job.lock().unwrap().take() {
                job();
            }
        }
    }
}

fn post_ui(f: impl FnOnce() + Send + 'static) {
    let job: Job = Arc::new(Mutex::new(Some(Box::new(f))));
    post_task(ThreadId::UI, Some(&mut RunTask::new(job)));
}

#[derive(Clone)]
struct Handler {
    device: wgpu::Device,
    failed: Arc<AtomicBool>,
    log: Log,
    queue: wgpu::Queue,
    scale: f32,
    size: Arc<Mutex<(u32, u32)>>,
    slot: Arc<LayerSlot>,
}

impl Handler {
    fn paint(&self, info: &AcceleratedPaintInfo) -> anyhow::Result<()> {
        let shared = import::import(&self.device, info)?;
        let coded = shared.size();
        let v = &info.extra.visible_rect;
        let (x, y, w, h) = if v.width > 0 && v.height > 0 { (v.x as u32, v.y as u32, v.width as u32, v.height as u32) } else { (0, 0, coded.width, coded.height) };
        anyhow::ensure!(x + w <= coded.width && y + h <= coded.height, "visible rect {x},{y} {w}x{h} outside {}x{}", coded.width, coded.height);
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        self.slot.publish(&self.device, &self.queue, size, shared.format(), |enc, target| {
            enc.copy_texture_to_texture(wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z: 0 }, ..shared.as_image_copy() }, target.as_image_copy(), size);
        })
    }

    fn fail(&self, message: String) {
        if !self.failed.swap(true, Ordering::Relaxed) {
            (self.log)(message);
        }
    }
}

wrap_render_handler! {
    struct RenderHandlerBuilder {
        handler: Handler,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect {
                let (w, h) = *self.handler.size.lock().unwrap();
                rect.width = (w as f32 / self.handler.scale).round() as _;
                rect.height = (h as f32 / self.handler.scale).round() as _;
            }
        }

        fn screen_info(&self, _browser: Option<&mut Browser>, info: Option<&mut ScreenInfo>) -> ::std::os::raw::c_int {
            let Some(info) = info else { return 0 };
            info.device_scale_factor = self.handler.scale;
            1
        }

        fn on_accelerated_paint(&self, _browser: Option<&mut Browser>, kind: PaintElementType, _dirty: Option<&[Rect]>, info: Option<&AcceleratedPaintInfo>) {
            if kind != PaintElementType::default() {
                return;
            }
            if let Some(info) = info
                && let Err(e) = self.handler.paint(info)
            {
                self.handler.fail(format!("web layer frame import failed: {e:#}"));
            }
        }

        fn on_paint(&self, _browser: Option<&mut Browser>, _kind: PaintElementType, _dirty: Option<&[Rect]>, _buffer: *const u8, _width: ::std::os::raw::c_int, _height: ::std::os::raw::c_int) {
            self.handler.fail("web layer fell back to software frames; shared GPU textures aren't available".into());
        }
    }
}

#[derive(Clone)]
struct Console {
    log: Log,
}

wrap_display_handler! {
    struct DisplayHandlerBuilder {
        console: Console,
    }

    impl DisplayHandler {
        fn on_console_message(&self, _browser: Option<&mut Browser>, _level: LogSeverity, message: Option<&CefString>, _source: Option<&CefString>, _line: ::std::os::raw::c_int) -> ::std::os::raw::c_int {
            if let Some(m) = message {
                (self.console.log)(format!("web layer: {m}"));
            }
            0
        }
    }
}

wrap_client! {
    struct ClientBuilder {
        render_handler: RenderHandler,
        log: Log,
    }

    impl Client {
        fn render_handler(&self) -> Option<cef::RenderHandler> {
            Some(self.render_handler.clone())
        }

        fn display_handler(&self) -> Option<cef::DisplayHandler> {
            Some(DisplayHandlerBuilder::new(Console { log: self.log.clone() }))
        }
    }
}

#[derive(Clone)]
struct LayerApp;

wrap_app! {
    struct AppBuilder {
        app: LayerApp,
    }

    impl App {
        fn on_before_command_line_processing(&self, _kind: Option<&CefStringUtf16>, command_line: Option<&mut CommandLine>) {
            let Some(cl) = command_line else { return };
            for switch in ["enable-unsafe-webgpu", "ignore-gpu-blocklist", "no-first-run", "disable-gpu-vsync", "use-mock-keychain"] {
                cl.append_switch(Some(&switch.into()));
            }
            cl.append_switch_with_value(Some(&"password-store".into()), Some(&"basic".into()));
            if cfg!(target_os = "linux") {
                cl.append_switch_with_value(Some(&"ozone-platform".into()), Some(&"x11".into()));
                cl.append_switch_with_value(Some(&"enable-features".into()), Some(&"Vulkan,VulkanFromANGLE,DefaultANGLEVulkan".into()));
                cl.append_switch_with_value(Some(&"use-angle".into()), Some(&"vulkan".into()));
            }
        }
    }
}
