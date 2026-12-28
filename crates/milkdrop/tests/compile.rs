use milkdrop::{Config, Milkdrop};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_millis(200);
const SLOW: &str = "MILKDROP_PRESET_VERSION=201
PSVERSION=3
PSVERSION_WARP=3
PSVERSION_COMP=3
[preset00]
comp_1=`shader_body {
comp_2=`float3 sum = 0;
comp_3=`float2 at = uv;
comp_4=`for (int n = 0; n < q1; n++) {
comp_5=`for (int m = 0; m < q2; m++) {
comp_6=`at = frac(at * 1.1 + sum.xy * q3);
comp_7=`sum = lerp(sum, GetPixel(at) * lum(sum), saturate(sum.zxy * q4));
comp_8=`sum += cross(sum, float3(at, q5)) * length(at - uv);
comp_9=`}
comp_10=`sum = saturate(sum * GetBlur1(frac(at)) + tex2D(sampler_noise_lq, sum.xy).xyz);
comp_11=`}
comp_12=`ret = sum;
comp_13=`}
";

const PLAIN: &str = "MILKDROP_PRESET_VERSION=201
PSVERSION=3
PSVERSION_WARP=3
PSVERSION_COMP=3
[preset00]
fDecay=0.9
";

#[test]
fn a_preset_that_compiles_too_slowly_does_not_hold_up_the_picture() {
    let Ok(gpu) = render::Gpu::headless() else {
        eprintln!("skipping: no GPU");
        return;
    };
    let dir = std::env::temp_dir().join(format!("milkdrop-compile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plain.milk"), PLAIN).unwrap();
    std::fs::write(dir.join("slow.milk"), SLOW).unwrap();
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &Config { width: 320, height: 180, patience: PATIENCE, ..Default::default() }).unwrap();
    md.load(&dir.join("plain.milk"), 0.0).unwrap();
    let start = Instant::now();
    let mut drawn = 0;
    let mut frame = |md: &mut Milkdrop| {
        std::thread::sleep(Duration::from_millis(10));
        md.frame(start.elapsed().as_secs_f64(), None).unwrap();
        drawn += 1;
    };
    frame(&mut md);
    md.load(&dir.join("slow.milk"), 1.0).unwrap();
    while md.loading() && start.elapsed() < Duration::from_secs(10) {
        frame(&mut md);
    }
    let took = start.elapsed();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((md.loading(), md.abandoned()), (false, 1), "after {took:?}: {:?}", md.messages());
    assert!(took > PATIENCE, "gave up after {took:?}");
    assert!(drawn > 10, "only {drawn} frames in {took:?}");
}
