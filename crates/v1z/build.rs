fn main() {
    for var in ["DEP_MILKDROP_LIBDIR", "DEP_HUD_RPATH", "DEP_WEBLAYER_RPATH"] {
        if let Ok(dir) = std::env::var(var) {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{dir}");
        }
    }
}
