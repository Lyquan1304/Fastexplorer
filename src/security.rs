//! Security properties of a file: the "Mark of the Web" (the `Zone.Identifier`
//! alternate data stream Windows adds to files downloaded from the Internet) and
//! the access-control list (read through the system `icacls.exe`).
//!
//! Nothing here follows symlinks, and the program never writes anything except
//! deleting the `Zone.Identifier` stream when the user asks to unblock a file.

use std::path::{Path, PathBuf};

/// What the Mark of the Web says. All strings are sanitised for display.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Motw {
    pub zone: Option<u32>,
    pub referrer: Option<String>,
    pub host: Option<String>,
}

impl Motw {
    /// Zone name as Windows shows it.
    pub fn zone_name(&self, vi: bool) -> String {
        let n = match self.zone {
            Some(0) => ("Máy tính này", "This computer"),
            Some(1) => ("Mạng nội bộ", "Local intranet"),
            Some(2) => ("Trang web tin cậy", "Trusted sites"),
            Some(3) => ("Internet", "Internet"),
            Some(4) => ("Trang web bị hạn chế", "Restricted sites"),
            Some(z) => return format!("{z}"),
            None => ("không rõ", "unknown"),
        };
        (if vi { n.0 } else { n.1 }).to_string()
    }
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(500).collect::<String>().trim().to_string()
}

/// Parse the text of a `Zone.Identifier` stream (INI-like).
pub fn parse_zone(text: &str) -> Option<Motw> {
    let mut in_sec = false;
    let mut m = Motw::default();
    let mut any = false;
    for line in text.lines() {
        let line = line.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace());
        if line.starts_with('[') {
            in_sec = line.eq_ignore_ascii_case("[ZoneTransfer]");
            continue;
        }
        if !in_sec {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim().to_ascii_lowercase().as_str() {
            "zoneid" => {
                m.zone = v.trim().parse().ok();
                any = true;
            }
            "referrerurl" => {
                m.referrer = Some(clean(v));
                any = true;
            }
            "hosturl" => {
                m.host = Some(clean(v));
                any = true;
            }
            _ => {}
        }
    }
    any.then_some(m)
}

fn stream_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(":Zone.Identifier");
    PathBuf::from(s)
}

fn is_plain_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.is_file()).unwrap_or(false)
}

/// Read the Mark of the Web of a regular file (None: not marked, or not Windows/NTFS).
pub fn read_motw(p: &Path) -> Option<Motw> {
    if !cfg!(windows) || !is_plain_file(p) {
        return None;
    }
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(stream_path(p)).ok()?.take(8192).read_to_end(&mut buf).ok()?;
    parse_zone(&decode(&buf))
}

fn decode(b: &[u8]) -> String {
    if b.starts_with(&[0xff, 0xfe]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(b).into_owned()
    }
}

/// Remove the Mark of the Web ("Unblock"). Returns how many files were unblocked.
pub fn unblock(paths: &[PathBuf]) -> usize {
    if !cfg!(windows) {
        return 0;
    }
    paths.iter().filter(|p| is_plain_file(p) && std::fs::remove_file(stream_path(p)).is_ok()).count()
}

/// Run `icacls <path>` and return its text (capped, control characters removed).
pub fn read_acl(p: &Path) -> Result<String, String> {
    if !cfg!(windows) {
        return Err("Windows only".into());
    }
    let exe = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("icacls.exe")).filter(|x| x.is_file()).ok_or("icacls.exe not found")?;
    let mut c = std::process::Command::new(exe);
    c.arg(p).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let t0 = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if t0.elapsed().as_secs() >= 8 => {
                let _ = child.kill();
                return Err("timeout".into());
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(30)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.truncate(text.char_indices().nth(60_000).map(|x| x.0).unwrap_or(text.len()));
    let text: String = text.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
    if text.trim().is_empty() {
        Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(300).collect())
    } else {
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_zone_identifier() {
        let m = parse_zone("[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://a.example/x\r\nHostUrl=https://b.example/f.zip\r\n").unwrap();
        assert_eq!(m.zone, Some(3));
        assert_eq!(m.referrer.as_deref(), Some("https://a.example/x"));
        assert_eq!(m.host.as_deref(), Some("https://b.example/f.zip"));
        assert_eq!(m.zone_name(true), "Internet");
    }

    #[test]
    fn ignores_other_sections_and_garbage() {
        assert!(parse_zone("[Other]\nZoneId=3\n").is_none());
        assert!(parse_zone("").is_none());
        let m = parse_zone("\u{feff}[ZoneTransfer]\nZoneId=abc\nHostUrl=a\u{7}b\n").unwrap();
        assert_eq!(m.zone, None);
        assert_eq!(m.host.as_deref(), Some("ab"));
    }

    #[test]
    fn decodes_utf16() {
        let s = "[ZoneTransfer]\r\nZoneId=3\r\n";
        let mut b = vec![0xff, 0xfe];
        for u in s.encode_utf16() {
            b.extend(u.to_le_bytes());
        }
        assert_eq!(parse_zone(&decode(&b)).unwrap().zone, Some(3));
    }

    #[test]
    fn stream_name_is_appended() {
        assert!(stream_path(Path::new("C:\\a\\b.zip")).to_string_lossy().ends_with("b.zip:Zone.Identifier"));
    }
}
