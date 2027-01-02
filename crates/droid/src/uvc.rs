//! Pictures put back together from the packets a USB camera streams.

const PICTURE: u8 = 1;
const LAST: u8 = 2;
const ERROR: u8 = 0x40;

pub struct Frames {
    most: usize,
    held: Vec<u8>,
    picture: Option<u8>,
    bad: bool,
}

impl Frames {
    pub fn new(most: usize) -> Self {
        Self { most, held: vec![], picture: None, bad: true }
    }

    /// Takes one packet, header first. Answers a picture when this packet
    /// ends one that arrived whole.
    pub fn take(&mut self, packet: &[u8]) -> Option<Vec<u8>> {
        let &[header, flags, ..] = packet else { return None };
        let body = packet.get(usize::from(header).max(2)..)?;
        let picture = flags & PICTURE;
        if self.picture != Some(picture) {
            self.bad = self.picture.is_none();
            self.picture = Some(picture);
            self.held.clear();
        }
        self.bad |= flags & ERROR != 0 || self.held.len() + body.len() > self.most;
        if !self.bad {
            self.held.extend_from_slice(body);
        }
        if flags & LAST == 0 {
            return None;
        }
        let whole = std::mem::take(&mut self.held);
        (!self.bad && !whole.is_empty()).then_some(whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(frames: &mut Frames, packets: &[&[u8]]) -> Vec<Vec<u8>> {
        packets.iter().filter_map(|p| frames.take(p)).collect()
    }

    #[test]
    fn a_picture_is_its_packets_in_order_without_their_headers() {
        let got = all(&mut Frames::new(8), &[&[2, 1, 9], &[2, 3, 9], &[2, 0, 1, 2], &[3, 0, 7, 3], &[2, 2, 4], &[2, 1, 5], &[2, 3]]);
        assert_eq!(got, [vec![1, 2, 3, 4], vec![5]]);
    }

    #[test]
    fn a_broken_too_long_or_half_seen_picture_is_dropped() {
        let got = all(&mut Frames::new(2), &[&[2, 3, 9], &[2, 0x40, 1], &[2, 2, 2], &[2, 1, 1, 2], &[2, 3, 3], &[2, 2, 6]]);
        assert_eq!(got, [vec![6]]);
    }

    #[test]
    fn junk_is_ignored() {
        assert!(all(&mut Frames::new(8), &[&[], &[1], &[200, 2, 1]]).is_empty());
    }
}
