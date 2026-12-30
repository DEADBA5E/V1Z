use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HIDE_AFTER: Duration = Duration::from_secs(3);
const FADE: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(all(feature = "wpe", target_os = "linux")), allow(dead_code))]
pub enum Event {
    Move(f32, f32),
    Down(f32, f32),
    Up(f32, f32),
}

pub struct Pointer {
    state: Mutex<(f32, f32, Option<Instant>)>,
}

impl Pointer {
    pub fn new(size: (u32, u32)) -> Arc<Self> {
        Arc::new(Self { state: Mutex::new((size.0 as f32 / 2.0, size.1 as f32 / 2.0, None)) })
    }

    pub fn cursor(&self) -> (Option<(f32, f32)>, f32) {
        let (x, y, moved) = *self.state.lock().unwrap();
        let Some(moved) = moved else { return (None, 0.0) };
        let idle = moved.elapsed();
        let alpha = if idle < HIDE_AFTER { 1.0 } else { (1.0 - (idle - HIDE_AFTER).as_secs_f32() / FADE).max(0.0) };
        (Some((x, y)), alpha)
    }

    #[cfg_attr(not(all(feature = "wpe", target_os = "linux")), allow(dead_code))]
    fn update(&self, f: impl FnOnce(&mut f32, &mut f32)) -> (f32, f32) {
        let mut s = self.state.lock().unwrap();
        let (x, y, moved) = &mut *s;
        f(x, y);
        *moved = Some(Instant::now());
        (*x, *y)
    }
}

#[cfg(target_os = "linux")]
pub fn spawn(pointer: Arc<Pointer>, size: (u32, u32), log: impl Fn(String) + Send + 'static, forward: impl Fn(Event) + Send + 'static) {
    use input::event::pointer::{ButtonState, PointerEvent};
    use input::event::{DeviceEvent, Event as LiEvent, EventTrait};
    use input::{DeviceCapability, Libinput, LibinputInterface};
    use std::os::fd::{AsRawFd, OwnedFd};
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    struct Interface;
    impl LibinputInterface for Interface {
        fn open_restricted(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32> {
            std::fs::OpenOptions::new()
                .custom_flags(flags)
                .read(true)
                .write(flags & libc::O_ACCMODE != libc::O_RDONLY)
                .open(path)
                .map(OwnedFd::from)
                .map_err(|e| e.raw_os_error().unwrap_or(libc::EIO))
        }
        fn close_restricted(&mut self, fd: OwnedFd) {
            drop(fd);
        }
    }

    let (w, h) = (size.0 as f32, size.1 as f32);
    let _ = std::thread::Builder::new().name("pointer".into()).spawn(move || {
        let mut li = Libinput::new_with_udev(Interface);
        if li.udev_assign_seat("seat0").is_err() {
            log("libinput: no seat0; mouse disabled".into());
            return;
        }
        let mut devices = 0;
        let mut announced = false;
        let started = Instant::now();
        loop {
            let mut pfd = libc::pollfd { fd: li.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            unsafe { libc::poll(&mut pfd, 1, 1000) };
            if li.dispatch().is_err() {
                return;
            }
            for event in &mut li {
                match event {
                    LiEvent::Device(DeviceEvent::Added(d)) if d.device().has_capability(DeviceCapability::Pointer) => {
                        devices += 1;
                        log(format!("mouse: {}", d.device().name()));
                    }
                    LiEvent::Pointer(PointerEvent::Motion(m)) => {
                        let (x, y) = pointer.update(|x, y| {
                            *x = (*x + m.dx() as f32 * 2.0).clamp(0.0, w - 1.0);
                            *y = (*y + m.dy() as f32 * 2.0).clamp(0.0, h - 1.0);
                        });
                        forward(Event::Move(x, y));
                    }
                    LiEvent::Pointer(PointerEvent::MotionAbsolute(m)) => {
                        let (x, y) = pointer.update(|x, y| {
                            *x = m.absolute_x_transformed(size.0) as f32;
                            *y = m.absolute_y_transformed(size.1) as f32;
                        });
                        forward(Event::Move(x, y));
                    }
                    LiEvent::Pointer(PointerEvent::Button(b)) if b.button() == 0x110 => {
                        let (x, y) = pointer.update(|_, _| {});
                        forward(if b.button_state() == ButtonState::Pressed { Event::Down(x, y) } else { Event::Up(x, y) });
                    }
                    _ => {}
                }
            }
            if !announced && devices == 0 && started.elapsed() > Duration::from_secs(2) {
                announced = true;
                log("mouse: no pointer devices readable (plug one in, or add this user to the input group)".into());
            }
        }
    });
}
