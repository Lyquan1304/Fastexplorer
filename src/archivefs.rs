//! Browse .zip / .7z / .tar / .tar.gz / .tgz like folders (read-only). A path inside an archive is the archive's own
//! path followed by the inner path, e.g. `C:\a\photos.zip\2024\img.jpg`; nothing is ever written to the archive.
use crate::fsx::{make_entry, Entry};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_ENTRIES: usize = 200_000;
/// tar variants have no index: they are scanned, so limit what we are willing to scan
const MAX_TAR_FILE: u64 = 1 << 29;
const MAX_TAR_UNPACKED: u64 = 4 << 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fmt {
    Zip,
    SevenZ,
    Tar,
    TarGz,
}

fn fmt_of(name: &str) -> Option<Fmt> {
    let n = name.to_lowercase();
    if n.ends_with(".zip") {
        Some(Fmt::Zip)
    } else if n.ends_with(".7z") {
        Some(Fmt::SevenZ)
    } else if n.ends_with(".tar.gz") || n.ends_with(".tgz") {
        Some(Fmt::TarGz)
    } else if n.ends_with(".tar") {
        Some(Fmt::Tar)
    } else {
        None
    }
}

pub fn is_archive_name(name: &str) -> bool {
    fmt_of(name).is_some()
}

/// If `path` is an archive file or lies inside one: (archive file, inner path with `/` separators, no edges).
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    for a in path.ancestors() {
        if a.as_os_str().is_empty() {
            break;
        }
        match fs::symlink_metadata(a) {
            Ok(md) if md.is_file() => {
                let name = a.file_name()?.to_string_lossy();
                if !is_archive_name(&name) {
                    return None;
                }
                let rel = path.strip_prefix(a).ok()?;
                let inner: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                return Some((a.to_path_buf(), inner.join("/")));
            }
            Ok(_) => return None, // an existing folder (or link): a normal path
            Err(_) => continue,
        }
    }
    None
}

