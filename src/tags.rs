//! Colour tags for files and folders. Stored in the config (path -> colour index) and
//! mirrored in a process-wide map so background searches can filter by tag.
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// (query name, Vietnamese, English) for colours 1..=7.
pub const NAMES: [(&str, &str, &str); 7] = [
    ("red", "Đỏ", "Red"),
    ("orange", "Cam", "Orange"),
    ("yellow", "Vàng", "Yellow"),
    ("green", "Xanh lá", "Green"),
    ("blue", "Xanh dương", "Blue"),
    ("purple", "Tím", "Purple"),
    ("gray", "Xám", "Gray"),
];

pub fn rgb(idx: u8) -> [u8; 3] {
    match idx {
        1 => [255, 69, 58],
        2 => [255, 159, 10],
        3 => [255, 214, 10],
        4 => [48, 209, 88],
        5 => [10, 132, 255],
        6 => [191, 90, 242],
        _ => [152, 152, 157],
    }
}

/// Colour index for a query value like "red"; 0 = any tag ("any"), 255 = untagged ("none").
pub fn parse(name: &str) -> Option<u8> {
    match name {
        "any" => Some(0),
        "none" => Some(255),
        _ => NAMES.iter().position(|n| n.0 == name).map(|i| i as u8 + 1),
    }
}

fn map() -> &'static Mutex<HashMap<String, u8>> {
    static M: OnceLock<Mutex<HashMap<String, u8>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

pub fn load(from: &HashMap<String, u8>) {
    let mut m = map().lock().unwrap();
    m.clear();
    for (k, v) in from {
        m.insert(if cfg!(windows) { k.to_lowercase() } else { k.clone() }, *v);
    }
}

pub fn get(p: &Path) -> u8 {
    let m = map().lock().unwrap();
    if m.is_empty() {
        return 0;
    }
    m.get(&key(p)).copied().unwrap_or(0)
}

/// Set (or with 0 clear) the tag; returns the key to persist.
pub fn set(p: &Path, idx: u8) -> String {
    let k = key(p);
    let mut m = map().lock().unwrap();
    if idx == 0 {
        m.remove(&k);
    } else {
        m.insert(k.clone(), idx);
    }
    k
}

/// Carry a tag over when an item is renamed or moved. Returns (old key, new key, colour) if one moved.
pub fn moved(old: &Path, new: &Path) -> Option<(String, String, u8)> {
    let (ko, kn) = (key(old), key(new));
    let mut m = map().lock().unwrap();
    let v = m.remove(&ko)?;
    m.insert(kn.clone(), v);
    Some((ko, kn, v))
}

/// Does an entry with colour `have` satisfy the query selector `want` (see `parse`)?
pub fn satisfies(have: u8, want: u8) -> bool {
    match want {
        0 => have != 0,
        255 => have == 0,
        w => have == w,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors() {
        assert_eq!(parse("red"), Some(1));
        assert_eq!(parse("gray"), Some(7));
        assert_eq!(parse("any"), Some(0));
        assert_eq!(parse("pink"), None);
        assert!(satisfies(3, 0));
        assert!(!satisfies(0, 0));
        assert!(satisfies(0, 255));
        assert!(satisfies(4, 4));
        assert!(!satisfies(4, 5));
    }

    #[test]
    fn move_and_clear() {
        let a = Path::new("/tmp/fe_tag_test_a");
        let b = Path::new("/tmp/fe_tag_test_b");
        set(a, 5);
        assert_eq!(get(a), 5);
        assert!(moved(a, b).is_some());
        assert_eq!(get(a), 0);
        assert_eq!(get(b), 5);
        set(b, 0);
        assert_eq!(get(b), 0);
    }
}
