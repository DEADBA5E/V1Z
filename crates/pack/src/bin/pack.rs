//! Make a pack: `pack <recipe.json> <out.zip>`.
//!
//! The recipe is a manifest without `format` or `pieces`, and with `cuts` and
//! `scenes`: a folder of sources each, its `thumbs` beside them, and the names
//! to take, where a trailing `*` takes every name that starts so.

use anyhow::{Context, ensure};
use pack::{FORMAT, Kind, Manifest, Piece};
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize)]
struct Recipe {
    id: String,
    name: String,
    #[serde(default)]
    author: String,
    version: u32,
    cuts: Option<Shelf>,
    scenes: Option<Shelf>,
}

#[derive(serde::Deserialize)]
struct Shelf {
    dir: PathBuf,
    take: Vec<String>,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [recipe, out] = args.as_slice() else { anyhow::bail!("usage: pack <recipe.json> <out.zip>") };
    let from = Path::new(recipe).parent().unwrap_or(Path::new("."));
    let recipe: Recipe = serde_json::from_slice(&std::fs::read(recipe).with_context(|| format!("read {recipe}"))?)?;
    let (mut pieces, mut files) = (vec![], vec![]);
    for (kind, shelf, ext, folder) in [(Kind::Cut, recipe.cuts, "js", "cuts"), (Kind::Scene, recipe.scenes, "wgsl", "scenes")] {
        let Some(shelf) = shelf else { continue };
        let dir = from.join(shelf.dir);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .with_context(|| format!("read {}", dir.display()))?
            .filter_map(|e| Some(e.ok()?.file_name().to_str()?.strip_suffix(&format!(".{ext}"))?.to_owned()))
            .collect();
        names.sort();
        for want in &shelf.take {
            let hit = |n: &String| want.strip_suffix('*').map_or(n == want, |start| n.starts_with(start));
            ensure!(names.iter().any(hit), "{want} takes nothing from {}", dir.display());
        }
        names.retain(|n| shelf.take.iter().any(|want| want.strip_suffix('*').map_or(n == want, |start| n.starts_with(start))));
        for name in names {
            let file = format!("{folder}/{name}.{ext}");
            files.push((file.clone(), std::fs::read(dir.join(format!("{name}.{ext}")))?));
            let still = std::fs::read(dir.join("thumbs").join(format!("{name}.jpg"))).ok();
            let thumb = still.map(|bytes| {
                let thumb = format!("{folder}/{name}.jpg");
                files.push((thumb.clone(), bytes));
                thumb
            });
            let name = if kind == Kind::Scene { format!("native/{name}") } else { name };
            pieces.push(Piece { kind, name, file, thumb });
        }
    }
    let count = pieces.len();
    let manifest = Manifest { format: FORMAT, id: recipe.id, name: recipe.name, author: recipe.author, version: recipe.version, pieces };
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let bytes = pack::build(manifest, &files)?;
    std::fs::write(out, &bytes)?;
    println!("{out}: {count} pieces, {} KB, sha256 {}", bytes.len() >> 10, pack::sha256(&bytes));
    Ok(())
}
