//! The deadstream sync, run on a background thread: the library contract's
//! HTTP client (the transport), the phone's files (the store), and the loop
//! that runs a pass on launch, when the server's inbox ticks, and after a
//! local change. Nothing here runs on the frame loop: the show keeps running
//! exactly as before, and the INPUT page says "offline" while the sync cannot
//! reach the server.
//!
//! The pure decision (two manifests in, actions out) and the pass itself are
//! `droid::sync`; this is the android glue that gives them a real network and
//! real files, plus the sign-in (`droid::stream`). The HTTP client is a small
//! HTTP/1.1 over `std::net` (a blocking call on this thread), so the offline
//! host type-check needs no extra network crates.

use droid::stream::{Device, Group, Offer, Standing};
use droid::sync::{Base, Decisions, Error, Files, Transport};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tracker::manager::Look;

/// The production deadstream server. A debug property overrides it, so a dev
/// build can sync against a local server (`debug.deadsh0w.stream`).
pub const DEFAULT_BASE: &str = "https://stream.deadca7.app";

/// The token file, beside the library state, in the app's files dir.
const STREAM_FILE: &str = "stream.json";
/// The sync base (what the phone last agreed with the server), beside the rest.
const SYNC_FILE: &str = "sync.json";
/// Kept from SIGN OUT until the next sign-in: while it is there, V1Z does not
/// take DEADSTREAM's session by itself.
const LEFT_FILE: &str = "stream.left";

// ------------------------------------------------------------------ sign-in

/// The deadstream base URL: the debug property, else production.
pub fn base_url() -> String {
    crate::property("debug.deadsh0w.stream").unwrap_or_else(|| DEFAULT_BASE.to_owned())
}

/// The signed-in device as the token file has it, read once the files dir is
/// known and again after every sign-in and sign-out.
static DEVICE: std::sync::Mutex<Option<Option<Device>>> = std::sync::Mutex::new(None);
/// What the iPhone's app group held when the app last looked.
static GROUP: std::sync::Mutex<Group> = std::sync::Mutex::new(Group::Unasked);
/// Where a signed-out V1Z stands with DEADSTREAM's session.
static STANDING: std::sync::Mutex<Standing> = std::sync::Mutex::new(Standing::Idle);
/// Whether the last pass reached the server.
static ONLINE: AtomicBool = AtomicBool::new(false);
/// A global tick the routes use, so a local write wakes the sync.
static TICK_TX: OnceLock<std::sync::mpsc::Sender<Cmd>> = OnceLock::new();

/// Wake the sync after a local change (a patch, save or delete).
pub fn tick() {
    if let Some(tx) = TICK_TX.get() {
        let _ = tx.send(Cmd::Tick);
    }
}

/// What the iPhone app read from the app group it shares with DEADSTREAM
/// ([`Group::read`]); it looks at launch and whenever it comes to the front.
pub fn group(container: bool, keychain: i32, server: &str, token: &str) {
    let now = Group::read(container, keychain, server, token);
    {
        let mut group = GROUP.lock().unwrap();
        if *group == now {
            return;
        }
        *group = now;
    }
    // a refusal was of the session that was there before
    let mut standing = STANDING.lock().unwrap();
    if matches!(*standing, Standing::Refused(_) | Standing::Offline) {
        *standing = Standing::Idle;
    }
    drop(standing);
    tick();
}

fn standing() -> Standing {
    STANDING.lock().unwrap().clone()
}

fn stand(now: Standing) {
    *STANDING.lock().unwrap() = now;
}

/// The INPUT page's sync lines ([`droid::stream::status`]).
pub fn status_line() -> String {
    let group = GROUP.lock().unwrap().clone();
    let base = base_url();
    droid::stream::status(
        device().as_ref(),
        ONLINE.load(Ordering::Relaxed),
        &group,
        &droid::stream::offer(&group, &base, DEFAULT_BASE),
        &standing(),
    )
}

/// The DEBUG page's line on the app group; none off an iPhone.
pub fn group_says() -> Option<String> {
    droid::stream::group_says(&GROUP.lock().unwrap(), DEFAULT_BASE)
}

/// Whether the drawer offers SIGN IN WITH DEADSTREAM.
pub fn can_ask_deadstream() -> bool {
    let group = GROUP.lock().unwrap().clone();
    let base = base_url();
    droid::stream::can_ask(
        device().as_ref(),
        &droid::stream::offer(&group, &base, DEFAULT_BASE),
        &standing(),
    )
}

/// With `V1Z_CONSOLE` set, the sync lines go to stderr whenever they change,
/// as the LINK page does ([`crate::link`]).
fn say_to_console() {
    static SAID: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    if std::env::var_os("V1Z_CONSOLE").is_none() {
        return;
    }
    let mut now = status_line();
    if let Some(group) = group_says() {
        now += &format!("\napp group: {group}");
    }
    let mut said = SAID.lock().unwrap();
    if *said != now {
        for line in now.lines() {
            eprintln!("drawer: INPUT {line}");
        }
        *said = now;
    }
}

