//! Pictures of the scenes (V1Z's presets). The droid takes its own — once a
//! scene has been on air a few seconds its frame is saved small, in the app's
//! own folder (`pictures/`, named as the preset is) — and reads those first.
//! Beside it sits a folder of pictures pushed whole (`scene-pictures/`, by
//! `android/pictures.sh`), read next, so the tracker's SCENES page is full
//! before every scene has played. Both are served to the web tracker, which
//! asks for the pictures it has room to show.

use crate::paint::Blit;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// How long a scene plays before its picture is taken: past the blend in.
const SETTLE: Duration = Duration::from_secs(6);
const TAKEN: (u32, u32) = (320, 180);
const KEPT: (u32, u32) = (160, 90);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// How many pictures may wait to be read: bounds the work a burst of
/// thumbnail requests can ask for.
const PENDING: usize = 64;

pub type Picture = (String, [usize; 2], Vec<u8>);

/// The folder the droid writes its own pictures into, for the server.
pub static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The folder of pictures pushed to the droid (`android/pictures.sh`), read
/// after the droid's own: a folder adb made, so the droid never writes here.
pub static PUSHED: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The pictures the apk carries of its own native scenes (the harness's), read last.
pub static BUNDLED: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The picture of the scene named, as the JPEG it is kept as: the droid's own
/// first, then the pushed one.
pub fn jpeg(name: &str) -> Option<Vec<u8>> {
    read(name)
}

/// Whether a picture of the scene named exists (the droid's own, the pushed,
/// or the bundled one): a cheap check for the library listing's `thumb`.
pub fn has(name: &str) -> bool {
    if !droid::scenes::safe_name(name) {
        return false;
    }
    let check = |dir: &PathBuf| dir.join(format!("{name}.jpg")).exists();
    pack::shelf().has(pack::Kind::Scene, name)
        || DIR.get().is_some_and(check)
        || PUSHED.get().is_some_and(check)
        || BUNDLED.get().is_some_and(check)
}

/// Keep a JPEG for the scene named (the manager's thumb PUT), in the droid's
/// own pictures folder.
pub fn keep_jpeg(name: &str, jpeg: &[u8]) -> bool {
    if !droid::scenes::safe_name(name) {
        return false;
    }
    let Some(dir) = DIR.get() else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let file = dir.join(format!("{name}.jpg"));
    let tmp = dir.join(format!("{name}.jpg.tmp"));
    std::fs::write(&tmp, jpeg)
        .and_then(|()| std::fs::rename(&tmp, &file))
        .is_ok()
}

/// Read the scene's picture, the droid's own first, then the pushed one.
fn read(name: &str) -> Option<Vec<u8>> {
    if !droid::scenes::safe_name(name) {
        return None;
    }
    let load = |dir: &PathBuf| std::fs::read(dir.join(format!("{name}.jpg"))).ok();
    pack::shelf()
        .thumb(pack::Kind::Scene, name)
        .or_else(|| DIR.get().and_then(load))
        .or_else(|| PUSHED.get().and_then(load))
        .or_else(|| BUNDLED.get().and_then(load))
}

pub struct Scenes {
    dir: PathBuf,
    to: Sender<Picture>,
    small: wgpu::Texture,
    buffer: wgpu::Buffer,
    on_air: (String, Instant),
    /// The scene whose frame is on its way back from the GPU.
    pending: Option<(String, Arc<AtomicBool>)>,
    /// Scenes with a good picture this run.
    seen: HashSet<String>,
    /// The scene whose last frame this play was black or failed: leave it for
    /// another play, then take it again.
    black_seen: Option<String>,
    asked: HashSet<String>,
    /// The names that may be asked for: the presets the rotation can play.
    presets: HashSet<String>,
    /// One worker reads the pictures; the queue bounds the work in flight.
    work: std::sync::mpsc::SyncSender<String>,
}

impl Scenes {
    pub fn new(
        device: &wgpu::Device,
        dir: PathBuf,
        pushed: PathBuf,
        to: Sender<Picture>,
        presets: &[String],
    ) -> Self {
        let small = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene picture"),
            size: wgpu::Extent3d {
                width: TAKEN.0,
                height: TAKEN.1,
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
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene picture"),
            size: u64::from(TAKEN.0 * TAKEN.1 * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let _ = DIR.set(dir.clone());
        let _ = PUSHED.set(pushed.clone());
        let (work, jobs) = std::sync::mpsc::sync_channel::<String>(PENDING);
        let worker = to.clone();
        let _ = std::thread::Builder::new()
            .name("scene-pictures".into())
            .spawn(move || {
                for name in jobs {
                    let Some(bytes) = read(&name) else {
                        continue;
                    };
                    let Ok(img) = image::load_from_memory(&bytes) else {
                        continue;
                    };
                    let img = img.to_rgba8();
                    let size = [img.width() as usize, img.height() as usize];
                    if worker.send((name, size, img.into_raw())).is_err() {
                        return;
                    }
                }
            });
        Self {
            dir,
            to,
            small,
            buffer,
            on_air: (String::new(), Instant::now()),
            pending: None,
            seen: HashSet::new(),
            black_seen: None,
            asked: HashSet::new(),
            presets: presets.iter().cloned().collect(),
            work,
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.jpg"))
    }

    /// The tracker has room for these: read the ones there are, off the loop.
    pub fn want(&mut self, names: Vec<String>) {
        for name in names {
            // Only a scene we have, by name: an absolute path or a made-up
            // name from the network is never ours to read, and a name already
            // asked for is not read twice.
            if !self.presets.contains(&name) || !self.asked.insert(name.clone()) {
                continue;
            }
            if self.work.try_send(name.clone()).is_err() {
                // the queue is full: let the next ask try again
                self.asked.remove(&name);
            }
        }
    }

    /// Once a frame: take the picture of the scene on air when it is due, and
    /// keep the one that has come back.
    pub fn tend(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        blit: &mut Blit,
        scene: &wgpu::Texture,
        preset: &str,
        dark: bool,
    ) {
        if self.pending.is_some() {
            // the frame's way back is only walked when the device is asked
            let _ = device.poll(wgpu::PollType::Poll);
        }
        if let Some((name, ready)) = &self.pending
            && ready.load(Ordering::Acquire)
        {
            let pixels = self.buffer.slice(..).get_mapped_range().map(|r| r.to_vec());
            self.buffer.unmap();
            let (name, file, to) = (name.clone(), self.file(name), self.to.clone());
            self.pending = None;
            match pixels {
                Ok(pixels) if !black(&pixels) => {
                    self.seen.insert(name.clone());
                    let _ = std::thread::Builder::new()
                        .name("scene-picture".into())
                        .spawn(move || keep(&name, &file, &pixels, &to));
                }
                // a frame caught black says nothing about the scene, and a
                // failed read must not hold the capture open: leave both for
                // another play, then take the picture again.
                _ => self.black_seen = Some(name.clone()),
            }
        }
        if preset != self.on_air.0 {
            self.on_air = (preset.to_owned(), Instant::now());
            self.black_seen = None;
        }
        let due = !preset.is_empty()
            && !dark
            && self.pending.is_none()
            && self.on_air.1.elapsed() >= SETTLE
            && !self.seen.contains(preset)
            && self.black_seen.as_deref() != Some(preset);
        if !due || self.file(preset).exists() {
            return;
        }
        let bind = blit.bind(device, scene);
        let mut enc = device.create_command_encoder(&Default::default());
        blit.draw(
            device,
            &mut enc,
            &bind,
            &self.small.create_view(&Default::default()),
            FORMAT,
        );
        enc.copy_texture_to_buffer(
            self.small.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(TAKEN.0 * 4),
                    rows_per_image: None,
                },
            },
            self.small.size(),
        );
        queue.submit([enc.finish()]);
        let ready = Arc::new(AtomicBool::new(false));
        let done = ready.clone();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |_| {
                done.store(true, Ordering::Release);
            });
        self.pending = Some((preset.to_owned(), ready));
    }
}

/// A frame this dark says nothing about the scene.
fn black(taken: &[u8]) -> bool {
    let mut lit = 0u64;
    for px in taken.as_chunks::<4>().0 {
        lit += u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2]);
    }
    let n = (taken.len() / 4) as u64;
    n > 0 && lit / (n * 3) <= 2
}

