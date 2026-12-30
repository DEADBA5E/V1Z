//! A minimal XML reader for `rekordbox.xml`: enough for the export format's
//! elements and attributes, and nothing more. No namespaces, no DTD, no
//! entity expansion beyond the five named ones XML always defines.

use std::io;

/// One XML element: its name, attributes in order, and whether it closed
/// itself (`<TRACK …/>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub self_closing: bool,
}

impl Element {
    /// The value of the named attribute, if the element has it.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Every element in the document, in order.
pub fn elements(xml: &str) -> io::Result<Vec<Element>> {
    let b = xml.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let Some(off) = b[i..].iter().position(|&c| c == b'<') else {
            break;
        };
        i += off;
        if i + 1 >= b.len() {
            break;
        }
        match b[i + 1] {
            b'?' => i = skip_until(b, i + 2, b"?>")?,
            b'!' => {
                if b[i..].starts_with(b"<!--") {
                    i = skip_until(b, i + 4, b"-->")?;
                } else if b[i..].starts_with(b"<![CDATA[") {
                    i = skip_until(b, i + 9, b"]]>")?;
                } else {
                    i = skip_until(b, i + 2, b">")?;
                }
            }
            b'/' => i = skip_until(b, i + 2, b">")?,
            _ => {
                let (elem, next) = parse_open(b, i)?;
                i = next;
                out.push(elem);
            }
        }
    }
    Ok(out)
}

/// The index just past `needle`, or an error when the document ends first.
fn skip_until(b: &[u8], from: usize, needle: &[u8]) -> io::Result<usize> {
    let Some(at) = find(b, from, needle) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the XML document ends inside a tag",
        ));
    };
    Ok(at + needle.len())
}

fn find(b: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || from > b.len() {
        return None;
    }
    b[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| from + p)
}

fn parse_open(b: &[u8], i: usize) -> io::Result<(Element, usize)> {
    let mut j = i + 1;
    let name_start = j;
    while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'/' && b[j] != b'>' {
        j += 1;
    }
    let name = std::str::from_utf8(&b[name_start..j])
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "an XML tag name is not UTF-8"))?
        .to_string();

    let mut attributes = Vec::new();
    let mut self_closing = false;
    let mut closed = false;
    loop {
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= b.len() {
            break;
        }
        match b[j] {
            b'>' => {
                j += 1;
                closed = true;
                break;
            }
            b'/' => {
                if b.get(j + 1) == Some(&b'>') {
                    self_closing = true;
                    j += 2;
                    closed = true;
                    break;
                }
                j += 1;
            }
            _ => {
                let attr_start = j;
                while j < b.len()
                    && !b[j].is_ascii_whitespace()
                    && b[j] != b'='
                    && b[j] != b'>'
                    && b[j] != b'/'
                {
                    j += 1;
                }
                let attr_name = std::str::from_utf8(&b[attr_start..j])
                    .map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "an XML attribute name is not UTF-8",
                        )
                    })?
                    .to_string();
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                let mut value = String::new();
                if b.get(j) == Some(&b'=') {
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if matches!(b.get(j), Some(b'"') | Some(b'\'')) {
                        let quote = b[j];
                        j += 1;
                        let value_start = j;
                        while j < b.len() && b[j] != quote {
                            j += 1;
                        }
                        value =
                            decode_entities(std::str::from_utf8(&b[value_start..j]).unwrap_or(""));
                        if j < b.len() {
                            j += 1;
                        }
                    }
                }
                attributes.push((attr_name, value));
            }
        }
    }
    if !closed {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the XML document ends inside a tag",
        ));
    }
    Ok((
        Element {
            name,
            attributes,
            self_closing,
        },
        j,
    ))
}

/// Decode the five named character entities XML always defines.
fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_elements_and_attributes() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- a comment -->
<ROOT Entries="2">
  <TRACK Name="A &amp; B" Location="file://localhost/x.mp3" />
  <TRACK Name='single' TotalTime="315"> <TEMPO Bpm="125.00"/> </TRACK>
</ROOT>"#;
        let elems = elements(xml).unwrap();
        let names: Vec<&str> = elems.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["ROOT", "TRACK", "TRACK", "TEMPO"]);
        assert_eq!(elems[0].attr("Entries"), Some("2"));
        assert_eq!(elems[1].attr("Name"), Some("A & B"));
        assert!(elems[1].self_closing);
        assert_eq!(elems[2].attr("Name"), Some("single"));
        assert_eq!(elems[2].attr("TotalTime"), Some("315"));
        assert!(!elems[2].self_closing);
        assert_eq!(elems[3].attr("Bpm"), Some("125.00"));
    }

    #[test]
    fn a_truncated_tag_is_refused() {
        assert!(elements("<TRACK Name=\"x\"").is_err());
    }
}
