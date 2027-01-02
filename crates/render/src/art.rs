use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Color = [f32; 3];
type Palette = [Color; 9];

pub const PALETTES: [(&str, [u32; 4]); 6] = [
    ("neon", [0x3a0a4f, 0xff3d9a, 0x8b5cff, 0x3de0ff]),
    ("sunset", [0x4a0d1e, 0xff3d6e, 0xff8a3d, 0xffd23d]),
    ("acid", [0x002a3a, 0x00b3ff, 0x1affb2, 0xc6ff1a]),
    ("ice", [0x061a33, 0x2f6bff, 0x7fd8ff, 0xf2fbff]),
    ("ember", [0x1a0500, 0xb3170f, 0xff6a00, 0xffd9a0]),
    ("mono", [0x0b0b0f, 0x5a5a66, 0xb4b4c0, 0xffffff]),
];

/// The palettes the packs add; one wins over a built-in of its name.
static ADDED: std::sync::RwLock<Vec<(String, [u32; 4])>> = std::sync::RwLock::new(vec![]);

pub fn add_palettes(palettes: Vec<(String, [u32; 4])>) {
    *ADDED.write().unwrap() = palettes;
}

/// Every palette there is, by name.
pub fn palettes() -> Vec<(String, [u32; 4])> {
    let added = ADDED.read().unwrap().clone();
    let own = PALETTES.iter().filter(|(n, _)| added.iter().all(|(a, _)| a != n)).map(|(n, c)| ((*n).to_owned(), *c));
    own.chain(added.iter().cloned()).collect()
}

fn stops(name: &str) -> Option<[u32; 4]> {
    let added = ADDED.read().unwrap().iter().find(|(n, _)| n == name).map(|(_, c)| *c);
    added.or_else(|| PALETTES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c))
}

/// The three accents of the palette of this name, which a native scene is
/// colored with.
pub fn scene_accents(palette: &str) -> [[f32; 3]; 3] {
    let stops = stops(palette).unwrap_or(PALETTES[0].1);
    let rgb = |hex: u32| [16, 8, 0].map(|shift| ((hex >> shift) & 0xff) as f32 / 255.0);
    [rgb(stops[1]), rgb(stops[2]), rgb(stops[3])]
}

fn rgb(hex: u32) -> Color {
    [((hex >> 16) & 0xff) as f32 / 255.0, ((hex >> 8) & 0xff) as f32 / 255.0, (hex & 0xff) as f32 / 255.0]
}

pub fn named_palette(name: &str) -> Option<Palette> {
    let stops = stops(name)?.map(rgb);
    let mut out = [[0.0; 3]; 9];
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / 8.0 * 3.0;
        let k = (t as usize).min(2);
        let f = t - k as f32;
        for c in 0..3 {
            o[c] = stops[k][c] * (1.0 - f) + stops[k + 1][c] * f;
        }
    }
    Some(out)
}

pub type Accents = [Color; 3];

const NEIGHBOR: f32 = 0.08;
const DARK: f32 = 0.12;
const GRAY: f32 = 0.2;
const WARM: Color = [1.0, 0.55, 0.2];
const WHITE: Color = [1.0; 3];

fn vivid(palette: &[Color]) -> Accents {
    let mut out: Vec<Color> = vec![];
    for &c in palette {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let near = |&o: &Color| {
            let d = (hue(o) - hue(c)).abs();
            d.min(1.0 - d) < NEIGHBOR
        };
        if hi >= DARK && (hi - lo) / hi >= GRAY && !out.iter().any(near) {
            out.push(c);
        }
    }
    if out.is_empty() {
        out.extend([WHITE, WARM]);
    }
    std::array::from_fn(|i| out[i % out.len()])
}

pub fn accents(named: Option<Palette>, artwork: Option<Palette>) -> Accents {
    let palette = named.or(artwork).or_else(|| named_palette(PALETTES[0].0));
    vivid(palette.as_ref().map_or(&[], |p| p.as_slice()))
}

