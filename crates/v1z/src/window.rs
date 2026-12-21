use crate::Resize;
use render::Target;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

type Start = Box<dyn FnOnce(Target, (u32, u32)) -> JoinHandle<()>>;

struct App {
    quit: Arc<AtomicBool>,
    resize: Resize,
    start: Option<Start>,
    window: Option<Arc<Window>>,
    render: Option<JoinHandle<()>>,
    error: Option<anyhow::Error>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("V1Z").with_inner_size(LogicalSize::new(1280.0, 720.0));
        let started = (|| -> anyhow::Result<()> {
            let window = Arc::new(event_loop.create_window(attrs)?);
            let instance = render::instance();
            let surface = instance.create_surface(window.clone())?;
            let size = window.inner_size();
            let refresh_mhz = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(60_000);
            let start = self.start.take().expect("render starts once");
            self.render = Some(start(Target::Window { instance, surface, refresh_mhz }, (size.width, size.height)));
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
            WindowEvent::Resized(size) => *self.resize.lock().unwrap() = Some((size.width, size.height)),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.quit.load(Ordering::Relaxed) {
            event_loop.exit();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100)));
    }
}

pub fn run(quit: Arc<AtomicBool>, resize: Resize, start: impl FnOnce(Target, (u32, u32)) -> JoinHandle<()> + 'static) -> anyhow::Result<()> {
    let event_loop = EventLoop::new()?;
    let mut app = App { quit, resize, start: Some(Box::new(start)), window: None, render: None, error: None };
    event_loop.run_app(&mut app)?;
    app.quit.store(true, Ordering::Relaxed);
    if let Some(r) = app.render.take() {
        let _ = r.join();
    }
    app.error.map_or(Ok(()), Err)
}
