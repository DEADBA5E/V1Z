//! Pioneer's ANLZ analysis files (`ANLZ0000.DAT`, `.EXT`, `.2EX`), read far
//! enough to serve a track: the beat grid (`PQTZ`), the cue list (`PCOB` /
//! `PCO2`) and the three-band waveform (`PWV7`). A port of L1NK's `library`
//! reading of the same files; the parsed shapes are [`crate::library`]'s own
//! [`Beat`], [`Cue`] and [`Wave`].

use crate::library::{Beat, Cue, Wave};
use std::io;

/// Big-endian `u16` from `bytes` at `at`.
fn be16(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

/// Big-endian `u32` from `bytes` at `at`.
fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Little-endian `u32`.
fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// One tagged section, kept whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub fourcc: String,
    pub len_header: u32,
    pub raw: Vec<u8>,
}

impl Tag {
    /// The bytes after the tag's own header word.
    fn payload(&self) -> &[u8] {
        let n = self.len_header as usize;
        if n > self.raw.len() {
            &[]
        } else {
            &self.raw[n..]
        }
    }

    /// What follows the twelve bytes of framing.
    fn body(&self) -> &[u8] {
        if self.raw.len() <= 12 {
            &[]
        } else {
            &self.raw[12..]
        }
    }
}

/// One ANLZ file, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnlzFile {
    pub tags: Vec<Tag>,
    /// The file's extension ("DAT", "EXT", or "2EX").
    pub extension: String,
}

impl AnlzFile {
    /// The first tag with this fourCC, if any.
    pub fn tag(&self, fourcc: &str) -> Option<&Tag> {
        self.tags.iter().find(|t| t.fourcc == fourcc)
    }

    /// Every tag with this fourCC.
    pub fn tags(&self, fourcc: &str) -> Vec<&Tag> {
        self.tags.iter().filter(|t| t.fourcc == fourcc).collect()
    }

    /// The beat grid `PQTZ` records, as [`Beat`]s.
    pub fn beats(&self) -> Vec<Beat> {
        let Some(t) = self.tag("PQTZ") else {
            return Vec::new();
        };
        let p = t.payload();
        let mut out = Vec::with_capacity(p.len() / 8);
        let mut off = 0;
        while off + 8 <= p.len() {
            out.push(Beat {
                beat_in_bar: be16(p, off) as u8,
                tempo_x100: be16(p, off + 2),
                time_ms: be32(p, off + 4),
            });
            off += 8;
        }
        out
    }

    /// Every cue the file keeps (`PCOB` then `PCO2`), as [`Cue`]s.
    pub fn cues(&self) -> Vec<Cue> {
        let mut out: Vec<Cue> = Vec::new();
        for t in self.tags("PCOB") {
            out.extend(parse_pcob(t.body()));
        }
        for t in self.tags("PCO2") {
            out.extend(parse_pco2(t.body()));
        }
        out
    }

    /// The three-band detail waveform (`PWV7`), as a [`Wave`].
    pub fn wave(&self) -> Option<Wave> {
        let t = self.tag("PWV7")?;
        let body = t.body();
        if body.len() < 12 || be32(body, 0) != 3 {
            return None;
        }
        let rate = be16(body, 8) as u32;
        let bands = body[12..].to_vec();
        if bands.is_empty() {
            return None;
        }
        Some(Wave { rate, bands })
    }
}

/// Read one ANLZ file's bytes, tagged with its extension.
pub fn read_with_extension(data: &[u8], extension: &str) -> io::Result<AnlzFile> {
    if data.len() < 28 || &data[0..4] != b"PMAI" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not an ANLZ file",
        ));
    }
    let len_header = be32(data, 4) as usize;
    let len_file = be32(data, 8) as usize;
    if len_header > data.len() || len_file > data.len() || len_file < len_header {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "header {len_header} / file {len_file} exceed {} bytes",
                data.len()
            ),
        ));
    }
    let mut tags = Vec::new();
    let mut off = len_header;
    while off + 12 <= len_file {
        let fourcc = &data[off..off + 4];
        if !fourcc.iter().all(|&b| (0x20..=0x7e).contains(&b)) {
            break;
        }
        let tag_header = be32(data, off + 4);
        let len_tag = be32(data, off + 8) as usize;
        if len_tag < 12 || off + len_tag > len_file {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "tag \"{}\" at {off} has invalid length {len_tag}",
                    String::from_utf8_lossy(fourcc)
                ),
            ));
        }
        tags.push(Tag {
            fourcc: String::from_utf8_lossy(fourcc).into_owned(),
            len_header: tag_header,
            raw: data[off..off + len_tag].to_vec(),
        });
        off += len_tag;
    }
    Ok(AnlzFile {
        tags,
        extension: extension.to_ascii_uppercase(),
    })
}

/// A hot cue slot (A…H → 1…8, memory → 0).
fn hot_slot(slot: u32) -> u8 {
    if (1..=8).contains(&slot) {
        slot as u8
    } else {
        0
    }
}

/// A hot cue entry in `PCOB`.
fn parse_pcob(p: &[u8]) -> Vec<Cue> {
    let mut out = Vec::new();
    let mut off = 0;
    while off + 40 <= p.len() {
        if &p[off..off + 4] != b"PCPT" {
            off += 1;
            continue;
        }
        let entry_len = be32(p, off + 8) as usize;
        if entry_len == 0 || off + entry_len > p.len() {
            break;
        }
        out.push(Cue {
            slot: hot_slot(be32(p, off + 12)),
            time_ms: be32(p, off + 32),
            loop_end_ms: None,
            color: None,
        });
        off += entry_len;
    }
    out
}

