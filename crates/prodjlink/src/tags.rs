//! Cover art embedded in an audio file's tags, found by reading only the
//! parts of the file that hold it: FLAC picture blocks, ID3v2 `APIC` frames
//! (MP3, and inside AIFF and WAV), and MP4 `covr` atoms. L1NK prefers this
//! art, at its full size, to the thumbnail a player's database keeps.

use std::collections::BTreeMap;
use std::io;

/// No embedded picture larger than this is read.
const MAX_IMAGE: u64 = 8 << 20;
/// No tag larger than this is read.
const MAX_TAG: u64 = 32 << 20;
const BLOCK: u64 = 32 << 10;
const FRONT_COVER: u32 = 3;

/// A file that can be read at any offset.
pub trait Source {
    fn size(&self) -> u64;
    /// Fill `buf` from `offset`, or fail.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()>;
}

impl Source for &[u8] {
    fn size(&self) -> u64 {
        self.len() as u64
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let from = usize::try_from(offset)
            .ok()
            .and_then(|o| self.get(o..o.checked_add(buf.len())?))
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        buf.copy_from_slice(from);
        Ok(())
    }
}

/// Reads through to a slow source a block at a time and keeps the blocks, so
/// the many small reads of a tag walk cost few round trips.
pub struct Blocks<S: Source> {
    blocks: BTreeMap<u64, Vec<u8>>,
    src: S,
}

impl<S: Source> Blocks<S> {
    pub fn new(src: S) -> Self {
        Blocks {
            blocks: BTreeMap::new(),
            src,
        }
    }
}

impl<S: Source> Source for Blocks<S> {
    fn size(&self) -> u64 {
        self.src.size()
    }

    fn read_at(&mut self, mut offset: u64, mut buf: &mut [u8]) -> io::Result<()> {
        let size = self.src.size();
        if offset
            .checked_add(buf.len() as u64)
            .is_none_or(|end| end > size)
        {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        while !buf.is_empty() {
            let index = offset / BLOCK;
            if !self.blocks.contains_key(&index) {
                let start = index * BLOCK;
                let mut block = vec![0u8; BLOCK.min(size - start) as usize];
                self.src.read_at(start, &mut block)?;
                self.blocks.insert(index, block);
            }
            let block = &self.blocks[&index];
            let at = (offset % BLOCK) as usize;
            let n = buf.len().min(block.len() - at);
            buf[..n].copy_from_slice(&block[at..at + n]);
            buf = &mut buf[n..];
            offset += n as u64;
        }
        Ok(())
    }
}

/// The width and height of a JPEG or PNG, and which it is. `None` for
/// anything else, which is then no cover art.
pub fn image_size(b: &[u8]) -> Option<(u32, u32, &'static str)> {
    if b.len() >= 24 && b.starts_with(b"\x89PNG\r\n\x1a\n") && &b[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
        let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
        return Some((w, h, "image/png"));
    }
    if !b.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    while at + 4 <= b.len() {
        if b[at] != 0xff {
            return None;
        }
        let marker = b[at + 1];
        if marker == 0xff {
            at += 1;
            continue;
        }
        if marker == 0x01 || (0xd0..=0xd8).contains(&marker) {
            at += 2;
            continue;
        }
        let len = u16::from_be_bytes([b[at + 2], b[at + 3]]) as usize;
        if matches!(marker, 0xc0..=0xc2) {
            if len < 7 || at + 9 > b.len() {
                return None;
            }
            let h = u16::from_be_bytes([b[at + 5], b[at + 6]]) as u32;
            let w = u16::from_be_bytes([b[at + 7], b[at + 8]]) as u32;
            return Some((w, h, "image/jpeg"));
        }
        if marker == 0xd9 || marker == 0xda || len < 2 {
            return None;
        }
        at += 2 + len;
    }
    None
}

struct Picture {
    front: bool,
    len: u64,
    offset: u64,
}

fn read(src: &mut dyn Source, offset: u64, n: usize) -> io::Result<Vec<u8>> {
    let mut b = vec![0u8; n];
    src.read_at(offset, &mut b)?;
    Ok(b)
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn syncsafe(b: &[u8]) -> u32 {
    b[..4].iter().fold(0, |n, &c| n << 7 | (c & 0x7f) as u32)
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("tags: {what}"))
}

/// A FLAC stream's picture blocks, from the `fLaC` marker at `at`.
fn flac(src: &mut dyn Source, mut at: u64, out: &mut Vec<Picture>) -> io::Result<()> {
    at += 4;
    loop {
        let head = read(src, at, 4)?;
        let (last, kind) = (head[0] & 0x80 != 0, head[0] & 0x7f);
        let len = (be32(&head) & 0x00ff_ffff) as u64;
        at += 4;
        if kind == 6 && len >= 32 {
            let fixed = read(src, at, 8)?;
            let (picture, mime) = (be32(&fixed), be32(&fixed[4..]) as u64);
            let desc = be32(&read(src, at + 8 + mime, 4)?) as u64;
            let tail = at + 8 + mime + 4 + desc + 16;
            let data = be32(&read(src, tail, 4)?) as u64;
            if tail + 4 + data <= at + len {
                out.push(Picture {
                    front: picture == FRONT_COVER,
                    len: data,
                    offset: tail + 4,
                });
            }
        }
        at += len;
        if last || at >= src.size() {
            return Ok(());
        }
    }
}

/// Undo ID3 unsynchronisation: a zero after 0xff was stuffed in.
fn resync(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        out.push(b[i]);
        if b[i] == 0xff && b.get(i + 1) == Some(&0) {
            i += 1;
        }
        i += 1;
    }
    out
}

