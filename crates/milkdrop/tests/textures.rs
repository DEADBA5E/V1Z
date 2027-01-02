use milkdrop::{Config, Milkdrop};

/// Thirteen textures in one shader: eight was once all the bridge had room for.
#[test]
fn a_preset_with_more_than_eight_textures_draws() {
    let samplers = ["main", "fw_main", "fc_main", "pw_main", "pc_main", "noise_lq", "noise_lq_lite", "noise_mq", "noise_hq"];
    let mut lines = vec!["shader_body {".to_owned(), "float3 sum = 0;".to_owned()];
    lines.extend(samplers.iter().map(|s| format!("sum += tex2D(sampler_{s}, uv).xyz;")));
    lines.extend((1..=3).map(|n| format!("sum += GetBlur{n}(uv);")));
    lines.extend(["sum += tex3D(sampler_noisevol_lq, uv.xyy).xyz;".to_owned(), "ret = sum * 0.1 + 0.3;".to_owned(), "}".to_owned()]);
    let comp: String = lines.iter().enumerate().map(|(i, l)| format!("comp_{}=`{l}\n", i + 1)).collect();
    let preset = format!("MILKDROP_PRESET_VERSION=201\nPSVERSION=3\nPSVERSION_WARP=3\nPSVERSION_COMP=3\n[preset00]\n{comp}");
    let dir = std::env::temp_dir().join(format!("milkdrop-textures-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("many.milk"), preset).unwrap();
    let gpu = render::Gpu::headless().unwrap();
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &Config { width: 64, height: 36, fixed_fps: Some(60.0), mesh: 16, ..Default::default() }).unwrap();
    md.load(&dir.join("many.milk"), 0.0).unwrap();
    for frame in 0..200 {
        md.frame(f64::from(frame) / 60.0, None).unwrap();
        if !md.loading() && frame > 10 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!md.loading() && md.abandoned() == 0, "{:?}", md.messages());
    let lit = md.read_rgb(&gpu);
    assert!(lit.iter().all(|v| *v > 40), "the shader did not draw: {:?}", md.messages());
}
