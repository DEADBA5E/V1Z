//! SQLCipher 4 decryption of a rekordbox `master.db`: every page is
//! AES-256-CBC under a key derived with PBKDF2-HMAC-SHA-512 and sealed with
//! HMAC-SHA-512. A port of L1NK's `masterdb/cipher.go`.

use crate::{aes, sha512};
use std::collections::BTreeMap;
use std::io;

/// The passphrase every rekordbox 6/7 installation shares for `master.db`.
pub const KEY: &str = "402fd482c38817c35ffa8ffb8c7d93143b749e7d315df7a81732a1ff43608497";

const PAGE_SIZE: usize = 4096;
const RESERVE: usize = 80;
const SALT_SIZE: usize = 16;

/// A database's key material: the AES key and the HMAC key.
struct Codec {
    key: [u8; 32],
    hmac_key: [u8; 32],
}

fn bad(text: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text.into())
}

fn new_codec(passphrase: &[u8], salt: &[u8], rounds: u32) -> io::Result<Codec> {
    let mut key = [0u8; 32];
    sha512::pbkdf2_sha512(passphrase, salt, rounds, &mut key);
    let hsalt: Vec<u8> = salt.iter().map(|b| b ^ 0x3a).collect();
    let mut hmac_key = [0u8; 32];
    sha512::pbkdf2_sha512(&key, &hsalt, 2, &mut hmac_key);
    Ok(Codec { key, hmac_key })
}

impl Codec {
    /// Decrypt one whole page; `pgno` is 1-based.
    fn decrypt(&self, page: &[u8], pgno: u32) -> io::Result<Vec<u8>> {
        if page.len() != PAGE_SIZE {
            return Err(bad(format!(
                "masterdb: page {pgno} has {} bytes",
                page.len()
            )));
        }
        let off = if pgno == 1 { SALT_SIZE } else { 0 };
        let end = PAGE_SIZE - RESERVE;
        let iv: [u8; 16] = page[end..end + 16].try_into().unwrap();
        let tag = &page[end + 16..];
        // The seal: HMAC over the plaintext-to-be and the page number.
        let mut sealed = page[off..end + 16].to_vec();
        sealed.extend_from_slice(&pgno.to_le_bytes());
        let mac = sha512::hmac_sha512(&self.hmac_key, &sealed);
        if mac[..] != tag[..] {
            return Err(bad(format!(
                "masterdb: wrong key or not SQLCipher (page {pgno})"
            )));
        }
        let mut block = page[off..end].to_vec();
        aes::cbc_decrypt(&self.key, &iv, &mut block);
        let mut out = vec![0u8; PAGE_SIZE];
        out[off..end].copy_from_slice(&block);
        if pgno == 1 {
            out[..16].copy_from_slice(b"SQLite format 3\x00");
        }
        Ok(out)
    }
}

