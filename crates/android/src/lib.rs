#![cfg(target_os = "android")]

mod bench;
mod bundle;
mod lights;
mod link;
mod memory;
mod show;

use android_activity::input::{InputEvent, KeyAction, Keycode};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags};
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};
use render::{Compositor, Options, Target};
use show::Show;
use std::thread::JoinHandle;
use std::time::Duration;

const REFRESH_HZ: f32 = 60.0;
const OUTPUT: (u32, u32) = (1280, 720);
const POLL_UNPACKING: Duration = Duration::from_millis(50);
const SCENE: (u32, u32) = (960, 540);

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let code = match run(&app) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("v1z: {e:#}");
            1
        }
    };
    // ! MilkDrop allows one instance per process, and Android would start the next activity in this one.
    std::process::exit(code);
}

fn property(name: &str) -> Option<String> {
    let name = std::ffi::CString::new(name).ok()?;
    let mut buf = [0u8; libc::PROP_VALUE_MAX as usize];
    let n = unsafe { libc::__system_property_get(name.as_ptr(), buf.as_mut_ptr().cast()) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

fn refresh_mhz() -> u32 {
    let hz = std::env::var("V1Z_REFRESH").ok().and_then(|hz| hz.parse().ok()).filter(|hz| (10.0..=1000.0).contains(hz)).unwrap_or(REFRESH_HZ);
    (hz * 1000.0).round() as u32
}

fn size_property(name: &str) -> Option<(u32, u32)> {
    property(name).and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
}

struct Host {
    app: AndroidApp,
    instance: wgpu::Instance,
    stage: Option<(Compositor, Show)>,
    unpacking: Option<JoinHandle<anyhow::Result<bundle::Files>>>,
    visible: bool,
}

impl Host {
    fn surface(&self) -> anyhow::Result<Option<(wgpu::Surface<'static>, (u32, u32))>> {
        let Some(window) = self.app.native_window() else { return Ok(None) };
        let size = size_property("debug.v1z.output").unwrap_or(OUTPUT);
        window.set_buffers_geometry(size.0 as i32, size.1 as i32, None)?;
        let raw = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(window.ptr().cast()));
        let surface = unsafe { self.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())), raw_window_handle: raw }) }?;
        Ok(Some((surface, size)))
    }

    fn unpacked(&self) -> bool {
        self.unpacking.as_ref().is_some_and(JoinHandle::is_finished)
    }

    fn show(&mut self) -> anyhow::Result<()> {
        if self.stage.is_none() && !self.unpacked() {
            return Ok(());
        }
        let Some((surface, size)) = self.surface()? else { return Ok(()) };
        match &mut self.stage {
            Some((comp, show)) => {
                comp.attach_surface(surface, size);
                show.resume();
            }
            None => {
                let Some(unpacking) = self.unpacking.take() else { return Ok(()) };
                let files = unpacking.join().map_err(|_| anyhow::anyhow!("unpacking panicked"))??;
                let target = Target::Window { instance: self.instance.clone(), surface, refresh_mhz: refresh_mhz() };
                let comp = Compositor::new(Options { target, size, scene_size: size_property("debug.v1z.scene").unwrap_or(SCENE), frame_latency: 2, grade_table: true })?;
                eprintln!("v1z: output {}x{} at {:.2} Hz, scene {:?}", size.0, size.1, 1000.0 / comp.period_ms(), comp.scene_size());
                let show = Show::new(&comp, &files)?;
                self.stage = Some((comp, show));
            }
        }
        self.visible = true;
        Ok(())
    }

    fn hide(&mut self) {
        self.visible = false;
        if let Some((comp, _)) = &mut self.stage {
            comp.detach_surface();
        }
    }

    fn keys(&mut self) {
        let Ok(mut events) = self.app.input_events_iter() else { return };
        while events.next(|event| {
            let InputEvent::KeyEvent(key) = event else { return InputStatus::Unhandled };
            let Some((_, show)) = &mut self.stage else { return InputStatus::Unhandled };
            let act: fn(&mut Show) = match key.key_code() {
                Keycode::DpadRight | Keycode::MediaNext => |s| s.next(),
                Keycode::DpadLeft | Keycode::MediaPrevious => |s| s.back(),
                Keycode::DpadUp | Keycode::DpadDown | Keycode::Menu | Keycode::Info => |s| s.cycle_hud(),
                Keycode::DpadCenter | Keycode::Enter | Keycode::MediaPlayPause => |s| s.toggle_auto(),
                _ => return InputStatus::Unhandled,
            };
            if key.action() == KeyAction::Down && key.repeat_count() == 0 {
                act(show);
            }
            InputStatus::Handled
        }) {}
    }
}

fn run(app: &AndroidApp) -> anyhow::Result<()> {
    app.set_window_flags(WindowManagerFlags::KEEP_SCREEN_ON | WindowManagerFlags::FULLSCREEN, WindowManagerFlags::empty());
    let mut host = Host { app: app.clone(), instance: render::instance(), stage: None, unpacking: None, visible: false };
    let unpacker = app.clone();
    host.unpacking = Some(std::thread::spawn(move || bundle::unpack(&unpacker)));
    loop {
        let (mut created, mut quit) = (false, false);
        let wait = match (host.visible, &host.unpacking) {
            (true, _) => Some(Duration::ZERO),
            (false, Some(_)) => Some(POLL_UNPACKING),
            (false, None) => None,
        };
        app.poll_events(wait, |event| {
            if let PollEvent::Main(event) = event {
                match event {
                    MainEvent::InitWindow { .. } => created = true,
                    MainEvent::TerminateWindow { .. } => host.hide(),
                    MainEvent::Stop | MainEvent::Destroy => quit = true,
                    _ => {}
                }
            }
        });
        if quit {
            if let Some((_, show)) = &host.stage {
                show.lights_out();
            }
            return Ok(());
        }
        if created || host.unpacked() {
            host.show()?;
        }
        host.keys();
        if !host.visible {
            continue;
        }
        let Some((comp, show)) = &mut host.stage else { continue };
        show.frame(comp)?;
    }
}
