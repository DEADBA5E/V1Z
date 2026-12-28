use milkdrop::{Config, Held, Milkdrop};
use std::path::PathBuf;

const SIZE: (u32, u32) = (320, 180);

fn preset(i: usize) -> String {
    let shade = |stage: &str, k: usize| format!("{stage}_1=`shader_body\n{stage}_2=`{{\n{stage}_3=`ret = tex2D(sampler_main, uv).xyz * 0.9{k} + 0.0{k};\n{stage}_4=`}}\n");
    format!("MILKDROP_PRESET_VERSION=201\nPSVERSION=2\nPSVERSION_WARP=2\nPSVERSION_COMP=2\n[preset00]\nfDecay=0.98\n{}{}", shade("warp", i + 1), shade("comp", i + 11))
}

#[test]
fn a_preset_takes_its_shaders_with_it() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("release");
    std::fs::create_dir_all(&dir).unwrap();
    let gpu = render::Gpu::headless().unwrap();
    let cfg = Config { preset_dir: Some(dir.clone()), width: SIZE.0, height: SIZE.1, fixed_fps: Some(60.0), ..Config::default() };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg).unwrap();
    let mut held: Vec<Held> = vec![];
    let mut frame = 0;
    for i in 0..8 {
        let path = dir.join(format!("{i}.milk"));
        std::fs::write(&path, preset(i)).unwrap();
        md.load(&path, 0.1).unwrap();
        let mut settled = 0;
        while settled < 30 {
            frame += 1;
            md.frame(frame as f64 / 60.0, None).unwrap();
            settled = if md.loading() { 0 } else { settled + 1 };
        }
        held.push(md.held());
    }
    assert!(held[7].shaders > 0 && held[7].pipelines > 0, "{held:?}");
    assert_eq!(held[3], held[7], "{held:?}");
}
