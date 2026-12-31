//! Serve a music library over the link: a device that announces media and
//! answers a player's browse and load. It ties the halves together, the same
//! way a `.cdb` server does, for the folder and USB sources:
//!
//! - [`crate::source`] reads the library (a folder or a rekordbox USB
//!   export) into a [`crate::library::Library`].
//! - [`crate::server`] answers the dbserver menu, list and track queries.
//! - [`crate::nfsd`] serves the audio, cover art and analysis over NFS.
//!
//! The announcement is [`Link`]'s: it joins as a virtual player and answers a
//! player's "what media have you" with a rekordbox collection on slot 4, so
//! a CDJ lists it as a LINK source and browses it.

use crate::library::Library;
use crate::link::Link;
use std::io;
use std::path::Path;
use std::sync::Arc;

/// Where a rekordbox device answers the NFS portmapper (slot 4).
pub const PORTMAP: u16 = 50111;
/// Where a player asks a device for its dbserver port.
pub const DBSERVER_QUERY: u16 = 12523;

/// A library being served: the two servers, and the library they answer from.
pub struct Serve {
    /// The library, shared with the dbserver and NFS servers.
    pub library: Arc<Library>,
    dbserver: crate::server::Server,
    nfs: crate::nfsd::Server,
}

impl Serve {
    /// Serve a folder of audio files, each read by its tags.
    pub fn folder(path: &Path) -> io::Result<Serve> {
        Serve::with_library(crate::source::folder(path)?)
    }

    /// Serve a rekordbox USB export: `path` is the `PIONEER/` directory.
    pub fn usb(path: &Path) -> io::Result<Serve> {
        Serve::with_library(crate::source::usb(path)?)
    }

    /// Serve a library already read, on the link's standard ports.
    pub fn with_library(library: Library) -> io::Result<Serve> {
        Serve::with_ports(library, PORTMAP, DBSERVER_QUERY)
    }

    /// Serve a library on chosen ports: for tests, and hosts where the
    /// standard ports are taken.
    pub fn with_ports(library: Library, portmap: u16, discovery_port: u16) -> io::Result<Serve> {
        let library = Arc::new(library);
        let export = Arc::new(crate::nfsd::Export::new(library.clone()));
        let nfs = crate::nfsd::Server::spawn(export, portmap, vec!["/".to_string()])?;
        let mut dbserver = crate::server::Server::new(library.clone());
        dbserver = dbserver.with_discovery_port(discovery_port);
        dbserver.bind()?;
        Ok(Serve {
            library,
            dbserver,
            nfs,
        })
    }

    /// The port the dbserver protocol answers on (a player learns it through
    /// the port query).
    pub fn dbserver_port(&self) -> u16 {
        self.dbserver.port()
    }

    /// The port the NFS portmapper answers on.
    pub fn portmap(&self) -> u16 {
        self.nfs.portmap_port()
    }

    /// Join the link as a virtual player called `name`, announcing this
    /// media. The servers already answer; this is the announce half.
    pub fn link(&self, name: &str) -> io::Result<Link> {
        Link::spawn(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbserver::{msg, Client};
    use crate::library::{FileSource, Track};
    use std::collections::BTreeMap;
    use std::fs;
    use std::io;
    use std::time::Duration;

    /// A source whose bytes come late, or fail mid-read: the two behaviours a
    /// host's fetch can show while a deck reads.
    struct SlowSource {
        bytes: Vec<u8>,
        fail: bool,
    }

    impl FileSource for SlowSource {
        fn size(&self, _: &str) -> Option<u64> {
            Some(self.bytes.len() as u64)
        }

        fn read(&self, _: &str, offset: u64, length: usize) -> io::Result<Vec<u8>> {
            if self.fail {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "the fetch failed mid-read",
                ));
            }
            std::thread::sleep(Duration::from_millis(120)); // bytes arrive late
            let start = (offset as usize).min(self.bytes.len());
            let end = (start + length).min(self.bytes.len());
            Ok(self.bytes[start..end].to_vec())
        }
    }

    /// One track whose audio is served by `source`.
    fn streamed_library(source: Arc<dyn FileSource>, bytes: &[u8]) -> Library {
        let track = Track {
            id: 1,
            title: "Streamed".into(),
            artist: "Test Artist".into(),
            album: String::new(),
            genre: String::new(),
            label: String::new(),
            comment: String::new(),
            duration: 0,
            tempo: 12000,
            key: String::new(),
            year: 0,
            rating: 0,
            color: 0,
            file_name: "streamed.mp3".into(),
            file_ext: "mp3".into(),
            file_size: bytes.len() as u64,
            bitrate: 0,
            date_added: String::new(),
            remixer: String::new(),
            original_artist: String::new(),
        };
        let mut sizes = BTreeMap::new();
        sizes.insert(
            "/Contents/Test Artist/streamed.mp3".to_string(),
            bytes.len() as u64,
        );
        Library::from_tracks(
            "streamed",
            vec![track],
            Vec::new(),
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeMap::new(),
            sizes,
            source,
        )
    }

