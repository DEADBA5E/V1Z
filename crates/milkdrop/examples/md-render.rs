use milkdrop::{Config, Milkdrop};
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let mut preset = None;
    let mut out = None;
    let mut root = PathBuf::from(milkdrop::DATA_DIR);
    let (mut frames, mut size, mut seed, mut fps, mut print_state) = (120u32, (640u32, 360u32), 1u32, 60.0f64, false);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| anyhow::anyhow!("{flag} needs a value"));
        match flag.as_str() {
            "-preset" => preset = Some(PathBuf::from(value()?)),
            "-out" => out = Some(PathBuf::from(value()?)),
            "-root" => root = PathBuf::from(value()?),
            "-frames" => frames = value()?.parse()?,
            "-seed" => seed = value()?.parse()?,
            "-fps" => fps = value()?.parse()?,
            "-audio" => anyhow::ensure!(value()? == "pulse", "only -audio pulse is supported"),
            "-size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or_else(|| anyhow::anyhow!("-size WxH"))?;
                size = (w.parse()?, h.parse()?);
            }
            "-print-state" => print_state = true,
            other => anyhow::bail!("unknown flag {other}"),
        }
    }
    let preset = preset.ok_or_else(|| anyhow::anyhow!("usage: md-render -preset FILE.milk [-frames 120] [-size 640x360] [-seed 1] [-print-state] [-out frame.png]"))?;
    let gpu = render::Gpu::headless()?;
    let cfg = Config { root, preset_dir: preset.parent().map(|p| p.to_path_buf()), width: size.0, height: size.1, seed, fixed_fps: Some(fps), mesh: milkdrop::MESH };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
    md.load(&preset, 0.0)?;
    for frame in 0..frames {
        md.frame((frame + 1) as f64 / fps, None)?;
    }
    for (fatal, m) in md.messages() {
        eprintln!("md-render: {}: {m}", if fatal { "error" } else { "warning" });
    }
    if print_state {
        print!("{}", md.state());
    }
    eprintln!("md-render: {:?}", md.stats());
    if let Some(out) = out {
        let rgb = md.read_rgb(&gpu);
        let f = std::io::BufWriter::new(std::fs::File::create(&out)?);
        let mut e = png::Encoder::new(f, size.0, size.1);
        e.set_color(png::ColorType::Rgb);
        e.write_header()?.write_image_data(&rgb)?;
    }
    Ok(())
}
