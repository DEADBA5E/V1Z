//! A minimal read-only SQLite file reader.
//!
//! deadcatalog's `.cdb` is a SQLite database; the deadguild reads it with its
//! own code, not a C library. This is just enough of the SQLite file format to
//! read the rows of a catalog: the 100-byte header, the table b-trees, records,
//! and overflow pages. It reads only — no page cache, no write path, no index
//! b-trees, no WAL.
//!
//! The format is SQLite's, as documented at <https://www.sqlite.org/fileformat2.html>.

use std::fmt;

/// A SQLite read error, with the context of what was being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// One column value, decoded from a record.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Integer(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_blob(&self) -> Option<&[u8]> {
        match self {
            Value::Blob(b) => Some(b),
            _ => None,
        }
    }

    /// `Values.string` from the reference: text as-is, a blob decoded as UTF-8,
    /// anything else empty.
    pub fn as_string(&self) -> String {
        match self {
            Value::Text(s) => s.clone(),
            Value::Blob(b) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        }
    }
}

/// A decoded table: its column names (in CREATE TABLE order) and its rows.
#[derive(Debug, Clone)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

impl Table {
    /// The index of `column`, or `None` when the table has no such column.
    pub fn column_index(&self, column: &str) -> Option<usize> {
        self.columns.iter().position(|c| c == column)
    }

    /// A cell's value by column name.
    pub fn get<'a>(&self, row: &'a [Value], column: &str) -> Option<&'a Value> {
        self.column_index(column).and_then(|i| row.get(i))
    }
}

/// The SQLite page kinds the reader walks.
#[allow(dead_code)]
const INTERIOR_TABLE_PAGE: u8 = 0x05;
#[allow(dead_code)]
const INTERIOR_INDEX_PAGE: u8 = 0x02;
#[allow(dead_code)]
const LEAF_INDEX_PAGE: u8 = 0x0a;
const LEAF_TABLE_PAGE: u8 = 0x0d;

/// A SQLite database file, opened read-only.
pub struct Database {
    data: Vec<u8>,
    page_size: usize,
    usable: usize,
}

impl Database {
    /// Open a database from its bytes, checking the header.
    pub fn open(data: Vec<u8>) -> Result<Database> {
        if data.len() < 100 {
            return Err(Error::new(
                "not a SQLite database: file is shorter than its header",
            ));
        }
        if &data[0..16] != b"SQLite format 3\0" {
            return Err(Error::new("not a SQLite database: bad header magic"));
        }
        let page_size = match u16_be(&data, 16) {
            1 => 65_536,
            n if n >= 512 && n.is_power_of_two() => n as usize,
            n => return Err(Error::new(format!("bad SQLite page size {n}"))),
        };
        let reserved = data[20] as usize;
        let page_count = u32_be(&data, 28) as usize;
        let expected = page_size.saturating_mul(page_count);
        if data.len() < expected {
            return Err(Error::new(format!(
                "SQLite file is truncated: {page_count} pages of {page_size} bytes, {} bytes present",
                data.len()
            )));
        }
        let usable = page_size - reserved;
        if usable < 480 {
            return Err(Error::new(format!(
                "SQLite usable page size {usable} is too small"
            )));
        }
        Ok(Database {
            data,
            page_size,
            usable,
        })
    }

    /// The whole page `n` (1-based) as bytes, exactly `page_size` long.
    fn page(&self, n: usize) -> &[u8] {
        let start = (n - 1) * self.page_size;
        &self.data[start..start + self.page_size]
    }

    /// Read one table by name: its column names and rows in rowid order.
    pub fn read_table(&self, name: &str) -> Result<Table> {
        let (root, sql) = self.schema_entry(name)?;
        let columns = parse_columns(&sql)?;
        let rowid_col = rowid_alias_index(&sql);
        let rows = self.walk_table(root, rowid_col)?;
        Ok(Table { columns, rows })
    }