/// Safe `/`-separated entry name: no drive, no `..`, no empty parts. `None` = skip the entry.
fn clean(name: &str) -> Option<String> {
    let n = name.replace('\\', "/");
    let mut parts = Vec::new();
    for p in n.split('/') {
        if p.is_empty() || p == "." {
            continue;
        }
        if p == ".." || p.contains(':') || p.contains('\0') {
            return None;
        }
        parts.push(p);
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Open a .7z for listing / extracting. Header memory is capped; encrypted headers or contents give an error
/// (the password-protected case is handled by the normal "Extract 7z…" action).
fn open_7z(file: File) -> Result<sevenz_rust2::ArchiveReader<File>, String> {
    sevenz_rust2::ArchiveReader::new_with_memory_limit(file, sevenz_rust2::Password::empty(), 256 * 1024).map_err(|e| e.to_string())
}

/// Unix seconds of a 7z time (100 ns ticks since 1601); `None` when absent or out of range.
fn nt_to_unix(has: bool, t: sevenz_rust2::NtTime) -> Option<i64> {
    let ticks: u64 = t.into();
    (has && ticks > 116_444_736_000_000_000 && ticks < (1 << 62)).then(|| (ticks / 10_000_000) as i64 - 11_644_473_600)
}

/// Links and anti-items are never listed or extracted.
fn sevenz_skip(e: &sevenz_rust2::ArchiveEntry) -> bool {
    let a = e.windows_attributes;
    e.is_anti_item || (e.has_windows_attributes && (a & 0x400 != 0 || (a & 0x8000 != 0 && (a >> 16) & 0o170000 == 0o120000)))
}

struct Item {
    name: String,
    is_dir: bool,
    size: u64,
    mtime: Option<i64>,
}

/// Visit every entry of the archive (regular files and folders only).
fn scan(archive: &Path, mut f: impl FnMut(Item) -> bool) -> Result<(), String> {
    let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let fmt = fmt_of(&name).ok_or("not a supported archive")?;
    let md = fs::symlink_metadata(archive).map_err(|e| e.to_string())?;
    if !md.is_file() || crate::fsx::is_cloud(&md) {
        return Err("not a regular, local file".into());
    }
    let file = File::open(crate::util::long(archive)).map_err(|e| e.to_string())?;
    match fmt {
        Fmt::Zip => {
            let mut za = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
            for i in 0..za.len().min(MAX_ENTRIES) {
                let Ok(e) = za.by_index_raw(i) else { continue };
                if e.is_symlink() {
                    continue;
                }
                let Ok(n) = e.name() else { continue };
                let Some(n) = clean(&n) else { continue };
                if !f(Item { name: n, is_dir: e.is_dir(), size: e.size(), mtime: None }) {
                    break;
                }
            }
            Ok(())
        }
        Fmt::SevenZ => {
            let r = open_7z(file)?;
            for e in r.archive().files.iter().take(MAX_ENTRIES) {
                if sevenz_skip(e) {
                    continue;
                }
                let Some(n) = clean(&e.name) else { continue };
                if !f(Item { name: n, is_dir: e.is_directory, size: e.size, mtime: nt_to_unix(e.has_last_modified_date, e.last_modified_date) }) {
                    break;
                }
            }
            Ok(())
        }
        Fmt::Tar | Fmt::TarGz => {
            if md.len() > MAX_TAR_FILE {
                return Err("archive too large to browse (over 512 MB); use Extract all".into());
            }
            let mut run = |r: &mut dyn Read| -> Result<(), String> {
                let mut ar = tar::Archive::new(r);
                for e in ar.entries().map_err(|e| e.to_string())?.take(MAX_ENTRIES) {
                    let Ok(e) = e else { break };
                    let t = e.header().entry_type();
                    if !(t.is_file() || t.is_dir()) {
                        continue;
                    }
                    let Ok(p) = e.path() else { continue };
                    let Some(n) = clean(&p.to_string_lossy()) else { continue };
                    let mtime = e.header().mtime().ok().map(|m| m as i64);
                    if !f(Item { name: n, is_dir: t.is_dir(), size: e.size(), mtime }) {
                        break;
                    }
                }
                Ok(())
            };
            if fmt == Fmt::TarGz {
                run(&mut flate2::read::GzDecoder::new(BufReader::new(file)).take(MAX_TAR_UNPACKED))
            } else {
                run(&mut BufReader::new(file))
            }
        }
    }
}

/// Temp folder for files opened from inside archives (wiped at start-up).
pub fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("fastexplorer-arc")
}

pub fn cleanup_temp() {
    let _ = fs::remove_dir_all(temp_dir());
}

/// Immediate children of folder `inner` ("" = root) of the archive, as list entries with virtual paths.
pub fn list(archive: &Path, inner: &str) -> Result<Vec<Entry>, String> {
    let prefix = if inner.is_empty() { String::new() } else { format!("{inner}/") };
    let mut kids: BTreeMap<String, (bool, u64, Option<i64>)> = BTreeMap::new();
    let mut inner_exists = inner.is_empty();
    scan(archive, |it| {
        if it.name == inner && it.is_dir {
            inner_exists = true;
        }
        let Some(rest) = it.name.strip_prefix(&prefix) else { return true };
        inner_exists = true;
        let (first, more) = match rest.split_once('/') {
            Some((a, _)) => (a, true),
            None => (rest, false),
        };
        let e = kids.entry(first.to_string()).or_insert((more || it.is_dir, 0, None));
        if more || it.is_dir {
            e.0 = true;
        } else {
            e.1 = it.size;
            e.2 = it.mtime;
        }
        true
    })?;
    if !inner_exists {
        return Err("folder not found in the archive".into());
    }
    let base = archive.join(inner.replace('/', std::path::MAIN_SEPARATOR_STR));
    Ok(kids
        .into_iter()
        .map(|(name, (is_dir, size, mtime))| {
            let mut e = make_entry(base.join(&name), name, None, is_dir);
            e.size = if is_dir { 0 } else { size };
            e.modified = mtime;
            e
        })
        .collect())
}

/// Free name `dest/name`, `dest/name (2)`, ... (extension kept).
fn unique(dest: &Path, name: &str) -> PathBuf {
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| name.to_string());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut n = 1;
    loop {
        let c = dest.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}){ext}") });
        if fs::symlink_metadata(&c).is_err() {
            return c;
        }
        n += 1;
    }
}

