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

#[tokio::test]
async fn autopilot_flies_on_the_cues_of_the_master() {
    let (tx, rx) = mpsc::unbounded_channel();
    let watcher = Arc::new(Watcher { streams: Mutex::new(vec![rx]), art_hits: AtomicUsize::new(0), png: vec![] });
    let addr = serve(Router::new().route("/api/events", get(events)).route("/waveform/abc", get(|| async { [1u8, 127, 10] })).with_state(watcher)).await;
    let (hub, actions) = Hub::new(State { viz_opacity: 1.0, art_opacity: 1.0, art_warp: 0.8, ..Default::default() });
    let hud_addr = serve(hud::router(hub.clone(), hud::Files::default())).await;
    tokio::spawn(hud::link::run(hub.clone(), Target::Fixed(addr)));
    let deck = |beat: u32, bpm: u32| format!("event: deck\ndata: {{\"deck\":{{\"player\":1,\"playing\":true,\"master\":true,\"bpm\":{bpm},\"beat\":{beat},\"position\":{},\"trackId\":7,\"track\":{{\"duration\":200,\"waveform\":\"abc\",\"cues\":[{{\"beat\":33,\"hot\":\"A\",\"time\":16000}},{{\"beat\":65,\"name\":\"Drop\",\"time\":32000}}]}}}},\"focus\":1,\"player\":1,\"type\":\"deck\"}}\n\n", beat * 500);
    let play = async |beats: [u32; 2], bpm: u32| {
        for beat in beats {
            tx.send(deck(beat, bpm)).unwrap();
        }
        until(&hub, "the beats", |s| s.decks.first().is_some_and(|d| d.bpm == bpm as f32)).await;
        tx.send(deck(beats[1], bpm + 1)).unwrap();
        until(&hub, "the last beat", |s| s.decks[0].bpm == bpm as f32 + 1.0).await;
    };
    play([32, 33], 100).await;
    assert!(!hub.fly(), "off");
    let s = until(&hub, "the waveform", |s| !s.waveform.columns.is_empty()).await;
    assert_eq!((s.waveform.columns.as_str(), s.waveform.duration, s.waveform.cues.len(), s.waveform.cues[1].name.as_str()), ("AX8K", 200, 2, "Drop"));
    assert_eq!((s.playhead.beat, s.playhead.position, s.playhead.playing), (33, 16_500, true));
    let on = reqwest::Client::new().post(format!("http://{hud_addr}/api/action")).header(header::CONTENT_TYPE, "application/json").body(r#"{"action":"autopilot","value":true}"#).send().await.unwrap();
    assert_eq!(on.status(), 204);
    assert_eq!(actions.try_recv(), Ok(hud::Action::PresetAuto(true)));
    assert!(!hub.fly(), "cues from before don't count");
    tokio::time::sleep(Duration::from_millis(2100)).await;
    play([64, 65], 110).await;
    let before = hub.state();
    assert!(hub.fly());
    assert_ne!((before.art_opacity, before.art_warp), (hub.state().art_opacity, hub.state().art_warp));
    assert!(hub.logs().iter().any(|l| l.source == "autopilot" && l.text == "cue Drop"));
    assert!(!hub.fly(), "once");
}

#[tokio::test]
async fn the_master_drives_the_sound_while_the_hud_follows_another_deck() {
    let (tx, rx) = mpsc::unbounded_channel();
    let watcher = Arc::new(Watcher { streams: Mutex::new(vec![rx]), art_hits: AtomicUsize::new(0), png: vec![] });
    let wave = async |Path(hash): Path<String>| if hash == "quiet" { [0u8, 127, 0, 0, 127, 0] } else { [127u8, 0, 0, 127, 0, 0] };
    let addr = serve(Router::new().route("/api/events", get(events)).route("/waveform/{hash}", get(wave)).with_state(watcher)).await;
    let (hub, _actions) = Hub::new(State::default());
    let link = tokio::spawn(hud::link::run(hub.clone(), Target::Fixed(addr)));
    let deck = |player: u8, wave: &str, master: bool| format!("event: deck\ndata: {{\"deck\":{{\"player\":{player},\"playing\":true,\"master\":{master},\"bpm\":120,\"beat\":9,\"beatInBar\":1,\"position\":4000,\"track\":{{\"duration\":200,\"waveform\":\"{wave}\"}}}},\"focus\":1,\"player\":{player},\"type\":\"deck\"}}\n\n");
    let levels = || hub.lead().map(|l| (l.player, l.levels(std::time::Instant::now())));
    tx.send(deck(1, "quiet", false)).unwrap();
    until(&hub, "the focused deck", |_| levels() == Some((1, [0.0, 1.0, 0.0]))).await;
    tx.send(deck(2, "loud", true)).unwrap();
    let s = until(&hub, "the master", |_| levels() == Some((2, [1.0, 0.0, 0.0]))).await;
    assert_eq!((s.focus, s.waveform.columns.as_str()), (1, "AH8AAH8A"), "the HUD stays on the focused deck");
    drop(tx);
    until(&hub, "disconnect", |s| s.link.is_empty()).await;
    assert!(hub.lead().is_none());
    link.abort();
}

#[tokio::test]
async fn slow_covers_and_waveforms_do_not_hold_up_the_beats() {
    let (tx, rx) = mpsc::unbounded_channel();
    let watcher = Arc::new(Watcher { streams: Mutex::new(vec![rx]), art_hits: AtomicUsize::new(0), png: vec![] });
    let slow = || async {
        tokio::time::sleep(Duration::from_secs(60)).await;
        [0u8]
    };
    let addr = serve(Router::new().route("/api/events", get(events)).route("/waveform/{hash}", get(slow)).route("/art/{hash}", get(slow)).with_state(watcher)).await;
    let (hub, _actions) = Hub::new(State::default());
    tokio::spawn(hud::link::run(hub.clone(), Target::Fixed(addr)));
    let began = std::time::Instant::now();
    for beat in 1..=3 {
        tx.send(format!("event: deck\ndata: {{\"deck\":{{\"player\":1,\"playing\":true,\"beat\":{beat},\"art\":\"{FIRST}\",\"track\":{{\"title\":\"Slow\",\"waveform\":\"abc\"}}}},\"focus\":1,\"player\":1,\"type\":\"deck\"}}\n\n")).unwrap();
        let s = until(&hub, "the beat", |s| s.playhead.beat == beat).await;
        assert_eq!((s.now.title.as_str(), s.now.art.as_str(), s.waveform.columns.as_str()), ("Slow", "", ""));
    }
    assert!(began.elapsed() < Duration::from_secs(5));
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

#[tokio::test]
async fn covers_of_every_playing_deck_are_served() {
    let (tx, rx) = mpsc::unbounded_channel();
    let watcher = Arc::new(Watcher { streams: Mutex::new(vec![rx]), art_hits: AtomicUsize::new(0), png: png() });
    let addr = serve(Router::new().route("/api/events", get(events)).route("/art/{hash}", get(art)).with_state(watcher)).await;
    let (hub, _actions) = Hub::new(State::default());
    let hud_addr = serve(hud::router(hub.clone(), hud::Files::default())).await;
    tokio::spawn(hud::link::run(hub.clone(), Target::Fixed(addr)));
    for (player, art) in [(1, FIRST), (2, SECOND)] {
        tx.send(format!("event: deck\ndata: {{\"deck\":{{\"player\":{player},\"playing\":true,\"onAir\":true,\"trackId\":{player},\"art\":\"{art}\",\"track\":{{\"title\":\"T{player}\"}}}},\"focus\":1,\"player\":{player},\"type\":\"deck\"}}\n\n")).unwrap();
    }
    until(&hub, "both covers", |s| s.now.art == FIRST && s.decks.len() == 2 && s.decks[0].art == FIRST && s.decks[1].art == SECOND).await;
    for art in [FIRST, SECOND] {
        assert_eq!(reqwest::get(format!("http://{hud_addr}/art/now/{art}")).await.unwrap().status(), 200);
    }
}
