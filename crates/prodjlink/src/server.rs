//! The server half of the remote-database protocol: port discovery on 12523
//! and the browse service on a second port. A port of L1NK's `dbserver`
//! server, serving a [`crate::library::Library`] the way rekordbox serves its
//! collection to a CDJ (the sixteen-argument rows).
//!
//! [`dispatch`] is pure and tested; [`Server`] is the sockets.

use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::dbserver::{msg, Field, Message};
use crate::library::{Item, Library, Reply};

/// Which device number the setup reply reports (the player number a client
/// must address us as; 17 is a rekordbox, 1 the historical test default).
const DEFAULT_DEVICE: u8 = 17;

/// The reply to one request, ready to be written. The transaction id is the
/// request's; `pending` is the menu the last request opened, which a later
/// `0x3000` render pages through.
pub fn dispatch(
    library: &Library,
    device: u8,
    request: &Message,
    pending: &mut Vec<Item>,
) -> Vec<Message> {
    let reply = |kind: u16, args: Vec<Field>| Message {
        txid: request.txid,
        kind,
        args,
    };
    match request.kind {
        msg::SETUP => vec![reply(
            msg::SETUP,
            vec![Field::number(device as u32), Field::number(0x14)],
        )],
        msg::RENDER => {
            let offset = request.arg(1) as usize;
            let limit = (request.arg(2) as usize).max(1);
            let mut out = Vec::with_capacity(limit + 2);
            out.push(reply(
                msg::MENU_HEADER,
                vec![Field::number(1), Field::number(0)],
            ));
            for item in pending.iter().skip(offset).take(limit) {
                out.push(reply(msg::ITEM, item.fields()));
            }
            out.push(reply(msg::FOOTER, Vec::new()));
            out
        }
        _ => match library.handle(request) {
            Reply::Menu(items) => {
                let count = items.len() as u32;
                *pending = items;
                vec![reply(
                    msg::AVAILABLE,
                    vec![Field::number(request.kind as u32), Field::number(count)],
                )]
            }
            Reply::Message { kind, args } => vec![reply(kind, args)],
            Reply::Unknown => vec![reply(
                msg::AVAILABLE,
                vec![Field::number(request.kind as u32), Field::number(0)],
            )],
        },
    }
}

/// One session with a deck: the greeting echoed, the setup answered with the
/// device number, each menu request with how many rows it has, each render
/// with the rows asked for. Ends on a teardown or any parse error.
pub fn serve_conn(stream: TcpStream, library: &Library, device: Arc<AtomicU8>) {
    let _ = stream.set_nodelay(true);
    let mut reader = stream.try_clone().unwrap();
    let mut writer = stream;

    // Greeting: the client sends a lone u32 field (1); echo it.
    let mut hello = Vec::new();
    match Field::read(&mut reader) {
        Ok(field) => field.append(&mut hello),
        Err(_) => return,
    }
    if writer.write_all(&hello).is_err() {
        return;
    }

    let mut pending: Vec<Item> = Vec::new();
    loop {
        let request = match Message::read(&mut reader) {
            Ok(m) => m,
            Err(_) => return,
        };
        if request.kind == msg::TEARDOWN {
            return;
        }
        // The number this link actually holds, read each request so a
        // renumbering link's answers follow it.
        let device = device.load(Ordering::Relaxed);
        for m in dispatch(library, device, &request, &mut pending) {
            if writer.write_all(&m.encode()).is_err() {
                return;
            }
        }
    }
}

/// A dbserver serving one library. Bind it (ephemeral ports for tests), read
/// [`Server::port`], and stop it when done.
pub struct Server {
    library: Arc<Library>,
    device: Arc<AtomicU8>,
    discovery_port: u16,
    db_listener: Option<TcpListener>,
    discovery_listener: Option<TcpListener>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Server {
    /// A server on the given discovery port (12523 in production; 0 lets the
    /// test pick an ephemeral one).
    pub fn new(library: Arc<Library>) -> Server {
        Server::with_device(library, DEFAULT_DEVICE)
    }

    pub fn with_device(library: Arc<Library>, device: u8) -> Server {
        Server {
            library,
            device: Arc::new(AtomicU8::new(device)),
            discovery_port: 12523,
            db_listener: None,
            discovery_listener: None,
            stop: Arc::new(AtomicBool::new(false)),
            threads: Vec::new(),
        }
    }

    /// Override the discovery port (12523 in production), for tests that run
    /// on an ephemeral port.
    pub fn with_discovery_port(mut self, port: u16) -> Server {
        self.discovery_port = port;
        self
    }

    /// Answer setup as `device` from now on: a serving link holds its number
    /// after the server is bound, and a renumbering link moves it.
    pub fn set_device(&self, device: u8) {
        self.device.store(device, Ordering::Relaxed);
    }

    /// Bind the browse service (ephemeral port 0) and its port discovery.
    pub fn bind(&mut self) -> io::Result<()> {
        let db = TcpListener::bind(("0.0.0.0", 0))?;
        let discovery = TcpListener::bind(("0.0.0.0", self.discovery_port))?;

        self.db_listener = Some(db);
        self.discovery_listener = Some(discovery);
        self.spawn_accept();
        Ok(())
    }

    /// The port the browse service is answering on.
    pub fn port(&self) -> u16 {
        self.db_listener
            .as_ref()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())
            .unwrap_or(0)
    }

