//! The phone's interfaces, as `getifaddrs` lists them: every interface once,
//! with its IPv4 address when it has one. `droid::net` says which is which.

use droid::net::Interface;
use std::net::Ipv4Addr;

pub fn interfaces() -> Vec<Interface> {
    let mut out: Vec<Interface> = Vec::new();
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    // ! `getifaddrs` fills `head` with a list this function frees below.
    if unsafe { libc::getifaddrs(&mut head) } != 0 {
        return out;
    }
    let mut cur = head;
    while !cur.is_null() {
        // ! `cur` is a live node of the list `getifaddrs` returned.
        let ifa = unsafe { &*cur };
        cur = ifa.ifa_next;
        if ifa.ifa_name.is_null() {
            continue;
        }
        // ! `ifa_name` is a NUL-terminated string owned by the list.
        let name = unsafe { std::ffi::CStr::from_ptr(ifa.ifa_name) }
            .to_string_lossy()
            .into_owned();
        let mut ip = None;
        if !ifa.ifa_addr.is_null() {
            // ! `ifa_addr` points at a sockaddr of the family it names.
            let addr = unsafe { &*ifa.ifa_addr };
            if addr.sa_family as libc::c_int == libc::AF_INET {
                let sin = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in) };
                ip = Some(Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr)));
            }
        }
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(known) => known.1 = known.1.or(ip),
            None => out.push((name, ip)),
        }
    }
    // ! `head` came from `getifaddrs` and is freed exactly once.
    unsafe { libc::freeifaddrs(head) };
    out
}

/// The address the tracker's link and code name: the venue's wifi, else the wire.
pub fn station() -> Option<Ipv4Addr> {
    droid::net::station(&interfaces(), crate::hotspot::address())
}
