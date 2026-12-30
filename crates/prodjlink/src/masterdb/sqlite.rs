//! A minimal, read-only SQLite reader: enough to walk the tables of a
//! decrypted rekordbox `master.db` by b-tree, varint and record, with no
//! dependency and no SQL. It reads a schema table's columns and rows; the
//! joins and filters of the rekordbox queries live in [`super`], where the
//! column names are known.

use std::collections::BTreeMap;
use std::io;

const HEADER_LEN: usize = 100;
const MAGIC: &[u8; 16] = b"SQLite format 3\x00";

/// One cell value, as SQLite's serial types name it.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    /// The text of a `Text`, else `None`.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    /// An integer value: an `Int`, or the whole part of a `Real`.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Real(r) => Some(*r as i64),
            _ => None,
        }
    }
}

/// A table: its column names in order, and its rows.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

impl Table {
    /// The index of `name`, matched case-insensitively as SQLite does.
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(name))
    }

    /// The value at column `name` of `row`.
    pub fn get<'a>(&'a self, row: &'a [Value], name: &str) -> Option<&'a Value> {
        self.column_index(name).and_then(|i| row.get(i))
    }
}

/// A decrypted database in memory, page 1 at `pages[0]`.
pub struct Database {
    pages: Vec<Vec<u8>>,
    page_size: usize,
    reserved: usize,
    schema: BTreeMap<String, Schema>,
}

struct Schema {
    rootpage: u32,
    sql: String,
}

fn bad(text: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text.into())
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A big-endian 7-bit varint, up to nine bytes.
fn varint(b: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for i in 0..9 {
        let byte = *b.get(*at)?;
        *at += 1;
        if i == 8 {
            v = (v << 8) | u64::from(byte);
            return Some(v);
        }
        v = (v << 7) | u64::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(v);
        }
    }
    Some(v)
}

fn read_value(b: &[u8], at: &mut usize, serial: u64) -> Option<Value> {
    match serial {
        0 => Some(Value::Null),
        1..=6 => {
            let n = serial as usize;
            let bytes = b.get(*at..*at + n)?;
            *at += n;
            let mut v = 0i64;
            for &byte in bytes {
                v = (v << 8) | i64::from(byte);
            }
            // Sign-extend for 1, 2, 3, 5 byte ints.
            if n < 8 {
                let shift = 8 * n;
                v = (v << (64 - shift)) >> (64 - shift);
            }
            Some(Value::Int(v))
        }
        7 => {
            let bytes = b.get(*at..*at + 8)?;
            *at += 8;
            let mut be = [0u8; 8];
            be.copy_from_slice(bytes);
            Some(Value::Real(f64::from_be_bytes(be)))
        }
        8 => Some(Value::Int(0)),
        9 => Some(Value::Int(1)),
        n if n >= 12 && n % 2 == 0 => {
            let len = ((n - 12) / 2) as usize;
            let bytes = b.get(*at..*at + len)?;
            *at += len;
            Some(Value::Blob(bytes.to_vec()))
        }
        n if n >= 13 && n % 2 == 1 => {
            let len = ((n - 13) / 2) as usize;
            let bytes = b.get(*at..*at + len)?;
            *at += len;
            Some(Value::Text(String::from_utf8_lossy(bytes).into_owned()))
        }
        _ => None,
    }
}

/// Decode one record (header and body) into its column values.
fn record(payload: &[u8]) -> Option<Vec<Value>> {
    let mut at = 0;
    let header = varint(payload, &mut at)? as usize;
    if header == 0 || header > payload.len() {
        return None;
    }
    let mut serials = Vec::new();
    while at < header {
        serials.push(varint(payload, &mut at)?);
    }
    let mut out = Vec::with_capacity(serials.len());
    for serial in serials {
        out.push(read_value(payload, &mut at, serial)?);
    }
    Some(out)
}

impl Database {
    /// Parse a plaintext SQLite database from its bytes.
    pub fn open(bytes: &[u8]) -> io::Result<Database> {
        if bytes.len() < HEADER_LEN || &bytes[..16] != MAGIC {
            return Err(bad("sqlite: not a database"));
        }
        let raw_page_size = be16(bytes, 16) as usize;
        let page_size = if raw_page_size == 1 {
            65536
        } else {
            raw_page_size
        };
        if page_size < 512 || !page_size.is_multiple_of(2) || !bytes.len().is_multiple_of(page_size)
        {
            return Err(bad(format!("sqlite: page size {page_size}")));
        }
        let reserved = bytes[20] as usize;
        let pages = bytes
            .chunks(page_size)
            .map(|c| c.to_vec())
            .collect::<Vec<_>>();
        let mut db = Database {
            pages,
            page_size,
            reserved,
            schema: BTreeMap::new(),
        };
        db.read_schema()?;
        Ok(db)
    }