/// The text before a terminator: one zero, or two for the UTF-16 encodings.
fn skip_text(b: &[u8], encoding: u8) -> Option<usize> {
    if encoding == 1 || encoding == 2 {
        let mut i = 0;
        while i + 1 < b.len() {
            if b[i] == 0 && b[i + 1] == 0 {
                return Some(i + 2);
            }
            i += 2;
        }
        return None;
    }
    b.iter().position(|&c| c == 0).map(|i| i + 1)
}

/// The picture in an `APIC` frame body (or a v2.2 `PIC`): its type and where
/// the image begins.
fn apic(body: &[u8], old: bool) -> Option<(u32, usize)> {
    let encoding = *body.first()?;
    let mut at = 1;
    if old {
        at += 3;
    } else {
        at += body[at..].iter().position(|&c| c == 0)? + 1;
    }
    let kind = *body.get(at)? as u32;
    at += 1;
    at += skip_text(body.get(at..)?, encoding)?;
    Some((kind, at))
}

/// The pictures of an ID3v2 tag at `at`. They are returned whole, since a tag
/// may need unsynchronising before a picture's bytes are its own.
fn id3(src: &mut dyn Source, at: u64, out: &mut Vec<(bool, Vec<u8>)>) -> io::Result<u64> {
    let head = read(src, at, 10)?;
    if &head[..3] != b"ID3" {
        return Err(bad("no ID3 tag"));
    }
    let (major, flags, size) = (head[3], head[5], syncsafe(&head[6..]) as u64);
    let end = at + 10 + size;
    if size > MAX_TAG || !(2..=4).contains(&major) {
        return Ok(end);
    }
    let mut tag = read(src, at + 10, size as usize)?;
    if flags & 0x80 != 0 && major < 4 {
        tag = resync(&tag);
    }
    let mut b = &tag[..];
    if flags & 0x40 != 0 && major >= 3 && b.len() >= 4 {
        let skip = if major == 4 {
            syncsafe(b) as usize
        } else {
            be32(b) as usize + 4
        };
        b = b.get(skip..).unwrap_or(&[]);
    }
    let header = if major == 2 { 6 } else { 10 };
    while b.len() > header && b[0] != 0 {
        let (id, len) = match major {
            2 => (&b[..3], (be32(&b[2..]) & 0x00ff_ffff) as usize),
            3 => (&b[..4], be32(&b[4..]) as usize),
            _ => (&b[..4], syncsafe(&b[4..]) as usize),
        };
        let frame_flags = if major == 2 { 0 } else { b[9] };
        let Some(body) = b.get(header..header + len) else {
            break;
        };
        b = &b[header + len..];
        if id != b"APIC" && id != b"PIC" {
            continue;
        }
        let mut body = body.to_vec();
        if major == 4 {
            if frame_flags & 0x01 != 0 && body.len() >= 4 {
                body.drain(..4);
            }
            if frame_flags & 0x02 != 0 || flags & 0x80 != 0 {
                body = resync(&body);
            }
        }
        if let Some((kind, start)) = apic(&body, major == 2) {
            out.push((kind == FRONT_COVER, body.split_off(start)));
        }
    }
    Ok(end)
}

