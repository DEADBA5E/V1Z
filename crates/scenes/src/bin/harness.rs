//! scene-harness: render every native scene headless against the stand-in
//! track, check it, and write the pictures and a page to read them on.
//!
//!   scene-harness <scenes-dir> <out-dir> [name ...]
//!
//! `scenes-dir` holds the `.wgsl` drop-ins (android/scenes); the kernel scenes
//! are compiled in. With names (`mandelbrot`, `native/sandplate`), only those
//! run. Exits 1 if any scene fails a check, 2 if this machine has no GPU the
//! harness can use.
//!
//! Each scene is played 20 s of the track at 60 frames a second, over a
//! magenta backdrop, into a 1280x720 target. The checks:
//!
//! - makes: it compiles and builds its pipelines
//! - no gpu errors: nothing it does is refused by wgpu
//! - dissolves in: its first frame leaves the frame before it showing
//! - covers the frame: once in, none of the backdrop shows through
//! - not blank: the picture has more in it than one flat color
//! - moves: two seconds on, the picture has changed
//! - wraps clean (endless zooms): the end of a zoom period is its start
//! - fast enough: its cost is inside the tolerance below
//!
//! The cost is measured two ways. CPU: the mean time inside the scene's own
//! `frame` call. GPU: a burst of frames submitted and waited for, less the
//! CPU's share. No machine running this is the phone, so the GPU's cost is
//! judged against a yardstick drawn on the same machine in the same run: the
//! `mandelbrot-three` drop-in as it was measured (yardstick.wgsl), which holds 60 frames a second on the Pixel 10a
//! with the whole show phase at 4.1 ms. A scene may cost `GPU_TIMES` the
//! yardstick; its `frame` call may take `CPU_MS` of the reference CPU, scaled
//! to this one by a fixed piece of arithmetic timed here.
//!
//! and two notes that never fail it: how much of the frame the picture's
//! detail spans, and whether the music changes it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use scenes::{FORMAT, Frame, Info, Native, Wgsl, track};

const W: u32 = 1280;
const H: u32 = 720;
const FPS: f64 = 60.0;
const SECONDS: f64 = 20.0;
/// The show's clock when the scene loads: never 0 on the droid either.
const START: f64 = 100.0;
/// The moments kept as pictures, in seconds since the scene loaded.
const SHOTS: [f64; 5] = [0.0, 4.0, 10.0, 12.0, 20.0];
const BACKDROP: [u8; 3] = [255, 0, 255];
/// The yardstick: a drop-in measured on the Pixel 10a (60 fps, show phase
/// 4.1 ms of the 16.6 a frame has, MilkDrop's own frame included).
const YARDSTICK: &str = include_str!("yardstick.wgsl");
/// How many times the yardstick's GPU cost a scene may cost.
const GPU_TIMES: f64 = 1.5;
/// How long a scene's `frame` call may take on the CPU, in ms, on the machine
/// the limit was set on (an Apple M1 Max, where the sand plate's 90,000 grains
/// take 0.5 and are about 4 ms on a warm Pixel 10a). Any other machine's limit
/// is this scaled by how long `cpu_yardstick` takes there against `CPU_REF`.
const CPU_MS: f64 = 1.0;
/// `cpu_yardstick` on that machine, in ms.
const CPU_REF: f64 = 1.66;
/// Frames a scene is tried for before it is played through, and how many
/// times over the whole allowance stops it there.
const PROBE: usize = 12;
const WAY_OVER: f64 = 4.0;
/// Frames in the burst the GPU's cost is measured over.
const BURST: usize = 240;
const ACCENTS: [[f32; 3]; 3] = [[0.93, 0.2, 0.45], [0.2, 0.75, 0.85], [0.98, 0.8, 0.3]];

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
    /// The renderer is the CPU itself (lavapipe): a scene's own CPU time
    /// cannot be told from the drawing's, so it is not judged here.
    software: bool,
    errors: Arc<Mutex<Vec<String>>>,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::default();
    let mut adapter = None;
    for fallback in [false, true] {
        let found = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: fallback,
            compatible_surface: None,
            ..Default::default()
        }));
        if let Ok(a) = found {
            adapter = Some(a);
            break;
        }
    }
    let adapter = adapter?;
    let info = adapter.get_info();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    let errors = Arc::new(Mutex::new(Vec::new()));
    let sink = errors.clone();
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
        sink.lock().unwrap().push(e.to_string());
    }));
    Some(Gpu {
        device,
        queue,
        name: format!("{} ({:?})", info.name, info.backend),
        software: info.device_type == wgpu::DeviceType::Cpu,
        errors,
    })
}

