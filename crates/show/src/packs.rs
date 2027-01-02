//! Cut packs over the network: fetched from any URL or the signed-in
//! deadstream account, and served to this screen and to a friend's V1Z.

use crate::sync::{base_url, device, exchange};
use anyhow::{Context, bail, ensure};
use axum::extract::{Path as At, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use pack::{Held, Kind, shelf};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tracker::manager::{AccountPack, Packs, ShelfPack};

const PATIENCE: Duration = Duration::from_secs(30);
const HOPS: usize = 5;
const ACCOUNT: &str = "/api/v1z/packs";

static CHANGED: AtomicBool = AtomicBool::new(false);

pub fn open(dir: &Path) -> Vec<String> {
    shelf().open(&dir.join("packs"))
}

/// Whether the packs changed since this was last asked.
pub fn changed() -> bool {
    CHANGED.swap(false, Ordering::AcqRel)
}

struct Answer {
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }
}

fn join(from: &str, to: &str) -> String {
    if to.contains("://") {
        return to.into();
    }
    let host = from.find("://").map_or(0, |i| i + 3);
    let end = from[host..].find('/').map_or(from.len(), |i| host + i);
    format!("{}{to}", &from[..end])
}

fn ask(method: &str, url: &str) -> anyhow::Result<Answer> {
    let mut url = url.to_owned();
    for _ in 0..HOPS {
        ensure!(url.starts_with("http://") || url.starts_with("https://"), "a pack's URL starts with http:// or https://");
        ensure!(!url.contains(|c: char| c.is_whitespace() || c.is_control()), "a URL has no spaces");
        let mine = url.starts_with(&format!("{}{ACCOUNT}", base_url()));
        let token = device().filter(|_| mine).map(|d| ("Authorization", format!("Bearer {}", d.token)));
        let raw = exchange(method, &url, token.as_slice(), &[], Some(PATIENCE), pack::MAX_PACK + (64 << 10))?;
        let (status, headers, body) = crate::sync::split_response(&raw, method == "HEAD")?;
        let answer = Answer { headers, body };
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            url = join(&url, answer.header("location"));
            continue;
        }
        ensure!(status == 200, "{} answered HTTP {status}", if mine { "deadstream" } else { "the server" });
        if method != "HEAD" && let Ok(length) = answer.header("content-length").parse::<usize>() {
            ensure!(answer.body.len() == length, "the download was cut short");
        }
        return Ok(answer);
    }
    bail!("too many redirects")
}

fn add(url: &str) -> anyhow::Result<Held> {
    let url = url.trim();
    let answer = ask("GET", url)?;
    let held = shelf().add(&answer.body, url, answer.header("etag"))?;
    CHANGED.store(true, Ordering::Release);
    Ok(held)
}

/// Fetch a pack again when its ETag says it changed.
fn refresh(id: &str) -> anyhow::Result<&'static str> {
    let Some(held) = shelf().get(id) else { bail!("no pack {id}") };
    ensure!(!held.url.is_empty(), "{id} has no URL to refresh from");
    if !held.etag.is_empty() && ask("HEAD", &held.url).is_ok_and(|a| a.header("etag") == held.etag) {
        return Ok("up to date");
    }
    let answer = ask("GET", &held.url)?;
    let theirs = pack::check(&answer.body)?.id;
    ensure!(theirs == id, "that URL now holds the pack {theirs}");
    let now = shelf().add(&answer.body, &held.url, answer.header("etag"))?;
    if now.pack.sha256 == held.pack.sha256 {
        return Ok("up to date");
    }
    CHANGED.store(true, Ordering::Release);
    Ok("refreshed")
}

fn id_of(name: &str) -> String {
    let dashed: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let id = dashed.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    id.chars().take(64).collect::<String>().trim_end_matches('-').into()
}

#[derive(serde::Deserialize)]
struct Make {
    name: String,
    pieces: Vec<(Kind, String)>,
}