pub fn hex(c: Color) -> String {
    let [r, g, b] = c.map(|v| (v * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub const WARP_W: u32 = 48;
pub const WARP_H: u32 = 36;

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub opacity: f32,
    pub scale: f32,
    pub warp: f32,
    pub key: f32,
    pub screen: f32,
    pub effect: i32,
    pub grade: f32,
    pub grade_mode: i32,
    pub viz: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            scale: 0.6,
            warp: 0.8,
            key: 0.0,
            screen: 1.0,
            effect: 0,
            grade: 0.72,
            grade_mode: 0,
            viz: 1.0,
        }
    }
}

fn luma(c: Color) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn hue(c: Color) -> f32 {
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    let d = mx - mn;
    if d <= 0.0001 {
        return -1.0;
    }
    let h = if mx == c[0] {
        ((c[1] - c[2]) / d).rem_euclid(6.0)
    } else if mx == c[1] {
        (c[2] - c[0]) / d + 2.0
    } else {
        (c[0] - c[1]) / d + 4.0
    };
    (h / 6.0).fract()
}

fn distance(a: Color, b: Color) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub fn extract_palette(rgba: &[u8], w: u32, h: u32) -> Palette {
    #[derive(Default)]
    struct Cand {
        sum: Color,
        score: f64,
        count: i32,
        key: i32,
    }
    let mut bins: BTreeMap<i32, Cand> = BTreeMap::new();
    let step = ((w as f64 * h as f64 / 50000.0).sqrt() as u32).max(1);
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let i = ((y * w + x) * 4) as usize;
            let alpha = rgba[i + 3] as f32 / 255.0;
            if alpha < 16.0 / 255.0 {
                continue;
            }
            let c = [rgba[i] as f32 / 255.0 * alpha, rgba[i + 1] as f32 / 255.0 * alpha, rgba[i + 2] as f32 / 255.0 * alpha];
            let hi = c[0].max(c[1]).max(c[2]);
            let lo = c[0].min(c[1]).min(c[2]);
            let sat = if hi <= 0.0001 { 0.0 } else { (hi - lo) / hi };
            let key = (((c[0] * 15.0).round() as i32) << 8) | (((c[1] * 15.0).round() as i32) << 4) | (c[2] * 15.0).round() as i32;
            let b = bins.entry(key).or_default();
            b.key = key;
            b.count += 1;
            for (sum, v) in b.sum.iter_mut().zip(c) {
                *sum += v;
            }
            b.score += 0.35 + sat as f64 * 0.45 + (1.0 - ((luma(c) - 0.5).abs() * 1.2) as f64) * 0.20;
        }
    }
    let mut ranked: Vec<Cand> = bins
        .into_values()
        .map(|mut b| {
            b.score *= b.count as f64;
            b
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap()
            .then(b.count.cmp(&a.count))
            .then(a.key.cmp(&b.key))
    });
    let mut chosen: Vec<Color> = vec![];
    for b in &ranked {
        let n = b.count as f32;
        let c = [b.sum[0] / n, b.sum[1] / n, b.sum[2] / n];
        if chosen.iter().all(|p| distance(c, *p) > 0.12) {
            chosen.push(c);
        }
        if chosen.len() == 9 {
            break;
        }
    }
    let mut out = [[0.0; 3]; 9];
    for (i, o) in out.iter_mut().enumerate() {
        *o = if chosen.is_empty() {
            let g = 0.18 + i as f32 * 0.02;
            [g, g, g]
        } else {
            chosen[i % chosen.len()]
        };
    }
    out
}

pub struct Image {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub mips: Vec<(u32, u32, Vec<u8>)>,
    pub palette: Palette,
}

impl Image {
    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }
}

pub fn load(path: &Path) -> anyhow::Result<Image> {
    decode(&std::fs::read(path)?, path)
}

