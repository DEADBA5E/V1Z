use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const SUCCESS: i32 = 0;
const BADF: i32 = 8;
const EXIST: i32 = 20;
const INVAL: i32 = 28;
const ISDIR: i32 = 31;
const NOENT: i32 = 44;
const NOTDIR: i32 = 54;
const NOTSUP: i32 = 58;

const CHAR_DEVICE: u8 = 2;
const DIRECTORY: u8 = 3;
const REGULAR: u8 = 4;

const PREOPEN: u32 = 3;
const O_CREAT: u32 = 1;
const O_DIRECTORY: u32 = 2;
const O_EXCL: u32 = 4;
const O_TRUNC: u32 = 8;

enum Open {
    Stdio(u32),
    File { data: Rc<RefCell<Vec<u8>>>, pos: usize },
    Dir { path: String },
}

#[derive(Default)]
struct Fs {
    files: BTreeMap<String, Rc<RefCell<Vec<u8>>>>,
    fds: Vec<Option<Open>>,
    lines: [Vec<u8>; 2],
}

thread_local! {
    static FS: RefCell<Fs> = RefCell::new(Fs {
        fds: vec![Some(Open::Stdio(0)), Some(Open::Stdio(1)), Some(Open::Stdio(2)), Some(Open::Dir { path: String::new() })],
        ..Default::default()
    });
}

pub fn add_file(path: &str, data: Vec<u8>) {
    FS.with_borrow_mut(|fs| {
        fs.files.insert(normalize("", path), Rc::new(RefCell::new(data)));
    });
}

pub fn has_file(path: &str) -> bool {
    FS.with_borrow(|fs| fs.files.contains_key(&normalize("", path)))
}

fn normalize(base: &str, path: &str) -> String {
    let mut parts: Vec<&str> = if path.starts_with('/') { vec![] } else { base.split('/').filter(|s| !s.is_empty()).collect() };
    for p in path.split(['/', '\\']) {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

impl Fs {
    fn is_dir(&self, path: &str) -> bool {
        if path.is_empty() {
            return true;
        }
        let prefix = format!("{path}/");
        self.files.range(prefix.clone()..).next().is_some_and(|(k, _)| k.starts_with(&prefix))
    }

    fn resolve(&self, path: &str) -> Option<String> {
        if self.files.contains_key(path) || self.is_dir(path) {
            return Some(path.to_string());
        }
        let lower = path.to_ascii_lowercase();
        self.files.keys().find(|k| k.to_ascii_lowercase() == lower).cloned()
    }

    fn base(&self, fd: u32) -> Option<String> {
        match self.fds.get(fd as usize)? {
            Some(Open::Dir { path }) => Some(path.clone()),
            _ => None,
        }
    }

    fn insert(&mut self, open: Open) -> u32 {
        match self.fds.iter().position(Option::is_none) {
            Some(i) => {
                self.fds[i] = Some(open);
                i as u32
            }
            None => {
                self.fds.push(Some(open));
                (self.fds.len() - 1) as u32
            }
        }
    }

    fn entries(&self, dir: &str) -> Vec<(String, u8)> {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let mut out: Vec<(String, u8)> = vec![(".".into(), DIRECTORY), ("..".into(), DIRECTORY)];
        for k in self.files.keys().filter(|k| k.starts_with(&prefix)) {
            let rest = &k[prefix.len()..];
            let (name, kind) = match rest.split_once('/') {
                Some((d, _)) => (d, DIRECTORY),
                None => (rest, REGULAR),
            };
            if out.last().is_none_or(|(n, _)| n != name) {
                out.push((name.to_string(), kind));
            }
        }
        out
    }

    fn flush(&mut self, stream: usize, all: bool) {
        let buf = &mut self.lines[stream];
        while let Some(i) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            log(stream, &line[..i]);
        }
        if all && !buf.is_empty() {
            log(stream, &std::mem::take(buf));
        }
    }
}

fn log(stream: usize, line: &[u8]) {
    let text = String::from_utf8_lossy(line);
    if stream == 1 {
        web_sys::console::warn_1(&text.as_ref().into());
    } else {
        web_sys::console::log_1(&text.as_ref().into());
    }
}

unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

unsafe fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(unsafe { bytes(ptr, len) }).into_owned()
}

unsafe fn put<T>(ptr: *mut u8, offset: usize, v: T) {
    unsafe { std::ptr::write_unaligned(ptr.add(offset) as *mut T, v) }
}

unsafe fn filestat(out: *mut u8, kind: u8, size: usize) {
    unsafe {
        std::ptr::write_bytes(out, 0, 64);
        put(out, 16, kind);
        put(out, 24, 1u64);
        put(out, 32, size as u64);
    }
}