/// Make a pack of pieces this V1Z has; one of the same name made here is its next version.
fn make(Make { name, pieces }: Make, find: impl Fn(Kind, &str) -> Option<(Vec<u8>, Option<Vec<u8>>)>) -> anyhow::Result<Held> {
    let (name, id) = (name.trim(), id_of(&name));
    ensure!(!id.is_empty(), "name the pack first");
    ensure!(!pieces.is_empty(), "pick a cut, a scene or a palette first");
    let old = shelf().get(&id);
    ensure!(old.as_ref().is_none_or(|h| h.url.is_empty()), "a pack you added is called {id}; pick another name");
    let (mut listed, mut files) = (vec![], vec![]);
    for (kind, piece) in pieces {
        let (folder, ext) = match kind {
            Kind::Cut => ("cuts", "js"),
            Kind::Scene => ("scenes", "wgsl"),
            Kind::Preset => ("presets", "milk"),
            Kind::Palette => ("palettes", "json"),
        };
        let Some((source, still)) = find(kind, &piece) else { bail!("{piece} has no source here to pack") };
        let stem = piece.strip_prefix("native/").unwrap_or(&piece);
        let file = format!("{folder}/{stem}.{ext}");
        files.push((file.clone(), source));
        let thumb = still.map(|still| {
            files.push((format!("{folder}/{stem}.jpg"), still));
            format!("{folder}/{stem}.jpg")
        });
        listed.push(pack::Piece { kind, name: piece, file, thumb });
    }
    let version = old.map_or(1, |h| h.pack.manifest.version + 1);
    let manifest = pack::Manifest { is: pack::TYPE.into(), id, name: name.into(), author: String::new(), version, pieces: listed };
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let held = shelf().add(&pack::build(manifest, &files)?, "", "")?;
    CHANGED.store(true, Ordering::Release);
    Ok(held)
}

/// Where the cuts and palettes made on the PNG page go, to play and to pick from.
const MINE: &str = "my cuts";

#[derive(serde::Deserialize)]
struct Mine {
    kind: Kind,
    name: String,
    source: String,
    /// A jpeg, in base64.
    #[serde(default)]
    still: String,
}

fn keep_mine(new: Mine, find: impl Fn(Kind, &str) -> Option<(Vec<u8>, Option<Vec<u8>>)>) -> anyhow::Result<String> {
    let name = id_of(&new.name);
    ensure!(!name.is_empty(), "name it first");
    ensure!(matches!(new.kind, Kind::Cut | Kind::Palette), "a picture makes a cut or a palette");
    let held = shelf().get(&id_of(MINE));
    let had: Vec<(Kind, String)> = held.iter().flat_map(|h| h.pack.manifest.pieces.iter().map(|p| (p.kind, p.name.clone()))).collect();
    let this = (new.kind, name.clone());
    ensure!(had.contains(&this) || find(new.kind, &name).is_none(), "there is already a {} called {name}", new.kind.as_str());
    let still = if new.still.is_empty() { None } else { Some(base64::engine::general_purpose::STANDARD.decode(&new.still).context("the picture is not base64")?) };
    let pieces = had.iter().filter(|p| **p != this).cloned().chain([this.clone()]).collect();
    make(Make { name: MINE.into(), pieces }, |kind, piece| {
        if (kind, piece) == (this.0, this.1.as_str()) {
            return Some((new.source.clone().into_bytes(), still.clone()));
        }
        let pack = &held.as_ref()?.pack;
        Some((pack.source(kind, piece)?, pack.thumb(kind, piece)))
    })?;
    Ok(format!("{name} is in {MINE}"))
}

/// The palettes the packs hold; the first pack with a name has it.
pub fn palettes() -> Vec<(String, [u32; 4])> {
    let names = shelf().names(Kind::Palette);
    names.into_iter().filter_map(|n| Some((n.clone(), pack::palette(&shelf().source(Kind::Palette, &n)?).ok()?))).collect()
}

/// Put a pack held here in the signed-in account, for its other devices.
fn save(id: &str) -> anyhow::Result<String> {
    let Some(held) = shelf().get(id) else { bail!("no pack {id}") };
    let Some(device) = device() else { bail!("sign in to deadstream first") };
    let headers = [("Authorization", format!("Bearer {}", device.token)), ("Content-Type", "application/zip".into())];
    let raw = exchange("PUT", &format!("{}{ACCOUNT}/{id}", base_url()), &headers, &held.pack.bytes()?, Some(PATIENCE), 64 << 10)?;
    let (status, _, body) = crate::sync::split_response(&raw, false)?;
    ensure!(status == 200, "deadstream answered HTTP {status} {}", String::from_utf8_lossy(&body).trim());
    Ok(format!("{} is in your deadstream", held.pack.manifest.name))
}