    /// The schema's `(rootpage, sql)` for a table.
    fn schema_entry(&self, name: &str) -> Result<(usize, String)> {
        // sqlite_schema is always table 1 (root page 1); its columns are
        // (type, name, tbl_name, rootpage, sql).
        for row in self.walk_table(1, None)? {
            let kind = row.first().map(Value::as_string).unwrap_or_default();
            if kind != "table" {
                continue;
            }
            if row.get(1).map(Value::as_string).as_deref() == Some(name) {
                let root = row
                    .get(3)
                    .and_then(Value::as_i64)
                    .ok_or_else(|| Error::new(format!("table {name}: no root page")))?;
                if root <= 0 {
                    return Err(Error::new(format!("table {name}: bad root page {root}")));
                }
                let sql = row.get(4).map(Value::as_string).unwrap_or_default();
                return Ok((root as usize, sql));
            }
        }
        Err(Error::new(format!("no such table: {name}")))
    }

    /// All rows of the table b-tree rooted at `root`, in rowid order.
    ///
    /// `rowid_col` is the position of the table's `INTEGER PRIMARY KEY`
    /// column, when it has one: such a column is stored as the rowid, not in
    /// the record, so it is spliced back in here.
    fn walk_table(&self, root: usize, rowid_col: Option<usize>) -> Result<Vec<Vec<Value>>> {
        let mut rows = Vec::new();
        self.walk_page(root, rowid_col, &mut rows)?;
        Ok(rows)
    }

    fn walk_page(
        &self,
        page_no: usize,
        rowid_col: Option<usize>,
        rows: &mut Vec<Vec<Value>>,
    ) -> Result<()> {
        let page = self.page(page_no);
        // Page 1 carries the 100-byte file header before its b-tree header.
        let hdr = if page_no == 1 { 100 } else { 0 };
        let kind = page[hdr];
        let cells = u16_be(page, hdr + 3) as usize;
        match kind {
            LEAF_TABLE_PAGE => {
                for i in 0..cells {
                    let off = u16_be(page, hdr + 8 + 2 * i) as usize;
                    let cell = &page[off..];
                    let (rowid, payload) =
                        self.read_table_leaf_cell(cell, self.page_usable(page_no))?;
                    let mut record = decode_record(&payload)?;
                    if let Some(col) = rowid_col {
                        // A rowid-alias column is stored as the rowid; its
                        // record slot is a NULL placeholder (when it is there).
                        if col < record.len() {
                            record[col] = Value::Integer(rowid);
                        } else {
                            record.insert(col, Value::Integer(rowid));
                        }
                    }
                    rows.push(record);
                }
                Ok(())
            }
            INTERIOR_TABLE_PAGE => {
                for i in 0..cells {
                    let off = u16_be(page, hdr + 12 + 2 * i) as usize;
                    let left = u32_be(page, off) as usize;
                    self.walk_page(left, rowid_col, rows)?;
                }
                let right = u32_be(page, hdr + 8) as usize;
                self.walk_page(right, rowid_col, rows)
            }
            other => Err(Error::new(format!(
                "page {page_no}: unsupported page type {other}"
            ))),
        }
    }

    /// A table b-tree leaf cell: `(rowid, payload)`, overflow pages followed.
    fn read_table_leaf_cell(&self, cell: &[u8], usable: usize) -> Result<(i64, Vec<u8>)> {
        let (payload_len, mut pos) = read_varint(cell, 0)?;
        let payload_len = payload_len as usize;
        let (rowid, next) = read_varint(cell, pos)?;
        pos = next;

        let local = local_leaf_payload(payload_len, usable);
        if pos + local.min(payload_len) > cell.len() {
            return Err(Error::new("leaf cell is shorter than its local payload"));
        }
        let mut payload = Vec::with_capacity(payload_len);
        payload.extend_from_slice(&cell[pos..pos + local.min(payload_len)]);
        if payload_len > local {
            if pos + local + 4 > cell.len() {
                return Err(Error::new("leaf cell has no overflow pointer"));
            }
            let first = u32_be(cell, pos + local) as usize;
            self.read_overflow(first, payload_len - local, &mut payload)?;
        }
        Ok((rowid as i64, payload))
    }

    /// The usable size of page `n`: page 1 loses its 100-byte file header.
    fn page_usable(&self, page_no: usize) -> usize {
        self.usable - if page_no == 1 { 100 } else { 0 }
    }

    /// Append `remaining` bytes from the overflow chain starting at `first`.
    fn read_overflow(&self, first: usize, mut remaining: usize, out: &mut Vec<u8>) -> Result<()> {
        let capacity = self.usable - 4;
        let mut page_no = first;
        while remaining > 0 {
            if page_no == 0 || page_no * self.page_size > self.data.len() {
                return Err(Error::new("overflow chain ends early"));
            }
            let page = self.page(page_no);
            let take = remaining.min(capacity);
            out.extend_from_slice(&page[4..4 + take]);
            remaining -= take;
            if remaining > 0 {
                page_no = u32_be(page, 0) as usize;
            }
        }
        Ok(())
    }
}

