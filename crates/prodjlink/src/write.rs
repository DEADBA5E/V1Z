//! The header every write command shares, and the bytes that name them. The
//! write commands are the Pro DJ Link packets a virtual player may send to
//! control a deck: load a track, start or stop under the mixer's fader, turn
//! sync on or off, take tempo master, show a channel on air. Each command is
//! one datagram, built in its own module (`load`, `fader`, `onair`, `sync`)
//! from the figures beat-link's `VirtualCdj` sends (djl-analysis) and
//! vynull's `MarshalLoadTrackCommand` (prolink-go's lineage). None of these
//! has been sent to a real deck from this crate.

use crate::MAGIC;

/// The type byte (offset 0x0a) of each write command, and of what a deck
/// answers a load with.
pub mod kind {
    /// On 50001: start or stop the decks on the mixer's channels.
    pub const FADER_START: u8 = 0x02;
    /// On 50001: which channels the audience hears.
    pub const ON_AIR: u8 = 0x03;
    /// On 50002: load a track. The deck answers 0x1a, or 0x1c when it cannot
    /// reach the media.
    pub const LOAD_TRACK: u8 = 0x19;
    pub const LOAD_TRACK_ACK: u8 = 0x1a;
    pub const LOAD_TRACK_REFUSED: u8 = 0x1c;
    /// On 50001: sync on, sync off, or become tempo master.
    pub const SYNC_CONTROL: u8 = 0x2a;
}

/// The slots a track lives on, as a load and a track key name them.
pub mod slot {
    pub const CD: u8 = 0x01;
    pub const SD: u8 = 0x02;
    pub const USB: u8 = 0x03;
    pub const REKORDBOX: u8 = 0x04;
}

/// The header every write command shares on 50001 and 50002: the magic, the
/// type, the name (20 bytes at 0x0b), 0x01 at 0x1f, the device at 0x21 and
/// the length of what follows 0x24 at 0x22. `size` is the whole datagram.
pub fn header(typ: u8, size: usize, name: &str, device: u8) -> Vec<u8> {
    let mut b = vec![0u8; size];
    b[..MAGIC.len()].copy_from_slice(MAGIC);
    b[0x0a] = typ;
    let name = name.as_bytes();
    let n = name.len().min(20);
    b[0x0b..0x0b + n].copy_from_slice(&name[..n]);
    b[0x1f] = 0x01;
    b[0x21] = device;
    b[0x22..0x24].copy_from_slice(&((size - 0x24) as u16).to_be_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_what_beat_link_sends() {
        let p = header(kind::LOAD_TRACK, 0x58, "phone", 17);
        assert_eq!(p.len(), 0x58);
        assert_eq!(&p[..10], crate::MAGIC);
        assert_eq!(p[0x0a], kind::LOAD_TRACK);
        // The name is fixed ASCII at 0x0b, NUL-padded to 0x1f.
        assert_eq!(&p[0x0b..0x10], b"phone");
        assert!(p[0x10..0x1f].iter().all(|&b| b == 0));
        assert_eq!(p[0x1f], 0x01);
        assert_eq!(p[0x21], 17);
        assert_eq!(u16::from_be_bytes([p[0x22], p[0x23]]), 0x58 - 0x24);
    }

    #[test]
    fn a_long_name_is_cut_at_twenty_bytes() {
        let p = header(
            kind::SYNC_CONTROL,
            0x2c,
            "a-name-longer-than-twenty-bytes",
            7,
        );
        assert_eq!(&p[0x0b..0x1f], b"a-name-longer-than-t");
        assert_eq!(p[0x1f], 0x01);
    }
}
