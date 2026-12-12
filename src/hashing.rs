//! File content fingerprints ("hashes") and direct comparison.

use crate::model::HashType;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Clone, Copy)]
pub struct CancelPause<'a> {
    pub cancel: &'a AtomicBool,
    pub pause: Option<&'a AtomicBool>,
    pub paused_ms: Option<&'a AtomicU64>,
}

impl<'a> CancelPause<'a> {
    pub fn cancel_only(cancel: &'a AtomicBool) -> Self {
        Self { cancel, pause: None, paused_ms: None }
    }

    pub fn should_stop(self) -> bool {
        if let Some(pause) = self.pause {
            if pause.load(Ordering::Relaxed) && !self.cancel.load(Ordering::Relaxed) {
                let t0 = std::time::Instant::now();
                while pause.load(Ordering::Relaxed) && !self.cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                if let Some(acc) = self.paused_ms {
                    acc.fetch_add(t0.elapsed().as_millis() as u64, Ordering::Relaxed);
                }
            }
        }
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Length of the quick hash taken before the full hash (estimated, see MECHANICS.md).
pub const QUICK_HASH_LEN: u64 = 64 * 1024;

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

enum Hasher {
    Md5(md5::Md5),
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
    Sha384(sha2::Sha384),
    Sha512(sha2::Sha512),
    B256(blake2::Blake2b<blake2::digest::consts::U32>),
    B512(blake2::Blake2b512),
    Xx(xxhash_rust::xxh64::Xxh64),
    Crc(crc32fast::Hasher),
}

impl Hasher {
    fn new(t: HashType) -> Hasher {
        use sha2::Digest;
        match t {
            HashType::ByteToByte | HashType::Md5 => Hasher::Md5(md5::Md5::new()),
            HashType::Sha1 => Hasher::Sha1(sha1::Sha1::new()),
            HashType::Sha256 => Hasher::Sha256(sha2::Sha256::new()),
            HashType::Sha384 => Hasher::Sha384(sha2::Sha384::new()),
            HashType::Sha512 => Hasher::Sha512(sha2::Sha512::new()),
            HashType::Blake2b256 => Hasher::B256(blake2::Blake2b::new()),
            HashType::Blake2b512 => Hasher::B512(blake2::Blake2b512::new()),
            HashType::XxHash => Hasher::Xx(xxhash_rust::xxh64::Xxh64::new(0)),
            HashType::Crc32 => Hasher::Crc(crc32fast::Hasher::new()),
        }
    }
    fn update(&mut self, d: &[u8]) {
        use sha2::Digest;
        match self {
            Hasher::Md5(h) => h.update(d),
            Hasher::Sha1(h) => h.update(d),
            Hasher::Sha256(h) => h.update(d),
            Hasher::Sha384(h) => h.update(d),
            Hasher::Sha512(h) => h.update(d),
            Hasher::B256(h) => h.update(d),
            Hasher::B512(h) => h.update(d),
            Hasher::Xx(h) => h.update(d),
            Hasher::Crc(h) => h.update(d),
        }
    }
    fn finish(self) -> String {
        use sha2::Digest;
        match self {
            Hasher::Md5(h) => hex(&h.finalize()),
            Hasher::Sha1(h) => hex(&h.finalize()),
            Hasher::Sha256(h) => hex(&h.finalize()),
            Hasher::Sha384(h) => hex(&h.finalize()),
            Hasher::Sha512(h) => hex(&h.finalize()),
            Hasher::B256(h) => hex(&h.finalize()),
            Hasher::B512(h) => hex(&h.finalize()),
            Hasher::Xx(h) => format!("{:016x}", h.digest()),
            Hasher::Crc(h) => format!("{:08x}", h.finalize()),
        }
    }
}

thread_local! {
    static HASH_BUFFER: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0; 256 * 1024]);
}

/// Hash a file (or its first `limit` bytes). Returns None if the file can't be read or the
/// scan was cancelled.
pub fn hash_file(path: &Path, t: HashType, limit: Option<u64>, cancel: &AtomicBool) -> Option<String> {
    hash_file_ctrl(path, t, limit, CancelPause::cancel_only(cancel))
}

pub fn hash_file_ctrl(path: &Path, t: HashType, limit: Option<u64>, ctrl: CancelPause<'_>) -> Option<String> {
    let mut file = File::open(path).ok()?;
    hash_open_file(&mut file, t, limit, ctrl)
}

pub fn hash_open_file(file: &mut File, t: HashType, limit: Option<u64>, ctrl: CancelPause<'_>) -> Option<String> {
    HASH_BUFFER.with(|buffer| {
        let mut buf = buffer.borrow_mut();
        let mut hasher = Hasher::new(t);
        let mut left = limit.unwrap_or(u64::MAX);
        while left > 0 {
            if ctrl.should_stop() {
                return None;
            }
            let want = left.min(buf.len() as u64) as usize;
            let n = file.read(&mut buf[..want]).ok()?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            left -= n as u64;
        }
        Some(hasher.finish())
    })
}

