//! Serve a music library over the link: a folder of audio files, or a
//! rekordbox USB export (its `PIONEER/` directory).
//!
//!   cargo run --offline -p prodjlink --example serve -- <path> [--usb] [--name NAME]
//!
//! It reads the library, starts the NFS and dbserver servers, and joins the
//! link as a virtual player announcing the media. A CDJ on the same network
//! then lists it as a LINK source, browses it, and loads tracks from it.

use prodjlink::serve::Serve;
use prodjlink::{Config, Link};
use std::sync::Arc;
use std::time::Instant;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut path = None;
    let mut usb = false;
    let mut name = String::from("prodjlink");
    while let Some(a) = args.next() {
        let mut value = |what: &str| args.next().unwrap_or_else(|| panic!("{a} needs {what}"));
        match a.as_str() {
            "--usb" => usb = true,
            "--name" => name = value("a name"),
            _ if path.is_none() => path = Some(a),
            other => panic!("unknown argument {other}"),
        }
    }
    let path = path.expect("serve <path> [--usb]");
    let start = Instant::now();
    let trace: prodjlink::link::Trace =
        Arc::new(move |event| eprintln!("{:7.3} {event}", start.elapsed().as_secs_f64()));

    let serve = if usb {
        Serve::usb(std::path::Path::new(&path))?
    } else {
        Serve::folder(std::path::Path::new(&path))?
    };
    eprintln!(
        "serving {} track(s); dbserver port {}, NFS portmapper {}",
        serve.library.tracks().len(),
        serve.dbserver_port(),
        serve.portmap()
    );

    let mut cfg = Config::new(&name);
    cfg.trace = Some(trace);
    let link = Link::spawn_with(cfg)?;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let snap = link.snapshot();
        eprintln!(
            "joined {:?}; {} deck(s) heard",
            link.joined(),
            snap.decks.len()
        );
    }
}
