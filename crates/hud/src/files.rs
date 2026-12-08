use axum::Router;
use axum::extract::{Path as UrlPath, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::get;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tower_http::services::ServeDir;

#[derive(Clone, Debug, Default)]
pub struct Files {
    pub milkdrop_data: PathBuf,
    pub milkdrop_textures: PathBuf,
    pub presets: PathBuf,
    pub art: Vec<PathBuf>,
}

pub fn router(files: Files) -> Router {
    let shared = Arc::new(files.clone());
    Router::new()
        .route("/milkdrop/manifest.json", get(manifest))
        .route("/art/{name}", get(art))
        .with_state(shared)
        .nest_service("/milkdrop/data", ServeDir::new(&files.milkdrop_data))
        .nest_service("/milkdrop/textures", ServeDir::new(&files.milkdrop_textures))
        .nest_service("/presets", ServeDir::new(&files.presets))
}

fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect();
    out.sort();
    out
}

async fn manifest(State(files): State<Arc<Files>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "data": names(&files.milkdrop_data), "textures": names(&files.milkdrop_textures) }))
}

async fn art(State(files): State<Arc<Files>>, UrlPath(name): UrlPath<String>) -> Response {
    let Some(path) = files.art.iter().find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        _ => "image/jpeg",
    };
    match tokio::fs::read(path).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "max-age=3600")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
