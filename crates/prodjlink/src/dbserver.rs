//! The dbserver wire: the TCP protocol a player answers track questions on
//! (metadata, artwork, beat grid, cues, analysis tags). A port of L1NK's
//! `dbserver` client. Framing is pure and tested; [`Client`] is the socket.

use crate::link::Tcp;
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MAGIC: u32 = 0x8723_49ae;
/// The port a player tells its dbserver port on.
pub const PORT_QUERY_PORT: u16 = 12523;
const PORT_QUERY_NAME: &[u8] = b"RemoteDBServer\0";
const MAX_FIELD: u32 = 16 << 20;
const RENDER_PAGE: u32 = 64;
/// How long a blocking read may hold on once a link is stopping: a lookup in
/// flight abandons within about a second.
const STOP_TIMEOUT: Duration = Duration::from_millis(200);

pub mod kind {
    pub const BLOB: u8 = 0x14;
    pub const NUMBER1: u8 = 0x0f;
    pub const NUMBER2: u8 = 0x10;
    pub const NUMBER4: u8 = 0x11;
    pub const STRING: u8 = 0x26;
}

pub mod msg {
    pub const ANLZ_TAG: u16 = 0x2c04;
    pub const ARTWORK: u16 = 0x2003;
    pub const ARTWORK_REPLY: u16 = 0x4002;
    pub const AVAILABLE: u16 = 0x4000;
    pub const BEAT_GRID: u16 = 0x2204;
    pub const CUES_NXS2: u16 = 0x2b04;
    pub const FOOTER: u16 = 0x4201;
    pub const ITEM: u16 = 0x4101;
    pub const METADATA: u16 = 0x2002;
    pub const RENDER: u16 = 0x3000;
    pub const SETUP: u16 = 0x0000;
    pub const TRACK_INFO: u16 = 0x2102;

    // The requests and replies a serving device answers (the server half, as
    // L1NK's `dbserver` and `library` packages speak them to a CDJ).
    pub const TEARDOWN: u16 = 0x0100;
    pub const ROOT_MENU: u16 = 0x1000;
    pub const GENRE_MENU: u16 = 0x1001;
    pub const ARTIST_MENU: u16 = 0x1002;
    pub const ALBUM_MENU: u16 = 0x1003;
    pub const ALL_TRACKS: u16 = 0x1004;
    pub const PLAYLIST_ROOT: u16 = 0x1005;
    pub const BPM_MENU: u16 = 0x1006;
    pub const RATING_MENU: u16 = 0x1007;
    pub const YEAR_MENU: u16 = 0x1008;
    pub const LABEL_MENU: u16 = 0x100a;
    pub const COLOR_MENU: u16 = 0x100d;
    pub const DURATION_MENU: u16 = 0x1010;
    pub const BITRATE_MENU: u16 = 0x1011;
    pub const HISTORY_MENU: u16 = 0x1012;
    pub const FILENAME_MENU: u16 = 0x1013;
    pub const KEY_MENU: u16 = 0x1014;
    pub const ARTISTS_FOR_GENRE: u16 = 0x1101;
    pub const ALBUMS_FOR_ARTIST: u16 = 0x1102;
    pub const TRACKS_FOR_ALBUM: u16 = 0x1103;
    pub const PLAYLIST: u16 = 0x1105;
    pub const BPM_RANGES: u16 = 0x1106;
    pub const TRACKS_FOR_RATING: u16 = 0x1107;
    pub const YEARS_FOR_DECADE: u16 = 0x1108;
    pub const ARTISTS_FOR_LABEL: u16 = 0x110a;
    pub const TRACKS_FOR_COLOR: u16 = 0x110d;
    pub const TRACKS_FOR_DURATION: u16 = 0x1110;
    pub const TRACKS_FOR_BITRATE: u16 = 0x1111;
    pub const HISTORY_TRACKS: u16 = 0x1112;
    pub const KEY_DISTANCES: u16 = 0x1114;
    pub const ALBUMS_FOR_GENRE: u16 = 0x1201;
    pub const TRACKS_FOR_ARTIST_ALBUM: u16 = 0x1202;
    pub const TRACKS_FOR_BPM: u16 = 0x1206;
    pub const TRACKS_FOR_YEAR: u16 = 0x1208;
    pub const ALBUMS_FOR_LABEL: u16 = 0x120a;
    pub const TRACKS_FOR_KEY: u16 = 0x1214;
    pub const SEARCH: u16 = 0x1300;
    pub const TRACKS_FOR_GENRE: u16 = 0x1301;
    pub const TRACKS_FOR_LABEL: u16 = 0x130a;
    pub const ORIGINAL_ARTIST_MENU: u16 = 0x1302;
    pub const SORT_MENU: u16 = 0x1400;
    pub const ALBUMS_FOR_ORIGINAL_ARTIST: u16 = 0x1402;
    pub const OMNIS_SEARCH: u16 = 0x1500;
    pub const TRACKS_FOR_ORIGINAL_ARTIST: u16 = 0x1502;
    pub const REMIXER_MENU: u16 = 0x1602;
    pub const ALBUMS_FOR_REMIXER: u16 = 0x1702;
    pub const TRACKS_FOR_REMIXER: u16 = 0x1802;
    pub const WAVE_PREVIEW: u16 = 0x2004;
    pub const FOLDER: u16 = 0x2006;
    pub const CUES: u16 = 0x2104;
    pub const DETAIL_UNUSED: u16 = 0x2202;
    pub const VBR: u16 = 0x2504;
    pub const WAVE_DETAIL: u16 = 0x2904;
    pub const ANLZ_TAG2: u16 = 0x2d04;
    pub const DJ_PLAY_COUNT: u16 = 0x3006;

