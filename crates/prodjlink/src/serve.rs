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
    use std::fs;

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
}
