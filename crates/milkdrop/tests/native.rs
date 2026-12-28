use milkdrop::{Config, Milkdrop};
use std::path::{Path, PathBuf};
use std::process::Command;

const W: u32 = 640;
const H: u32 = 360;

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn presets_dir() -> PathBuf {
    std::env::var_os("MILKDROP_PRESETS").map(PathBuf::from).unwrap_or_else(|| home().join("Library/Application Support/DEADCA7/CreamOfTheCrop/Presets"))
}

fn textures_dir() -> PathBuf {
    std::env::var_os("MILKDROP_TEXTURES").map(PathBuf::from).unwrap_or_else(|| presets_dir().with_file_name("Textures"))
}

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn make_root(dir: &Path) -> PathBuf {
    let root = dir.join("root");
    std::fs::create_dir_all(root.join("data")).unwrap();
    for e in std::fs::read_dir(Path::new(milkdrop::DATA_DIR).join("data")).unwrap().flatten() {
        std::fs::copy(e.path(), root.join("data").join(e.file_name())).unwrap();
    }
    let textures = root.join("textures");
    if !textures.exists() && textures_dir().exists() {
        #[cfg(unix)]
        std::os::unix::fs::symlink(textures_dir(), &textures).unwrap();
        #[cfg(windows)]
        junction::create(textures_dir(), &textures).unwrap();
    }
    root
}

#[test]
fn render_child() {
    let Ok(spec) = std::env::var("MD_CHILD") else { return };
    let mut it = spec.split('\t');
    let (root, preset, frames, out) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap().parse::<u32>().unwrap(), it.next().unwrap());
    let gpu = render::Gpu::headless().unwrap();
    let preset = Path::new(preset);
    let cfg = Config { root: root.into(), preset_dir: preset.parent().map(Path::to_path_buf), width: W, height: H, seed: 1, fixed_fps: Some(60.0), mesh: milkdrop::MESH };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg).unwrap();
    md.load(preset, 0.0).unwrap();
    for f in 0..frames {
        md.frame((f + 1) as f64 / 60.0, None).unwrap();
    }
    std::fs::write(format!("{out}.txt"), md.state()).unwrap();
    std::fs::write(format!("{out}.rgb"), md.read_rgb(&gpu)).unwrap();
}

fn decode(path: &Path) -> Vec<u8> {
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap())).read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    buf
}

struct Diff {
    max: u8,
    mean: f64,
    over2: f64,
    region: Option<(usize, usize, usize, usize)>,
}

fn diff(a: &[u8], b: &[u8]) -> Diff {
    let d: Vec<u8> = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).collect();
    Diff {
        max: d.iter().copied().max().unwrap_or(0),
        mean: d.iter().map(|&v| v as f64).sum::<f64>() / d.len() as f64,
        over2: d.iter().filter(|&&v| v > 2).count() as f64 * 100.0 / d.len() as f64,
        region: d.chunks_exact(3).enumerate().filter(|(_, p)| p.iter().any(|&v| v > 2)).fold(None, |r, (i, _)| {
            let (x, y) = (i % W as usize, i / W as usize);
            Some(r.map_or((x, y, x, y), |(a, b, c, e): (usize, usize, usize, usize)| (a.min(x), b.min(y), c.max(x), e.max(y))))
        }),
    }
}

#[test]
fn twelve_presets_match_native() {
    if std::env::var_os("MD_CHILD").is_some() {
        return;
    }
    let presets = presets_dir();
    if !presets.exists() {
        eprintln!("skipping: {} not found (set MILKDROP_PRESETS)", presets.display());
        return;
    }
    let tmp = std::env::temp_dir().join(format!("milkdrop-native-{}", std::process::id()));
    let root = make_root(&tmp);
    let list = std::fs::read_to_string(here().join("data/twelve.txt")).unwrap();
    let exe = std::env::current_exe().unwrap();
    let mut failures = vec![];
    println!("| preset | frame | state | max | mean | >2 |");
    println!("|---|---|---|---|---|---|");
    for line in list.lines() {
        let (n, path) = line.split_once(' ').unwrap();
        for frames in [1, 120] {
            let out = tmp.join(format!("{n}-f{frames}"));
            let spec = format!("{}\t{}\t{frames}\t{}", root.display(), presets.join(path).display(), out.display());
            let status = Command::new(&exe).args(["render_child", "--exact", "--nocapture"]).env("MD_CHILD", spec).output().unwrap();
            assert!(status.status.success(), "{n} f{frames}: {}", String::from_utf8_lossy(&status.stderr));
            let reference = here().join("reference").join(format!("{n}-f{frames}"));
            let state = std::fs::read_to_string(out.with_extension("txt")).unwrap() == std::fs::read_to_string(reference.with_extension("txt")).unwrap();
            let d = diff(&std::fs::read(out.with_extension("rgb")).unwrap(), &decode(&reference.with_extension("png")));
            println!("| {n} | {frames} | {} | {} | {:.3} | {:.3}% |", if state { "exact" } else { "differs" }, d.max, d.mean, d.over2);
            let strict = cfg!(target_os = "macos");
            if frames == 1 && if strict { d.max > 2 || !state } else { d.over2 > 1.0 } {
                failures.push(format!("{n} frame 1: state {state}, max diff {}, pixels over 2 in {:?}", d.max, d.region));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    // ! References come from md2-render on macOS: other platforms differ by libm ulps and GPU rasterization.
    assert!(failures.is_empty(), "frame 1 must match native: {failures:?}");
}
