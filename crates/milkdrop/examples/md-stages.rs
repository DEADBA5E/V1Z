use milkdrop::{Config, Milkdrop, Tap};
use std::path::PathBuf;

const RATE: f64 = 48000.0;

struct Pcm(Vec<i16>);

impl Pcm {
    fn window(&self, t: f64, n: usize) -> (Vec<u8>, Vec<u8>) {
        let end = (t * RATE).round() as i64;
        let at = |i: i64, c: usize| if i < 0 { 0 } else { self.0.get(i as usize * 2 + c).copied().unwrap_or(0) };
        let byte = |s: i16| ((s >> 8) as i8) as u8;
        (0..n as i64).map(|i| end - n as i64 + i).map(|i| (byte(at(i, 0)), byte(at(i, 1)))).unzip()
    }
}

fn main() -> anyhow::Result<()> {
    let (mut preset, mut audio, mut out) = (None, None, None);
    let (mut start, mut frames, mut fps, mut size, mut probe) = (0.0f64, 240u32, 20.0f64, (640u32, 360u32), false);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| anyhow::anyhow!("{flag} needs a value"));
        match flag.as_str() {
            "-preset" => preset = Some(PathBuf::from(value()?)),
            "-audio" => audio = Some(PathBuf::from(value()?)),
            "-out" => out = Some(PathBuf::from(value()?)),
            "-start" => start = value()?.parse()?,
            "-frames" => frames = value()?.parse()?,
            "-fps" => fps = value()?.parse()?,
            "-size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or_else(|| anyhow::anyhow!("-size WxH"))?;
                size = (w.parse()?, h.parse()?);
            }
            "-probe" => probe = true,
            other => anyhow::bail!("unknown flag {other}"),
        }
    }
    let usage = "usage: md-stages -preset FILE.milk -audio FILE.s16 [-start 0] [-frames 240] [-fps 20] [-size 640x360] -out DIR";
    let preset = preset.ok_or_else(|| anyhow::anyhow!(usage))?;
    let pcm = Pcm(audio.map(std::fs::read).transpose()?.map(|b| b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect()).unwrap_or_default());
    let gpu = render::Gpu::headless()?;
    let cfg = Config { preset_dir: preset.parent().map(|p| p.to_path_buf()), width: size.0, height: size.1, fixed_fps: Some(fps), ..Default::default() };
    let mut md = Milkdrop::new(&gpu.device, &gpu.queue, &cfg)?;
    md.load(&preset, 0.0)?;
    let warmup = (start * fps).round() as u32;
    let mut sheet = Sheet::new(size.0, size.1);
    let mut field = vec![];
    for frame in 0..warmup + frames {
        let t = (frame + 1) as f64 / fps;
        let (l, r) = pcm.window(t, milkdrop::window_size());
        md.tap(frame >= warmup);
        md.frame(t, Some((&l, &r)))?;
        for (fatal, m) in md.messages() {
            eprintln!("md-stages: {}: {m}", if fatal { "error" } else { "warning" });
        }
        if frame < warmup {
            continue;
        }
        let taps = runs(md.taps());
        if probe {
            println!("{frame}: {}", taps.iter().map(|t| format!("{}:{}x{}", t.target, t.width, t.height)).collect::<Vec<_>>().join(" "));
            continue;
        }
        let read = |t: &Tap| Image { w: t.width, h: t.height, bgra: render::read_texture(&gpu, gpu.device.create_command_encoder(&Default::default()), &t.tex, t.width, t.height) };
        let stages = Stages::find(&taps).ok_or_else(|| anyhow::anyhow!("frame {frame}: unexpected passes {:?}", taps.iter().map(|t| (t.target, t.width)).collect::<Vec<_>>()))?;
        let (wave, spectrum) = md.sound();
        let (gw, gh) = md.warp(&mut field);
        sheet.frame(
            Frame {
                warped: read(stages.warped),
                blurs: stages.blurs.iter().map(|t| read(t)).collect(),
                drawn: read(stages.drawn),
                screen: read(stages.screen),
                levels: md.levels(),
                wave,
                spectrum,
                field: (gw, gh, &field),
            },
            &out.clone().ok_or_else(|| anyhow::anyhow!(usage))?.join(format!("{:04}.png", frame - warmup)),
        )?;
    }
    Ok(())
}

fn runs(taps: Vec<Tap>) -> Vec<Tap> {
    let mut out: Vec<Tap> = vec![];
    for t in taps {
        match out.last_mut() {
            Some(last) if last.target == t.target => *last = t,
            _ => out.push(t),
        }
    }
    out
}

struct Stages<'a> {
    warped: &'a Tap,
    blurs: Vec<&'a Tap>,
    drawn: &'a Tap,
    screen: &'a Tap,
}