/// A scene's target and the buffer its pixels are read back through.
struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    read: wgpu::Buffer,
}

impl Target {
    fn new(gpu: &Gpu) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read"),
            size: u64::from(W * H * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            texture,
            view,
            read,
        }
    }

    /// Fill the target with the backdrop: the frame before the scene.
    fn backdrop(&self, gpu: &Gpu) {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("backdrop"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1.0,
                        g: 0.0,
                        b: 1.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        gpu.queue.submit([enc.finish()]);
    }

    fn pixels(&self, gpu: &Gpu) -> Vec<u8> {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(W * 4),
                    rows_per_image: Some(H),
                },
            },
            wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([enc.finish()]);
        let slice = self.read.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        wait(gpu);
        let out = slice
            .get_mapped_range()
            .map(|view| view.to_vec())
            .unwrap_or_else(|_| vec![0; (W * H * 4) as usize]);
        self.read.unmap();
        out
    }
}

fn wait(gpu: &Gpu) {
    let _ = gpu.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
}

/// One frame of the scene at `since` seconds after it loaded.
fn frame(
    gpu: &Gpu,
    target: &Target,
    scene: &mut dyn Native,
    since: f64,
    levels: [f32; 3],
    spectrum: [f32; scene::spectrum::BINS],
) -> f64 {
    let t = START + since;
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let began = Instant::now();
    scene.frame(&mut Frame {
        device: &gpu.device,
        queue: &gpu.queue,
        enc: &mut enc,
        target: &target.view,
        info: Info {
            time: t,
            width: W,
            height: H,
        },
        beat: track::beat(t),
        levels,
        spectrum,
        accents: ACCENTS,
    });
    let cpu = began.elapsed().as_secs_f64();
    gpu.queue.submit([enc.finish()]);
    cpu
}

/// A fixed piece of arithmetic, timed: how fast this machine's CPU is, so the
/// CPU limit means the same everywhere. The best of several runs, in ms.
fn cpu_yardstick() -> f64 {
    let mut best = f64::MAX;
    for _ in 0..7 {
        let began = Instant::now();
        let mut x = 0.37f64;
        let mut sum = 0.0f64;
        for i in 0..400_000u32 {
            x = (x * 1.731 + f64::from(i & 7) * 0.125).fract();
            sum += (x * x + 0.25).sqrt();
        }
        std::hint::black_box(sum);
        best = best.min(began.elapsed().as_secs_f64() * 1000.0);
    }
    best
}

/// The GPU's cost of a frame of this scene here, in ms: a burst of frames
/// from `since` on, submitted and waited for, less the CPU's share.
fn burst(gpu: &Gpu, target: &Target, scene: &mut dyn Native, since: f64) -> f64 {
    wait(gpu);
    let began = Instant::now();
    let mut cpu = 0.0;
    for i in 0..BURST {
        let at = since + i as f64 / FPS;
        cpu += frame(
            gpu,
            target,
            scene,
            at,
            track::levels(START + at),
            track::spectrum(START + at),
        );
    }
    wait(gpu);
    ((began.elapsed().as_secs_f64() - cpu) * 1000.0 / BURST as f64).max(0.0)
}

/// Play the scene the whole track; the pictures at `SHOTS`, and the mean
/// milliseconds its `frame` call took on the CPU.
fn play(gpu: &Gpu, target: &Target, scene: &mut dyn Native, music: bool) -> (Vec<Vec<u8>>, f64) {
    target.backdrop(gpu);
    let frames = (SECONDS * FPS) as usize;
    let mut shots = Vec::new();
    let mut spent = 0.0;
    for i in 0..=frames {
        let since = i as f64 / FPS;
        let levels = if music {
            track::levels(START + since)
        } else {
            track::silence()
        };
        let spectrum = if music {
            track::spectrum(START + since)
        } else {
            scene::spectrum::silence()
        };
        spent += frame(gpu, target, scene, since, levels, spectrum);
        if i % 30 == 0 {
            wait(gpu);
        }
        if SHOTS.iter().any(|s| (s * FPS).round() as usize == i) {
            shots.push(target.pixels(gpu));
        }
    }
    (shots, spent * 1000.0 / (frames + 1) as f64)
}

fn is_backdrop(px: &[u8]) -> bool {
    (0..3).all(|i| px[i].abs_diff(BACKDROP[i]) <= 24)
}

