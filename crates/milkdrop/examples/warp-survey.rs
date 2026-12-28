use milkdrop::{Config, Milkdrop};
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "milk") {
            out.push(p);
        }
    }
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().ok_or_else(|| anyhow::anyhow!("usage: warp-survey PRESETS [LIST] [RANDOM]"))?);
    let list = args.next();
    let random: usize = args.next().map(|n| n.parse()).transpose()?.unwrap_or(0);
    let mut presets: Vec<PathBuf> = match &list {
        Some(l) if l != "-" => std::fs::read_to_string(l)?.lines().filter_map(|l| l.split_once(' ')).map(|(_, p)| root.join(p)).collect(),
        _ => vec![],
    };
    let mut all = vec![];
    walk(&root, &mut all);
    all.sort();
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..random {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        presets.push(all[(rng % all.len() as u64) as usize].clone());
    }
    let gpu = render::Gpu::headless()?;
    let cfg = Config { root: milkdrop::DATA_DIR.into(), preset_dir: Some(root.clone()), width: 640, height: 360, seed: 1, fixed_fps: Some(60.0), mesh: milkdrop::MESH };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
    let mut field = vec![];
    let mut t = 0.0;
    println!("rms_mean\trms_max\tvec_max\tpreset");
    for p in presets {
        if md.load(&p, 0.0).is_err() {
            continue;
        }
        let (mut sum, mut rms_max, mut vec_max) = (0.0f64, 0.0f32, 0.0f32);
        let frames = 120;
        for _ in 0..frames {
            t += 1.0 / 60.0;
            md.frame(t, None)?;
            md.messages();
            md.warp(&mut field);
            let rms = (field.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / field.len().max(1) as f32).sqrt();
            sum += rms as f64;
            rms_max = rms_max.max(rms);
            vec_max = field.iter().map(|v| (v[0] * v[0] + v[1] * v[1]).sqrt()).fold(vec_max, f32::max);
        }
        println!("{:.5}\t{:.5}\t{:.5}\t{}", sum / frames as f64, rms_max, vec_max, p.strip_prefix(&root).unwrap_or(&p).display());
    }
    Ok(())
}
