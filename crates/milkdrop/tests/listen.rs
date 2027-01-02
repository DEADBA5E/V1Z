use milkdrop::{Config, Milkdrop};

#[test]
fn listening_hears_what_drawing_does_and_draws_nothing() {
    let gpu = render::Gpu::headless().unwrap();
    let cfg = Config { width: 64, height: 36, fixed_fps: Some(60.0), mesh: 16, ..Default::default() };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg).unwrap();
    for frame in 0..60 {
        md.frame(frame as f64 / 60.0, None).unwrap();
    }
    let n = milkdrop::window_size();
    let tone: Vec<u8> = (0..n).map(|i| (128.0 + 60.0 * (i as f32 * 0.2).sin()) as u8).collect();
    let silence = vec![128u8; n];
    let at = |frame: u32| 1.0 + f64::from(frame) / 60.0;
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.15 * b.abs().max(0.1));
    for frame in 0..1500 {
        md.frame(at(frame), Some((&tone, &tone))).unwrap();
    }
    let (drawn, (wave, spectrum), levels) = (md.read_rgb(&gpu), md.sound(), md.levels());
    md.listen(at(1500), Some((&silence, &silence)));
    assert!(md.sound().1 != spectrum, "it did not hear the silence");
    assert!(md.levels().iter().all(|l| *l < 0.5), "{:?} in silence", md.levels());
    for frame in 1501..1620 {
        md.listen(at(frame), Some((&tone, &tone)));
    }
    assert!(md.sound().1 == spectrum, "another spectrum");
    let lit = |w: &[f32; 576]| w.iter().filter(|v| **v != 0.0).count();
    assert!(lit(&md.sound().0).abs_diff(lit(&wave)) < 64, "the wave is not aligned as drawing aligns it");
    assert!(close(md.levels(), levels), "{:?} is not near {levels:?}", md.levels());
    assert!(md.read_rgb(&gpu) == drawn, "listening drew something");
    md.frame(at(1620), Some((&tone, &tone))).unwrap();
}
