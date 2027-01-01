//! Which of the phone's networks is which, and the codes that get another
//! phone onto the tracker: join the droid's own wifi, then open the page.
//!
//! The phone can be on three networks at once: a venue's wifi (the station),
//! a hotspot of its own, and whatever is on its USB-C ethernet (the decks, a
//! stream's uplink). The servers listen on all of them; this says which
//! address belongs to which, for the codes and the status line.

use prodjlink::Announce;
use std::net::Ipv4Addr;

/// An interface as `getifaddrs` lists it: its name, and its IPv4 address when
/// it has one.
pub type Interface = (String, Option<Ipv4Addr>);

fn real(ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_unspecified()
}

fn wired_name(name: &str) -> bool {
    name.starts_with("eth") || name.starts_with("usb") || name.starts_with("en")
}

fn cellular_name(name: &str) -> bool {
    name.starts_with("rmnet") || name.starts_with("ccmni") || name.starts_with("pdp")
}

/// The address the tracker is reached at when nothing else is known: the
/// venue's wifi (`wlan0` first, then any wifi interface that is not the
/// hotspot's), else the ethernet's, else any real one that is not cellular.
pub fn station(all: &[Interface], hotspot: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    let with = |pick: &dyn Fn(&str) -> bool| {
        all.iter()
            .filter(|(name, _)| pick(name))
            .filter_map(|(_, ip)| *ip)
            .find(|ip| real(*ip) && Some(*ip) != hotspot)
    };
    with(&|n| n == "wlan0")
        .or_else(|| with(&|n| n.starts_with("wlan")))
        .or_else(|| with(&wired_name))
        .or_else(|| with(&|n| !cellular_name(n)))
}

fn tunnel_name(name: &str) -> bool {
    ["tun", "tap", "wg", "ppp", "ipsec", "utun"].iter().any(|p| name.starts_with(p))
}

/// Every address the servers are reached at, and every network a broadcast
/// should go out on: each interface's real address, once, but cellular's
/// and a VPN's (a tunnel is a way out, not a room with lights in it).
pub fn reachable(all: &[Interface]) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for (name, ip) in all {
        let local = !cellular_name(name) && !tunnel_name(name);
        if let Some(ip) = ip.filter(|ip| real(*ip) && local) {
            if !out.contains(&ip) {
                out.push(ip);
            }
        }
    }
    out
}

/// The ethernet: its name, and its address when it has been given one. A
/// cable with no address is the decks' network with nobody handing them out.
pub fn wired(all: &[Interface]) -> Option<Interface> {
    let named: Vec<&Interface> = all.iter().filter(|(n, _)| wired_name(n)).collect();
    named
        .iter()
        .find(|(_, ip)| ip.is_some_and(real))
        .or(named.first())
        .map(|i| (*i).clone())
}

/// The hotspot's own address: on an interface that was not there (or had no
/// address) `before` it came up, and is neither the ethernet nor cellular;
/// failing that, one with a soft access point's name.
pub fn hotspot(all: &[Interface], before: &[Interface]) -> Option<Ipv4Addr> {
    let had = |name: &str| before.iter().any(|(n, ip)| n == name && ip.is_some());
    let fresh = all
        .iter()
        .filter(|(n, _)| !had(n) && !wired_name(n) && !cellular_name(n))
        .filter_map(|(_, ip)| *ip)
        .find(|ip| real(*ip));
    fresh.or_else(|| {
        all.iter()
            .filter(|(n, _)| {
                n.starts_with("ap") || n.starts_with("swlan") || n.starts_with("softap")
            })
            .filter_map(|(_, ip)| *ip)
            .find(|ip| real(*ip))
    })
}

/// What a camera reads to join a wifi network: the `WIFI:` code, its special
/// characters escaped.
pub fn wifi_join(ssid: &str, passphrase: &str) -> String {
    let esc = |s: &str| {
        let mut out = String::new();
        for c in s.chars() {
            if matches!(c, '\\' | ';' | ',' | '"' | ':') {
                out.push('\\');
            }
            out.push(c);
        }
        out
    };
    format!("WIFI:T:WPA;S:{};P:{};;", esc(ssid), esc(passphrase))
}

