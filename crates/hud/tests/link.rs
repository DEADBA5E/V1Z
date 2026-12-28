use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State as Ext};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use hud::link::{Sse, Target};
use hud::{Hub, State};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

const FIRST: &str = "9f86d081884c7d659a2feaa0c55ad015";
const SECOND: &str = "0123456789abcdef0123456789abcdef";

struct Watcher {
    streams: Mutex<Vec<mpsc::UnboundedReceiver<String>>>,
    art_hits: AtomicUsize,
    png: Vec<u8>,
}

async fn events(Ext(w): Ext<Arc<Watcher>>) -> Response {
    let Some(rx) = w.streams.lock().unwrap().pop() else { return StatusCode::SERVICE_UNAVAILABLE.into_response() };
    let body = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|s| (Ok::<_, std::io::Error>(s), rx)) });
    ([(header::CONTENT_TYPE, "text/event-stream")], Body::from_stream(body)).into_response()
}

async fn art(Ext(w): Ext<Arc<Watcher>>, Path(hash): Path<String>) -> Response {
    w.art_hits.fetch_add(1, Ordering::SeqCst);
    if hash == FIRST || hash == SECOND { ([(header::CONTENT_TYPE, "image/png")], w.png.clone()).into_response() } else { StatusCode::NOT_FOUND.into_response() }
}

fn png() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(8, 4, |x, y| image::Rgba([x as u8 * 30, y as u8 * 60, 128, 255]));
    let mut out = std::io::Cursor::new(vec![]);
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    addr.to_string()
}

async fn until(hub: &Hub, what: &str, f: impl Fn(&State) -> bool) -> State {
    for _ in 0..200 {
        let s = hub.state();
        if f(&s) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("timed out waiting for {what}: {:#?}", hub.state());
}

#[tokio::test]
async fn follows_a_watcher_and_caches_cover_art() {
    let fixture = include_str!("fixtures/events.sse");
    let frames: Vec<String> = fixture.split_inclusive("\n\n").map(str::to_string).collect();
    assert_eq!(Sse::default().push(fixture.as_bytes()).len(), frames.len());

    let (tx, rx) = mpsc::unbounded_channel();
    let watcher = Arc::new(Watcher { streams: Mutex::new(vec![rx]), art_hits: AtomicUsize::new(0), png: png() });
    let addr = serve(Router::new().route("/api/events", get(events)).route("/art/{hash}", get(art)).with_state(watcher.clone())).await;

    let dir = std::env::temp_dir().join(format!("v1z-link-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (hub, _actions) = Hub::new(State { art_follow: true, ..Default::default() });
    hub.art().set_dir(dir.clone());
    let hud_addr = serve(hud::router(hub.clone(), hud::Files::default())).await;
    tokio::spawn(hud::link::run(hub.clone(), Target::Fixed(addr.clone())));

    tx.send(frames[0].clone()).unwrap();
    let s = until(&hub, "first cover", |s| s.now.art == FIRST).await;
    assert_eq!(s.link, format!("duo · {addr}"));
    assert_eq!((s.focus, s.decks.len()), (1, 2));
    assert_eq!((s.now.title.as_str(), s.now.artist.as_str(), s.now.album.as_str()), ("Silhouettes (I, II & III)", "Floating Points", "Selected Works"));
    assert!((s.now.bpm - 126.04).abs() < 1e-3);
    assert!(s.decks[0].master && s.decks[0].on_air && !s.decks[1].playing);
    let img = hub.followed().expect("cover handed to the renderer");
    assert_eq!((img.path.to_str(), img.width, img.height), (Some(&*format!("now/{FIRST}")), 8, 4));
    assert_eq!(std::fs::read(dir.join(FIRST)).unwrap(), watcher.png);

    let served = reqwest::get(format!("http://{hud_addr}/art/now/{FIRST}")).await.unwrap();
    assert_eq!(served.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(served.bytes().await.unwrap(), watcher.png);
    assert_eq!(reqwest::get(format!("http://{hud_addr}/art/now/{SECOND}")).await.unwrap().status(), 404);

    for f in &frames[1..] {
        tx.send(f.clone()).unwrap();
    }
    let s = until(&hub, "focus on deck 2", |s| s.focus == 2 && s.now.art == SECOND && s.decks.len() == 1).await;
    assert_eq!((s.now.player, s.now.title.as_str(), s.now.artist.as_str()), (2, "Baby", "Four Tet"));
    assert!(s.decks[0].on_air && s.decks[0].playing);
    assert_eq!(watcher.art_hits.load(Ordering::SeqCst), 2);

    tx.send(frames[0].clone()).unwrap();
    until(&hub, "back to the first cover", |s| s.focus == 1 && s.now.art == FIRST).await;
    assert_eq!(watcher.art_hits.load(Ordering::SeqCst), 2, "cached covers are not fetched again");

    drop(tx);
    let s = until(&hub, "disconnect", |s| s.link.is_empty()).await;
    assert!(s.decks.is_empty() && s.now.title.is_empty() && s.focus == 0);
    assert!(hub.followed().is_none());
    assert!(hub.logs().iter().any(|l| l.source == "link" && l.text.starts_with("lost L1NK")));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[tokio::test]
async fn runs_its_own_listener_when_none_is_found() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("v1z-listener-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (program, args, stopped) = (dir.join("l1nk"), dir.join("args"), dir.join("stopped"));
    let script = format!("#!/bin/sh\necho '12:00:00.000 l1nk: waiting for a player' >&2\necho \"$@\" > {0}.new\nmv {0}.new {0}\ncat > /dev/null\ntouch {1}\n", args.display(), stopped.display());
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let (hub, _actions) = Hub::new(State::default());
    let listener = hud::Listener::new(program, "rekordbox");
    let link = tokio::spawn(hud::link::run(hub.clone(), Target::Discover { mdns: None, listener: Some(listener) }));
    let wait = async |path: &std::path::Path| {
        for _ in 0..200 {
            if path.exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{} never appeared", path.display());
    };
    wait(&args).await;
    let args = std::fs::read_to_string(&args).unwrap();
    assert!(args.starts_with("watch -link -attached -upstream auto -mode rekordbox -addr :"), "{args}");
    let port: u16 = args.trim().rsplit(':').next().unwrap().parse().unwrap();

    let (tx, rx) = mpsc::unbounded_channel();
    tx.send(include_str!("fixtures/events.sse").split_inclusive("\n\n").next().unwrap().to_string()).unwrap();
    let watcher = Arc::new(Watcher { streams: Mutex::new(vec![rx]), art_hits: AtomicUsize::new(0), png: png() });
    let feed = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.unwrap();
    let router = Router::new().route("/api/events", get(events)).route("/art/{hash}", get(art)).with_state(watcher);
    tokio::spawn(async move { axum::serve(feed, router).await.unwrap() });
    let s = until(&hub, "our own feed", |s| !s.link.is_empty()).await;
    assert_eq!(s.link, format!("duo · 127.0.0.1:{port}"));
    assert!(hub.logs().iter().any(|l| l.source == "l1nk" && l.text == "waiting for a player"));

    link.abort();
    wait(&stopped).await;
    let _ = std::fs::remove_dir_all(dir);
}