fn files_dir() -> Option<PathBuf> {
    crate::library::state_dir()
}

/// The signed-in device, from the token file (never logged or served).
pub fn device() -> Option<Device> {
    let mut kept = DEVICE.lock().unwrap();
    if let Some(device) = &*kept {
        return device.clone();
    }
    let dir = files_dir()?;
    let device = read_device(&dir);
    *kept = Some(device.clone());
    device
}

fn read_device(dir: &Path) -> Option<Device> {
    Device::parse(&std::fs::read_to_string(dir.join(STREAM_FILE)).ok()?)
}

/// Keep a sign-in: the token file, and no longer signed out on purpose.
fn keep(dir: &Path, device: &Device) {
    let _ = std::fs::write(dir.join(STREAM_FILE), device.format());
    let _ = std::fs::remove_file(dir.join(LEFT_FILE));
    *DEVICE.lock().unwrap() = Some(Some(device.clone()));
    stand(Standing::Idle);
}

/// Forget V1Z's own sign-in. DEADSTREAM's is its own: nothing of it is
/// touched, and it is not taken again until someone asks.
fn forget(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(STREAM_FILE));
    let _ = std::fs::write(dir.join(LEFT_FILE), "");
    *DEVICE.lock().unwrap() = Some(None);
    stand(Standing::Left);
}

/// What the background thread is asked to do.
#[derive(Debug)]
pub enum Cmd {
    /// Claim a device with a code DEADSTREAM shows (typed in the web tracker).
    Claim(String),
    /// Forget the token and delete the device on the server.
    SignOut,
    /// Sign in with DEADSTREAM's session on this phone (after a sign-out or a
    /// refusal, when V1Z no longer takes it by itself).
    Deadstream,
    /// A local change (the manager patched, saved or deleted): run a pass now.
    Tick,
}

/// What the background thread tells the frame loop.
#[derive(Clone, Debug)]
pub enum Event {
    /// A piece appeared (a download): add it to the lists and the rotation.
    Piece { kind: String, name: String },
}

// ------------------------------------------------------- a small HTTP client

/// A URL split into its scheme, host, port and request path.
fn parse_url(url: &str) -> Result<(String, String, u16, String), Error> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| Error::Io("bad url".into()))?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => (h, p.parse::<u16>().ok().unwrap_or(80)),
        _ => (authority, if scheme == "https" { 443 } else { 80 }),
    };
    Ok((scheme.to_owned(), host.to_owned(), port, path.to_owned()))
}

// ring: built without a C toolchain for the phone; its deprecation is about
// post-quantum key exchange, which this library sync does not need.
#[allow(deprecated)]
fn tls_config() -> Result<std::sync::Arc<rustls::ClientConfig>, Error> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Ok(std::sync::Arc::new(
        // named, not guessed: with two providers built in, the guess panics
        rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::Io(e.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth(),
    ))
}

/// A stream that is both readable and writable, so the plain and TLS streams
/// can share one trait object.
trait ReadWrite: Read + Write {}
impl<T: Read + Write> ReadWrite for T {}

/// One HTTP request over a plain (http) or TLS (https) connection, reading the
/// whole answer until the server closes. `read_timeout` bounds a hold (the
/// inbox wait's long poll).
pub(crate) fn request(
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: &[u8],
    read_timeout: Option<Duration>,
) -> std::io::Result<(u16, Vec<u8>)> {
    let (scheme, host, port, path) = match parse_url(url) {
        Ok(x) => x,
        Err(e) => {
            return Err(std::io::Error::other(format!("{e:?}")));
        }
    };
    let mut stream: Box<dyn ReadWrite + Send> = if scheme == "https" {
        let tcp = TcpStream::connect((host.as_str(), port))?;
        if let Some(t) = read_timeout {
            tcp.set_read_timeout(Some(t))?;
        }
        let name = rustls::pki_types::ServerName::try_from(host.clone())
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let config = tls_config().map_err(|e| std::io::Error::other(format!("{e:?}")))?;
        let conn = rustls::ClientConnection::new(config, name)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        Box::new(rustls::StreamOwned::new(conn, tcp))
    } else {
        let tcp = TcpStream::connect((host.as_str(), port))?;
        if let Some(t) = read_timeout {
            tcp.set_read_timeout(Some(t))?;
        }
        Box::new(tcp)
    };

    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    let mut buf = Vec::new();
    if let Err(e) = stream.read_to_end(&mut buf)
        && !(e.kind() == std::io::ErrorKind::UnexpectedEof && whole(&buf))
    {
        return Err(e);
    }
    let (status, response_body) = parse_response(&buf)?;
    Ok((status, response_body))
}

/// Whether an answer cut off without a TLS goodbye had all arrived: its own
/// length says so, or it is one that has no body.
fn whole(buf: &[u8]) -> bool {
    let Ok((status, body)) = parse_response(buf) else { return false };
    let head = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or_default();
    let head = String::from_utf8_lossy(&buf[..head]).to_ascii_lowercase();
    let field = |name: &str| head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| *k == name).map(|(_, v)| v.trim().to_owned()));
    match field("content-length").and_then(|n| n.parse::<usize>().ok()) {
        Some(length) => body.len() == length,
        None => status == 204 || field("transfer-encoding").is_some_and(|v| v.contains("chunked")),
    }
}