/// Halve the frame, show it, and write it down.
fn keep(name: &str, file: &std::path::Path, taken: &[u8], to: &Sender<Picture>) {
    let (w, h) = (KEPT.0 as usize, KEPT.1 as usize);
    let row = TAKEN.0 as usize * 4;
    let mut small = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let at = |dx: usize, dy: usize| {
                    u32::from(taken[(y * 2 + dy) * row + (x * 2 + dx) * 4 + c])
                };
                let v = (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4;
                small[(y * w + x) * 4 + c] = v as u8;
            }
        }
    }
    let rgb: Vec<u8> = small
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut jpeg = Vec::new();
    let encoded = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80).encode(
        &rgb,
        KEPT.0,
        KEPT.1,
        image::ExtendedColorType::Rgb8,
    );
    if encoded.is_ok() {
        // the name ends in the preset's own dots: the temporary file is named whole
        let tmp = PathBuf::from(format!("{}.tmp", file.display()));
        let made = file.parent().map_or(Ok(()), std::fs::create_dir_all);
        let wrote = made
            .and_then(|()| std::fs::write(&tmp, &jpeg))
            .and_then(|()| std::fs::rename(&tmp, file));
        if let Err(e) = wrote {
            eprintln!("deadsh0w: can't keep the picture of {name}: {e}");
        }
    }
    let _ = to.send((name.to_owned(), [w, h], small));
}