/// Apply committed WAL frames (also encrypted) over the main pages: each
/// page's last frame up to the last commit frame whose salt matches the WAL
/// header. Returns the database size in pages.
fn apply_wal(pages: &mut BTreeMap<u32, Vec<u8>>, n: u32, wal: &[u8]) -> u32 {
    const HDR: usize = 32;
    const FHDR: usize = 24;
    if wal.len() < HDR || be32(wal, 8) != PAGE_SIZE as u32 {
        return n;
    }
    let salt = &wal[16..24];
    let mut pending: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    let mut n = n;
    let mut off = HDR;
    while off + FHDR + PAGE_SIZE <= wal.len() {
        let frame = &wal[off..off + FHDR];
        if &frame[8..16] != salt {
            break;
        }
        pending.insert(
            be32(frame, 0),
            wal[off + FHDR..off + FHDR + PAGE_SIZE].to_vec(),
        );
        let size = be32(frame, 4);
        if size != 0 {
            pages.extend(std::mem::take(&mut pending));
            n = size;
        }
        off += FHDR + PAGE_SIZE;
    }
    n
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Decrypt a whole database: the main file plus its `-wal`, if any. The
/// result is a plaintext SQLite file with its journal mode marked legacy, so
/// it reads without `-wal` and `-shm` files.
pub fn decrypt_file(db: &[u8], wal: &[u8], passphrase: &str, rounds: u32) -> io::Result<Vec<u8>> {
    if db.len() < PAGE_SIZE || !db.len().is_multiple_of(PAGE_SIZE) {
        return Err(bad(format!(
            "masterdb: {} bytes is not whole pages",
            db.len()
        )));
    }
    let salt = &db[..SALT_SIZE];
    let codec = new_codec(passphrase.as_bytes(), salt, rounds)?;
    let mut pages: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    let mut n = (db.len() / PAGE_SIZE) as u32;
    for (i, page) in db.chunks(PAGE_SIZE).enumerate() {
        pages.insert(i as u32 + 1, page.to_vec());
    }
    n = apply_wal(&mut pages, n, wal);
    let mut out = Vec::with_capacity(n as usize * PAGE_SIZE);
    for pgno in 1..=n {
        let page = pages
            .get(&pgno)
            .ok_or_else(|| bad(format!("masterdb: page {pgno} missing")))?;
        out.extend_from_slice(&codec.decrypt(page, pgno)?);
    }
    // Mark the copy as a rollback-journal database.
    out[18] = 1;
    out[19] = 1;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_matches_sqlcipher() {
        let salt: Vec<u8> = (0..16).collect();
        let codec = new_codec(KEY.as_bytes(), &salt, 256000).unwrap();
        let mut key = [0u8; 32];
        sha512::pbkdf2_sha512(KEY.as_bytes(), &salt, 256000, &mut key);
        assert_eq!(codec.key, key);
        let hsalt: Vec<u8> = salt.iter().map(|b| b ^ 0x3a).collect();
        let mut hk = [0u8; 32];
        sha512::pbkdf2_sha512(&key, &hsalt, 2, &mut hk);
        assert_eq!(codec.hmac_key, hk);
        // The derived key, held to Python's hashlib.pbkdf2_hmac('sha512', …).
        assert_eq!(
            hex(&key),
            "b9c3d2ebbbc52c2ad5482b3a46c0cdcb353d5f5d752a0dffc1eb5b0650e4b672"
        );
        assert_eq!(
            hex(&hk),
            "fd6fd0a44b87f1c15aa4ee835f7cab5149081a4fa73b5eed3e107ae69c0b3975"
        );
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Seal a page the way SQLCipher does, to prove decrypt undoes it.
    fn seal(page: &mut [u8], codec: &Codec, pgno: u32) {
        let off = if pgno == 1 { SALT_SIZE } else { 0 };
        let end = PAGE_SIZE - RESERVE;
        let iv: [u8; 16] = page[end..end + 16].try_into().unwrap();
        aes::cbc_encrypt(&codec.key, &iv, &mut page[off..end]); // seal
        let mut sealed = page[off..end + 16].to_vec();
        sealed.extend_from_slice(&pgno.to_le_bytes());
        let mac = sha512::hmac_sha512(&codec.hmac_key, &sealed);
        page[end + 16..].copy_from_slice(&mac);
    }

    #[test]
    fn a_page_round_trips_and_tampering_is_caught() {
        let salt: Vec<u8> = (0..16).collect();
        let codec = new_codec(b"pass", &salt, 2).unwrap();
        let mut page = vec![0u8; PAGE_SIZE];
        page[..16].copy_from_slice(&salt);
        page[100..110].copy_from_slice(b"payload!!!");
        seal(&mut page, &codec, 1);
        // Page 1 decrypts to the SQLite magic, then the payload.
        let mut expect = vec![0u8; PAGE_SIZE];
        expect[..16].copy_from_slice(b"SQLite format 3\x00");
        expect[100..110].copy_from_slice(b"payload!!!");
        assert_ne!(page, expect);
        assert_eq!(codec.decrypt(&page, 1).unwrap(), expect);
        // Flip a byte inside the sealed region: the HMAC refuses it.
        let mut bad_page = page.clone();
        bad_page[200] ^= 1;
        assert!(codec.decrypt(&bad_page, 1).is_err());
    }

    #[test]
    fn a_non_first_page_has_no_salt_offset() {
        let codec = new_codec(b"pass", &[0u8; 16], 2).unwrap();
        let mut page = vec![0u8; PAGE_SIZE];
        page[8..12].copy_from_slice(&5u32.to_be_bytes());
        let expect = page.clone();
        seal(&mut page, &codec, 7);
        assert_eq!(codec.decrypt(&page, 7).unwrap(), expect);
    }

    #[test]
    fn wal_frames_override_pages_up_to_the_last_commit() {
        let mut pages = BTreeMap::new();
        pages.insert(1, vec![0u8; PAGE_SIZE]);
        pages.insert(2, vec![0u8; PAGE_SIZE]);
        let mut wal = vec![0u8; 32];
        wal[8..12].copy_from_slice(&(PAGE_SIZE as u32).to_be_bytes());
        wal[16..24].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        let frame = |pgno: u32, size: u32| {
            let mut f = vec![0u8; 24];
            f[0..4].copy_from_slice(&pgno.to_be_bytes());
            f[4..8].copy_from_slice(&size.to_be_bytes());
            f[8..16].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
            let mut page = vec![0u8; PAGE_SIZE];
            page[0] = pgno as u8;
            f.extend(page);
            f
        };
        wal.extend(frame(1, 0)); // not a commit
        wal.extend(frame(2, 3)); // commit: db is 3 pages
        assert_eq!(apply_wal(&mut pages, 2, &wal), 3);
        assert_eq!(pages.get(&1).unwrap()[0], 1);
        assert_eq!(pages.get(&2).unwrap()[0], 2);
        // A frame from an older WAL generation is ignored.
        let mut stale = wal.clone();
        stale[32 + 8] ^= 0xff; // break the first frame's salt
        let mut pages = BTreeMap::new();
        pages.insert(1, vec![0u8; PAGE_SIZE]);
        assert_eq!(apply_wal(&mut pages, 2, &stale), 2);
        assert_eq!(pages.get(&1).unwrap()[0], 0);
    }

    #[test]
    fn a_short_or_misaligned_file_is_refused() {
        assert!(decrypt_file(&[0u8; 100], &[], KEY, 1).is_err());
        assert!(decrypt_file(&[0u8; 4096 + 3], &[], KEY, 1).is_err());
    }
}
