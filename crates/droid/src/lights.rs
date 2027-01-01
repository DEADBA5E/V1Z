//! What the lights move to: the lead deck, else the microphone's tape. The
//! android crate reads the lead from V1Z's hub and the tape from `mic`, and
//! hands the choice back to V1Z's `dmx` rig; the choice itself is pure.

use prodjlink::Refusal;
use std::net::Ipv4Addr;

/// What the rig moves to: a beat phase, a tempo, a low band and whether it is
/// playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Music {
    pub beats: f64,
    pub bpm: f32,
    pub low: f32,
    pub playing: bool,
}

/// The lead deck wins; with no lead, the microphone's tape; with neither,
/// nothing moves.
pub fn music(lead: Option<Music>, mic: Option<Music>) -> Option<Music> {
    lead.or(mic)
}

/// The tape's beat phase for the lights: fractional beats from its anchor,
/// the same count `mic::beats` gives.
pub fn mic_music(beats: f64, bpm: f32, low: f32) -> Music {
    Music {
        beats,
        bpm,
        low,
        playing: true,
    }
}

/// Where the USB DMX adapter stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapter {
    /// None seen, or none answered for yet.
    None,
    /// The user refused it.
    Blocked,
    Connected,
    /// It was sending and came away.
    Unplugged,
}

/// What the LIGHTS switch is called, so a dark fixture is explained where
/// the switch is: a prompt waiting at the phone comes first, then the USB
/// output switched off (the adapter may be plugged in and allowed, and still
/// nothing is sent), then the adapter's own state. With no adapter, Art-Net
/// is named when it is what carries the lights.
pub fn label(adapter: Adapter, usb: bool, asking: bool, artnet: bool) -> &'static str {
    match adapter {
        _ if asking => "LIGHTS: ANSWER THE PHONE'S PROMPT",
        Adapter::Blocked => "LIGHTS: NOT ALLOWED",
        _ if !usb && artnet => "LIGHTS: ART-NET, USB OFF",
        _ if !usb => "LIGHTS: USB OFF",
        Adapter::Unplugged => "LIGHTS: UNPLUGGED",
        Adapter::Connected => "LIGHTS: CONNECTED",
        Adapter::None if artnet => "LIGHTS: ART-NET",
        Adapter::None => "LIGHTS",
    }
}

/// What the ART-NET switch is called: off it is only its name; on, where the
/// packets leave from, or the error the system refused them with (an iPhone
/// signed without the multicast entitlement is refused every broadcast), or
/// for how many seconds the system has `held` a send without returning.
pub fn artnet_label(on: bool, from: &[(Ipv4Addr, Option<Refusal>)], held: Option<u64>) -> String {
    if !on {
        return "ART-NET".into();
    }
    if let Some(seconds) = held {
        return format!("ART-NET: HELD BY THE SYSTEM FOR {seconds} S");
    }
    if let Some(refusal) = from.iter().find_map(|(_, r)| r.as_ref()) {
        return format!("ART-NET: REFUSED, {refusal}").to_uppercase();
    }
    match from {
        [] => "ART-NET: NO NETWORK".into(),
        [(ip, _)] => format!("ART-NET: SENDING FROM {ip}"),
        many => format!("ART-NET: SENDING ON {} NETWORKS", many.len()),
    }
}

