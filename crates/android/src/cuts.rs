//! V1Z's cuts as the tracker lists them: their names and the thumbnail V1Z
//! ships for each. The drawing is the page's (see `webcuts`).

/// V1Z's cuts, the ones its page draws: their names as the bundle lists them.
pub fn web_names(root: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(root.join("cuts.txt"))
        .map(|t| {
            t.lines()
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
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
                let Ok(bytes) = std::fs::read(root.join("cuts").join(format!("{name}.jpg"))) else {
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
