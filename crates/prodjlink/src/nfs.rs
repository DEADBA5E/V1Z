//! Reading files off a player's media: the NFS version 2 client a player
//! expects, over UDP, read-only. A port of L1NK's `nfs/client.go`. The XDR
//! and RPC framing is pure and tested; [`Client`] is the socket.

use crate::link::Udp;
use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where a player answers the portmapper.
pub const PLAYER_PORTMAP: u16 = 111;
const AUTH_NULL: u32 = 0;
const AUTH_UNIX: u32 = 1;
const CACHED_ENTRIES: usize = 4096;
const CALL: u32 = 0;
const HANDLE: usize = 32;
/// What every server answers in one datagram.
const MAX_DATA: u32 = 8192;
/// What rekordbox and newer players answer in one datagram.
const MAX_READ: u32 = 64512;
const MOUNT: Program = Program {
    number: 100005,
    version: 1,
};
const MOUNT_MNT: u32 = 1;
const NFS: Program = Program {
    number: 100003,
    version: 2,
};
const NFS_GETATTR: u32 = 1;
const NFS_LOOKUP: u32 = 4;
const NFS_READ: u32 = 6;
const PORTMAP: Program = Program {
    number: 100000,
    version: 2,
};
const PORTMAP_GETPORT: u32 = 3;
const PROTOCOL_UDP: u32 = 17;
const REPLY: u32 = 1;
const RETRIES: u32 = 5;
const RETRY_AFTER: Duration = Duration::from_millis(250);
const TYPE_DIR: u32 = 2;
/// How long one read may hold on once a link is stopping: a lookup in flight
/// abandons within about a second.
const STOP_TIMEOUT: Duration = Duration::from_millis(200);

#[derive(Clone, Copy)]
struct Program {
    number: u32,
    version: u32,
}

fn pad(n: usize) -> usize {
    (4 - n % 4) % 4
}

/// XDR, reading. A short message makes every later read zero and `ok` false.
pub struct Decoder<'a> {
    b: &'a [u8],
    pub ok: bool,
}

impl<'a> Decoder<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Decoder { b, ok: true }
    }

    fn next(&mut self, n: usize) -> &'a [u8] {
        if !self.ok || n > self.b.len() {
            self.ok = false;
            return &[];
        }
        let (p, rest) = self.b.split_at(n);
        self.b = rest;
        p
    }

    pub fn uint32(&mut self) -> u32 {
        match self.next(4) {
            [a, b, c, d] => u32::from_be_bytes([*a, *b, *c, *d]),
            _ => 0,
        }
    }

    pub fn opaque(&mut self) -> &'a [u8] {
        let n = self.uint32() as usize;
        let p = self.next(n);
        self.next(pad(n));
        p
    }

    /// Exactly `n` bytes, no length prefix (a fixed-size opaque such as a
    /// file handle).
    pub fn bytes(&mut self, n: usize) -> &'a [u8] {
        self.next(n)
    }

    /// The bytes not yet read.
    pub fn remaining(&self) -> &'a [u8] {
        self.b
    }

    fn handle(&mut self) -> [u8; HANDLE] {
        let mut h = [0u8; HANDLE];
        let p = self.next(HANDLE);
        if p.len() == HANDLE {
            h.copy_from_slice(p);
        }
        h
    }

    /// File attributes: the kind, size and modification time are kept.
    fn attrs(&mut self) -> Attrs {
        let kind = self.uint32();
        for _ in 0..4 {
            self.uint32();
        }
        let size = self.uint32();
        for _ in 0..7 {
            self.uint32();
        }
        let mtime = (self.uint32(), self.uint32());
        self.uint32();
        self.uint32();
        Attrs { kind, mtime, size }
    }
}

/// XDR, writing.
#[derive(Default)]
pub struct Encoder {
    pub b: Vec<u8>,
}

impl Encoder {
    pub fn uint32(&mut self, values: &[u32]) {
        for v in values {
            self.b.extend(v.to_be_bytes());
        }
    }

    pub fn opaque(&mut self, p: &[u8]) {
        self.uint32(&[p.len() as u32]);
        self.b.extend(p);
        self.b.resize(self.b.len() + pad(p.len()), 0);
    }
}

/// An RPC call's header, up to where its arguments begin.
fn call_header(xid: u32, prog: Program, proc_: u32) -> Encoder {
    let mut req = Encoder::default();
    req.uint32(&[xid, CALL, 2, prog.number, prog.version, proc_, AUTH_UNIX]);
    let mut cred = Encoder::default();
    cred.uint32(&[0]);
    cred.opaque(b"l1nk");
    cred.uint32(&[0, 0, 0]);
    req.opaque(&cred.b);
    req.uint32(&[AUTH_NULL, 0]);
    req
}