/// The chunk of an AIFF or WAV file that holds an ID3 tag.
fn id3_chunk(src: &mut dyn Source, little: bool) -> io::Result<Option<u64>> {
    let mut at = 12;
    while at + 8 <= src.size() {
        let head = read(src, at, 8)?;
        let len = if little {
            u32::from_le_bytes([head[4], head[5], head[6], head[7]])
        } else {
            be32(&head[4..])
        } as u64;
        if head[..4].eq_ignore_ascii_case(b"ID3 ") {
            return Ok(Some(at + 8));
        }
        at += 8 + len + len % 2;
    }
    Ok(None)
}

/// One MP4 atom's header at `at`: its type, where its body begins and ends.
fn atom(src: &mut dyn Source, at: u64, limit: u64) -> io::Result<Option<([u8; 4], u64, u64)>> {
    if at + 8 > limit {
        return Ok(None);
    }
    let head = read(src, at, 8)?;
    let kind = [head[4], head[5], head[6], head[7]];
    let (body, end) = match be32(&head) as u64 {
        0 => (at + 8, limit),
        1 => {
            let wide = read(src, at + 8, 8)?;
            let n = u64::from_be_bytes(wide.try_into().unwrap_or([0; 8]));
            (at + 16, at.saturating_add(n))
        }
        n => (at + 8, at + n),
    };
    if end < body || end > limit {
        return Ok(None);
    }
    Ok(Some((kind, body, end)))
}

/// The body of the first atom of `kind` between `from` and `to`.
fn child(
    src: &mut dyn Source,
    kind: &[u8; 4],
    from: u64,
    to: u64,
) -> io::Result<Option<(u64, u64)>> {
    let mut at = from;
    while let Some((k, body, end)) = atom(src, at, to)? {
        if &k == kind {
            return Ok(Some((body, end)));
        }
        at = end;
    }
    Ok(None)
}

fn mp4(src: &mut dyn Source, out: &mut Vec<Picture>) -> io::Result<()> {
    let size = src.size();
    let Some((mut from, mut to)) = child(src, b"moov", 0, size)? else {
        return Ok(());
    };
    for kind in [b"udta", b"meta", b"ilst", b"covr"] {
        match child(src, kind, from, to)? {
            Some(found) => (from, to) = found,
            None => return Ok(()),
        }
        if kind == b"meta" {
            from += 4; // a version and flags come before its children
        }
    }
    let mut at = from;
    while let Some((kind, body, end)) = atom(src, at, to)? {
        if &kind == b"data" && end >= body + 8 {
            out.push(Picture {
                front: true,
                len: end - body - 8,
                offset: body + 8,
            });
        }
        at = end;
    }
    Ok(())
}

