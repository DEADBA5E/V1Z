//! Join the link and print what the decks are doing, as JSON in L1NK's
//! `/api/decks` shape: once a second, or once with `--once` when every loaded
//! track is resolved (or `--wait` seconds have passed).
//!
//!   cargo run --offline -p prodjlink --example live -- [--once] [--wait 45]
//!       [--name NAME] [--dump DIR] [--seconds N]
//!
//! `--dump DIR` also writes each deck's cover art (`art-<key>`), waveform
//! bytes (`wave-<key>`) and beat grid (`grid-<player>.txt`) there.
//! `--lookup ADDRESS/SOURCE/SLOT/TRACK` (after `--dump`, if both) asks one
//! player about one track without joining.
//! It announces and reads; it sends nothing that controls a deck.

use prodjlink::{sha256, Config, Link, Snapshot};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn settled(snap: &Snapshot) -> bool {
    let loaded = snap.decks.iter().filter(|d| d.track_id != 0).count();
    loaded > 0
        && snap
            .decks
            .iter()
            .all(|d| d.track_id == 0 || d.track.is_some())
}

fn dump(link: &Link, snap: &Snapshot, dir: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for d in &snap.decks {
        if let Some(art) = link.art(&d.art) {
            std::fs::write(format!("{dir}/art-{}", d.art), &art[..])?;
        }
        if let Some(t) = &d.track {
            if !t.waveform.is_empty() {
                let key = sha256::key(&t.waveform);
                std::fs::write(format!("{dir}/wave-{key}"), &t.waveform)?;
            }
            let grid: String = t.grid.iter().map(|ms| format!("{ms}\n")).collect();
            std::fs::write(format!("{dir}/grid-{}.txt", d.player), grid)?;
        }
    }
    Ok(())
}

/// `--lookup 192.168.50.140/3/2/665`: one track, asked of one player, with
/// no place on the link. Prints it as a one-deck snapshot.
fn lookup(what: &str, dir: Option<&str>) -> std::io::Result<()> {
    let parts: Vec<&str> = what.split('/').collect();
    let [address, source, slot, track] = parts[..] else {
        panic!("--lookup ADDRESS/SOURCE/SLOT/TRACK");
    };
    let (source, slot) = (source.parse().expect("source"), slot.parse().expect("slot"));
    let track_id = track.parse().expect("track");
    let found = prodjlink::lookup(address.parse().expect("address"), source, slot, track_id)?;
    let t = &found.track;
    eprintln!(
        "partial: {}, grid: {} beats, detail: {} columns at {}/s for {} s",
        found.partial,
        t.grid.len(),
        t.detail.len() / 3,
        t.detail_rate,
        t.duration
    );
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir)?;
        std::fs::write(format!("{dir}/detail-track-{track_id}"), &t.detail)?;
    }
    if let (Some(dir), Some((key, art))) = (dir, &found.art) {
        std::fs::create_dir_all(dir)?;
        std::fs::write(format!("{dir}/art-{key}"), &art[..])?;
        let wave = sha256::key(&found.track.waveform);
        std::fs::write(format!("{dir}/wave-{wave}"), &found.track.waveform)?;
        let grid: String = found
            .track
            .grid
            .iter()
            .map(|ms| format!("{ms}\n"))
            .collect();
        std::fs::write(format!("{dir}/grid-track-{track_id}.txt"), grid)?;
    }
    let deck = prodjlink::Deck {
        address: address.to_string(),
        art: found.art.map(|(key, _)| key).unwrap_or_default(),
        slot,
        source,
        track_id,
        track: Some(Arc::new(found.track)),
        ..prodjlink::Deck::default()
    };
    println!(
        "{}",
        Snapshot {
            decks: vec![deck],
            focus: 0,
            devices: vec![],
        }
        .to_json()
    );
    Ok(())
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let (mut once, mut wait, mut seconds) = (false, 45u64, u64::MAX);
    let (mut name, mut dir) = (String::from("prodjlink"), None);
    while let Some(a) = args.next() {
        let mut value = |what: &str| args.next().unwrap_or_else(|| panic!("{a} needs {what}"));
        match a.as_str() {
            "--once" => once = true,
            "--wait" => wait = value("seconds").parse().expect("--wait seconds"),
            "--seconds" => seconds = value("seconds").parse().expect("--seconds n"),
            "--name" => name = value("a name"),
            "--dump" => dir = Some(value("a directory")),
            "--lookup" => return lookup(&value("ADDRESS/SOURCE/SLOT/TRACK"), dir.as_deref()),
            other => panic!("unknown argument {other}"),
        }
    }
    let start = Instant::now();
    let mut cfg = Config::new(&name);
    cfg.trace = Some(Arc::new(move |event| {
        eprintln!("{:7.3} {event}", start.elapsed().as_secs_f64());
    }));
    let link = Link::spawn_with(cfg)?;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let snap = link.snapshot();
        let done = start.elapsed() >= Duration::from_secs(if once { wait } else { seconds });
        if once && !(done || link.joined().number.is_some() && settled(&snap)) {
            continue;
        }
        println!("{}", snap.to_json());
        if let Some(dir) = &dir {
            dump(&link, &snap, dir)?;
        }
        if once || done {
            eprintln!("{:?}", link.joined());
            return Ok(());
        }
    }
}