fn luma(px: &[u8]) -> f64 {
    0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2])
}

/// The share of pixels that are still the backdrop.
fn backdrop_share(p: &[u8]) -> f64 {
    let px = p.as_chunks::<4>().0;
    px.iter().filter(|px| is_backdrop(*px)).count() as f64 / px.len() as f64
}

/// The standard deviation of the picture's brightness, 0..255.
fn spread(p: &[u8]) -> f64 {
    let px = p.as_chunks::<4>().0;
    let mean = px.iter().map(|p| luma(p)).sum::<f64>() / px.len() as f64;
    (px.iter().map(|p| (luma(p) - mean).powi(2)).sum::<f64>() / px.len() as f64).sqrt()
}

/// The share of pixels that differ between two pictures by more than `by`.
fn changed(a: &[u8], b: &[u8], by: u8) -> f64 {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    let n = a
        .iter()
        .zip(b)
        .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > by))
        .count();
    n as f64 / a.len() as f64
}

/// The share of 8x8 blocks whose mean color differs by more than `by`: what
/// the eye sees change, past the dust at a fractal's edge.
fn changed_blocks(a: &[u8], b: &[u8], by: f64) -> f64 {
    const N: usize = 8;
    let (w, h) = (W as usize / N, H as usize / N);
    let mean = |p: &[u8], bx: usize, by: usize, c: usize| {
        let mut sum = 0u32;
        for y in 0..N {
            for x in 0..N {
                sum += u32::from(p[((by * N + y) * W as usize + bx * N + x) * 4 + c]);
            }
        }
        f64::from(sum) / (N * N) as f64
    };
    let mut n = 0;
    for y in 0..h {
        for x in 0..w {
            if (0..3).any(|c| (mean(a, x, y, c) - mean(b, x, y, c)).abs() > by) {
                n += 1;
            }
        }
    }
    n as f64 / (w * h) as f64
}

/// The frame at an eighth of its size, RGB: 160x90, what the tracker's tiles show.
fn small(p: &[u8]) -> Vec<u8> {
    const N: usize = 8;
    let (w, h) = (W as usize / N, H as usize / N);
    let mut out = Vec::with_capacity(w * h * 3);
    for by in 0..h {
        for bx in 0..w {
            for c in 0..3 {
                let mut sum = 0u32;
                for y in 0..N {
                    for x in 0..N {
                        sum += u32::from(p[((by * N + y) * W as usize + bx * N + x) * 4 + c]);
                    }
                }
                out.push((sum / (N * N) as u32) as u8);
            }
        }
    }
    out
}

/// How much of the frame's width and height the picture's detail spans: the
/// box around every pixel that differs from its right or lower neighbour.
fn span(p: &[u8]) -> (f64, f64) {
    let (w, h) = (W as usize, H as usize);
    let at = |x: usize, y: usize| &p[(y * w + x) * 4..(y * w + x) * 4 + 3];
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let here = at(x, y);
            let edge = [at(x + 1, y), at(x, y + 1)]
                .iter()
                .any(|n| (0..3).any(|i| here[i].abs_diff(n[i]) > 12));
            if edge {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if x1 < x0 {
        return (0.0, 0.0);
    }
    ((x1 - x0) as f64 / w as f64, (y1 - y0) as f64 / h as f64)
}

fn save(path: &Path, pixels: &[u8]) -> anyhow::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, W, H);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(pixels)?;
    Ok(())
}

struct Check {
    name: &'static str,
    /// `None` is a note: it never fails the scene.
    pass: Option<bool>,
    said: String,
}

struct Report {
    name: String,
    kind: &'static str,
    checks: Vec<Check>,
    /// The picture at 10 s, 160x90 RGB: the scene's thumbnail.
    thumb: Option<Vec<u8>>,
    /// CPU and GPU, ms a frame here.
    ms: Option<(f64, f64)>,
    shots: Vec<String>,
}

impl Report {
    fn failed(&self) -> bool {
        self.checks.iter().any(|c| c.pass == Some(false))
    }
}

fn check(name: &'static str, pass: bool, said: String) -> Check {
    Check {
        name,
        pass: Some(pass),
        said,
    }
}

fn note(name: &'static str, said: String) -> Check {
    Check {
        name,
        pass: None,
        said,
    }
}