/// The results of an accepted, successful RPC reply.
fn accepted(b: &[u8]) -> io::Result<Decoder<'_>> {
    let mut res = Decoder::new(b);
    res.uint32();
    let (kind, stat) = (res.uint32(), res.uint32());
    if kind != REPLY || stat != 0 {
        return Err(io::Error::other(format!(
            "nfs: call denied ({})",
            res.uint32()
        )));
    }
    res.uint32();
    res.opaque();
    let stat = res.uint32();
    if stat != 0 {
        return Err(io::Error::other(format!("nfs: call failed ({stat})")));
    }
    if !res.ok {
        return Err(io::Error::other("nfs: short message"));
    }
    Ok(res)
}

/// A file name as the server wants it: players take UTF-16.
fn name(s: &str, wide: bool) -> Vec<u8> {
    if wide {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    } else {
        s.as_bytes().to_vec()
    }
}

fn status(stat: u32) -> io::Error {
    let kind = match stat {
        2 => io::ErrorKind::NotFound,
        13 => io::ErrorKind::PermissionDenied,
        _ => io::ErrorKind::Other,
    };
    io::Error::new(kind, format!("nfs: status {stat}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Attrs {
    kind: u32,
    mtime: (u32, u32),
    size: u32,
}

/// A file or directory found by [`Client::lookup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    attrs: Attrs,
    handle: [u8; HANDLE],
}

impl Entry {
    pub fn size(&self) -> u64 {
        self.attrs.size as u64
    }

    /// Seconds and microseconds, as the server keeps them.
    pub fn modified(&self) -> (u32, u32) {
        self.attrs.mtime
    }
}

/// One mounted export of one player.
pub struct Client {
    conn: UdpSocket,
    entries: BTreeMap<String, Entry>,
    large_reads: bool,
    nfs_port: u16,
    read_size: u32,
    root: Entry,
    server: Ipv4Addr,
    wide: bool,
    xid: u32,
    stop: Option<Arc<AtomicBool>>,
}

impl Client {
    /// Mount `dir` (`/B/` is a player's SD slot, `/C/` its USB) from the
    /// portmapper at `server:portmap`.
    pub fn mount(server: Ipv4Addr, portmap: u16, dir: &str) -> io::Result<Client> {
        Client::mount_with(server, portmap, dir, None)
    }

    /// [`Client::mount`], the host told of the socket before it sends.
    pub fn mount_with(
        server: Ipv4Addr,
        portmap: u16,
        dir: &str,
        udp: Option<&Udp>,
    ) -> io::Result<Client> {
        Client::mount_inner(server, portmap, dir, udp, None)
    }

    /// [`Client::mount_with`], cut short once `stop` is set.
    pub(crate) fn mount_with_stop(
        server: Ipv4Addr,
        portmap: u16,
        dir: &str,
        udp: Option<&Udp>,
        stop: Arc<AtomicBool>,
    ) -> io::Result<Client> {
        Client::mount_inner(server, portmap, dir, udp, Some(stop))
    }

    fn mount_inner(
        server: Ipv4Addr,
        portmap: u16,
        dir: &str,
        udp: Option<&Udp>,
        stop: Option<Arc<AtomicBool>>,
    ) -> io::Result<Client> {
        let conn = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        if let Some(udp) = udp {
            udp(&conn);
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32);
        let mut c = Client {
            conn,
            entries: BTreeMap::new(),
            large_reads: false,
            nfs_port: 0,
            read_size: MAX_READ,
            root: Entry {
                attrs: Attrs::default(),
                handle: [0; HANDLE],
            },
            server,
            wide: true,
            xid: seed,
            stop,
        };
        let mount_port = c.port(portmap, MOUNT)?;
        c.nfs_port = c.port(portmap, NFS)?;
        let mut handle = None;
        for wide in [true, false] {
            c.wide = wide;
            let path = name(dir, wide);
            let reply = c.call(RETRIES, mount_port, MOUNT, MOUNT_MNT, |e| e.opaque(&path))?;
            let mut res = accepted(&reply)?;
            let stat = res.uint32();
            if stat != 0 {
                if !wide {
                    return Err(status(stat));
                }
                continue;
            }
            let h = res.handle();
            if !res.ok {
                return Err(io::Error::other("nfs: mount: short message"));
            }
            handle = Some(h);
            break;
        }
        let handle = handle.ok_or_else(|| io::Error::other("nfs: mount"))?;
        let reply = c.nfs(RETRIES, NFS_GETATTR, |e| e.b.extend(handle))?;
        let mut res = Decoder::new(&reply.0[reply.1..]);
        let attrs = res.attrs();
        if !res.ok {
            return Err(io::Error::other("nfs: getattr: short message"));
        }
        c.root = Entry { attrs, handle };
        Ok(c)
    }

    fn stopped(&self) -> bool {
        self.stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed))
    }

    fn call(
        &mut self,
        tries: u32,
        port: u16,
        prog: Program,
        proc_: u32,
        args: impl FnOnce(&mut Encoder),
    ) -> io::Result<Vec<u8>> {
        self.xid = self.xid.wrapping_add(1);
        let xid = self.xid;
        let mut req = call_header(xid, prog, proc_);
        args(&mut req);
        let to = SocketAddrV4::new(self.server, port);
        let mut buf = vec![0u8; 65535];
        for attempt in 0..tries {
            if self.stopped() {
                return Err(io::Error::other("nfs: stopped"));
            }
            self.conn.send_to(&req.b, to)?;
            let deadline = Instant::now() + RETRY_AFTER * (1 << attempt);
            loop {
                if self.stopped() {
                    return Err(io::Error::other("nfs: stopped"));
                }
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                self.conn
                    .set_read_timeout(Some(left.min(STOP_TIMEOUT)))?;
                match self.conn.recv(&mut buf) {
                    Ok(n) if n >= 4 && buf[..4] == xid.to_be_bytes() => {
                        buf.truncate(n);
                        return Ok(buf);
                    }
                    Ok(_) => {}
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock
                                | io::ErrorKind::TimedOut
                                | io::ErrorKind::Interrupted
                        ) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("nfs: no reply from {to}"),
        ))
    }

    fn port(&mut self, portmap: u16, prog: Program) -> io::Result<u16> {
        let reply = self.call(RETRIES, portmap, PORTMAP, PORTMAP_GETPORT, |e| {
            e.uint32(&[prog.number, prog.version, PROTOCOL_UDP, 0])
        })?;
        let mut res = accepted(&reply)?;
        let port = res.uint32();
        if !res.ok || port == 0 || port > u16::MAX as u32 {
            return Err(io::Error::other(format!(
                "nfs: {} has no program {}",
                self.server, prog.number
            )));
        }
        Ok(port as u16)
    }

    /// An NFS call: the reply and where its results begin, past the status.
    fn nfs(
        &mut self,
        tries: u32,
        proc_: u32,
        args: impl FnOnce(&mut Encoder),
    ) -> io::Result<(Vec<u8>, usize)> {
        let reply = self.call(tries, self.nfs_port, NFS, proc_, args)?;
        let mut res = accepted(&reply)?;
        let stat = res.uint32();
        if !res.ok {
            return Err(io::Error::other("nfs: short message"));
        }
        if stat != 0 {
            return Err(status(stat));
        }
        let at = reply.len() - res.b.len();
        Ok((reply, at))
    }

    /// Find a file by its path from the root of the export. Directories on
    /// the way are remembered; the file itself is always asked for again, so
    /// its size and time are current.
    pub fn lookup(&mut self, path: &str) -> io::Result<Entry> {
        let mut dir = self.root;
        let mut walked = String::new();
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        for (i, part) in parts.iter().enumerate() {
            walked.push('/');
            walked.push_str(part);
            let last = i + 1 == parts.len();
            if !last {
                if let Some(e) = self.entries.get(&walked) {
                    dir = *e;
                    continue;
                }
            }
            if dir.attrs.kind != TYPE_DIR {
                return Err(status(20));
            }
            let wire = name(part, self.wide);
            let reply = self.nfs(RETRIES, NFS_LOOKUP, |e| {
                e.b.extend(dir.handle);
                e.opaque(&wire);
            })?;
            let mut res = Decoder::new(&reply.0[reply.1..]);
            let handle = res.handle();
            let attrs = res.attrs();
            if !res.ok {
                return Err(io::Error::other("nfs: lookup: short message"));
            }
            dir = Entry { attrs, handle };
            if !last {
                if self.entries.len() >= CACHED_ENTRIES {
                    self.entries.clear();
                }
                self.entries.insert(walked.clone(), dir);
            }
        }
        Ok(dir)
    }

    fn read(&mut self, e: &Entry, offset: u32, p: &mut [u8], tries: u32) -> io::Result<usize> {
        let count = p.len() as u32;
        let reply = self.nfs(tries, NFS_READ, |enc| {
            enc.b.extend(e.handle);
            enc.uint32(&[offset, count, 0]);
        })?;
        let mut res = Decoder::new(&reply.0[reply.1..]);
        res.attrs();
        let data = res.opaque();
        if !res.ok {
            return Err(io::Error::other("nfs: read: short message"));
        }
        let n = data.len().min(p.len());
        p[..n].copy_from_slice(&data[..n]);
        Ok(n)
    }

    /// Fill `p` from `offset`. Large reads are tried once; a server that
    /// drops them is read 8192 bytes at a time from then on.
    pub fn read_at(&mut self, e: &Entry, mut offset: u64, mut p: &mut [u8]) -> io::Result<()> {
        while !p.is_empty() {
            let want = p.len().min(self.read_size as usize);
            let large = want > MAX_DATA as usize;
            let tries = if large && !self.large_reads {
                1
            } else {
                RETRIES
            };
            let got = self.read(e, offset as u32, &mut p[..want], tries);
            let n = match got {
                Err(err) if large && err.kind() == io::ErrorKind::TimedOut => {
                    self.read_size = MAX_DATA;
                    continue;
                }
                Err(err) => return Err(err),
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => n,
            };
            if large {
                self.large_reads = true;
            }
            if n < want && offset + (n as u64) < e.size() {
                self.read_size = n as u32;
            }
            p = &mut p[n..];
            offset += n as u64;
        }
        Ok(())
    }

    /// All of a file, when it is no larger than `limit`.
    pub fn read_file(&mut self, path: &str, limit: u64) -> io::Result<Vec<u8>> {
        let e = self.lookup(path)?;
        if e.size() > limit {
            return Err(io::Error::other(format!("nfs: {path} is too large")));
        }
        let mut b = vec![0u8; e.size() as usize];
        self.read_at(&e, 0, &mut b)?;
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdr_pads_opaques_to_four_bytes() {
        let mut e = Encoder::default();
        e.uint32(&[7]);
        e.opaque(b"l1nk!");
        e.opaque(b"");
        assert_eq!(
            e.b,
            [0, 0, 0, 7, 0, 0, 0, 5, b'l', b'1', b'n', b'k', b'!', 0, 0, 0, 0, 0, 0, 0]
        );
        let mut d = Decoder::new(&e.b);
        assert_eq!(d.uint32(), 7);
        assert_eq!(d.opaque(), b"l1nk!");
        assert_eq!(d.opaque(), b"");
        assert!(d.ok);
        assert_eq!(d.uint32(), 0);
        assert!(!d.ok);
        // An opaque longer than the message is short, not a panic.
        let mut d = Decoder::new(&[0, 0, 0, 9, 1, 2]);
        assert_eq!(d.opaque(), b"");
        assert!(!d.ok);
    }

    #[test]
    fn a_call_is_framed_with_unix_credentials() {
        let mut req = call_header(0x0102_0304, NFS, NFS_READ);
        req.uint32(&[9]);
        let mut d = Decoder::new(&req.b);
        let head: Vec<u32> = (0..7).map(|_| d.uint32()).collect();
        assert_eq!(head, [0x0102_0304, 0, 2, 100003, 2, 6, 1]);
        let cred = d.opaque();
        assert_eq!(cred.len(), 4 + 8 + 12);
        assert_eq!(&cred[4..12], [0, 0, 0, 4, b'l', b'1', b'n', b'k']);
        assert_eq!((d.uint32(), d.uint32(), d.uint32()), (0, 0, 9));
        assert!(d.ok && d.b.is_empty());
    }

    fn reply(xid: u32, results: &[u32]) -> Vec<u8> {
        let mut e = Encoder::default();
        e.uint32(&[xid, REPLY, 0, AUTH_NULL, 0, 0]);
        e.uint32(results);
        e.b
    }

    #[test]
    fn replies_are_accepted_or_refused() {
        let ok = reply(5, &[2049]);
        assert_eq!(accepted(&ok).unwrap().uint32(), 2049);
        let mut denied = ok.clone();
        denied[11] = 1;
        assert!(accepted(&denied).is_err());
        let mut failed = ok.clone();
        failed[23] = 2; // program mismatch
        assert!(accepted(&failed).is_err());
        assert!(accepted(&ok[..20]).is_err());
    }

    #[test]
    fn attributes_keep_kind_size_and_time() {
        let mut fields = [0u32; 17];
        fields[0] = 1;
        fields[5] = 382_681;
        fields[13] = 1_798_000_000;
        fields[14] = 250;
        let mut e = Encoder::default();
        e.uint32(&fields);
        e.uint32(&[77]);
        let mut d = Decoder::new(&e.b);
        assert_eq!(
            d.attrs(),
            Attrs {
                kind: 1,
                mtime: (1_798_000_000, 250),
                size: 382_681
            }
        );
        assert_eq!(d.uint32(), 77);
    }

    #[test]
    fn names_go_out_wide_for_players() {
        assert_eq!(name("/C/", true), [b'/', 0, b'C', 0, b'/', 0]);
        assert_eq!(name("ö", true), [0xf6, 0]);
        assert_eq!(name("/C/", false), b"/C/");
        assert_eq!(status(2).kind(), io::ErrorKind::NotFound);
    }
}
