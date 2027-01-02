use crate::camera::Stream;
use std::ffi::{c_int, c_void};
use std::os::fd::BorrowedFd;
use std::sync::Mutex;

fn string(env: *mut jni_sys::JNIEnv, s: jni_sys::jstring) -> String {
    if s.is_null() {
        return String::new();
    }
    // ! `env` is the calling thread's JNI environment and `s` a live local reference.
    unsafe {
        let (Some(get), Some(release)) = ((**env).GetStringUTFChars, (**env).ReleaseStringUTFChars)
        else {
            return String::new();
        };
        let chars = get(env, s, std::ptr::null_mut());
        if chars.is_null() {
            return String::new();
        }
        let out = std::ffi::CStr::from_ptr(chars)
            .to_string_lossy()
            .into_owned();
        release(env, s, chars);
        out
    }
}

/// A direct buffer's bytes, for the length of the call that brought it.
unsafe fn bytes<'a>(env: *mut jni_sys::JNIEnv, buffer: jni_sys::jobject) -> Option<&'a [u8]> {
    if env.is_null() || buffer.is_null() {
        return None;
    }
    unsafe {
        let at = (**env).GetDirectBufferAddress?(env, buffer);
        let len = (**env).GetDirectBufferCapacity?(env, buffer);
        (!at.is_null() && len > 0).then(|| std::slice::from_raw_parts(at.cast(), len as usize))
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Battery_battery(
    _env: *mut c_void,
    _class: *mut c_void,
    percent: c_int,
    plugged: jni_sys::jboolean,
) {
    show::battery::report(u8::try_from(percent).ok(), plugged != 0);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Debug_debug(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    report: jni_sys::jstring,
) {
    show::debug::report(string(env, report));
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_MainActivity_awaitOutput(
    _env: *mut c_void,
    _class: *mut c_void,
) -> c_int {
    show::display::await_ask()
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_MainActivity_display(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    status: c_int,
    name: jni_sys::jstring,
    mode: c_int,
    modes: jni_sys::jstring,
) -> c_int {
    show::display::report(status, string(env, name), mode, &string(env, modes))
}

/// `MainActivity.cut(ByteBuffer pixels, int width, int height, int stride)`.
#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_MainActivity_cut(
    env: *mut jni_sys::JNIEnv,
    _this: *mut c_void,
    pixels: jni_sys::jobject,
    width: c_int,
    height: c_int,
    stride: c_int,
) {
    let size = [width, height, stride].map(usize::try_from);
    // ! The buffer is the image plane Java holds open for the length of this call.
    if let ([Ok(w), Ok(h), Ok(stride)], Some(rows)) = (size, unsafe { bytes(env, pixels) }) {
        show::webcuts::give(rows, w, h, stride);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Hotspot_awaitWanted(
    _env: *mut c_void,
    _class: *mut c_void,
) -> c_int {
    show::hotspot::await_wanted()
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Hotspot_state(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    up: c_int,
    ssid: jni_sys::jstring,
    passphrase: jni_sys::jstring,
    why: c_int,
) {
    show::hotspot::report(up, string(env, ssid), string(env, passphrase), why);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Dmx_awaitAsk(
    _env: *mut c_void,
    _class: *mut c_void,
) -> bool {
    show::lights::await_ask()
}

// ! Java closes its descriptor after this. The copy keeps the claimed interface.
#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Dmx_connect(
    _env: *mut c_void,
    _class: *mut c_void,
    fd: c_int,
) {
    // ! -2 is Dmx.java's ASKING: Android's prompt is up, nothing is answered yet.
    if fd == -2 {
        return show::lights::asking();
    }
    show::lights::plug(
        (fd >= 0).then(|| unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()),
    );
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Mic_awaitWanted(
    _env: *mut c_void,
    _class: *mut c_void,
) -> bool {
    show::mic::await_wanted()
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Mic_state(
    _env: *mut c_void,
    _class: *mut c_void,
    state: c_int,
) {
    show::mic::report(state);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Mic_pcm(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    block: jni_sys::jobject,
    len: c_int,
) {
    // ! `block` is the direct buffer Mic.java allocated and filled: `len` of its bytes are samples.
    let Some(block) = (unsafe { bytes(env, block) }) else {
        return;
    };
    let len = usize::try_from(len).unwrap_or(0).min(block.len());
    let (_, samples, _) = unsafe { block[..len].align_to::<i16>() };
    show::mic::hear(samples);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Wire_wire(
    _env: *mut c_void,
    _class: *mut c_void,
    handle: i64,
) {
    show::wire::set(handle as u64);
}

static STREAM: Mutex<Option<Stream>> = Mutex::new(None);

fn said(result: std::io::Result<()>) -> c_int {
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("camera: {e}");
            e.raw_os_error().unwrap_or(-1)
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Camera_start(
    _env: *mut c_void,
    _class: *mut c_void,
    fd: c_int,
    endpoint: c_int,
    packet: c_int,
    most: c_int,
) -> c_int {
    let mut stream = STREAM.lock().unwrap();
    *stream = None;
    said(
        Stream::start(fd, endpoint as u8, packet as usize, most as usize)
            .map(|started| *stream = Some(started)),
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Camera_save(
    env: *mut jni_sys::JNIEnv,
    _class: *mut c_void,
    path: jni_sys::jstring,
    skip: c_int,
) -> c_int {
    let path = string(env, path);
    said(match STREAM.lock().unwrap().as_mut() {
        Some(stream) => stream
            .next(skip as usize)
            .and_then(|picture| std::fs::write(path, picture)),
        None => Err(std::io::ErrorKind::NotConnected.into()),
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Camera_stop(
    _env: *mut c_void,
    _class: *mut c_void,
    fd: c_int,
) {
    *STREAM.lock().unwrap() = None;
    crate::camera::give_back(fd);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Scan_show(
    _env: *mut c_void,
    _class: *mut c_void,
    pattern: c_int,
) -> bool {
    show::scan::show(pattern as u32)
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Scan_end(_env: *mut c_void, _class: *mut c_void) {
    show::scan::end();
}
