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

/// Send one byte to the discard port of everyone on the station's network,
/// to learn what the system does with a broadcast from this app: where it
/// went, and whether it was taken. `None` with no network to send on.
pub fn try_broadcast() -> Option<(Ipv4Addr, prodjlink::Announce)> {
    let from = station()?;
    let to = prodjlink::link::guess_broadcast(from);
    Some((to, broadcast(from, to, DISCARD)))
}

const DISCARD: u16 = 9;

fn broadcast(from: Ipv4Addr, to: Ipv4Addr, port: u16) -> prodjlink::Announce {
    let sent = std::net::UdpSocket::bind((from, 0))
        .and_then(|s| s.set_broadcast(true).map(|()| s))
        .and_then(|s| s.send_to(&[0], (to, port)));
    match sent {
        Ok(_) => prodjlink::Announce::Going { packets: 1 },
        Err(e) => prodjlink::Announce::Refused(prodjlink::Refusal::of(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodjlink::Announce;

    #[test]
    fn a_broadcast_the_system_takes_is_going_out() {
        let heard = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = heard.local_addr().unwrap().port();
        let sent = broadcast(Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, port);
        assert_eq!(sent, Announce::Going { packets: 1 });
        let mut buf = [1u8; 4];
        assert_eq!(heard.recv(&mut buf).unwrap(), 1);
    }

    #[test]
    fn a_broadcast_the_system_refuses_keeps_its_errno() {
        // ! An address this host does not have cannot be sent from: EADDRNOTAVAIL.
        let from = Ipv4Addr::new(192, 0, 2, 77);
        let Announce::Refused(r) = broadcast(from, Ipv4Addr::new(192, 0, 2, 255), DISCARD) else {
            panic!("sent from an address this host does not have");
        };
        assert_eq!(r.name(), Some("EADDRNOTAVAIL"));
        assert!(r.to_string().starts_with("EADDRNOTAVAIL (errno "), "{r}");
    }
}
