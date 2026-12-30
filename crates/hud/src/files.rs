use axum::Router;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::get;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;
use tower_http::services::ServeDir;

#[derive(Clone, Debug, Default)]
pub struct Files {
    pub milkdrop_data: PathBuf,
    pub milkdrop_textures: PathBuf,
    pub presets: PathBuf,
    pub scenes: PathBuf,
    pub native: Vec<String>,
    pub hidden: HashSet<String>,
    pub art: Vec<PathBuf>,
}

pub fn router(files: Files) -> Router {
    let shared = Arc::new(files.clone());
    Router::new()
        .route("/milkdrop/manifest.json", get(manifest))
        .route("/art/{name}", get(art))
        .route("/library/index.json", get(index))
        .route("/library/thumbs/{*path}", get(thumb))
        .route("/library/presets/{*path}", get(preset))
        .route("/presets/{*path}", get(preset))
        .with_state(shared)
        .nest_service("/milkdrop/data", ServeDir::new(&files.milkdrop_data))
        .nest_service("/milkdrop/textures", ServeDir::new(&files.milkdrop_textures))
        .nest_service("/native", ServeDir::new(&files.scenes))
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
    Json(serde_json::json!({ "data": names(&files.milkdrop_data), "textures": names(&files.milkdrop_textures), "native": names(&files.scenes) }))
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
    let segments = rel.split('/').all(|s| !s.is_empty() && s != "." && s != ".." && !s.contains('\\'));
    (segments && Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_)))).then(|| root.join(rel))
}

fn visible(presets: Vec<String>, hidden: &HashSet<String>) -> Vec<String> {
    let shown: Vec<String> = presets.iter().filter(|p| !hidden.contains(*p)).cloned().collect();
    if shown.is_empty() { presets } else { shown }
}

async fn index(State(files): State<Arc<Files>>, Query(q): Query<HashMap<String, String>>) -> Response {
    let root = files.presets.clone();
    let all = q.contains_key("all");
    match tokio::task::spawn_blocking(move || preset_index(&root)).await.map(|p| if all { p } else { visible(p, &files.hidden) }).map(|p| [p, files.native.clone()].concat()) {
        Ok(presets) => Json(serde_json::json!({ "presets": presets, "textures": [] })).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

type Listing = Arc<HashMap<OsString, Vec<(String, PathBuf)>>>;

fn listing(dir: &Path) -> Option<Listing> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (SystemTime, Listing)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let modified = std::fs::metadata(dir).ok()?.modified().ok()?;
    if let Some((at, l)) = cache.lock().unwrap().get(dir)
        && *at == modified
    {
        return Some(l.clone());
    }
    let mut map: HashMap<OsString, Vec<(String, PathBuf)>> = HashMap::new();
    for p in std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()) {
        if let (Some(stem), Some(ext)) = (p.file_stem(), p.extension().and_then(|x| x.to_str()))
            && p.is_file()
        {
            map.entry(stem.to_owned()).or_default().push((ext.to_ascii_lowercase(), p.clone()));
        }
    }
    let l = Arc::new(map);
    cache.lock().unwrap().insert(dir.to_owned(), (modified, l.clone()));
    Some(l)
}

fn sibling(stem: &Path, exts: &[&str]) -> Option<(PathBuf, usize)> {
    listing(stem.parent()?)?
        .get(stem.file_name()?)?
        .iter()
        .filter_map(|(ext, p)| Some((exts.iter().position(|x| x == ext)?, p)))
        .min()
        .map(|(i, p)| (p.clone(), i))
}

async fn serve(root: &Path, path: &str, url_ext: &str, exts: &'static [(&'static str, &'static str)]) -> Response {
    let Some(stem) = path.strip_suffix(url_ext).and_then(|p| inside(root, p)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let names: Vec<&str> = exts.iter().map(|(ext, _)| *ext).collect();
    let Ok(Some((file, i))) = tokio::task::spawn_blocking(move || sibling(&stem, &names)).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&file).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, exts[i].1), (header::CACHE_CONTROL, "max-age=3600")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn thumb(State(files): State<Arc<Files>>, UrlPath(path): UrlPath<String>) -> Response {
    serve(&files.presets, &path, ".jpg", &[("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("png", "image/png")]).await
}

async fn preset(State(files): State<Arc<Files>>, UrlPath(path): UrlPath<String>) -> Response {
    serve(&files.presets, &path, ".milk", &[("milk", "text/plain; charset=utf-8")]).await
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
    fn hides_skipped_presets() {
        let all = || ["Folder/c", "a", "b"].map(String::from).to_vec();
        for (name, hidden, want) in [
            ("nothing hidden", vec![], vec!["Folder/c", "a", "b"]),
            ("some hidden", vec!["a", "Folder/c"], vec!["b"]),
            ("unknown name", vec!["z"], vec!["Folder/c", "a", "b"]),
            ("all hidden shows everything", vec!["Folder/c", "a", "b"], vec!["Folder/c", "a", "b"]),
        ] {
            let hidden: HashSet<String> = hidden.into_iter().map(String::from).collect();
            assert_eq!(visible(all(), &hidden), want, "{name}");
        }
    }

    #[test]
    fn finds_siblings_by_extension() {
        let dir = std::env::temp_dir().join(format!("hud-sibling-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Folder")).unwrap();
        for f in ["Upper.MILK", "both.png", "both.JPG", "v1.0.milk", "v1.milk.txt"] {
            std::fs::write(dir.join("Folder").join(f), f).unwrap();
        }
        let exts = ["jpg", "jpeg", "png"];
        for (name, stem, exts, want) in [
            ("upper case preset", "Upper", &["milk"][..], Some("Upper.MILK")),
            ("preferred image", "both", &exts[..], Some("both.JPG")),
            ("dotted name", "v1.0", &["milk"][..], Some("v1.0.milk")),
            ("other extension", "v1.milk", &["milk"][..], None),
            ("missing", "none", &["milk"][..], None),
        ] {
            let got = sibling(&dir.join("Folder").join(stem), exts).map(|(p, _)| std::fs::read_to_string(p).unwrap());
            assert_eq!(got.as_deref(), want, "{name}");
        }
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
            ("empty", "", None),
            ("folder only", "a/", None),
            ("trailing dot", "a/.", None),
            ("backslash", "a\\..\\b", None),
        ] {
            assert_eq!(inside(root, rel), want.map(PathBuf::from), "{name}");
        }
    }
}