pub fn decode(bytes: &[u8], path: &Path) -> anyhow::Result<Image> {
    let img = image::load_from_memory(bytes)?.to_rgba8();
    let (w, h) = img.dimensions();
    let palette = extract_palette(img.as_raw(), w, h);
    let mut premul = img.clone();
    for px in premul.pixels_mut() {
        let a = px[3] as u32;
        for k in 0..3 {
            px[k] = ((px[k] as u32 * a + 127) / 255) as u8;
        }
    }
    let mut mips = vec![(w, h, premul.as_raw().clone())];
    let mut cur = premul;
    while cur.width() > 1 || cur.height() > 1 {
        let nw = (cur.width() / 2).max(1);
        let nh = (cur.height() / 2).max(1);
        cur = image::imageops::resize(&cur, nw, nh, image::imageops::FilterType::Triangle);
        mips.push((nw, nh, cur.as_raw().clone()));
    }
    Ok(Image {
        path: path.to_path_buf(),
        width: w,
        height: h,
        mips,
        palette,
    })
}

#[derive(Default)]
pub struct State {
    pub current: Palette,
    from: Palette,
    to: Palette,
    blend: f32,
    pub active: f32,
    has_palette: bool,
    artwork: Option<Palette>,
    named: Option<Palette>,
    pub image_blend: f32,
    pub presence: f32,
    pub has_art: bool,
    pub aspect: f32,
    requested: i32,
    pub visible: i32,
    pub effect_blend: f32,
    pub effect_a: f32,
    pub effect_b: f32,
    pub spin: f32,
    pub bounce: f32,
    pub bounce_blend: f32,
}

impl State {
    pub fn new() -> Self {
        let g = [[0.5; 3]; 9];
        Self {
            current: g,
            from: g,
            to: g,
            blend: 1.0,
            image_blend: 1.0,
            aspect: 1.0,
            ..Default::default()
        }
    }

    pub fn set_artwork(&mut self, palette: Palette, aspect: f32, had_prev: bool) {
        self.artwork = Some(palette);
        if self.named.is_none() {
            self.retarget(palette);
        }
        self.aspect = aspect;
        self.image_blend = if had_prev { 0.0 } else { 1.0 };
        self.has_art = true;
    }

    pub fn accents(&self) -> Accents {
        accents(self.named, self.artwork)
    }

    pub fn set_named(&mut self, palette: Option<Palette>) {
        self.named = palette;
        match palette.or(self.artwork) {
            Some(p) => self.retarget(p),
            None => self.has_palette = false,
        }
    }

    fn retarget(&mut self, palette: Palette) {
        self.from = if self.active > 0.001 { self.current } else { palette };
        self.to = palette;
        self.blend = 0.0;
        self.has_palette = true;
    }

    pub fn advance(&mut self, dt: f32, look: &Look) {
        self.blend = (self.blend + dt / 2.0).min(1.0);
        let t = self.blend * self.blend * (3.0 - 2.0 * self.blend);
        for i in 0..9 {
            for k in 0..3 {
                self.current[i][k] = self.from[i][k] + (self.to[i][k] - self.from[i][k]) * t;
            }
        }
        let target = if self.has_palette { 1.0 } else { 0.0 };
        let step = dt / 1.5;
        self.active = if target > self.active { (self.active + step).min(target) } else { (self.active - step).max(target) };
        self.image_blend = (self.image_blend + dt * 4.0).min(1.0);
        self.presence += ((if self.has_art { 1.0 } else { 0.0 }) - self.presence) * (dt * 8.0).min(1.0);

        let effect = look.effect.clamp(0, 5);
        if effect != self.requested {
            if effect != 0 {
                if self.requested != 0 {
                    self.effect_blend = 0.0;
                }
                self.visible = effect;
            }
            self.requested = effect;
        }
        let target = if effect == 0 { 0.0 } else { 1.0 };
        self.effect_blend += (target - self.effect_blend) * (dt * 7.5).min(1.0);
        if (target - self.effect_blend).abs() < 0.001 {
            self.effect_blend = target;
        }
        if effect == 0 && self.effect_blend == 0.0 {
            self.visible = 0;
        }
        if effect != 0 {
            self.effect_a = 0.5;
            self.effect_b = if effect == 1 { 1.0 } else { 0.5 };
        }
        if self.visible == 1 {
            self.spin = (self.spin + dt * (0.05 + 0.5 * 1.15)) % std::f32::consts::TAU;
        }
        if self.visible == 3 {
            self.bounce = (self.bounce + dt * (0.05 + 0.5 * 0.95)) % 1000.0;
        }
        self.bounce_blend += ((if self.visible == 3 { 1.0 } else { 0.0 }) - self.bounce_blend) * (dt * 2.5).min(1.0);
    }

