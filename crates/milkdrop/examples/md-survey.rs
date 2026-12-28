use milkdrop::{Config, Milkdrop, Stats};
use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

const RATE: f64 = 48000.0;
const PROBE_MAX: u32 = 320;
const FINE: (usize, usize) = (64, 36);
const COARSE: (usize, usize) = (8, 6);

const USAGE: &str = "usage: md-survey -presets DIR -out survey.jsonl [-list FILE | -sample N] [-seed 1] [-size 1920x1080] [-fps 60] [-blend 2.7] [-settle 1] [-steady 6] [-audio track.s16] [-posters DIR] [-textures DIR]";

struct Args {
    presets: PathBuf,
    out: PathBuf,
    list: Option<PathBuf>,
    sample: Option<usize>,
    seed: u64,
    size: (u32, u32),
    fps: f64,
    blend: f32,
    settle: f64,
    steady: f64,
    audio: Option<PathBuf>,
    posters: Option<PathBuf>,
    textures: Option<PathBuf>,
}

fn args() -> anyhow::Result<Args> {
    let mut a = Args {
        presets: PathBuf::new(),
        out: PathBuf::new(),
        list: None,
        sample: None,
        seed: 1,
        size: (1920, 1080),
        fps: 60.0,
        blend: 2.7,
        settle: 1.0,
        steady: 6.0,
        audio: None,
        posters: None,
        textures: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or_else(|| anyhow::anyhow!("{flag} needs a value"));
        match flag.as_str() {
            "-presets" => a.presets = value()?.into(),
            "-out" => a.out = value()?.into(),
            "-list" => a.list = Some(value()?.into()),
            "-sample" => a.sample = Some(value()?.parse()?),
            "-seed" => a.seed = value()?.parse()?,
            "-fps" => a.fps = value()?.parse()?,
            "-blend" => a.blend = value()?.parse()?,
            "-settle" => a.settle = value()?.parse()?,
            "-steady" => a.steady = value()?.parse()?,
            "-audio" => a.audio = Some(value()?.into()),
            "-posters" => a.posters = Some(value()?.into()),
            "-textures" => a.textures = Some(value()?.into()),
            "-size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or_else(|| anyhow::anyhow!("-size WxH"))?;
                a.size = (w.parse()?, h.parse()?);
            }
            other => anyhow::bail!("unknown flag {other}\n{USAGE}"),
        }
    }
    anyhow::ensure!(!a.presets.as_os_str().is_empty() && !a.out.as_os_str().is_empty(), USAGE);
    Ok(a)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("milk")) {
            out.push(p);
        }
    }
}

fn shuffle<T>(v: &mut [T], seed: u64) {
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    for i in (1..v.len()).rev() {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        v.swap(i, (rng % (i as u64 + 1)) as usize);
    }
}

struct Pcm(Vec<i16>);

impl Pcm {
    fn window(&self, t: f64, n: usize) -> Option<(Vec<u8>, Vec<u8>)> {
        let frames = self.0.len() / 2;
        if frames <= n {
            return None;
        }
        let end = (t * RATE).round() as usize % (frames - n) + n;
        let byte = |s: i16| ((s >> 8) as i8) as u8;
        Some((end - n..end).map(|i| (byte(self.0[i * 2]), byte(self.0[i * 2 + 1]))).unzip())
    }
}

#[derive(Serialize, Default)]
struct Timing {
    frames: usize,
    p50: f32,
    p95: f32,
    p99: f32,
    max: f32,
    max_at: usize,
    over_16ms: usize,
    over_33ms: usize,
}

fn timing(ms: &[f32]) -> Timing {
    if ms.is_empty() {
        return Timing::default();
    }
    let mut s = ms.to_vec();
    s.sort_by(f32::total_cmp);
    let q = |p: f64| s[((s.len() - 1) as f64 * p).round() as usize];
    Timing {
        frames: s.len(),
        p50: q(0.5),
        p95: q(0.95),
        p99: q(0.99),
        max: *s.last().unwrap(),
        max_at: ms.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |m| m.0),
        over_16ms: s.iter().filter(|&&v| v > 16.7).count(),
        over_33ms: s.iter().filter(|&&v| v > 33.4).count(),
    }
}

#[derive(Serialize, Default)]
struct Counts {
    shaders: u64,
    pipelines: u64,
    prebuilt: u64,
    waits: u64,
    shader_failures: u64,
    draws_per_frame: f64,
}

