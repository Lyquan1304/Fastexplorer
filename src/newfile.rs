//! "New file" templates: a few built-in types plus the files in the Windows Templates folder.
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Tpl {
    Builtin(usize),
    File(PathBuf),
}

/// (label vi, label en, base name vi, base name en, extension, content)
pub const BUILTIN: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("Tệp văn bản (.txt)", "Text document (.txt)", "Tệp văn bản mới", "New Text Document", ".txt", ""),
    ("Markdown (.md)", "Markdown (.md)", "Ghi chú mới", "New note", ".md", "# \n"),
    ("Trang HTML (.html)", "HTML page (.html)", "trang-moi", "new-page", ".html", "<!DOCTYPE html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n<title></title>\n</head>\n<body>\n\n</body>\n</html>\n"),
    ("JSON (.json)", "JSON (.json)", "du-lieu-moi", "new-data", ".json", "{}\n"),
    ("Bảng CSV (.csv)", "CSV table (.csv)", "bang-moi", "new-table", ".csv", ""),
    ("Tập lệnh Batch (.bat)", "Batch script (.bat)", "tap-lenh-moi", "new-script", ".bat", "@echo off\r\n"),
    ("PowerShell (.ps1)", "PowerShell (.ps1)", "tap-lenh-moi", "new-script", ".ps1", ""),
];

pub fn templates_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Microsoft").join("Windows").join("Templates"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Regular files of a templates folder (hidden / desktop.ini skipped, symlinks ignored), max 40.
pub fn list_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n != "desktop.ini" && !n.starts_with('.') && e.metadata().is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
        })
        .map(|e| e.path())
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v.truncate(40);
    v
}

/// Cached for a few seconds so the context menu does not hit the disk every frame.
pub fn user_files() -> Vec<PathBuf> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, Vec<PathBuf>)>> = Mutex::new(None);
    let mut g = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((t, v)) = g.as_ref() {
        if t.elapsed() < Duration::from_secs(5) {
            return v.clone();
        }
    }
    let v = templates_dir().map(|d| list_files(&d)).unwrap_or_default();
    *g = Some((Instant::now(), v.clone()));
    v
}

fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") };
        let p = dir.join(name);
        if fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

/// Create the new file in `dir` (never overwrites). Returns its path.
pub fn create(dir: &Path, tpl: &Tpl, vi: bool) -> Result<PathBuf, String> {
    let (stem, ext, content): (String, String, Vec<u8>) = match tpl {
        Tpl::Builtin(i) => {
            let b = BUILTIN.get(*i).ok_or("unknown template")?;
            (if vi { b.2 } else { b.3 }.to_string(), b.4.to_string(), b.5.as_bytes().to_vec())
        }
        Tpl::File(p) => {
            let md = fs::symlink_metadata(p).map_err(|e| e.to_string())?;
            if !md.is_file() || md.file_type().is_symlink() {
                return Err("not a regular file".into());
            }
            if crate::fsx::is_cloud(&md) {
                return Err("OneDrive placeholder (not downloaded)".into());
            }
            if md.len() > 50 * 1024 * 1024 {
                return Err("template larger than 50 MB".into());
            }
            let mut buf = Vec::new();
            fs::File::open(p).and_then(|mut f| f.read_to_end(&mut buf)).map_err(|e| e.to_string())?;
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "new".into());
            let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            (stem, ext, buf)
        }
    };
    for _ in 0..50 {
        let target = free_name(dir, &stem, &ext);
        match fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&content) {
                    drop(f);
                    let _ = fs::remove_file(&target);
                    return Err(e.to_string());
                }
                return Ok(target);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue, // lost a race: next name
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free name".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_newfile_{n}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn builtin_never_overwrites() {
        let d = tmp("b");
        let a = create(&d, &Tpl::Builtin(3), false).unwrap();
        assert_eq!(a.file_name().unwrap(), "new-data.json");
        assert_eq!(fs::read_to_string(&a).unwrap(), "{}\n");
        fs::write(&a, "mine").unwrap();
        let b = create(&d, &Tpl::Builtin(3), false).unwrap();
        assert_eq!(b.file_name().unwrap(), "new-data (2).json");
        assert_eq!(fs::read_to_string(&a).unwrap(), "mine");
        assert!(create(&d, &Tpl::Builtin(999), true).is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn file_template_is_copied() {
        let d = tmp("f");
        let t = d.join("Report.docx");
        fs::write(&t, b"PK-template").unwrap();
        let out = tmp("o");
        let p = create(&out, &Tpl::File(t.clone()), true).unwrap();
        assert_eq!(p.file_name().unwrap(), "Report.docx");
        assert_eq!(fs::read(&p).unwrap(), b"PK-template");
        let p2 = create(&out, &Tpl::File(t), true).unwrap();
        assert_eq!(p2.file_name().unwrap(), "Report (2).docx");
        assert!(create(&out, &Tpl::File(d.join("nope")), true).is_err());
        assert_eq!(list_files(&d).len(), 1);
        fs::remove_dir_all(&d).unwrap();
        fs::remove_dir_all(&out).unwrap();
    }
}
