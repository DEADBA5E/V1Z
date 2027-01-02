//! Projection mapping: the finished picture laid onto named sections of the
//! room, as `mapping.json` in the app's folder describes them.

use render::art;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use wgpu::util::DeviceExt;

const FILE: &str = "mapping.json";
const LOOK: Duration = Duration::from_millis(500);
const MOST_SECTIONS: usize = 32;
const MOST_POINTS: usize = 128;
const STRIDE: usize = 10;
const EFFECTS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

type Point = [f32; 2];

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Shows {
    Black,
    #[default]
    Show,
    Span,
    Art,
    Bass,
    Mids,
    Highs,
    Plasma,
    Tunnel,
    Cells,
    Beams,
    Track,
}

/// Corners run clockwise from the top left, in fractions of the projector's
/// picture; the outline is in fractions of the section those corners span.
#[derive(Debug, Deserialize)]
struct Section {
    name: String,
    corners: [Point; 4],
    #[serde(default)]
    outline: Vec<Point>,
    #[serde(default)]
    show: Shows,
    #[serde(default = "full")]
    level: f32,
    #[serde(default)]
    soft: f32,
    /// How much of this section's height the artwork in the show fills.
    artwork: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct Venue {
    sections: Vec<Section>,
}

fn full() -> f32 {
    1.0
}

fn turn(a: Point, b: Point, c: Point) -> f32 {
    (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
}

impl Section {
    fn check(&self) -> anyhow::Result<()> {
        let name = &self.name;
        let points = || self.corners.iter().chain(&self.outline).flatten();
        anyhow::ensure!(points().all(|v| v.is_finite() && v.abs() <= 4.0), "{name}: a point is out of range");
        let c = &self.corners;
        anyhow::ensure!(
            (0..4).all(|i| turn(c[i], c[(i + 1) % 4], c[(i + 2) % 4]) > 1e-6),
            "{name}: the corners are not a clockwise, unfolded four-sided shape"
        );
        anyhow::ensure!(self.outline.is_empty() || (3..=MOST_POINTS).contains(&self.outline.len()), "{name}: the outline needs 3 to {MOST_POINTS} points");
        Ok(())
    }

    /// Where a point of the section lands, before the perspective divide.
    fn place(&self, [u, v]: Point) -> [f32; 3] {
        let [a, b, c, d] = self.corners;
        let (d1, d2) = ([b[0] - c[0], b[1] - c[1]], [d[0] - c[0], d[1] - c[1]]);
        let s = [a[0] - b[0] + c[0] - d[0], a[1] - b[1] + c[1] - d[1]];
        let det = d1[0] * d2[1] - d2[0] * d1[1];
        let g = (s[0] * d2[1] - d2[0] * s[1]) / det;
        let h = (d1[0] * s[1] - s[0] * d1[1]) / det;
        let at = |i: usize| (b[i] - a[i] + g * b[i]) * u + (d[i] - a[i] + h * d[i]) * v + a[i];
        [at(0), at(1), g * u + h * v + 1.0]
    }

    fn aspect(&self, screen: f32) -> f32 {
        let c = &self.corners;
        let long = |a: Point, b: Point| ((a[0] - b[0]) * screen).hypot(a[1] - b[1]);
        (long(c[0], c[1]) + long(c[3], c[2])) / (long(c[1], c[2]) + long(c[0], c[3]))
    }

    fn vertices(&self, screen: f32, out: &mut Vec<f32>) -> anyhow::Result<()> {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let shape = if self.outline.is_empty() { &square[..] } else { &self.outline };
        let look = [self.show as u32 as f32, self.aspect(screen), self.level.clamp(0.0, 1.0), self.soft.clamp(0.0, 1.0)];
        for uv in triangles(shape).ok_or_else(|| anyhow::anyhow!("{}: the outline crosses itself", self.name))? {
            let [x, y, w] = self.place(uv);
            anyhow::ensure!(w > 0.0, "{}: the outline reaches past the horizon", self.name);
            out.extend([x * 2.0 - w, w - y * 2.0, 0.0, w]);
            out.extend(uv);
            out.extend(look);
        }
        Ok(())
    }
}

/// A simple polygon cut into triangles by clipping its ears.
fn triangles(shape: &[Point]) -> Option<Vec<Point>> {
    let mut left = shape.to_vec();
    left.dedup();
    let area: f32 = (0..left.len())
        .map(|i| {
            let (a, b) = (left[i], left[(i + 1) % left.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if area < 0.0 {
        left.reverse();
    }
    let mut out = vec![];
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            turn(a, b, c) >= 0.0
                && left.iter().all(|&p| {
                    p == a || p == b || p == c || turn(a, b, p) < 0.0 || turn(b, c, p) < 0.0 || turn(c, a, p) < 0.0
                })
        })?;
        out.extend([left[(ear + n - 1) % n], left[ear], left[(ear + 1) % n]]);
        left.remove(ear);
    }
    out.extend(left);
    Some(out)
}

/// A color at full strength: a section has only its effect's own light and dark.
fn bright(color: [f32; 3]) -> [f32; 3] {
    let most = color.into_iter().fold(0.05, f32::max);
    color.map(|v| v / most)
}

/// How much of the picture's height is seen in a section it fills.
fn seen_height(section: f32, picture: f32) -> f32 {
    (picture / section).min(1.0)
}

const CARD_WIDTH: u32 = 384;

/// The track card on screen, and what it was drawn from.
struct Words {
    track: hudlayer::Track,
    tint: [u8; 3],
    size: (u32, u32),
    view: wgpu::TextureView,
}

struct Mesh {
    card: Option<f32>,
    vertices: Vec<f32>,
    artwork: Option<f32>,
}

fn read(text: &[u8], screen: f32) -> anyhow::Result<Mesh> {
    let venue: Venue = serde_json::from_slice(text)?;
    anyhow::ensure!(venue.sections.len() <= MOST_SECTIONS, "more than {MOST_SECTIONS} sections");
    let mut out = vec![];
    for section in &venue.sections {
        section.check()?;
        section.vertices(screen, &mut out)?;
    }
    let artwork = venue.sections.iter().filter(|s| s.show == Shows::Show).find_map(|s| {
        Some(s.artwork?.clamp(0.0, 1.5) * seen_height(s.aspect(screen), screen))
    });
    let card = venue.sections.iter().find(|s| s.show == Shows::Track).map(|s| s.aspect(screen));
    Ok(Mesh { vertices: out, artwork, card })
}

pub struct Mapping {
    file: PathBuf,
    looked: Option<Instant>,
    seen: Option<(SystemTime, f32)>,
    mesh: Option<(wgpu::Buffer, u32)>,
    module: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    effect_pipeline: wgpu::RenderPipeline,
    /// The effects, drawn at half the screen's size and laid in by the sections.
    effects: Option<((u32, u32), wgpu::TextureView)>,
    sampler: wgpu::Sampler,
    globals: wgpu::Buffer,
    blank: wgpu::TextureView,
    cover: Option<(Arc<art::Image>, wgpu::TextureView)>,
    levels: [f32; 3],
    artwork: Option<f32>,
    /// The shape of the section that names the track.
    card: Option<f32>,
    words: Option<Words>,
    phase: f32,
    drawn: Instant,
}

/// What the sections draw from this frame.
pub struct Sources<'a> {
    pub picture: &'a wgpu::Texture,
    pub cover: Option<Arc<art::Image>>,
    pub track: hudlayer::Track,
    pub meters: [f32; 3],
    pub colors: [[f32; 3]; 3],
}

impl Mapping {
    pub fn new(device: &wgpu::Device, dir: &std::path::Path) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mapping"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mapping.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mapping"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(2),
                texture(3),
                texture(4),
                texture(5),
            ],
        });
        Self {
            file: dir.join(FILE),
            looked: None,
            seen: None,
            mesh: None,
            effect_pipeline: pipeline(device, &module, &layout, ("vs_effect", "fs_effect"), EFFECTS, None),
            effects: None,
            module,
            layout,
            pipeline: None,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            globals: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mapping"),
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            blank: cover_texture(device, 1, 1, 1).create_view(&Default::default()),
            cover: None,
            levels: [0.0; 3],
            artwork: None,
            card: None,
            words: None,
            phase: 0.0,
            drawn: Instant::now(),
        }
    }

    /// Take up the file when it changed. Answers what to say about it; a file
    /// that can't be used leaves the sections as they were.
    pub fn tend(&mut self, device: &wgpu::Device, screen: f32) -> Option<anyhow::Result<&'static str>> {
        if self.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return None;
        }
        self.looked = Some(Instant::now());
        let stamp = std::fs::metadata(&self.file).and_then(|m| m.modified()).ok().map(|at| (at, screen));
        if stamp == self.seen {
            return None;
        }
        self.seen = stamp;
        if stamp.is_none() {
            self.mesh = None;
            self.artwork = None;
            return Some(Ok("off"));
        }
        let Mesh { vertices, artwork, card } = match std::fs::read(&self.file).map_err(Into::into).and_then(|text| read(&text, screen)) {
            Ok(mesh) => mesh,
            Err(e) => return Some(Err(e)),
        };
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mapping"),
            contents: if vertices.is_empty() { &[0; STRIDE * 4] } else { bytemuck::cast_slice(&vertices) },
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.mesh = Some((buffer, (vertices.len() / STRIDE) as u32));
        self.artwork = artwork;
        self.card = card;
        Some(Ok("sections loaded"))
    }

    /// The height the artwork should fill of the whole picture.
    pub fn artwork(&self) -> Option<f32> {
        self.artwork
    }

    pub fn on(&self) -> bool {
        self.mesh.is_some()
    }

    fn letter(&mut self, gpu: &render::Gpu, track: &hudlayer::Track, tint: [f32; 3]) {
        let Some(aspect) = self.card.filter(|_| !track.title.is_empty()) else {
            self.words = None;
            return;
        };
        let tint = tint.map(|v| (v * 255.0) as u8);
        let size = (CARD_WIDTH, ((CARD_WIDTH as f32 / aspect) as u32).clamp(64, 1024));
        if self.words.as_ref().is_some_and(|w| w.track == *track && w.tint == tint && w.size == size) {
            return;
        }
        let pixels = hudlayer::card(track, size.0, size.1, tint);
        let texture = cover_texture(&gpu.device, size.0, size.1, 1);
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 4), rows_per_image: None },
            texture.size(),
        );
        self.words = Some(Words { track: track.clone(), tint, size, view: texture.create_view(&Default::default()) });
    }

    pub fn draw(&mut self, gpu: &render::Gpu, enc: &mut wgpu::CommandEncoder, from: &Sources, target: &wgpu::TextureView, format: wgpu::TextureFormat, (w, h): (u32, u32)) {
        let Some((mesh, count)) = self.mesh.clone() else { return };
        let device = &gpu.device;
        for (level, heard) in self.levels.iter_mut().zip(from.meters) {
            let hit = ((heard - 0.6) / 1.4).clamp(0.0, 1.0);
            *level = hit.max(*level * 0.88);
        }
        let same = match (&self.cover, &from.cover) {
            (Some((held, _)), Some(new)) => Arc::ptr_eq(held, new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.cover = from.cover.clone().map(|img| {
                let view = upload(gpu, &img);
                (img, view)
            });
        }
        let [bass, mids, highs] = self.levels;
        let dt = self.drawn.elapsed().as_secs_f32().min(0.1);
        self.drawn = Instant::now();
        self.phase = (self.phase + dt * (0.35 + bass + 0.5 * mids)) % 3600.0;
        let [a, b, c] = from.colors.map(bright);
        let globals = [bass, mids, highs, w as f32, a[0], a[1], a[2], h as f32, b[0], b[1], b[2], f32::from(u8::from(self.cover.is_some())), c[0], c[1], c[2], self.phase];
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&globals));

        self.letter(gpu, &from.track, a);
        let words = self.words.as_ref().map_or(&self.blank, |w| &w.view);
        let cover = self.cover.as_ref().map_or(&self.blank, |(_, view)| view);
        let half = (w.div_ceil(2), h.div_ceil(2));
        if self.effects.as_ref().is_none_or(|(size, _)| *size != half) {
            self.effects = Some((half, effects_texture(device, half)));
        }
        let Some((_, effects)) = &self.effects else { return };
        let picture = from.picture.create_view(&Default::default());
        let bind = |effects| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mapping"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&picture) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(cover) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(effects) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(words) },
                ],
            })
        };
        let passes = [bind(&self.blank), bind(effects)];
        if self.pipeline.as_ref().is_none_or(|(f, _)| *f != format) {
            self.pipeline = Some((format, pipeline(device, &self.module, &self.layout, ("vs", "fs"), format, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING))));
        }
        let Some((_, pipeline)) = &self.pipeline else { return };
        for (bind, pipeline, view) in [(&passes[0], &self.effect_pipeline, effects), (&passes[1], pipeline, target)] {
            let mut pass = crate::paint::pass(enc, view, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.set_vertex_buffer(0, mesh.slice(..));
            pass.draw(0..count, 0..1);
        }
    }
}