    /// The path row of a track-info menu: its NFS path and size, as a deck
    /// reads them before the NFS read.
    fn path_row(items: &[crate::dbserver::Message]) -> (String, u32) {
        for it in items.iter().filter(|it| it.args.len() > 6) {
            if it.arg(6) == 0x00 && it.args[3].string.starts_with('/') {
                return (it.args[3].string.clone(), it.arg(0));
            }
        }
        panic!("no path row in {items:?}")
    }

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new() -> TempDir {
            let mut p = std::env::temp_dir();
            p.push(format!(
                "prodjlink-serve-{}-{:x}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_folder_is_served_over_nfs_and_answered_over_dbserver() {
        let dir = TempDir::new();
        fs::write(dir.path().join("a.mp3"), b"ID3\x04\0\0\0\0audio").unwrap();
        let serve =
            Serve::with_ports(crate::source::folder(dir.path()).unwrap(), 51112, 12603).unwrap();
        assert_eq!(serve.library.tracks().len(), 1);
        assert_eq!(serve.portmap(), 51112);

        // The audio is readable over NFS at the library's path.
        let mut client =
            crate::nfs::Client::mount("127.0.0.1".parse().unwrap(), 51112, "/").unwrap();
        assert_eq!(
            client
                .read_file("/Contents/Unknown Artist/a.mp3", 100)
                .unwrap(),
            b"ID3\x04\0\0\0\0audio"
        );

        // The dbserver answered its own bind; the port is set and shared.
        assert!(serve.dbserver_port() != 0);
    }

    #[test]
    fn the_crates_own_client_browses_and_reads_through_the_source() {
        let bytes = b"ID3 fake streamed audio bytes".to_vec();
        let serve = Serve::with_ports(
            streamed_library(
                Arc::new(SlowSource {
                    bytes: bytes.clone(),
                    fail: false,
                }),
                &bytes,
            ),
            0, // an ephemeral NFS portmapper
            0, // an ephemeral dbserver port query
        )
        .unwrap();

        // Browse: the dbserver client lists the track and reports its path
        // and size without reading the bytes.
        let mut db = Client::dial_port(
            "127.0.0.1".parse().unwrap(),
            serve.dbserver_port(),
            17,
            Duration::from_secs(5),
        )
        .unwrap();
        let all = db.menu(msg::ALL_TRACKS, &[0]).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].arg(1), 1);
        let rmst = crate::dbserver::rmst(17, 2, 4, 1);
        let info = db.menu(msg::TRACK_INFO, &[rmst, 1]).unwrap();
        let (path, size) = path_row(&info);
        assert_eq!(path, "/Contents/Test Artist/streamed.mp3");
        assert_eq!(size, bytes.len() as u32);

        // Read: the nfs client mounts and reads the bytes late, through the
        // source, and gets the whole file.
        let mut nfs =
            crate::nfs::Client::mount("127.0.0.1".parse().unwrap(), serve.portmap(), "/").unwrap();
        assert_eq!(nfs.read_file(&path, 1 << 20).unwrap(), bytes);
    }

    #[test]
    fn a_source_that_fails_mid_read_is_an_io_error_not_a_dead_server() {
        let bytes = b"ID3 fake streamed audio bytes".to_vec();
        let serve = Serve::with_ports(
            streamed_library(
                Arc::new(SlowSource {
                    bytes: bytes.clone(),
                    fail: true,
                }),
                &bytes,
            ),
            0,
            12605,
        )
        .unwrap();
        let mut nfs =
            crate::nfs::Client::mount("127.0.0.1".parse().unwrap(), serve.portmap(), "/").unwrap();
        let err = nfs
            .read_file("/Contents/Test Artist/streamed.mp3", 1 << 20)
            .unwrap_err();
        assert!(err.to_string().contains("status 5"), "{err}");

        // The server still answers: a second read fails the same way, not a
        // dead server.
        let err2 = nfs
            .read_file("/Contents/Test Artist/streamed.mp3", 1 << 20)
            .unwrap_err();
        assert!(err2.to_string().contains("status 5"), "{err2}");
    }
}