fn run(
    gpu: &Gpu,
    out: &Path,
    name: &str,
    source: Option<&str>,
    yard: f64,
    yardstick: &mut dyn FnMut() -> f64,
    cpu_ms: f64,
) -> Report {
    let kind = if scenes::kernel::find(name).is_some() {
        "kernel"
    } else {
        "wgsl"
    };
    let mut report = Report {
        name: name.to_owned(),
        kind,
        checks: Vec::new(),
        thumb: None,
        ms: None,
        shots: Vec::new(),
    };
    gpu.errors.lock().unwrap().clear();
    let mut scene = match scenes::open(&gpu.device, name, source, FORMAT) {
        Ok(scene) => scene,
        Err(e) => {
            report.checks.push(check("makes", false, format!("{e:#}")));
            return report;
        }
    };
    report.checks.push(check("makes", true, String::new()));

    let target = Target::new(gpu);
    // a scene far outside the tolerance is not played through: it would take
    // minutes, and it has already failed
    {
        target.backdrop(gpu);
        wait(gpu);
        let began = Instant::now();
        for i in 0..PROBE {
            frame(
                gpu,
                &target,
                scene.as_mut(),
                i as f64 / FPS,
                track::levels(START),
                track::spectrum(START),
            );
        }
        wait(gpu);
        let each = began.elapsed().as_secs_f64() * 1000.0 / PROBE as f64;
        if each > WAY_OVER * (yard * GPU_TIMES + cpu_ms) {
            report.checks.push(check(
                "fast enough",
                false,
                format!(
                    "{each:.1} ms a frame here over its first {PROBE} frames, against the yardstick's {yard:.2}; not played further"
                ),
            ));
            gpu.errors.lock().unwrap().clear();
            return report;
        }
        let Ok(fresh) = scenes::open(&gpu.device, name, source, FORMAT) else {
            return report;
        };
        scene = fresh;
    }
    let (shots, cpu) = play(gpu, &target, scene.as_mut(), true);
    // the yardstick again on either side of the scene's burst, the slower of
    // the two taken: on a host busy with other work both are slowed alike
    let before = yardstick();
    let gpu_ms = burst(gpu, &target, scene.as_mut(), SECONDS);
    let yard = before.max(yardstick());
    report.ms = Some((cpu, gpu_ms));
    let errors = std::mem::take(&mut *gpu.errors.lock().unwrap());
    report.checks.push(check(
        "no gpu errors",
        errors.is_empty(),
        errors.first().cloned().unwrap_or_default(),
    ));
    let short = name.trim_start_matches("native/");
    for (shot, since) in shots.iter().zip(SHOTS) {
        let file = format!("{short}-t{since:02.0}.png");
        if let Err(e) = save(&out.join(&file), shot) {
            eprintln!("{file}: {e:#}");
        }
        report.shots.push(file);
    }
    let (first, at10, at12) = (&shots[0], &shots[2], &shots[3]);

    let under = backdrop_share(first);
    report.checks.push(check(
        "dissolves in",
        under > 0.9,
        format!(
            "{:.0}% of the first frame is still the frame before",
            under * 100.0
        ),
    ));
    report.thumb = Some(small(at10));
    let through = backdrop_share(at10);
    report.checks.push(check(
        "covers the frame",
        through < 0.001,
        format!("{:.2}% of the backdrop shows at 10 s", through * 100.0),
    ));
    let flat = spread(at10);
    report.checks.push(check(
        "not blank",
        flat > 3.0,
        format!("brightness spread {flat:.1} of 255"),
    ));
    let moved = changed(at10, at12, 8);
    report.checks.push(check(
        "moves",
        moved > 0.005,
        format!("{:.1}% of the picture changed in 2 s", moved * 100.0),
    ));

    // an endless zoom: the picture at the end of a period is the one at its start
    if let Some(source) = source
        && let Some(period) = scene::period(source)
        && let Ok(mut zoom) = Wgsl::compile(&gpu.device, name, source, FORMAT)
    {
        let mut ends = Vec::new();
        for depth in [0.0, period] {
            zoom.pin(depth);
            target.backdrop(gpu);
            // two frames a blend apart, so the second is fully in
            frame(
                gpu,
                &target,
                &mut zoom,
                0.0,
                track::silence(),
                scene::spectrum::silence(),
            );
            frame(
                gpu,
                &target,
                &mut zoom,
                0.0,
                track::silence(),
                scene::spectrum::silence(),
            );
            ends.push(target.pixels(gpu));
        }
        // the first pair was drawn mid-fade; draw them again fully in
        let mut again = Vec::new();
        for depth in [0.0, period] {
            zoom.pin(depth);
            frame(
                gpu,
                &target,
                &mut zoom,
                30.0,
                track::silence(),
                scene::spectrum::silence(),
            );
            again.push(target.pixels(gpu));
        }
        let off = changed_blocks(&again[0], &again[1], 16.0);
        for (pixels, end) in again.iter().zip(["start", "end"]) {
            let file = format!("{short}-wrap-{end}.png");
            let _ = save(&out.join(&file), pixels);
            report.shots.push(file);
        }
        report.checks.push(check(
            "wraps clean",
            off < 0.03,
            format!(
                "{:.2}% of the picture differs across the wrap (period {period:.3})",
                off * 100.0
            ),
        ));
    }

    report.checks.push(check(
        "fast enough",
        (gpu.software || cpu <= cpu_ms) && gpu_ms <= yard * GPU_TIMES,
        format!(
            "cpu {cpu:.2} ms {}; gpu {gpu_ms:.2} ms, {:.1}x the yardstick's {yard:.2} ({GPU_TIMES:.0}x allowed)",
            if gpu.software {
                "(not judged: the renderer here is the CPU itself)".to_owned()
            } else {
                format!("of {cpu_ms:.2} allowed here")
            },
            gpu_ms / yard.max(1e-6)
        ),
    ));

    let (sx, sy) = span(at10);
    report.checks.push(note(
        "uses the frame",
        format!(
            "detail spans {:.0}% of the width, {:.0}% of the height",
            sx * 100.0,
            sy * 100.0
        ),
    ));
    if let Ok(mut quiet) = scenes::open(&gpu.device, name, source, FORMAT) {
        let (silent, _) = play(gpu, &target, quiet.as_mut(), false);
        let heard = changed(at10, &silent[2], 8);
        report.checks.push(note(
            "hears the music",
            format!(
                "{:.0}% of the picture differs from the same scene in silence",
                heard * 100.0
            ),
        ));
    }
    gpu.errors.lock().unwrap().clear();
    report
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn json(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    )
}