/// The cover art in a file's tags: the front cover if one is marked, and of
/// those the largest; `None` when the file has no JPEG or PNG embedded.
pub fn artwork(src: &mut dyn Source) -> io::Result<Option<Vec<u8>>> {
    if src.size() < 12 {
        return Ok(None);
    }
    let head = read(src, 0, 12)?;
    let mut ranges = Vec::new();
    let mut whole = Vec::new();
    if &head[..3] == b"ID3" {
        let end = id3(src, 0, &mut whole)?;
        if end + 4 <= src.size() && read(src, end, 4)? == b"fLaC" {
            flac(src, end, &mut ranges)?;
        }
    } else if &head[..4] == b"fLaC" {
        flac(src, 0, &mut ranges)?;
    } else if &head[4..8] == b"ftyp" {
        mp4(src, &mut ranges)?;
    } else if &head[..4] == b"FORM" || &head[..4] == b"RIFF" {
        if let Some(at) = id3_chunk(src, &head[..4] == b"RIFF")? {
            id3(src, at, &mut whole)?;
        }
    }
    for p in ranges {
        if p.len == 0 || p.len > MAX_IMAGE || p.offset + p.len > src.size() {
            continue;
        }
        whole.push((p.front, read(src, p.offset, p.len as usize)?));
    }
    let mut best: Option<(bool, u64, Vec<u8>)> = None;
    for (front, data) in whole {
        if data.is_empty() || data.len() as u64 > MAX_IMAGE {
            continue;
        }
        let Some((w, h, _)) = image_size(&data) else {
            continue;
        };
        let area = w as u64 * h as u64;
        let wins = best
            .as_ref()
            .is_none_or(|(f, a, _)| front && !f || front == *f && area > *a);
        if wins {
            best = Some((front, area, data));
        }
    }
    Ok(best.map(|(_, _, data)| data))
}

/// A file on disk, read at any offset. The tag walks of a folder scan read
/// the file directly, without loading it whole.
pub struct FileSource {
    pub file: std::fs::File,
    pub len: u64,
}

impl Source for FileSource {
    fn size(&self) -> u64 {
        self.len
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        use std::io::{Read, Seek, SeekFrom};
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(buf)
    }
}

/// The text a file's tags carry: what a folder scan lists a track by.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Meta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub key: String,
    pub bpm: f64,
}

/// The text metadata in a file's tags, from the same three families
/// [`artwork`] reads: ID3v2 (MP3, and inside AIFF and WAV), FLAC's Vorbis
/// comments, and MP4's `ilst` atoms. Empty fields mean the tag did not carry
/// them; a file with no tag at all gives an empty [`Meta`].
pub fn meta(src: &mut dyn Source) -> io::Result<Meta> {
    if src.size() < 12 {
        return Ok(Meta::default());
    }
    let head = read(src, 0, 12)?;
    if &head[..3] == b"ID3" {
        return id3_meta(src, 0);
    }
    if &head[..4] == b"fLaC" {
        return flac_meta(src, 0);
    }
    if &head[4..8] == b"ftyp" {
        return mp4_meta(src);
    }
    if &head[..4] == b"FORM" || &head[..4] == b"RIFF" {
        if let Some(at) = id3_chunk(src, &head[..4] == b"RIFF")? {
            return id3_meta(src, at);
        }
    }
    Ok(Meta::default())
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn utf16be(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_be_bytes(*p))
        .collect();
    String::from_utf16_lossy(&units)
}

/// The text of an ID3v2 text frame body (after the encoding byte).
fn id3_text(body: &[u8]) -> String {
    if body.is_empty() {
        return String::new();
    }
    let b = &body[1..];
    let text = match body[0] {
        1 => {
            if b.len() >= 2 {
                if u16::from_be_bytes([b[0], b[1]]) == 0xfffe {
                    let units: Vec<u16> = b[2..]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|p| u16::from_le_bytes(*p))
                        .collect();
                    String::from_utf16_lossy(&units)
                } else {
                    utf16be(&b[2..])
                }
            } else {
                String::new()
            }
        }
        2 => utf16be(b),
        3 => String::from_utf8_lossy(b).into_owned(),
        _ => latin1(b),
    };
    text.trim_end_matches('\0').to_string()
}