fn counts(a: Stats, b: Stats, frames: usize) -> Counts {
    Counts {
        shaders: b.shaders - a.shaders,
        pipelines: b.pipelines - a.pipelines,
        prebuilt: b.prebuilt - a.prebuilt,
        waits: b.waits - a.waits,
        shader_failures: b.shader_failures - a.shader_failures,
        draws_per_frame: (b.draws - a.draws) as f64 / frames.max(1) as f64,
    }
}

#[derive(Serialize)]
struct Spike {
    at: usize,
    ms: f32,
    cpu: f32,
    replay: f32,
    waits: u64,
    pipelines: u64,
}

#[derive(Serialize)]
struct Record {
    path: String,
    status: &'static str,
    error: Option<String>,
    load_ms: f32,
    first_frame_ms: f32,
    switch: Timing,
    switch_cpu: Timing,
    switch_counts: Counts,
    spikes: Vec<Spike>,
    steady: Timing,
    steady_cpu: Timing,
    steady_counts: Counts,
    visual: Option<Visual>,
    messages: Vec<String>,
}

impl Record {
    fn failed(path: String, status: &'static str, error: String) -> Self {
        Self {
            path,
            status,
            error: Some(error),
            load_ms: 0.0,
            first_frame_ms: 0.0,
            switch: Timing::default(),
            switch_cpu: Timing::default(),
            switch_counts: Counts::default(),
            spikes: vec![],
            steady: Timing::default(),
            steady_cpu: Timing::default(),
            steady_counts: Counts::default(),
            visual: None,
            messages: vec![],
        }
    }
}

fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

struct Transitions {
    ext: f32,
    dir: i8,
    recent: VecDeque<u32>,
}

impl Transitions {
    fn new(v: f32) -> Self {
        Self { ext: v, dir: 0, recent: VecDeque::new() }
    }

    fn push(&mut self, frame: u32, v: f32, step: f32, dark: Option<f32>, window: u32) -> usize {
        let deep = |a: f32, b: f32| dark.is_none_or(|d| a.min(b) < d);
        let flip = match self.dir {
            1 if v > self.ext => {
                self.ext = v;
                None
            }
            -1 if v < self.ext => {
                self.ext = v;
                None
            }
            1 | 0 if self.ext - v >= step && deep(self.ext, v) => Some(-1),
            -1 | 0 if v - self.ext >= step && deep(self.ext, v) => Some(1),
            _ => None,
        };
        if let Some(d) = flip {
            self.dir = d;
            self.ext = v;
            self.recent.push_back(frame);
        }
        while self.recent.front().is_some_and(|&f| f + window <= frame) {
            self.recent.pop_front();
        }
        self.recent.len()
    }
}

#[derive(Serialize)]
struct Visual {
    luma_mean: f32,
    luma_p10: f32,
    luma_p90: f32,
    black_frames: f32,
    white_frames: f32,
    motion: f32,
    detail: f32,
    flash_area_max: f32,
    flash_frames: f32,
    red_area_max: f32,
    red_frames: f32,
    full_flash_hz: f32,
    trace: Vec<u8>,
}

#[derive(Default)]
struct Watch {
    cells: Vec<Transitions>,
    red: Vec<Transitions>,
    full: Option<Transitions>,
    prev: Vec<f32>,
    luma: Vec<f32>,
    black: usize,
    white: usize,
    motion: f64,
    detail: f64,
    flash_area_max: f32,
    flash_frames: usize,
    red_area_max: f32,
    red_frames: usize,
    full_max: usize,
    frames: u32,
}