/// Where inner entry `name` goes: `tops` maps each selected inner path to its (unique) top-level target name.
fn target_of(name: &str, tops: &[(String, PathBuf)]) -> Option<PathBuf> {
    for (inner, top) in tops {
        if name == inner {
            return Some(top.clone());
        }
        if let Some(rest) = name.strip_prefix(inner.as_str()).and_then(|r| r.strip_prefix('/')) {
            let mut p = top.clone();
            for seg in rest.split('/') {
                p.push(seg);
            }
            return Some(p);
        }
    }
    None
}

/// Extract the selected inner paths (files or folders) into `dest_dir`. Never overwrites: a name that is taken
/// gets "(2)". Returns the top-level paths created. `report(bytes_done, current)` is called while copying.
pub fn extract(archive: &Path, inners: &[String], dest_dir: &Path, cancel: &AtomicBool, mut report: impl FnMut(u64, &str)) -> Result<Vec<PathBuf>, String> {
    let mut tops: Vec<(String, PathBuf)> = Vec::new();
    for inner in inners {
        let inner = clean(inner).ok_or("bad path")?;
        let last = inner.rsplit('/').next().unwrap_or(&inner).to_string();
        tops.push((inner, unique(dest_dir, &last)));
    }
    // tops are chosen before anything is created, so two selections can't pick the same name
    for i in 1..tops.len() {
        if tops[..i].iter().any(|t| t.1 == tops[i].1) {
            let n = tops[i].1.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            tops[i].1 = unique(dest_dir, &format!("{n} (copy)"));
        }
    }
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let mut done = 0u64;
    let mut created: Vec<PathBuf> = Vec::new();
    let mut first_err: Option<String> = None;

    let mut write_file = |out: &Path, r: &mut dyn Read, declared: u64, done: &mut u64, name: &str| -> Result<(), String> {
        if let Some(p) = out.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = fs::OpenOptions::new().write(true).create_new(true).open(crate::util::long(out)).map_err(|e| format!("{}: {e}", out.display()))?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut left = declared; // an entry that expands past its declared size is a decompression bomb
        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(w);
                let _ = fs::remove_file(out);
                return Ok(());
            }
            let n = r.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if n as u64 > left {
                drop(w);
                let _ = fs::remove_file(out);
                return Err(format!("{name}: larger than declared"));
            }
            left -= n as u64;
            w.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            *done += n as u64;
            report(*done, name);
        }
        Ok(())
    };

    let aname = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let fmt = fmt_of(&aname).ok_or("not a supported archive")?;
    let md = fs::symlink_metadata(archive).map_err(|e| e.to_string())?;
    if !md.is_file() || crate::fsx::is_cloud(&md) {
        return Err("not a regular, local file".into());
    }
    let file = File::open(crate::util::long(archive)).map_err(|e| e.to_string())?;
    match fmt {
        Fmt::Zip => {
            let mut za = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
            for i in 0..za.len().min(MAX_ENTRIES) {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let name = {
                    let Ok(e) = za.by_index_raw(i) else { continue };
                    if e.is_symlink() {
                        continue;
                    }
                    let Ok(n) = e.name() else { continue };
                    match clean(&n) {
                        Some(n) => n,
                        None => continue,
                    }
                };
                let Some(out) = target_of(&name, &tops) else { continue };
                let Ok(mut e) = za.by_index(i) else {
                    first_err.get_or_insert(format!("{name}: encrypted or unreadable"));
                    continue;
                };
                if e.is_dir() {
                    let _ = fs::create_dir_all(crate::util::long(&out));
                } else if let Err(err) = { let sz = e.size(); write_file(&out, &mut e, sz, &mut done, &name) } {
                    first_err.get_or_insert(err);
                }
            }
        }
        Fmt::SevenZ => {
            let mut r = open_7z(file)?;
            let mut count = 0usize;
            r.for_each_entries(&mut |e: &sevenz_rust2::ArchiveEntry, rd: &mut dyn Read| -> Result<bool, sevenz_rust2::Error> {
                count += 1;
                if cancel.load(Ordering::Relaxed) || count > MAX_ENTRIES {
                    return Ok(false);
                }
                if sevenz_skip(e) {
                    return Ok(true);
                }
                let Some(name) = clean(&e.name) else { return Ok(true) };
                let Some(out) = target_of(&name, &tops) else { return Ok(true) };
                if e.is_directory {
                    let _ = fs::create_dir_all(crate::util::long(&out));
                } else if let Err(err) = write_file(&out, rd, e.size, &mut done, &name) {
                    first_err.get_or_insert(err);
                }
                Ok(true)
            })
            .map_err(|e| e.to_string())?;
        }
        Fmt::Tar | Fmt::TarGz => {
            let mut run = |r: &mut dyn Read| -> Result<(), String> {
                let mut ar = tar::Archive::new(r);
                for e in ar.entries().map_err(|e| e.to_string())?.take(MAX_ENTRIES) {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(mut e) = e else { break };
                    let t = e.header().entry_type();
                    if !(t.is_file() || t.is_dir()) {
                        continue;
                    }
                    let Ok(p) = e.path().map(|p| p.to_string_lossy().into_owned()) else { continue };
                    let Some(name) = clean(&p) else { continue };
                    let Some(out) = target_of(&name, &tops) else { continue };
                    if t.is_dir() {
                        let _ = fs::create_dir_all(crate::util::long(&out));
                    } else {
                        let size = e.size();
                        if let Err(err) = write_file(&out, &mut e, size, &mut done, &name) {
                            first_err.get_or_insert(err);
                        }
                    }
                }
                Ok(())
            };
            if fmt == Fmt::TarGz {
                run(&mut flate2::read::GzDecoder::new(BufReader::new(file)).take(MAX_TAR_UNPACKED))?;
            } else {
                run(&mut BufReader::new(file))?;
            }
        }
    }
    for (_, top) in &tops {
        if fs::symlink_metadata(top).is_ok() {
            created.push(top.clone());
        }
    }
    match (created.is_empty(), first_err) {
        (true, Some(e)) => Err(e),
        (true, None) => Err("nothing to extract".into()),
        _ => Ok(created),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_arcfs_{n}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn make_zip(p: &Path) {
        let mut zw = zip::ZipWriter::new(File::create(p).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        zw.start_file("readme.txt", o).unwrap();
        zw.write_all(b"hello").unwrap();
        zw.add_directory("photos/", o).unwrap();
        zw.start_file("photos/a.jpg", o).unwrap();
        zw.write_all(b"AAAA").unwrap();
        zw.start_file("photos/2024/b.jpg", o).unwrap();
        zw.write_all(b"BB").unwrap();
        zw.start_file("../evil.txt", o).unwrap();
        zw.write_all(b"x").unwrap();
        zw.finish().unwrap();
    }

    fn make_targz(p: &Path) {
        let gz = flate2::write::GzEncoder::new(File::create(p).unwrap(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        for (n, d) in [("docs/x.md", &b"# x"[..]), ("docs/sub/y.md", &b"yy"[..]), ("top.txt", &b"t"[..])] {
            let mut h = tar::Header::new_gnu();
            h.set_size(d.len() as u64);
            h.set_mode(0o644);
            h.set_mtime(1_700_000_000);
            b.append_data(&mut h, n, d).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn split_finds_archives() {
        let d = tmp("split");
        let z = d.join("a.zip");
        make_zip(&z);
        assert_eq!(split(&z), Some((z.clone(), String::new())));
        assert_eq!(split(&z.join("photos").join("a.jpg")), Some((z.clone(), "photos/a.jpg".into())));
        assert_eq!(split(&d), None);
        assert_eq!(split(&d.join("missing").join("x")), None);
        fs::write(d.join("n.txt"), "x").unwrap();
        assert_eq!(split(&d.join("n.txt").join("x")), None);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn zip_listing_and_extract() {
        let d = tmp("zip");
        let z = d.join("a.zip");
        make_zip(&z);
        let root = list(&z, "").unwrap();
        let names: Vec<_> = root.iter().map(|e| (e.name.as_str(), e.is_dir)).collect();
        assert_eq!(names, vec![("photos", true), ("readme.txt", false)], "unsafe ../evil.txt must not appear");
        assert_eq!(root.iter().find(|e| e.name == "readme.txt").unwrap().size, 5);
        let sub = list(&z, "photos").unwrap();
        assert_eq!(sub.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), vec!["2024", "a.jpg"]);
        assert!(list(&z, "nope").is_err());
        let out = d.join("out");
        let cancel = AtomicBool::new(false);
        let made = extract(&z, &["photos".into(), "readme.txt".into()], &out, &cancel, |_, _| {}).unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(fs::read(out.join("photos/2024/b.jpg")).unwrap(), b"BB");
        assert_eq!(fs::read(out.join("readme.txt")).unwrap(), b"hello");
        assert!(!d.join("evil.txt").exists() && !out.join("evil.txt").exists());
        // extracting again never overwrites
        fs::write(out.join("readme.txt"), "mine").unwrap();
        extract(&z, &["readme.txt".into()], &out, &cancel, |_, _| {}).unwrap();
        assert_eq!(fs::read(out.join("readme.txt")).unwrap(), b"mine");
        assert_eq!(fs::read(out.join("readme (2).txt")).unwrap(), b"hello");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn sevenz_listing_and_extract() {
        let d = tmp("7z");
        let z = d.join("a.7z");
        {
            let mut w = sevenz_rust2::ArchiveWriter::new(File::create(&z).unwrap()).unwrap();
            for (n, data) in [("readme.txt", &b"hello"[..]), ("photos/a.jpg", b"AA"), ("photos/2024/b.jpg", b"BB"), ("../evil.txt", b"x")] {
                w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(n), Some(data)).unwrap();
            }
            w.finish().unwrap();
        }
        assert!(is_archive_name("X.7Z"));
        let root = list(&z, "").unwrap();
        assert_eq!(root.iter().map(|e| (e.name.as_str(), e.is_dir)).collect::<Vec<_>>(), vec![("photos", true), ("readme.txt", false)]);
        assert_eq!(root.iter().find(|e| e.name == "readme.txt").unwrap().size, 5);
        assert_eq!(list(&z, "photos").unwrap().iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), vec!["2024", "a.jpg"]);
        assert!(list(&z, "nope").is_err());
        let out = d.join("out");
        let made = extract(&z, &["photos".into(), "readme.txt".into()], &out, &AtomicBool::new(false), |_, _| {}).unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(fs::read(out.join("photos/2024/b.jpg")).unwrap(), b"BB");
        assert_eq!(fs::read(out.join("readme.txt")).unwrap(), b"hello");
        assert!(!d.join("evil.txt").exists() && !out.join("evil.txt").exists());
        assert!(list(&d.join("missing.7z"), "").is_err());
        fs::write(d.join("bad.7z"), b"not a 7z file at all").unwrap();
        assert!(list(&d.join("bad.7z"), "").is_err());
        assert_eq!(nt_to_unix(true, sevenz_rust2::NtTime::default()), None);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn targz_listing_and_extract() {
        let d = tmp("tgz");
        let t = d.join("b.tar.gz");
        make_targz(&t);
        let root = list(&t, "").unwrap();
        assert_eq!(root.iter().map(|e| (e.name.as_str(), e.is_dir)).collect::<Vec<_>>(), vec![("docs", true), ("top.txt", false)]);
        assert_eq!(root[1].modified, Some(1_700_000_000));
        let out = d.join("o");
        extract(&t, &["docs".into()], &out, &AtomicBool::new(false), |_, _| {}).unwrap();
        assert_eq!(fs::read(out.join("docs/sub/y.md")).unwrap(), b"yy");
        assert!(extract(&t, &["missing".into()], &out, &AtomicBool::new(false), |_, _| {}).is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn rejects_bad_names_and_cancel() {
        assert_eq!(clean("a/./b//c"), Some("a/b/c".into()));
        assert_eq!(clean("../x"), None);
        assert_eq!(clean("a/../x"), None);
        assert_eq!(clean("C:/x"), None);
        assert_eq!(clean("/abs/x"), Some("abs/x".into()));
        assert_eq!(clean(""), None);
        let d = tmp("cancel");
        let z = d.join("a.zip");
        make_zip(&z);
        let r = extract(&z, &["readme.txt".into()], &d.join("o"), &AtomicBool::new(true), |_, _| {});
        assert!(r.is_err(), "cancelled before anything was written");
        fs::remove_dir_all(&d).unwrap();
    }
}