/// One line saying where the phone is: each network and its address.
pub fn summary(all: &[Interface], hotspot: Option<Ipv4Addr>) -> String {
    let mut parts = Vec::new();
    match station(all, hotspot) {
        Some(ip) if wired(all).is_none_or(|(_, w)| w != Some(ip)) => {
            parts.push(format!("WIFI {ip}"));
        }
        _ => parts.push("WIFI none".into()),
    }
    if let Some(ip) = hotspot {
        parts.push(format!("HOTSPOT {ip}"));
    }
    match wired(all) {
        Some((_, Some(ip))) => parts.push(format!("ETHERNET {ip}")),
        Some((_, None)) => parts.push("ETHERNET no address".into()),
        None => {}
    }
    // a network nobody named (a hotspot the phone's settings started): the
    // servers answer there too, so it is said
    let named = [station(all, hotspot), hotspot, wired(all).and_then(|(_, ip)| ip)];
    for ip in reachable(all) {
        if !named.contains(&Some(ip)) {
            parts.push(format!("ALSO {ip}"));
        }
    }
    parts.join("  ·  ")
}

/// What iOS is known to mean by what it did with a broadcast: it takes one
/// from an app signed with the multicast entitlement, and refuses the rest
/// with EHOSTUNREACH, as it does every send on the local network when the
/// person has switched Local Network off for the app. A send it holds is
/// most likely waiting on that answer.
pub fn ios_says(broadcast: &Announce) -> &'static [&'static str] {
    match broadcast {
        Announce::Going { .. } => &["  iOS allows it: multicast entitlement"],
        Announce::Refused(r) if r.name() == Some("EHOSTUNREACH") => &[
            "  iOS: no multicast entitlement, or",
            "  Local Network is off for V1Z",
        ],
        Announce::Held { .. } => &["  iOS: is Local Network allowed for V1Z?"],
        _ => &[],
    }
}

