//! Folder sizes for the list view: computed one at a time on a background thread, cached,
//! and dropped when the user leaves the folder. Symlinks / junctions are never followed.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

pub static ENABLED: AtomicBool = AtomicBool::new(false);
/// true while the active tab browses inside an archive (no real folders to measure)
pub static SUSPEND: AtomicBool = AtomicBool::new(false);
const MAX_CACHE: usize = 20_000;

struct Shared {
    /// None = being computed, Some = final size
    map: HashMap<PathBuf, Option<u64>>,
    focus: PathBuf,
    tx: Option<Sender<(PathBuf, egui::Context)>>,
}

fn shared() -> &'static Mutex<Shared> {
    static S: OnceLock<Mutex<Shared>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Shared { map: HashMap::new(), focus: PathBuf::new(), tx: None }))
}

/// Total size of the files below `p` (not following links). `None` if `keep_going` turned false.
pub fn dir_size(p: &Path, keep_going: &dyn Fn() -> bool) -> Option<u64> {
    let mut stack = vec![p.to_path_buf()];
    let mut total = 0u64;
    let mut n = 0u32;
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(crate::util::long(&d)) else { continue };
        for e in rd.flatten() {
            let Ok(md) = fs::symlink_metadata(e.path()) else { continue };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if md.file_attributes() & 0x400 != 0 {
                        continue; // junction / reparse point
                    }
                }
                stack.push(e.path());
            } else {
                total = total.saturating_add(md.len());
            }
            n += 1;
            if n % 2048 == 0 && !keep_going() {
                return None;
            }
        }
    }
    Some(total)
}

/// Set the folder currently shown; requests for other folders are abandoned and the cache is reset on change.
pub fn set_focus(dir: &Path) {
    let mut s = shared().lock().unwrap();
    if s.focus != dir {
        s.focus = dir.to_path_buf();
        s.map.retain(|_, v| v.is_some()); // keep finished sizes, forget half-done ones
        if s.map.len() > MAX_CACHE {
            s.map.clear();
        }
    }
}

/// Forget every cached size (after a manual refresh).
pub fn clear() {
    shared().lock().unwrap().map.clear();
}

/// Size of folder `p` if known; asks the worker to compute it when not requested yet.
pub fn get(p: &Path, ctx: &egui::Context) -> Option<u64> {
    let mut s = shared().lock().unwrap();
    if let Some(v) = s.map.get(p) {
        return *v;
    }
    s.map.insert(p.to_path_buf(), None);
    if s.tx.is_none() {
        let (tx, rx) = channel::<(PathBuf, egui::Context)>();
        s.tx = Some(tx);
        std::thread::spawn(move || {
            while let Ok((path, ctx)) = rx.recv() {
                let wanted = |path: &PathBuf| shared().lock().unwrap().focus == path.parent().unwrap_or(Path::new("")) && ENABLED.load(Ordering::Relaxed);
                if !wanted(&path) {
                    shared().lock().unwrap().map.remove(&path);
                    continue;
                }
                let r = dir_size(&path, &|| wanted(&path));
                let mut s = shared().lock().unwrap();
                match r {
                    Some(sz) => {
                        s.map.insert(path, Some(sz));
                    }
                    None => {
                        s.map.remove(&path);
                    }
                }
                drop(s);
                ctx.request_repaint();
            }
        });
    }
    if let Some(tx) = &s.tx {
        let _ = tx.send((p.to_path_buf(), ctx.clone()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_nested_files_and_can_abort() {
        let d = std::env::temp_dir().join(format!("fe_fsize_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("x"), vec![0u8; 100]).unwrap();
        fs::write(d.join("a/y"), vec![0u8; 200]).unwrap();
        fs::write(d.join("a/b/z"), vec![0u8; 300]).unwrap();
        assert_eq!(dir_size(&d, &|| true), Some(600));
        assert_eq!(dir_size(&d.join("missing"), &|| true), Some(0));
        // abort: many entries so the periodic check runs
        let big = d.join("big");
        fs::create_dir(&big).unwrap();
        for i in 0..2100 {
            fs::write(big.join(format!("f{i}")), b"1").unwrap();
        }
        assert_eq!(dir_size(&big, &|| false), None);
        assert_eq!(dir_size(&big, &|| true), Some(2100));
        fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed() {
        let d = std::env::temp_dir().join(format!("fe_fsize_l_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("real")).unwrap();
        fs::write(d.join("real/f"), vec![0u8; 50]).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("loop")).unwrap();
        std::os::unix::fs::symlink(&d, d.join("real/up")).unwrap();
        assert_eq!(dir_size(&d, &|| true), Some(50));
        fs::remove_dir_all(&d).unwrap();
    }
}