    fn page(&self, pgno: u32) -> &[u8] {
        &self.pages[(pgno - 1) as usize]
    }

    /// The bytes a page holds for the database proper: page 1 begins 100 in.
    fn header(&self, pgno: u32) -> usize {
        if pgno == 1 {
            HEADER_LEN
        } else {
            0
        }
    }

    /// Usable payload space of a page.
    fn usable(&self, pgno: u32) -> usize {
        self.page_size - self.reserved - self.header(pgno)
    }

    fn read_schema(&mut self) -> io::Result<()> {
        let mut payloads = Vec::new();
        self.collect_table_rows(1, &mut payloads)?;
        for payload in payloads {
            let Some(values) = record(&payload) else {
                continue;
            };
            let typ = values.first().and_then(Value::as_text).unwrap_or("");
            if typ != "table" && typ != "index" {
                continue;
            }
            let name = values
                .get(1)
                .and_then(Value::as_text)
                .unwrap_or("")
                .to_string();
            let rootpage = values.get(3).and_then(Value::as_int).unwrap_or(0) as u32;
            let sql = values
                .get(4)
                .and_then(Value::as_text)
                .unwrap_or("")
                .to_string();
            if typ == "table" && !name.starts_with("sqlite_") {
                self.schema.insert(name, Schema { rootpage, sql });
            }
        }
        Ok(())
    }

    /// Every cell payload of a table b-tree, in tree order.
    fn collect_table_rows(&self, pgno: u32, out: &mut Vec<Vec<u8>>) -> io::Result<()> {
        let data = self.page(pgno);
        let hdr = self.header(pgno);
        if hdr > data.len() {
            return Err(bad(format!("sqlite: short page {pgno}")));
        }
        let page_type = data[hdr];
        let n_cells = be16(data, hdr + 3) as usize;
        match page_type {
            13 => {
                for i in 0..n_cells {
                    let off = be16(data, hdr + 8 + 2 * i) as usize;
                    let (payload, _) = self.table_leaf_cell(data, pgno, off)?;
                    out.push(payload);
                }
            }
            5 => {
                for i in 0..n_cells {
                    let off = be16(data, hdr + 12 + 2 * i) as usize;
                    let child = be32(data, off);
                    self.collect_table_rows(child, out)?;
                }
                let right = be32(data, hdr + 8);
                if right != 0 {
                    self.collect_table_rows(right, out)?;
                }
            }
            _ => return Err(bad(format!("sqlite: page {pgno} is not a table b-tree"))),
        }
        Ok(())
    }

    /// A table leaf cell's payload (overflow pages followed) and rowid.
    fn table_leaf_cell(&self, data: &[u8], pgno: u32, at: usize) -> io::Result<(Vec<u8>, i64)> {
        let mut cur = at;
        let payload_size = varint(data, &mut cur).ok_or_else(|| bad("sqlite: bad cell"))? as usize;
        let rowid = varint(data, &mut cur).ok_or_else(|| bad("sqlite: bad rowid"))? as i64;
        let payload = self.read_payload(data, pgno, cur, payload_size)?;
        Ok((payload, rowid))
    }

    /// Read `payload_size` bytes from a cell's local area and any overflow.
    fn read_payload(
        &self,
        data: &[u8],
        pgno: u32,
        at: usize,
        payload_size: usize,
    ) -> io::Result<Vec<u8>> {
        let local = self.local_payload(pgno, payload_size);
        let mut out = Vec::with_capacity(payload_size);
        let take = local.min(data.len().saturating_sub(at));
        out.extend_from_slice(&data[at..at + take]);
        let mut left = payload_size.saturating_sub(take);
        let mut next = if left > 0 {
            let at = at + local;
            be32(data, at)
        } else {
            0
        };
        while left > 0 {
            if next == 0 || (next as usize) > self.pages.len() {
                return Err(bad("sqlite: dangling overflow page"));
            }
            let page = self.page(next);
            let cap = self.usable(next).saturating_sub(4);
            let n = left.min(cap);
            out.extend_from_slice(&page[4..4 + n]);
            left -= n;
            next = be32(page, 0);
        }
        Ok(out)
    }

    /// How much of a leaf cell's payload is stored on the page itself.
    fn local_payload(&self, pgno: u32, payload_size: usize) -> usize {
        let u = self.usable(pgno);
        let x = u.saturating_sub(35);
        if payload_size <= x {
            return payload_size;
        }
        let m = ((u - 12) * 32 / 255).saturating_sub(23);
        let k = m + (payload_size - m) % (u - 4);
        if k <= x {
            k
        } else {
            m
        }
    }

