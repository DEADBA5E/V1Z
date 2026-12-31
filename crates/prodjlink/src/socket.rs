//! The socket options std does not expose: reuse-address and reuse-port, so
//! several sockets in the process — or another app on the device — can hold
//! the link's ports together. Declared by hand, unix only: the crate has no
//! dependencies, so the few libc calls the listener needs live here.

use std::io;
use std::net::{SocketAddrV4, UdpSocket};

/// Bind a UDP socket to `addr` with `SO_REUSEADDR` and `SO_REUSEPORT` set
/// before the bind, so a second socket can hold the port too. Both options
/// are needed: reuse-address alone lets a port be taken again once closed;
/// reuse-port lets a second socket bind while the first still holds it (every
/// socket on the port must ask for it).
pub(crate) fn bind(addr: SocketAddrV4) -> io::Result<UdpSocket> {
    #[cfg(unix)]
    {
        bind_unix(addr)
    }
    #[cfg(not(unix))]
    {
        UdpSocket::bind(addr)
    }
}

#[cfg(unix)]
fn bind_unix(addr: SocketAddrV4) -> io::Result<UdpSocket> {
    use std::os::fd::FromRawFd;

    type CInt = i32;
    type Socklen = u32;

    extern "C" {
        fn socket(domain: CInt, ty: CInt, protocol: CInt) -> CInt;
        fn setsockopt(
            sock: CInt,
            level: CInt,
            option: CInt,
            value: *const std::ffi::c_void,
            len: Socklen,
        ) -> CInt;
        fn bind(sock: CInt, addr: *const SockaddrIn, len: Socklen) -> CInt;
    }

    const AF_INET: CInt = 2;
    const SOCK_DGRAM: CInt = 2;

    // Apple's BSD sockets number these differently from Linux and Android's
    // (bionic), which share the Linux values.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    const SOL_SOCKET: CInt = 0xffff;
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    const SOL_SOCKET: CInt = 1;

    #[cfg(any(target_os = "macos", target_os = "ios"))]
    const SO_REUSEADDR: CInt = 0x0004;
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    const SO_REUSEADDR: CInt = 2;

    #[cfg(any(target_os = "macos", target_os = "ios"))]
    const SO_REUSEPORT: CInt = 0x0200;
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    const SO_REUSEPORT: CInt = 15;

    // `sockaddr_in`: Apple leads with a length byte and an 8-bit family;
    // Linux and Android lead with the 16-bit family.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SockaddrIn {
        sin_len: u8,
        sin_family: u8,
        sin_port: u16,
        sin_addr: [u8; 4],
        sin_zero: [u8; 8],
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SockaddrIn {
        sin_family: u16,
        sin_port: u16,
        sin_addr: [u8; 4],
        sin_zero: [u8; 8],
    }

    // SAFETY: socket(2) with the fixed arguments; the fd is checked and, once
    // wrapped, closed by the socket on error.
    let fd = unsafe { socket(AF_INET, SOCK_DGRAM, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let one: CInt = 1;
    let len = std::mem::size_of::<CInt>() as Socklen;
    for option in [SO_REUSEADDR, SO_REUSEPORT] {
        // SAFETY: setsockopt with SOL_SOCKET and an int option, a valid fd.
        let r = unsafe {
            setsockopt(
                fd,
                SOL_SOCKET,
                option,
                (&one as *const CInt).cast(),
                len,
            )
        };
        if r != 0 {
            // SAFETY: fd is still ours; close it and report the error.
            unsafe { UdpSocket::from_raw_fd(fd) };
            return Err(io::Error::last_os_error());
        }
    }
    let mut sa = SockaddrIn {
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        sin_len: std::mem::size_of::<SockaddrIn>() as u8,
        sin_family: AF_INET as _,
        sin_port: addr.port().to_be(),
        sin_addr: addr.ip().octets(),
        sin_zero: [0; 8],
    };
    // SAFETY: bind(2) with a valid fd and a valid sockaddr_in.
    let r = unsafe { bind(fd, &mut sa, std::mem::size_of::<SockaddrIn>() as Socklen) };
    if r != 0 {
        let e = io::Error::last_os_error();
        // SAFETY: fd is still ours; close it before returning.
        unsafe { UdpSocket::from_raw_fd(fd) };
        return Err(e);
    }
    // SAFETY: fd is a bound socket owned from here on.
    Ok(unsafe { UdpSocket::from_raw_fd(fd) })
}