/// The link's report as an iPhone shows it: what iOS did with the announce
/// under the line that says where it goes. Before the link has announced (no
/// player heard yet, which a refused phone may never do), what iOS did with
/// `probe`, one broadcast sent to find out, under this device's line.
pub fn ios_report(
    mut report: Vec<String>,
    announce: &Announce,
    probe: Option<&(Ipv4Addr, Announce)>,
) -> Vec<String> {
    let says = |a: &Announce| ios_says(a).iter().map(|l| (*l).to_string());
    if *announce != Announce::Unsent {
        if let Some(at) = report.iter().position(|l| l.starts_with("  announcing to ")) {
            let at = (at + 2).min(report.len());
            report.splice(at..at, says(announce));
        }
    } else if let Some((to, sent)) = probe {
        let mut lines = sent.lines(*to);
        lines[0] = format!("  broadcast to {to}");
        lines.extend(says(sent));
        let at = 2.min(report.len());
        report.splice(at..at, lines);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ifs(list: &[(&str, Option<[u8; 4]>)]) -> Vec<Interface> {
        list.iter()
            .map(|(n, ip)| ((*n).to_owned(), ip.map(Ipv4Addr::from)))
            .collect()
    }

    #[test]
    fn the_station_is_the_venue_wifi() {
        let all = ifs(&[
            ("lo", Some([127, 0, 0, 1])),
            ("rmnet0", Some([10, 9, 8, 7])),
            ("wlan2", Some([192, 168, 43, 1])),
            ("wlan0", Some([192, 168, 50, 3])),
            ("eth0", Some([192, 168, 1, 20])),
        ]);
        let spot = Some(Ipv4Addr::new(192, 168, 43, 1));
        assert_eq!(station(&all, spot), Some(Ipv4Addr::new(192, 168, 50, 3)));
        // no wlan0: another wifi interface, never the hotspot's own
        let no_sta = ifs(&[
            ("wlan2", Some([192, 168, 43, 1])),
            ("eth0", Some([192, 168, 1, 20])),
        ]);
        assert_eq!(station(&no_sta, spot), Some(Ipv4Addr::new(192, 168, 1, 20)));
        // only cellular: nothing a tracker could reach
        assert_eq!(
            station(&ifs(&[("rmnet0", Some([10, 9, 8, 7]))]), None),
            None
        );
        assert_eq!(station(&[], None), None);
    }

    #[test]
    fn the_wire_with_and_without_an_address() {
        assert_eq!(wired(&ifs(&[("wlan0", Some([10, 0, 0, 2]))])), None);
        // the decks' network with nobody handing out addresses
        let bare = ifs(&[("wlan0", Some([10, 0, 0, 2])), ("eth0", None)]);
        assert_eq!(wired(&bare), Some(("eth0".into(), None)));
        let up = ifs(&[("eth0", None), ("eth1", Some([192, 168, 9, 1]))]);
        assert_eq!(
            wired(&up),
            Some(("eth1".into(), Some(Ipv4Addr::new(192, 168, 9, 1))))
        );
    }

    #[test]
    fn the_hotspot_is_the_interface_that_came_up() {
        let before = ifs(&[
            ("wlan0", Some([192, 168, 50, 3])),
            ("eth0", None),
            ("wlan1", None),
        ]);
        let after = ifs(&[
            ("wlan0", Some([192, 168, 50, 3])),
            ("eth0", Some([192, 168, 9, 1])),
            ("wlan1", Some([192, 168, 232, 1])),
        ]);
        // the ethernet coming up at the same moment is not the hotspot
        assert_eq!(
            hotspot(&after, &before),
            Some(Ipv4Addr::new(192, 168, 232, 1))
        );
        // nothing new: fall back to a soft access point's name
        let named = ifs(&[
            ("wlan0", Some([192, 168, 50, 3])),
            ("ap0", Some([192, 168, 5, 1])),
        ]);
        assert_eq!(hotspot(&named, &named), Some(Ipv4Addr::new(192, 168, 5, 1)));
        assert_eq!(hotspot(&before, &before), None);
    }

    #[test]
    fn the_join_code_escapes_what_wifi_codes_reserve() {
        assert_eq!(
            wifi_join("AndroidShare_1234", "abc123"),
            "WIFI:T:WPA;S:AndroidShare_1234;P:abc123;;"
        );
        assert_eq!(
            wifi_join("a;b", r#"p:"\,"#),
            r#"WIFI:T:WPA;S:a\;b;P:p\:\"\\\,;;"#
        );
    }

    #[test]
    fn every_network_but_cellular_is_reachable() {
        let all = ifs(&[
            ("lo", Some([127, 0, 0, 1])),
            ("rmnet0", Some([10, 9, 8, 7])),
            ("wlan0", Some([192, 168, 50, 3])),
            ("wlan1", Some([10, 112, 153, 85])),
            ("eth0", None),
            ("eth1", Some([192, 168, 9, 1])),
            ("dummy0", Some([192, 168, 9, 1])),
            ("tun0", Some([10, 66, 0, 7])),
            ("wg0", Some([10, 66, 0, 8])),
        ]);
        let want = [[192, 168, 50, 3], [10, 112, 153, 85], [192, 168, 9, 1]].map(Ipv4Addr::from);
        assert_eq!(reachable(&all), want);
        assert!(reachable(&[]).is_empty());
        // a wifi the app did not start is named beside the venue's
        assert_eq!(
            summary(&all[2..4], None),
            "WIFI 192.168.50.3  ·  ALSO 10.112.153.85"
        );
    }

    #[test]
    fn the_summary_names_each_network() {
        let all = ifs(&[
            ("wlan0", Some([192, 168, 50, 3])),
            ("wlan1", Some([192, 168, 232, 1])),
            ("eth0", None),
        ]);
        let spot = Some(Ipv4Addr::new(192, 168, 232, 1));
        assert_eq!(
            summary(&all, spot),
            "WIFI 192.168.50.3  ·  HOTSPOT 192.168.232.1  ·  ETHERNET no address"
        );
        // on the wire alone, the wire is not called wifi
        let wire = ifs(&[("eth0", Some([192, 168, 9, 1]))]);
        assert_eq!(summary(&wire, None), "WIFI none  ·  ETHERNET 192.168.9.1");
    }

    fn refused(name: &str) -> Announce {
        let errno = (1..200).find(|n| prodjlink::link::errno_name(*n) == Some(name)).unwrap();
        Announce::Refused(prodjlink::Refusal::of(&std::io::Error::from_raw_os_error(errno)))
    }

    fn lines(list: &[&str]) -> Vec<String> {
        list.iter().map(|l| (*l).to_string()).collect()
    }

    #[test]
    fn an_iphone_says_what_the_entitlement_gave() {
        let joined = lines(&[
            "THIS DEVICE",
            "   5  DEADVIZ  192.168.1.23",
            "  announcing to 192.168.1.255",
            "  going out",
            "DEVICES",
        ]);
        assert_eq!(
            ios_report(joined, &Announce::Going { packets: 9 }, None),
            lines(&[
                "THIS DEVICE",
                "   5  DEADVIZ  192.168.1.23",
                "  announcing to 192.168.1.255",
                "  going out",
                "  iOS allows it: multicast entitlement",
                "DEVICES",
            ])
        );
    }

    #[test]
    fn an_iphone_says_the_refusal_where_the_announce_is() {
        let no = refused("EHOSTUNREACH");
        let Announce::Refused(r) = &no else { unreachable!() };
        let state = format!("  REFUSED: {r}");
        let joined = lines(&[
            "THIS DEVICE",
            "   5  DEADVIZ  192.168.1.23",
            "  announcing to 192.168.1.255",
            &state,
        ]);
        let out = ios_report(joined, &no, None);
        assert_eq!(out[3], state);
        assert!(state.starts_with("  REFUSED: EHOSTUNREACH (errno "), "{state}");
        assert_eq!(
            out[4..],
            lines(&["  iOS: no multicast entitlement, or", "  Local Network is off for V1Z"])
        );
        // another errno is the system's to name: nothing is guessed about it
        assert!(ios_says(&refused("ENETDOWN")).is_empty());
        assert_eq!(
            ios_says(&Announce::Held { seconds: 12 }),
            ["  iOS: is Local Network allowed for V1Z?"]
        );
    }

    #[test]
    fn an_iphone_that_hears_no_player_still_says_what_ios_did() {
        let waiting = lines(&["THIS DEVICE", "  waiting to hear a player", "DEVICES"]);
        let to = Ipv4Addr::new(192, 168, 1, 255);
        let out = ios_report(waiting.clone(), &Announce::Unsent, Some(&(to, refused("EHOSTUNREACH"))));
        assert_eq!(out[..3], lines(&["THIS DEVICE", "  waiting to hear a player", "  broadcast to 192.168.1.255"]));
        assert!(out[3].starts_with("  REFUSED: EHOSTUNREACH"));
        assert_eq!(out[6], "DEVICES");
        let out = ios_report(waiting.clone(), &Announce::Unsent, Some(&(to, Announce::Going { packets: 1 })));
        assert_eq!(
            out[2..5],
            lines(&["  broadcast to 192.168.1.255", "  going out", "  iOS allows it: multicast entitlement"])
        );
        assert_eq!(ios_report(waiting.clone(), &Announce::Unsent, None), waiting);
    }

    #[test]
    fn every_line_an_iphone_adds_fits_its_drawer() {
        let to = Ipv4Addr::new(192, 168, 100, 255);
        for sent in [
            Announce::Going { packets: 1 },
            Announce::Held { seconds: 86_400 },
            refused("EHOSTUNREACH"),
            refused("EADDRNOTAVAIL"),
        ] {
            for line in ios_report(vec!["THIS DEVICE".into(), "  waiting".into()], &Announce::Unsent, Some(&(to, sent))) {
                assert!(line.len() <= 40, "{line}");
            }
        }
    }
}