impl Watch {
    fn push(&mut self, bgra: &[u8], (w, h): (usize, usize), window: u32) {
        let (fw, fh) = FINE;
        let (cw, ch) = COARSE;
        let mut gamma = vec![0.0f32; fw * fh];
        let mut fine = vec![0u32; fw * fh];
        let mut rgb = vec![[0.0f32; 3]; cw * ch];
        let mut coarse = vec![0u32; cw * ch];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let (r, g, b) = (bgra[i + 2], bgra[i + 1], bgra[i]);
                let f = (y * fh / h) * fw + x * fw / w;
                gamma[f] += (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0;
                fine[f] += 1;
                let k = (y * ch / h) * cw + x * cw / w;
                rgb[k][0] += linear(r);
                rgb[k][1] += linear(g);
                rgb[k][2] += linear(b);
                coarse[k] += 1;
            }
        }
        gamma.iter_mut().zip(&fine).for_each(|(v, &n)| *v /= n.max(1) as f32);
        rgb.iter_mut().zip(&coarse).for_each(|(c, &n)| c.iter_mut().for_each(|v| *v /= n.max(1) as f32));
        let lum: Vec<f32> = rgb.iter().map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).collect();
        let redv: Vec<f32> = rgb
            .iter()
            .map(|c| {
                let s = c[0] + c[1] + c[2];
                if s > 0.0 && c[0] / s >= 0.8 { (c[0] - c[1] - c[2]).max(0.0) * 320.0 } else { 0.0 }
            })
            .collect();
        if self.cells.is_empty() {
            self.cells = lum.iter().map(|&v| Transitions::new(v)).collect();
            self.red = redv.iter().map(|&v| Transitions::new(v)).collect();
        }
        let (f, n) = (self.frames, lum.len());
        let flashing = (0..n).filter(|&c| self.cells[c].push(f, lum[c], 0.1, Some(0.8), window) > 6).count() as f32 / n as f32;
        let red = (0..n).filter(|&c| self.red[c].push(f, redv[c], 20.0, None, window) > 6).count() as f32 / n as f32;
        self.flash_area_max = self.flash_area_max.max(flashing);
        self.red_area_max = self.red_area_max.max(red);
        self.flash_frames += (flashing >= 0.25) as usize;
        self.red_frames += (red >= 0.25) as usize;
        let mean = lum.iter().sum::<f32>() / n as f32;
        let full = self.full.get_or_insert_with(|| Transitions::new(mean));
        self.full_max = self.full_max.max(full.push(f, mean, 0.1, Some(0.8), window));
        let n = gamma.len();
        let gmean = gamma.iter().sum::<f32>() / n as f32;
        self.luma.push(gmean);
        self.black += (gmean < 0.03) as usize;
        self.white += (gamma.iter().filter(|&&v| v > 0.97).count() * 2 > n) as usize;
        self.detail += (gamma.iter().map(|v| (v - gmean).powi(2)).sum::<f32>() / n as f32).sqrt() as f64;
        if !self.prev.is_empty() {
            self.motion += (gamma.iter().zip(&self.prev).map(|(a, b)| (a - b).abs()).sum::<f32>() / n as f32) as f64;
        }
        self.prev = gamma;
        self.frames += 1;
    }

    fn finish(self) -> Visual {
        let n = self.luma.len().max(1) as f32;
        let trace = self.luma.iter().map(|v| (v * 255.0).round() as u8).collect();
        let mut sorted = self.luma.clone();
        sorted.sort_by(f32::total_cmp);
        let q = |p: f32| sorted.get(((sorted.len().max(1) - 1) as f32 * p).round() as usize).copied().unwrap_or(0.0);
        Visual {
            luma_mean: self.luma.iter().sum::<f32>() / n,
            luma_p10: q(0.1),
            luma_p90: q(0.9),
            black_frames: self.black as f32 / n,
            white_frames: self.white as f32 / n,
            motion: (self.motion / (n - 1.0).max(1.0) as f64) as f32,
            detail: (self.detail / n as f64) as f32,
            flash_area_max: self.flash_area_max,
            flash_frames: self.flash_frames as f32 / n,
            red_area_max: self.red_area_max,
            red_frames: self.red_frames as f32 / n,
            full_flash_hz: self.full_max as f32 / 2.0,
            trace,
        }
    }
}

struct Probe {
    chain: Vec<(wgpu::Texture, wgpu::TextureView, u32, u32)>,
    pipeline: wgpu::RenderPipeline,
    binds: Vec<wgpu::BindGroup>,
}