    pub fn idle(&self) -> bool {
        !self.has_art && !self.has_palette && self.active == 0.0
    }

    pub fn uniforms(&self, look: &Look, w: f32, h: f32, time: f32, art_lod: f32, repeat: bool) -> [f32; 100] {
        let mut u = [0.0f32; 100];
        for i in 0..9 {
            let c = self.current[i];
            u[i * 4..i * 4 + 3].copy_from_slice(&c);
            let hi = c[0].max(c[1]).max(c[2]);
            let lo = c[0].min(c[1]).min(c[2]);
            u[36 + i * 4] = luma(c);
            u[36 + i * 4 + 1] = hue(c);
            u[36 + i * 4 + 2] = (hi - lo) / hi.max(0.0001);
        }
        let b = 72;
        let vals = [
            w,
            h,
            time % 3600.0,
            self.aspect,
            self.image_blend,
            self.presence,
            look.opacity,
            look.scale,
            look.warp,
            look.key,
            look.screen,
            look.grade * self.active,
            self.effect_blend,
            self.effect_a,
            self.effect_b,
            self.spin,
            self.bounce,
            self.bounce_blend,
            16.0 * h / 1080.0,
            h / 1080.0,
            look.grade_mode as f32,
            self.visible as f32,
            if repeat { 1.0 } else { 0.0 },
            art_lod,
            look.viz.clamp(0.0, 1.0),
        ];
        u[b..b + vals.len()].copy_from_slice(&vals);
        u
    }
}

pub fn resample_warp(src: &[[f32; 2]], w: u32, h: u32, out: &mut Vec<[f32; 2]>) {
    out.clear();
    if w < 2 || h < 2 || src.len() < (w * h) as usize {
        out.resize((WARP_W * WARP_H) as usize, [0.0; 2]);
        return;
    }
    let at = |x: u32, y: u32| src[(y * w + x) as usize];
    for gy in 0..WARP_H {
        for gx in 0..WARP_W {
            let fx = (gx as f32 + 0.5) / WARP_W as f32 * (w - 1) as f32;
            let fy = (gy as f32 + 0.5) / WARP_H as f32 * (h - 1) as f32;
            let (x0, y0) = (fx as u32, fy as u32);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (dx, dy) = (fx - x0 as f32, fy - y0 as f32);
            let v = |k: usize| at(x0, y0)[k] * (1.0 - dx) * (1.0 - dy) + at(x1, y0)[k] * dx * (1.0 - dy) + at(x0, y1)[k] * (1.0 - dx) * dy + at(x1, y1)[k] * dx * dy;
            out.push([v(0), v(1)]);
        }
    }
}

fn f16(v: f32) -> u16 {
    half::f16::from_f32(v).to_bits()
}

pub struct ArtLayer {
    pub pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    warp_tex: wgpu::Texture,
    sampler: wgpu::Sampler,
    scene_view: wgpu::TextureView,
    table: Option<Table>,
    empty: wgpu::Texture,
    images: Vec<Image>,
    idx: Option<usize>,
    external: Option<(PathBuf, u32)>,
    art_tex: Option<wgpu::Texture>,
    prev_tex: Option<wgpu::Texture>,
    pub bind: wgpu::BindGroup,
    state: State,
    warp: Vec<[f32; 2]>,
    scratch: Vec<[f32; 2]>,
    mesh_rms: f32,
    source: WarpSource,
}

const MAX_WARP_RMS: f32 = 0.04;
const MESH_ALIVE: f32 = 0.002;
const MESH_TARGET: f32 = 0.02;
const MAX_GAIN: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpSource {
    Mesh,
    Limited,
    Fallback,
}

impl WarpSource {
    pub fn name(self) -> &'static str {
        match self {
            WarpSource::Mesh => "mesh",
            WarpSource::Limited => "mesh (limited)",
            WarpSource::Fallback => "fallback",
        }
    }
}