/// The text frames of an ID3v2 tag at `at`.
fn id3_meta(src: &mut dyn Source, at: u64) -> io::Result<Meta> {
    let head = read(src, at, 10)?;
    if &head[..3] != b"ID3" {
        return Err(bad("no ID3 tag"));
    }
    let (major, flags, size) = (head[3], head[5], syncsafe(&head[6..]) as u64);
    if size > MAX_TAG || !(2..=4).contains(&major) {
        return Ok(Meta::default());
    }
    let mut tag = read(src, at + 10, size as usize)?;
    if flags & 0x80 != 0 && major < 4 {
        tag = resync(&tag);
    }
    let mut b = &tag[..];
    if flags & 0x40 != 0 && major >= 3 && b.len() >= 4 {
        let skip = if major == 4 {
            syncsafe(b) as usize
        } else {
            be32(b) as usize + 4
        };
        b = b.get(skip..).unwrap_or(&[]);
    }
    let header = if major == 2 { 6 } else { 10 };
    let mut meta = Meta::default();
    while b.len() > header && b[0] != 0 {
        let (id, len) = match major {
            2 => (&b[..3], (be32(&b[2..]) & 0x00ff_ffff) as usize),
            3 => (&b[..4], be32(&b[4..]) as usize),
            _ => (&b[..4], syncsafe(&b[4..]) as usize),
        };
        let Some(body) = b.get(header..header + len) else {
            break;
        };
        b = &b[header + len..];
        let text = id3_text(body);
        match id {
            b"TIT2" | b"TT2" => meta.title = text,
            b"TPE1" | b"TP1" => meta.artist = text,
            b"TALB" | b"TAL" => meta.album = text,
            b"TCON" | b"TCO" => meta.genre = text,
            b"TKEY" | b"TKE" => meta.key = text,
            b"TBPM" | b"TBP" => meta.bpm = text.parse().unwrap_or(0.0),
            _ => {}
        }
    }
    Ok(meta)
}

/// A FLAC stream's Vorbis comment block, at the `fLaC` marker `at`.
fn flac_meta(src: &mut dyn Source, mut at: u64) -> io::Result<Meta> {
    at += 4;
    let mut meta = Meta::default();
    loop {
        let head = read(src, at, 4)?;
        let last = head[0] & 0x80 != 0;
        let kind = head[0] & 0x7f;
        let len = (be32(&head) & 0x00ff_ffff) as u64;
        if kind == 4 && len >= 8 {
            let body = read(src, at + 4, len as usize)?;
            vorbis(&body, &mut meta);
            return Ok(meta);
        }
        at += 4 + len;
        if last || at >= src.size() {
            return Ok(meta);
        }
    }
}

/// A Vorbis comment block's `KEY=value` fields.
fn vorbis(body: &[u8], meta: &mut Meta) {
    if body.len() < 8 {
        return;
    }
    let mut at = 4 + le32(body, 0) as usize;
    if at + 4 > body.len() {
        return;
    }
    let n = le32(body, at) as usize;
    at += 4;
    for _ in 0..n {
        if at + 4 > body.len() {
            break;
        }
        let len = le32(body, at) as usize;
        at += 4;
        if at + len > body.len() {
            break;
        }
        let s = String::from_utf8_lossy(&body[at..at + len]);
        at += len;
        if let Some((k, v)) = s.split_once('=') {
            match k.to_ascii_uppercase().as_str() {
                "TITLE" => meta.title = v.to_string(),
                "ARTIST" => meta.artist = v.to_string(),
                "ALBUM" => meta.album = v.to_string(),
                "GENRE" => meta.genre = v.to_string(),
                "KEY" => meta.key = v.to_string(),
                "BPM" => meta.bpm = v.parse().unwrap_or(0.0),
                _ => {}
            }
        }
    }
}

