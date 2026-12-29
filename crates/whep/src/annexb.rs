//! H.264 Annex-B helpers: walk NAL units, find parameter sets, split a raw
//! elementary stream into access units.

/// NAL unit types this crate cares about.
pub const NAL_SLICE: u8 = 1;
pub const NAL_IDR: u8 = 5;
pub const NAL_SPS: u8 = 7;
pub const NAL_PPS: u8 = 8;

const START_CODE: [u8; 4] = [0, 0, 0, 1];

/// The NAL units of an Annex-B buffer, without their start codes.
pub fn nals(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    Nals { data, pos: 0 }
}

struct Nals<'a> {
    data: &'a [u8],
    pos: usize,
}

/// Index of the next `00 00 01` at or after `from`.
fn find_start(data: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 3 <= data.len() {
        if data[i + 2] > 1 {
            i += 3;
        } else if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            return Some(i);
        } else {
            i += 1;
        }
    }
    None
}

impl<'a> Iterator for Nals<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        loop {
            let start = find_start(self.data, self.pos)? + 3;
            let end = match find_start(self.data, start) {
                Some(next) => next,
                None => self.data.len(),
            };
            self.pos = end;
            // A four-byte start code leaves its leading zero on the NAL before it.
            let mut nal = &self.data[start..end];
            while let [rest @ .., 0] = nal {
                nal = rest;
            }
            if !nal.is_empty() {
                return Some(nal);
            }
            if end >= self.data.len() {
                return None;
            }
        }
    }
}

/// The type of a NAL unit (its header's low five bits).
pub fn nal_type(nal: &[u8]) -> u8 {
    nal.first().map_or(0, |b| b & 0x1f)
}

/// One access unit cut from a raw stream.
pub struct AccessUnit {
    /// Annex-B bytes, four-byte start codes.
    pub data: Vec<u8>,
    /// Holds an IDR slice.
    pub keyframe: bool,
}

/// Split a raw Annex-B elementary stream into access units. A new unit starts
/// at the first non-slice NAL after a slice, or at a slice whose
/// `first_mb_in_slice` is 0 when the unit already holds a slice.
pub fn access_units(stream: &[u8]) -> Vec<AccessUnit> {
    let mut out = Vec::new();
    let mut cur = AccessUnit {
        data: Vec::new(),
        keyframe: false,
    };
    let mut has_slice = false;
    for nal in nals(stream) {
        let t = nal_type(nal);
        let is_slice = (NAL_SLICE..=NAL_IDR).contains(&t);
        let first_mb = is_slice && nal.get(1).is_some_and(|b| b & 0x80 != 0);
        if has_slice && (!is_slice || first_mb) {
            out.push(std::mem::replace(
                &mut cur,
                AccessUnit {
                    data: Vec::new(),
                    keyframe: false,
                },
            ));
            has_slice = false;
        }
        cur.data.extend_from_slice(&START_CODE);
        cur.data.extend_from_slice(nal);
        has_slice |= is_slice;
        cur.keyframe |= t == NAL_IDR;
    }
    if has_slice {
        out.push(cur);
    }
    out
}

/// The SPS and PPS NALs of a unit, as one Annex-B buffer, when it carries both.
pub fn parameter_sets(unit: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut sps, mut pps) = (false, false);
    for nal in nals(unit) {
        match nal_type(nal) {
            NAL_SPS => sps = true,
            NAL_PPS => pps = true,
            // Parameter sets lead the unit: stop at the first slice.
            NAL_SLICE..=NAL_IDR => break,
            _ => continue,
        }
        out.extend_from_slice(&START_CODE);
        out.extend_from_slice(nal);
    }
    (sps && pps).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_three_and_four_byte_start_codes() {
        let data = [
            0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 0x88,
        ];
        let got: Vec<&[u8]> = nals(&data).collect();
        assert_eq!(got, vec![&[0x67, 1, 2][..], &[0x68, 3], &[0x65, 0x88]]);
    }

    #[test]
    fn splits_units_and_finds_parameter_sets() {
        let mut s = Vec::new();
        for nal in [
            &[0x67u8, 1][..],
            &[0x68, 2],
            &[0x65, 0x88, 9], // IDR, first_mb 0
            &[0x65, 0x08, 9], // second slice of the same picture
            &[0x41, 0x9a, 9], // P, first_mb 0
            &[0x06, 5],       // SEI opens the next unit
            &[0x41, 0x9a, 7],
        ] {
            s.extend_from_slice(&[0, 0, 1]);
            s.extend_from_slice(nal);
        }
        let units = access_units(&s);
        assert_eq!(units.len(), 3);
        assert!(units[0].keyframe && !units[1].keyframe && !units[2].keyframe);
        assert_eq!(nals(&units[0].data).count(), 4);
        assert_eq!(nals(&units[2].data).count(), 2);
        let ps = parameter_sets(&units[0].data).unwrap();
        assert_eq!(ps, [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2]);
        assert!(parameter_sets(&units[1].data).is_none());
    }
}