fn account() -> anyhow::Result<Vec<AccountPack>> {
    #[derive(serde::Deserialize)]
    struct Listing {
        packs: Vec<AccountPack>,
    }
    if device().is_none() {
        return Ok(vec![]);
    }
    let base = base_url();
    let mut packs = serde_json::from_slice::<Listing>(&ask("GET", &format!("{base}{ACCOUNT}"))?.body)?.packs;
    packs.retain(|p| pack::is_id(&p.id));
    for p in &mut packs {
        p.url = format!("{base}{ACCOUNT}/{}", p.id);
    }
    Ok(packs)
}

fn listing() -> Packs {
    let packs = shelf()
        .held()
        .into_iter()
        .map(|Held { pack, url, .. }| {
            let count = |kind| pack.manifest.pieces.iter().filter(|p| p.kind == kind).count() as u32;
            let m = &pack.manifest;
            let pieces = m.pieces.iter().map(|p| (p.kind.as_str().to_owned(), p.name.clone())).collect();
            ShelfPack { pieces, id: m.id.clone(), name: m.name.clone(), author: m.author.clone(), version: m.version, cuts: count(Kind::Cut), scenes: count(Kind::Scene), presets: count(Kind::Preset), palettes: count(Kind::Palette), url }
        })
        .collect();
    let palettes = palettes().into_iter().map(|(name, colors)| (name, colors.map(|c| format!("#{c:06x}")).to_vec())).collect();
    Packs { packs, palettes, signed_in: device().is_some() }
}

async fn work(job: impl FnOnce() -> anyhow::Result<String> + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(job).await {
        Ok(Ok(said)) => Json(serde_json::json!({ "said": said })).into_response(),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "said": format!("{e:#}") }))).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[derive(serde::Deserialize)]
struct Add {
    url: String,
}

#[derive(serde::Deserialize)]
struct Named {
    name: String,
}

async fn zip(At(file): At<String>, asked: HeaderMap) -> Response {
    let Some(held) = file.strip_suffix(".zip").and_then(|id| shelf().get(id)) else { return StatusCode::NOT_FOUND.into_response() };
    let etag = format!("\"{}\"", held.pack.sha256);
    if asked.get(header::IF_NONE_MATCH).is_some_and(|v| v.as_bytes() == etag.as_bytes()) {
        return (StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response();
    }
    match held.pack.bytes() {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/zip".to_owned()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{file}\"")), (header::ETAG, etag)], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn cut_at(Query(Named { name }): Query<Named>) -> Response {
    let url = shelf().owner(Kind::Cut, &name).map(|p| format!("/packs/{}/{}/{name}.js", p.manifest.id, p.sha256));
    Json(serde_json::json!({ "url": url })).into_response()
}

