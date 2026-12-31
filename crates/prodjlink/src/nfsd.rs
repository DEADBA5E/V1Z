//! The NFS version 2 server a serving device runs: the read-only export a
//! deck mounts to pull a track's audio (and, when asked, its artwork and
//! analysis files). A port of L1NK's `nfs` server — portmap, mount v1 and
//! NFS v2 over UDP — over a [`crate::library::Library`]'s file tree.
//!
//! The XDR and RPC framing is shared with the client ([`crate::nfs`]); this
//! is the answering half, pure in its dispatch ([`Export`], tested) with the
//! sockets in [`Server`].

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::library::Library;
use crate::nfs::{Decoder, Encoder};
use crate::sha256;

// Programs and procedures.
const PORTMAP: u32 = 100_000;
const MOUNT: u32 = 100_005;
const MOUNT_V1: u32 = 1;
const NFS: u32 = 100_003;
const NFS_V2: u32 = 2;
const PROTO_UDP: u32 = 17;

const PROC_GETPORT: u32 = 3;
const PROC_MNT: u32 = 1;
const PROC_GETATTR: u32 = 1;
const PROC_LOOKUP: u32 = 4;
const PROC_READ: u32 = 6;
const PROC_STATFS: u32 = 17;

// Status codes.
const OK: u32 = 0;
const IO: u32 = 5;
const NO_ENT: u32 = 2;
const NOT_DIR: u32 = 20;
const IS_DIR: u32 = 21;
const ROFS: u32 = 30;
const STALE: u32 = 70;

const TYPE_REG: u32 = 1;
const TYPE_DIR: u32 = 2;
const BLOCK_SIZE: u32 = 4096;
const MAX_READ: usize = 32_768;
const HANDLE: usize = 32;

/// A stable 32-byte NFS v2 file handle: the SHA-256 of the export-relative
/// path (no leading slash).
fn handle(path: &str) -> [u8; HANDLE] {
    sha256::sha256(path.as_bytes())
}

/// The file view an NFS server serves, over a library's files. Paths are
/// `/`-separated and relative to the mount root ("" is the root directory).
pub struct Export {
    library: Arc<Library>,
    dirs: BTreeSet<String>,
    handles: BTreeMap<[u8; HANDLE], String>,
}

/// The library path (`/Contents/…`) for an export-relative path.
fn library_key(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!("/{path}")
    }
}

impl Export {
    /// Build the export's directory index and handle table from a library.
    pub fn new(library: Arc<Library>) -> Export {
        let mut dirs = BTreeSet::new();
        dirs.insert(String::new());
        let mut handles = BTreeMap::new();
        handles.insert(handle(""), String::new());
        for (path, _) in library.files() {
            let rel = path.trim_start_matches('/');
            let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
            let mut acc = String::new();
            for part in &parts[..parts.len().saturating_sub(1)] {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(part);
                if dirs.insert(acc.clone()) {
                    handles.insert(handle(&acc), acc.clone());
                }
            }
            let rel = rel.to_string();
            handles.entry(handle(&rel)).or_insert(rel);
        }
        Export {
            library,
            dirs,
            handles,
        }
    }

    /// The file or directory attributes at `path`, or `None` when it is not
    /// in the export. A file's size is the library's, known without a read.
    pub fn attributes(&self, path: &str) -> Option<(bool, u64)> {
        if self.dirs.contains(path) {
            return Some((true, BLOCK_SIZE as u64));
        }
        self.library
            .size(&library_key(path))
            .map(|size| (false, size))
    }

    /// A slice of a file, `count` bytes from `offset`, asked of the library's
    /// source. An error is the source's: the deck sees that read fail, and
    /// the server keeps answering.
    pub fn read(&self, path: &str, offset: u64, count: usize) -> io::Result<Vec<u8>> {
        self.library.read(&library_key(path), offset, count)
    }

    /// The entries of a directory, in name order.
    pub fn list(&self, directory: &str) -> Vec<String> {
        let prefix = if directory.is_empty() {
            String::new()
        } else {
            format!("{directory}/")
        };
        let mut names = BTreeSet::new();
        for d in &self.dirs {
            if let Some(rest) = d.strip_prefix(&prefix) {
                if !rest.is_empty() {
                    names.insert(rest.split('/').next().unwrap_or("").to_string());
                }
            }
        }
        for (path, _) in self.library.files() {
            let rel = path.trim_start_matches('/');
            if let Some(rest) = rel.strip_prefix(&prefix) {
                if !rest.is_empty() {
                    names.insert(rest.split('/').next().unwrap_or("").to_string());
                }
            }
        }
        names.into_iter().collect()
    }

