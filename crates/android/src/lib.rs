//! DEADSH0W on Android: the windows, touches, sound and encoder the show
//! (`crates/show`) runs with. Off Android there is nothing here to build.

#![cfg(target_os = "android")]

mod bundle;
mod camera;
mod encoder;
mod input;
mod jni;
mod memory;
mod output;

use android_activity::input::{InputEvent, KeyAction, Keycode};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags};
use ndk::native_window::NativeWindow;
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use show::host::{Host, Press, Setup, View, Window};
use std::time::Duration;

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

fn window(
    instance: &wgpu::Instance,
    window: NativeWindow,
    size: (u32, u32),
    hz: Option<f64>,
) -> anyhow::Result<Window> {
    Ok(Window {
        surface: surface_on(instance, &window)?,
        size,
        hz,
        keep: Box::new(window),
    })
}

fn view(app: &AndroidApp) -> View {
    let scale = (app.config().density().unwrap_or(420) as f32 / 160.0).clamp(1.0, 4.0);
    let content = app.content_rect();
    let at = |x: i32, y: i32| egui::pos2(x as f32 / scale, y as f32 / scale);
    View {
        scale,
        content: egui::Rect::from_min_max(
            at(content.left, content.top),
            at(content.right, content.bottom),
        ),
    }
}

/// Keep the show's windows in step with what Android has given us.
fn windows(app: &AndroidApp, host: &mut Host, shown: bool, seen: &mut u64) {
    match app.native_window().filter(|_| shown) {
        Some(native) => {
            let size = (native.width() as u32, native.height() as u32);
            if host.has_screen() {
                host.resize_screen(size);
            } else {
                match window(host.instance(), native, size, None) {
                    Ok(w) => host.set_screen(Some(w)),
                    Err(e) => eprintln!("deadsh0w: the droid screen: {e:#}"),
                }
            }
        }
        None => host.set_screen(None),
    }
    if let Some(change) = output::changed(seen) {
        host.set_display(None);
        output::released(*seen);
        if let Some((native, w, h)) = change {
            match window(host.instance(), native, (w, h), show::display::hz()) {
                Ok(w) => host.set_display(Some(w)),
                Err(e) => eprintln!("deadsh0w: the external display: {e:#}"),
            }
        }
    }
}

fn take_input(app: &AndroidApp, host: &mut Host, scale: f32) {
    let Ok(mut events) = app.input_events_iter() else {
        return;
    };
    while events.next(|event| match event {
        InputEvent::MotionEvent(motion) => {
            input::touch(motion, scale, host);
            InputStatus::Handled
        }
        // Back would leave the app, and the room dark: it does nothing here.
        InputEvent::KeyEvent(key) if key.key_code() == Keycode::Back => InputStatus::Handled,
        // a TV remote: left and right change the scene, up and down the
        // HUD, OK holds the scene (or lets the scenes change again)
        InputEvent::KeyEvent(key) => {
            let press = match key.key_code() {
                Keycode::DpadRight | Keycode::MediaNext => Press::Next,
                Keycode::DpadLeft | Keycode::MediaPrevious => Press::Back,
                Keycode::DpadUp | Keycode::DpadDown | Keycode::Menu | Keycode::Info => Press::Hud,
                Keycode::DpadCenter | Keycode::Enter | Keycode::MediaPlayPause => Press::Hold,
                _ => return InputStatus::Unhandled,
            };
            if key.action() == KeyAction::Down && key.repeat_count() == 0 {
                host.press(press);
            }
            InputStatus::Handled
        }
        _ => InputStatus::Unhandled,
    }) {}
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
    eprintln!("deadsh0w: {}", show::cores::prefer_fast());
    app.set_window_flags(
        WindowManagerFlags::KEEP_SCREEN_ON | WindowManagerFlags::FULLSCREEN,
        WindowManagerFlags::empty(),
    );
    let (unpacker, instance) = (app.clone(), render::instance());
    let encoders = instance.clone();
    let mut host = Host::new(Setup {
        instance,
        solo: solo(app),
        solo_always: app.external_data_path().is_some_and(|dir| {
            std::fs::read_to_string(dir.join("solo")).is_ok_and(|s| s.trim() == "always")
        }),
        files: std::thread::spawn(move || bundle::unpack(&unpacker)),
        encoder: Box::new(move |kind, cfg, feed, gpu| {
            let encoder = encoder::Encoder::start(kind, cfg, feed, gpu, &encoders)?;
            Ok(Box::new(encoder))
        }),
    });
    let (mut shown, mut seen) = (false, 0);
    loop {
        let mut quit = false;
        app.poll_events(Some(Duration::ZERO), |event| {
            if let PollEvent::Main(event) = event {
                match event {
                    MainEvent::InitWindow { .. } => shown = true,
                    MainEvent::TerminateWindow { .. } => {
                        shown = false;
                        host.set_screen(None);
                    }
                    MainEvent::Destroy => quit = true,
                    _ => {}
                }
            }
        });
        if quit {
            return Ok(());
        }
        windows(app, &mut host, shown, &mut seen);
        let view = view(app);
        take_input(app, &mut host, view.scale);
        std::thread::sleep(host.step(&view)?);
    }
}
