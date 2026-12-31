//! Serve a music library over the link: a folder of audio files, or a
//! rekordbox USB export (its `PIONEER/` directory).
//!
//!   cargo run --offline -p prodjlink --example serve -- <path> [--usb]
//!       [--name NAME] --local ADDR [--broadcast ADDR]
//!
//! It reads the library, starts the NFS and dbserver servers, and joins the
//! link as a source announcing the media. A CDJ on the same network then
//! lists it as a LINK source, browses it, and loads tracks from it. `--local`
//! is the address to announce from; `--broadcast` defaults to the /24 of that
//! address (the link-local /16 for a 169.254 address).

use prodjlink::serve::Serve;
use std::net::Ipv4Addr;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut path = None;
    let mut usb = false;
    let mut name = String::from("prodjlink");
    let mut local = None;
    let mut broadcast = None;
    while let Some(a) = args.next() {
        let mut value = |what: &str| args.next().unwrap_or_else(|| panic!("{a} needs {what}"));
        match a.as_str() {
            "--usb" => usb = true,
            "--name" => name = value("a name"),
            "--local" => local = Some(value("an address").parse::<Ipv4Addr>().expect("--local ADDR")),
            "--broadcast" => {
                broadcast = Some(value("an address").parse::<Ipv4Addr>().expect("--broadcast ADDR"))
            }
            _ if path.is_none() => path = Some(a),
            other => panic!("unknown argument {other}"),
        }
    }
    let path = path.expect("serve <path> [--usb]");
    let local = local.expect("--local ADDR, the address to announce from");
    let broadcast = broadcast.unwrap_or_else(|| prodjlink::link::guess_broadcast(local));

    let mut serve = if usb {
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

    serve.serve(&name, local, broadcast)?;
    eprintln!("on the link as source {}", serve.number().unwrap_or_default());
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        eprintln!(
            "serving {} track(s) as source {}",
            serve.library.tracks().len(),
            serve.number().map_or_else(|| "—".to_string(), |n| n.to_string())
        );
    }
}