    /// All rows of the table `name`, as name → value.
    pub fn table(&self, name: &str) -> io::Result<Table> {
        let schema = self
            .schema
            .get(name)
            .ok_or_else(|| bad(format!("sqlite: no table {name}")))?;
        let columns = parse_columns(&schema.sql);
        let mut payloads = Vec::new();
        self.collect_table_rows(schema.rootpage, &mut payloads)?;
        let rows = payloads
            .into_iter()
            .filter_map(|p| record(&p))
            .filter(|row| row.len() >= columns.len())
            .collect();
        Ok(Table { columns, rows })
    }
}

/// The column names of a `CREATE TABLE` statement, in order. Column-level
/// constraints (PRIMARY KEY, UNIQUE, CHECK, FOREIGN KEY) have no name and are
/// skipped.
fn parse_columns(sql: &str) -> Vec<String> {
    let Some(open) = sql.find('(') else {
        return Vec::new();
    };
    let body = &sql[open + 1..];
    let mut depth: usize = 0;
    let mut in_quote = None;
    let mut end = body.len();
    for (i, c) in body.char_indices() {
        match in_quote {
            Some(q) if c == q => in_quote = None,
            Some(_) => {}
            None => match c {
                '\'' | '"' | '`' => in_quote = Some(c),
                '(' => depth += 1,
                ')' => {
                    if depth == 0 {
                        end = i;
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            },
        }
    }
    let body = &body[..end];
    let mut cols = Vec::new();
    for part in split_top_level(body, ',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(name) = first_ident(part) {
            cols.push(name);
        }
    }
    cols
}

fn split_top_level(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth: usize = 0;
    let mut in_quote = None;
    for (i, c) in s.char_indices() {
        match in_quote {
            Some(q) if c == q => in_quote = None,
            Some(_) => {}
            None => match c {
                '\'' | '"' | '`' => in_quote = Some(c),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                c if c == sep && depth == 0 => {
                    out.push(&s[start..i]);
                    start = i + c.len_utf8();
                }
                _ => {}
            },
        }
    }
    out.push(&s[start..]);
    out
}

/// The first identifier of a column definition: `"Name" TEXT`, `Name TEXT`,
/// or nothing for a table-level constraint.
fn first_ident(part: &str) -> Option<String> {
    let part = part.trim();
    let first = part.as_bytes().first()?;
    let name = match first {
        b'"' | b'`' | b'\'' => {
            let close = *first;
            let end = part[1..].find(close as char)? + 1;
            &part[1..end]
        }
        b'[' => {
            let end = part.find(']')?;
            &part[1..end]
        }
        _ => {
            let end = part
                .find(|c: char| c.is_whitespace() || c == '(')
                .unwrap_or(part.len());
            &part[..end]
        }
    };
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let upper = name.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "PRIMARY" | "UNIQUE" | "CHECK" | "FOREIGN" | "CONSTRAINT"
    ) {
        return None;
    }
    Some(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_encode_and_decode() {
        let mut at = 0;
        assert_eq!(varint(&[0x00], &mut at), Some(0));
        assert_eq!(at, 1);
        at = 0;
        assert_eq!(varint(&[0x7f], &mut at), Some(127));
        at = 0;
        assert_eq!(varint(&[0x81, 0x00], &mut at), Some(128));
        assert_eq!(at, 2);
        at = 0;
        // A nine-byte varint: the ninth byte is a whole byte.
        let mut nine = [0xff; 9];
        nine[8] = 0x01;
        assert_eq!(varint(&nine, &mut at), Some(0xffff_ffff_ffff_ff01));
    }

    #[test]
    fn records_decode_each_serial_type() {
        // header (2 bytes: size + one serial type) then a body.
        let payload = vec![0x02, 0x00];
        assert_eq!(record(&payload).unwrap(), [Value::Null]);

        let payload = vec![0x02, 0x01, 0x2a];
        assert_eq!(record(&payload).unwrap(), [Value::Int(42)]);

        let payload = vec![0x02, 0x08];
        assert_eq!(record(&payload).unwrap(), [Value::Int(0)]);

        let payload = vec![0x02, 0x11, b'h', b'i'];
        assert_eq!(record(&payload).unwrap(), [Value::Text("hi".into())]);

        let payload = vec![0x02, 0x12, 1, 2, 3];
        assert_eq!(record(&payload).unwrap(), [Value::Blob(vec![1, 2, 3])]);
    }

    #[test]
    fn a_negative_int_sign_extends() {
        let payload = vec![0x02, 0x01, 0xff];
        assert_eq!(record(&payload).unwrap(), [Value::Int(-1)]);
        let payload = vec![0x02, 0x02, 0xff, 0xff];
        assert_eq!(record(&payload).unwrap(), [Value::Int(-1)]);
    }

    #[test]
    fn create_table_columns_are_read_in_order() {
        let sql = r#"CREATE TABLE djmdContent ("ID" TEXT, Title TEXT, "BPM" INTEGER,
            PRIMARY KEY (ID), "ColorID" TEXT)"#;
        assert_eq!(parse_columns(sql), ["ID", "Title", "BPM", "ColorID"]);
    }
}