/// How much of a leaf-cell payload sits on the page, the rest on overflow
/// pages. SQLite's table leaf formula: X = U-35; when P > X the on-page
/// count is M + ((P-M) % (U-4)) with M = ((U-12)*32/255)-23.
fn local_leaf_payload(payload_len: usize, usable: usize) -> usize {
    let x = usable - 35;
    if payload_len <= x {
        return payload_len;
    }
    let m = ((usable - 12) * 32 / 255).saturating_sub(23);
    let k = m + ((payload_len - m) % (usable - 4));
    // SQLite's rule: the computed local size must not exceed X, else the
    // cell keeps only M bytes on the page and the rest spills to overflow.
    if k <= x {
        k
    } else {
        m
    }
}

/// A big-endian variable-length integer (1-9 bytes, 7 bits a byte).
fn read_varint(b: &[u8], mut pos: usize) -> Result<(u64, usize)> {
    let mut value: u64 = 0;
    for _ in 0..9 {
        let byte = *b
            .get(pos)
            .ok_or_else(|| Error::new("varint runs past the end of its bytes"))?;
        value = (value << 7) | (byte & 0x7f) as u64;
        pos += 1;
        if byte & 0x80 == 0 {
            return Ok((value, pos));
        }
    }
    Err(Error::new("varint is longer than 9 bytes"))
}

/// Decode one record (a row's payload: header + body) into column values.
fn decode_record(payload: &[u8]) -> Result<Vec<Value>> {
    if payload.is_empty() {
        return Ok(Vec::new());
    }
    let (header_size, mut pos) = read_varint(payload, 0)?;
    let header_size = header_size as usize;
    if header_size == 0 {
        return Ok(Vec::new());
    }
    if header_size > payload.len() {
        return Err(Error::new("record header is longer than its payload"));
    }
    let mut serial_types = Vec::new();
    while pos < header_size {
        let (st, next) = read_varint(payload, pos)?;
        serial_types.push(st);
        pos = next;
    }
    let mut body = header_size;
    let mut values = Vec::with_capacity(serial_types.len());
    for st in serial_types {
        values.push(decode_value(st, payload, &mut body)?);
    }
    Ok(values)
}

/// One column of a record, its serial type decoded at `body` (advanced past it).
fn decode_value(serial: u64, payload: &[u8], body: &mut usize) -> Result<Value> {
    match serial {
        0 => Ok(Value::Null),
        1 => read_int(payload, body, 1),
        2 => read_int(payload, body, 2),
        3 => read_int(payload, body, 3),
        4 => read_int(payload, body, 4),
        5 => read_int(payload, body, 6),
        6 => read_int(payload, body, 8),
        7 => {
            let size = 8usize;
            let bytes = take(payload, body, size)?;
            Ok(Value::Real(f64::from_be_bytes(bytes.try_into().unwrap())))
        }
        8 => Ok(Value::Integer(0)),
        9 => Ok(Value::Integer(1)),
        n if n >= 12 && n % 2 == 0 => {
            let size = ((n - 12) / 2) as usize;
            Ok(Value::Blob(take(payload, body, size)?.to_vec()))
        }
        n if n >= 13 && n % 2 == 1 => {
            let size = ((n - 13) / 2) as usize;
            let bytes = take(payload, body, size)?;
            Ok(Value::Text(String::from_utf8_lossy(bytes).into_owned()))
        }
        other => Err(Error::new(format!("reserved SQLite serial type {other}"))),
    }
}

fn read_int(payload: &[u8], body: &mut usize, size: usize) -> Result<Value> {
    let bytes = take(payload, body, size)?;
    let mut v: i64 = 0;
    for &b in bytes {
        v = (v << 8) | b as i64;
    }
    Ok(Value::Integer(v))
}

fn take<'a>(payload: &'a [u8], body: &mut usize, size: usize) -> Result<&'a [u8]> {
    let end = body
        .checked_add(size)
        .ok_or_else(|| Error::new("record field overflows"))?;
    if end > payload.len() {
        return Err(Error::new("record body is shorter than its fields"));
    }
    let slice = &payload[*body..end];
    *body = end;
    Ok(slice)
}