fn page(gpu: &Gpu, reports: &[Report]) -> String {
    let mut out = String::from(
        "<!doctype html><meta charset=utf-8><title>scenes</title><style>body{background:#0b0d10;color:#dde;font:14px/1.45 system-ui;margin:2em}h2{margin:1.6em 0 .2em;font:600 17px ui-monospace,monospace}img{width:19%;margin:2px;border:1px solid #223}table{border-collapse:collapse}td{padding:1px 12px 1px 0;vertical-align:top}.ok{color:#7d8}.bad{color:#f66;font-weight:700}.note{color:#9ab}small{color:#789}</style><h1>native scenes</h1>",
    );
    let failed = reports.iter().filter(|r| r.failed()).count();
    let _ = write!(
        out,
        "<p>{} scenes, {} failing. Each played 20 s of the stand-in track (128 BPM, a break from 8 s to 14 s) over a magenta backdrop at {W}x{H}. Rendered on {}. A scene's GPU cost may be {GPU_TIMES:.0}x the yardstick's here (mandelbrot-three, which holds 60 fps on the Pixel 10a) and its frame call {CPU_MS:.0} ms of an M1 Max's CPU, scaled to this one.</p>",
        reports.len(),
        failed,
        esc(&gpu.name)
    );
    for r in reports {
        let _ = write!(
            out,
            "<h2 class={}>{} <small>{}{}</small></h2><table>",
            if r.failed() { "bad" } else { "ok" },
            esc(&r.name),
            r.kind,
            r.ms.map(|(c, g)| format!(", cpu {c:.2} ms, gpu {g:.2} ms a frame here"))
                .unwrap_or_default()
        );
        for c in &r.checks {
            let (class, mark) = match c.pass {
                Some(true) => ("ok", "pass"),
                Some(false) => ("bad", "FAIL"),
                None => ("note", "note"),
            };
            let _ = write!(
                out,
                "<tr><td class={class}>{mark}</td><td>{}</td><td>{}</td></tr>",
                c.name,
                esc(&c.said)
            );
        }
        out.push_str("</table>");
        for s in &r.shots {
            let _ = write!(out, "<img src=\"{s}\" title=\"{s}\">");
        }
    }
    out
}

