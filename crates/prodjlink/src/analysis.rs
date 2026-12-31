//! A track's analysis as a player hands it over: the beat grid, the cue
//! list and the waveform overview. A port of L1NK's `feed/cues.go` and
//! `feed/waveform.go`; all of it pure.

const HOT_CUES: usize = 8;
const LOUDEST: usize = 127;
const PQTZ_BEAT: usize = 8;
const PQTZ_HEADER: usize = 24;
const REPLY_BEAT: usize = 16;
const REPLY_CUE: usize = 0x38;
const REPLY_GRID: usize = 20;
const REPLY_LOOP_CUE: u8 = 2;
const SECTION_HEADER: usize = 12;

/// One beat of the grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridBeat {
    /// Milliseconds from the start of the track.
    pub at: u32,
    /// Which beat of the bar, 1…4.
    pub bar: u8,
    /// Tempo at this beat, BPM.
    pub tempo: f64,
}

/// A cue point, in L1NK's shape.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cue {
    /// The nearest beat, counted from 1; 0 without a beat grid.
    pub beat: u32,
    /// `#rrggbb`, for a hot cue with a color.
    pub color: String,
    /// Where a loop ends, ms; 0 when the cue is not a loop.
    pub end: u32,
    /// `A`…`H` for a hot cue, empty for a memory cue.
    pub hot: String,
    /// The comment typed in rekordbox.
    pub name: String,
    /// Milliseconds from the start of the track.
    pub time: u32,
}

/// What one track's analysis holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Analysis {
    pub cues: Vec<Cue>,
    pub grid: Vec<GridBeat>,
    /// Three bytes a column, each up to 127: the low, mid and high of a
    /// three-band overview, else the red, green and blue of a color one
    /// (rekordbox colors the bass red and the highs blue, so the same order).
    pub waveform: Vec<u8>,
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}
fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// `A` for slot 1 … `H` for slot 8, empty otherwise.
pub fn hot_cue_letter(slot: usize) -> String {
    if (1..=HOT_CUES).contains(&slot) {
        ((b'A' + slot as u8 - 1) as char).to_string()
    } else {
        String::new()
    }
}

/// The beat nearest `ms`, counted from 1 as players do; 0 without a grid.
pub fn nearest_beat(grid: &[GridBeat], ms: u32) -> u32 {
    if grid.is_empty() {
        return 0;
    }
    let mut i = grid.partition_point(|b| b.at < ms);
    if i == grid.len() || i > 0 && ms - grid[i - 1].at < grid[i].at - ms {
        i -= 1;
    }
    i as u32 + 1
}

/// When `beat` starts, ms: the grid's own time where it has one, else the
/// beat number at the track's bpm (a straight grid), so a track with no grid
/// still has a moving playhead. 0 for no beat, or no grid and no bpm.
pub fn grid_time(grid: &[u32], beat: u32, bpm: f64) -> u32 {
    if beat == 0 {
        return 0;
    }
    if let Some(&at) = grid.get(beat as usize - 1) {
        return at;
    }
    let beat_ms = 60_000.0 / bpm;
    if !beat_ms.is_finite() || beat_ms <= 0.0 {
        return 0;
    }
    ((f64::from(beat) - 1.0) * beat_ms).round() as u32
}

/// Put each cue on its nearest beat and the list in time order.
pub fn on_grid(mut cues: Vec<Cue>, grid: &[GridBeat]) -> Vec<Cue> {
    for c in &mut cues {
        c.beat = nearest_beat(grid, c.time);
    }
    cues.sort_by_key(|c| c.time);
    cues
}

/// An analysis overview tag (`PWV4` or `PWAV`, header included) as the red,
/// green and blue of each column, each up to 127. The largest is the height.
pub fn waveform(tag: &[u8]) -> Option<Vec<u8>> {
    if tag.len() < SECTION_HEADER {
        return None;
    }
    let (header, size) = (be32(tag, 4) as usize, be32(tag, 8) as usize);
    if header < SECTION_HEADER || size < header || size > tag.len() {
        return None;
    }
    let columns = &tag[header..size];
    let mut out = Vec::new();
    match &tag[..4] {
        b"PWV4" => {
            for c in columns.as_chunks::<6>().0 {
                out.extend(c[3..6].iter().map(|&v| v.min(LOUDEST as u8)));
            }
        }
        b"PWAV" => {
            for &c in columns {
                let (height, white) = ((c & 0x1f) as usize * LOUDEST / 0x1f, (c >> 5) as usize);
                let w = (height * white / 7) as u8;
                out.extend([w, w, height as u8]);
            }
        }
        _ => {}
    }
    (!out.is_empty()).then_some(out)
}

