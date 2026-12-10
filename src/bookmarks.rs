//! Named bookmarks and saved tab groups (workspaces): plain list editing, kept free of UI code so it can be tested.
use crate::config::{Bookmark, Workspace};

pub const MAX_BOOKMARKS: usize = 100;
pub const MAX_WORKSPACES: usize = 30;
pub const MAX_WS_TABS: usize = 30;
pub const MAX_NAME: usize = 80;

/// Trim, drop control characters, cap the length. `None` when nothing is left.
pub fn clean_name(s: &str) -> Option<String> {
    let n: String = s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(MAX_NAME).collect();
    let n = n.trim().to_string();
    (!n.is_empty()).then_some(n)
}

fn same_path(a: &str, b: &str) -> bool {
    a.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(b.trim_end_matches(['\\', '/']))
}

pub fn index_of(list: &[Bookmark], path: &str) -> Option<usize> {
    list.iter().position(|b| same_path(&b.path, path))
}

/// Add a bookmark; false when the path is already there, empty, or the list is full.
pub fn add(list: &mut Vec<Bookmark>, name: &str, path: &str) -> bool {
    if path.trim().is_empty() || list.len() >= MAX_BOOKMARKS || index_of(list, path).is_some() {
        return false;
    }
    let Some(name) = clean_name(name) else { return false };
    list.push(Bookmark { name, path: path.to_string() });
    true
}

pub fn rename(list: &mut [Bookmark], i: usize, name: &str) -> bool {
    match (list.get_mut(i), clean_name(name)) {
        (Some(b), Some(n)) => {
            b.name = n;
            true
        }
        _ => false,
    }
}

pub fn remove(list: &mut Vec<Bookmark>, i: usize) -> bool {
    if i < list.len() {
        list.remove(i);
        true
    } else {
        false
    }
}

/// Save (or replace, same name ignoring case) a tab group. Empty paths are dropped; false if nothing to save.
pub fn save_workspace(list: &mut Vec<Workspace>, name: &str, tabs: &[String]) -> bool {
    let Some(name) = clean_name(name) else { return false };
    let tabs: Vec<String> = tabs.iter().filter(|t| !t.trim().is_empty()).take(MAX_WS_TABS).cloned().collect();
    if tabs.is_empty() {
        return false;
    }
    if let Some(w) = list.iter_mut().find(|w| w.name.eq_ignore_ascii_case(&name)) {
        w.tabs = tabs;
        return true;
    }
    if list.len() >= MAX_WORKSPACES {
        return false;
    }
    list.push(Workspace { name, tabs });
    true
}

/// Keep stored lists within their limits (a hand-edited config must not slow the UI down).
pub fn sanitize(bm: &mut Vec<Bookmark>, ws: &mut Vec<Workspace>) {
    bm.retain(|b| !b.path.trim().is_empty());
    bm.truncate(MAX_BOOKMARKS);
    for b in bm.iter_mut() {
        b.name = clean_name(&b.name).unwrap_or_else(|| b.path.chars().take(MAX_NAME).collect());
    }
    ws.retain(|w| !w.tabs.is_empty());
    ws.truncate(MAX_WORKSPACES);
    for w in ws.iter_mut() {
        w.name = clean_name(&w.name).unwrap_or_else(|| "?".into());
        w.tabs.truncate(MAX_WS_TABS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_add_rename_remove() {
        let mut l = Vec::new();
        assert!(add(&mut l, "  Work \n", "C:\\Work"));
        assert_eq!(l[0].name, "Work");
        assert!(!add(&mut l, "again", "c:\\work\\"), "same folder, case and trailing slash ignored");
        assert!(!add(&mut l, "   ", "D:\\x"), "empty name");
        assert!(!add(&mut l, "x", ""), "empty path");
        assert!(add(&mut l, "Photos", "D:\\Photos"));
        assert_eq!(index_of(&l, "D:\\PHOTOS"), Some(1));
        assert!(rename(&mut l, 1, "Pics"));
        assert!(!rename(&mut l, 9, "x") && !rename(&mut l, 0, "\t"));
        assert_eq!(l[1].name, "Pics");
        assert!(remove(&mut l, 0) && !remove(&mut l, 5));
        assert_eq!(l.len(), 1);
    }

    #[test]
    fn bookmark_cap_and_long_names() {
        let mut l = Vec::new();
        for i in 0..MAX_BOOKMARKS {
            assert!(add(&mut l, "n", &format!("C:\\{i}")));
        }
        assert!(!add(&mut l, "n", "C:\\extra"));
        assert_eq!(clean_name(&"a".repeat(500)).unwrap().chars().count(), MAX_NAME);
    }

    #[test]
    fn workspaces_replace_by_name() {
        let mut w = Vec::new();
        let tabs = vec!["C:\\a".to_string(), "".to_string(), "D:\\b".to_string()];
        assert!(save_workspace(&mut w, "Project X", &tabs));
        assert_eq!(w[0].tabs, vec!["C:\\a", "D:\\b"]);
        assert!(save_workspace(&mut w, "project x", &["E:\\c".to_string()]));
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].tabs, vec!["E:\\c"]);
        assert!(!save_workspace(&mut w, "empty", &[]));
        assert!(!save_workspace(&mut w, "", &tabs));
        let many: Vec<String> = (0..100).map(|i| format!("C:\\{i}")).collect();
        save_workspace(&mut w, "big", &many);
        assert_eq!(w[1].tabs.len(), MAX_WS_TABS);
    }

    #[test]
    fn sanitize_limits_hand_edited_config() {
        let mut bm: Vec<Bookmark> = (0..300).map(|i| Bookmark { name: "\u{7}".into(), path: format!("C:\\{i}") }).collect();
        bm.push(Bookmark { name: "x".into(), path: "  ".into() });
        let mut ws: Vec<Workspace> = (0..90).map(|i| Workspace { name: format!("w{i}"), tabs: vec!["C:\\a".into(); 80] }).collect();
        ws.push(Workspace { name: "empty".into(), tabs: vec![] });
        sanitize(&mut bm, &mut ws);
        assert_eq!(bm.len(), MAX_BOOKMARKS);
        assert!(bm.iter().all(|b| !b.name.is_empty() && !b.name.chars().any(|c| c.is_control())));
        assert_eq!(ws.len(), MAX_WORKSPACES);
        assert!(ws.iter().all(|w| w.tabs.len() == MAX_WS_TABS));
    }
}
