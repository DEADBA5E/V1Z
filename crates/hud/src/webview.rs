use render::{Frame, Mailbox, OverlaySink, Pixels};
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::os::fd::BorrowedFd;
use std::sync::Arc;
use std::time::Instant;

#[repr(C)]
struct RawFrame {
    id: *mut c_void,
    fd: c_int,
    fourcc: u32,
    modifier: u64,
    stride: u32,
    offset: u32,
    width: u32,
    height: u32,
    n_planes: u32,
    is_shm: c_int,
    shm_data: *const u8,
    shm_stride: u32,
}

type FrameCb = extern "C" fn(*mut c_void, *const RawFrame);
type EventCb = extern "C" fn(*mut c_void, c_int, *const c_char);

unsafe extern "C" {
    fn webview_set_formats(fourcc: u32, mods: *const u64, n: c_uint);
    fn webview_run(url: *const c_char, w: c_int, h: c_int, scale: f64, f: FrameCb, e: EventCb, ud: *mut c_void) -> c_int;
    fn webview_frame_done(id: *mut c_void);
    fn webview_release(id: *mut c_void);
    fn webview_eval(js: *const c_char);
    fn webview_pointer(x: f64, y: f64, state: c_int);
    fn webview_quit();
}

pub struct Webview;

pub enum Pointer {
    Move,
    Down,
    Up,
}

struct Ctx {
    mailbox: Arc<Mailbox>,
    on_event: Box<dyn Fn(&str)>,
}

extern "C" fn on_frame(ud: *mut c_void, f: *const RawFrame) {
    let ctx = unsafe { &*(ud as *const Ctx) };
    let f = unsafe { &*f };
    let pixels = if f.is_shm != 0 {
        let len = (f.shm_stride * f.height) as usize;
        Pixels::Cpu { data: unsafe { std::slice::from_raw_parts(f.shm_data, len) }.to_vec(), stride: f.shm_stride, bgra: true }
    } else {
        let Ok(fd) = unsafe { BorrowedFd::borrow_raw(f.fd) }.try_clone_to_owned() else {
            Webview.frame_done(f.id as usize);
            Webview.release(f.id as usize);
            return;
        };
        Pixels::DmaBuf { fd, fourcc: f.fourcc, modifier: f.modifier, stride: f.stride, offset: f.offset }
    };
    let frame = Frame { id: f.id as usize, width: f.width, height: f.height, pixels, arrived: Instant::now() };
    if let Some(old) = ctx.mailbox.put(frame) {
        Webview.frame_done(old.id);
        Webview.release(old.id);
    }
}

extern "C" fn on_event(ud: *mut c_void, kind: c_int, text: *const c_char) {
    let ctx = unsafe { &*(ud as *const Ctx) };
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    match kind {
        1 => ctx.mailbox.bump_generation(),
        2 => (ctx.on_event)(&format!("loaded {text}")),
        4 => (ctx.on_event)(&format!("web process terminated ({text}), reloading")),
        _ => {}
    }
}

impl Webview {
    pub fn set_formats(fourcc: u32, modifiers: &[u64]) {
        unsafe { webview_set_formats(fourcc, modifiers.as_ptr(), modifiers.len() as c_uint) }
    }

    pub fn run(url: &str, size: (u32, u32), scale: f64, mailbox: Arc<Mailbox>, events: impl Fn(&str) + 'static) {
        let ctx = Box::into_raw(Box::new(Ctx { mailbox, on_event: Box::new(events) }));
        let url = CString::new(url).unwrap();
        unsafe { webview_run(url.as_ptr(), size.0 as c_int, size.1 as c_int, scale, on_frame, on_event, ctx as *mut c_void) };
        drop(unsafe { Box::from_raw(ctx) });
    }

    pub fn eval(&self, js: &str) {
        let js = CString::new(js).unwrap();
        unsafe { webview_eval(js.as_ptr()) }
    }

    pub fn pointer(&self, x: f64, y: f64, p: Pointer) {
        let state = match p {
            Pointer::Up => 0,
            Pointer::Down => 1,
            Pointer::Move => 2,
        };
        unsafe { webview_pointer(x, y, state) }
    }

    pub fn quit(&self) {
        unsafe { webview_quit() }
    }
}

impl OverlaySink for Webview {
    fn frame_done(&self, id: usize) {
        unsafe { webview_frame_done(id as *mut c_void) }
    }

    fn release(&self, id: usize) {
        unsafe { webview_release(id as *mut c_void) }
    }
}
