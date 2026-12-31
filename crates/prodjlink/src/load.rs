//! The load-track command (0x19 on 50002): put a track on a deck. One
//! datagram, built here from vynull's `MarshalLoadTrackCommand`
//! (vynull/proto/status.go), which loads tracks onto real CDJs: the 0x32s at
//! 0x33, 0x47 and 0x4b are what a rekordbox sends, and without the last a
//! deck sometimes fetches the track's data and never loads it. The deck
//! answers 0x1a, or 0x1c when it cannot reach the media.

use crate::write::{header, kind};

/// A deck's answer to a load command: 0x1a it loaded the track, 0x1c it
/// could not reach the media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadAnswer {
    /// The deck that answered.
    pub device: u8,
    /// True for the acknowledgement (0x1a), false for the refusal (0x1c).
    pub loaded: bool,
}

/// Read a deck's answer to a load command, sent on the status port.
pub fn answer(packet: &[u8]) -> Option<LoadAnswer> {
    if packet.len() < 0x22 || &packet[..10] != crate::MAGIC {
        return None;
    }
    match packet[10] {
        kind::LOAD_TRACK_ACK => Some(LoadAnswer {
            device: packet[0x21],
            loaded: true,
        }),
        kind::LOAD_TRACK_REFUSED => Some(LoadAnswer {
            device: packet[0x21],
            loaded: false,
        }),
        _ => None,
    }
}

/// What a deck has loaded, as the link names it: enough to ask the player
/// that holds the media for everything about the track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackKey {
    /// The player whose media the track is on.
    pub source_player: u8,
    /// The slot on that player (see [`crate::write::slot`]).
    pub slot: u8,
    /// 1 a rekordbox track, 2 unanalyzed, 5 an audio CD.
    pub track_type: u8,
    pub rekordbox_id: u32,
}

/// The load-track command for `target` (the deck, counted from 1), sent from
/// `device` (the sender's number) named `name`.
pub fn load(target: u8, track: TrackKey, name: &str, device: u8) -> Vec<u8> {
    let mut p = header(kind::LOAD_TRACK, 0x58, name, device);
    p[0x20] = 0x01;
    p[0x24] = device;
    p[0x28] = track.source_player;
    p[0x29] = track.slot;
    p[0x2a] = track.track_type;
    p[0x2c..0x30].copy_from_slice(&track.rekordbox_id.to_be_bytes());
    p[0x33] = 0x32;
    // The deck to load, counted from 0.
    p[0x40] = target.wrapping_sub(1);
    p[0x47] = 0x32;
    p[0x4b] = 0x32;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(p: &[u8], typ: u8, device: u8, size: usize) {
        assert_eq!(p.len(), size);
        assert_eq!(&p[..10], crate::MAGIC);
        assert_eq!(p[0x0a], typ);
        assert_eq!(&p[0x0b..0x10], b"phone");
        assert_eq!(p[0x1f], 0x01);
        assert_eq!(p[0x21], device);
        assert_eq!(u16::from_be_bytes([p[0x22], p[0x23]]) as usize, size - 0x24);
    }

    #[test]
    fn load_is_what_a_rekordbox_sends() {
        let track = TrackKey {
            source_player: 2,
            slot: crate::write::slot::USB,
            track_type: 1,
            rekordbox_id: 0x0102_0304,
        };
        let p = load(3, track, "phone", 17);
        header(&p, kind::LOAD_TRACK, 17, 0x58);
        assert_eq!(p[0x20], 0x01);
        assert_eq!(p[0x24], 17);
        assert_eq!(&p[0x28..0x30], &[2, 3, 1, 0, 0x01, 0x02, 0x03, 0x04]);
        // The 0x32s of a rekordbox's load, and the deck counted from 0.
        assert_eq!((p[0x33], p[0x47], p[0x4b]), (0x32, 0x32, 0x32));
        assert_eq!(p[0x40], 2);
    }

    #[test]
    fn the_deck_is_counted_from_zero() {
        let track = TrackKey {
            source_player: 1,
            slot: crate::write::slot::SD,
            track_type: 2,
            rekordbox_id: 7,
        };
        assert_eq!(load(1, track, "phone", 7)[0x40], 0);
        assert_eq!(load(6, track, "phone", 7)[0x40], 5);
    }

    #[test]
    fn a_decks_answer_is_read_as_acknowledged_or_refused() {
        for (typ, loaded) in [
            (kind::LOAD_TRACK_ACK, true),
            (kind::LOAD_TRACK_REFUSED, false),
        ] {
            let p = crate::write::header(typ, 0x24, "CDJ-3000", 3);
            assert_eq!(answer(&p), Some(LoadAnswer { device: 3, loaded }));
        }
        // A load command is not an answer, and neither is a too-short one.
        assert_eq!(answer(&load(1, TrackKey { source_player: 2, slot: crate::write::slot::USB, track_type: 1, rekordbox_id: 0 }, "phone", 7)), None);
        assert_eq!(answer(&[0u8; 0x21]), None);
    }
}