impl Probe {
    fn new(gpu: &render::Gpu, (mut w, mut h): (u32, u32)) -> Self {
        let d = &gpu.device;
        let mut chain = vec![];
        while chain.is_empty() || w > PROBE_MAX {
            (w, h) = (w.div_ceil(2), h.div_ceil(2));
            let tex = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("survey-probe"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            chain.push((tex, view, w, h));
        }
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("survey-halve"), source: wgpu::ShaderSource::Wgsl(HALVE.into()) });
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("survey-halve"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Bgra8Unorm.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let layout = pipeline.get_bind_group_layout(0);
        let binds = chain
            .windows(2)
            .map(|p| {
                d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&p[0].1) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                })
            })
            .collect();
        Self { chain, pipeline, binds }
    }

    fn size(&self) -> (u32, u32) {
        let last = self.chain.last().unwrap();
        (last.2, last.3)
    }

    fn read(&self, gpu: &render::Gpu, md: &mut Milkdrop) -> Vec<u8> {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        md.blit(&gpu.device, &mut enc, &self.chain[0].1, wgpu::TextureFormat::Bgra8Unorm);
        for (bind, dst) in self.binds.iter().zip(&self.chain[1..]) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("survey-halve"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst.1,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let (tex, _, w, h) = self.chain.last().unwrap();
        render::read_texture(gpu, enc, tex, *w, *h)
    }
}

const HALVE: &str = r#"
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return V(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}
@fragment fn fs(v: V) -> @location(0) vec4f {
    return textureSampleLevel(t, s, v.uv, 0.0);
}
"#;

struct Survey {
    gpu: render::Gpu,
    md: Milkdrop,
    probe: Probe,
    pcm: Pcm,
    fps: f64,
    t: f64,
}

impl Survey {
    fn step(&mut self) -> anyhow::Result<(f32, f32)> {
        self.t += 1.0 / self.fps;
        let audio = self.pcm.window(self.t, milkdrop::window_size());
        let t0 = Instant::now();
        self.md.frame(self.t, audio.as_ref().map(|(l, r)| (l.as_slice(), r.as_slice())))?;
        let cpu = t0.elapsed().as_secs_f32() * 1000.0;
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        Ok((cpu, t0.elapsed().as_secs_f32() * 1000.0))
    }

    fn messages(&mut self, into: &mut Vec<String>) {
        for (_, m) in self.md.messages() {
            if into.len() < 8 {
                into.push(m.chars().take(300).collect());
            }
        }
    }

    fn run(&mut self, a: &Args, preset: &Path, name: String) -> anyhow::Result<Record> {
        let mut messages = vec![];
        self.messages(&mut vec![]);
        let before = self.md.stats();
        let t0 = Instant::now();
        if let Err(e) = self.md.load(preset, a.blend) {
            return Ok(Record::failed(name, "load-failed", format!("{e:#}")));
        }
        let load_ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.messages(&mut messages);
        let (mut switch, mut switch_cpu) = (vec![], vec![]);
        let blend_frames = ((a.blend as f64 + a.settle) * self.fps).round() as usize;
        let mut spikes = vec![];
        for at in 0..blend_frames.max(1) {
            let was = self.md.stats();
            let (cpu, total) = self.step()?;
            switch.push(total);
            switch_cpu.push(cpu);
            if total > 8.0 {
                let now = self.md.stats();
                spikes.push(Spike { at, ms: total, cpu, replay: (now.replay_us - was.replay_us) as f32 / 1000.0, waits: now.waits - was.waits, pipelines: now.pipelines - was.pipelines });
            }
            self.messages(&mut messages);
        }
        let mid = self.md.stats();
        let (mut steady, mut steady_cpu) = (vec![], vec![]);
        let mut watch = Watch::default();
        let frames = (a.steady * self.fps).round() as usize;
        let window = self.fps.round() as u32;
        let mut poster = None;
        for i in 0..frames {
            let (cpu, total) = self.step()?;
            steady.push(total);
            steady_cpu.push(cpu);
            let px = self.probe.read(&self.gpu, &mut self.md);
            let (pw, ph) = self.probe.size();
            watch.push(&px, (pw as usize, ph as usize), window);
            if i == frames / 2 {
                poster = Some(px);
            }
            self.messages(&mut messages);
        }
        let after = self.md.stats();
        if let (Some(dir), Some(px)) = (&a.posters, poster)
            && let Err(e) = write_poster(&dir.join(format!("{}.png", name.replace('/', "__"))), &px, self.probe.size())
        {
            messages.push(format!("poster: {e:#}"));
        }
        Ok(Record {
            path: name,
            status: "complete",
            error: None,
            load_ms,
            first_frame_ms: switch.first().copied().unwrap_or(0.0),
            switch: timing(&switch),
            switch_cpu: timing(&switch_cpu),
            switch_counts: counts(before, mid, switch.len()),
            spikes,
            steady: timing(&steady),
            steady_cpu: timing(&steady_cpu),
            steady_counts: counts(mid, after, steady.len()),
            visual: Some(watch.finish()),
            messages,
        })
    }
}