/// A three-band tag of an `ANLZ0000.2EX` (`PWV6` the overview, `PWV7` the
/// detail at [`DETAIL_RATE`]; header included): the low, mid and high of each
/// column, each up to 127. What a CDJ-3000 draws. Three bytes a column, in
/// that order (checked against rekordbox's own files: the first byte moves
/// with the red of `PWV5`, the last with its blue).
pub fn bands(tag: &[u8]) -> Option<Vec<u8>> {
    if tag.len() < SECTION_HEADER + 4 || !matches!(&tag[..4], b"PWV6" | b"PWV7") {
        return None;
    }
    let (header, size) = (be32(tag, 4) as usize, be32(tag, 8) as usize);
    if header < SECTION_HEADER + 4 || size < header || size > tag.len() || be32(tag, 12) != 3 {
        return None;
    }
    let out: Vec<u8> = tag[header..size]
        .as_chunks::<3>()
        .0
        .iter()
        .flatten()
        .map(|&v| v.min(LOUDEST as u8))
        .collect();
    (!out.is_empty()).then_some(out)
}

/// How many columns of a detail waveform there are per second of track.
pub const DETAIL_RATE: u32 = 150;

/// A color detail tag (`PWV5`, header included): the scrolling waveform, 150
/// columns for each second, as the red, green and blue of each column in the
/// encoding [`waveform`] gives the overview, so the largest of the three is
/// the height, up to 127. A column is two bytes: three bits each of red,
/// green and blue, then five of height.
pub fn detail(tag: &[u8]) -> Option<Vec<u8>> {
    if tag.len() < SECTION_HEADER || &tag[..4] != b"PWV5" {
        return None;
    }
    let (header, size) = (be32(tag, 4) as usize, be32(tag, 8) as usize);
    if header < SECTION_HEADER || size < header || size > tag.len() {
        return None;
    }
    let mut out = Vec::with_capacity((size - header) / 2 * 3);
    for c in tag[header..size].as_chunks::<2>().0 {
        let v = u16::from_be_bytes(*c) as usize;
        let (r, g, b) = (v >> 13 & 7, v >> 10 & 7, v >> 7 & 7);
        let height = (v >> 2 & 0x1f) * LOUDEST / 0x1f;
        let most = r.max(g).max(b);
        if most == 0 {
            // No color to speak of: the height alone, as white.
            out.extend([height as u8; 3]);
        } else {
            out.extend([r, g, b].map(|band| (band * height / most) as u8));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The beat grid in a dbserver beat-grid reply.
pub fn parse_reply_grid(b: &[u8]) -> Vec<GridBeat> {
    if b.len() < REPLY_GRID {
        return Vec::new();
    }
    b[REPLY_GRID..]
        .chunks(REPLY_BEAT)
        .filter(|beat| beat.len() >= 8)
        .map(|beat| GridBeat {
            at: le32(beat, 4),
            bar: le16(beat, 0) as u8,
            tempo: le16(beat, 2) as f64 / 100.0,
        })
        .collect()
}

/// The cue list in a dbserver extended (nexus 2) cue reply, in wire order.
pub fn parse_reply_cues(mut b: &[u8]) -> Vec<Cue> {
    const END: usize = 0x10;
    const KIND: usize = 0x06;
    const SLOT: usize = 0x04;
    const TIME: usize = 0x0c;
    const SIZE: usize = REPLY_CUE + 0x10;
    const TEXT: usize = REPLY_CUE + 0x12;
    let mut cues = Vec::new();
    while b.len() >= REPLY_CUE {
        let n = le32(b, 0) as usize;
        if n < REPLY_CUE || n > b.len() {
            break;
        }
        let (e, rest) = b.split_at(n);
        b = rest;
        if e[KIND] == 0 {
            continue;
        }
        let mut cue = Cue {
            hot: hot_cue_letter(e[SLOT] as usize),
            time: le32(e, TIME),
            ..Cue::default()
        };
        if e[KIND] == REPLY_LOOP_CUE {
            cue.end = le32(e, END);
        }
        if e.len() >= TEXT {
            let comment = le16(e, SIZE) as usize;
            if TEXT + comment <= e.len() {
                let units: Vec<u16> = (0..comment / 2).map(|i| le16(e, TEXT + 2 * i)).collect();
                cue.name = String::from_utf16_lossy(&units)
                    .trim_end_matches('\0')
                    .to_string();
            }
            let rgb = TEXT + comment + 5;
            if !cue.hot.is_empty() && rgb + 3 <= e.len() && e[rgb..rgb + 3] != [0, 0, 0] {
                cue.color = format!("#{:02x}{:02x}{:02x}", e[rgb], e[rgb + 1], e[rgb + 2]);
            }
        }
        cues.push(cue);
    }
    cues
}

impl Analysis {
    /// Take the beat grid (`PQTZ`) and overview (`PWV4`, else `PWAV`) from one
    /// analysis file (`ANLZ0000.DAT` or `.EXT`). Call it for each file.
    pub fn sections(&mut self, b: &[u8]) {
        if b.len() < SECTION_HEADER || &b[..4] != b"PMAI" {
            return;
        }
        let mut off = be32(b, 4) as usize;
        while off + SECTION_HEADER <= b.len() {
            let size = be32(b, off + 8) as usize;
            if size < SECTION_HEADER || off + size > b.len() {
                return;
            }
            self.section(&b[off..off + size]);
            off += size;
        }
    }

    fn section(&mut self, tag: &[u8]) {
        match &tag[..4] {
            b"PQTZ" if self.grid.is_empty() && tag.len() >= PQTZ_HEADER => {
                self.grid = tag[PQTZ_HEADER..]
                    .as_chunks::<PQTZ_BEAT>()
                    .0
                    .iter()
                    .map(|beat| GridBeat {
                        at: be32(beat, 4),
                        bar: be16(beat, 0) as u8,
                        tempo: be16(beat, 2) as f64 / 100.0,
                    })
                    .collect();
            }
            name @ (b"PWV4" | b"PWAV") if name == b"PWV4" || self.waveform.is_empty() => {
                if let Some(w) = waveform(tag) {
                    self.waveform = w;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &[u8; 4], header: usize, body: &[u8]) -> Vec<u8> {
        let mut t = name.to_vec();
        t.extend((header as u32).to_be_bytes());
        t.extend(((header + body.len()) as u32).to_be_bytes());
        t.resize(header, 0);
        t.extend(body);
        t
    }

    fn grid(times: &[u32]) -> Vec<GridBeat> {
        times
            .iter()
            .enumerate()
            .map(|(i, &at)| GridBeat {
                at,
                bar: (i % 4) as u8 + 1,
                tempo: 120.0,
            })
            .collect()
    }

    #[test]
    fn color_preview_keeps_three_bands_capped() {
        let t = tag(b"PWV4", 24, &[9, 9, 9, 1, 200, 127, 0, 0, 0, 5, 6, 7, 1, 2]);
        assert_eq!(waveform(&t).unwrap(), [1, 127, 127, 5, 6, 7]);
    }

    #[test]
    fn blue_preview_scales_height_and_whiteness() {
        let t = tag(b"PWAV", 20, &[0xff, 0x1f, 0x00, 0xe0 | 0x10]);
        // height 0x1f → 127, whiteness 7 → 127; whiteness 0 → 0; height 0x10 → 65.
        assert_eq!(
            waveform(&t).unwrap(),
            [127, 127, 127, 0, 0, 127, 0, 0, 0, 65, 65, 65]
        );
    }

    #[test]
    fn color_detail_scales_each_band_to_the_height() {
        let column =
            |r: u16, g: u16, b: u16, h: u16| (r << 13 | g << 10 | b << 7 | h << 2).to_be_bytes();
        let mut body = Vec::new();
        body.extend(column(7, 0, 0, 31)); // full red, full height
        body.extend(column(2, 4, 1, 16)); // green leads at half height
        body.extend(column(0, 0, 0, 31)); // no color: white at the height
        body.extend(column(7, 7, 7, 0)); // silence
        body.push(0xff); // a torn column is dropped
        let t = tag(b"PWV5", 24, &body);
        assert_eq!(
            detail(&t).unwrap(),
            [127, 0, 0, 32, 65, 16, 127, 127, 127, 0, 0, 0]
        );
        assert_eq!(detail(&tag(b"PWV4", 24, &body)), None);
        assert_eq!(detail(&t[..t.len() - 4]), None);
        assert_eq!(detail(&tag(b"PWV5", 24, &[])), None);
    }

    #[test]
    fn three_band_tags_are_low_mid_high_capped() {
        let mut t = tag(b"PWV7", 24, &[1, 2, 3, 200, 5, 6, 9]);
        t[12..16].copy_from_slice(&3u32.to_be_bytes());
        assert_eq!(bands(&t).unwrap(), [1, 2, 3, 127, 5, 6]);
        let mut t = tag(b"PWV6", 20, &[7, 8, 9]);
        t[12..16].copy_from_slice(&3u32.to_be_bytes());
        assert_eq!(bands(&t).unwrap(), [7, 8, 9]);
        // not three bytes a column, another tag, nothing in it, a short one
        assert_eq!(bands(&tag(b"PWV7", 24, &[1, 2, 3])), None);
        let mut t = tag(b"PWV5", 24, &[1, 2, 3]);
        t[12..16].copy_from_slice(&3u32.to_be_bytes());
        assert_eq!(bands(&t), None);
        let mut t = tag(b"PWV7", 24, &[]);
        t[12..16].copy_from_slice(&3u32.to_be_bytes());
        assert_eq!(bands(&t), None);
        assert_eq!(bands(b"PWV7"), None);
    }

    #[test]
    fn a_tag_that_lies_about_its_size_is_no_waveform() {
        let mut t = tag(b"PWV4", 24, &[0; 12]);
        t.truncate(30);
        assert_eq!(waveform(&t), None);
        assert_eq!(waveform(b"PWV4"), None);
        assert_eq!(waveform(&tag(b"PXXX", 12, &[1, 2, 3])), None);
    }

    #[test]
    fn reply_grid_reads_little_endian_beats() {
        let mut b = vec![0u8; REPLY_GRID];
        for (bar, tempo, at) in [(1u16, 12200u16, 80u32), (2, 12200, 572)] {
            let mut beat = [0u8; REPLY_BEAT];
            beat[..2].copy_from_slice(&bar.to_le_bytes());
            beat[2..4].copy_from_slice(&tempo.to_le_bytes());
            beat[4..8].copy_from_slice(&at.to_le_bytes());
            b.extend(beat);
        }
        b.extend([0u8; 3]); // a torn last beat is dropped
        let g = parse_reply_grid(&b);
        assert_eq!(g.len(), 2);
        assert_eq!(
            g[1],
            GridBeat {
                at: 572,
                bar: 2,
                tempo: 122.0
            }
        );
        assert!(parse_reply_grid(&[0; 19]).is_empty());
    }

    fn cue_entry(slot: u8, kind: u8, time: u32, end: u32, name: &str, rgb: [u8; 3]) -> Vec<u8> {
        let mut text: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        if !name.is_empty() {
            text.extend([0, 0]);
        }
        let mut e = vec![0u8; REPLY_CUE + 0x12];
        e[0x04] = slot;
        e[0x06] = kind;
        e[0x0c..0x10].copy_from_slice(&time.to_le_bytes());
        e[0x10..0x14].copy_from_slice(&end.to_le_bytes());
        e[REPLY_CUE + 0x10..REPLY_CUE + 0x12].copy_from_slice(&(text.len() as u16).to_le_bytes());
        e.extend(&text);
        e.extend([0u8; 5]);
        e.extend(rgb);
        e.extend([0u8; 4]);
        let n = e.len() as u32;
        e[..4].copy_from_slice(&n.to_le_bytes());
        e
    }

    #[test]
    fn reply_cues_read_names_colors_loops_and_skip_deleted() {
        let mut b = cue_entry(1, 1, 31815, 0, "bar 16", [0xff, 0, 0x17]);
        b.extend(cue_entry(0, 2, 1000, 3000, "", [1, 2, 3]));
        b.extend(cue_entry(3, 0, 5, 0, "gone", [0; 3]));
        let mut short = vec![0u8; REPLY_CUE];
        short[0] = REPLY_CUE as u8;
        short[0x04] = 2;
        short[0x06] = 1;
        short[0x0c] = 9;
        b.extend(short);
        b.extend([0xff; 7]); // trailing junk ends the list
        let cues = parse_reply_cues(&b);
        assert_eq!(
            cues,
            [
                Cue {
                    color: "#ff0017".into(),
                    hot: "A".into(),
                    name: "bar 16".into(),
                    time: 31815,
                    ..Cue::default()
                },
                Cue {
                    end: 3000,
                    time: 1000,
                    ..Cue::default()
                },
                Cue {
                    hot: "B".into(),
                    time: 9,
                    ..Cue::default()
                },
            ]
        );
    }

    #[test]
    fn cues_land_on_the_nearest_beat_in_time_order() {
        let g = grid(&[100, 600, 1100, 1600]);
        assert_eq!(nearest_beat(&g, 0), 1);
        assert_eq!(nearest_beat(&g, 349), 1);
        assert_eq!(nearest_beat(&g, 350), 2);
        assert_eq!(nearest_beat(&g, 600), 2);
        assert_eq!(nearest_beat(&g, 99_999), 4);
        assert_eq!(nearest_beat(&[], 5), 0);
        let cues = on_grid(
            vec![
                Cue {
                    time: 1590,
                    ..Cue::default()
                },
                Cue {
                    time: 110,
                    ..Cue::default()
                },
            ],
            &g,
        );
        assert_eq!(
            cues.iter().map(|c| (c.time, c.beat)).collect::<Vec<_>>(),
            [(110, 1), (1590, 4)]
        );
        let times: Vec<u32> = g.iter().map(|b| b.at).collect();
        assert_eq!(grid_time(&times, 0, 120.0), 0);
        assert_eq!(grid_time(&times, 2, 120.0), 600);
        assert_eq!(grid_time(&times, 5, 120.0), 2000);
        // a track with no grid still moves: beat 1 at the track's bpm
        assert_eq!(grid_time(&[], 1, 120.0), 0);
        assert_eq!(grid_time(&[], 2, 120.0), 500);
        assert_eq!(grid_time(&[], 0, 120.0), 0);
        assert_eq!(grid_time(&[], 2, 0.0), 0);
    }

    #[test]
    fn analysis_file_sections() {
        let mut beats = Vec::new();
        for (bar, tempo, at) in [(1u16, 12800u16, 25u32), (2, 12800, 494)] {
            beats.extend(bar.to_be_bytes());
            beats.extend(tempo.to_be_bytes());
            beats.extend(at.to_be_bytes());
        }
        let mut file = tag(b"PMAI", 28, &[]);
        file.extend(tag(b"PWAV", 20, &[0x1f]));
        file.extend(tag(b"PQTZ", PQTZ_HEADER, &beats));
        file.extend(tag(b"PWV4", 24, &[0, 0, 0, 10, 20, 30]));
        let total = file.len() as u32;
        file[8..12].copy_from_slice(&total.to_be_bytes());
        let mut a = Analysis::default();
        a.sections(&file);
        assert_eq!(a.grid.len(), 2);
        assert_eq!(a.grid[1].at, 494);
        assert_eq!(a.grid[0].tempo, 128.0);
        assert_eq!(a.waveform, [10, 20, 30]); // the color preview wins
        let mut dat = tag(b"PMAI", 28, &[]);
        dat.extend(tag(b"PWAV", 20, &[0x1f]));
        a.sections(&dat);
        assert_eq!(a.waveform, [10, 20, 30]); // and is not replaced by a blue one
        a.sections(b"nope");
    }
}