    fn path_for(&self, h: &[u8; HANDLE]) -> Option<&str> {
        self.handles.get(h).map(String::as_str)
    }

    fn file_id(&self, path: &str) -> u32 {
        let h = handle(path);
        u32::from_be_bytes([h[0], h[1], h[2], h[3]])
    }
}

/// The 17-field NFS v2 fattr (68 bytes).
fn fattr(kind: u32, size: u64, file_id: u32) -> Vec<u8> {
    let size = (size.min(u32::MAX as u64)) as u32;
    let blocks = size / BLOCK_SIZE + u32::from(!size.is_multiple_of(BLOCK_SIZE));
    let (mode, nlink) = if kind == TYPE_DIR {
        (0o040555u32, 2u32)
    } else {
        (0o100444u32, 1u32)
    };
    let mut e = Encoder::default();
    e.uint32(&[
        kind, mode, nlink, 0, // uid
        0, // gid
        size, BLOCK_SIZE, 0, // rdev
        blocks, 1, // fsid
        file_id,
    ]);
    for _ in 0..3 {
        e.uint32(&[0, 0]); // atime, mtime, ctime
    }
    e.b
}

/// A `[u32]` status alone.
fn status(code: u32) -> Vec<u8> {
    let mut e = Encoder::default();
    e.uint32(&[code]);
    e.b
}

// MARK: - the three programs' dispatch (pure, over an `Export`)

fn nfs_dispatch(proc_: u32, args: &[u8], export: &Export) -> Option<Vec<u8>> {
    match proc_ {
        0 | 3 | 7 => Some(Vec::new()), // NULL, ROOT, WRITECACHE
        PROC_GETATTR => {
            let h = fixed_handle(args)?;
            let Some(path) = export.path_for(&h) else {
                return Some(status(STALE));
            };
            let Some((is_dir, size)) = export.attributes(path) else {
                return Some(status(NO_ENT));
            };
            let mut e = Encoder::default();
            e.uint32(&[OK]);
            e.b.extend(fattr(
                if is_dir { TYPE_DIR } else { TYPE_REG },
                size,
                export.file_id(path),
            ));
            Some(e.b)
        }
        PROC_LOOKUP => {
            let mut d = Decoder::new(args);
            let mut dir_h = [0u8; HANDLE];
            dir_h.copy_from_slice(d.bytes(HANDLE));
            let name_bytes = d.opaque();
            let name = decode_name(name_bytes);
            let Some(dir) = export.path_for(&dir_h) else {
                return Some(status(STALE));
            };
            let Some((is_dir, _)) = export.attributes(dir) else {
                return Some(status(STALE));
            };
            if !is_dir {
                return Some(status(NOT_DIR));
            }
            let child = match name.as_str() {
                "." => dir.to_string(),
                ".." => parent(dir),
                _ => join(dir, &name),
            };
            let Some((child_dir, size)) = export.attributes(&child) else {
                return Some(status(NO_ENT));
            };
            let child_h = handle(&child);
            let mut e = Encoder::default();
            e.uint32(&[OK]);
            e.b.extend(child_h);
            e.b.extend(fattr(
                if child_dir { TYPE_DIR } else { TYPE_REG },
                size,
                export.file_id(&child),
            ));
            Some(e.b)
        }
        PROC_READ => {
            let mut d = Decoder::new(args);
            let mut h = [0u8; HANDLE];
            h.copy_from_slice(d.bytes(HANDLE));
            let offset = d.uint32() as u64;
            let count = d.uint32() as usize;
            let Some(path) = export.path_for(&h) else {
                return Some(status(STALE));
            };
            let Some((is_dir, size)) = export.attributes(path) else {
                return Some(status(NO_ENT));
            };
            if is_dir {
                return Some(status(IS_DIR));
            }
            let want = count.min(MAX_READ);
            // A source that fails mid-read is an I/O error for that one read,
            // never a dead server: the next request is answered as ever.
            let data = match export.read(path, offset, want) {
                Ok(data) => data,
                Err(_) => return Some(status(IO)),
            };
            let mut e = Encoder::default();
            e.uint32(&[OK]);
            e.b.extend(fattr(TYPE_REG, size, export.file_id(path)));
            e.opaque(&data);
            Some(e.b)
        }
        PROC_STATFS => {
            let h = fixed_handle(args)?;
            if export.path_for(&h).is_none() {
                return Some(status(STALE));
            }
            let mut e = Encoder::default();
            e.uint32(&[OK, MAX_READ as u32, BLOCK_SIZE, 0, 0, 0]);
            Some(e.b)
        }
        // Write procedures: a read-only export.
        2 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 => Some(status(ROFS)),
        _ => None, // PROC_UNAVAIL
    }
}

