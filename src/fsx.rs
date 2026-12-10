//! Directory listing, search and sorting. All I/O runs on worker threads.

use crate::util::{natural_cmp, query_matches};
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AO};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Folder,
    Image,
    Video,
    Audio,
    Archive,
    Document,
    Code,
    Exec,
    Other,
}

pub fn kind_of_ext(ext: &str) -> Kind {
    match ext {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
        | "heic" | "avif" | "raw" | "psd" => Kind::Image,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "ts" | "mpg"
        | "mpeg" => Kind::Video,
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "opus" | "alac" | "ape"
        | "dsf" | "dff" => Kind::Audio,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "cab" | "zst" => {
            Kind::Archive
        }
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "txt" | "md" | "rtf"
        | "odt" | "ods" | "csv" | "epub" | "mobi" => Kind::Document,
        "rs" | "py" | "js" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "c" | "h"
        | "cpp" | "hpp" | "cs" | "java" | "go" | "sh" | "bat" | "ps1" | "xml" | "sql" | "kt"
        | "lua" | "php" | "rb" | "swift" | "slint" => Kind::Code,
        "exe" | "msi" | "dll" | "com" | "scr" | "sys" | "lnk" | "appx" => Kind::Exec,
        _ => Kind::Other,
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    /// lowercase name for sorting / filtering
    pub key: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<i64>,
    pub hidden: bool,
    /// OneDrive-style placeholder: content is not stored on this PC
    pub cloud: bool,
    /// OneDrive "Always keep on this device" (FILE_ATTRIBUTE_PINNED)
    pub pinned: bool,
    pub ext: String,
    pub kind: Kind,
}

impl Entry {
    pub fn parent_str(&self) -> String {
        self.path
            .parent()
            .map(crate::util::display_path)
            .unwrap_or_default()
    }
}

/// Hidden / system test shared with the folder tree.
pub fn entry_hidden(md: &fs::Metadata, name: &str) -> bool {
    is_hidden(md, name)
}

#[cfg(windows)]
fn is_hidden(md: &fs::Metadata, _name: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x6 != 0 // HIDDEN | SYSTEM
}

#[cfg(not(windows))]
fn is_hidden(_md: &fs::Metadata, name: &str) -> bool {
    name.starts_with('.')
}

#[cfg(windows)]
pub fn is_cloud(md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // RECALL_ON_DATA_ACCESS | RECALL_ON_OPEN
    md.file_attributes() & (0x0040_0000 | 0x0004_0000) != 0
}

#[cfg(not(windows))]
pub fn is_cloud(_md: &fs::Metadata) -> bool {
    false
}

/// FILE_ATTRIBUTE_PINNED: the user asked OneDrive to keep this on the device.
#[cfg(windows)]
pub fn is_pinned(md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x0008_0000 != 0
}

#[cfg(not(windows))]
pub fn is_pinned(_md: &fs::Metadata) -> bool {
    false
}

fn unix_secs(t: std::time::SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

pub fn make_entry(path: PathBuf, name: String, md: Option<&fs::Metadata>, is_dir: bool) -> Entry {
    let ext = if is_dir {
        String::new()
    } else {
        Path::new(&name)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let kind = if is_dir { Kind::Folder } else { kind_of_ext(&ext) };
    Entry {
        key: name.to_lowercase(),
        hidden: md.map_or(false, |m| is_hidden(m, &name)),
        cloud: md.map_or(false, is_cloud),
        pinned: md.map_or(false, is_pinned),
        size: if is_dir { 0 } else { md.map_or(0, |m| m.len()) },
        modified: md.and_then(|m| m.modified().ok()).map(unix_secs),
        name,
        path,
        is_dir,
        ext,
        kind,
    }
}

pub fn entry_from_dir_entry(de: &fs::DirEntry) -> Entry {
    let path = de.path();
    let name = de.file_name().to_string_lossy().into_owned();
    let ft = de.file_type().ok();
    let mut md = de.metadata().ok();
    let mut is_dir = ft.map_or(false, |f| f.is_dir());
    if ft.map_or(false, |f| f.is_symlink()) {
        if let Ok(m) = fs::metadata(&path) {
            is_dir = m.is_dir();
            md = Some(m);
        }
    }
    make_entry(path, name, md.as_ref(), is_dir)
}

pub fn entry_from_path(path: &Path) -> Option<Entry> {
    let md = fs::metadata(path).ok()?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    Some(make_entry(path.to_path_buf(), name, Some(&md), md.is_dir()))
}

// ---------------------------------------------------------------- sorting

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortCol {
    Name,
    Modified,
    Type,
    Size,
    Location,
}

impl SortCol {
    pub fn to_u8(self) -> u8 {
        match self {
            SortCol::Name => 0,
            SortCol::Modified => 1,
            SortCol::Type => 2,
            SortCol::Size => 3,
            SortCol::Location => 4,
        }
    }
    pub fn from_u8(v: u8) -> SortCol {
        match v {
            1 => SortCol::Modified,
            2 => SortCol::Type,
            3 => SortCol::Size,
            4 => SortCol::Location,
            _ => SortCol::Name,
        }
    }
}

/// Folders always first, like Explorer.
pub fn compare(a: &Entry, b: &Entry, col: SortCol, asc: bool) -> Ordering {
    if a.is_dir != b.is_dir {
        return if a.is_dir { Ordering::Less } else { Ordering::Greater };
    }
    let by_name = || natural_cmp(&a.key, &b.key);
    let o = match col {
        SortCol::Name => by_name(),
        SortCol::Modified => a.modified.cmp(&b.modified).then_with(by_name),
        SortCol::Type => a.ext.cmp(&b.ext).then_with(by_name),
        SortCol::Size => a.size.cmp(&b.size).then_with(by_name),
        SortCol::Location => a.path.parent().cmp(&b.path.parent()).then_with(by_name),
    };
    if asc {
        o
    } else {
        o.reverse()
    }
}

// ---------------------------------------------------------------- listing

pub enum ListMsg {
    Batch { gen: u64, entries: Vec<Entry> },
    Done { gen: u64, err: Option<String> },
}

pub fn spawn_list(dir: PathBuf, gen: u64, tx: Sender<ListMsg>, ctx: egui::Context) {
    std::thread::spawn(move || {
        match fs::read_dir(&dir) {
            Err(e) => {
                let _ = tx.send(ListMsg::Done { gen, err: Some(e.to_string()) });
            }
            Ok(rd) => {
                let mut batch = Vec::with_capacity(512);
                let mut limit = 300; // small first batch => first paint is instant
                for r in rd {
                    let Ok(de) = r else { continue };
                    batch.push(entry_from_dir_entry(&de));
                    if batch.len() >= limit {
                        let b = std::mem::take(&mut batch);
                        if tx.send(ListMsg::Batch { gen, entries: b }).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                        limit = 5000;
                    }
                }
                if !batch.is_empty() && tx.send(ListMsg::Batch { gen, entries: batch }).is_err() {
                    return;
                }
                let _ = tx.send(ListMsg::Done { gen, err: None });
            }
        }
        ctx.request_repaint();
    });
}

// ---------------------------------------------------------------- search

pub fn spawn_search(
    root: PathBuf,
    query: String,
    include_hidden: bool,
    gen: u64,
    cancel: Arc<AtomicBool>,
    tx: Sender<ListMsg>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let q = crate::query::Query::parse(&query);
        let now = crate::query::now_secs();
        if let Some(ix) = crate::mft::index_for(&root) {
            indexed_search(&ix, &root, &q, now, include_hidden, gen, &cancel, &tx, &ctx);
            return;
        }
        let mut stack = vec![root];
        let mut batch: Vec<Entry> = Vec::new();
        let mut last_flush = std::time::Instant::now();
        while let Some(dir) = stack.pop() {
            if cancel.load(AO::Relaxed) {
                return;
            }
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for r in rd {
                let Ok(de) = r else { continue };
                let Ok(ft) = de.file_type() else { continue };
                let name = de.file_name().to_string_lossy().into_owned();
                let key = name.to_lowercase();
                let is_dir = ft.is_dir();
                if cancel.load(AO::Relaxed) {
                    return;
                }
                // cheap name pre-check before touching metadata
                let name_ok = q.terms.iter().all(|t| query_matches(t, &key));
                if name_ok || is_dir {
                    let e = entry_from_dir_entry(&de);
                    if e.hidden && !include_hidden {
                        continue;
                    }
                    if is_dir && !ft.is_symlink() {
                        stack.push(e.path.clone());
                    }
                    if name_ok && q.matches(&e, now) && q.meta_ok(&e) && q.content.as_deref().is_none_or(|c| !e.cloud && crate::query::file_contains(&e.path, c)) && q.inside.as_deref().is_none_or(|c| !e.cloud && crate::query::archive_contains(&e.path, c)) {
                        batch.push(e);
                    }
                }
            }
            if !batch.is_empty() && last_flush.elapsed().as_millis() > 80 {
                let b = std::mem::take(&mut batch);
                if tx.send(ListMsg::Batch { gen, entries: b }).is_err() {
                    return;
                }
                ctx.request_repaint();
                last_flush = std::time::Instant::now();
            }
        }
        if !batch.is_empty() {
            let _ = tx.send(ListMsg::Batch { gen, entries: batch });
        }
        let _ = tx.send(ListMsg::Done { gen, err: None });
        ctx.request_repaint();
    });
}

/// Name search answered from the in-memory NTFS index; every hit is re-read from disk so files
/// deleted since the index was built never show up.
#[allow(clippy::too_many_arguments)]
fn indexed_search(
    ix: &crate::mft::Index,
    root: &Path,
    q: &crate::query::Query,
    now: i64,
    include_hidden: bool,
    gen: u64,
    cancel: &AtomicBool,
    tx: &Sender<ListMsg>,
    ctx: &egui::Context,
) {
    let hits = ix.find(Some(root), 200_000, |lower| q.terms.iter().all(|t| query_matches(t, lower)));
    let mut batch: Vec<Entry> = Vec::new();
    for p in hits {
        if cancel.load(AO::Relaxed) {
            return;
        }
        let Some(e) = entry_from_path(&p) else { continue };
        if e.hidden && !include_hidden {
            continue;
        }
        if q.matches(&e, now) && q.meta_ok(&e) && q.content.as_deref().is_none_or(|c| !e.cloud && crate::query::file_contains(&e.path, c)) && q.inside.as_deref().is_none_or(|c| !e.cloud && crate::query::archive_contains(&e.path, c)) {
            batch.push(e);
            if batch.len() >= 1000 {
                if tx.send(ListMsg::Batch { gen, entries: std::mem::take(&mut batch) }).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
    }
    if !batch.is_empty() {
        let _ = tx.send(ListMsg::Batch { gen, entries: batch });
    }
    let _ = tx.send(ListMsg::Done { gen, err: None });
    ctx.request_repaint();
}

// ---------------------------------------------------------------- folder size

#[derive(Default)]
pub struct SizeState {
    pub bytes: AtomicU64,
    pub files: AtomicU64,
    pub folders: AtomicU64,
    pub done: AtomicBool,
    pub cancel: AtomicBool,
}

pub fn spawn_size(paths: Vec<PathBuf>, st: Arc<SizeState>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let mut stack = paths;
        let mut tick = 0u32;
        while let Some(p) = stack.pop() {
            if st.cancel.load(AO::Relaxed) {
                break;
            }
            let Ok(md) = fs::symlink_metadata(&p) else { continue };
            if md.is_dir() {
                st.folders.fetch_add(1, AO::Relaxed);
                if let Ok(rd) = fs::read_dir(&p) {
                    for r in rd.flatten() {
                        stack.push(r.path());
                    }
                }
            } else {
                st.files.fetch_add(1, AO::Relaxed);
                st.bytes.fetch_add(md.len(), AO::Relaxed);
            }
            tick += 1;
            if tick % 2000 == 0 {
                ctx.request_repaint();
            }
        }
        st.done.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
}


/// Is `p` inside a OneDrive folder (per the `OneDrive*` environment variables)?
pub fn in_onedrive(p: &Path) -> bool {
    ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .iter()
        .filter_map(|v| std::env::var_os(v))
        .any(|root| !root.is_empty() && p.starts_with(Path::new(&root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(name: &str, dir: bool, size: u64) -> Entry {
        let mut e = make_entry(PathBuf::from(name), name.to_string(), None, dir);
        e.size = size;
        e
    }

    #[test]
    fn folders_first_and_natural() {
        let mut v = vec![mk("b10.txt", false, 1), mk("a", true, 0), mk("b2.txt", false, 5)];
        v.sort_by(|a, b| compare(a, b, SortCol::Name, true));
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "b2.txt", "b10.txt"]);
        v.sort_by(|a, b| compare(a, b, SortCol::Size, false));
        assert_eq!(v[0].name, "a");
        assert_eq!(v[1].name, "b2.txt");
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of_ext("flac"), Kind::Audio);
        assert_eq!(kind_of_ext("rs"), Kind::Code);
        assert_eq!(kind_of_ext("zzz"), Kind::Other);
    }
}