#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    junction::create(target, link)
}

fn write_poster(file: &Path, px: &[u8], (w, h): (u32, u32)) -> anyhow::Result<()> {
    let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(file)?), w, h);
    e.set_color(png::ColorType::Rgb);
    e.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let a = args()?;
    let mut all = vec![];
    walk(&a.presets, &mut all);
    all.sort();
    let rel = |p: &Path| p.strip_prefix(&a.presets).unwrap_or(p).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    let mut todo: Vec<PathBuf> = match &a.list {
        Some(l) => std::fs::read_to_string(l)?.lines().filter(|l| !l.trim().is_empty()).map(|l| a.presets.join(l.trim())).collect(),
        None => {
            shuffle(&mut all, a.seed);
            all.truncate(a.sample.unwrap_or(all.len()));
            all
        }
    };
    let done: HashSet<String> = std::fs::read_to_string(&a.out)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()?.get("path")?.as_str().map(String::from))
        .collect();
    let current = a.out.with_extension("current");
    let mut out = std::fs::OpenOptions::new().create(true).append(true).open(&a.out)?;
    let retried = a.out.with_extension("retried");
    let mut retry = None;
    if let Ok(crashed) = std::fs::read_to_string(&current)
        && !crashed.is_empty()
        && !done.contains(&crashed)
    {
        if std::fs::read_to_string(&retried).is_ok_and(|r| r == crashed) {
            writeln!(out, "{}", serde_json::to_string(&Record::failed(crashed.clone(), "crashed", "the survey process died on this preset twice".into()))?)?;
            todo.retain(|p| rel(p) != crashed);
        } else {
            retry = Some(crashed.clone());
            if let Some(i) = todo.iter().position(|p| rel(p) == crashed) {
                let p = todo.remove(i);
                todo.insert(0, p);
            }
        }
    }
    todo.retain(|p| !done.contains(&rel(p)));
    if let Some(d) = &a.posters {
        std::fs::create_dir_all(d)?;
    }
    eprintln!("md-survey: {} presets to go, {} already done", todo.len(), done.len());
    let gpu = render::Gpu::headless()?;
    eprintln!("md-survey: {:?}", gpu.device.adapter_info());
    let textures = a.textures.clone().unwrap_or_else(|| a.presets.with_file_name("Textures"));
    let root = a.out.with_extension("root");
    std::fs::create_dir_all(&root)?;
    for (name, target) in [("data", Path::new(milkdrop::DATA_DIR).join("data")), ("textures", textures)] {
        let link = root.join(name);
        let _ = std::fs::remove_file(&link).or_else(|_| std::fs::remove_dir(&link));
        link_dir(&std::path::absolute(target)?, &link)?;
    }
    let cfg = Config { root, preset_dir: Some(a.presets.clone()), width: a.size.0, height: a.size.1, seed: 1, fixed_fps: Some(a.fps), mesh: milkdrop::MESH };
    let md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
    let pcm = Pcm(a.audio.as_ref().map(std::fs::read).transpose()?.map(|b| b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect()).unwrap_or_default());
    let probe = Probe::new(&gpu, a.size);
    let mut s = Survey { gpu, md, probe, pcm, fps: a.fps, t: 0.0 };
    let started = Instant::now();
    for (i, p) in todo.iter().enumerate() {
        let name = rel(p);
        std::fs::write(&current, &name)?;
        if retry.as_ref() == Some(&name) {
            std::fs::write(&retried, &name)?;
        }
        let rec = s.run(&a, p, name.clone()).unwrap_or_else(|e| Record::failed(name.clone(), "render-failed", format!("{e:#}")));
        writeln!(out, "{}", serde_json::to_string(&rec)?)?;
        out.flush()?;
        eprintln!(
            "md-survey: [{}/{}] {:.0}s {} {} load {:.0} ms, steady p95 {:.1} ms",
            i + 1,
            todo.len(),
            started.elapsed().as_secs_f64(),
            rec.status,
            rec.path,
            rec.load_ms,
            rec.steady.p95
        );
    }
    std::fs::write(&current, "")?;
    Ok(())
}