    fn spawn_accept(&mut self) {
        let db = self.db_listener.as_ref().unwrap().try_clone().unwrap();
        let library = self.library.clone();
        let device = self.device.clone();
        let stop = self.stop.clone();
        let handle = std::thread::Builder::new()
            .name("prodjlink-dbserver".into())
            .spawn(move || accept_loop(db, library, device, stop))
            .unwrap();
        self.threads.push(handle);

        let discovery = self
            .discovery_listener
            .as_ref()
            .unwrap()
            .try_clone()
            .unwrap();
        let db_port = self.port();
        let stop = self.stop.clone();
        let handle = std::thread::Builder::new()
            .name("prodjlink-dbserver-discovery".into())
            .spawn(move || discovery_loop(discovery, db_port, stop))
            .unwrap();
        self.threads.push(handle);
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Unblock the acceptors.
        self.db_listener = None;
        self.discovery_listener = None;
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(
    listener: TcpListener,
    library: Arc<Library>,
    device: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
) {
    let _ = listener.set_nonblocking(true);
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                // On macOS and iOS a connection inherits the listener's
                // non-blocking mode (on Linux it does not), and every read
                // of the session would fail at once.
                let _ = stream.set_nonblocking(false);
                let library = library.clone();
                let device = device.clone();
                std::thread::Builder::new()
                    .name("prodjlink-dbserver-conn".into())
                    .spawn(move || serve_conn(stream, &library, device))
                    .ok();
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
}

fn discovery_loop(listener: TcpListener, db_port: u16, stop: Arc<AtomicBool>) {
    let _ = listener.set_nonblocking(true);
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut len = [0u8; 4];
                if stream.read_exact(&mut len).is_err() {
                    continue;
                }
                let n = u32::from_be_bytes(len) as usize;
                let mut name = vec![0u8; n.min(64)];
                if stream.read_exact(&mut name).is_err() {
                    continue;
                }
                if name == b"RemoteDBServer\0" {
                    let _ = stream.write_all(&db_port.to_be_bytes());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cdb;
    use crate::library::MemorySource;

    fn library() -> Library {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fixture.cdb");
        let catalog = cdb::Catalog::open(std::path::Path::new(path)).unwrap();
        Library::from_catalog("fixture", &catalog, Arc::new(MemorySource::empty())).unwrap()
    }

    #[test]
    fn setup_is_answered_with_the_device_number() {
        let lib = library();
        let request = Message {
            txid: 7,
            kind: msg::SETUP,
            args: vec![Field::number(1), Field::number(0x14)],
        };
        let mut pending = Vec::new();
        let replies = dispatch(&lib, 17, &request, &mut pending);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].kind, msg::SETUP);
        assert_eq!(replies[0].arg(0), 17);
        assert_eq!(replies[0].arg(1), 0x14);
    }

    #[test]
    fn a_menu_is_paged_by_render() {
        let lib = library();
        let request = Message {
            txid: 2,
            kind: msg::ALL_TRACKS,
            args: vec![Field::number(0)],
        };
        let mut pending = Vec::new();
        let replies = dispatch(&lib, 17, &request, &mut pending);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].kind, msg::AVAILABLE);
        assert_eq!(replies[0].arg(1), 3); // three tracks

