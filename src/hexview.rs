//! Read-only hex viewer helpers: one small window of a file at a time (never loads the whole file).
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const ROW: usize = 16;
pub const ROWS: usize = 24;
pub const PAGE: u64 = (ROW * ROWS) as u64;

/// Up to `PAGE` bytes at `offset` plus the file size. Regular, non-cloud-only files only.
pub fn read_page(path: &Path, offset: u64) -> Result<(Vec<u8>, u64), String> {
    let md = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !md.is_file() {
        return Err("not a regular file".into());
    }
    if crate::fsx::is_cloud(&md) {
        return Err("OneDrive placeholder (not downloaded)".into());
    }
    let total = md.len();
    let offset = offset.min(total);
    let mut f = File::open(crate::util::long(path)).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    f.take(PAGE).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok((buf, total))
}

/// "00000010  48 65 6C 6C ...  |Hello...|" rows for a page starting at `base`.
pub fn format_rows(bytes: &[u8], base: u64) -> Vec<String> {
    bytes
        .chunks(ROW)
        .enumerate()
        .map(|(i, c)| {
            let mut hex = String::new();
            for j in 0..ROW {
                match c.get(j) {
                    Some(b) => hex.push_str(&format!("{b:02X} ")),
                    None => hex.push_str("   "),
                }
                if j == 7 {
                    hex.push(' ');
                }
            }
            let ascii: String = c.iter().map(|&b| if (0x20..0x7F).contains(&b) { b as char } else { '.' }).collect();
            format!("{:08X}  {hex} |{ascii}|", base + (i * ROW) as u64)
        })
        .collect()
}

/// "0x1F0" / "1F0h" = hex, plain digits = decimal.
pub fn parse_offset(s: &str) -> Option<u64> {
    let t = s.trim().to_lowercase();
    if let Some(h) = t.strip_prefix("0x") {
        return u64::from_str_radix(h, 16).ok();
    }
    if let Some(h) = t.strip_suffix('h') {
        return u64::from_str_radix(h, 16).ok();
    }
    t.parse().ok()
}

/// Offset of the page that follows / precedes `off`, clamped to the file.
pub fn step(off: u64, total: u64, forward: bool) -> u64 {
    if forward {
        let n = off.saturating_add(PAGE);
        if n >= total {
            off
        } else {
            n
        }
    } else {
        off.saturating_sub(PAGE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_look_right() {
        let r = format_rows(b"Hello, world!\x00\x01\xFF", 0x10);
        assert_eq!(r.len(), 1);
        assert!(r[0].starts_with("00000010  48 65 6C 6C 6F 2C 20 77  6F 72 6C 64 21 00 01 FF  |Hello, world!...|"), "{}", r[0]);
        let short = format_rows(b"AB", 0);
        assert!(short[0].ends_with("|AB|"));
        assert!(format_rows(&[], 0).is_empty());
    }

    #[test]
    fn offsets_and_paging() {
        assert_eq!(parse_offset("0x1F0"), Some(0x1F0));
        assert_eq!(parse_offset("1f0h"), Some(0x1F0));
        assert_eq!(parse_offset(" 512 "), Some(512));
        assert_eq!(parse_offset("zz"), None);
        assert_eq!(step(0, 1000, true), PAGE);
        assert_eq!(step(PAGE, 1000, true), PAGE * 2.min(1000 / PAGE));
        assert_eq!(step(700, 1000, true), 700); // last page stays
        assert_eq!(step(100, 1000, false), 0);
    }

    #[test]
    fn reads_window_only() {
        let p = std::env::temp_dir().join(format!("fe_hex_{}", std::process::id()));
        let data: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&p, &data).unwrap();
        let (b, total) = read_page(&p, 100).unwrap();
        assert_eq!(total, 2000);
        assert_eq!(b.len() as u64, PAGE);
        assert_eq!(b[0], 100);
        let (tail, _) = read_page(&p, 1990).unwrap();
        assert_eq!(tail.len(), 10);
        let (past, _) = read_page(&p, 99999).unwrap();
        assert!(past.is_empty());
        assert!(read_page(p.parent().unwrap(), 0).is_err());
        std::fs::remove_file(&p).unwrap();
    }
}
