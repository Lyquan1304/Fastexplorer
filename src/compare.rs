//! Folder comparison and one-way "copy the differences" for dual pane.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffKind {
    OnlyLeft,
    OnlyRight,
    LeftNewer,
    RightNewer,
    /// same modification time, different size
    SizeDiffers,
}

#[derive(Clone, Debug)]
pub struct DiffRow {
    pub rel: PathBuf,
    pub kind: DiffKind,
    pub is_dir: bool,
    pub left_size: u64,
    pub right_size: u64,
}

struct Node {
    is_dir: bool,
    size: u64,
    mtime: i64,
}

fn walk(root: &Path, cancel: &AtomicBool) -> BTreeMap<PathBuf, Node> {
    let mut out = BTreeMap::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = fs::read_dir(root.join(&rel)) else { continue };
        for de in rd.flatten() {
            let Ok(ft) = de.file_type() else { continue };
            // links are never compared or copied: following them could leave the tree
            if ft.is_symlink() {
                continue;
            }
            let r = rel.join(de.file_name());
            let md = de.metadata().ok();
            let mtime = md
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let is_dir = ft.is_dir() && !ft.is_symlink();
            if is_dir {
                stack.push(r.clone());
            }
            out.insert(r, Node { is_dir, size: md.map(|m| m.len()).unwrap_or(0), mtime });
        }
    }
    out
}

/// Differences between two folder trees (by name, size and modification time; 2 s tolerance).
pub fn diff(left: &Path, right: &Path, cancel: &AtomicBool) -> Vec<DiffRow> {
    let l = walk(left, cancel);
    let r = walk(right, cancel);
    let mut rows = Vec::new();
    for (rel, a) in &l {
        match r.get(rel) {
            None => rows.push(DiffRow { rel: rel.clone(), kind: DiffKind::OnlyLeft, is_dir: a.is_dir, left_size: a.size, right_size: 0 }),
            Some(b) if !a.is_dir && !b.is_dir => {
                let kind = if a.mtime - b.mtime > 2 {
                    Some(DiffKind::LeftNewer)
                } else if b.mtime - a.mtime > 2 {
                    Some(DiffKind::RightNewer)
                } else if a.size != b.size {
                    Some(DiffKind::SizeDiffers)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    rows.push(DiffRow { rel: rel.clone(), kind, is_dir: false, left_size: a.size, right_size: b.size });
                }
            }
            _ => {}
        }
    }
    for (rel, b) in &r {
        if !l.contains_key(rel) {
            rows.push(DiffRow { rel: rel.clone(), kind: DiffKind::OnlyRight, is_dir: b.is_dir, left_size: 0, right_size: b.size });
        }
    }
    rows.sort_by(|a, b| a.rel.cmp(&b.rel));
    rows
}

/// Rows that a copy from `left_to_right` would transfer.
pub fn copy_rows(rows: &[DiffRow], left_to_right: bool) -> Vec<&DiffRow> {
    rows.iter()
        .filter(|r| match (r.kind, left_to_right) {
            (DiffKind::OnlyLeft | DiffKind::LeftNewer, true) => true,
            (DiffKind::OnlyRight | DiffKind::RightNewer, false) => true,
            _ => false,
        })
        .collect()
}

/// True when no existing component of `root/rel` is a symlink / junction (and `rel` stays inside).
fn no_links(root: &Path, rel: &Path) -> bool {
    let mut cur = root.to_path_buf();
    for comp in rel.components() {
        match comp {
            std::path::Component::Normal(n) => cur.push(n),
            _ => return false,
        }
        match fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => return false,
            #[cfg(windows)]
            Ok(m) if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 => return false, // reparse point
            _ => {}
        }
    }
    true
}