macro_rules! wasi {
    ($($name:ident($($arg:ident: $ty:ty),*) $body:block)*) => {
        $(
            #[unsafe(no_mangle)]
            #[allow(clippy::missing_safety_doc)]
            pub unsafe extern "C" fn $name($($arg: $ty),*) -> i32 {
                #[allow(unused_unsafe)]
                unsafe { $body }
            }
        )*
    };
}

wasi! {
    __imported_wasi_snapshot_preview1_environ_sizes_get(count: *mut u32, size: *mut u32) {
        *count = 0;
        *size = 0;
        SUCCESS
    }

    __imported_wasi_snapshot_preview1_environ_get(_environ: *mut u32, _buf: *mut u8) {
        SUCCESS
    }

    __imported_wasi_snapshot_preview1_clock_time_get(_id: u32, _precision: u64, out: *mut u64) {
        let ms = js_sys::Date::now();
        *out = (ms * 1e6) as u64;
        SUCCESS
    }

    __imported_wasi_snapshot_preview1_fd_close(fd: u32) {
        FS.with_borrow_mut(|fs| match fs.fds.get_mut(fd as usize) {
            Some(slot @ Some(_)) if fd > PREOPEN => {
                *slot = None;
                SUCCESS
            }
            Some(Some(_)) => SUCCESS,
            _ => BADF,
        })
    }

    __imported_wasi_snapshot_preview1_fd_fdstat_get(fd: u32, out: *mut u8) {
        FS.with_borrow(|fs| {
            let kind = match fs.fds.get(fd as usize) {
                Some(Some(Open::Stdio(_))) => CHAR_DEVICE,
                Some(Some(Open::File { .. })) => REGULAR,
                Some(Some(Open::Dir { .. })) => DIRECTORY,
                _ => return BADF,
            };
            std::ptr::write_bytes(out, 0, 24);
            put(out, 0, kind);
            put(out, 8, u64::MAX);
            put(out, 16, u64::MAX);
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_fd_fdstat_set_flags(_fd: u32, _flags: u32) {
        SUCCESS
    }

    __imported_wasi_snapshot_preview1_fd_filestat_get(fd: u32, out: *mut u8) {
        FS.with_borrow(|fs| {
            match fs.fds.get(fd as usize) {
                Some(Some(Open::Stdio(_))) => filestat(out, CHAR_DEVICE, 0),
                Some(Some(Open::File { data, .. })) => filestat(out, REGULAR, data.borrow().len()),
                Some(Some(Open::Dir { .. })) => filestat(out, DIRECTORY, 0),
                _ => return BADF,
            }
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_fd_prestat_get(fd: u32, out: *mut u8) {
        if fd != PREOPEN {
            return BADF;
        }
        put(out, 0, 0u32);
        put(out, 4, 1u32);
        SUCCESS
    }

    __imported_wasi_snapshot_preview1_fd_prestat_dir_name(fd: u32, path: *mut u8, len: u32) {
        if fd != PREOPEN || len < 1 {
            return BADF;
        }
        *path = b'/';
        SUCCESS
    }

    __imported_wasi_snapshot_preview1_fd_read(fd: u32, iovs: *const u32, count: u32, nread: *mut u32) {
        FS.with_borrow_mut(|fs| {
            let Some(Some(Open::File { data, pos, .. })) = fs.fds.get_mut(fd as usize) else {
                return if matches!(fs.fds.get(fd as usize), Some(Some(Open::Stdio(_)))) { *nread = 0; SUCCESS } else { BADF };
            };
            let data = data.borrow();
            let mut total = 0;
            for i in 0..count as usize {
                let (buf, len) = (*iovs.add(i * 2) as *mut u8, *iovs.add(i * 2 + 1) as usize);
                let n = len.min(data.len().saturating_sub(*pos));
                std::ptr::copy_nonoverlapping(data.as_ptr().add(*pos), buf, n);
                *pos += n;
                total += n;
                if n < len {
                    break;
                }
            }
            *nread = total as u32;
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_fd_write(fd: u32, iovs: *const u32, count: u32, nwritten: *mut u32) {
        FS.with_borrow_mut(|fs| {
            let mut chunks = Vec::new();
            for i in 0..count as usize {
                chunks.push(bytes(*iovs.add(i * 2) as *const u8, *iovs.add(i * 2 + 1) as usize));
            }
            let total: usize = chunks.iter().map(|c| c.len()).sum();
            match fs.fds.get_mut(fd as usize) {
                Some(Some(Open::Stdio(s @ (1 | 2)))) => {
                    let s = *s as usize - 1;
                    for c in chunks {
                        fs.lines[s].extend_from_slice(c);
                    }
                    fs.flush(s, false);
                }
                Some(Some(Open::File { data, pos, .. })) => {
                    let mut data = data.borrow_mut();
                    for c in chunks {
                        if data.len() < *pos + c.len() {
                            data.resize(*pos + c.len(), 0);
                        }
                        data[*pos..*pos + c.len()].copy_from_slice(c);
                        *pos += c.len();
                    }
                }
                _ => return BADF,
            }
            *nwritten = total as u32;
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_fd_seek(fd: u32, offset: i64, whence: u32, out: *mut u64) {
        FS.with_borrow_mut(|fs| {
            let Some(Some(Open::File { data, pos, .. })) = fs.fds.get_mut(fd as usize) else { return BADF };
            let base = match whence {
                0 => 0,
                1 => *pos as i64,
                2 => data.borrow().len() as i64,
                _ => return INVAL,
            };
            let next = base + offset;
            if next < 0 {
                return INVAL;
            }
            *pos = next as usize;
            *out = next as u64;
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_fd_readdir(fd: u32, buf: *mut u8, len: u32, cookie: u64, used: *mut u32) {
        FS.with_borrow(|fs| {
            let Some(Some(Open::Dir { path })) = fs.fds.get(fd as usize) else { return BADF };
            let mut n = 0usize;
            let len = len as usize;
            for (i, (name, kind)) in fs.entries(path).into_iter().enumerate().skip(cookie as usize) {
                let mut entry = [0u8; 24];
                entry[0..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
                entry[8..16].copy_from_slice(&(i as u64 + 1).to_le_bytes());
                entry[16..20].copy_from_slice(&(name.len() as u32).to_le_bytes());
                entry[20] = kind;
                for b in entry.iter().chain(name.as_bytes()) {
                    if n == len {
                        *used = n as u32;
                        return SUCCESS;
                    }
                    *buf.add(n) = *b;
                    n += 1;
                }
            }
            *used = n as u32;
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_path_filestat_get(fd: u32, _flags: u32, path: *const u8, len: u32, out: *mut u8) {
        FS.with_borrow(|fs| {
            let Some(base) = fs.base(fd) else { return BADF };
            let Some(p) = fs.resolve(&normalize(&base, &text(path, len as usize))) else { return NOENT };
            match fs.files.get(&p) {
                Some(data) => filestat(out, REGULAR, data.borrow().len()),
                None => filestat(out, DIRECTORY, 0),
            }
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_path_open(fd: u32, _dirflags: u32, path: *const u8, len: u32, oflags: u32, _base: u64, _inheriting: u64, _fdflags: u32, out: *mut u32) {
        FS.with_borrow_mut(|fs| {
            let Some(base) = fs.base(fd) else { return BADF };
            let want = normalize(&base, &text(path, len as usize));
            let open = match fs.resolve(&want) {
                Some(_) if oflags & O_CREAT != 0 && oflags & O_EXCL != 0 => return EXIST,
                Some(p) if fs.files.contains_key(&p) => {
                    if oflags & O_DIRECTORY != 0 {
                        return NOTDIR;
                    }
                    let data = fs.files[&p].clone();
                    if oflags & O_TRUNC != 0 {
                        data.borrow_mut().clear();
                    }
                    Open::File { data, pos: 0 }
                }
                Some(p) => {
                    if oflags & O_CREAT != 0 {
                        return ISDIR;
                    }
                    Open::Dir { path: p }
                }
                None if oflags & O_CREAT != 0 => {
                    let data = Rc::new(RefCell::new(Vec::new()));
                    fs.files.insert(want.clone(), data.clone());
                    Open::File { data, pos: 0 }
                }
                None => return NOENT,
            };
            *out = fs.insert(open);
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_path_rename(fd: u32, old: *const u8, old_len: u32, new_fd: u32, new: *const u8, new_len: u32) {
        FS.with_borrow_mut(|fs| {
            let (Some(a), Some(b)) = (fs.base(fd), fs.base(new_fd)) else { return BADF };
            let from = normalize(&a, &text(old, old_len as usize));
            let to = normalize(&b, &text(new, new_len as usize));
            let Some(data) = fs.files.remove(&from) else { return NOENT };
            fs.files.insert(to, data);
            SUCCESS
        })
    }

    __imported_wasi_snapshot_preview1_path_unlink_file(fd: u32, path: *const u8, len: u32) {
        FS.with_borrow_mut(|fs| {
            let Some(base) = fs.base(fd) else { return BADF };
            match fs.files.remove(&normalize(&base, &text(path, len as usize))) {
                Some(_) => SUCCESS,
                None => NOENT,
            }
        })
    }

    __imported_wasi_snapshot_preview1_path_readlink(_fd: u32, _path: *const u8, _len: u32, _buf: *mut u8, _buf_len: u32, _used: *mut u32) {
        INVAL
    }

    __imported_wasi_snapshot_preview1_poll_oneoff(_subs: *const u8, _events: *mut u8, _n: u32, nevents: *mut u32) {
        *nevents = 0;
        NOTSUP
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __imported_wasi_snapshot_preview1_proc_exit(code: u32) -> ! {
    FS.with_borrow_mut(|fs| {
        fs.flush(0, true);
        fs.flush(1, true);
    });
    panic!("C code called exit({code})");
}