impl<'a> Stages<'a> {
    fn find(taps: &'a [Tap]) -> Option<Self> {
        let screen = taps.last()?;
        let small: Vec<usize> = (0..taps.len()).filter(|&i| taps[i].width < screen.width).collect();
        let (&first, &last) = (small.first()?, small.last()?);
        let warped = &taps[first.checked_sub(1)?];
        let drawn = taps[last + 1..taps.len() - 1].iter().rfind(|t| t.target == warped.target)?;
        let blur: Vec<&Tap> = small.iter().map(|&i| &taps[i]).collect();
        Some(Self { warped, blurs: blur.into_iter().skip(1).step_by(2).collect(), drawn, screen })
    }
}

#[derive(Clone)]
struct Image {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

impl Image {
    fn sample(&self, u: f32, v: f32) -> [f32; 3] {
        let x = (u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let (x0, y0) = (x.floor() as u32, y.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let px = |x: u32, y: u32| {
            let i = ((y * self.w + x) * 4) as usize;
            [self.bgra[i + 2] as f32, self.bgra[i + 1] as f32, self.bgra[i] as f32]
        };
        let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
        std::array::from_fn(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    }
}

struct Frame<'a> {
    warped: Image,
    blurs: Vec<Image>,
    drawn: Image,
    screen: Image,
    levels: [f32; 3],
    wave: [f32; 576],
    spectrum: [f32; 512],
    field: (u32, u32, &'a [[f32; 2]]),
}

const LABEL: u32 = 44;
const SCALE: u32 = 4;

struct Sheet {
    tw: u32,
    th: u32,
    rgb: Vec<u8>,
    last: Option<Image>,
    reach: f32,
    loudness: f32,
}

impl Sheet {
    fn new(tw: u32, th: u32) -> Self {
        Self { tw, th, rgb: vec![], last: None, reach: 0.0, loudness: 0.0 }
    }

    fn width(&self) -> u32 {
        self.tw * 3
    }

    fn height(&self) -> u32 {
        (self.th + LABEL) * 2
    }

    fn frame(&mut self, f: Frame, path: &std::path::Path) -> anyhow::Result<()> {
        self.rgb = vec![12; (self.width() * self.height() * 3) as usize];
        self.audio(0, &f);
        let last = self.last.replace(f.drawn.clone()).unwrap_or_else(|| f.drawn.clone());
        self.tile(1, "2 LAST FRAME + WARP MESH", |u, v| last.sample(u, v));
        self.mesh(1, f.field);
        self.tile(2, "3 WARP PASS", |u, v| f.warped.sample(u, v));
        let n = f.blurs.len().max(1);
        let label = (1..=f.blurs.len()).fold("4 BLUR".to_string(), |s, i| format!("{s}  {i}"));
        self.tile(3, &label, |u, v| f.blurs.get(((u * n as f32) as usize).min(n - 1)).map_or([12.0; 3], |b| b.sample(u, v)));
        for i in 1..n {
            self.rect(3, i as f32 / n as f32, 0.0, 2.0 / self.tw as f32, 1.0, [12; 3]);
        }
        self.tile(4, "5 SHAPES + WAVES", |u, v| f.drawn.sample(u, v));
        self.tile(5, "6 COMPOSITE = SCREEN", |u, v| f.screen.sample(u, v));
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut e = png::Encoder::new(file, self.width(), self.height());
        e.set_color(png::ColorType::Rgb);
        e.write_header()?.write_image_data(&self.rgb)?;
        Ok(())
    }

    fn origin(&self, tile: u32) -> (u32, u32) {
        ((tile % 3) * self.tw, (tile / 3) * (self.th + LABEL) + LABEL)
    }

    fn put(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.width() as i64 || y >= self.height() as i64 {
            return;
        }
        let i = ((y as u32 * self.width() + x as u32) * 3) as usize;
        self.rgb[i..i + 3].copy_from_slice(&c);
    }

    fn tile(&mut self, tile: u32, label: &str, px: impl Fn(f32, f32) -> [f32; 3]) {
        let (ox, oy) = self.origin(tile);
        for y in 0..self.th {
            for x in 0..self.tw {
                let c = px((x as f32 + 0.5) / self.tw as f32, (y as f32 + 0.5) / self.th as f32);
                self.put((ox + x) as i64, (oy + y) as i64, c.map(|v| v.round().clamp(0.0, 255.0) as u8));
            }
        }
        self.text(ox + 12, oy - LABEL + (LABEL - 7 * SCALE) / 2, label);
    }

    fn rect(&mut self, tile: u32, u: f32, v: f32, w: f32, h: f32, c: [u8; 3]) {
        let (ox, oy) = self.origin(tile);
        let (x0, y0) = ((u * self.tw as f32) as i64, (v * self.th as f32) as i64);
        let (x1, y1) = (((u + w) * self.tw as f32) as i64, ((v + h) * self.th as f32) as i64);
        for y in y0..y1 {
            for x in x0..x1 {
                self.put(ox as i64 + x, oy as i64 + y, c);
            }
        }
    }

    fn line(&mut self, tile: u32, a: (f32, f32), b: (f32, f32), c: [u8; 3]) {
        let (ox, oy) = self.origin(tile);
        let p = |q: (f32, f32)| (ox as f32 + q.0 * self.tw as f32, oy as f32 + q.1 * self.th as f32);
        let ((x0, y0), (x1, y1)) = (p(a), p(b));
        let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            if x >= ox as f32 && x < (ox + self.tw) as f32 && y >= oy as f32 && y < (oy + self.th) as f32 {
                self.put(x as i64, y as i64, c);
            }
        }
    }

    fn mesh(&mut self, tile: u32, (w, h, field): (u32, u32, &[[f32; 2]])) {
        if w < 2 || h < 2 {
            return;
        }
        let mut lengths: Vec<f32> = field.iter().map(|d| d[0].hypot(d[1])).collect();
        lengths.sort_by(f32::total_cmp);
        let p90 = lengths[lengths.len() * 9 / 10];
        self.reach = if self.reach == 0.0 { p90 } else { self.reach * 0.9 + p90 * 0.1 };
        let scale = 2.5 / (w - 1) as f32 / self.reach.max(1e-5);
        for j in (1..h).step_by(3) {
            for i in (1..w).step_by(3) {
                let d = field[(j * w + i) as usize];
                let (u, v) = (i as f32 / (w - 1) as f32, j as f32 / (h - 1) as f32);
                for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let (ou, ov) = (ox / self.tw as f32, oy / self.th as f32);
                    self.line(tile, (u + ou, v + ov), (u + ou + d[0] * scale, v + ov + d[1] * scale), [255, 255, 255]);
                }
                self.rect(tile, u - 2.0 / self.tw as f32, v - 2.0 / self.th as f32, 4.0 / self.tw as f32, 4.0 / self.th as f32, [255, 60, 60]);
            }
        }
    }

    fn audio(&mut self, tile: u32, f: &Frame) {
        self.tile(tile, "1 AUDIO  BASS MID TREB", |_, _| [12.0; 3]);
        let peak = f.spectrum.iter().copied().fold(1e-6, f32::max);
        let bins = 128;
        for b in 0..bins {
            let s = f.spectrum[b * 2..b * 2 + 2].iter().sum::<f32>() / 2.0;
            let h = (s / peak).sqrt() * 0.45;
            self.rect(tile, 0.04 + b as f32 * 0.6 / bins as f32, 0.95 - h, 0.6 / bins as f32 * 0.7, h, [90, 170, 255]);
        }
        let colors = [[255, 90, 90], [120, 230, 120], [250, 210, 80]];
        for (i, &lv) in f.levels.iter().enumerate() {
            let h = (lv / 3.0).clamp(0.0, 1.0) * 0.85;
            self.rect(tile, 0.70 + i as f32 * 0.095, 0.95 - h, 0.07, h, colors[i]);
            self.rect(tile, 0.70 + i as f32 * 0.095, 0.95 - 0.85 / 3.0, 0.07, 1.0 / self.th as f32, [200, 200, 200]);
        }
        let peak = f.wave.iter().fold(1e-3f32, |m, v| m.max(v.abs()));
        self.loudness = self.loudness.max(peak) * 0.97 + peak * 0.03;
        let len = f.wave.iter().rposition(|&v| v != f.wave[f.wave.len() - 1]).map_or(f.wave.len(), |i| i + 1);
        for i in 1..len {
            let x = |k: usize| 0.04 + k as f32 / len as f32 * 0.6;
            let y = |k: usize| 0.25 - f.wave[k] / self.loudness * 0.16;
            self.line(tile, (x(i - 1), y(i - 1)), (x(i), y(i)), [230, 230, 230]);
        }
    }

    fn text(&mut self, x: u32, y: u32, s: &str) {
        for (k, ch) in s.chars().enumerate() {
            let rows = glyph(ch);
            for (r, bits) in rows.iter().enumerate() {
                for c in 0..5 {
                    if bits >> (4 - c) & 1 == 1 {
                        for dy in 0..SCALE {
                            for dx in 0..SCALE {
                                let px = x + (k as u32 * 6 + c) * SCALE + dx;
                                self.put(px as i64, (y + r as u32 * SCALE + dy) as i64, [235, 235, 235]);
                            }
                        }
                    }
                }
            }
        }
    }
}

fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        _ => [0; 7],
    }
}
