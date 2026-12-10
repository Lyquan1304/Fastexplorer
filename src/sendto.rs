//! "Send to" menu: entries come from the user's Windows SendTo folder.
//!
//! A shortcut is resolved without COM by reading the target path out of the .lnk's LinkInfo block
//! (bounds-checked). Targets that are folders receive a copy of the files, programs are started
//! with the files as arguments, and anything else (special shell folders, mail recipient...) falls
//! back to asking the shell to open the shortcut with the files as parameters.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Folder(PathBuf),
    Program(PathBuf),
    /// resolved by the shell: open the shortcut itself with the files as parameters
    Shell(PathBuf),
}

pub fn folder() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Microsoft").join("Windows").join("SendTo"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Entries of a SendTo folder (hidden files such as desktop.ini skipped), sorted by name, max 60.
pub fn list(dir: &Path) -> Vec<Item> {
    let mut v: Vec<Item> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            if file.eq_ignore_ascii_case("desktop.ini") || file.starts_with('.') {
                return None;
            }
            let path = e.path();
            let name = path.file_stem()?.to_string_lossy().into_owned();
            Some(Item { name, path })
        })
        .collect();
    v.sort_by_key(|i| i.name.to_lowercase());
    v.truncate(60);
    v
}

static CACHE: Mutex<Option<(Instant, Vec<Item>)>> = Mutex::new(None);

/// Cached listing of the real SendTo folder (refreshed every few seconds).
pub fn items() -> Vec<Item> {
    let Some(dir) = folder() else { return Vec::new() };
    let Ok(mut c) = CACHE.lock() else { return Vec::new() };
    if let Some((t, v)) = c.as_ref() {
        if t.elapsed() < Duration::from_secs(5) {
            return v.clone();
        }
    }
    let v = list(&dir);
    *c = Some((Instant::now(), v.clone()));
    v
}

fn u16_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize)
}

fn cstr_ansi(b: &[u8], o: usize) -> Option<String> {
    let tail = b.get(o..)?;
    let end = tail.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&tail[..end]).into_owned())
}

fn cstr_utf16(b: &[u8], o: usize) -> Option<String> {
    let tail = b.get(o..)?;
    let mut units = Vec::new();
    for ch in tail.chunks_exact(2) {
        let u = u16::from_le_bytes([ch[0], ch[1]]);
        if u == 0 {
            return Some(String::from_utf16_lossy(&units));
        }
        units.push(u);
        if units.len() > 4096 {
            return None;
        }
    }
    None
}

/// Local target path stored in a Windows shortcut (.lnk), if the shortcut has one.
pub fn lnk_target(b: &[u8]) -> Option<String> {
    if b.len() < 0x4C || u32_at(b, 0)? != 0x4C {
        return None;
    }
    let flags = u32_at(b, 0x14)?;
    let mut pos: usize = 0x4C;
    if flags & 1 != 0 {
        pos = pos.checked_add(2)?.checked_add(u16_at(b, pos)?)?;
    }
    if flags & 2 == 0 {
        return None;
    }
    let info = pos;
    let size = u32_at(b, info)?;
    let end = info.checked_add(size)?;
    let b = b.get(..end)?;
    let header = u32_at(b, info + 4)?;
    let info_flags = u32_at(b, info + 8)?;
    if info_flags & 1 == 0 {
        return None; // network-only target
    }
    let ansi_base = u32_at(b, info + 16)?;
    let ansi_suffix = u32_at(b, info + 24)?;
    let (base, suffix) = if header >= 0x24 {
        let ub = u32_at(b, info + 28)?;
        let us = u32_at(b, info + 32)?;
        match (ub != 0).then(|| cstr_utf16(b, info.checked_add(ub)?)).flatten() {
            Some(base) => (base, (us != 0).then(|| cstr_utf16(b, info + us)).flatten().unwrap_or_default()),
            None => (cstr_ansi(b, info.checked_add(ansi_base)?)?, cstr_ansi(b, info.checked_add(ansi_suffix)?).unwrap_or_default()),
        }
    } else {
        (cstr_ansi(b, info.checked_add(ansi_base)?)?, cstr_ansi(b, info.checked_add(ansi_suffix)?).unwrap_or_default())
    };
    let full = format!("{base}{suffix}");
    (!full.is_empty() && full.len() < 4096).then_some(full)
}

pub fn resolve(item: &Path) -> Target {
    if item.is_dir() {
        return Target::Folder(item.to_path_buf());
    }
    let is_lnk = item.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    if is_lnk {
        if let Some(t) = std::fs::metadata(item).ok().filter(|m| m.len() < (1 << 20)).and_then(|_| std::fs::read(item).ok()).and_then(|b| lnk_target(&b)) {
            let tp = PathBuf::from(&t);
            if tp.is_dir() {
                return Target::Folder(tp);
            }
            let runnable = tp.extension().is_some_and(|e| ["exe", "com"].iter().any(|x| e.eq_ignore_ascii_case(x)));
            if tp.is_file() && runnable {
                return Target::Program(tp);
            }
        }
    }
    Target::Shell(item.to_path_buf())
}

