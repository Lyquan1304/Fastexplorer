//! Folder tree helpers for the sidebar.
use std::path::{Path, PathBuf};

/// Sub-folders of `dir`, sorted naturally; hidden / system folders only when `show_hidden`.
/// Capped so a folder with a million children cannot freeze the UI.
pub fn subdirs(dir: &Path, show_hidden: bool) -> Vec<PathBuf> {
    const CAP: usize = 3000;
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(String, PathBuf)> = Vec::new();
    for de in rd.flatten().take(CAP * 4) {
        let Ok(ft) = de.file_type() else { continue };
        // junctions / symlinks are shown but not followed automatically by `is_dir` on the entry
        if !ft.is_dir() {
            continue;
        }
        let name = de.file_name().to_string_lossy().into_owned();
        if !show_hidden {
            if let Ok(md) = de.metadata() {
                if crate::fsx::entry_hidden(&md, &name) {
                    continue;
                }
            }
        }
        v.push((name, de.path()));
        if v.len() >= CAP {
            break;
        }
    }
    v.sort_by(|a, b| crate::util::natural_cmp(&a.0, &b.0));
    v.into_iter().map(|(_, p)| p).collect()
}

/// Every ancestor of `cur` (excluding `cur` itself), outermost first.
pub fn ancestors_of(cur: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = cur.ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()).map(|a| a.to_path_buf()).collect();
    v.reverse();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_folders_sorted() {
        let base = std::env::temp_dir().join(format!("fe_tree_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for d in ["b10", "b2", "a", ".hid"] {
            std::fs::create_dir_all(base.join(d)).unwrap();
        }
        std::fs::write(base.join("file.txt"), "x").unwrap();
        // on Windows "hidden" is the HIDDEN attribute, not a leading dot
        #[cfg(windows)]
        assert!(std::process::Command::new("attrib").arg("+h").arg(base.join(".hid")).status().unwrap().success());
        let names = |v: Vec<PathBuf>| v.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(subdirs(&base, false)), ["a", "b2", "b10"]);
        assert_eq!(names(subdirs(&base, true)).len(), 4);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn ancestors_outermost_first() {
        let a = ancestors_of(Path::new("/x/y/z"));
        assert_eq!(a.last().unwrap(), Path::new("/x/y"));
        assert_eq!(a[a.len() - 2], Path::new("/x"));
    }
}
