//! V1Z's cuts as the tracker lists them: their names and the thumbnail V1Z
//! ships for each. The drawing is the page's (see `webcuts`).

/// V1Z's cuts, the ones its page draws: the bundle's, and the packs'.
pub fn web_names(root: &std::path::Path) -> Vec<String> {
    let mut names = listed(root);
    names.extend(pack::shelf().names(pack::Kind::Cut));
    names.sort();
    names.dedup();
    names
}

fn listed(root: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(root.join("cuts.txt"))
        .map(|t| {
            t.lines()
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// List the cuts an app ships, and those a sync put beside its links to them.
pub fn list(shipped: &std::path::Path, root: &std::path::Path) -> std::io::Result<()> {
    let mut names = std::collections::BTreeSet::from_iter(listed(shipped));
    for entry in std::fs::read_dir(root.join("cuts"))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(name) = name.strip_suffix(".js").filter(|_| entry.file_type().is_ok_and(|t| !t.is_symlink())) {
            names.insert(name.to_owned());
        }
    }
    std::fs::write(root.join("cuts.txt"), names.into_iter().map(|n| n + "\n").collect::<String>())
}

pub fn thumb(root: &std::path::Path, name: &str) -> Option<Vec<u8>> {
    pack::shelf().thumb(pack::Kind::Cut, name).or_else(|| std::fs::read(root.join("cuts").join(format!("{name}.jpg"))).ok())
}

/// A small still of every one of V1Z's cuts: the thumbnail V1Z ships for it.
pub fn web_previews(
    tx: std::sync::mpsc::Sender<(String, [usize; 2], Vec<u8>)>,
    root: std::path::PathBuf,
) {
    let _ = std::thread::Builder::new()
        .name("cut-thumbs".into())
        .spawn(move || {
            for name in web_names(&root) {
                let Some(bytes) = thumb(&root, &name) else {
                    continue;
                };
                let Ok(img) = image::load_from_memory(&bytes) else {
                    continue;
                };
                let img = img.thumbnail(160, 90).to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                if tx.send((name, size, img.into_raw())).is_err() {
                    return;
                }
            }
        });
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn an_update_lists_its_cuts_and_keeps_the_synced_ones() {
        let dir = std::env::temp_dir().join(format!("show-cuts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (shipped, root) = (dir.join("app"), dir.join("root"));
        std::fs::create_dir_all(&shipped).unwrap();
        std::fs::create_dir_all(root.join("cuts")).unwrap();
        std::fs::write(shipped.join("cuts.txt"), "new\nold\n").unwrap();
        std::fs::write(root.join("cuts.txt"), "gone\nold\nsynced\n").unwrap();
        std::fs::write(root.join("cuts/synced.js"), "").unwrap();
        std::fs::write(root.join("cuts/still.jpg"), "").unwrap();
        std::os::unix::fs::symlink(shipped.join("cuts.txt"), root.join("cuts/linked.js")).unwrap();
        list(&shipped, &root).unwrap();
        assert_eq!(web_names(&root), ["new", "old", "synced"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