/// Split an HTTP/1.1 response into its status and body.
fn parse_response(buf: &[u8]) -> std::io::Result<(u16, Vec<u8>)> {
    let header_end = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| std::io::Error::other("bad response"))?;
    let head = &buf[..header_end];
    let status_line =
        std::str::from_utf8(head.split(|&b| b == b'\n').next().unwrap_or(b"")).unwrap_or("");
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| std::io::Error::other("bad status"))?;
    let body = &buf[header_end + 4..];
    let chunked = String::from_utf8_lossy(head).lines().any(|l| {
        l.split_once(':').is_some_and(|(k, v)| {
            k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked")
        })
    });
    if chunked {
        return Ok((status, unchunk(body)?));
    }
    Ok((status, body.to_vec()))
}

/// A chunked body joined: the server sends a listing of any size this way.
fn unchunk(mut body: &[u8]) -> std::io::Result<Vec<u8>> {
    let bad = || std::io::Error::other("bad chunk");
    let mut out = Vec::new();
    loop {
        let line_end = body.windows(2).position(|w| w == b"\r\n").ok_or_else(bad)?;
        let size = std::str::from_utf8(&body[..line_end]).map_err(|_| bad())?;
        let size = size.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size, 16).map_err(|_| bad())?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Ok(out);
        }
        let chunk = body.get(..size).ok_or_else(bad)?;
        out.extend_from_slice(chunk);
        body = body.get(size + 2..).ok_or_else(bad)?;
    }
}

