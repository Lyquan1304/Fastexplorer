//! NTFS file index: enumerate every file of a volume through the USN/MFT interface
//! (`FSCTL_ENUM_USN_DATA`) once, then answer name searches from memory in milliseconds.
//!
//! Opening a volume needs administrator rights; without them `build` returns an error and the
//! normal folder walk is used. The index is a snapshot (changes after it was built are not
//! seen until it is rebuilt); every hit is re-checked on disk before it is shown.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Debug)]
struct Rec {
    parent: u64,
    name: String,
}

/// NTFS keeps the root directory in MFT record 5.
const ROOT_FRN: u64 = 5;

pub struct Index {
    drive: char,
    recs: HashMap<u64, Rec>,
}

impl Index {
    pub fn from_records(drive: char, it: impl IntoIterator<Item = (u64, u64, String)>) -> Index {
        let recs = it
            .into_iter()
            .map(|(frn, parent, name)| (frn, Rec { parent, name }))
            .collect();
        Index { drive: drive.to_ascii_uppercase(), recs }
    }

    pub fn len(&self) -> usize {
        self.recs.len()
    }

    pub fn drive(&self) -> char {
        self.drive
    }

    /// Full path of a record; `None` for orphans / loops (deleted parents).
    pub fn path_of(&self, frn: u64) -> Option<PathBuf> {
        let mut parts: Vec<&str> = Vec::new();
        let mut cur = frn;
        for _ in 0..512 {
            if cur == ROOT_FRN && !parts.is_empty() {
                    let mut s = format!("{}:\\", self.drive);
                    for (i, p) in parts.iter().rev().enumerate() {
                        if i > 0 {
                            s.push('\\');
                        }
                        s.push_str(p);
                    }
                    return Some(PathBuf::from(s));
            }
            // a parent that is missing and is not the root = deleted directory: no valid path
            let r = self.recs.get(&cur)?;
            parts.push(&r.name);
            cur = r.parent;
        }
        None
    }

    /// Records whose lowercase name satisfies `pred`, as full paths below `root` (None = whole
    /// volume), at most `limit`.
    pub fn find(&self, root: Option<&Path>, limit: usize, pred: impl Fn(&str) -> bool) -> Vec<PathBuf> {
        let prefix = root.map(|r| {
            let mut s = r.to_string_lossy().to_lowercase().replace('/', "\\");
            while s.ends_with('\\') {
                s.pop();
            }
            s
        });
        let mut out = Vec::new();
        for (&frn, r) in &self.recs {
            if !pred(&r.name.to_lowercase()) {
                continue;
            }
            let Some(p) = self.path_of(frn) else { continue };
            if let Some(pre) = &prefix {
                let lp = p.to_string_lossy().to_lowercase();
                // inside `root` (or root itself is a drive root: "c:")
                if !(lp.starts_with(pre.as_str()) && lp.as_bytes().get(pre.len()) == Some(&b'\\')) {
                    continue;
                }
            }
            out.push(p);
            if out.len() >= limit {
                break;
            }
        }
        out
    }
}

// ------------------------------------------------------------------ global cache

fn cache() -> &'static Mutex<HashMap<char, Arc<Index>>> {
    static C: OnceLock<Mutex<HashMap<char, Arc<Index>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `C` for paths like `C:\x`; `None` for UNC and relative paths.
pub fn drive_of(p: &Path) -> Option<char> {
    let b = p.to_str()?.as_bytes();
    (b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic()).then(|| (b[0] as char).to_ascii_uppercase())
}

pub fn index_for(p: &Path) -> Option<Arc<Index>> {
    cache().lock().ok()?.get(&drive_of(p)?).cloned()
}