/// What the log says when where Art-Net leaves from, or what the system does
/// with it, changes.
pub fn artnet_said(universe: u16, from: &[(Ipv4Addr, Option<Refusal>)]) -> Vec<String> {
    if from.is_empty() {
        return vec!["Art-Net: no network to send on".into()];
    }
    let going: Vec<String> =
        from.iter().filter(|(_, r)| r.is_none()).map(|(ip, _)| ip.to_string()).collect();
    let mut out = Vec::new();
    if !going.is_empty() {
        out.push(format!("Art-Net: sending universe {universe} from {}", going.join(", ")));
    }
    for (ip, refusal) in from {
        if let Some(refusal) = refusal {
            out.push(format!("Art-Net from {ip}: the system refused the broadcast: {refusal}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead() -> Music {
        Music {
            beats: 12.5,
            bpm: 125.0,
            low: 0.3,
            playing: true,
        }
    }

    fn mic() -> Music {
        Music {
            beats: 3.0,
            bpm: 120.0,
            low: 0.6,
            playing: true,
        }
    }

    #[test]
    fn the_label_says_why_the_fixture_is_dark() {
        use Adapter::*;
        assert_eq!(label(Connected, true, false, false), "LIGHTS: CONNECTED");
        assert_eq!(label(Connected, true, false, true), "LIGHTS: CONNECTED");
        // the switch that was off on 2026-12-30: plugged in, allowed, silent
        assert_eq!(label(None, false, false, false), "LIGHTS: USB OFF");
        assert_eq!(label(Unplugged, false, false, false), "LIGHTS: USB OFF");
        assert_eq!(label(None, false, false, true), "LIGHTS: ART-NET, USB OFF");
        // a reinstall drops Android's grant: the prompt waits at the phone
        assert_eq!(label(None, true, true, true), "LIGHTS: ANSWER THE PHONE'S PROMPT");
        assert_eq!(label(None, false, true, false), "LIGHTS: ANSWER THE PHONE'S PROMPT");
        assert_eq!(label(Blocked, false, false, false), "LIGHTS: NOT ALLOWED");
        assert_eq!(label(Unplugged, true, false, false), "LIGHTS: UNPLUGGED");
        assert_eq!(label(None, true, false, true), "LIGHTS: ART-NET");
        assert_eq!(label(None, true, false, false), "LIGHTS");
    }

    #[test]
    fn the_artnet_switch_says_where_it_sends_or_the_refusal() {
        let ip = Ipv4Addr::new(192, 168, 1, 23);
        let other = Ipv4Addr::new(172, 20, 10, 1);
        let errno = (1..200).find(|n| prodjlink::link::errno_name(*n) == Some("EHOSTUNREACH")).unwrap();
        let no = Refusal::of(&std::io::Error::from_raw_os_error(errno));
        assert_eq!(artnet_label(false, &[(ip, None)], None), "ART-NET");
        assert_eq!(artnet_label(true, &[], None), "ART-NET: NO NETWORK");
        assert_eq!(artnet_label(true, &[(ip, None)], None), "ART-NET: SENDING FROM 192.168.1.23");
        assert_eq!(artnet_label(true, &[(ip, None), (other, None)], None), "ART-NET: SENDING ON 2 NETWORKS");
        assert_eq!(
            artnet_label(true, &[(ip, None), (other, Some(no.clone()))], None),
            format!("ART-NET: REFUSED, EHOSTUNREACH (ERRNO {errno})")
        );
        assert_eq!(artnet_label(true, &[(ip, None)], Some(14)), "ART-NET: HELD BY THE SYSTEM FOR 14 S");
        assert_eq!(artnet_label(false, &[(ip, None)], Some(14)), "ART-NET");
        assert_eq!(artnet_said(3, &[]), ["Art-Net: no network to send on"]);
        assert_eq!(
            artnet_said(3, &[(ip, None), (other, Some(no))]),
            [
                "Art-Net: sending universe 3 from 192.168.1.23".to_string(),
                format!("Art-Net from 172.20.10.1: the system refused the broadcast: EHOSTUNREACH (errno {errno})"),
            ]
        );
    }

    #[test]
    fn the_lead_deck_wins() {
        assert_eq!(music(Some(lead()), Some(mic())), Some(lead()));
    }

    #[test]
    fn the_microphone_tape_fills_in() {
        assert_eq!(music(None, Some(mic())), Some(mic()));
        // the tape always counts as playing: it drives the lights
        assert!(music(None, Some(mic())).unwrap().playing);
    }

    #[test]
    fn nothing_moves_with_neither() {
        assert_eq!(music(None, None), None);
    }

    #[test]
    fn the_tape_phase_is_fractional_beats() {
        assert_eq!(mic_music(0.0, 120.0, 0.5).beats, 0.0);
        assert_eq!(mic_music(1.5, 120.0, 0.5).beats, 1.5);
        assert!(mic_music(1.5, 120.0, 0.5).playing);
    }
}
