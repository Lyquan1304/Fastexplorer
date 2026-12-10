//! File checksums and duplicate-file detection (pure Rust, streaming, cancellable).
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hashes {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One pass over the file computing MD5, SHA-1 and SHA-256. `done` counts bytes read.
pub fn hash_file(path: &Path, cancel: &AtomicBool, done: &AtomicU64) -> Result<Hashes, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let (mut m, mut s1, mut s2) = (Md5::new(), Sha1::new(), Sha256::new());
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        m.update(&buf[..n]);
        s1.update(&buf[..n]);
        s2.update(&buf[..n]);
        done.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(Hashes { md5: hex(&m.finalize()), sha1: hex(&s1.finalize()), sha256: hex(&s2.finalize()) })
}

/// Which algorithm a pasted checksum matches (by length and value), ignoring case and spaces.
pub fn check(pasted: &str, h: &Hashes) -> Option<&'static str> {
    // accept "hash  filename" lines from sha256sum / md5sum
    let first = pasted.split_whitespace().next().unwrap_or("").to_lowercase();
    match first.len() {
        32 if first == h.md5 => Some("MD5"),
        40 if first == h.sha1 => Some("SHA-1"),
        64 if first == h.sha256 => Some("SHA-256"),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct DupGroup {
    pub size: u64,
    pub files: Vec<PathBuf>,
}

impl DupGroup {
    pub fn wasted(&self) -> u64 {
        self.size * (self.files.len() as u64 - 1)
    }
}

/// Phase numbers for the progress display.
pub const PHASE_WALK: u8 = 0;
pub const PHASE_PARTIAL: u8 = 1;
pub const PHASE_FULL: u8 = 2;

fn sha256_prefix(path: &Path, limit: usize) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let mut buf = vec![0u8; limit];
    let mut got = 0;
    while got < limit {
        let n = f.read(&mut buf[got..]).ok()?;
        if n == 0 {
            break;
        }
        got += n;
    }
    Some(Sha256::digest(&buf[..got]).into())
}

pub fn sha256_file(path: &Path, cancel: &AtomicBool) -> Option<[u8; 32]> {
    sha256_full(path, cancel)
}

fn sha256_full(path: &Path, cancel: &AtomicBool) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().into())
}

/// Find files with identical content below `root`: group by size, then by a hash of the first
/// 64 KiB, then by the full SHA-256. Symlinks, empty files and OneDrive placeholders are skipped
/// (reading a placeholder would download it). Result is sorted by wasted space, largest first.
pub fn find_duplicates(root: &Path, include_hidden: bool, cancel: &AtomicBool, seen: &AtomicU64, phase: &AtomicU8) -> Vec<DupGroup> {
    phase.store(PHASE_WALK, Ordering::Relaxed);
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for de in rd.flatten() {
            let Ok(ft) = de.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let Ok(md) = de.metadata() else { continue };
            let name = de.file_name().to_string_lossy().into_owned();
            if !include_hidden && crate::fsx::entry_hidden(&md, &name) {
                continue;
            }
            if ft.is_dir() {
                stack.push(de.path());
            } else if ft.is_file() && md.len() > 0 && !crate::fsx::is_cloud(&md) {
                by_size.entry(md.len()).or_default().push(de.path());
                seen.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    by_size.retain(|_, v| v.len() > 1);

    phase.store(PHASE_PARTIAL, Ordering::Relaxed);
    let mut by_partial: HashMap<(u64, [u8; 32]), Vec<PathBuf>> = HashMap::new();
    for (size, files) in by_size {
        for p in files {
            if cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            if let Some(h) = sha256_prefix(&p, 64 * 1024) {
                by_partial.entry((size, h)).or_default().push(p);
            }
        }
    }
    by_partial.retain(|_, v| v.len() > 1);

    phase.store(PHASE_FULL, Ordering::Relaxed);
    let mut groups = Vec::new();
    for ((size, _), files) in by_partial {
        let mut by_full: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
        for p in files {
            if cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            if let Some(h) = sha256_full(&p, cancel) {
                by_full.entry(h).or_default().push(p);
            }
        }
        for (_, mut v) in by_full {
            if v.len() > 1 {
                v.sort();
                groups.push(DupGroup { size, files: v });
            }
        }
    }
    groups.sort_by(|a, b| b.wasted().cmp(&a.wasted()).then_with(|| a.files[0].cmp(&b.files[0])));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        let dir = std::env::temp_dir().join(format!("fe_hash_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("abc.txt");
        std::fs::write(&p, "abc").unwrap();
        let h = hash_file(&p, &AtomicBool::new(false), &AtomicU64::new(0)).unwrap();
        assert_eq!(h.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(h.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(h.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(check(" BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD  abc.txt", &h), Some("SHA-256"));
        assert_eq!(check("900150983cd24fb0d6963f7d28e17f72", &h), Some("MD5"));
        assert_eq!(check("deadbeef", &h), None);
        assert!(hash_file(&p, &AtomicBool::new(true), &AtomicU64::new(0)).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finds_real_duplicates_only() {
        let base = std::env::temp_dir().join(format!("fe_dup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sub")).unwrap();
        let big_a: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut big_b = big_a.clone();
        *big_b.last_mut().unwrap() ^= 1; // same size and same first 64 KiB, different tail
        std::fs::write(base.join("a.bin"), &big_a).unwrap();
        std::fs::write(base.join("sub/a_copy.bin"), &big_a).unwrap();
        std::fs::write(base.join("b.bin"), &big_b).unwrap();
        std::fs::write(base.join("one.txt"), "hello").unwrap();
        std::fs::write(base.join("two.txt"), "hello").unwrap();
        std::fs::write(base.join("empty1"), "").unwrap();
        std::fs::write(base.join("empty2"), "").unwrap();
        let g = find_duplicates(&base, false, &AtomicBool::new(false), &AtomicU64::new(0), &AtomicU8::new(0));
        assert_eq!(g.len(), 2, "{g:?}");
        assert_eq!(g[0].size, 200_000);
        assert_eq!(g[0].files.len(), 2);
        assert!(g[0].files.iter().all(|f| !f.ends_with("b.bin")));
        assert_eq!(g[1].size, 5);
        assert_eq!(g[0].wasted(), 200_000);
        // cancel returns nothing
        assert!(find_duplicates(&base, false, &AtomicBool::new(true), &AtomicU64::new(0), &AtomicU8::new(0)).is_empty());
        std::fs::remove_dir_all(&base).ok();
    }
}
