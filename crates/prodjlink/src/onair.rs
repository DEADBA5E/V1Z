//! The on-air command (0x03 on 50001): which channels the audience hears, as
//! a mixer would say it. Four channels is the short form (0x2d bytes); six
//! is a DJM-V10's, with 0x03 at 0x20 to mark the longer form. Channels 1–4
//! sit at 0x24…0x27, channels 5 and 6 at 0x2d and 0x2e.

use crate::write::{header, kind};

/// The on-air command: `channels` is four (or six, a DJM-V10) booleans,
/// channel 1 first. A true channel is flagged on air.
pub fn on_air(channels: &[bool], name: &str, device: u8) -> Vec<u8> {
    let six = channels.len() > 4;
    let mut p = header(kind::ON_AIR, if six { 0x35 } else { 0x2d }, name, device);
    for (n, on) in channels.iter().take(4).enumerate() {
        if *on {
            p[0x24 + n] = 0x01;
        }
    }
    if six {
        p[0x20] = 0x03;
        for (n, on) in channels.iter().skip(4).take(2).enumerate() {
            if *on {
                p[0x2d + n] = 0x01;
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_channels_is_the_short_form() {
        let p = on_air(&[true, false, false, true], "phone", 33);
        assert_eq!(p.len(), 0x2d);
        assert_eq!(&p[..10], crate::MAGIC);
        assert_eq!(p[0x0a], kind::ON_AIR);
        assert_eq!(&p[0x0b..0x10], b"phone");
        assert_eq!(p[0x1f], 0x01);
        assert_eq!(p[0x21], 33);
        assert_eq!(u16::from_be_bytes([p[0x22], p[0x23]]), 0x2d - 0x24);
        assert_eq!(p[0x20], 0);
        assert_eq!(&p[0x24..0x28], &[0x01, 0x00, 0x00, 0x01]);
    }

    #[test]
    fn six_channels_is_a_djm_v10s_long_form() {
        let p = on_air(&[false, true, false, false, true, true], "phone", 33);
        assert_eq!(p.len(), 0x35);
        assert_eq!(p[0x0a], kind::ON_AIR);
        assert_eq!(p[0x20], 0x03);
        assert_eq!(&p[0x24..0x28], &[0x00, 0x01, 0x00, 0x00]);
        assert_eq!(p[0x2d], 0x01);
        assert_eq!(p[0x2e], 0x01);
    }
}
