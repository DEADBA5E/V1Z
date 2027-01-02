use std::path::Path;

pub fn scan(root: &Path) -> Vec<String> {
    let mut all = names(&root.join(scene::DIR));
    all.extend(pack::shelf().names(pack::Kind::Scene));
    all.sort();
    all.dedup();
    all
}

/// The scenes of a folder of shader files, and the ones compiled in.
pub fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = files(dir).into_iter().chain(scenes::kernel::names()).collect();
    names.sort();
    names.dedup();
    names
}

fn files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "wgsl"))
        .filter_map(|p| Some(format!("{}/{}", scene::DIR, p.file_stem()?.to_str()?)))
        .filter(|n| scene::is_safe(n))
        .collect()
}

pub fn exists(root: &Path, name: &str) -> bool {
    pack::shelf().has(pack::Kind::Scene, name) || scenes::kernel::find(name).is_some() || scene::file(root, name).is_some_and(|p| p.is_file())
}

pub fn source(root: &Path, name: &str) -> anyhow::Result<Option<String>> {
    if let Some(source) = pack::shelf().source(pack::Kind::Scene, name) {
        return Ok(Some(String::from_utf8(source)?));
    }
    if scenes::kernel::find(name).is_some() {
        return Ok(None);
    }
    let path = scene::file(root, name).ok_or_else(|| anyhow::anyhow!("no scene named {name:?}"))?;
    std::fs::read_to_string(&path)
        .map(Some)
        .map_err(|e| anyhow::anyhow!("read {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_site_knows_the_same_scenes_and_skips_the_same_tags() {
        #[derive(serde::Deserialize)]
        struct Site {
            kernel: Vec<String>,
            skip: Vec<String>,
        }
        let site: Site = serde_json::from_str(include_str!("../../../web/site/scenes.json")).unwrap();
        assert_eq!(site.kernel, scenes::kernel::names().collect::<Vec<_>>());
        assert_eq!(site.skip, crate::SKIP);
    }
}