    // Reply kinds.
    pub const MENU_HEADER: u16 = 0x4001;
    pub const UNAVAILABLE: u16 = 0x4003;
    pub const WAVE_PREVIEW_REPLY: u16 = 0x4402;
    pub const VBR_REPLY: u16 = 0x4502;
    pub const BEAT_GRID_REPLY: u16 = 0x4602;
    pub const CUES_REPLY: u16 = 0x4702;
    pub const WAVE_DETAIL_REPLY: u16 = 0x4a02;
    pub const DJ_REPLY: u16 = 0x4d02;
    pub const CUES_EXT_REPLY: u16 = 0x4e02;
    pub const ANLZ_TAG_REPLY: u16 = 0x4f02;
}

/// One field of a message: a number of 1, 2 or 4 bytes, a blob or a string.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Field {
    pub blob: Vec<u8>,
    pub kind: u8,
    pub number: u32,
    pub string: String,
}

impl Field {
    pub fn number(n: u32) -> Field {
        Field {
            kind: kind::NUMBER4,
            number: n,
            ..Field::default()
        }
    }

    pub fn blob(b: Vec<u8>) -> Field {
        Field {
            kind: kind::BLOB,
            blob: b,
            ..Field::default()
        }
    }

    pub fn string(s: String) -> Field {
        Field {
            kind: kind::STRING,
            string: s,
            ..Field::default()
        }
    }

    fn tag(&self) -> u8 {
        match self.kind {
            kind::STRING => 0x02,
            kind::BLOB => 0x03,
            _ => 0x06,
        }
    }

    pub fn append(&self, b: &mut Vec<u8>) {
        b.push(self.kind);
        match self.kind {
            kind::NUMBER1 => b.push(self.number as u8),
            kind::NUMBER2 => b.extend_from_slice(&(self.number as u16).to_be_bytes()),
            kind::BLOB => {
                b.extend_from_slice(&(self.blob.len() as u32).to_be_bytes());
                b.extend_from_slice(&self.blob);
            }
            kind::STRING => {
                let units: Vec<u16> = self.string.encode_utf16().chain([0]).collect();
                b.extend_from_slice(&(units.len() as u32).to_be_bytes());
                for u in units {
                    b.extend_from_slice(&u.to_be_bytes());
                }
            }
            _ => b.extend_from_slice(&self.number.to_be_bytes()),
        }
    }

    pub fn read(r: &mut impl Read) -> io::Result<Field> {
        let mut k = [0u8; 1];
        r.read_exact(&mut k)?;
        let mut f = Field {
            kind: k[0],
            ..Field::default()
        };
        match f.kind {
            kind::NUMBER1 => {
                r.read_exact(&mut k)?;
                f.number = k[0] as u32;
            }
            kind::NUMBER2 => {
                let mut v = [0u8; 2];
                r.read_exact(&mut v)?;
                f.number = u16::from_be_bytes(v) as u32;
            }
            kind::NUMBER4 => {
                let mut v = [0u8; 4];
                r.read_exact(&mut v)?;
                f.number = u32::from_be_bytes(v);
            }
            kind::BLOB | kind::STRING => {
                let mut v = [0u8; 4];
                r.read_exact(&mut v)?;
                let mut n = u32::from_be_bytes(v);
                if f.kind == kind::STRING {
                    if n > MAX_FIELD / 2 {
                        return Err(bad(format!("dbserver: string of {n} characters")));
                    }
                    n *= 2;
                }
                if n > MAX_FIELD {
                    return Err(bad(format!("dbserver: field of {n} bytes")));
                }
                let mut buf = vec![0u8; n as usize];
                r.read_exact(&mut buf)?;
                if f.kind == kind::BLOB {
                    f.blob = buf;
                } else {
                    let mut units: Vec<u16> = buf
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_be_bytes(*c))
                        .collect();
                    while units.last() == Some(&0) {
                        units.pop();
                    }
                    f.string = String::from_utf16_lossy(&units);
                }
            }
            other => return Err(bad(format!("dbserver: unknown field kind {other:#x}"))),
        }
        Ok(f)
    }
}