/// A hot cue or memory point in `PCO2`: the loop end and colour are kept too.
fn parse_pco2(p: &[u8]) -> Vec<Cue> {
    let mut out = Vec::new();
    let mut off = 0;
    while off + 44 <= p.len() {
        if &p[off..off + 4] != b"PCP2" {
            off += 1;
            continue;
        }
        let entry_len = be32(p, off + 8) as usize;
        if entry_len == 0 || off + entry_len > p.len() {
            break;
        }
        let is_loop = p[off + 16] == 2;
        let mut cue = Cue {
            slot: hot_slot(be32(p, off + 12)),
            time_ms: be32(p, off + 20),
            loop_end_ms: is_loop.then_some(be32(p, off + 24)),
            color: None,
        };
        let comment_len = le32(p, off + 40) as usize;
        let color_at = off + 44 + comment_len;
        if color_at + 4 <= off + entry_len && cue.slot != 0 {
            let rgb = [p[color_at + 1], p[color_at + 2], p[color_at + 3]];
            if rgb != [0, 0, 0] {
                cue.color = Some(rgb);
            }
        }
        out.push(cue);
        off += entry_len;
    }
    out
}

/// The `USBANLZ` directory rekordbox derives for a content path, as
/// `/PIONEER/USBANLZ/Pxxx/xxxxxxxx`.
pub fn usbanlz_directory(content_path: &str) -> String {
    let mut hash: u32 = 0;
    for c in content_path.chars() {
        hash = hash
            .wrapping_mul(0x34F5_501D)
            .wrapping_add((c as u32).wrapping_mul(0x93B6));
    }
    let part2 = hash % 0x30D43;
    let mut part1 = ((part2 >> 2) & 0x4000) | (part2 & 0x2000);
    part1 = (part1 >> 3) | (part2 & 0x200);
    part1 = (part1 >> 1) | (part2 & 0xC0);
    part1 >>= 3;
    part1 = (part1 | (part2 & 0x4)) >> 1;
    part1 |= part2 & 0x1;
    format!("/PIONEER/USBANLZ/P{part1:03X}/{part2:08X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(fourcc: &[u8; 4], header: usize, body: &[u8]) -> Vec<u8> {
        let mut t = fourcc.to_vec();
        t.extend((header as u32).to_be_bytes());
        t.extend(((header + body.len()) as u32).to_be_bytes());
        t.resize(header, 0);
        t.extend(body);
        t
    }

    fn file(tags: &[Vec<u8>]) -> Vec<u8> {
        let mut f = b"PMAI".to_vec();
        f.extend([0, 0, 0, 28]);
        f.extend([0u8; 20]); // len_file (at 8) and the rest of the 28-byte header
        let mut body = Vec::new();
        for t in tags {
            body.extend(t);
        }
        f.extend(&body);
        let total = (28 + body.len()) as u32;
        f[8..12].copy_from_slice(&total.to_be_bytes());
        f
    }

    #[test]
    fn reads_a_grid_and_the_three_band_wave() {
        let mut beats = Vec::new();
        for (bar, tempo, at) in [(2u16, 12500u16, 479u32), (3, 12500, 959)] {
            beats.extend(bar.to_be_bytes());
            beats.extend(tempo.to_be_bytes());
            beats.extend(at.to_be_bytes());
        }
        // A PWV7 tag: three-band detail, 3 bytes a column, 150 columns a
        // second. The header area carries entry_bytes, count and rate; the
        // body is the low/mid/high bytes.
        let mut p = b"PWV7".to_vec();
        p.extend(24u32.to_be_bytes()); // len_header
        p.extend(27u32.to_be_bytes()); // len_tag = 24 + 3 data bytes
        p.extend(3u32.to_be_bytes()); // entry_bytes
        p.extend(1u32.to_be_bytes()); // one column
        p.extend(150u16.to_be_bytes()); // rate
        p.extend([0, 0]); // pad the header to 24
        p.extend([10, 20, 30]); // low, mid, high
        let f = file(&[tag(b"PQTZ", 24, &beats), p]);
        let a = read_with_extension(&f, "2EX").unwrap();
        assert_eq!(
            a.beats(),
            [
                Beat {
                    beat_in_bar: 2,
                    tempo_x100: 12500,
                    time_ms: 479
                },
                Beat {
                    beat_in_bar: 3,
                    tempo_x100: 12500,
                    time_ms: 959
                }
            ]
        );
        assert_eq!(
            a.wave(),
            Some(Wave {
                rate: 150,
                bands: vec![10, 20, 30]
            })
        );
    }

    #[test]
    fn refuses_a_non_anlz_file_and_a_torn_tag() {
        assert_eq!(
            read_with_extension(b"not an analysis file", "DAT")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
        let mut cut = b"PMAI".to_vec();
        cut.extend([0, 0, 0, 28, 0, 0, 0, 60]);
        cut.extend([0u8; 16]);
        cut.extend(b"PQTZ");
        cut.extend([0, 0, 0, 24, 0, 0, 1, 0]);
        cut.extend(vec![0u8; 60 - cut.len()]);
        assert!(read_with_extension(&cut, "DAT").is_err());
    }
}
