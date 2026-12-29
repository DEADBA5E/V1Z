use crate::hub::Hub;
use crate::protocol::{Action, LogPost, PROTOCOL_VERSION, ServerMessage, Subscribe, Telemetry, decode_action, encode};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State as Ext};
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::{Instant, sleep_until};

mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

pub fn router(hub: Arc<Hub>, files: crate::Files) -> Router {
    Router::new()
        .route("/ws", get(ws))
        .route("/api/state", get(state))
        .route("/api/log", post(log))
        .route("/api/action", post(action))
        .route("/api/qr.svg", get(qr))
        .route("/art/now/{hash}", get(followed_art))
        .fallback(static_file)
        .with_state(hub)
        .merge(crate::files::router(files))
}

pub fn spawn(hub: Arc<Hub>, addr: SocketAddr, files: crate::Files) -> anyhow::Result<std::thread::JoinHandle<()>> {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("hud").build()?;
    let listener = rt.block_on(tokio::net::TcpListener::bind(addr))?;
    Ok(std::thread::Builder::new().name("hud-server".into()).spawn(move || {
        rt.block_on(async move {
            if let Err(e) = axum::serve(listener, router(hub, files)).await {
                eprintln!("hud: server stopped: {e}");
            }
        })
    })?)
}

#[derive(Deserialize)]
struct WsQuery {
    format: Option<String>,
}

async fn ws(upgrade: WebSocketUpgrade, Query(q): Query<WsQuery>, Ext(hub): Ext<Arc<Hub>>) -> Response {
    let json = q.format.as_deref() == Some("json");
    upgrade.on_upgrade(move |socket| client(socket, hub, json))
}

async fn state(Ext(hub): Ext<Arc<Hub>>) -> impl IntoResponse {
    Json(hub.state())
}

async fn log(Ext(hub): Ext<Arc<Hub>>, Json(post): Json<LogPost>) -> StatusCode {
    let source = if post.source.is_empty() { "api" } else { &post.source };
    hub.log(source, post.level, post.text);
    StatusCode::NO_CONTENT
}

async fn action(Ext(hub): Ext<Arc<Hub>>, Json(a): Json<Action>) -> StatusCode {
    apply(&hub, a);
    StatusCode::NO_CONTENT
}

