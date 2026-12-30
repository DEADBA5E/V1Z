//! The decks' ethernet when the phone is a client on it (Wire.java watches for
//! it). A router on the wire hands the phone an address, and Android, finding
//! no internet there, keeps the wifi or the cell as its default network: a
//! socket that is not tied to the ethernet hears the decks' broadcasts and
//! answers them out the wifi. So every socket the link makes is tied to the
//! wire's network while there is one, and tied again when it comes and goes.
//!
//! With ethernet tethering the phone is the wire's router, Android has no such
//! network, the handle stays 0 and nothing is tied: the routes already lead to
//! the decks.

use hud::{Hub, Level};
use std::ffi::c_int;
use std::io;
use std::net::{SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

/// The wire network's handle (`Network.getNetworkHandle()`); 0 when there is
/// none, which is also the NDK's NETWORK_UNSPECIFIED.
static HANDLE: AtomicU64 = AtomicU64::new(0);
/// The link's sockets, for Wire.java's thread to reach when the wire changes.
static LIVE: Mutex<Weak<Wire>> = Mutex::new(Weak::new());

/// The sockets of one link. It lives in the link's hooks and ends with them,
/// and its copies of the listening sockets with it: a copy that outlived the
/// link would keep ports 50000 to 50002 taken.
struct Wire {
    hub: Arc<Hub>,
    /// Copies of the link's three listening sockets. A copy is the same
    /// socket to the system, so tying it ties the link's.
    listening: Mutex<Vec<UdpSocket>>,
}

#[cfg(target_os = "android")]
#[link(name = "android")]
unsafe extern "C" {
    /// `<android/multinetwork.h>`, API 23: send by `network`, or with 0 by
    /// the default routes again. 0 on success, else -1 and errno.
    fn android_setsocknetwork(network: u64, fd: c_int) -> c_int;
}

/// Tie the socket `fd` to the network `handle`; 0 unties it.
#[cfg(target_os = "android")]
fn tie(handle: u64, fd: c_int) -> io::Result<()> {
    // ! `fd` is a socket its caller holds open across this call.
    if unsafe { android_setsocknetwork(handle, fd) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Only Android has networks to pick from; a host's routes are all there is.
#[cfg(not(target_os = "android"))]
fn tie(_handle: u64, _fd: c_int) -> io::Result<()> {
    Ok(())
}

impl Wire {
    /// A UDP socket the link has just made. The listening ones are kept, to
    /// be tied again when the wire changes; the rest (a mount's, the one that
    /// finds the local address) are short-lived and made again after it.
    fn udp(&self, socket: &UdpSocket) {
        use prodjlink::port::{ANNOUNCE, BEAT, STATUS};
        let mut listening = self.listening.lock().unwrap();
        let port = socket.local_addr().map_or(0, |a| a.port());
        if [ANNOUNCE, BEAT, STATUS].contains(&port)
            && let Ok(copy) = socket.try_clone()
        {
            listening.push(copy);
        }
        // Read under the lock, so a change that lands now ties this one too.
        let handle = HANDLE.load(Ordering::Relaxed);
        if handle != 0
            && let Err(e) = tie(handle, socket.as_raw_fd())
        {
            self.warn(&e);
        }
    }

    /// Tie every listening socket to `handle`. True when all of them took it.
    fn tie_all(&self, handle: u64) -> bool {
        let listening = self.listening.lock().unwrap();
        let mut all = true;
        for socket in listening.iter() {
            if let Err(e) = tie(handle, socket.as_raw_fd()) {
                self.warn(&e);
                all = false;
            }
        }
        all
    }

    fn warn(&self, e: &io::Error) {
        self.hub.log(
            "link",
            Level::Warn,
            format!("can't send to the decks over their ethernet: {e}"),
        );
    }

    fn say(&self, up: bool) {
        let text = if up {
            "the decks' ethernet is a network of its own: sending to the decks over it"
        } else {
            "the decks' ethernet is no longer a network of its own: sending to the decks by the default routes"
        };
        self.hub.log("link", Level::Info, text);
    }
}

/// A TCP connection to a deck (its dbserver), leaving by the wire when it is
/// a network of its own. The link sets the timeouts and no-delay on what this
/// returns, as it does on a connection it makes itself.
fn connect(wire: &Wire, to: SocketAddrV4, timeout: Duration) -> io::Result<TcpStream> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    let handle = HANDLE.load(Ordering::Relaxed);
    // A network that has just gone can't be tied to: the default routes are
    // then the only chance, and what the link would have had without this.
    if handle != 0
        && let Err(e) = tie(handle, socket.as_raw_fd())
    {
        wire.warn(&e);
    }
    socket.connect_timeout(&SocketAddr::V4(to).into(), timeout)?;
    Ok(socket.into())
}

/// How the link joins on this phone: every socket it makes is told to the
/// wire, and what the link traces goes to the hub's log.
pub fn config(name: &str, hub: &Arc<Hub>) -> prodjlink::Config {
    let wire = Arc::new(Wire {
        hub: hub.clone(),
        listening: Mutex::new(Vec::new()),
    });
    *LIVE.lock().unwrap() = Arc::downgrade(&wire);
    // Wire.java may have found the network before the link was made.
    if HANDLE.load(Ordering::Relaxed) != 0 {
        wire.say(true);
    }
    let mut cfg = prodjlink::Config::new(name);
    let (udp, tcp, log) = (wire.clone(), wire, hub.clone());
    cfg.udp = Some(Arc::new(move |socket| udp.udp(socket)));
    cfg.tcp = Some(Arc::new(move |to, timeout| connect(&tcp, to, timeout)));
    // Where the link stands (waiting for a player, the address it joined
    // from, an address that moved) is otherwise said nowhere.
    cfg.trace = Some(Arc::new(move |line| log.log("link", Level::Info, line)));
    cfg
}

/// The stream's media socket (a copy: the same socket to the system).
static MEDIA: Mutex<Vec<UdpSocket>> = Mutex::new(Vec::new());
/// Which network the stream's media leaves by, an index into [`OVER`].
static OVER_PICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static OVER_FILE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
/// AUTO is the wire while it is a network of its own, else the default
/// routes; WIRE says the same out loud; WIFI is always the default routes
/// (the wifi, or the phone's own hotspot).
pub const OVER: [&str; 3] = ["AUTO", "WIRE", "WIFI"];

pub fn over() -> &'static str {
    OVER[OVER_PICK.load(Ordering::Relaxed).min(2)]
}

/// The network the media is tied to now: 0 is the default routes.
fn media_handle() -> u64 {
    match over() {
        "WIFI" => 0,
        _ => HANDLE.load(Ordering::Relaxed),
    }
}

/// Whether the wire is a network of its own now.
pub fn up() -> bool {
    HANDLE.load(Ordering::Relaxed) != 0
}

/// The network the media leaves by now, in words.
pub fn over_now() -> &'static str {
    if media_handle() != 0 {
        "the wire"
    } else {
        "the default network"
    }
}