fn pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout, (vs, fs): (&str, &str), format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("mapping"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("mapping"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: (STRIDE * 4) as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x4],
            })],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn effects_texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mapped effects"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: EFFECTS,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

fn cover_texture(device: &wgpu::Device, width: u32, height: u32, mips: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mapped cover"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn upload(gpu: &render::Gpu, img: &art::Image) -> wgpu::TextureView {
    let texture = cover_texture(&gpu.device, img.width, img.height, img.mips.len() as u32);
    for (level, (width, height, rgba)) in img.mips.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            wgpu::Extent3d { width: *width, height: *height, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(corners: [Point; 4], outline: Vec<Point>) -> Section {
        Section { name: "s".into(), corners, outline, show: Shows::Show, level: 1.0, soft: 0.0, artwork: None }
    }

    fn area(points: &[Point]) -> f32 {
        points.chunks(3).map(|t| turn(t[0], t[1], t[2]) / 2.0).sum()
    }

    #[test]
    fn a_sections_corners_land_on_the_corners_given() {
        let corners = [[0.1, 0.2], [0.9, 0.1], [0.8, 0.9], [0.2, 0.7]];
        let s = section(corners, vec![]);
        for (uv, want) in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].into_iter().zip(corners) {
            let [x, y, w] = s.place(uv);
            assert!((x / w - want[0]).abs() < 1e-5 && (y / w - want[1]).abs() < 1e-5, "{uv:?}");
        }
    }

    #[test]
    fn a_notched_outline_is_filled_without_its_notch() {
        let notched = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 0.25], [0.0, 1.0]];
        let mut backwards = notched;
        backwards.reverse();
        for shape in [notched, backwards] {
            let t = triangles(&shape).unwrap();
            assert_eq!(t.len(), 9);
            assert!((area(&t) - 0.625).abs() < 1e-5);
        }
    }

    #[test]
    fn folded_corners_and_unknown_sources_are_refused() {
        let folded = section([[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]], vec![]);
        assert!(folded.check().is_err());
        assert!(read(br#"{"sections":[{"name":"a","show":"nope","corners":[[0,0],[1,0],[1,1],[0,1]]}]}"#, 1.0).is_err());
        assert_eq!(read(br#"{"sections":[{"name":"a","show":"art","corners":[[0,0],[1,0],[1,1],[0,1]]}]}"#, 1.0).unwrap().vertices.len(), 6 * STRIDE);
    }

    #[test]
    fn artwork_is_sized_to_the_part_of_the_picture_a_wide_section_shows() {
        let wide = br#"{"sections":[{"name":"wall","artwork":0.8,"corners":[[0,0],[1,0],[1,0.5],[0,0.5]]}]}"#;
        assert!((read(wide, 2.0).unwrap().artwork.unwrap() - 0.4).abs() < 1e-5);
    }
}