pub fn indexed_drives() -> Vec<(char, usize)> {
    let mut v: Vec<_> = cache().lock().map(|c| c.iter().map(|(d, i)| (*d, i.len())).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Read the whole volume and keep the index for later searches. Returns the record count.
pub fn build(drive: char) -> Result<usize, String> {
    let ix = win::read_volume(drive.to_ascii_uppercase())?;
    let n = ix.len();
    cache().lock().map_err(|_| "khoá bị hỏng".to_string())?.insert(ix.drive, Arc::new(ix));
    Ok(n)
}

pub fn forget(drive: char) {
    if let Ok(mut c) = cache().lock() {
        c.remove(&drive.to_ascii_uppercase());
    }
}

// ------------------------------------------------------------------ Windows reader

#[cfg(any(windows, fe_wincheck))]
mod win {
    use super::Index;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const FSCTL_ENUM_USN_DATA: u32 = 0x0009_00B3;
    const GENERIC_READ: u32 = 0x8000_0000;
    const ERROR_HANDLE_EOF: u32 = 38;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_INVALID_FUNCTION: u32 = 1;

    #[repr(C)]
    struct EnumData {
        start_frn: u64,
        low_usn: i64,
        high_usn: i64,
    }

    pub fn read_volume(drive: char) -> Result<Index, String> {
        let path: Vec<u16> = format!("\\\\.\\{drive}:").encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: plain Win32 calls; the handle is closed on every path below.
        unsafe {
            let h = CreateFileW(path.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, 0, null_mut());
            if h == INVALID_HANDLE_VALUE {
                return Err(match GetLastError() {
                    ERROR_ACCESS_DENIED => "cần chạy FastExplorer với quyền Quản trị để đọc chỉ mục NTFS".to_string(),
                    e => format!("không mở được ổ {drive}: (mã lỗi {e})"),
                });
            }
            let mut input = EnumData { start_frn: 0, low_usn: 0, high_usn: i64::MAX };
            let mut buf = vec![0u8; 1 << 20];
            let mut recs: Vec<(u64, u64, String)> = Vec::new();
            let result = loop {
                let mut got = 0u32;
                let ok = DeviceIoControl(
                    h,
                    FSCTL_ENUM_USN_DATA,
                    &mut input as *mut EnumData as *const _,
                    std::mem::size_of::<EnumData>() as u32,
                    buf.as_mut_ptr() as *mut _,
                    buf.len() as u32,
                    &mut got,
                    null_mut(),
                );
                if ok == 0 {
                    break match GetLastError() {
                        ERROR_HANDLE_EOF => Ok(()),
                        ERROR_INVALID_FUNCTION => Err(format!("ổ {drive}: không phải NTFS")),
                        e => Err(format!("đọc MFT thất bại (mã lỗi {e})")),
                    };
                }
                let got = got as usize;
                if got < 8 {
                    break Ok(());
                }
                input.start_frn = u64::from_le_bytes(buf[..8].try_into().unwrap());
                let mut off = 8usize;
                while off + 60 <= got {
                    let len = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap()) as usize;
                    if len < 60 || off + len > got {
                        break;
                    }
                    let major = u16::from_le_bytes(buf[off + 4..off + 6].try_into().unwrap());
                    if major == 2 {
                        let frn = u64::from_le_bytes(buf[off + 8..off + 16].try_into().unwrap());
                        let parent = u64::from_le_bytes(buf[off + 16..off + 24].try_into().unwrap());
                        let nlen = u16::from_le_bytes(buf[off + 56..off + 58].try_into().unwrap()) as usize;
                        let noff = u16::from_le_bytes(buf[off + 58..off + 60].try_into().unwrap()) as usize;
                        if noff + nlen <= len && nlen % 2 == 0 {
                            let u: Vec<u16> = buf[off + noff..off + noff + nlen].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                            // the low 48 bits identify the file; the top 16 are a sequence number
                            recs.push((frn & 0x0000_FFFF_FFFF_FFFF, parent & 0x0000_FFFF_FFFF_FFFF, String::from_utf16_lossy(&u)));
                        }
                    }
                    off += len;
                }
            };
            CloseHandle(h);
            result.map(|_| Index::from_records(drive, recs))
        }
    }
}

#[cfg(not(any(windows, fe_wincheck)))]
mod win {
    use super::Index;
    pub fn read_volume(_drive: char) -> Result<Index, String> {
        Err("chỉ mục NTFS chỉ có trên Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Index {
        // 5 = root dir (not enumerated), 10 = Users, 11 = Users\Bob, 12 = Bob\Report.docx, 13 = Windows
        Index::from_records(
            'c',
            vec![
                (10, 5, "Users".to_string()),
                (11, 10, "Bob".to_string()),
                (12, 11, "Report.docx".to_string()),
                (13, 5, "Windows".to_string()),
                (14, 99, "orphan.txt".to_string()), // parent 99 was deleted: no path
            ],
        )
    }

    #[test]
    fn paths() {
        let ix = sample();
        assert_eq!(ix.path_of(12).unwrap(), PathBuf::from("C:\\Users\\Bob\\Report.docx"));
        assert_eq!(ix.path_of(13).unwrap(), PathBuf::from("C:\\Windows"));
        assert!(ix.path_of(1234).is_none());
    }

    #[test]
    fn loops_do_not_hang() {
        let ix = Index::from_records('d', vec![(1, 2, "a".to_string()), (2, 1, "b".to_string())]);
        assert!(ix.path_of(1).is_none());
    }

    #[test]
    fn finds_under_root() {
        let ix = sample();
        let all = ix.find(None, 100, |n| n.contains("report"));
        assert_eq!(all, vec![PathBuf::from("C:\\Users\\Bob\\Report.docx")]);
        let under = ix.find(Some(Path::new("C:\\Users")), 100, |_| true);
        assert_eq!(under.len(), 2); // Bob and Report.docx (not Users itself, not Windows)
        assert!(ix.find(Some(Path::new("c:\\user")), 100, |_| true).is_empty()); // prefix must end at a separator
        assert_eq!(ix.find(Some(Path::new("C:\\")), 100, |_| true).len(), 4); // orphan excluded
        assert!(ix.path_of(14).is_none());
        assert_eq!(ix.find(None, 2, |_| true).len(), 2);
    }

    #[test]
    fn drive_letters() {
        assert_eq!(drive_of(Path::new("c:\\x")), Some('C'));
        assert_eq!(drive_of(Path::new("\\\\srv\\share")), None);
        assert_eq!(drive_of(Path::new("rel")), None);
    }
}