pub fn synthetic_warp(t: f32, bass: f32, aspect: f32, out: &mut Vec<[f32; 2]>) {
    let pulse = (bass - 1.0).clamp(0.0, 1.5);
    let zoom = 1.0 + 0.07 * (t * 0.41).sin() + 0.03 * (t * 1.3).sin() + 0.04 * pulse;
    let zoomexp = 1.0 + 0.3 * (t * 0.2).sin();
    let rot = 0.07 * (t * 0.23).sin() + 0.02 * (t * 0.9).cos();
    let warp = 5.0 + 3.0 * (t * 0.17).sin() + 3.0 * pulse;
    let (cx, cy) = (0.5 + 0.05 * (t * 0.13).sin(), 0.5 + 0.05 * (t * 0.11).cos());
    let (dx, dy) = (0.015 * (t * 0.31).sin(), 0.012 * (t * 0.27).cos());
    let f = [
        11.68 + 4.0 * (t * 1.413 + 10.0).cos(),
        8.77 + 3.0 * (t * 1.113 + 7.0).cos(),
        10.54 + 3.0 * (t * 1.233 + 3.0).cos(),
        11.49 + 4.0 * (t * 0.933 + 5.0).cos(),
    ];
    let (ax, ay) = if aspect >= 1.0 { (1.0 / aspect, 1.0) } else { (1.0, aspect) };
    let (sr, cr) = rot.sin_cos();
    let w = warp * 0.0035;
    out.clear();
    for gy in 0..WARP_H {
        for gx in 0..WARP_W {
            let u0 = (gx as f32 + 0.5) / WARP_W as f32;
            let v0 = (gy as f32 + 0.5) / WARP_H as f32;
            let (x, y) = (u0 * 2.0 - 1.0, v0 * 2.0 - 1.0);
            let rad = ((x * x + y * y).sqrt() / std::f32::consts::SQRT_2).min(1.0);
            let zoom2 = zoom.powf(zoomexp.powf(rad * 2.0 - 1.0));
            let mut u = (x * 0.5 * ax + 0.5 - cx) / zoom2 + cx;
            let mut v = (y * 0.5 * ay + 0.5 - cy) / zoom2 + cy;
            let (u2, v2) = (u - cx, v - cy);
            u = u2 * cr - v2 * sr + cx;
            v = u2 * sr + v2 * cr + cy;
            u += w * (t * 0.333 + x * f[0] - y * f[3]).sin();
            v += w * (t * 0.375 - (x * f[2] + y * f[1])).cos();
            u += w * (t * 0.753 - (x * f[1] - y * f[2])).cos();
            v += w * (t * 0.825 + x * f[0] + y * f[3]).sin();
            u = (u - dx - 0.5) / ax + 0.5;
            v = (v - dy - 0.5) / ay + 0.5;
            out.push([u - u0, v - v0]);
        }
    }
}
const MAX_WARP: f32 = 0.08;
const WARP_SMOOTHING: f32 = 0.25;

fn art_texture(device: &wgpu::Device, queue: &wgpu::Queue, img: &Image) -> wgpu::Texture {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("artwork"),
        size: crate::extent(img.width, img.height),
        mip_level_count: img.mips.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, (w, h, data)) in img.mips.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
            crate::extent(*w, *h),
        );
    }
    tex
}

const PALETTE_UNIFORMS: usize = 72;
const GRADE_UNIFORM: usize = 83;
const GRADE_MODE_UNIFORM: usize = 92;

struct Table {
    bind: wgpu::BindGroup,
    drawn: Vec<f32>,
    flat: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    view: wgpu::TextureView,
    wanted: Vec<f32>,
}

impl Table {
    const STEPS: u32 = 16;