fn bad(text: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text)
}

/// A request or one of its replies.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub args: Vec<Field>,
    pub txid: u32,
    pub kind: u16,
}

impl Message {
    /// Argument `i` as a number, 0 when there is none.
    pub fn arg(&self, i: usize) -> u32 {
        self.args.get(i).map_or(0, |a| a.number)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        Field::number(MAGIC).append(&mut b);
        Field::number(self.txid).append(&mut b);
        Field {
            kind: kind::NUMBER2,
            number: self.kind as u32,
            ..Field::default()
        }
        .append(&mut b);
        Field {
            kind: kind::NUMBER1,
            number: self.args.len() as u32,
            ..Field::default()
        }
        .append(&mut b);
        Field::blob(self.args.iter().map(Field::tag).collect()).append(&mut b);
        for a in &self.args {
            // An empty blob is not on the wire: the zero before it says so.
            if a.kind == kind::BLOB && a.blob.is_empty() {
                continue;
            }
            a.append(&mut b);
        }
        b
    }

    pub fn read(r: &mut impl Read) -> io::Result<Message> {
        let magic = Field::read(r)?;
        if magic.kind != kind::NUMBER4 || magic.number != MAGIC {
            return Err(bad(format!(
                "dbserver: bad message magic {:#x}",
                magic.number
            )));
        }
        let txid = Field::read(r)?.number;
        let kind_ = Field::read(r)?.number as u16;
        let argc = Field::read(r)?.number as usize;
        let tags = Field::read(r)?.blob;
        if tags.len() < argc {
            return Err(bad(format!(
                "dbserver: {} argument tags for {argc} arguments",
                tags.len()
            )));
        }
        let mut args: Vec<Field> = Vec::with_capacity(argc);
        for (i, &tag) in tags.iter().take(argc).enumerate() {
            let empty = tag == 0x03
                && i > 0
                && args[i - 1].kind == kind::NUMBER4
                && args[i - 1].number == 0;
            if empty {
                args.push(Field::blob(Vec::new()));
                continue;
            }
            args.push(Field::read(r)?);
        }
        Ok(Message {
            args,
            txid,
            kind: kind_,
        })
    }
}

/// Which player, menu, slot and track type a request is about.
pub fn rmst(device: u8, menu: u8, slot: u8, track_type: u8) -> u32 {
    (device as u32) << 24 | (menu as u32) << 16 | (slot as u32) << 8 | track_type as u32
}

/// A four-letter analysis tag or file kind as the tag request names it.
pub fn four_cc(s: &str) -> Field {
    let mut b = [0u8; 4];
    for (to, from) in b.iter_mut().zip(s.bytes()) {
        *to = from;
    }
    Field::number(u32::from_le_bytes(b))
}

/// The port-query request: the length-prefixed service name.
pub fn port_query() -> Vec<u8> {
    let mut b = (PORT_QUERY_NAME.len() as u32).to_be_bytes().to_vec();
    b.extend_from_slice(PORT_QUERY_NAME);
    b
}

/// A session with one player's dbserver.
pub struct Client {
    conn: TcpStream,
    reader: BufReader<TcpStream>,
    txid: u32,
    deadline: Option<Instant>,
    stop: Option<Arc<AtomicBool>>,
}

/// Connect to `host:port`: the host's way when it gave one (it may have to
/// say which network the connection leaves by), else the plain way.
fn connect(
    host: Ipv4Addr,
    port: u16,
    timeout: Duration,
    tcp: Option<&Tcp>,
) -> io::Result<TcpStream> {
    let to = SocketAddrV4::new(host, port);
    let c = match tcp {
        Some(tcp) => tcp(to, timeout)?,
        None => TcpStream::connect_timeout(&SocketAddr::V4(to), timeout)?,
    };
    c.set_read_timeout(Some(timeout))?;
    c.set_write_timeout(Some(timeout))?;
    c.set_nodelay(true)?;
    Ok(c)
}

