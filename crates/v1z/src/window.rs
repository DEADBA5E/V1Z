use crate::Shown;
use render::Target;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
#[cfg(target_os = "macos")]
use winit::event::{ElementState, KeyEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
#[cfg(target_os = "macos")]
use winit::keyboard::{Key, ModifiersState};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

type Start = Box<dyn FnOnce(Target, (u32, u32)) -> JoinHandle<()>>;

#[cfg(feature = "cef")]
pub type WebHost = Box<dyn FnOnce() -> anyhow::Result<weblayer::Host>>;
#[cfg(not(feature = "cef"))]
pub type WebHost = Box<dyn FnOnce() -> anyhow::Result<()>>;

pub struct Look {
    pub fullscreen: Option<Option<usize>>,
    pub page: Option<String>,
}

struct App {
    quit: Arc<AtomicBool>,
    shown: Arc<Shown>,
    look: Look,
    start: Option<Start>,
    window: Option<Arc<Window>>,
    render: Option<JoinHandle<()>>,
    error: Option<anyhow::Error>,
    #[cfg(target_os = "macos")]
    command: bool,
    #[cfg(feature = "cef")]
    web: Option<weblayer::Host>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let started = (|| -> anyhow::Result<()> {
            let mut attrs = Window::default_attributes().with_title("V1Z").with_inner_size(LogicalSize::new(1280.0, 720.0));
            if let Some(index) = self.look.fullscreen {
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(Some(monitor(event_loop, index)?))));
            }
            let window = Arc::new(event_loop.create_window(attrs)?);
            if self.look.fullscreen.is_some() {
                window.set_cursor_visible(false);
            }
            let instance = render::instance();
            let surface = instance.create_surface(window.clone())?;
            let size = window.inner_size();
            let refresh_mhz = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(60_000);
            let start = self.start.take().expect("render starts once");
            self.render = Some(start(Target::Window { instance, surface, refresh_mhz }, (size.width, size.height)));
            #[cfg(target_os = "macos")]
            if let Some(page) = &self.look.page {
                crate::mac::lay_over(&window, page)?;
            }
            self.window = Some(window);
            Ok(())
        })();
        if let Err(e) = started {
            self.error = Some(e);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.quit.store(true, Ordering::Relaxed);
                event_loop.exit();
            }
            WindowEvent::Resized(size) => *self.shown.resize.lock().unwrap() = Some((size.width, size.height)),
            #[cfg(target_os = "macos")]
            WindowEvent::ModifiersChanged(held) => self.command = !(held.state() - ModifiersState::SHIFT).is_empty(),
            #[cfg(target_os = "macos")]
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key: Key::Character(key), state: ElementState::Pressed, repeat: false, .. }, .. } if !self.command => {
                if let Some(window) = &self.window {
                    crate::mac::press(window, &key);
                }
            }
            WindowEvent::Occluded(hidden) => self.shown.hidden.store(hidden, Ordering::Relaxed),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.quit.load(Ordering::Relaxed) {
            event_loop.exit();
        }
        #[cfg(feature = "cef")]
        if let Some(web) = &self.web {
            web.pump();
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(4)));
            return;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100)));
    }
}

fn monitor(event_loop: &ActiveEventLoop, index: Option<usize>) -> anyhow::Result<MonitorHandle> {
    let primary = event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next());
    match index {
        None => primary.ok_or_else(|| anyhow::anyhow!("no monitor")),
        Some(i) => {
            let all: Vec<MonitorHandle> = event_loop.available_monitors().collect();
            let names: Vec<String> = all.iter().enumerate().map(|(n, m)| format!("{n}: {}", m.name().unwrap_or_default())).collect();
            all.get(i).cloned().ok_or_else(|| anyhow::anyhow!("no monitor {i} (have {})", names.join(", ")))
        }
    }
}

pub fn run(quit: Arc<AtomicBool>, shown: Arc<Shown>, look: Look, web: Option<WebHost>, start: impl FnOnce(Target, (u32, u32)) -> JoinHandle<()> + 'static) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    crate::mac::stay_awake();
    let event_loop = EventLoop::new()?;
    #[cfg(feature = "cef")]
    let web = web.map(|init| init()).transpose()?;
    #[cfg(not(feature = "cef"))]
    let _ = web;
    let mut app = App {
        quit,
        shown,
        look,
        start: Some(Box::new(start)),
        window: None,
        render: None,
        error: None,
        #[cfg(target_os = "macos")]
        command: false,
        #[cfg(feature = "cef")]
        web,
    };
    event_loop.run_app(&mut app)?;
    app.quit.store(true, Ordering::Relaxed);
    if let Some(r) = app.render.take() {
        let _ = r.join();
    }
    #[cfg(feature = "cef")]
    if let Some(web) = app.web.take() {
        web.shutdown();
    }
    app.error.map_or(Ok(()), Err)
}
