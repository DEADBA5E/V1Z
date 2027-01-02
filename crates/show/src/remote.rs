//! The tracker on another screen. `/tracker` serves the droid's own tracker
//! compiled for a browser (crates/trackweb); these routes feed it the model
//! this app draws from and take back what was touched there.

use axum::extract::ws::{Message, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracker::wire::{Heavy, Live};
use tracker::{Intent, Model, Sheet, Tracker, stamp_of};

const PAGE: &str = include_str!("../../trackweb/index.html");
const MANAGER: &str = include_str!("../../trackweb/manager.html");
include!(concat!(env!("OUT_DIR"), "/trackweb.rs"));
/// The droid's cut page (built by android/hud.sh beside V1Z's HUD).
const WEBGPU: &str = include_str!("webgpu.html");
const LITE: &str = include_str!("lite.html");
const DISPLAY: &str = include_str!("display.html");
/// How often the live half is written out for whoever asks.
const EVERY: Duration = Duration::from_millis(50);
/// The largest cut page frame taken: 1920x1080 RGBA and its size.
const FRAME_LIMIT: usize = 1920 * 1080 * 4 + 4;

/// What came in from a browser, for the render loop to act on.
pub enum Msg {
    Intent(Intent),
    Sheet(Sheet),
}

/// A range of the tape's columns, as the browser asks for the ones it lacks.
#[derive(serde::Deserialize)]
struct Columns {
    #[serde(default)]
    from: usize,
    to: Option<usize>,
}

#[derive(Default)]
struct Shared {
    live: Arc<str>,
    heavy: Arc<str>,
    sheet: Arc<str>,
    /// The track in the lane, for the cue POST to check against.
    track: Arc<str>,
    inbox: Vec<Msg>,
}

#[derive(Clone, Default)]
pub struct Remote {
    shared: Arc<Mutex<Shared>>,
}

/// The render loop's side: what it last wrote, so it writes only what changed.
pub struct Publisher {
    remote: Remote,
    at: Option<Instant>,
    heavy: (String, [usize; 5], u64),
    stamp: Option<u64>,
}

impl Remote {
    pub fn publisher(&self) -> Publisher {
        Publisher {
            remote: self.clone(),
            at: None,
            heavy: Default::default(),
            stamp: None,
        }
    }

    pub fn router(&self) -> Router {
        Router::new()
            .route("/tracker", get(|| async { html(PAGE) }))
            .route("/tracker/", get(|| async { html(PAGE) }))
            // the root is the tracker; V1Z's own page stays only as the cut
            // layer the phone's WebView loads (/display)
            .route(
                "/",
                get(|| async { axum::response::Redirect::temporary("/tracker") }),
            )
            // the stream's own pages, passed on to its server: so a page
            // served here (and over https) plays the stream from one origin
            .route("/live/", axum::routing::any(stream))
            .route("/live/whep", axum::routing::any(stream))
            .route("/live/whep/{*rest}", axum::routing::any(stream))
            // the scene on air for a browser to draw itself with WebGPU, at
            // its own size (4K on a desk's GPU), with the stream under it for
            // whatever is not a drop-in scene
            .route("/webgpu", get(|| async { html(WEBGPU) }))
            .route("/webgpu/", get(|| async { html(WEBGPU) }))
            .route(
                "/api/webgpu",
                get(|| async {
                    let now = scenes::wgsl::on_air(|o| {
                        let u = &o.uniform;
                        serde_json::json!({
                            "scene": o.name, "time": u.time, "beat": u.beat,
                            "levels": u.levels, "zoom": u.zoom, "accents": u.accents.0,
                        })
                    });
                    typed(
                        "application/json",
                        now.unwrap_or(serde_json::json!({ "scene": null }))
                            .to_string(),
                    )
                }),
            )
            .route(
                "/api/webgpu/wgsl",
                get(|| async {
                    match scenes::wgsl::on_air(|o| o.wgsl.to_string()) {
                        Some(wgsl) => typed("text/plain; charset=utf-8", wgsl),
                        None => StatusCode::NOT_FOUND.into_response(),
                    }
                }),
            )
            // the light controller: every control as plain HTML, no wasm and
            // no lanes, for a phone on a slow link (the hotspot) mid-show
            .route("/lite", get(|| async { html(LITE) }))
            .route("/lite/", get(|| async { html(LITE) }))
            // the controller: the tracker's drawers with no lanes
            .route("/play", get(|| async { html(PAGE) }))
            .route("/play/", get(|| async { html(PAGE) }))
            // the library: every scene and cut, to dig through
            .route("/dig", get(|| async { html(MANAGER) }))
            .route("/dig/png", get(|| async { html(include_str!("../../trackweb/png.html")) }))
            .route("/dig/trace.js", get(|| async { ([(axum::http::header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../../trackweb/trace.js")) }))
            .route("/dig/", get(|| async { html(MANAGER) }))
            .route(
                "/manager",
                get(|| async { axum::response::Redirect::permanent("/dig") }),
            )
            .route(
                "/manager/",
                get(|| async { axum::response::Redirect::permanent("/dig") }),
            )
            // the droid's cut page, with transitions
            .route("/display", get(|| async { html(DISPLAY) }))
            .route("/display/", get(|| async { html(DISPLAY) }))
            .route("/display/frames", get(frames))
            .route("/tracker/scene/{*name}", get(scene))
            .route(
                "/tracker/trackweb.js",
                get(|| async { typed("text/javascript", GLUE) }),
            )
            .route(
                "/tracker/trackweb_bg.wasm",
                get(|| async { typed("application/wasm", WASM) }),
            )
            .route(
                "/api/tracker/live",
                get(|State(r): State<Remote>| async move { json(r.read(|s| s.live.clone())) }),
            )
            .route(
                "/api/cut-text",
                get(|| async {
                    typed(
                        "application/json",
                        serde_json::json!({ "text": crate::words::now() }).to_string(),
                    )
                }),
            )
            .route(
                "/api/cut-transition",
                get(|| async {
                    let (kind, length) = crate::transition::for_cut();
                    typed(
                        "application/json",
                        serde_json::json!({
                            "transition": kind.as_str(),
                            "length": length.as_str(),
                        })
                        .to_string(),
                    )
                }),
            )
            .route(
                "/api/tracker/heavy",
                get(|State(r): State<Remote>| async move { json(r.read(|s| s.heavy.clone())) }),
            )
            .route(
                "/api/tracker/columns",
                get(|Query(q): Query<Columns>| async move {
                    typed(
                        "application/json",
                        serde_json::to_string(&crate::mic::range(
                            q.from,
                            q.to.unwrap_or(usize::MAX),
                        ))
                        .unwrap_or_default(),
                    )
                }),
            )
            .route(
                "/api/tracker/cues",
                get(|State(r): State<Remote>| async move { json(r.read(|s| s.sheet.clone())) })
                    .post(
                        |State(r): State<Remote>, Json(sheet): Json<Sheet>| async move {
                            let mut shared = r.shared.lock().unwrap();
                            // import refuses a sheet for another track than the
                            // one in the lane; a POST for one is answered so,
                            // and the edit is not ours to hold.
                            if shared.track.is_empty() || *sheet.track != *shared.track {
                                return StatusCode::CONFLICT.into_response();
                            }
                            let stamp = stamp_of(&sheet.track, &sheet.cues, sheet.delay_ms);
                            shared.inbox.push(Msg::Sheet(sheet));
                            typed(
                                "application/json",
                                serde_json::to_string(&stamp).unwrap_or_default(),
                            )
                        },
                    ),
            )
            .route(
                "/api/tracker/intent",
                axum::routing::post(
                    |State(r): State<Remote>, Json(intent): Json<Intent>| async move {
                        r.shared.lock().unwrap().inbox.push(Msg::Intent(intent));
                        StatusCode::NO_CONTENT
                    },
                ),
            )
            .with_state(self.clone())
    }

    fn read<T>(&self, f: impl FnOnce(&Shared) -> T) -> T {
        f(&self.shared.lock().unwrap())
    }
}

impl Publisher {
    /// Write out what a browser's tracker needs, and hand back what browsers sent.
    pub fn tend(&mut self, model: &Model, tracker: &Tracker, now: Instant) -> Vec<Msg> {
        if self.at.is_none_or(|t| now.duration_since(t) >= EVERY) {
            self.at = Some(now);
            let stamp = tracker.stamp();
            let live = Live::of(model, stamp);
            let text = serde_json::to_string(&live).unwrap_or_default();
            let key = (model.track.clone(), live.shape, model.tape_grid);
            let heavy = (key != self.heavy).then(|| {
                self.heavy = key;
                serde_json::to_string(&Heavy::of(model)).unwrap_or_default()
            });
            let sheet = (self.stamp != Some(stamp)).then(|| {
                self.stamp = Some(stamp);
                serde_json::to_string(&tracker.export()).unwrap_or_default()
            });
            let mut shared = self.remote.shared.lock().unwrap();
            shared.live = text.into();
            shared.track = model.track.clone().into();
            if let Some(heavy) = heavy {
                shared.heavy = heavy.into();
            }
            if let Some(sheet) = sheet {
                shared.sheet = sheet.into();
            }
        }
        std::mem::take(&mut self.remote.shared.lock().unwrap().inbox)
    }
}

#[derive(serde::Deserialize)]
struct FramesKey {
    #[serde(default)]
    key: String,
}

/// The cut page's own frames, where no system draws the page for the show:
/// each a little-endian width and height, then RGBA rows. Only the app's
/// own page knows the key.
async fn frames(Query(FramesKey { key }): Query<FramesKey>, upgrade: WebSocketUpgrade) -> Response {
    if !crate::webcuts::trusts(&key) {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade
        .max_message_size(FRAME_LIMIT)
        .max_frame_size(FRAME_LIMIT)
        .on_upgrade(|mut page| async move {
            while let Some(Ok(message)) = page.recv().await {
                let Message::Binary(frame) = message else {
                    continue;
                };
                let Some((size, pixels)) = frame.split_first_chunk::<4>() else {
                    continue;
                };
                let [w, h] = [[size[0], size[1]], [size[2], size[3]]]
                    .map(|side| usize::from(u16::from_le_bytes(side)));
                crate::webcuts::sent(pixels.to_vec(), w, h);
                let _ = page.send(Message::Text("next".into())).await;
            }
        })
}

/// Pass a request to the stream's server on this phone and hand back what it
/// says. The Host header goes with it: the stream answers a viewer on the
/// address the viewer used.
async fn stream(req: axum::extract::Request) -> Response {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (parts, body) = req.into_parts();
    let Ok(body) = axum::body::to_bytes(body, 1 << 20).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let path = parts.uri.path_and_query().map_or("/", |p| p.as_str());
    let mut head = format!("{} {path} HTTP/1.0\r\n", parts.method);
    for name in [header::HOST, header::CONTENT_TYPE, header::ACCEPT] {
        if let Some(v) = parts.headers.get(&name).and_then(|v| v.to_str().ok()) {
            head += &format!("{name}: {v}\r\n");
        }
    }
    head += &format!("content-length: {}\r\n\r\n", body.len());
    let said = async {
        let mut to = tokio::net::TcpStream::connect(("127.0.0.1", crate::stream::PORT)).await?;
        to.write_all(head.as_bytes()).await?;
        to.write_all(&body).await?;
        let mut said = Vec::new();
        to.read_to_end(&mut said).await?;
        std::io::Result::Ok(said)
    }
    .await;
    let Ok(said) = said else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let Some(at) = said.windows(4).position(|w| w == b"\r\n\r\n") else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let top = String::from_utf8_lossy(&said[..at]);
    let mut lines = top.lines();
    let status = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .and_then(|c| StatusCode::from_u16(c).ok())
        .unwrap_or(StatusCode::BAD_GATEWAY);
    let mut res = (status, said[at + 4..].to_vec()).into_response();
    for line in lines {
        if let Some((name, value)) = line.split_once(": ")
            && ["content-type", "location", "etag", "accept-patch"]
                .contains(&name.to_ascii_lowercase().as_str())
            && let (Ok(name), Ok(value)) = (
                header::HeaderName::from_bytes(name.as_bytes()),
                header::HeaderValue::from_str(value),
            )
        {
            res.headers_mut().insert(name, value);
        }
    }
    res
}

fn html(body: &'static str) -> Response {
    typed("text/html; charset=utf-8", body)
}

fn typed(mime: &'static str, body: impl IntoResponse) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

fn json(body: Arc<str>) -> Response {
    if body.is_empty() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    typed("application/json", body.to_string())
}

/// V1Z's server with the tracker's routes beside its own, on one port.
/// The droid's own picture of a scene: `/tracker/scene/<preset>.jpg`.
async fn scene(axum::extract::Path(name): axum::extract::Path<String>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let found = name.strip_suffix(".jpg").map(str::to_owned);
    let bytes =
        tokio::task::spawn_blocking(move || found.and_then(|n| crate::scenes::jpeg(&n))).await;
    match bytes {
        Ok(Some(bytes)) => {
            ([(axum::http::header::CONTENT_TYPE, "image/jpeg")], bytes).into_response()
        }
        _ => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

pub fn spawn(
    hub: Arc<hud::Hub>,
    addr: std::net::SocketAddr,
    files: hud::Files,
    remote: &Remote,
) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("hud")
        .build()?;
    let listener = rt.block_on(tokio::net::TcpListener::bind(addr))?;
    let app = remote
        .router()
        .merge(hud::router(hub, files))
        .merge(crate::library::router())
        .merge(crate::packs::router());
    std::thread::Builder::new()
        .name("hud-server".into())
        .spawn(move || {
            rt.block_on(async move {
                if let Err(e) = axum::serve(listener, app).await {
                    eprintln!("hud: server stopped: {e}");
                }
            })
        })?;
    Ok(())
}