fn mount_dispatch(proc_: u32, args: &[u8], mount_paths: &[String]) -> Option<Vec<u8>> {
    match proc_ {
        0 => Some(Vec::new()),
        PROC_MNT => {
            let mut d = Decoder::new(args);
            let raw = d.opaque();
            let name = decode_name(raw);
            if !mount_paths.iter().any(|m| m == &name) {
                return Some(status(NO_ENT));
            }
            let mut e = Encoder::default();
            e.uint32(&[OK]);
            e.b.extend(handle(""));
            Some(e.b)
        }
        3 | 4 => Some(Vec::new()), // UMNT, UMNTALL
        _ => None,
    }
}

fn portmap_dispatch(
    proc_: u32,
    args: &[u8],
    portmap_port: u16,
    mount_port: u16,
    nfs_port: u16,
) -> Option<Vec<u8>> {
    match proc_ {
        0 => Some(Vec::new()),
        PROC_GETPORT => {
            let mut d = Decoder::new(args);
            let prog = d.uint32();
            let vers = d.uint32();
            let proto = d.uint32();
            let port = if proto == PROTO_UDP {
                match (prog, vers) {
                    (PORTMAP, 2) => portmap_port as u32,
                    (MOUNT, MOUNT_V1) => mount_port as u32,
                    (NFS, NFS_V2) => nfs_port as u32,
                    _ => 0,
                }
            } else {
                0
            };
            let mut e = Encoder::default();
            e.uint32(&[port]);
            Some(e.b)
        }
        _ => None,
    }
}

/// Decode one RPC call header, returning `(xid, prog, vers, proc, args)`.
fn decode_call(b: &[u8]) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
    let mut d = Decoder::new(b);
    let xid = d.uint32();
    let msg_type = d.uint32();
    if msg_type != 0 {
        return None; // CALL
    }
    let _rpcvers = d.uint32();
    let prog = d.uint32();
    let vers = d.uint32();
    let proc_ = d.uint32();
    let _cred_flavor = d.uint32();
    d.opaque(); // credentials
    let _verf_flavor = d.uint32();
    d.opaque(); // verifier
    if !d.ok {
        return None;
    }
    Some((xid, prog, vers, proc_, d.remaining().to_vec()))
}

/// An accepted, successful RPC reply: the header then the results.
fn reply(xid: u32, results: &[u8]) -> Vec<u8> {
    let mut e = Encoder::default();
    e.uint32(&[xid, 1, 0, 0, 0, 0]);
    e.b.extend(results);
    e.b
}

fn fixed_handle(args: &[u8]) -> Option<[u8; HANDLE]> {
    if args.len() < HANDLE {
        return None;
    }
    let mut h = [0u8; HANDLE];
    h.copy_from_slice(&args[..HANDLE]);
    Some(h)
}

