//! The sync-control command (0x2a on 50001): turn a deck's sync on or off, or
//! hand it tempo master (the master handoff). One word at 0x2b, as
//! beat-link's `VirtualCdj` sends it (the djl-analysis figures). The deck it
//! names is where the datagram is sent, not a byte in the packet.

use crate::write::{header, kind};

/// The word a sync control carries (offset 0x2b).
pub mod word {
    /// Tell the deck to take tempo master (the master handoff).
    pub const MASTER: u8 = 0x01;
    pub const SYNC_ON: u8 = 0x10;
    pub const SYNC_OFF: u8 = 0x20;
}

/// Turn sync on (`on` true) or off, from `device` named `name`.
pub fn sync(on: bool, name: &str, device: u8) -> Vec<u8> {
    control(
        if on { word::SYNC_ON } else { word::SYNC_OFF },
        name,
        device,
    )
}

/// Tell the target deck to take tempo master, from `device` named `name`.
pub fn become_master(name: &str, device: u8) -> Vec<u8> {
    control(word::MASTER, name, device)
}

fn control(w: u8, name: &str, device: u8) -> Vec<u8> {
    let mut p = header(kind::SYNC_CONTROL, 0x2c, name, device);
    p[0x27] = device;
    p[0x2b] = w;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_control_carries_one_word() {
        for (p, w) in [
            (sync(true, "phone", 7), word::SYNC_ON),
            (sync(false, "phone", 7), word::SYNC_OFF),
            (become_master("phone", 7), word::MASTER),
        ] {
            assert_eq!(p.len(), 0x2c);
            assert_eq!(&p[..10], crate::MAGIC);
            assert_eq!(p[0x0a], kind::SYNC_CONTROL);
            assert_eq!(&p[0x0b..0x10], b"phone");
            assert_eq!(p[0x1f], 0x01);
            assert_eq!(p[0x21], 7);
            assert_eq!(u16::from_be_bytes([p[0x22], p[0x23]]), 0x2c - 0x24);
            assert_eq!(p[0x27], 7);
            assert_eq!(p[0x2b], w);
        }
    }
}
