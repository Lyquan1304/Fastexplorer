//! Split a big file into numbered parts (`name.001`, `name.002`...) and join them back.
//! Never overwrites; a failed or cancelled run removes the files it created.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const MAX_PARTS: u64 = 9999;

pub fn part_path(base: &Path, n: u64) -> PathBuf {
    let mut s = base.as_os_str().to_os_string();
    s.push(format!(".{n:03}"));
    PathBuf::from(s)
}

/// `name.001` -> Some("name"); anything else -> None.
pub fn base_of_first_part(first: &Path) -> Option<PathBuf> {
    let name = first.file_name()?.to_string_lossy().into_owned();
    let stem = name.strip_suffix(".001")?;
    (!stem.is_empty()).then(|| first.with_file_name(stem))
}

fn copy_n(src: &mut impl Read, dst: &mut impl Write, mut n: u64, cancel: &AtomicBool, done: &AtomicU64, buf: &mut [u8]) -> Result<u64, String> {
    let mut total = 0;
    while n > 0 {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let want = (buf.len() as u64).min(n) as usize;
        let got = src.read(&mut buf[..want]).map_err(|e| e.to_string())?;
        if got == 0 {
            break;
        }
        dst.write_all(&buf[..got]).map_err(|e| e.to_string())?;
        n -= got as u64;
        total += got as u64;
        done.fetch_add(got as u64, Ordering::Relaxed);
    }
    Ok(total)
}

fn create_new(p: &Path) -> Result<File, String> {
    OpenOptions::new().write(true).create_new(true).open(p).map_err(|e| format!("{}: {e}", p.display()))
}

/// Split `src` into parts of `part_size` bytes next to it. Returns the created paths.
pub fn split(src: &Path, part_size: u64, free: Option<u64>, cancel: &AtomicBool, done: &AtomicU64) -> Result<Vec<PathBuf>, String> {
    let md = fs::metadata(src).map_err(|e| e.to_string())?;
    if !md.is_file() {
        return Err("not a file".into());
    }
    if crate::fsx::is_cloud(&md) {
        return Err("OneDrive placeholder: not read, to avoid downloading it".into());
    }
    let size = md.len();
    if part_size == 0 || size <= part_size {
        return Err("part size must be smaller than the file".into());
    }
    let parts = size.div_ceil(part_size);
    if parts > MAX_PARTS {
        return Err(format!("would create {parts} parts (max {MAX_PARTS}) - use a bigger part size"));
    }
    if free.is_some_and(|f| f < size + (16 << 20)) {
        return Err("not enough free space".into());
    }
    for n in 1..=parts {
        if part_path(src, n).exists() {
            return Err(format!("{} already exists", part_path(src, n).display()));
        }
    }
    let mut input = File::open(src).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 20];
    let mut made: Vec<PathBuf> = Vec::new();
    let result = (|| {
        for n in 1..=parts {
            let p = part_path(src, n);
            let mut out = create_new(&p)?;
            made.push(p);
            copy_n(&mut input, &mut out, part_size, cancel, done, &mut buf)?;
            out.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(made),
        Err(e) => {
            for p in &made {
                let _ = fs::remove_file(p);
            }
            Err(e)
        }
    }
}

/// All consecutive parts starting at `.001`.
pub fn find_parts(base: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for n in 1..=MAX_PARTS {
        let p = part_path(base, n);
        // real files only: a link named like a part could pull an unrelated file into the result
        let real = fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_file() && !crate::fsx::is_cloud(&m));
        if real {
            v.push(p);
        } else {
            break;
        }
    }
    v
}