/// Copy the selected differences from `from` to `to`. Newer files overwrite older ones.
/// Returns the number of items that failed.
pub fn apply(rows: &[DiffRow], from: &Path, to: &Path, done: &AtomicUsize, cancel: &AtomicBool) -> usize {
    let mut failed = 0;
    // folders first so parents exist, then files
    let mut sorted: Vec<&DiffRow> = rows.iter().collect();
    sorted.sort_by_key(|r| !r.is_dir);
    for r in sorted {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let (src, dst) = (from.join(&r.rel), to.join(&r.rel));
        // refuse to read or write through a link that appeared after the scan
        if !no_links(from, &r.rel) || !no_links(to, &r.rel) {
            failed += 1;
            done.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let ok = if r.is_dir {
            fs::create_dir_all(&dst).is_ok()
        } else {
            dst.parent().is_none_or(|p| fs::create_dir_all(p).is_ok()) && fs::copy(&src, &dst).is_ok()
        };
        if !ok {
            failed += 1;
        }
        done.fetch_add(1, Ordering::Relaxed);
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[cfg(unix)]
    #[test]
    fn apply_refuses_links() {
        use std::sync::atomic::AtomicUsize;
        let base = std::env::temp_dir().join(format!("fe_cmp_links_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (a, b, outside) = (base.join("a"), base.join("b"), base.join("outside"));
        for d in [&a, &b, &outside] {
            fs::create_dir_all(d).unwrap();
        }
        fs::create_dir_all(a.join("sub")).unwrap();
        fs::write(a.join("sub/x.txt"), "hi").unwrap();
        fs::write(a.join("real.txt"), "ok").unwrap();
        std::os::unix::fs::symlink("/etc/hostname", a.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(&outside, b.join("sub")).unwrap(); // target dir "sub" is a link out of the tree
        let cancel = AtomicBool::new(false);
        let rows = diff(&a, &b, &cancel);
        assert!(rows.iter().all(|r| r.rel != Path::new("link.txt")), "links are not listed");
        let done = AtomicUsize::new(0);
        let failed = apply(&rows, &a, &b, &done, &cancel);
        assert!(failed >= 1);
        assert!(!outside.join("x.txt").exists(), "nothing written through the link");
        assert!(b.join("real.txt").exists());
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn diff_and_copy() {
        let base = std::env::temp_dir().join(format!("fe_cmp_{}", std::process::id()));
        let (l, r) = (base.join("l"), base.join("r"));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(l.join("sub")).unwrap();
        fs::create_dir_all(&r).unwrap();
        fs::write(l.join("same.txt"), b"x").unwrap();
        fs::write(r.join("same.txt"), b"x").unwrap();
        fs::write(l.join("only_l.txt"), b"left").unwrap();
        fs::write(l.join("sub/deep.txt"), b"deep").unwrap();
        fs::write(r.join("only_r.txt"), b"right").unwrap();
        // same mtime window but different size
        fs::write(l.join("size.txt"), b"1234").unwrap();
        fs::write(r.join("size.txt"), b"12").unwrap();
        let t = fs::metadata(l.join("size.txt")).unwrap().modified().unwrap();
        fs::File::options().write(true).open(r.join("size.txt")).unwrap().set_modified(t).unwrap();
        let cancel = AtomicBool::new(false);
        let rows = diff(&l, &r, &cancel);
        let find = |n: &str| rows.iter().find(|x| x.rel == Path::new(n)).map(|x| x.kind);
        assert_eq!(find("only_l.txt"), Some(DiffKind::OnlyLeft));
        assert_eq!(find("only_r.txt"), Some(DiffKind::OnlyRight));
        assert_eq!(find("sub"), Some(DiffKind::OnlyLeft));
        assert_eq!(find("sub/deep.txt"), Some(DiffKind::OnlyLeft));
        assert_eq!(find("size.txt"), Some(DiffKind::SizeDiffers));
        assert_eq!(find("same.txt"), None);
        let todo: Vec<DiffRow> = copy_rows(&rows, true).into_iter().cloned().collect();
        assert_eq!(todo.len(), 3);
        let done = AtomicUsize::new(0);
        assert_eq!(apply(&todo, &l, &r, &done, &cancel), 0);
        assert_eq!(fs::read(r.join("sub/deep.txt")).unwrap(), b"deep");
        assert_eq!(done.load(Ordering::Relaxed), 3);
        let after = diff(&l, &r, &cancel);
        assert!(after.iter().all(|x| x.kind == DiffKind::OnlyRight || x.kind == DiffKind::SizeDiffers));
        let _ = fs::remove_dir_all(&base);
    }
}