fn record(gpu: &Gpu, reports: &[Report]) -> String {
    let mut out = format!("{{\"gpu\":{},\"scenes\":[", json(&gpu.name));
    for (i, r) in reports.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"name\":{},\"kind\":{},\"pass\":{},\"ms\":{},\"checks\":[",
            json(&r.name),
            json(r.kind),
            !r.failed(),
            r.ms.map_or("null".to_owned(), |(c, g)| format!(
                "{{\"cpu\":{c:.3},\"gpu\":{g:.3}}}"
            ))
        );
        for (j, c) in r.checks.iter().enumerate() {
            if j > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"check\":{},\"pass\":{},\"said\":{}}}",
                json(c.name),
                c.pass.map_or("null".to_owned(), |p| p.to_string()),
                json(&c.said)
            );
        }
        out.push_str("]}");
    }
    out.push_str("]}\n");
    out
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: scene-harness <scenes-dir> <out-dir> [name ...]");
        eprintln!(
            "  a scene that passes and has no <scenes-dir>/thumbs/<name>.jpg gets one written"
        );
        std::process::exit(64);
    }
    let (dir, out) = (PathBuf::from(&args[0]), PathBuf::from(&args[1]));
    let only: Vec<String> = args[2..]
        .iter()
        .map(|n| format!("native/{}", n.trim_start_matches("native/")))
        .collect();
    std::fs::create_dir_all(&out)?;

    let mut found: Vec<(String, Option<String>)> =
        scenes::kernel::names().map(|n| (n, None)).collect();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "wgsl"))
        .collect();
    files.sort();
    for file in files {
        let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
        let name = format!("native/{stem}");
        if found.iter().all(|(n, _)| *n != name) {
            found.push((name, Some(std::fs::read_to_string(&file)?)));
        }
    }
    found.sort();
    if !only.is_empty() {
        for name in &only {
            if found.iter().all(|(n, _)| n != name) {
                anyhow::bail!("no scene named {name}");
            }
        }
        found.retain(|(n, _)| only.contains(n));
    }

    let Some(gpu) = gpu() else {
        eprintln!(
            "scene-harness: no GPU here that wgpu can use (on linux, install mesa's lavapipe)"
        );
        std::process::exit(2);
    };
    eprintln!("rendering on {}", gpu.name);
    // the yardstick, drawn here first: fully in, its zoom held
    let yard_target = Target::new(&gpu);
    let mut yard_scene = Wgsl::compile(&gpu.device, "yardstick", YARDSTICK, FORMAT)?;
    yard_scene.pin(0.0);
    let mut yardstick = || burst(&gpu, &yard_target, &mut yard_scene, 40.0);
    yardstick();
    let yard = yardstick();
    let cpu_ms = CPU_MS * cpu_yardstick() / CPU_REF;
    eprintln!(
        "the yardstick costs {yard:.2} ms a frame here; a frame call may take {cpu_ms:.2} ms of this CPU"
    );
    let thumbs = dir.join("thumbs");
    let mut reports = Vec::new();
    for (name, source) in &found {
        let report = run(
            &gpu,
            &out,
            name,
            source.as_deref(),
            yard,
            &mut yardstick,
            cpu_ms,
        );
        let verdict = if report.failed() { "FAIL" } else { "ok" };
        // a scene that passes and has no thumbnail gets one
        let stem = name.trim_start_matches("native/");
        let file = thumbs.join(format!("{stem}.jpg"));
        if let (false, false, Some(rgb)) = (report.failed(), file.exists(), &report.thumb) {
            std::fs::create_dir_all(&thumbs)?;
            jpeg_encoder::Encoder::new_file(&file, 82)?.encode(
                rgb,
                (W / 8) as u16,
                (H / 8) as u16,
                jpeg_encoder::ColorType::Rgb,
            )?;
            println!("thumbnail {}", file.display());
        }
        println!(
            "{verdict:4} {name}{}",
            report
                .ms
                .map(|(c, g)| format!("  cpu {c:.2} ms, gpu {g:.2} ms"))
                .unwrap_or_default()
        );
        for c in report.checks.iter().filter(|c| c.pass != Some(true)) {
            let mark = if c.pass.is_none() { "note" } else { "FAIL" };
            println!("       {mark} {}: {}", c.name, c.said);
        }
        reports.push(report);
    }
    std::fs::write(out.join("index.html"), page(&gpu, &reports))?;
    std::fs::write(out.join("report.json"), record(&gpu, &reports))?;
    println!("{}", out.join("index.html").display());
    if reports.iter().any(Report::failed) {
        std::process::exit(1);
    }
    Ok(())
}