        let render = Message {
            txid: 3,
            kind: msg::RENDER,
            args: vec![
                Field::number(0),
                Field::number(0),
                Field::number(64),
                Field::number(0),
                Field::number(3),
                Field::number(0x0c),
                Field::number(1),
                Field::number(0),
            ],
        };
        let replies = dispatch(&lib, 17, &render, &mut pending);
        assert_eq!(replies[0].kind, msg::MENU_HEADER);
        assert_eq!(replies.len(), 3 + 2); // header + 3 items + footer
        assert_eq!(replies[1].kind, msg::ITEM);
        assert_eq!(replies[1].args.len(), 16);
        assert_eq!(replies.last().unwrap().kind, msg::FOOTER);
    }

    #[test]
    fn the_wire_round_trips_against_a_raw_client() {
        let lib = library();
        let rapture_id = lib
            .tracks()
            .iter()
            .find(|t| t.title.contains("Sister Saviour"))
            .unwrap()
            .id;
        let mut server = Server::with_device(Arc::new(lib), 17);
        server.bind().unwrap();
        let port = server.port();
        assert!(port != 0);

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut reader = stream.try_clone().unwrap();

        // Greeting.
        let mut hello = Vec::new();
        Field::number(1).append(&mut hello);
        stream.write_all(&hello).unwrap();
        assert_eq!(Field::read(&mut reader).unwrap().number, 1);

        // Setup.
        let setup = Message {
            txid: 0xffff_fffe,
            kind: msg::SETUP,
            args: vec![Field::number(1), Field::number(0x14)],
        };
        stream.write_all(&setup.encode()).unwrap();
        let reply = Message::read(&mut reader).unwrap();
        assert_eq!(reply.kind, msg::SETUP);
        assert_eq!(reply.arg(0), 17);

        // Open all tracks.
        let menu = Message {
            txid: 10,
            kind: msg::ALL_TRACKS,
            args: vec![Field::number(0)],
        };
        stream.write_all(&menu.encode()).unwrap();
        let avail = Message::read(&mut reader).unwrap();
        assert_eq!(avail.kind, msg::AVAILABLE);
        assert_eq!(avail.arg(1), 3);

        // Render them.
        let render = Message {
            txid: 11,
            kind: msg::RENDER,
            args: vec![
                Field::number(0),
                Field::number(0),
                Field::number(64),
                Field::number(0),
                Field::number(3),
                Field::number(0x0c),
                Field::number(1),
                Field::number(0),
            ],
        };
        stream.write_all(&render.encode()).unwrap();
        let header = Message::read(&mut reader).unwrap();
        assert_eq!(header.kind, msg::MENU_HEADER);
        let mut items = Vec::new();
        loop {
            let m = Message::read(&mut reader).unwrap();
            if m.kind == msg::FOOTER {
                break;
            }
            items.push(m);
        }
        assert_eq!(items.len(), 3);

        // Artwork and analysis for the analysed track, by its id.
        let artwork = Message {
            txid: 12,
            kind: msg::ARTWORK,
            args: vec![Field::number(0), Field::number(rapture_id)],
        };
        stream.write_all(&artwork.encode()).unwrap();
        let art = Message::read(&mut reader).unwrap();
        assert_eq!(art.kind, msg::ARTWORK_REPLY);
        let blob = art
            .args
            .iter()
            .find(|a| a.kind == crate::dbserver::kind::BLOB)
            .unwrap();
        assert!(!blob.blob.is_empty());

        // Beat grid for the same track.
        let grid = Message {
            txid: 13,
            kind: msg::BEAT_GRID,
            args: vec![Field::number(0), Field::number(rapture_id)],
        };
        stream.write_all(&grid.encode()).unwrap();
        let grid_reply = Message::read(&mut reader).unwrap();
        assert_eq!(grid_reply.kind, msg::BEAT_GRID_REPLY);
        let grid_blob = grid_reply
            .args
            .iter()
            .find(|a| a.kind == crate::dbserver::kind::BLOB)
            .unwrap();
        assert_eq!(grid_blob.blob.len(), 20 + 830 * 16);

        server.stop();
    }

    #[test]
    fn a_server_answers_setup_with_the_number_it_was_set_to() {
        let lib = library();
        let mut server = Server::with_device(Arc::new(lib), 17).with_discovery_port(0);
        server.bind().unwrap();
        let port = server.port();
        server.set_device(41);

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut reader = stream.try_clone().unwrap();

        let mut hello = Vec::new();
        Field::number(1).append(&mut hello);
        stream.write_all(&hello).unwrap();
        assert_eq!(Field::read(&mut reader).unwrap().number, 1);

        let setup = Message {
            txid: 0xffff_fffe,
            kind: msg::SETUP,
            args: vec![Field::number(1), Field::number(0x14)],
        };
        stream.write_all(&setup.encode()).unwrap();
        let reply = Message::read(&mut reader).unwrap();
        assert_eq!(reply.kind, msg::SETUP);
        assert_eq!(reply.arg(0), 41);

        server.stop();
    }

    #[test]
    fn port_discovery_answers_the_service_name() {
        let lib = library();
        let mut server = Server::with_device(Arc::new(lib), 17).with_discovery_port(0);
        server.bind().unwrap();
        let discovery_port = server
            .discovery_listener
            .as_ref()
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut stream = TcpStream::connect(("127.0.0.1", discovery_port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(&crate::dbserver::port_query()).unwrap();
        let mut port = [0u8; 2];
        stream.read_exact(&mut port).unwrap();
        assert_eq!(u16::from_be_bytes(port), server.port());
        server.stop();
    }
}