/// Reorder helpers for dragging tabs.
pub fn active_after_move(active: usize, from: usize, to: usize) -> usize {
    if active == from {
        to
    } else {
        let mut k = active;
        if from < k {
            k -= 1;
        }
        if to <= k {
            k += 1;
        }
        k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal .lnk with a LinkInfo block (ANSI base path + optional Unicode).
    fn lnk(base: &str, suffix: &str, unicode: bool, id_list: usize) -> Vec<u8> {
        let mut b = vec![0u8; 0x4C];
        b[0] = 0x4C;
        let mut flags = 2u32; // HasLinkInfo
        if id_list > 0 {
            flags |= 1;
        }
        b[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        if id_list > 0 {
            b.extend((id_list as u16).to_le_bytes());
            b.extend(vec![7u8; id_list]);
        }
        let header: u32 = if unicode { 0x24 } else { 0x1C };
        let mut data = Vec::new();
        let off_base = header;
        data.extend(base.as_bytes());
        data.push(0);
        let off_suffix = header + data.len() as u32;
        data.extend(suffix.as_bytes());
        data.push(0);
        let (mut ub, mut us) = (0u32, 0u32);
        if unicode {
            ub = header + data.len() as u32;
            for u in base.encode_utf16() {
                data.extend(u.to_le_bytes());
            }
            data.extend([0, 0]);
            us = header + data.len() as u32;
            for u in suffix.encode_utf16() {
                data.extend(u.to_le_bytes());
            }
            data.extend([0, 0]);
        }
        let size = header + data.len() as u32;
        let mut info = Vec::new();
        info.extend(size.to_le_bytes());
        info.extend(header.to_le_bytes());
        info.extend(1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        info.extend(0u32.to_le_bytes()); // volume id offset
        info.extend(off_base.to_le_bytes());
        info.extend(0u32.to_le_bytes()); // network
        info.extend(off_suffix.to_le_bytes());
        if unicode {
            info.extend(ub.to_le_bytes());
            info.extend(us.to_le_bytes());
        }
        info.extend(data);
        b.extend(info);
        b
    }

    #[test]
    fn parses_target() {
        assert_eq!(lnk_target(&lnk(r"C:\Windows\System32\", "notepad.exe", false, 0)).as_deref(), Some(r"C:\Windows\System32\notepad.exe"));
        assert_eq!(lnk_target(&lnk(r"D:\Dữ liệu\", "", true, 20)).as_deref(), Some(r"D:\Dữ liệu\"));
        assert_eq!(lnk_target(&lnk(r"E:\x", "", false, 33)).as_deref(), Some(r"E:\x"));
    }

    #[test]
    fn hostile_lnk_never_panics() {
        let good = lnk(r"C:\a\", "b.exe", true, 10);
        for n in 0..good.len() {
            let _ = lnk_target(&good[..n]);
        }
        for i in 0..good.len() {
            let mut m = good.clone();
            m[i] ^= 0xFF;
            let _ = lnk_target(&m);
            m[i] = 0xFF;
            let _ = lnk_target(&m);
        }
        assert!(lnk_target(&[]).is_none());
        assert!(lnk_target(&[0u8; 200]).is_none());
    }

    #[test]
    fn lists_and_resolves() {
        let d = std::env::temp_dir().join(format!("fe_sendto_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("target dir")).unwrap();
        std::fs::write(d.join("desktop.ini"), "x").unwrap();
        std::fs::write(d.join("Zeta.lnk"), lnk(d.join("target dir").to_str().unwrap(), "", true, 0)).unwrap();
        std::fs::write(d.join("alpha.mydocs"), "").unwrap();
        let l = list(&d);
        assert_eq!(l.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["alpha", "target dir", "Zeta"]);
        assert_eq!(resolve(&d.join("Zeta.lnk")), Target::Folder(d.join("target dir")));
        assert_eq!(resolve(&d.join("target dir")), Target::Folder(d.join("target dir")));
        assert!(matches!(resolve(&d.join("alpha.mydocs")), Target::Shell(_)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tab_move_keeps_active_tab() {
        // order [a b c d], active = c (2); drag a to the end
        let mut v = vec!['a', 'b', 'c', 'd'];
        let x = v.remove(0);
        v.insert(3, x);
        assert_eq!(v[active_after_move(2, 0, 3)], 'c');
        for (from, to, act) in [(0usize, 3usize, 0usize), (3, 0, 3), (1, 2, 2), (2, 1, 1), (1, 3, 3), (3, 1, 0)] {
            let mut v = vec!['a', 'b', 'c', 'd'];
            let name = v[act];
            let x = v.remove(from);
            v.insert(to, x);
            assert_eq!(v[active_after_move(act, from, to)], name, "from {from} to {to} active {act}");
        }
    }
}
