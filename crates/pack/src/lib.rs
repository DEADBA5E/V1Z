//! Cut packs: a zip of cuts and scenes that stays zipped (docs/cut-packs.md).

mod shelf;

pub use shelf::{Held, Shelf, shelf};

use anyhow::{Context, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};

/// What a cartridge with cuts, scenes and palettes inside says it is.
pub const TYPE: &str = "cut-pack";
pub const MAX_PACK: usize = 64 << 20;
/// Room to list a whole MilkDrop library.
const MAX_MANIFEST: u64 = 4 << 20;
/// Room for a cut with a picture inside it.
pub const MAX_SOURCE: u64 = 2 << 20;
const MAX_THUMB: u64 = 512 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Cut,
    Scene,
    Preset,
    Palette,
}

impl Kind {
    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "cut" => Some(Self::Cut),
            "scene" => Some(Self::Scene),
            "preset" => Some(Self::Preset),
            "palette" => Some(Self::Palette),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Scene => "scene",
            Self::Preset => "preset",
            Self::Palette => "palette",
        }
    }

    fn names(self, name: &str) -> bool {
        scene::is_safe(name)
            && match self {
                Self::Cut | Self::Palette => !name.contains('/'),
                Self::Scene => name.starts_with("native/"),
                Self::Preset => !name.starts_with("native/"),
            }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub kind: Kind,
    pub name: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(rename = "type")]
    pub is: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: u32,
    pub pieces: Vec<Piece>,
}

/// A palette's four colors, darkest first, as its file lists them: `["#3a0a4f", ...]`.
pub fn palette(source: &[u8]) -> anyhow::Result<[u32; 4]> {
    let colors: [String; 4] = serde_json::from_slice(source).context("a palette is four colors")?;
    let mut out = [0; 4];
    for (to, hex) in out.iter_mut().zip(&colors) {
        let digits = hex.strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()));
        *to = digits.and_then(|d| u32::from_str_radix(d, 16).ok()).with_context(|| format!("bad color {hex:?}"))?;
    }
    Ok(out)
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn read(zip: &mut zip::ZipArchive<impl Read + Seek>, file: &str, max: u64) -> anyhow::Result<Vec<u8>> {
    let mut bytes = vec![];
    zip.by_name(file).with_context(|| format!("{file} is not in the pack"))?.take(max + 1).read_to_end(&mut bytes).with_context(|| format!("read {file}"))?;
    ensure!(bytes.len() as u64 <= max, "{file} is over {} KB", max >> 10);
    Ok(bytes)
}

/// Read what a pack lists, and that it holds each file.
fn listed(bytes: &[u8]) -> anyhow::Result<(Manifest, zip::ZipArchive<Cursor<&[u8]>>)> {
    ensure!(bytes.len() <= MAX_PACK, "the pack is over {} MB", MAX_PACK >> 20);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).context("not a zip")?;
    let manifest: Manifest = serde_json::from_slice(&read(&mut zip, "manifest.json", MAX_MANIFEST)?).context("manifest.json")?;
    ensure!(manifest.is == TYPE, "this cartridge is a {:?}, not a {TYPE}", manifest.is);
    ensure!(is_id(&manifest.id), "bad pack id {:?}", manifest.id);
    let mut seen = HashSet::new();
    for piece in &manifest.pieces {
        ensure!(piece.kind.names(&piece.name), "bad {:?} name {:?}", piece.kind, piece.name);
        ensure!(seen.insert((piece.kind, &piece.name)), "{} is listed twice", piece.name);
        ensure!(zip.index_for_name(&piece.file).is_some(), "{} is not in the pack", piece.file);
    }
    Ok((manifest, zip))
}

/// Read a pack whole, so nothing in it can fail once it is playing.
pub fn check(bytes: &[u8]) -> anyhow::Result<Manifest> {
    let (manifest, mut zip) = listed(bytes)?;
    for piece in &manifest.pieces {
        let source = read(&mut zip, &piece.file, MAX_SOURCE)?;
        // MilkDrop presets are older than UTF-8
        if piece.kind != Kind::Preset && std::str::from_utf8(&source).is_err() {
            bail!("{} is not text", piece.file);
        }
        if piece.kind == Kind::Palette {
            palette(&source).with_context(|| piece.file.clone())?;
        }
        if let Some(thumb) = &piece.thumb {
            ensure!(read(&mut zip, thumb, MAX_THUMB)?.starts_with(&[0xff, 0xd8, 0xff]), "{thumb} is not a jpeg");
        }
    }
    Ok(manifest)
}

/// Make a pack of a manifest and the files it names.
pub fn build(manifest: Manifest, files: &[(&str, &[u8])]) -> anyhow::Result<Vec<u8>> {
    let mut out = zip::ZipWriter::new(Cursor::new(vec![]));
    let options = zip::write::SimpleFileOptions::default();
    out.start_file("manifest.json", options)?;
    out.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    for (name, bytes) in files {
        out.start_file(*name, options)?;
        out.write_all(bytes)?;
    }
    let bytes = out.finish()?.into_inner();
    check(&bytes)?;
    Ok(bytes)
}

#[derive(Debug)]
pub struct Pack {
    pub manifest: Manifest,
    pub sha256: String,
    path: PathBuf,
    index: HashMap<Kind, HashMap<String, usize>>,
}

impl Pack {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
        Ok(Self::new(listed(&bytes)?.0, &bytes, path.into()))
    }

    fn new(manifest: Manifest, bytes: &[u8], path: PathBuf) -> Self {
        let mut index: HashMap<Kind, HashMap<String, usize>> = HashMap::new();
        for (i, piece) in manifest.pieces.iter().enumerate() {
            index.entry(piece.kind).or_default().insert(piece.name.clone(), i);
        }
        Self { manifest, sha256: sha256(bytes), path, index }
    }

    pub fn bytes(&self) -> std::io::Result<Vec<u8>> {
        std::fs::read(&self.path)
    }

    fn piece(&self, kind: Kind, name: &str) -> Option<&Piece> {
        self.manifest.pieces.get(*self.index.get(&kind)?.get(name)?)
    }

    fn file(&self, file: &str, max: u64) -> Option<Vec<u8>> {
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(&self.path).ok()?)).ok()?;
        read(&mut zip, file, max).ok()
    }

    pub fn source(&self, kind: Kind, name: &str) -> Option<Vec<u8>> {
        self.file(&self.piece(kind, name)?.file, MAX_SOURCE)
    }

    pub fn thumb(&self, kind: Kind, name: &str) -> Option<Vec<u8>> {
        self.file(self.piece(kind, name)?.thumb.as_ref()?, MAX_THUMB)
    }
}
