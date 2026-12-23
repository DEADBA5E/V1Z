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
        .route("/library/index.json", get(index))
        .route("/library/thumbs/{*path}", get(thumb))
        .with_state(shared)
        .nest_service("/library/presets", ServeDir::new(&files.presets))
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

pub fn preset_index(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>, seen: &mut std::collections::HashSet<PathBuf>) {
        if !dir.canonicalize().is_ok_and(|real| seen.insert(real)) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out, seen);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("milk"))
                && let Ok(rel) = p.with_extension("").strip_prefix(root)
            {
                out.push(rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
            }
        }
    }
    let mut out = vec![];
    walk(root, root, &mut out, &mut Default::default());
    out.sort();
    out
}

fn inside(root: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    rel.components().all(|c| matches!(c, std::path::Component::Normal(_))).then(|| root.join(rel))
}

async fn index(State(files): State<Arc<Files>>) -> Response {
    let root = files.presets.clone();
    match tokio::task::spawn_blocking(move || preset_index(&root)).await {
        Ok(presets) => Json(serde_json::json!({ "presets": presets, "textures": [] })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn thumb(State(files): State<Arc<Files>>, UrlPath(path): UrlPath<String>) -> Response {
    let Some(stem) = path.strip_suffix(".jpg").and_then(|p| inside(&files.presets, p)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    for (ext, mime) in [("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("png", "image/png")] {
        let mut file = stem.clone().into_os_string();
        file.push(format!(".{ext}"));
        if let Ok(bytes) = tokio::fs::read(&file).await {
            return ([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "max-age=3600")], bytes).into_response();
        }
    }
    StatusCode::NOT_FOUND.into_response()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn indexes_presets() {
        let dir = std::env::temp_dir().join(format!("hud-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in ["a.milk", "b.MILK", "Folder/c.milk", "Folder/c.jpg", "notes.txt"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        }
        std::os::unix::fs::symlink(&dir, dir.join("Folder/loop")).unwrap();
        assert_eq!(preset_index(&dir), ["Folder/c", "a", "b"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keeps_paths_inside() {
        let root = Path::new("/presets");
        for (name, rel, want) in [
            ("plain", "a/b", Some("/presets/a/b")),
            ("parent", "../etc/passwd", None),
            ("absolute", "/etc/passwd", None),
            ("dot", "./a", None),
        ] {
            assert_eq!(inside(root, rel), want.map(PathBuf::from), "{name}");
        }
    }
}