/// Join parts into `base` (which must not exist). Returns the output path and total size.
pub fn join(base: &Path, free: Option<u64>, cancel: &AtomicBool, done: &AtomicU64) -> Result<(PathBuf, u64), String> {
    let parts = find_parts(base);
    if parts.len() < 2 {
        return Err("need at least two parts (.001, .002 ...)".into());
    }
    let total: u64 = parts.iter().map(|p| fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
    if free.is_some_and(|f| f < total + (16 << 20)) {
        return Err("not enough free space".into());
    }
    let mut out = create_new(base)?;
    let mut buf = vec![0u8; 1 << 20];
    let result = (|| {
        for p in &parts {
            let mut f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
            copy_n(&mut f, &mut out, u64::MAX, cancel, done, &mut buf)?;
        }
        out.flush().map_err(|e| e.to_string())
    })();
    match result {
        Ok(()) => Ok((base.to_path_buf(), total)),
        Err(e) => {
            drop(out);
            let _ = fs::remove_file(base);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_split_{n}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip() {
        let d = dir("rt");
        let src = d.join("big.bin");
        let data: Vec<u8> = (0..1_000_003u32).map(|i| (i.wrapping_mul(31) % 253) as u8).collect();
        fs::write(&src, &data).unwrap();
        let (c, p) = (AtomicBool::new(false), AtomicU64::new(0));
        let parts = split(&src, 300_000, None, &c, &p).unwrap();
        assert_eq!(parts.len(), 4);
        assert_eq!(fs::metadata(&parts[3]).unwrap().len(), 100_003);
        assert_eq!(p.load(Ordering::Relaxed), 1_000_003);
        assert_eq!(base_of_first_part(&parts[0]).unwrap(), src);
        let joined = d.join("joined.bin");
        // join needs the parts under the new base name
        for (i, part) in parts.iter().enumerate() {
            fs::rename(part, part_path(&joined, i as u64 + 1)).unwrap();
        }
        let (out, total) = join(&joined, None, &c, &AtomicU64::new(0)).unwrap();
        assert_eq!((out, total), (joined.clone(), 1_000_003));
        assert_eq!(fs::read(&joined).unwrap(), data);
        // never overwrites
        assert!(join(&joined, None, &c, &AtomicU64::new(0)).is_err());
        fs::remove_dir_all(&d).ok();
    }

    #[cfg(unix)]
    #[test]
    fn linked_parts_are_not_followed() {
        let d = dir("lnk");
        fs::write(d.join("secret.txt"), "TOP SECRET").unwrap();
        fs::write(part_path(&d.join("out"), 1), "a").unwrap();
        std::os::unix::fs::symlink(d.join("secret.txt"), part_path(&d.join("out"), 2)).unwrap();
        assert_eq!(find_parts(&d.join("out")).len(), 1);
        let c = AtomicBool::new(false);
        assert!(join(&d.join("out"), None, &c, &AtomicU64::new(0)).is_err());
        assert!(!d.join("out").exists());
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn refusals_and_cleanup() {
        let d = dir("ref");
        let src = d.join("f.bin");
        fs::write(&src, vec![7u8; 20_000]).unwrap();
        let (c, p) = (AtomicBool::new(false), AtomicU64::new(0));
        assert!(split(&src, 0, None, &c, &p).is_err());
        assert!(split(&src, 20_000, None, &c, &p).is_err());
        assert!(split(&src, 1, None, &c, &p).unwrap_err().contains("parts"));
        assert!(split(&src, 1000, Some(10), &c, &p).unwrap_err().contains("free space"));
        // an existing part blocks the run before anything is written
        fs::write(part_path(&src, 2), "x").unwrap();
        assert!(split(&src, 1000, None, &c, &p).unwrap_err().contains("already exists"));
        assert!(!part_path(&src, 1).exists());
        fs::remove_file(part_path(&src, 2)).unwrap();
        // cancel removes what was created
        assert_eq!(split(&src, 1000, None, &AtomicBool::new(true), &p).unwrap_err(), "cancelled");
        assert!(!part_path(&src, 1).exists());
        // join with a single part is refused, and base_of_first_part is strict
        fs::write(part_path(&d.join("solo"), 1), "x").unwrap();
        assert!(join(&d.join("solo"), None, &c, &p).is_err());
        assert!(base_of_first_part(Path::new("a.002")).is_none());
        assert!(base_of_first_part(Path::new(".001")).is_none());
        fs::remove_dir_all(&d).ok();
    }
}
