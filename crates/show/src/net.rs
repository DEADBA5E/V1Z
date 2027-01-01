//! The phone's interfaces, as `getifaddrs` lists them: every interface once,
//! with its IPv4 address when it has one. `droid::net` says which is which.

use droid::net::Interface;
use std::net::{Ipv4Addr, UdpSocket};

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
/// went, and whether it was taken. `None` with no network to send on. Every
/// call sends from the same socket while the station's address stands: iOS
/// can take a socket's first broadcast and refuse the ones after it, and it
/// is the later ones that say what a device announcing ten times a second gets.
pub fn try_broadcast() -> Option<(Ipv4Addr, prodjlink::Announce)> {
    static FROM: std::sync::Mutex<Option<(Ipv4Addr, UdpSocket)>> = std::sync::Mutex::new(None);
    let from = station()?;
    let to = prodjlink::link::guess_broadcast(from);
    let mut held = FROM.lock().unwrap();
    if held.as_ref().is_none_or(|(ip, _)| *ip != from) {
        *held = match broadcaster(from) {
            Ok(socket) => Some((from, socket)),
            Err(e) => return Some((to, said(Err(e)))),
        };
    }
    let (_, socket) = held.as_ref()?;
    *TRYING.lock().unwrap() = Some(to);
    let sent = SENDING.send(|| socket.send_to(&[0], (to, DISCARD)));
    Some((to, said(sent)))
}

static SENDING: prodjlink::Sending = prodjlink::Sending::new();
static TRYING: std::sync::Mutex<Option<Ipv4Addr>> = std::sync::Mutex::new(None);

/// The broadcast [`try_broadcast`] sent that the system has neither taken nor
/// refused: where it was going, and for how long it has been held.
pub fn broadcast_held() -> Option<(Ipv4Addr, prodjlink::Announce)> {
    let seconds = SENDING.held(std::time::Instant::now())?;
    let to = (*TRYING.lock().unwrap())?;
    Some((to, prodjlink::Announce::Held { seconds }))
}

const DISCARD: u16 = 9;

fn broadcaster(from: Ipv4Addr) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind((from, 0))?;
    socket.set_broadcast(true)?;
    Ok(socket)
}

fn said(sent: std::io::Result<usize>) -> prodjlink::Announce {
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
        let heard = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let to = heard.local_addr().unwrap();
        let from = broadcaster(Ipv4Addr::LOCALHOST).unwrap();
        assert!(from.broadcast().unwrap());
        assert_eq!(said(from.send_to(&[0], to)), Announce::Going { packets: 1 });
        let mut buf = [1u8; 4];
        assert_eq!(heard.recv(&mut buf).unwrap(), 1);
    }

    #[test]
    fn a_broadcast_the_system_refuses_keeps_its_errno() {
        // ! An address this host does not have cannot be sent from: EADDRNOTAVAIL.
        let Announce::Refused(r) = said(broadcaster(Ipv4Addr::new(192, 0, 2, 77)).map(|_| 0)) else {
            panic!("sent from an address this host does not have");
        };
        assert_eq!(r.name(), Some("EADDRNOTAVAIL"));
        assert!(r.to_string().starts_with("EADDRNOTAVAIL (errno "), "{r}");
    }
}