/// A name on the wire: even length with a zero byte is UTF-16LE, else UTF-8.
fn decode_name(bytes: &[u8]) -> String {
    let wide = bytes.len().is_multiple_of(2) && bytes.contains(&0);
    let name = if wide {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    name.trim_end_matches('\0').to_string()
}

fn parent(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => String::new(),
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

// MARK: - the sockets

/// The three UDP services bound and answering: portmap on `portmap_port`
/// (111 for a stick, 50111 for rekordbox; 0 for a test's ephemeral), mount
/// and NFS on ephemeral ports the portmap advertises.
pub struct Server {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    portmap_port: u16,
}

impl Server {
    /// Bind and start the three services for an export.
    pub fn spawn(
        export: Arc<Export>,
        portmap_port: u16,
        mount_paths: Vec<String>,
    ) -> io::Result<Server> {
        let portmap = UdpSocket::bind(("0.0.0.0", portmap_port))?;
        let mount = UdpSocket::bind(("0.0.0.0", 0))?;
        let nfs = UdpSocket::bind(("0.0.0.0", 0))?;
        let pp = portmap.local_addr()?.port();
        let mp = mount.local_addr()?.port();
        let np = nfs.local_addr()?.port();

        let stop = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();

        let portmap = run(portmap, stop.clone(), move |proc_, args| {
            portmap_dispatch(proc_, args, pp, mp, np)
        })?;
        let mount = run(mount, stop.clone(), move |proc_, args| {
            mount_dispatch(proc_, args, &mount_paths)
        })?;
        let nfs = run(nfs, stop.clone(), move |proc_, args| {
            nfs_dispatch(proc_, args, &export)
        })?;
        threads.push(portmap);
        threads.push(mount);
        threads.push(nfs);

        Ok(Server {
            stop,
            threads,
            portmap_port: pp,
        })
    }

    /// The port the portmap bound (the one a client asks first).
    pub fn portmap_port(&self) -> u16 {
        self.portmap_port
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    socket: UdpSocket,
    stop: Arc<AtomicBool>,
    handler: impl Fn(u32, &[u8]) -> Option<Vec<u8>> + Send + 'static,
) -> io::Result<JoinHandle<()>> {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
    std::thread::Builder::new()
        .name("prodjlink-nfsd".into())
        .spawn(move || {
            let mut buf = [0u8; 65535];
            while !stop.load(Ordering::Relaxed) {
                match socket.recv_from(&mut buf) {
                    Ok((n, from)) => {
                        let Some((xid, _prog, _vers, proc_, args)) = decode_call(&buf[..n]) else {
                            continue;
                        };
                        if let Some(results) = handler(proc_, &args) {
                            let _ = socket.send_to(&reply(xid, &results), from);
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) => {}
                    Err(_) => break,
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cdb;
    use crate::library::{Library, MemorySource};

    fn library() -> Arc<Library> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fixture.cdb");
        let catalog = cdb::Catalog::open(std::path::Path::new(path)).unwrap();
        let mut audio = BTreeMap::new();
        audio.insert(
            "/Contents/Various Artists/12 - The Rapture - Sister Saviour (Blackstrobe Remix).mp3"
                .to_string(),
            b"ID3 fake audio bytes".to_vec(),
        );
        Arc::new(
            Library::from_catalog("fixture", &catalog, Arc::new(MemorySource::new(audio))).unwrap(),
        )
    }

    #[test]
    fn the_export_indexes_directories_and_files() {
        let export = Export::new(library());
        assert!(export.attributes("").unwrap().0);
        assert!(export.attributes("Contents").unwrap().0);
        assert!(export.attributes("Contents/Various Artists").unwrap().0);
        let (dir, size) = export.attributes("Contents/Various Artists/12 - The Rapture - Sister Saviour (Blackstrobe Remix).mp3").unwrap();
        assert!(!dir);
        assert_eq!(size, 20);
        assert_eq!(export.read("Contents/Various Artists/12 - The Rapture - Sister Saviour (Blackstrobe Remix).mp3", 4, 4).unwrap(), b"fake");
    }

    #[test]
    fn the_existing_client_reads_audio_back() {
        let export = Arc::new(Export::new(library()));
        let mut server = Server::spawn(
            export,
            0,
            vec!["/C/".to_string(), "/B/".to_string(), "/".to_string()],
        )
        .unwrap();
        let portmap = server.portmap_port();

        let mut client =
            crate::nfs::Client::mount("127.0.0.1".parse().unwrap(), portmap, "/C/").unwrap();
        let bytes = client
            .read_file(
                "/Contents/Various Artists/12 - The Rapture - Sister Saviour (Blackstrobe Remix).mp3",
                1 << 20,
            )
            .unwrap();
        assert_eq!(bytes, b"ID3 fake audio bytes");

        server.stop();
    }
}