fn u16_be(b: &[u8], i: usize) -> u16 {
    (b[i] as u16) << 8 | b[i + 1] as u16
}

fn u32_be(b: &[u8], i: usize) -> u32 {
    (u16_be(b, i) as u32) << 16 | u16_be(b, i + 2) as u32
}

/// The column names of a `CREATE TABLE … ( … )` statement, in declaration
/// order. Table-level constraints (PRIMARY KEY, FOREIGN KEY, UNIQUE, CHECK)
/// are skipped; nested parentheses, strings, and quoted identifiers are kept
/// intact.
fn parse_columns(sql: &str) -> Result<Vec<String>> {
    let open = sql
        .find('(')
        .ok_or_else(|| Error::new("CREATE TABLE has no column list"))?;
    let body = column_list(sql, open)?;
    let mut names = Vec::new();
    for spec in split_top_level(body) {
        if let Some(name) = column_name(spec.trim()) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return Err(Error::new("CREATE TABLE has no columns"));
    }
    Ok(names)
}

/// The text between a statement's first `(` and its matching `)`.
fn column_list(sql: &str, open: usize) -> Result<&str> {
    let bytes = sql.as_bytes();
    let mut depth = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    for (i, &b) in bytes.iter().enumerate().skip(open + 1) {
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            continue;
        }
        if in_double {
            if b == b'"' {
                in_double = false;
            }
            continue;
        }
        match b {
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'(' => depth += 1,
            b')' => {
                if depth == 0 {
                    return Ok(&sql[open + 1..i]);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    Err(Error::new("CREATE TABLE column list is not closed"))
}

/// Split a column list on top-level commas (outside parentheses and strings).
fn split_top_level(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            continue;
        }
        if in_double {
            if b == b'"' {
                in_double = false;
            }
            continue;
        }
        match b {
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                parts.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[start..]);
    parts
}

/// The position of the table's rowid-alias column, when it has one: a column
/// declared exactly `INTEGER PRIMARY KEY` (not `… PRIMARY KEY DESC`) is stored
/// as the rowid and omitted from the record, so the reader splices it back.
fn rowid_alias_index(sql: &str) -> Option<usize> {
    let open = sql.find('(')?;
    let body = column_list(sql, open).ok()?;
    split_top_level(body).into_iter().position(is_rowid_alias)
}

/// Whether one column definition declares the rowid-alias column.
fn is_rowid_alias(spec: &str) -> bool {
    let s = spec.trim();
    if s.is_empty() {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    for keyword in ["primary", "foreign", "unique", "check", "constraint"] {
        if lower == keyword
            || lower.starts_with(&format!("{keyword} "))
            || lower.starts_with(&format!("{keyword}\t"))
            || lower.starts_with(&format!("{keyword}("))
        {
            return false;
        }
    }
    // The declared type, the token after the column name, must be exactly
    // INTEGER, and PRIMARY KEY must be a column constraint (not DESC).
    if !first_token(skip_ident(s)).eq_ignore_ascii_case("integer") {
        return false;
    }
    lower.contains("primary key") && !lower.contains("primary key desc")
}

/// The column definition after its leading identifier.
fn skip_ident(s: &str) -> &str {
    let b = s.as_bytes();
    if b.is_empty() {
        return s;
    }
    match b[0] {
        b'"' | b'`' => {
            let close = if b[0] == b'"' { b'"' } else { b'`' };
            s[1..]
                .find(close as char)
                .map(|i| &s[i + 2..])
                .unwrap_or(&s[s.len()..])
        }
        b'[' => s[1..]
            .find(']')
            .map(|i| &s[i + 2..])
            .unwrap_or(&s[s.len()..]),
        _ => {
            let end = s
                .find(|c: char| c.is_whitespace() || c == '(')
                .unwrap_or(s.len());
            &s[end..]
        }
    }
}

/// The first whitespace- or parenthesis-terminated token of `s`.
fn first_token(s: &str) -> &str {
    let s = s.trim_start();
    let end = s
        .find(|c: char| c.is_whitespace() || c == '(')
        .unwrap_or(s.len());
    &s[..end]
}

/// The first identifier of a column definition, or `None` for a table-level
/// constraint.
fn column_name(spec: &str) -> Option<String> {
    if spec.is_empty() {
        return None;
    }
    let lower = spec.to_ascii_lowercase();
    for keyword in ["primary", "foreign", "unique", "check", "constraint"] {
        if lower == keyword
            || lower.starts_with(&format!("{keyword} "))
            || lower.starts_with(&format!("{keyword}\t"))
            || lower.starts_with(&format!("{keyword}("))
        {
            return None;
        }
    }
    let b = spec.as_bytes();
    match b[0] {
        b'"' | b'`' | b'[' => {
            let close = match b[0] {
                b'"' => b'"',
                b'`' => b'`',
                _ => b']',
            };
            let end = spec[1..].find(close as char)? + 1;
            Some(spec[1..end].to_string())
        }
        _ => {
            let end = spec
                .find(|c: char| c.is_whitespace() || c == '(')
                .unwrap_or(spec.len());
            Some(spec[..end].to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_decodes_each_width() {
        // 0 -> one byte 0x00
        assert_eq!(read_varint(&[0x00], 0).unwrap(), (0, 1));
        // 1 -> 0x01
        assert_eq!(read_varint(&[0x01], 0).unwrap(), (1, 1));
        // 127 -> 0x7f (max single byte)
        assert_eq!(read_varint(&[0x7f], 0).unwrap(), (127, 1));
        // 128 -> 0x81 0x00
        assert_eq!(read_varint(&[0x81, 0x00], 0).unwrap(), (128, 2));
        // 200 -> 0x81 0x48
        assert_eq!(read_varint(&[0x81, 0x48], 0).unwrap(), (200, 2));
        // 16384 -> 0x81 0x80 0x00
        assert_eq!(read_varint(&[0x81, 0x80, 0x00], 0).unwrap(), (16384, 3));
    }

    #[test]
    fn varint_rejects_overlong() {
        assert!(read_varint(&[0x80; 9], 0).is_err());
    }

    #[test]
    fn record_decodes_mixed_types() {
        // header: 5 bytes (1 varint for size + 4 serial-type varints)
        // columns: NULL(0), int8 42(1), text "ab"(2 chars -> type 17), blob [0x01](type 14)
        let mut record = vec![0x05, 0x00, 0x01, 0x11, 0x0e];
        record.push(42);
        record.extend_from_slice(b"ab");
        record.push(0x01);
        let values = decode_record(&record).unwrap();
        assert_eq!(values.len(), 4);
        assert_eq!(values[0], Value::Null);
        assert_eq!(values[1], Value::Integer(42));
        assert_eq!(values[2], Value::Text("ab".to_string()));
        assert_eq!(values[3], Value::Blob(vec![0x01]));
    }

    #[test]
    fn parse_columns_reads_names_and_skips_constraints() {
        let sql = "CREATE TABLE t (a text, \"key\" text CHECK (\"key\" IN ('1A')), b integer, PRIMARY KEY (a), FOREIGN KEY (b) REFERENCES o(x), CHECK ((a IS 'x') = (b = 0)))";
        let names = parse_columns(sql).unwrap();
        assert_eq!(names, vec!["a", "key", "b"]);
    }

    #[test]
    fn split_top_level_respects_parens_and_strings() {
        let body = "a text, b text CHECK (b IN ('x,y')), c integer";
        let parts = split_top_level(body);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].trim(), "a text");
        assert_eq!(parts[1].trim(), "b text CHECK (b IN ('x,y'))");
        assert_eq!(parts[2].trim(), "c integer");
    }

    #[test]
    fn detects_the_rowid_alias_column() {
        assert_eq!(
            rowid_alias_index("CREATE TABLE artists (id integer PRIMARY KEY, name text)"),
            Some(0)
        );
        assert_eq!(
            rowid_alias_index(
                "CREATE TABLE analyses (audio_path text, date text, id integer PRIMARY KEY, provider text)"
            ),
            Some(2)
        );
        assert_eq!(
            rowid_alias_index("CREATE TABLE tracks (uuid text PRIMARY KEY, title text)"),
            None
        );
        assert_eq!(
            rowid_alias_index(
                "CREATE TABLE beats (analysis_id integer PRIMARY KEY REFERENCES analyses(id), beats_json text)"
            ),
            Some(0)
        );
    }
}