/// An MP4's `ilst` metadata atoms (`©nam`, `©ART`, `©alb`, `©gen`, `tmpo`).
fn mp4_meta(src: &mut dyn Source) -> io::Result<Meta> {
    let size = src.size();
    let mut meta = Meta::default();
    let Some((mut from, mut to)) = child(src, b"moov", 0, size)? else {
        return Ok(meta);
    };
    for kind in [b"udta", b"meta", b"ilst"] {
        match child(src, kind, from, to)? {
            Some(found) => (from, to) = found,
            None => return Ok(meta),
        }
        if kind == b"meta" {
            from += 4; // a version and flags come before its children
        }
    }
    let mut at = from;
    while let Some((kind, body, end)) = atom(src, at, to)? {
        if let Some((dbody, dend)) = child(src, b"data", body, end)? {
            if dend >= dbody + 8 {
                let value = read(src, dbody + 8, (dend - dbody - 8) as usize)?;
                match &kind {
                    b"tmpo" if value.len() >= 2 => {
                        meta.bpm = u16::from_be_bytes([value[0], value[1]]) as f64
                    }
                    b"\xa9nam" => meta.title = mp4_text(&value),
                    b"\xa9ART" | b"aART" => meta.artist = mp4_text(&value),
                    b"\xa9alb" => meta.album = mp4_text(&value),
                    b"\xa9gen" => meta.genre = mp4_text(&value),
                    _ => {}
                }
            }
        }
        at = end;
    }
    Ok(meta)
}

