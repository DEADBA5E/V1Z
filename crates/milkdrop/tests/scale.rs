use milkdrop::{Config, Milkdrop};
use std::path::PathBuf;

const W: usize = 960;
const H: usize = 540;
const CELLS: usize = 12;

fn cells(rgb: &[u8], w: usize, h: usize) -> Vec<f64> {
    let mut sums = vec![(0.0, 0.0); CELLS * CELLS];
    for (i, p) in rgb.chunks_exact(3).enumerate() {
        let cell = &mut sums[(i / w * CELLS / h) * CELLS + i % w * CELLS / w];
        cell.0 += p.iter().map(|&v| v as f64).sum::<f64>() / 3.0;
        cell.1 += 1.0;
    }
    sums.iter().map(|(sum, n)| sum / n).collect()
}

fn apart(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len() as f64
}

#[test]
fn a_lower_resolution_keeps_the_picture() {
    let presets = std::env::var_os("MILKDROP_PRESETS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/DEADCA7/CreamOfTheCrop/Presets"));
    if !presets.exists() {
        eprintln!("skipping: {} not found (set MILKDROP_PRESETS)", presets.display());
        return;
    }
    let gpu = render::Gpu::headless().unwrap();
    let cfg = Config { preset_dir: Some(presets.clone()), width: W as u32, height: H as u32, fixed_fps: Some(60.0), mesh: 32, ..Default::default() };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg).unwrap();
    let mut frame = 0;
    let mut run = |md: &mut Milkdrop, frames: u32| {
        for _ in 0..frames {
            frame += 1;
            md.frame(frame as f64 / 60.0, None).unwrap();
        }
    };
    let mut checked = 0;
    for line in include_str!("data/twelve.txt").lines().take(6) {
        let name = line.split_once(' ').unwrap().1;
        if let Err(e) = md.load(&presets.join(name), 0.0) {
            println!("{name}: {e:#}");
            continue;
        }
        checked += 1;
        let mut usual: f64 = 0.0;
        run(&mut md, 30);
        let mut full = cells(&md.read_rgb(&gpu), W, H);
        for _ in 0..20 {
            run(&mut md, 1);
            let next = cells(&md.read_rgb(&gpu), W, H);
            usual = usual.max(apart(&full, &next));
            full = next;
        }
        md.set_scale(2.0 / 3.0);
        let small = md.read_rgb(&gpu);
        assert_eq!(small.len(), 640 * 360 * 3, "{name}");
        let scaled = apart(&full, &cells(&small, 640, 360));
        run(&mut md, 1);
        let next = apart(&full, &cells(&md.read_rgb(&gpu), 640, 360));
        println!("{name}: scaled {scaled:.2}, next frame {next:.2}, usually up to {usual:.2}");
        assert!(scaled < 1.0, "{name}: the picture changed by {scaled:.2} when it was scaled");
        assert!(next < usual * 1.5 + 2.0, "{name}: the next frame changed by {next:.2}, usually up to {usual:.2}");
        run(&mut md, 30);
        md.set_scale(1.0);
        assert_eq!(md.read_rgb(&gpu).len(), W * H * 3, "{name}");
    }
    assert!(checked >= 4, "only {checked} presets loaded");

    for (w, h) in [(540, 960), (1280, 554), (W as u32, H as u32)] {
        while !md.resize(w, h).unwrap() {
            run(&mut md, 1);
        }
        assert_eq!(md.size(), (w, h));
        run(&mut md, 60);
        let rgb = md.read_rgb(&gpu);
        assert_eq!(rgb.len(), (w * h * 3) as usize, "{w}x{h}");
        assert!(cells(&rgb, w as usize, h as usize).iter().any(|&c| c > 8.0), "{w}x{h} is black");
    }
}
