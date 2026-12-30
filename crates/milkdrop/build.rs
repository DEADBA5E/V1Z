use std::path::{Path, PathBuf};

const MILKDROP: &[&str] = &["plugin", "milkdropfs", "state", "utility", "support", "texmgr", "fft", "pluginshell", "menu"];
const EVAL: &[&str] = &[
    "projectm-eval/Compiler.c",
    "projectm-eval/Scanner.c",
    "projectm-eval/CompileContext.c",
    "projectm-eval/CompilerFunctions.c",
    "projectm-eval/ExpressionTree.c",
    "projectm-eval/MemoryBuffer.c",
    "projectm-eval/TreeFunctions.c",
    "projectm-eval/TreeVariables.c",
    "projectm-eval/api/projectm-eval.c",
    "ns-eel2-shim/ns-eel.c",
];
const PORT: &[&str] = &[
    "md2/dxcontext.cpp",
    "md2/shell.cpp",
    "compat/runtime.cpp",
    "d3dx/compiler.cpp",
    "d3dx/d3dx9.cpp",
    "common/audio.cpp",
    "d3d9/device.cpp",
    "d3d9/bridge.cpp",
    "host.cpp",
];
const FLOAT: &[&str] = &["-ffp-contract=off", "-fno-fast-math"];

struct Toolchain {
    android: bool,
    wasm: bool,
    windows: bool,
    vkd3d: PathBuf,
}

impl Toolchain {
    fn build(&self, cxx: bool) -> cc::Build {
        let mut b = cc::Build::new();
        b.cpp(cxx).opt_level(2).warnings(false).flag("-w");
        if self.wasm {
            b.compiler(env_path("WASM_CLANG", "/opt/homebrew/opt/llvm/bin/clang"))
                .archiver(env_path("WASM_AR", "/opt/homebrew/opt/llvm/bin/llvm-ar"))
                .target("wasm32-wasip1")
                .flag("--target=wasm32-wasip1")
                .flag(format!("--sysroot={}", wasi_sysroot().display()))
                .flag("-fno-exceptions")
                .flag("-D_WASI_EMULATED_SIGNAL")
                .flag("-D_WASI_EMULATED_MMAN")
                .flag("-D_WASI_EMULATED_PROCESS_CLOCKS");
            if cxx {
                b.flag(format!("-isystem{}", wasi_runtimes().join("include/wasm32-wasip1/c++/v1").display()));
                b.flag(format!("-isystem{}", wasi_runtimes().join("include/c++/v1").display()));
            }
        } else if self.windows {
            b.compiler(windows_clang()).define("_CRT_SECURE_NO_WARNINGS", None).define("NOMINMAX", None).define("YY_NO_UNISTD_H", None).define("WINBOOL", "BOOL").define("__MSABI_LONG(x)", "x##l").define("_USE_MATH_DEFINES", None);
        } else if self.android {
            // ! MilkDrop compares char to EOF, which never matches with ARM's unsigned char.
            b.flag("-fsigned-char").flag("-mcpu=cortex-a53").opt_level(3);
        } else {
            b.compiler(if cxx { "clang++" } else { "clang" });
        }
        for f in FLOAT {
            b.flag(f);
        }
        if cxx {
            b.std("c++17");
        }
        b
    }
}

fn env_path(var: &str, default: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={var}");
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

fn windows_clang() -> PathBuf {
    println!("cargo:rerun-if-env-changed=CLANG");
    if let Some(clang) = std::env::var_os("CLANG") {
        return clang.into();
    }
    let vswhere = PathBuf::from(std::env::var_os("ProgramFiles(x86)").unwrap_or_default()).join("Microsoft Visual Studio/Installer/vswhere.exe");
    let vs = std::process::Command::new(vswhere).args(["-latest", "-products", "*", "-property", "installationPath"]).output();
    let bundled = vs.ok().map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()).join("VC/Tools/Llvm/x64/bin/clang.exe"));
    bundled.filter(|p| p.exists()).unwrap_or_else(|| "clang".into())
}

fn wasi_sysroot() -> PathBuf {
    env_path("WASI_SYSROOT", "/opt/homebrew/opt/wasi-libc/share/wasi-sysroot")
}

fn wasi_runtimes() -> PathBuf {
    env_path("WASI_RUNTIMES", "/opt/homebrew/opt/wasi-runtimes/share/wasi-sysroot")
}

fn home() -> String {
    std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()
}

