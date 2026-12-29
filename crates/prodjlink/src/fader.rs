//! The fader-start command (0x02 on 50001): start the decks on the mixer's
//! channels and stop the rest, as beat-link's `VirtualCdj` sends it (the
//! djl-analysis figures). Each of the four channel bytes says start (0x00),
//! stop (0x01) or leave (0x02).

use crate::write::{header, kind};

/// The fader-start command: the players on the channels in `start` start,
/// those in `stop` go back to their cue, the rest are left. Channels are 1–4.
pub fn fader_start(start: &[u8], stop: &[u8], name: &str, device: u8) -> Vec<u8> {
    let mut p = header(kind::FADER_START, 0x28, name, device);
    for channel in 1u8..=4 {
        let word = if start.contains(&channel) {
            0x00
        } else if stop.contains(&channel) {
            0x01
        } else {
            0x02
        };
        p[0x23 + channel as usize] = word;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fader_start_says_start_stop_or_leave_for_each_channel() {
        let p = fader_start(&[1, 4], &[2], "phone", 7);
        assert_eq!(p.len(), 0x28);
        assert_eq!(&p[..10], crate::MAGIC);
        assert_eq!(p[0x0a], kind::FADER_START);
        assert_eq!(&p[0x0b..0x10], b"phone");
        assert_eq!(p[0x1f], 0x01);
        assert_eq!(p[0x21], 7);
        assert_eq!(u16::from_be_bytes([p[0x22], p[0x23]]), 0x28 - 0x24);
        // Channel 1 and 4 start, 2 stops, 3 is left.
        assert_eq!(&p[0x24..0x28], &[0x00, 0x01, 0x02, 0x00]);
    }

    #[test]
    fn channels_not_named_are_left_alone() {
        let p = fader_start(&[], &[3], "phone", 7);
        assert_eq!(&p[0x24..0x28], &[0x02, 0x02, 0x01, 0x02]);
    }
}