async fn cut(At((id, sha256, file)): At<(String, String, String)>) -> Response {
    let source = shelf().get(&id).filter(|h| h.pack.sha256 == sha256).and_then(|h| h.pack.source(Kind::Cut, file.strip_suffix(".js")?));
    match source {
        Some(source) => ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], source).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub fn router() -> Router {
    Router::new()
        .route("/packs/{file}", get(zip))
        .route("/packs/{id}/{sha256}/{file}", get(cut))
        .route("/api/packs", get(|| async { Json(listing()) }).post(|Json(Add { url }): Json<Add>| work(move || add(&url).map(|h| format!("added {}", h.pack.manifest.name)))))
        .route("/api/packs/cut", get(cut_at))
        .route(
            "/api/packs/make",
            post(|Json(want): Json<Make>| {
                work(move || {
                    let Some(store) = crate::library::store() else { bail!("V1Z is still starting") };
                    let held = make(want, |kind, name| store.for_pack(kind, name))?;
                    Ok(format!("made {} v{}", held.pack.manifest.name, held.pack.manifest.version))
                })
            }),
        )
        .route(
            "/api/packs/mine",
            post(|Json(new): Json<Mine>| {
                work(move || {
                    let Some(store) = crate::library::store() else { bail!("V1Z is still starting") };
                    keep_mine(new, |kind, name| store.for_pack(kind, name))
                })
            })
            .layer(axum::extract::DefaultBodyLimit::max(4 << 20)),
        )
        .route(
            "/api/packs/account",
            get(|| async {
                match tokio::task::spawn_blocking(account).await {
                    Ok(Ok(packs)) => Json(packs).into_response(),
                    _ => StatusCode::BAD_GATEWAY.into_response(),
                }
            }),
        )
        .route("/api/packs/{id}/refresh", post(|At(id): At<String>| work(move || refresh(&id).map(|said| format!("{id}: {said}")))))
        .route("/api/packs/{id}/save", post(|At(id): At<String>| work(move || save(&id))))
        .route(
            "/api/packs/{id}",
            axum::routing::delete(|At(id): At<String>| {
                work(move || {
                    ensure!(shelf().remove(&id)?, "no pack {id}");
                    CHANGED.store(true, Ordering::Release);
                    Ok(format!("removed {id}"))
                })
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// The shelf is one for the whole process: a test that opens it holds this.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    type Served = (&'static str, String, Vec<u8>);

    fn serve(answers: Vec<Served>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let heard = std::thread::spawn(move || {
            let mut heard = vec![];
            for (status, headers, body) in answers {
                let (mut conn, _) = listener.accept().unwrap();
                let mut asked = vec![];
                let mut byte = [0];
                while !asked.ends_with(b"\r\n\r\n") {
                    conn.read_exact(&mut byte).unwrap();
                    asked.push(byte[0]);
                }
                heard.push(String::from_utf8_lossy(&asked).lines().next().unwrap().to_owned());
                write!(conn, "HTTP/1.1 {status}\r\n{headers}\r\n").unwrap();
                conn.write_all(&body).unwrap();
            }
            heard
        });
        (base, heard)
    }

    fn zip(id: &str, source: &str) -> Vec<u8> {
        pack::build(
            pack::Manifest {
                is: pack::TYPE.into(),
                id: id.into(),
                name: "Net".into(),
                author: String::new(),
                version: 1,
                pieces: vec![pack::Piece { kind: Kind::Cut, name: "net-cut".into(), file: "a.js".into(), thumb: None }],
            },
            &[("a.js", source.as_bytes())],
        )
        .unwrap()
    }

    #[test]
    fn a_pack_is_added_refreshed_by_its_etag_and_kept_when_that_fails() {
        let dir = std::env::temp_dir().join(format!("show-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _one = ONE.lock().unwrap();
        open(&dir);
        let etag = |e: &str, b: &[u8]| format!("ETag: \"{e}\"\r\nContent-Length: {}\r\n", b.len());
        let (one, two, other) = (zip("net", "1"), zip("net", "2"), zip("other", "3"));
        let (base, heard) = serve(vec![
            ("302 Found", "Location: /real.zip\r\n".into(), vec![]),
            ("200 OK", etag("1", &one), one.clone()),
            ("200 OK", etag("1", &one), vec![]),
            ("200 OK", etag("2", &two), vec![]),
            ("200 OK", etag("2", &two), two.clone()),
            ("410 Gone", String::new(), vec![]),
            ("410 Gone", String::new(), vec![]),
            ("200 OK", etag("3", &two), vec![]),
            ("200 OK", etag("3", &two), two[..40].to_vec()),
            ("200 OK", etag("4", &other), vec![]),
            ("200 OK", etag("4", &other), other.clone()),
        ]);
        let url = format!("{base}/net.zip");
        let now = || shelf().source(Kind::Cut, "net-cut").unwrap();
        add(&url).unwrap();
        assert!(changed() && !changed());
        assert_eq!(now(), b"1");
        assert_eq!(refresh("net").unwrap(), "up to date");
        assert!(!changed());
        assert_eq!(refresh("net").unwrap(), "refreshed");
        assert!(changed());
        for why in ["HTTP 410", "cut short", "now holds the pack other"] {
            let said = refresh("net").unwrap_err().to_string();
            assert!(said.contains(why), "{said}");
            assert_eq!(now(), b"2");
        }
        assert_eq!(shelf().get("net").unwrap().url, url);
        assert_eq!(listing().packs.iter().map(|p| (p.id.as_str(), p.cuts)).collect::<Vec<_>>(), [("net", 1)]);
        let heard = heard.join().unwrap();
        assert_eq!(heard[..4], ["GET /net.zip HTTP/1.1", "GET /real.zip HTTP/1.1", "HEAD /net.zip HTTP/1.1", "HEAD /net.zip HTTP/1.1"]);
        assert!(add("file:///etc/passwd").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_add_that_fails_leaves_nothing_and_the_next_try_works() {
        let dir = std::env::temp_dir().join(format!("show-retry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _one = ONE.lock().unwrap();
        open(&dir);
        changed();
        let good = zip("net", "1");
        let length = format!("Content-Length: {}\r\n", good.len());
        let (base, heard) = serve(vec![("502 Bad Gateway", String::new(), vec![]), ("200 OK", length, good)]);
        let url = format!("{base}/net.zip");
        assert!(add(&url).unwrap_err().to_string().contains("HTTP 502"));
        assert!(!changed() && listing().packs.is_empty());
        add(&url).unwrap();
        assert!(changed());
        assert_eq!(listing().packs.len(), 1);
        heard.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_pack_is_made_of_what_is_here_and_made_again() {
        let dir = std::env::temp_dir().join(format!("show-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _one = ONE.lock().unwrap();
        open(&dir);
        let find = |_, name: &str| (name != "gone").then(|| (name.as_bytes().to_vec(), Some(vec![0xff, 0xd8, 0xff])));
        let want = |name: &str, pieces: &[(Kind, &str)]| Make { name: name.into(), pieces: pieces.iter().map(|(k, n)| (*k, (*n).into())).collect() };
        let both = [(Kind::Cut, "made-cut"), (Kind::Scene, "native/made-scene")];
        let held = make(want(" NYE @ The Spot! ", &both), find).unwrap();
        assert_eq!((held.pack.manifest.id.as_str(), held.pack.manifest.version), ("nye-the-spot", 1));
        assert_eq!(shelf().source(Kind::Scene, "native/made-scene").unwrap(), b"native/made-scene");
        assert_eq!(make(want("NYE the spot", &both[..1]), find).unwrap().pack.manifest.version, 2);
        assert_eq!(listing().packs[0].pieces, [("cut".to_owned(), "made-cut".to_owned())]);
        shelf().add(&zip("net", "1"), "http://a/net.zip", "").unwrap();
        for (bad, why) in [(want("!", &both), "name the pack"), (want("x", &[]), "pick a cut,"), (want("net", &both), "another name"), (want("x", &[(Kind::Cut, "gone")]), "no source")] {
            assert!(make(bad, find).unwrap_err().to_string().contains(why));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_picture_joins_my_cuts_and_goes_on_into_another_pack() {
        let dir = std::env::temp_dir().join(format!("show-mine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _one = ONE.lock().unwrap();
        open(&dir);
        let find = |kind, name: &str| (name == "rings").then(|| (b"own".to_vec(), None)).or_else(|| Some((shelf().source(kind, name)?, shelf().thumb(kind, name))));
        let new = |kind, name: &str, source: &str, still: &str| Mine { kind, name: name.into(), source: source.into(), still: still.into() };
        let colors = r##"["#000000","#112233","#445566","#ffffff"]"##;
        assert_eq!(keep_mine(new(Kind::Cut, "My Logo.png", "1", "/9j/"), find).unwrap(), "my-logo-png is in my cuts");
        keep_mine(new(Kind::Palette, "My Logo.png", colors, ""), find).unwrap();
        keep_mine(new(Kind::Cut, "my logo png", "2", "/9j/"), find).unwrap();
        assert_eq!(shelf().source(Kind::Cut, "my-logo-png").unwrap(), b"2");
        assert_eq!(shelf().thumb(Kind::Cut, "my-logo-png").unwrap(), [0xff, 0xd8, 0xff]);
        assert_eq!(palettes(), [("my-logo-png".to_owned(), [0, 0x11_2233, 0x44_5566, 0xff_ffff])]);
        let both = vec![(Kind::Cut, "my-logo-png".to_owned()), (Kind::Palette, "my-logo-png".to_owned())];
        make(Make { name: "friday".into(), pieces: both }, find).unwrap();
        shelf().remove("my-cuts").unwrap();
        assert_eq!((shelf().source(Kind::Cut, "my-logo-png").unwrap(), palettes().len()), (b"2".to_vec(), 1));
        for (bad, why) in [(new(Kind::Cut, "rings", "1", ""), "already a cut"), (new(Kind::Palette, "x", "[]", ""), "palettes/x.json"), (new(Kind::Cut, "x", "1", "!"), "base64")] {
            let said = format!("{:#}", keep_mine(bad, find).unwrap_err());
            assert!(said.contains(why), "{said}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_redirect_is_joined_to_its_host() {
        assert_eq!(join("https://a.b/c/d.zip", "/e"), "https://a.b/e");
        assert_eq!(join("https://a.b/c", "https://x/y"), "https://x/y");
    }
}
