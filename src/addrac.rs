//! Path auto-complete for the address bar and sub-folder lists for breadcrumb drop-downs.
//! Only folder names are read (symlinks are not followed); network roots are never listed.

use std::path::{Path, PathBuf};

/// Splits what the user typed into ("parent part including the last separator", "prefix").
/// None when nothing sensible can be listed (no separator, or a bare network server name).
pub fn split_typed(text: &str) -> Option<(String, String)> {
    let t = text.trim_start();
    let idx = t.rfind(['\\', '/'])?;
    let (parent, prefix) = t.split_at(idx + 1);
    if parent.starts_with("\\\\") || parent.starts_with("//") {
        // \\server\ or \\server\share\ : need at least server + share to avoid slow network scans
        let seps = parent.chars().filter(|c| *c == '\\' || *c == '/').count();
        if seps < 4 {
            return None;
        }
    }
    if prefix.contains(['*', '?', '"', '<', '>', '|']) {
        return None;
    }
    Some((parent.trim_matches('"').to_string(), prefix.to_string()))
}

/// Folder names inside `dir`, sorted case-insensitively, at most `max` of them.
pub fn list_dirs(dir: &Path, max: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten().take(max.saturating_mul(10).max(100)) {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                v.push(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    v.sort_by_key(|s| s.to_lowercase());
    v.truncate(max);
    v
}

/// Names starting with `prefix` (case-insensitive); an exact single match yields nothing.
pub fn filter(dirs: &[String], prefix: &str, max: usize) -> Vec<String> {
    let p = prefix.to_lowercase();
    let v: Vec<String> = dirs.iter().filter(|d| d.to_lowercase().starts_with(&p)).take(max).cloned().collect();
    if v.len() == 1 && v[0].eq_ignore_ascii_case(prefix) {
        return Vec::new();
    }
    v
}

/// The directory to list for a "parent part" typed by the user.
pub fn parent_dir(parent: &str) -> PathBuf {
    PathBuf::from(crate::util::expand_input(parent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split() {
        assert_eq!(split_typed("C:\\Users\\Jo"), Some(("C:\\Users\\".into(), "Jo".into())));
        assert_eq!(split_typed("C:\\"), Some(("C:\\".into(), "".into())));
        assert_eq!(split_typed("/home/a/b"), Some(("/home/a/".into(), "b".into())));
        assert_eq!(split_typed("Docu"), None);
        assert_eq!(split_typed("\\\\server\\sh"), None);
        assert!(split_typed("\\\\server\\share\\a").is_some());
        assert_eq!(split_typed("C:\\a*"), None);
    }

    #[test]
    fn filtering() {
        let d: Vec<String> = ["Alpha", "alps", "Beta"].iter().map(|s| s.to_string()).collect();
        assert_eq!(filter(&d, "al", 8), vec!["Alpha", "alps"]);
        assert_eq!(filter(&d, "", 2).len(), 2);
        assert!(filter(&d, "beta", 8).is_empty());
    }
}
