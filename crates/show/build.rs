use std::path::{Path, PathBuf};

fn main() {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/trackweb/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let (glue, wasm) = (dist.join("trackweb.js"), dist.join("trackweb_bg.wasm"));
    let source = if glue.exists() && wasm.exists() {
        format!("const GLUE: &str = include_str!({glue:?});\nconst WASM: &[u8] = include_bytes!({wasm:?});\n")
    } else {
        println!("cargo:warning=the tracker page is missing: run android/web.sh");
        "const GLUE: &str = \"\";\nconst WASM: &[u8] = &[];\n".into()
    };
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("trackweb.rs"), source).unwrap();
}