fn tie_media() {
    let handle = media_handle();
    for socket in MEDIA.lock().unwrap().iter() {
        let _ = tie(handle, socket.as_raw_fd());
    }
}

pub fn set_over(name: &str) {
    let Some(i) = OVER.iter().position(|o| *o == name) else {
        return;
    };
    OVER_PICK.store(i, Ordering::Relaxed);
    if let Some(file) = OVER_FILE.lock().unwrap().as_ref() {
        let _ = std::fs::write(file, name);
    }
    tie_media();
}

pub fn restore(file: std::path::PathBuf) {
    if let Ok(kept) = std::fs::read_to_string(&file)
        && let Some(i) = OVER.iter().position(|o| *o == kept.trim())
    {
        OVER_PICK.store(i, Ordering::Relaxed);
    }
    *OVER_FILE.lock().unwrap() = Some(file);
    tie_media();
}

/// The stream's media socket, just made. While the wire is a network of its
/// own the viewer that matters is on it (the venue's mixer of pictures), and
/// an untied socket would answer it out the wifi; so the media leaves by the
/// wire then. A viewer on the wifi gets no picture meanwhile.
pub fn media(socket: &UdpSocket) {
    let mut media = MEDIA.lock().unwrap();
    if let Ok(copy) = socket.try_clone() {
        media.push(copy);
    }
    let handle = media_handle();
    if handle != 0 {
        let _ = tie(handle, socket.as_raw_fd());
    }
}

/// The wire's network has come (`handle`) or gone (0).
fn set(handle: u64) {
    let live = LIVE.lock().unwrap().upgrade();
    let was = HANDLE.swap(handle, Ordering::Relaxed);
    tie_media();
    let Some(wire) = live else { return };
    if wire.tie_all(handle) && (was != 0) != (handle != 0) {
        wire.say(handle != 0);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_deadv1z_tv_Wire_wire(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    handle: i64,
) {
    set(handle as u64);
}