/// Compare two files byte by byte.
pub fn files_equal(a: &Path, b: &Path, cancel: &AtomicBool) -> bool {
    files_equal_ctrl(a, b, CancelPause::cancel_only(cancel))
}

pub fn files_equal_ctrl(a: &Path, b: &Path, ctrl: CancelPause<'_>) -> bool {
    let (Ok(fa), Ok(fb)) = (File::open(a), File::open(b)) else {
        return false;
    };
    let mut ra = BufReader::with_capacity(1 << 20, fa);
    let mut rb = BufReader::with_capacity(1 << 20, fb);
    let mut ba = vec![0u8; 1 << 16];
    let mut bb = vec![0u8; 1 << 16];
    loop {
        if ctrl.should_stop() {
            return false;
        }
        let na = match read_full(&mut ra, &mut ba) {
            Some(n) => n,
            None => return false,
        };
        let nb = match read_full(&mut rb, &mut bb) {
            Some(n) => n,
            None => return false,
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

fn read_full(r: &mut impl Read, buf: &mut [u8]) -> Option<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return None,
        }
    }
    Some(n)
}

const CDC_MIN_CHUNK: usize = 1024;
const CDC_MAX_CHUNK: usize = 16 * 1024;
const CDC_MASK: u64 = 0x0000_0000_0000_0FFF; // ~4 KiB average chunk size

fn gear_table() -> &'static [u64; 256] {
    static TABLE: std::sync::OnceLock<[u64; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0u64; 256];
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for slot in &mut t {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            *slot = z ^ (z >> 31);
        }
        t
    })
}

/// Content-defined chunking (FastCDC / Gear rolling hash) fingerprints used by "Similar content".
/// Produces a sorted multiset of chunk xxHash64 values so byte insertions/deletions at the start
/// of a file do not shift all subsequent chunks.
pub fn block_signature_ctrl(path: &Path, ctrl: CancelPause<'_>) -> Option<Vec<u64>> {
    let f = File::open(path).ok()?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let gear = gear_table();
    let mut read_buf = vec![0u8; 64 * 1024];
    let mut chunk = Vec::with_capacity(CDC_MAX_CHUNK);
    let mut fp: u64 = 0;
    let mut out = Vec::new();
    const MAX_CHUNKS: usize = 1_000_000;

    'outer: loop {
        if ctrl.should_stop() {
            return None;
        }
        let n = match r.read(&mut read_buf) {
            Ok(0) => break,
            Ok(k) => k,
            Err(_) => return None,
        };
        for &b in &read_buf[..n] {
            chunk.push(b);
            fp = (fp << 1).wrapping_add(gear[b as usize]);
            let len = chunk.len();
            if len >= CDC_MAX_CHUNK || (len >= CDC_MIN_CHUNK && (fp & CDC_MASK) == 0) {
                out.push(xxhash_rust::xxh64::xxh64(&chunk, 0));
                chunk.clear();
                fp = 0;
                if out.len() >= MAX_CHUNKS {
                    break 'outer;
                }
            }
        }
    }
    if !chunk.is_empty() && out.len() < MAX_CHUNKS {
        out.push(xxhash_rust::xxh64::xxh64(&chunk, 0));
    }
    out.sort_unstable();
    Some(out)
}

/// Percentage of content-defined chunks two sorted signatures have in common (multiset overlap).
pub fn block_similarity(a: &[u64], b: &[u64]) -> u32 {
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 100;
    }
    let (mut i, mut j, mut common) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                common += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    ((common * 100) / longest) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fastcdc_tolerates_leading_insertion() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = dir.path().join("a.bin");
        let p2 = dir.path().join("b.bin");
        // Pseudo-random 200 KiB payload so Gear boundaries are natural.
        let mut data = Vec::with_capacity(200_000);
        let mut x: u32 = 0x1234_5678;
        for _ in 0..200_000 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            data.push((x >> 24) as u8);
        }
        let mut shifted = Vec::with_capacity(data.len() + 37);
        shifted.extend_from_slice(&[0xAB; 37]);
        shifted.extend_from_slice(&data);
        std::fs::write(&p1, &data).unwrap();
        std::fs::write(&p2, &shifted).unwrap();

        let cancel = AtomicBool::new(false);
        let ctrl = CancelPause::cancel_only(&cancel);
        let s1 = block_signature_ctrl(&p1, ctrl).unwrap();
        let s2 = block_signature_ctrl(&p2, ctrl).unwrap();
        let sim = block_similarity(&s1, &s2);
        assert!(sim >= 90, "expected >= 90% similarity after 37-byte leading insert, got {}%", sim);
    }
}
