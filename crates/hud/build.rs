use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    embed_assets();
    list_cuts();
    if std::env::var("CARGO_FEATURE_WPE").is_ok() {
        build_webview();
    }
}

fn embed_assets() {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/hud/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut files = vec![];
    collect(&dist, &dist, &mut files);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    if files.is_empty() {
        let fallback = out.join("fallback.html");
        std::fs::write(&fallback, "<!doctype html><title>V1Z</title><p>HUD assets missing: run <code>npm run build</code> in web/hud.</p>").unwrap();
        files.push(("index.html".to_string(), fallback));
    }
    let mut src = String::from("pub static ASSETS: &[(&str, &[u8])] = &[\n");
    for (name, path) in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        writeln!(src, "    ({name:?}, include_bytes!({:?})),", path.canonicalize().unwrap()).unwrap();
    }
    src.push_str("];\n");
    std::fs::write(out.join("assets.rs"), src).unwrap();
}

fn list_cuts() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/ui/cuts");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files = vec![];
    collect(&dir, &dir, &mut files);
    let mut names: Vec<_> = files.iter().filter(|(f, _)| !f.contains('/')).filter_map(|(f, _)| f.strip_suffix(".js").or_else(|| f.strip_suffix(".ts"))).collect();
    names.sort_unstable();
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("cuts.rs"), format!("pub static CUTS: &[&str] = &{names:?};\n")).unwrap();
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(root, &p, files);
        } else {
            files.push((p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), p));
        }
    }
}

fn build_webview() {
    println!("cargo:rerun-if-changed=csrc/webview.c");
    let mut build = cc::Build::new();
    build.file("csrc/webview.c");
    for lib in ["wpe-webkit-2.0", "wpe-platform-2.0", "gbm", "epoxy", "libdrm"] {
        let l = pkg_config::Config::new().probe(lib).unwrap_or_else(|e| panic!("{lib}: {e}"));
        for p in l.include_paths {
            build.include(p);
        }
        if lib == "wpe-webkit-2.0" {
            for p in l.link_paths {
                println!("cargo:rpath={}", p.display());
            }
        }
    }
    build.compile("webview");
}