/// Percent-encode a query value (a name may hold slashes and unicode).
pub(crate) fn pct(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ------------------------------------------------------------- the transport

/// The library contract over HTTP, holding the base URL and the device token.
struct HttpTransport {
    base: String,
    token: Option<String>,
}

impl HttpTransport {
    fn new() -> Self {
        Self {
            base: base_url(),
            token: device().map(|d| d.token),
        }
    }

    fn url(&self, path: &str, kind: Option<&str>, name: Option<&str>) -> String {
        let mut query = String::new();
        if let Some(kind) = kind {
            query.push_str(&format!("kind={}", pct(kind)));
        }
        if let Some(name) = name {
            if !query.is_empty() {
                query.push('&');
            }
            query.push_str(&format!("name={}", pct(name)));
        }
        if query.is_empty() {
            format!("{}{}", self.base, path)
        } else {
            format!("{}{}?{}", self.base, path, query)
        }
    }

    /// The auth header, once the token is known.
    fn auth(&self) -> Vec<(&str, String)> {
        match &self.token {
            Some(t) => vec![("Authorization", format!("Bearer {t}"))],
            None => vec![],
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        method: &str,
        path: &str,
        kind: Option<&str>,
        name: Option<&str>,
        body: Option<Vec<u8>>,
        extra: &[(&str, String)],
        read_timeout: Option<Duration>,
    ) -> Result<(u16, Vec<u8>), Error> {
        let url = self.url(path, kind, name);
        let mut headers = self.auth();
        headers.extend_from_slice(extra);
        request(
            method,
            &url,
            &headers,
            &body.unwrap_or_default(),
            read_timeout,
        )
        .map_err(|e| Error::Io(e.to_string()))
    }
}

/// The server's library answer, as the contract's GET lists it.
#[derive(serde::Deserialize)]
struct ServerLibrary {
    pieces: Vec<ServerPiece>,
    looks: Vec<Look>,
}

#[derive(serde::Deserialize)]
struct ServerPiece {
    kind: String,
    name: String,
    rev: String,
    state: tracker::manager::PieceState,
    tags: Vec<String>,
    checked: Option<bool>,
    thumb: bool,
    source: bool,
}

impl Transport for HttpTransport {
    fn library(&mut self) -> Result<droid::sync::Manifest, Error> {
        let (status, bytes) = self.send("GET", "/api/v1z/library", None, None, None, &[], None)?;
        if status != 200 {
            return Err(Error::Io(format!("library: HTTP {status}")));
        }
        let lib: ServerLibrary =
            serde_json::from_slice(&bytes).map_err(|e| Error::Io(e.to_string()))?;
        Ok(droid::sync::Manifest {
            pieces: lib
                .pieces
                .into_iter()
                .map(|p| droid::sync::Piece {
                    kind: p.kind,
                    name: p.name,
                    rev: p.rev,
                    source: p.source,
                    thumb: p.thumb,
                    decisions: Decisions {
                        state: p.state,
                        tags: p.tags,
                        checked: p.checked,
                    },
                    dirty: false,
                })
                .collect(),
            looks: lib.looks,
            tombstones: vec![],
        })
    }

    fn get_source(&mut self, kind: &str, name: &str) -> Result<Vec<u8>, Error> {
        let (status, bytes) = self.send(
            "GET",
            "/api/v1z/piece",
            Some(kind),
            Some(name),
            None,
            &[],
            None,
        )?;
        match status {
            200 => Ok(bytes),
            404 => Err(Error::NotFound),
            _ => Err(Error::Io(format!("piece: HTTP {status}"))),
        }
    }

    fn get_thumb(&mut self, kind: &str, name: &str) -> Result<Vec<u8>, Error> {
        let (status, bytes) = self.send(
            "GET",
            "/api/v1z/thumb",
            Some(kind),
            Some(name),
            None,
            &[],
            None,
        )?;
        match status {
            200 => Ok(bytes),
            404 => Err(Error::NotFound),
            _ => Err(Error::Io(format!("thumb: HTTP {status}"))),
        }
    }

    fn put_source(&mut self, kind: &str, name: &str, rev: &str, bytes: &[u8]) -> Result<(), Error> {
        let (status, _) = self.send(
            "PUT",
            "/api/v1z/piece",
            Some(kind),
            Some(name),
            Some(bytes.to_vec()),
            &[("X-Rev", rev.to_owned())],
            None,
        )?;
        match status {
            204 => Ok(()),
            _ => Err(Error::Refused),
        }
    }

    fn put_thumb(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let (status, _) = self.send(
            "PUT",
            "/api/v1z/thumb",
            Some(kind),
            Some(name),
            Some(bytes.to_vec()),
            &[],
            None,
        )?;
        match status {
            204 => Ok(()),
            _ => Err(Error::Refused),
        }
    }

    fn patch(&mut self, kind: &str, name: &str, decisions: &Decisions) -> Result<(), Error> {
        let body = serde_json::to_vec(decisions).map_err(|e| Error::Io(e.to_string()))?;
        let (status, _) = self.send(
            "PATCH",
            "/api/v1z/piece",
            Some(kind),
            Some(name),
            Some(body),
            &[],
            None,
        )?;
        match status {
            204 => Ok(()),
            404 => Err(Error::NotFound),
            _ => Err(Error::Refused),
        }
    }

    fn put_look(&mut self, look: &Look) -> Result<(), Error> {
        let body = serde_json::to_vec(look).map_err(|e| Error::Io(e.to_string()))?;
        let (status, _) = self.send(
            "PUT",
            "/api/v1z/look",
            None,
            Some(&look.name),
            Some(body),
            &[],
            None,
        )?;
        match status {
            204 => Ok(()),
            _ => Err(Error::Refused),
        }
    }

    fn delete_look(&mut self, name: &str) -> Result<(), Error> {
        let (status, _) =
            self.send("DELETE", "/api/v1z/look", None, Some(name), None, &[], None)?;
        match status {
            204 => Ok(()),
            _ => Err(Error::Refused),
        }
    }
}

/// The claim and the inbox wait live outside the library trait, on the
/// transport itself.
impl HttpTransport {
    /// A device of V1Z's own on the account DEADSTREAM is signed in to on this
    /// phone. DEADSTREAM's token asks its server for a one-use code (Add
    /// device) and is dropped; V1Z claims the code and keeps the token that
    /// answers.
    fn claim_with(&mut self, theirs: &str) -> Result<Device, Standing> {
        let url = self.url("/api/devices", None, None);
        let headers = [("Authorization", format!("Bearer {theirs}"))];
        let (status, bytes) =
            request("POST", &url, &headers, &[], None).map_err(|_| Standing::Offline)?;
        let code = droid::stream::code_in(&bytes).filter(|_| status == 200).ok_or_else(|| {
            let said: String = String::from_utf8_lossy(&bytes).trim().chars().take(60).collect();
            Standing::Refused(format!("HTTP {status} {said}").trim().to_owned())
        })?;
        let mut device = self.claim(&code).map_err(|e| match e {
            Error::Io(_) => Standing::Offline,
            _ => Standing::Refused("ITS CODE WAS NOT TAKEN".into()),
        })?;
        device.from = droid::stream::FROM_DEADSTREAM.to_owned();
        Ok(device)
    }

    /// Signed out with DEADSTREAM's session in the app group: take it, unless
    /// it was refused or V1Z was signed out on purpose.
    fn take_session(&mut self, group: &Group, standing: &Standing) -> Option<Result<Device, Standing>> {
        if self.token.is_some() || !matches!(standing, Standing::Idle | Standing::Offline) {
            return None;
        }
        let Offer::Take(theirs) = droid::stream::offer(group, &self.base, DEFAULT_BASE) else {
            return None;
        };
        Some(self.claim_with(theirs))
    }

    fn claim(&mut self, code: &str) -> Result<Device, Error> {
        let body = serde_json::to_vec(&droid::stream::claim_body(code))
            .map_err(|e| Error::Io(e.to_string()))?;
        let (status, bytes) = self.send(
            "POST",
            "/api/devices/claim",
            None,
            None,
            Some(body),
            &[],
            None,
        )?;
        if status != 200 {
            return Err(Error::Refused);
        }
        let d: Device =
            serde_json::from_slice(&bytes).map_err(|e| Error::Io(e.to_string()))?;
        self.token = Some(d.token.clone());
        Ok(d)
    }

    /// Sign out the device this transport's token belongs to. The server's
    /// plain `DELETE /api/devices/{name}` refuses a device removing itself
    /// (409), so the transport posts the dedicated self-sign-out route with
    /// only its own token.
    fn sign_out(&mut self) -> Result<(), Error> {
        if self.token.is_some() {
            let (status, _) = self.send("POST", "/api/devices/signout", None, None, None, &[], None)?;
            if status != 204 {
                return Err(Error::Refused);
            }
        }
        self.token = None;
        Ok(())
    }

    /// The long-poll inbox wait, held at most `timeout`. `Ok(None)` is the
    /// timeout with no change; `Ok(Some(v))` is the new inbox version.
    fn inbox_wait(&mut self, v: u64, timeout: Duration) -> Result<Option<u64>, Error> {
        let path = format!("/api/inbox/wait?v={v}");
        let url = self.url(&path, None, None);
        let headers = self.auth();
        let result = request("GET", &url, &headers, &[], Some(timeout));
        match result {
            Ok((200, bytes)) => {
                let body: serde_json::Value =
                    serde_json::from_slice(&bytes).map_err(|e| Error::Io(e.to_string()))?;
                Ok(body.get("v").and_then(|v| v.as_u64()))
            }
            Ok((status, _)) => Err(Error::Io(format!("inbox: HTTP {status}"))),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                Ok(None)
            }
            Err(e) => Err(Error::Io(e.to_string())),
        }
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use std::net::TcpListener;

    /// A server that answers each request in turn and keeps what it was sent.
    fn serve(answers: Vec<(u16, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let heard = std::thread::spawn(move || {
            let mut heard = Vec::new();
            for (status, body) in answers {
                let (mut conn, _) = listener.accept().unwrap();
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                let end = loop {
                    let n = conn.read(&mut buf).unwrap();
                    req.extend_from_slice(&buf[..n]);
                    if let Some(at) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                        break at + 4;
                    }
                };
                let head = String::from_utf8_lossy(&req[..end]).into_owned();
                let len: usize = head
                    .lines()
                    .find_map(|l| l.strip_prefix("Content-Length: "))
                    .and_then(|n| n.trim().parse().ok())
                    .unwrap_or(0);
                while req.len() < end + len {
                    let n = conn.read(&mut buf).unwrap();
                    req.extend_from_slice(&buf[..n]);
                }
                heard.push(String::from_utf8_lossy(&req).into_owned());
                let sep = if body.starts_with("Transfer-Encoding") { "" } else { "\r\n" };
                let _ = write!(conn, "HTTP/1.1 {status} X\r\nConnection: close\r\n{sep}{body}");
            }
            heard
        });
        (base, heard)
    }

    fn signed_out(base: &str) -> HttpTransport {
        HttpTransport { base: base.to_owned(), token: None }
    }

    fn session(server: &str) -> Group {
        Group::read(true, 0, server, "theirs")
    }

    #[test]
    fn deadstreams_session_becomes_a_device_of_v1zs_own() {
        let (base, heard) = serve(vec![
            (200, r#"{"code":"ABCD-EFGH","expires":"2026-12-31T00:10:00Z"}"#),
            (200, r#"{"token":"ours","user":"u-1a2b","name":"deadsh0w 2"}"#),
        ]);
        let mut t = signed_out(&base);
        let d = t.take_session(&session(&base), &Standing::Idle).unwrap().unwrap();
        assert_eq!(
            d,
            Device {
                token: "ours".into(),
                user: "u-1a2b".into(),
                name: "deadsh0w 2".into(),
                from: "deadstream".into()
            }
        );
        assert_eq!(t.token.as_deref(), Some("ours"));
        assert_eq!(t.auth(), vec![("Authorization", "Bearer ours".to_owned())]);
        let heard = heard.join().unwrap();
        assert!(heard[0].starts_with("POST /api/devices HTTP/1.1\r\n"));
        assert!(heard[0].contains("Authorization: Bearer theirs\r\n"));
        assert!(heard[1].starts_with("POST /api/devices/claim HTTP/1.1\r\n"));
        assert!(!heard[1].contains("Authorization"), "the claim carries the code alone");
        assert!(!heard[1].contains("theirs"));
        assert!(heard[1].ends_with(r#"{"code":"ABCD-EFGH","name":"deadsh0w"}"#));
        assert!(!d.format().contains("theirs"), "the token file holds V1Z's token only");
    }

    #[test]
    fn a_refused_session_says_what_the_server_said() {
        let (base, heard) = serve(vec![(403, "demo is read-only\n")]);
        let mut t = signed_out(&base);
        assert_eq!(
            t.take_session(&session(&base), &Standing::Idle),
            Some(Err(Standing::Refused("HTTP 403 demo is read-only".into())))
        );
        assert_eq!(t.token, None);
        assert_eq!(heard.join().unwrap().len(), 1);
    }

    #[test]
    fn a_code_the_server_no_longer_takes_is_a_refusal() {
        let (base, _heard) = serve(vec![
            (200, r#"{"code":"ABCD-EFGH"}"#),
            (403, "unknown or expired code"),
        ]);
        let mut t = signed_out(&base);
        assert_eq!(
            t.take_session(&session(&base), &Standing::Idle),
            Some(Err(Standing::Refused("ITS CODE WAS NOT TAKEN".into())))
        );
    }

    #[test]
    fn a_server_that_cannot_be_reached_is_tried_again() {
        let gone = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", l.local_addr().unwrap())
        };
        let mut t = signed_out(&gone);
        let first = t.take_session(&session(&gone), &Standing::Idle);
        assert_eq!(first, Some(Err(Standing::Offline)));
        let (base, _heard) = serve(vec![
            (200, r#"{"code":"ABCD-EFGH"}"#),
            (200, r#"{"token":"ours","user":"u-1a2b","name":"deadsh0w"}"#),
        ]);
        let mut t = signed_out(&base);
        assert!(matches!(t.take_session(&session(&base), &Standing::Offline), Some(Ok(_))));
    }

    #[test]
    fn a_chunked_answer_is_joined() {
        let answer = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n\
            a\r\n{\"pieces\":\r\n7;x=y\r\n[],\"loo\r\n7\r\nks\":[]}\r\n0\r\n\r\n";
        assert_eq!(parse_response(answer).unwrap(), (200, br#"{"pieces":[],"looks":[]}"#.to_vec()));
        let plain = b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n";
        assert_eq!(parse_response(plain).unwrap(), (204, Vec::new()));
        let sized = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n7\r";
        assert_eq!(parse_response(sized).unwrap(), (200, b"7\r".to_vec()));
        for cut in [&b"HTTP/1.1 200 OK\r\ntransfer-encoding: Chunked\r\n\r\na\r\nshort"[..], b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n"] {
            assert!(parse_response(cut).is_err());
        }
    }

    #[test]
    fn a_library_of_any_size_is_read() {
        let (base, _heard) = serve(vec![(
            200,
            "Transfer-Encoding: chunked\r\n\r\n45\r\n{\"pieces\":[{\"kind\":\"scene\",\"name\":\"native/a\",\"rev\":\"1\",\"state\":\"new\",\r\n36\r\n\"tags\":[],\"checked\":null,\"thumb\":true,\"source\":true}],\r\nb\r\n\"looks\":[]}\r\n0\r\n\r\n",
        )]);
        let mut t = HttpTransport { base, token: Some("ours".into()) };
        let library = t.library().unwrap();
        assert_eq!(library.pieces.len(), 1);
        assert_eq!(library.pieces[0].name, "native/a");
    }

    #[test]
    fn a_held_inbox_wait_that_times_out_is_no_change() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let held = std::thread::spawn(move || {
            let (conn, _) = listener.accept().unwrap();
            std::thread::sleep(Duration::from_millis(600));
            drop(conn);
        });
        let mut t = HttpTransport { base, token: Some("ours".into()) };
        assert_eq!(t.inbox_wait(7, Duration::from_millis(200)), Ok(None));
        held.join().unwrap();
    }

    #[test]
    fn nothing_is_asked_of_a_server_when_there_is_nothing_to_take() {
        let base = "http://127.0.0.1:1";
        let mut t = signed_out(base);
        for standing in [Standing::Left, Standing::Refused("HTTP 401".into())] {
            assert_eq!(t.take_session(&session(base), &standing), None);
        }
        for group in [
            Group::Unasked,
            Group::read(false, -34018, "", ""),
            Group::read(true, -25300, "", ""),
            session("https://stream.deadca7.app"),
        ] {
            assert_eq!(t.take_session(&group, &Standing::Idle), None);
        }
        let mut signed_in = HttpTransport { base: base.to_owned(), token: Some("ours".into()) };
        assert_eq!(signed_in.take_session(&session(base), &Standing::Idle), None);
    }
}

// ------------------------------------------------------------------ the files

/// The phone's files: sources and thumbs written atomically into the bundle
/// root's scene and cut folders, decisions and looks through the library
/// store, and the sync base in its own small file.
struct LocalFiles {
    root: PathBuf,
    sync_file: PathBuf,
    base: Base,
    events: Option<std::sync::mpsc::Sender<Event>>,
}

impl LocalFiles {
    fn new(root: PathBuf, dir: &Path) -> Self {
        let sync_file = dir.join(SYNC_FILE);
        let base = Base::parse(&std::fs::read_to_string(&sync_file).unwrap_or_default());
        Self {
            root,
            sync_file,
            base,
            events: None,
        }
    }

    fn save_base(&self) {
        let _ = droid::sync::atomic_write(&self.sync_file, self.base.format().as_bytes());
    }
}

impl Files for LocalFiles {
    fn manifest(&self) -> droid::sync::Manifest {
        let pieces: Vec<droid::sync::Piece> = crate::library::store()
            .map(|s| {
                s.sync_pieces()
                    .into_iter()
                    .map(|mut p| {
                        p.dirty = self.base.dirty(&p.kind, &p.name, &p.decisions);
                        p
                    })
                    .collect()
            })
            .unwrap_or_default();
        let looks = crate::library::store()
            .map(|s| s.sync_looks())
            .unwrap_or_default();
        droid::sync::Manifest {
            pieces,
            looks: looks.looks,
            tombstones: looks.deleted,
        }
    }

    fn source(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        crate::library::store().and_then(|s| s.source_bytes(kind, name))
    }

    fn thumb(&self, kind: &str, name: &str) -> Option<Vec<u8>> {
        crate::library::store().and_then(|s| s.thumb_bytes(kind, name))
    }

    fn write_source(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let path = match kind {
            "scene" => scene::file(&self.root, name),
            "cut" => Some(self.root.join("cuts").join(format!("{name}.js"))),
            _ => None,
        }
        .ok_or_else(|| Error::Io("bad kind".into()))?;
        droid::sync::atomic_write(&path, bytes).map_err(|e| Error::Io(e.to_string()))?;
        // a downloaded cut joins the WebView's list of cut names
        if kind == "cut" {
            append_cut(&self.root, name);
        }
        if let Some(s) = crate::library::store() {
            s.sync_add_piece(kind, name);
        }
        if let Some(tx) = &self.events {
            let _ = tx.send(Event::Piece {
                kind: kind.to_owned(),
                name: name.to_owned(),
            });
        }
        Ok(())
    }

    fn write_thumb(&mut self, kind: &str, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let wrote = if kind == "cut" {
            let path = self.root.join("cuts").join(format!("{name}.jpg"));
            droid::sync::atomic_write(&path, bytes).is_ok()
        } else {
            crate::scenes::keep_jpeg(name, bytes)
        };
        if !wrote {
            return Err(Error::Io("thumb write failed".into()));
        }
        Ok(())
    }

    fn keep_conflict(&mut self, kind: &str, name: &str) -> Result<(), Error> {
        let (path, conflict) = match kind {
            "scene" => {
                let p =
                    scene::file(&self.root, name).ok_or_else(|| Error::Io("bad name".into()))?;
                (p.clone(), p.with_extension("wgsl.conflict"))
            }
            "cut" => {
                let p = self.root.join("cuts").join(format!("{name}.js"));
                (
                    p.clone(),
                    self.root.join("cuts").join(format!("{name}.js.conflict")),
                )
            }
            _ => return Ok(()),
        };
        if let Ok(bytes) = std::fs::read(&path) {
            let _ = droid::sync::atomic_write(&conflict, &bytes);
        }
        Ok(())
    }

    fn apply_decisions(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<(), Error> {
        if let Some(s) = crate::library::store() {
            s.apply_decisions(kind, name, d);
        }
        Ok(())
    }

    fn upsert_look(&mut self, look: &Look) -> Result<(), Error> {
        if let Some(s) = crate::library::store() {
            s.sync_upsert_look(look.clone());
        }
        Ok(())
    }

    fn delete_look_local(&mut self, name: &str) -> Result<(), Error> {
        if let Some(s) = crate::library::store() {
            s.delete_look_local(name);
        }
        Ok(())
    }

    fn mark_agreed(&mut self, kind: &str, name: &str, d: &Decisions) -> Result<(), Error> {
        self.base.mark_agreed(kind, name, d);
        self.save_base();
        Ok(())
    }
}

/// Append a cut name to `cuts.txt` once, so a rescan lists it.
fn append_cut(root: &Path, name: &str) {
    let file = root.join("cuts.txt");
    let have = std::fs::read_to_string(&file).unwrap_or_default();
    if have.lines().any(|l| l == name) {
        return;
    }
    let mut text = have;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(name);
    text.push('\n');
    let _ = std::fs::write(file, text);
}

// ------------------------------------------------------------------- the loop

/// The handle the frame loop holds: send commands, drain events.
pub struct Sync {
    cmd: std::sync::mpsc::Sender<Cmd>,
}

impl Sync {
    pub fn claim(&self, code: String) {
        let _ = self.cmd.send(Cmd::Claim(code));
    }

    pub fn sign_out(&self) {
        let _ = self.cmd.send(Cmd::SignOut);
    }

    pub fn deadstream(&self) {
        let _ = self.cmd.send(Cmd::Deadstream);
    }
}

/// Start the sync thread. `dir` is the app's files dir; `root` is the bundle
/// root. Returns the command handle and the event receiver for the frame loop.
pub fn start(dir: PathBuf, root: PathBuf) -> (Sync, std::sync::mpsc::Receiver<Event>) {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<Cmd>();
    let (event_tx, event_rx) = std::sync::mpsc::channel::<Event>();
    let _ = TICK_TX.set(cmd_tx.clone());
    let handle = Sync { cmd: cmd_tx };
    if let Err(e) = std::thread::Builder::new()
        .name("deadsh0w-sync".into())
        .spawn(move || run_loop(dir, root, cmd_rx, event_tx))
    {
        eprintln!("deadsh0w: no sync thread: {e}");
    }
    (handle, event_rx)
}

fn run_loop(
    dir: PathBuf,
    root: PathBuf,
    cmd_rx: std::sync::mpsc::Receiver<Cmd>,
    event_tx: std::sync::mpsc::Sender<Event>,
) {
    let mut transport = HttpTransport::new();
    let mut files = LocalFiles::new(root, &dir);
    files.events = Some(event_tx.clone());
    let mut inbox = 0u64;
    if transport.token.is_none() && dir.join(LEFT_FILE).exists() {
        stand(Standing::Left);
    }

    // a command that ended the inbox wait, kept for the top of the loop
    let mut woke: Option<Cmd> = None;

    loop {
        // drain every pending command (sign in/out, a local change)
        while let Some(cmd) = woke.take().or_else(|| cmd_rx.try_recv().ok()) {
            match cmd {
                Cmd::Claim(code) => match transport.claim(&code) {
                    Ok(d) => keep(&dir, &d),
                    Err(e) => eprintln!("deadsh0w: sign-in failed: {e:?}"),
                },
                Cmd::SignOut => {
                    if let Err(e) = transport.sign_out() {
                        eprintln!("deadsh0w: sign-out failed: {e:?}");
                    }
                    transport.token = None;
                    forget(&dir);
                }
                Cmd::Deadstream => {
                    if transport.token.is_none() {
                        stand(Standing::Idle);
                    }
                }
                Cmd::Tick => {}
            }
        }

        let group = GROUP.lock().unwrap().clone();
        match transport.take_session(&group, &standing()) {
            Some(Ok(d)) => keep(&dir, &d),
            Some(Err(why)) => {
                eprintln!("deadsh0w: DEADSTREAM's session on this phone: {why:?}");
                stand(why);
            }
            None => {}
        }
        say_to_console();

        // one pass; offline is not an error, it is the INPUT page's "offline"
        let online = droid::sync::pass(&mut files, &mut transport).is_ok();
        ONLINE.store(online, Ordering::Relaxed);
        say_to_console();

        if !online {
            // try again in a while, or at once when something is asked
            woke = cmd_rx.recv_timeout(Duration::from_secs(5)).ok();
            continue;
        }

        // hold the inbox open in short slices, so a local change is seen within
        // a slice, and the server's own tick ends it at once
        loop {
            if let Ok(cmd) = cmd_rx.try_recv() {
                woke = Some(cmd);
                break;
            }
            match transport.inbox_wait(inbox, Duration::from_secs(5)) {
                Ok(Some(v)) => {
                    inbox = v;
                    break;
                }
                Ok(None) => {}
                Err(_) => {
                    ONLINE.store(false, Ordering::Relaxed);
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HttpTransport;
    use droid::sync::Error;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    /// A one-request local HTTP server. It answers `status` (no body) and
    /// hands back the request head it received, so a test can assert what the
    /// transport sent.
    fn one_shot(status: u16) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut head = Vec::new();
            let mut chunk = [0u8; 1024];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut chunk).unwrap();
                head.extend_from_slice(&chunk[..n]);
            }
            let _ = tx.send(String::from_utf8_lossy(&head).into_owned());
            let reason = if status == 204 { "No Content" } else { "Conflict" };
            write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            stream.flush().unwrap();
        });
        (format!("http://{addr}"), rx)
    }

    fn transport(base: String, token: Option<&str>) -> HttpTransport {
        HttpTransport {
            base,
            token: token.map(str::to_owned),
        }
    }

    #[test]
    fn only_a_whole_answer_survives_a_missing_goodbye() {
        for (answer, want) in [
            ("HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nbody", true),
            ("HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nbod", false),
            ("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nbody\r\n0\r\n\r\n", true),
            ("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nbody\r\n", false),
            ("HTTP/1.1 204 No Content\r\n\r\n", true),
            ("HTTP/1.1 200 OK\r\n\r\nbody", false),
            ("HTTP/1.1 200 OK\r\nContent-Le", false),
        ] {
            assert_eq!(super::whole(answer.as_bytes()), want, "{answer:?}");
        }
    }

    #[test]
    fn sign_out_posts_its_own_token_and_clears_it() {
        let (base, rx) = one_shot(204);
        let mut t = transport(base, Some("dev-token"));
        t.sign_out().unwrap();
        let head = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(head.starts_with("POST /api/devices/signout HTTP/1.1"), "{head}");
        assert!(head.contains("Authorization: Bearer dev-token"), "{head}");
        assert!(!head.contains("DELETE"), "{head}");
        assert_eq!(t.token, None);
    }

    #[test]
    fn sign_out_refused_keeps_the_token() {
        let (base, rx) = one_shot(409);
        let mut t = transport(base, Some("dev-token"));
        assert!(matches!(t.sign_out(), Err(Error::Refused)));
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
        assert_eq!(t.token, Some("dev-token".to_owned()));
    }

    #[test]
    fn sign_out_with_no_token_is_a_noop() {
        let mut t = transport("http://127.0.0.1:1".to_owned(), None);
        t.sign_out().unwrap();
        assert_eq!(t.token, None);
    }
}