fn query_port(
    host: Ipv4Addr,
    timeout: Duration,
    tcp: Option<&Tcp>,
    stop: Option<&AtomicBool>,
) -> io::Result<u16> {
    if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        return Err(io::Error::other("dbserver: stopped"));
    }
    let timeout = if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        STOP_TIMEOUT
    } else {
        timeout
    };
    let mut c = connect(host, PORT_QUERY_PORT, timeout, tcp)?;
    c.write_all(&port_query())?;
    let mut port = [0u8; 2];
    c.read_exact(&mut port)?;
    Ok(u16::from_be_bytes(port))
}

impl Client {
    fn stopped(&self) -> bool {
        self.stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed))
    }

    /// The timeout to use now: the one asked for, cut short once stopping.
    fn deadline_or(&self, base: Duration) -> Duration {
        if self.stopped() {
            base.min(STOP_TIMEOUT)
        } else {
            base
        }
    }

    /// Ask `host` for its dbserver port, connect and introduce ourselves as
    /// `device`.
    pub fn dial(host: Ipv4Addr, device: u8, timeout: Duration) -> io::Result<Client> {
        Client::dial_with(host, device, timeout, None)
    }

    /// [`Client::dial`], its connections made by `tcp` when there is one.
    pub fn dial_with(
        host: Ipv4Addr,
        device: u8,
        timeout: Duration,
        tcp: Option<&Tcp>,
    ) -> io::Result<Client> {
        Client::dial_with_stop(host, device, timeout, tcp, None)
    }

    /// [`Client::dial_with`], cut short once `stop` is set: a lookup in
    /// flight is abandoned within about a second of the link stopping.
    pub(crate) fn dial_with_stop(
        host: Ipv4Addr,
        device: u8,
        timeout: Duration,
        tcp: Option<&Tcp>,
        stop: Option<Arc<AtomicBool>>,
    ) -> io::Result<Client> {
        let stop_ref = stop.as_deref();
        let mut port = Err(io::Error::other("dbserver: port query"));
        for _ in 0..5 {
            if stop_ref.is_some_and(|s| s.load(Ordering::Relaxed)) {
                return Err(io::Error::other("dbserver: stopped"));
            }
            port = query_port(host, timeout, tcp, stop_ref);
            if matches!(port, Ok(p) if p != 0xffff) {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let port = port?;
        if port == 0xffff {
            return Err(io::Error::other("dbserver: server not ready"));
        }
        Client::dial_port_with_stop(host, port, device, timeout, tcp, stop)
    }

    /// Connect to a dbserver whose port is already known, and introduce
    /// ourselves as `device`. A host that learned the port another way (a
    /// test, a cached answer) skips the port query.
    pub fn dial_port(
        host: Ipv4Addr,
        port: u16,
        device: u8,
        timeout: Duration,
    ) -> io::Result<Client> {
        Client::dial_port_with(host, port, device, timeout, None)
    }

    /// [`Client::dial_port`], its connections made by `tcp` when there is one.
    pub fn dial_port_with(
        host: Ipv4Addr,
        port: u16,
        device: u8,
        timeout: Duration,
        tcp: Option<&Tcp>,
    ) -> io::Result<Client> {
        Client::dial_port_with_stop(host, port, device, timeout, tcp, None)
    }

    /// [`Client::dial_port_with`], cut short once `stop` is set.
    fn dial_port_with_stop(
        host: Ipv4Addr,
        port: u16,
        device: u8,
        timeout: Duration,
        tcp: Option<&Tcp>,
        stop: Option<Arc<AtomicBool>>,
    ) -> io::Result<Client> {
        let timeout = if stop.as_deref().is_some_and(|s| s.load(Ordering::Relaxed)) {
            STOP_TIMEOUT
        } else {
            timeout
        };
        let mut conn = connect(host, port, timeout, tcp)?;
        let mut hello = Vec::new();
        Field::number(1).append(&mut hello);
        conn.write_all(&hello)?;
        let mut c = Client {
            reader: BufReader::new(conn.try_clone()?),
            conn,
            txid: 1,
            deadline: None,
            stop,
        };
        Field::read(&mut c.reader)?;
        c.exchange(
            Message {
                args: vec![Field::number(device as u32), Field::number(0x14)],
                txid: 0xffff_fffe,
                kind: msg::SETUP,
            },
            Some(1),
        )?;
        Ok(c)
    }

    /// Every later exchange fails once `deadline` passes.
    pub fn set_deadline(&mut self, deadline: Option<Instant>) {
        self.deadline = deadline;
    }

    fn exchange(&mut self, m: Message, replies: Option<usize>) -> io::Result<Vec<Message>> {
        if self.stopped() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "dbserver: stopped",
            ));
        }
        let mut left = Duration::from_secs(30);
        if let Some(d) = self.deadline {
            left = d.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "dbserver: too slow",
                ));
            }
        }
        let left = self.deadline_or(left);
        self.conn.set_read_timeout(Some(left))?;
        self.conn.write_all(&m.encode())?;
        let mut out = Vec::new();
        while replies.is_none_or(|n| out.len() < n) {
            if self.stopped() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "dbserver: stopped",
                ));
            }
            let r = Message::read(&mut self.reader)?;
            if r.txid != m.txid {
                continue;
            }
            let footer = r.kind == msg::FOOTER;
            out.push(r);
            if replies.is_none() && footer {
                break;
            }
        }
        Ok(out)
    }

    fn next(&mut self) -> u32 {
        self.txid += 1;
        self.txid
    }

    /// One request, one reply.
    pub fn request(&mut self, kind: u16, args: Vec<Field>) -> io::Result<Vec<Message>> {
        let txid = self.next();
        self.exchange(Message { args, txid, kind }, Some(1))
    }

    /// Open a menu and read all of its rows.
    pub fn menu(&mut self, kind: u16, args: &[u32]) -> io::Result<Vec<Message>> {
        let txid = self.next();
        let fields = args.iter().map(|&a| Field::number(a)).collect();
        let avail = self.exchange(
            Message {
                args: fields,
                txid,
                kind,
            },
            Some(1),
        )?;
        if avail[0].kind != msg::AVAILABLE {
            return Ok(avail);
        }
        let (rmst, total) = (args.first().copied().unwrap_or(0), avail[0].arg(1));
        let mut items = Vec::new();
        let mut offset = 0;
        while offset < total {
            let limit = RENDER_PAGE.min(total - offset);
            let txid = self.next();
            let page = self.exchange(
                Message {
                    args: [rmst, offset, limit, 0, total, 0x0c, 1, 0]
                        .iter()
                        .map(|&a| Field::number(a))
                        .collect(),
                    txid,
                    kind: msg::RENDER,
                },
                None,
            )?;
            items.extend(page.into_iter().filter(|m| m.kind == msg::ITEM));
            offset += RENDER_PAGE;
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_frames_as_the_players_do() {
        let m = Message {
            args: vec![Field::number(0x0308_0201), Field::number(665)],
            txid: 2,
            kind: msg::BEAT_GRID,
        };
        let wire = m.encode();
        assert_eq!(
            wire,
            [
                0x11, 0x87, 0x23, 0x49, 0xae, // magic
                0x11, 0, 0, 0, 2, // txid
                0x10, 0x22, 0x04, // type
                0x0f, 2, // argc
                0x14, 0, 0, 0, 2, 0x06, 0x06, // tags
                0x11, 0x03, 0x08, 0x02, 0x01, 0x11, 0, 0, 0x02, 0x99,
            ]
        );
        assert_eq!(Message::read(&mut &wire[..]).unwrap(), m);
    }

    #[test]
    fn strings_and_blobs_round_trip() {
        let m = Message {
            args: vec![
                Field::number(7),
                Field {
                    kind: kind::STRING,
                    string: "Röyksopp".into(),
                    ..Field::default()
                },
                Field::blob(vec![1, 2, 3]),
            ],
            txid: 9,
            kind: msg::ITEM,
        };
        assert_eq!(Message::read(&mut &m.encode()[..]).unwrap(), m);
    }

    #[test]
    fn an_empty_blob_after_a_zero_is_not_on_the_wire() {
        let m = Message {
            args: vec![Field::number(0), Field::blob(Vec::new())],
            txid: 3,
            kind: msg::ARTWORK_REPLY,
        };
        let wire = m.encode();
        assert_eq!(wire.len(), 5 + 5 + 3 + 2 + 7 + 5);
        assert_eq!(Message::read(&mut &wire[..]).unwrap(), m);
    }

    #[test]
    fn bad_magic_and_short_reads_fail() {
        assert!(Message::read(&mut &[0x11, 0, 0, 0, 1][..]).is_err());
        let wire = Message::default().encode();
        assert!(Message::read(&mut &wire[..wire.len() - 1]).is_err());
    }

    #[test]
    fn rmst_and_tags() {
        assert_eq!(rmst(3, 8, 2, 1), 0x0308_0201);
        assert_eq!(four_cc("PWV4").number, u32::from_le_bytes(*b"PWV4"));
        assert_eq!(four_cc("EXT").number, u32::from_le_bytes(*b"EXT\0"));
        assert_eq!(port_query().len(), 4 + 15);
    }
}