fn main() {
    let wasm = std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cpp = root.join("cpp");
    let third = root.join("../../third_party");
    let md2 = third.join("milkdrop2/vis_milk2");
    let eval = third.join("projectm-eval");
    let ios = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios");
    let android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    let bundled = std::env::var_os("VKD3D_STATIC").is_some();
    println!("cargo:rerun-if-env-changed=VKD3D_STATIC");
    let system = if wasm || ios || windows || android || bundled { None } else { vkd3d_lib() };
    let vkd3d = match &system {
        Some(lib) => vkd3d_include(lib),
        None => env_path("VKD3D_SRC", &format!("{}/src/V1Z-deps/vkd3d-dl/vkd3d-2.2", home())).join("include"),
    };
    let tc = Toolchain { android, wasm, windows, vkd3d: vkd3d.clone() };
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=../../third_party/milkdrop2");
    println!("cargo:rerun-if-env-changed=VKD3D_PREFIX");

    let windows_includes = if windows {
        vec![third.join("dxvk-native/directx"), vkd3d.clone()]
    } else {
        vec![cpp.join("compat/win32"), third.join("dxvk-native/windows"), third.join("dxvk-native/directx"), vkd3d.clone()]
    };
    let base = |cxx: bool| tc.build(cxx);

    let mut md = base(true);
    md.flag("-include")
        .flag(cpp.join("md2/md2compat.h").to_str().unwrap())
        .define("MD2_ENGINE", None)
        .define("WIN32", None)
        .flag("-fms-extensions")
        .flag("-Wno-address-of-temporary");
    for dir in [cpp.join("compat"), cpp.join("md2"), cpp.join("d3dx"), cpp.join("common"), cpp.join("d3d9"), md2.clone(), third.join("stb"), cpp.join("gen")]
        .iter()
        .chain(&windows_includes)
    {
        md.include(dir);
    }
    if windows {
        md.define("LIBVKD3D_SHADER_SOURCE", None);
    }
    let mut shader = md.clone();
    for f in MILKDROP {
        md.file(md2.join(format!("{f}.cpp")));
    }
    for f in PORT {
        md.file(cpp.join(f));
    }
    md.compile("milkdrop2");

    shader.define("D3DXCompileShader", "d3dx_compile_shader").file(cpp.join("d3dx/shader.cpp")).compile("d3dxshader");

    if !windows {
        let mut win32 = base(true);
        for dir in &windows_includes {
            win32.include(dir);
        }
        win32.file(cpp.join("compat/win32/win32.cpp")).compile("win32shim");
    }

    let mut c = base(false);
    c.define("PRJM_F_SIZE", "8").define("EEL_F_SIZE", "8").include(&eval).include(eval.join("projectm-eval")).include(eval.join("projectm-eval/api"));
    for f in EVAL {
        c.file(eval.join(f));
    }
    c.compile("projectm-eval");

    match &system {
        Some(lib) => link_vkd3d(lib),
        None => build_vkd3d(&tc, &cpp),
    }
    if wasm {
        link_wasi();
    }
    if windows {
        for lib in ["user32", "gdi32", "shell32", "ole32", "winmm", "advapi32", "shlwapi", "oldnames"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}

fn build_vkd3d(tc: &Toolchain, cpp: &Path) {
    let src = tc.vkd3d.parent().unwrap().to_path_buf();
    let headers = if tc.windows { "spirv-headers/include" } else { "web-spike/include" };
    let spirv = env_path("SPIRV_INCLUDE", &format!("{}/src/V1Z-deps/{headers}", home()));
    let mut b = tc.build(false);
    b.std("gnu99")
        .define("HAVE_CONFIG_H", None)
        .define("LIBVKD3D_SHADER_SOURCE", None)
        .define("VKD3D_DEBUG_ENV", "VKD3D_SHADER_DEBUG")
        .include(cpp.join("wasm/vkd3d"))
        .includes(tc.windows.then(|| cpp.join("msvc")))
        .include(src.join("include"))
        .include(src.join("include/private"))
        .include(src.join("libs/vkd3d-shader"))
        .flag(format!("-isystem{}", spirv.display()));
    let shader = src.join("libs/vkd3d-shader");
    let mut files: Vec<_> = std::fs::read_dir(&shader).expect("VKD3D_SRC: vkd3d 2.2 source tree").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "c")).collect();
    files.sort();
    b.files(files);
    for f in ["debug.c", "memory.c", "string.c"] {
        b.file(src.join("libs/vkd3d-common").join(f));
    }
    b.compile("vkd3d-shader");
}

fn link_wasi() {
    let sysroot = wasi_sysroot();
    let runtimes = wasi_runtimes();
    let cxx = env_path("WASI_CXX_LIBS", &runtimes.join("lib/wasm32-wasip1").display().to_string());
    let builtins = env_path("WASI_BUILTINS", &runtimes.join("../wasi-runtimes/lib/wasm32-unknown-wasip1").display().to_string());
    println!("cargo:rustc-link-search=native={}", cxx.display());
    println!("cargo:rustc-link-search=native={}", sysroot.join("lib/wasm32-wasip1").display());
    println!("cargo:rustc-link-search=native={}", builtins.display());
    for lib in ["c++", "c++abi", "c", "wasi-emulated-signal", "wasi-emulated-mman", "wasi-emulated-process-clocks", "clang_rt.builtins"] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
}

fn vkd3d_lib() -> Option<pkg_config::Library> {
    if let Ok(prefix) = std::env::var("VKD3D_PREFIX") {
        let pc = Path::new(&prefix).join("lib/pkgconfig");
        let path = std::env::var("PKG_CONFIG_PATH").map(|p| format!("{}:{p}", pc.display())).unwrap_or_else(|_| pc.display().to_string());
        unsafe { std::env::set_var("PKG_CONFIG_PATH", path) };
    }
    pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("libvkd3d-shader")
        .ok()
}

fn vkd3d_include(lib: &pkg_config::Library) -> PathBuf {
    lib.include_paths.iter().find(|p| p.join("vkd3d_shader.h").exists()).cloned().unwrap_or_else(|| lib.include_paths[0].clone())
}

fn link_vkd3d(lib: &pkg_config::Library) {
    for p in &lib.link_paths {
        println!("cargo:rustc-link-search=native={}", p.display());
        println!("cargo:libdir={}", p.display());
    }
    println!("cargo:rustc-link-lib=dylib=vkd3d-shader");
}
