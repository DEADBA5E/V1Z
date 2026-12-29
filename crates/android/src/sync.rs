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

// ------------------------------------------------------------------ sign-in

/// The deadstream base URL: the debug property, else production.
pub fn base_url() -> String {
    crate::property("debug.deadsh0w.stream").unwrap_or_else(|| DEFAULT_BASE.to_owned())
}

/// The last account line the sync reported, for the INPUT page.
static ACCOUNT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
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

/// The INPUT page's status line: whose account it is, and "offline" while the
/// sync cannot reach the server.
pub fn status_line() -> String {
    let account = ACCOUNT.lock().map(|s| s.clone()).unwrap_or_default();
    let account = if account.is_empty() {
        account_line()
    } else {
        account
    };
    if !ONLINE.load(Ordering::Relaxed) && account.starts_with("SIGNED IN") {
        format!("{account} · OFFLINE")
    } else {
        account
    }
}

fn files_dir() -> Option<PathBuf> {
    crate::library::state_dir()
}

/// The signed-in device, read from the token file (never logged or served).
pub fn device() -> Option<droid::stream::Device> {
    let dir = files_dir()?;
    let text = std::fs::read_to_string(dir.join(STREAM_FILE)).ok()?;
    droid::stream::Device::parse(&text)
}

/// One line for the INPUT page: the account the sync reaches, or that it is
/// signed out.
pub fn account_line() -> String {
    droid::stream::account_line(device().as_ref())
}

/// What the background thread is asked to do.
#[derive(Debug)]
pub enum Cmd {
    /// Claim a device with a code DEADSTREAM shows (typed in the web tracker).
    Claim(String),
    /// Forget the token and delete the device on the server.
    SignOut,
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
#[cfg(target_os = "android")]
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
fn request(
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
        #[cfg(target_os = "android")]
        {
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
        }
        #[cfg(not(target_os = "android"))]
        {
            return Err(std::io::Error::other(
                "https needs the android build (no TLS roots on a host check)",
            ));
        }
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
    stream.read_to_end(&mut buf)?;
    let (status, response_body) = parse_response(&buf)?;
    Ok((status, response_body))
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
    Ok((status, buf[header_end + 4..].to_vec()))
}

/// Percent-encode a query value (a name may hold slashes and unicode).
fn pct(s: &str) -> String {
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
    fn claim(&mut self, code: &str) -> Result<droid::stream::Device, Error> {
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
        let d: droid::stream::Device =
            serde_json::from_slice(&bytes).map_err(|e| Error::Io(e.to_string()))?;
        self.token = Some(d.token.clone());
        Ok(d)
    }

    fn sign_out(&mut self) -> Result<(), Error> {
        if let Some(d) = device() {
            let path = format!("/api/devices/{}", pct(&d.name));
            let (status, _) = self.send("DELETE", &path, None, None, None, &[], None)?;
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

    loop {
        // drain every pending command (sign in/out, a local change)
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                Cmd::Claim(code) => match transport.claim(&code) {
                    Ok(d) => {
                        let _ = std::fs::write(dir.join(STREAM_FILE), d.format());
                        if let Ok(mut a) = ACCOUNT.lock() {
                            *a = account_line();
                        }
                    }
                    Err(e) => eprintln!("deadsh0w: sign-in failed: {e:?}"),
                },
                Cmd::SignOut => {
                    if let Err(e) = transport.sign_out() {
                        eprintln!("deadsh0w: sign-out failed: {e:?}");
                    }
                    let _ = std::fs::remove_file(dir.join(STREAM_FILE));
                    if let Ok(mut a) = ACCOUNT.lock() {
                        *a = account_line();
                    }
                }
                Cmd::Tick => {}
            }
        }

        // one pass; offline is not an error, it is the INPUT page's "offline"
        let online = droid::sync::pass(&mut files, &mut transport).is_ok();
        ONLINE.store(online, Ordering::Relaxed);

        if !online {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        }

        // hold the inbox open in short slices, so a local change is seen within
        // a slice, and the server's own tick ends it at once
        loop {
            if cmd_rx.try_recv().is_ok() {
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