/// The text of an MP4 `data` atom: UTF-8 or UTF-16 by the atom's type word.
fn mp4_text(data: &[u8]) -> String {
    if data.len() < 8 {
        return String::new();
    }
    let b = &data[8..];
    let text = match be32(data) {
        0 => return String::new(), // binary (an image, say), not text
        2 => utf16be(b),
        _ => String::from_utf8_lossy(b).into_owned(),
    };
    text.trim_end_matches('\0').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut b = vec![
            0xff, 0xd8, 0xff, 0xe0, 0, 4, b'J', b'F', 0xff, 0xc2, 0, 11, 8,
        ];
        b.extend(h.to_be_bytes());
        b.extend(w.to_be_bytes());
        b.extend([1, 1, 0x11, 0, 0xff, 0xd9]);
        b
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 2, 0, 0, 0]);
        b
    }

    #[test]
    fn image_sizes() {
        assert_eq!(
            image_size(&jpeg(1280, 720)),
            Some((1280, 720, "image/jpeg"))
        );
        assert_eq!(image_size(&png(80, 81)), Some((80, 81, "image/png")));
        assert_eq!(image_size(b"GIF89a.................."), None);
        assert_eq!(image_size(&jpeg(4, 4)[..10]), None);
        assert_eq!(image_size(&[0xff, 0xd8, 0xff, 0xd9, 0, 0]), None);
    }

    fn flac_picture(kind: u32, image: &[u8], last: bool) -> Vec<u8> {
        let mut body = kind.to_be_bytes().to_vec();
        body.extend(10u32.to_be_bytes());
        body.extend(b"image/jpeg");
        body.extend(3u32.to_be_bytes());
        body.extend(b"art");
        body.extend([0u8; 16]);
        body.extend((image.len() as u32).to_be_bytes());
        body.extend(image);
        let mut b = ((body.len() as u32) | if last { 0x8600_0000 } else { 0x0600_0000 })
            .to_be_bytes()
            .to_vec();
        b.extend(body);
        b
    }

    fn flac_file(pictures: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut f = b"fLaC".to_vec();
        f.extend([0, 0, 0, 34]);
        f.extend([0u8; 34]);
        for (i, (kind, image)) in pictures.iter().enumerate() {
            f.extend(flac_picture(*kind, image, i + 1 == pictures.len()));
        }
        f.extend([0xff, 0xf8, 1, 2, 3]);
        f
    }

    #[test]
    fn flac_prefers_the_front_cover_then_the_largest() {
        let (small, big, back) = (jpeg(80, 80), jpeg(1280, 1280), jpeg(3000, 3000));
        let f = flac_file(&[(3, small.clone()), (4, back.clone()), (3, big.clone())]);
        assert_eq!(artwork(&mut &f[..]).unwrap(), Some(big.clone()));
        let f = flac_file(&[(0, small.clone()), (4, back.clone())]);
        assert_eq!(artwork(&mut &f[..]).unwrap(), Some(back));
        let f = flac_file(&[(3, b"not an image".to_vec())]);
        assert_eq!(artwork(&mut &f[..]).unwrap(), None);
        // Through the block reader, with the picture across blocks.
        let mut huge = jpeg(500, 500);
        huge.resize(100_000, 7);
        let f = flac_file(&[(3, huge.clone())]);
        assert_eq!(artwork(&mut Blocks::new(&f[..])).unwrap(), Some(huge));
    }

    fn syncsafe_bytes(n: u32) -> [u8; 4] {
        [
            (n >> 21) as u8 & 0x7f,
            (n >> 14) as u8 & 0x7f,
            (n >> 7) as u8 & 0x7f,
            n as u8 & 0x7f,
        ]
    }

    fn id3_tag(major: u8, frames: &[u8]) -> Vec<u8> {
        let mut t = vec![b'I', b'D', b'3', major, 0, 0];
        t.extend(syncsafe_bytes(frames.len() as u32 + 16));
        t.extend(frames);
        t.extend([0u8; 16]);
        t
    }

    fn apic_frame(major: u8, kind: u8, image: &[u8]) -> Vec<u8> {
        let mut body = vec![1u8];
        body.extend(b"image/jpeg\0");
        body.push(kind);
        body.extend([0xff, 0xfe, b'a', 0, 0, 0]);
        body.extend(image);
        let mut f = b"APIC".to_vec();
        if major == 4 {
            f.extend(syncsafe_bytes(body.len() as u32));
        } else {
            f.extend((body.len() as u32).to_be_bytes());
        }
        f.extend([0, 0]);
        f.extend(body);
        f
    }

    #[test]
    fn id3_pictures_in_mp3_aiff_and_wav() {
        let art = jpeg(600, 600);
        for major in [3, 4] {
            let mut frames = b"TIT2\0\0\0\x03\0\0\0Go".to_vec();
            frames.extend(apic_frame(major, 0, &jpeg(900, 900)));
            frames.extend(apic_frame(major, 3, &art));
            let mut mp3 = id3_tag(major, &frames);
            mp3.extend([0xff, 0xfb, 0x90, 0]);
            assert_eq!(artwork(&mut &mp3[..]).unwrap(), Some(art.clone()));

            let tag = id3_tag(major, &apic_frame(major, 3, &art));
            let mut aiff = b"FORM\0\0\0\0AIFFCOMM\0\0\0\x03abc\0ID3 ".to_vec();
            aiff.extend((tag.len() as u32).to_be_bytes());
            aiff.extend(&tag);
            assert_eq!(artwork(&mut &aiff[..]).unwrap(), Some(art.clone()));

            let mut wav = b"RIFF\0\0\0\0WAVEfmt \x02\0\0\0abid3 ".to_vec();
            wav.extend((tag.len() as u32).to_le_bytes());
            wav.extend(&tag);
            assert_eq!(artwork(&mut &wav[..]).unwrap(), Some(art.clone()));
        }
        // v2.2 names the format in three letters.
        let mut body = vec![0u8];
        body.extend(b"JPG\x03\0");
        body.extend(&art);
        let mut frame = b"PIC".to_vec();
        frame.extend(&(body.len() as u32).to_be_bytes()[1..]);
        frame.extend(body);
        assert_eq!(artwork(&mut &id3_tag(2, &frame)[..]).unwrap(), Some(art));
        // No picture, and a torn tag.
        let plain = id3_tag(3, b"TIT2\0\0\0\x03\0\0\0Go");
        assert_eq!(artwork(&mut &plain[..]).unwrap(), None);
        assert!(artwork(&mut &plain[..plain.len() - 5]).is_err());
    }

    #[test]
    fn unsynchronised_tags_are_put_back() {
        assert_eq!(
            resync(&[1, 0xff, 0, 0xe0, 0xff, 0, 0]),
            [1, 0xff, 0xe0, 0xff, 0]
        );
        let art = jpeg(600, 600);
        let mut stuffed = Vec::new();
        for (i, &c) in art.iter().enumerate() {
            stuffed.push(c);
            if c == 0xff && art.get(i + 1).is_some_and(|&n| n >= 0xe0 || n == 0) {
                stuffed.push(0);
            }
        }
        // A frame's size is its size before the zeros were stuffed in.
        let head = b"image/jpeg\0\x03\0";
        let mut frame = b"APIC".to_vec();
        frame.extend((1 + head.len() as u32 + art.len() as u32).to_be_bytes());
        frame.extend([0, 0, 0]);
        frame.extend(head);
        frame.extend(&stuffed);
        let mut tag = id3_tag(3, &frame);
        tag[5] = 0x80;
        assert_eq!(artwork(&mut &tag[..]).unwrap(), Some(art));
    }

    fn atom_bytes(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut a = (body.len() as u32 + 8).to_be_bytes().to_vec();
        a.extend(kind);
        a.extend(body);
        a
    }

    #[test]
    fn mp4_cover_atoms() {
        let art = png(1000, 1000);
        let mut data = vec![0, 0, 0, 14, 0, 0, 0, 0];
        data.extend(&art);
        let mut small = vec![0, 0, 0, 13, 0, 0, 0, 0];
        small.extend(jpeg(100, 100));
        let mut covr = atom_bytes(b"data", &small);
        covr.extend(atom_bytes(b"data", &data));
        let mut ilst = atom_bytes(b"\xa9nam", &atom_bytes(b"data", b"\0\0\0\x01\0\0\0\0Go"));
        ilst.extend(atom_bytes(b"covr", &covr));
        let mut meta = vec![0u8; 4];
        meta.extend(atom_bytes(b"hdlr", &[0; 25]));
        meta.extend(atom_bytes(b"ilst", &ilst));
        let mut moov = atom_bytes(b"mvhd", &[0; 100]);
        moov.extend(atom_bytes(b"udta", &atom_bytes(b"meta", &meta)));
        let mut file = atom_bytes(b"ftyp", b"M4A \0\0\0\0");
        file.extend(atom_bytes(b"mdat", &[9; 5000]));
        file.extend(atom_bytes(b"moov", &moov));
        assert_eq!(artwork(&mut &file[..]).unwrap(), Some(art));
        let bare = atom_bytes(b"ftyp", b"M4A \0\0\0\0");
        assert_eq!(artwork(&mut &bare[..]).unwrap(), None);
    }

    #[test]
    fn block_reader_refuses_reads_past_the_end() {
        let data: Vec<u8> = (0..100_000u32).map(|i| i as u8).collect();
        let mut b = Blocks::new(&data[..]);
        let mut buf = [0u8; 10];
        b.read_at(32_763, &mut buf).unwrap();
        assert_eq!(buf, data[32_763..32_773]);
        b.read_at(99_990, &mut buf).unwrap();
        assert_eq!(buf, data[99_990..]);
        assert!(b.read_at(99_991, &mut buf).is_err());
    }

    fn id3_text_frame(id: &[u8; 4], text: &str) -> Vec<u8> {
        let mut body = vec![3u8]; // UTF-8
        body.extend(text.as_bytes());
        let mut f = id.to_vec();
        f.extend((body.len() as u32).to_be_bytes());
        f.extend([0, 0]);
        f.extend(&body);
        f
    }

    #[test]
    fn text_tags_read_metadata() {
        let mut frames = Vec::new();
        for (id, text) in [
            (b"TIT2", "Go"),
            (b"TPE1", "Moby"),
            (b"TALB", "Go"),
            (b"TCON", "Techno"),
            (b"TKEY", "9A"),
            (b"TBPM", "127"),
        ] {
            frames.extend(id3_text_frame(id, text));
        }
        let tag = id3_tag(3, &frames);
        let m = meta(&mut &tag[..]).unwrap();
        assert_eq!(m.title, "Go");
        assert_eq!(m.artist, "Moby");
        assert_eq!(m.album, "Go");
        assert_eq!(m.genre, "Techno");
        assert_eq!(m.key, "9A");
        assert_eq!(m.bpm, 127.0);
        // A file with no tag gives an empty meta, not an error.
        assert_eq!(
            meta(&mut &b"\0\0\0\0\0\0\0\0\0\0\0\0"[..]).unwrap(),
            Meta::default()
        );
    }
}