async fn qr(Ext(hub): Ext<Arc<Hub>>) -> Response {
    let url = hub.state().url;
    match qrcode::QrCode::new(url.as_bytes()) {
        Ok(code) => {
            let svg = code.render::<qrcode::render::svg::Color>().quiet_zone(true).dark_color(qrcode::render::svg::Color("#000")).light_color(qrcode::render::svg::Color("#fff")).build();
            ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn followed_art(Ext(hub): Ext<Arc<Hub>>, Path(hash): Path<String>) -> Response {
    match hub.art().get(&hash) {
        Some(bytes) => ([(header::CONTENT_TYPE, crate::art::mime(&bytes)), (header::CACHE_CONTROL, "public, max-age=31536000, immutable")], bytes.to_vec()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn static_file(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some((_, body)) = assets::ASSETS.iter().find(|(p, _)| *p == path).or_else(|| assets::ASSETS.iter().find(|(p, _)| *p == "index.html")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let found = assets::ASSETS.iter().any(|(p, _)| *p == path);
    let mime = if found { content_type(path) } else { "text/html; charset=utf-8" };
    ([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "no-cache")], *body).into_response()
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("json") => "application/json",
        Some("woff2") => "font/woff2",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn apply(hub: &Hub, action: Action) {
    match action {
        Action::HudMode(mode) => hub.update(|s| s.mode = mode),
        Action::ArtEnabled(on) => hub.update(|s| s.art = on),
        Action::Autopilot(on) => hub.set_autopilot(on),
        Action::ArtEffect(e) => hub.update(|s| s.art_effect = e),
        Action::ArtFollow(on) => hub.update(|s| s.art_follow = on),
        Action::WebEnabled(on) => hub.update(|s| s.web = on),
        Action::CutLoad(name) => hub.load_cut(name),
        Action::CutOpacity(v) => hub.update(|s| s.cut_opacity = v.clamp(0.0, 1.0)),
        Action::CutSkip(name) => hub.skip_cut(&name),
        Action::ArtPalette(name) => hub.update(|s| {
            if name.is_empty() || s.palettes.iter().any(|p| p.name == name) {
                s.art_palette = name;
            }
        }),
        Action::VizOpacity(v) => hub.update(|s| s.viz_opacity = v.clamp(0.0, 1.0)),
        Action::ArtOpacity(v) => hub.update(|s| s.art_opacity = v.clamp(0.0, 1.0)),
        Action::ArtWarp(v) => hub.update(|s| s.art_warp = v.clamp(0.0, 1.0)),
        Action::ArtGrade(v) => hub.update(|s| s.art_grade = v.clamp(0.0, 1.0)),
        Action::HudQr(on) => hub.update(|s| (s.qr, s.id) = (Some(on), s.id && !on)),
        Action::HudId(on) => hub.update(|s| (s.id, s.qr) = (on, s.qr.map(|qr| qr && !on))),
        Action::HudOpacity(v) => hub.update(|s| s.hud_opacity = v.clamp(0.1, 1.0)),
        Action::LightsEnabled(on) => hub.update(|s| s.lights_on = on),
        Action::LightsLevel(v) => hub.update(|s| s.lights_level = v.clamp(0.0, 1.0)),
        Action::LightsStrobe(on) => hub.update(|s| s.lights_strobe = on),
        Action::TelemetrySubscribe(_) | Action::TelemetryUnsubscribe | Action::AudioSubscribe(_) => {}
        other => hub.act(other),
    }
}

pub fn downsample(t: &Telemetry, points: usize) -> Telemetry {
    let pick = |src: &[u8], max: bool| -> Vec<u8> {
        if points == 0 || src.len() <= points {
            return src.to_vec();
        }
        (0..points)
            .map(|i| {
                let (a, b) = (i * src.len() / points, ((i + 1) * src.len() / points).max(i * src.len() / points + 1));
                if max { src[a..b].iter().copied().max().unwrap_or(0) } else { src[a] }
            })
            .collect()
    };
    Telemetry {
        waveform: pick(&t.waveform, false).into(),
        spectrum: pick(&t.spectrum, true).into(),
        ..t.clone()
    }
}

async fn client(socket: WebSocket, hub: Arc<Hub>, json: bool) {
    let (mut tx, mut rx) = socket.split();
    let frame = |msg: &ServerMessage| {
        if json {
            Message::Text(serde_json::to_string(msg).unwrap_or_default().into())
        } else {
            Message::Binary(encode(msg).into())
        }
    };
    let mut events = hub.subscribe_events();
    let mut telemetry = hub.subscribe_telemetry();
    let mut audio: Option<tokio::sync::watch::Receiver<_>> = None;
    let hello = [
        ServerMessage::Hello { version: PROTOCOL_VERSION },
        ServerMessage::State(hub.state()),
        ServerMessage::Logs(hub.logs()),
    ];
    for m in &hello {
        if tx.send(frame(m)).await.is_err() {
            return;
        }
    }
    let mut sub: Option<Subscribe> = None;
    let mut next = Instant::now();
    loop {
        let out = tokio::select! {
            ev = events.recv() => match ev {
                Ok(m) => frame(&m),
                Err(RecvError::Lagged(_)) => frame(&ServerMessage::State(hub.state())),
                Err(RecvError::Closed) => break,
            },
            msg = rx.next() => {
                let action = match msg {
                    Some(Ok(Message::Text(t))) => serde_json::from_str::<Action>(&t).ok(),
                    Some(Ok(Message::Binary(b))) => decode_action(&b).ok(),
                    Some(Ok(_)) => None,
                    _ => break,
                };
                match action {
                    Some(Action::TelemetrySubscribe(s)) => {
                        sub = Some(s);
                        telemetry.mark_changed();
                    }
                    Some(Action::TelemetryUnsubscribe) => sub = None,
                    Some(Action::AudioSubscribe(on)) => audio = on.then(|| hub.subscribe_audio()),
                    Some(a) => apply(&hub, a),
                    None => {}
                }
                continue;
            },
            r = async { audio.as_mut().unwrap().changed().await }, if audio.is_some() => {
                if r.is_err() {
                    break;
                }
                let Some(w) = audio.as_mut().unwrap().borrow_and_update().clone() else { continue };
                frame(&ServerMessage::Audio((*w).clone()))
            },
            r = async { sleep_until(next).await; telemetry.changed().await }, if sub.is_some() => {
                if r.is_err() {
                    break;
                }
                let Some(t) = telemetry.borrow_and_update().clone() else { continue };
                let s = sub.unwrap_or_default();
                next = Instant::now() + Duration::from_secs_f32(1.0 / s.rate.clamp(1.0, 240.0));
                frame(&ServerMessage::Telemetry(downsample(&t, s.points as usize)))
            },
        };
        if tx.send(out).await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Palette, State};

    #[test]
    fn the_qr_code_and_the_track_ids_take_turns() {
        let (hub, _rx) = Hub::new(State { qr: Some(true), ..Default::default() });
        for (action, want) in [
            (Action::HudId(true), (Some(false), true)),
            (Action::HudQr(true), (Some(true), false)),
            (Action::HudId(false), (Some(true), false)),
            (Action::HudQr(false), (Some(false), false)),
        ] {
            let name = format!("{action:?}");
            apply(&hub, action);
            assert_eq!((hub.state().qr, hub.state().id), want, "{name}");
        }
    }

    #[test]
    fn palette_must_be_known() {
        let (hub, _rx) = Hub::new(State { art_palette: "neon".into(), palettes: vec![Palette { name: "neon".into(), colors: vec![] }, Palette { name: "ice".into(), colors: vec![] }], ..Default::default() });
        for (name, value, want) in [("known", "ice", "ice"), ("unknown", "bogus", "ice"), ("artwork", "", "")] {
            apply(&hub, Action::ArtPalette(value.into()));
            assert_eq!(hub.state().art_palette, want, "{name}");
        }
    }
}