    fn new(device: &wgpu::Device, entry: &wgpu::BindGroupLayoutEntry, uniform: &wgpu::Buffer, source: &str, flat: wgpu::RenderPipeline) -> Self {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("grade"), entries: &[*entry] });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grade"),
            size: crate::extent(Self::STEPS * Self::STEPS, Self::STEPS),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            bind: device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("grade"), layout: &layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }] }),
            drawn: vec![],
            flat,
            pipeline: crate::fullscreen_pipeline(device, &layout, source, "fs_table", format, None),
            view: texture.create_view(&Default::default()),
            wanted: vec![],
        }
    }
}

impl ArtLayer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, scene_view: wgpu::TextureView, grade_table: bool) -> Self {
        let tex_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let mut entries = vec![
            uniform_entry,
            tex_entry(1),
            tex_entry(2),
            tex_entry(3),
            tex_entry(4),
            wgpu::BindGroupLayoutEntry { binding: 5, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ];
        if grade_table {
            entries.push(tex_entry(6));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("art"), entries: &entries });
        let source = if grade_table { concat!(include_str!("art.wgsl"), include_str!("grade_table.wgsl")) } else { concat!(include_str!("art.wgsl"), include_str!("grade.wgsl")) };
        let pipeline = crate::fullscreen_pipeline(device, &layout, source, "fs", format, None);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("art"), size: 400, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let table = grade_table.then(|| Table::new(device, &uniform_entry, &uniform, source, crate::fullscreen_pipeline(device, &layout, source, "fs_flat", format, None)));
        let warp_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("warp"),
            size: crate::extent(WARP_W, WARP_H),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let empty = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("art-empty"),
            size: crate::extent(1, 1),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(empty.as_image_copy(), &[0; 4], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None }, crate::extent(1, 1));
        let bind = Self::make_bind(device, &layout, &uniform, &scene_view, &empty, &empty, &warp_tex, &sampler, table.as_ref());
        let me = Self {
            pipeline,
            layout,
            uniform,
            warp_tex,
            sampler,
            scene_view,
            table,
            empty,
            images: vec![],
            idx: None,
            external: None,
            art_tex: None,
            prev_tex: None,
            bind,
            state: State::new(),
            warp: vec![[0.0; 2]; (WARP_W * WARP_H) as usize],
            scratch: vec![],
            mesh_rms: 0.0,
            source: WarpSource::Fallback,
        };
        me.upload_warp(queue);
        me
    }

    #[allow(clippy::too_many_arguments)]
    fn make_bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        scene: &wgpu::TextureView,
        art: &wgpu::Texture,
        prev: &wgpu::Texture,
        warp: &wgpu::Texture,
        sampler: &wgpu::Sampler,
        table: Option<&Table>,
    ) -> wgpu::BindGroup {
        let [art, prev, warp] = [art, prev, warp].map(|t| t.create_view(&Default::default()));
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(scene) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&art) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&prev) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&warp) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(sampler) },
        ];
        if let Some(t) = table {
            entries.push(wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&t.view) });
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("art"), layout, entries: &entries })
    }

    pub fn set_scene(&mut self, device: &wgpu::Device, scene_view: wgpu::TextureView) {
        self.scene_view = scene_view;
        self.rebind(device);
    }

    fn rebind(&mut self, device: &wgpu::Device) {
        let art = self.art_tex.as_ref().unwrap_or(&self.empty);
        let prev = self.prev_tex.as_ref().unwrap_or(art);
        self.bind = Self::make_bind(device, &self.layout, &self.uniform, &self.scene_view, art, prev, &self.warp_tex, &self.sampler, self.table.as_ref());
    }

    pub fn add(&mut self, img: Image) {
        self.images.push(img);
    }

    pub fn count(&self) -> usize {
        self.images.len()
    }

    pub fn current(&self) -> Option<&Path> {
        match &self.external {
            Some((path, _)) => Some(path),
            None => self.idx.map(|i| self.images[i].path.as_path()),
        }
    }

    pub fn next(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.images.is_empty() {
            return;
        }
        let i = match (&self.external, self.idx) {
            (Some(_), Some(i)) => i,
            (_, i) => i.map_or(0, |i| (i + 1) % self.images.len()),
        };
        self.select(device, queue, i);
    }

    pub fn show(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, path: &Path) -> bool {
        let Some(i) = self.images.iter().position(|img| img.path == path) else { return false };
        if self.idx != Some(i) || self.external.is_some() {
            self.select(device, queue, i);
        }
        true
    }

    pub fn present(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, img: &Image) {
        self.external = Some((img.path.clone(), img.height));
        self.swap(device, art_texture(device, queue, img), img.palette, img.aspect());
    }

    pub fn release(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.external.take().is_none() {
            return;
        }
        match self.idx {
            Some(i) => self.select(device, queue, i),
            None => {
                self.art_tex = None;
                self.prev_tex = None;
                self.rebind(device);
            }
        }
    }

    pub fn accents(&self) -> Accents {
        self.state.accents()
    }

    pub fn palette(&self) -> Option<Palette> {
        self.state.has_palette.then_some(self.state.current)
    }

    pub fn set_palette(&mut self, palette: Option<Palette>) {
        self.state.set_named(palette);
    }

    fn select(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, i: usize) {
        self.idx = Some(i);
        self.external = None;
        let img = &self.images[i];
        let (tex, palette, aspect) = (art_texture(device, queue, img), img.palette, img.aspect());
        self.swap(device, tex, palette, aspect);
    }

    fn swap(&mut self, device: &wgpu::Device, tex: wgpu::Texture, palette: Palette, aspect: f32) {
        if self.prev_tex.is_some() && self.state.image_blend < 0.5 {
            self.art_tex = Some(tex);
        } else {
            self.prev_tex = self.art_tex.replace(tex);
        }
        let had_prev = self.prev_tex.is_some();
        self.state.set_artwork(palette, aspect, had_prev);
        self.rebind(device);
    }

    pub fn set_warp(&mut self, queue: &wgpu::Queue, mesh: Option<(&[[f32; 2]], u32, u32)>, time: f32, bass: f32, aspect: f32) {
        let mut field = std::mem::take(&mut self.scratch);
        let mut rms = 0.0;
        let mut peak = 0.0f32;
        if let Some((offsets, w, h)) = mesh {
            resample_warp(offsets, w, h, &mut field);
            for v in field.iter_mut() {
                if !v[0].is_finite() || !v[1].is_finite() {
                    *v = [0.0; 2];
                }
                peak = peak.max((v[0] * v[0] + v[1] * v[1]).sqrt());
            }
            rms = (field.iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>() / field.len().max(1) as f32).sqrt();
        }
        self.mesh_rms += (rms - self.mesh_rms) * 0.05;
        self.source = match self.source {
            _ if mesh.is_none() => WarpSource::Fallback,
            WarpSource::Fallback if self.mesh_rms < MESH_ALIVE * 1.5 => WarpSource::Fallback,
            _ if self.mesh_rms < MESH_ALIVE => WarpSource::Fallback,
            _ if rms > MAX_WARP_RMS || peak > MAX_WARP => WarpSource::Limited,
            _ => WarpSource::Mesh,
        };
        let scale = match self.source {
            WarpSource::Fallback => {
                synthetic_warp(time, bass, aspect, &mut field);
                1.0
            }
            WarpSource::Limited => MAX_WARP_RMS / rms.max(MAX_WARP_RMS),
            WarpSource::Mesh => (MESH_TARGET / rms.max(1e-6)).clamp(1.0, MAX_GAIN),
        };
        for (out, v) in self.warp.iter_mut().zip(&field) {
            let len = (v[0] * v[0] + v[1] * v[1]).sqrt() * scale;
            let s = if len > MAX_WARP { scale * MAX_WARP / len } else { scale };
            out[0] += (v[0] * s - out[0]) * WARP_SMOOTHING;
            out[1] += (v[1] * s - out[1]) * WARP_SMOOTHING;
        }
        self.scratch = field;
        self.upload_warp(queue);
    }

    pub fn idle(&self) -> bool {
        self.state.idle()
    }

    pub fn flat(&self, look: &Look) -> Option<&wgpu::RenderPipeline> {
        self.table.as_ref().filter(|_| look.opacity <= 0.001).map(|t| &t.flat)
    }

    pub fn draw_table(&mut self, enc: &mut wgpu::CommandEncoder) {
        if let Some(t) = self.table.as_mut().filter(|t| t.drawn != t.wanted) {
            crate::pass::draw(enc, &t.view, wgpu::LoadOp::Clear(wgpu::Color::BLACK), &t.pipeline, &t.bind, None);
            t.drawn.clone_from(&t.wanted);
        }
    }

    pub fn warp_source(&self) -> WarpSource {
        self.source
    }

    fn upload_warp(&self, queue: &wgpu::Queue) {
        let bytes: Vec<u8> = self.warp.iter().flat_map(|uv| [f16(uv[0]), f16(uv[1])]).flat_map(|v| v.to_le_bytes()).collect();
        queue.write_texture(
            self.warp_tex.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(WARP_W * 4), rows_per_image: None },
            crate::extent(WARP_W, WARP_H),
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, look: &Look, dt: f32, time: f32, w: f32, h: f32) {
        self.state.advance(dt, look);
        if self.state.image_blend >= 1.0 && self.prev_tex.is_some() {
            self.prev_tex = None;
            self.rebind(device);
        }
        let img_h = match &self.external {
            Some((_, h)) => *h as f32,
            None => self.idx.map(|i| self.images[i].height as f32).unwrap_or(1.0),
        };
        let on_screen = (0.38 + (1.25 - 0.38) * look.scale.clamp(0.0, 1.0)) * h;
        let lod = (img_h / on_screen.max(1.0)).log2().max(0.0);
        let u = self.state.uniforms(look, w, h, time, lod, false);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
        if let Some(t) = &mut self.table {
            t.wanted.clear();
            t.wanted.extend_from_slice(&u[..PALETTE_UNIFORMS]);
            t.wanted.extend([u[GRADE_UNIFORM], u[GRADE_MODE_UNIFORM]]);
        }
    }
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn a_packs_palette_is_named_like_the_rest() {
        add_palettes(vec![("brand".into(), [0, 0xff0000, 0x00ff00, 0x0000ff])]);
        assert_eq!(scene_accents("brand"), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert!(named_palette("brand").is_some());
        assert_eq!(palettes().len(), PALETTES.len() + 1);
        add_palettes(vec![]);
        assert!(named_palette("brand").is_none());
    }

    #[test]
    fn named_palettes() {
        for (name, stops) in PALETTES {
            let p = named_palette(name).unwrap();
            assert_eq!(p[0], rgb(stops[0]), "{name} starts at its darkest stop");
            assert_eq!(p[8], rgb(stops[3]), "{name} ends at its brightest stop");
        }
        assert!(named_palette("").is_none());
        assert!(named_palette("artwork").is_none());
    }

    #[test]
    fn accents_are_distinct_and_vivid() {
        let (gray, black, orange, blue) = ([0.5, 0.5, 0.52], [0.05, 0.0, 0.0], [0.6, 0.2, 0.1], [0.1, 0.2, 0.7]);
        for (name, palette, want) in [
            ("repeats when there are only two", vec![gray, black, orange, [0.62, 0.2, 0.12], blue], [orange, blue, orange]),
            ("a gray cover is white and warm", vec![[0.3; 3], [0.8; 3]], [WHITE, WARM, WHITE]),
            ("no colors", vec![], [WHITE, WARM, WHITE]),
        ] {
            assert_eq!(vivid(&palette), want, "{name}");
        }
    }

    #[test]
    fn named_palette_wins_over_artwork() {
        let art = [[0.2; 3]; 9];
        let neon = named_palette("neon").unwrap();
        for (name, named, artwork, want) in [
            ("named only", Some(neon), None, Some(neon)),
            ("artwork only", None, Some(art), Some(art)),
            ("named over artwork", Some(neon), Some(art), Some(neon)),
            ("neither", None, None, None),
        ] {
            let mut s = State::new();
            if let Some(a) = artwork {
                s.set_artwork(a, 1.0, false);
            }
            s.set_named(named);
            assert_eq!(s.has_palette, want.is_some(), "{name}");
            if let Some(w) = want {
                assert_eq!(s.to, w, "{name}");
            }
        }
    }
}
