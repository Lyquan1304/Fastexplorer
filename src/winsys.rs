//! Platform layer. The real implementation talks to Win32; other platforms get
//! small fallbacks so the program still builds and can be tested on Linux.
//!
//! Build with `RUSTFLAGS="--cfg fe_wincheck"` on Linux to type-check the Win32 code.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
    Optical,
    Other,
}

#[derive(Clone, Debug)]
pub struct DriveInfo {
    pub path: PathBuf,
    pub label: String,
    pub kind: DriveKind,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KnownFolder {
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
}

pub use imp::*;

/// Accepts `\\server\share[\sub]` and WebDAV `http(s)://host/path` (needs the Windows WebClient
/// service). Rejects anything else, including drive-relative or empty names.
pub fn valid_remote(s: &str) -> bool {
    let s = s.trim();
    if s.len() > 400 || s.chars().any(|c| c.is_control()) {
        return false;
    }
    if let Some(rest) = s.strip_prefix("\\\\") {
        let mut it = rest.split('\\').filter(|x| !x.is_empty());
        return it.next().is_some() && it.next().is_some() && !rest.contains("\\\\");
    }
    let l = s.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://")) && s.len() > 9
}

/// Drive letters not currently in use (C..Z, A and B are skipped), `used` in upper case.
pub fn free_letters(used: &[char]) -> Vec<char> {
    ('C'..='Z').filter(|c| !used.contains(c)).collect()
}

/// Portable mode: a file named `portable.txt` next to the program makes settings, the log and
/// caches live in `data` beside it instead of %APPDATA%, so the folder can travel on a USB stick.
pub fn portable_dir_for(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    dir.join("portable.txt").is_file().then(|| dir.join("data"))
}

fn portable_dir() -> Option<PathBuf> {
    portable_dir_for(&std::env::current_exe().ok()?)
}

/// Message for the most common WNet error codes.
pub fn wnet_error(code: u32) -> String {
    let m = match code {
        53 | 67 => "Không tìm thấy máy chủ hoặc thư mục chia sẻ",
        85 => "Chữ ổ đĩa đã được dùng",
        86 | 1326 => "Sai tên người dùng hoặc mật khẩu",
        1203 | 1222 => "Không có nhà cung cấp mạng cho đường dẫn này",
        1219 => "Đã có kết nối khác tới máy chủ này bằng tài khoản khác - ngắt kết nối cũ trước",
        1205 | 2250 => "Ổ đĩa này không phải ổ mạng đang kết nối",
        2404 => "Ổ đĩa đang được dùng, hãy đóng các cửa sổ đang mở trên đó",
        5 => "Bị từ chối truy cập",
        _ => "Lỗi mạng",
    };
    format!("{m} (mã {code})")
}

/// What to change in the per-user shell registration.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellMode {
    /// add "Open with FastExplorer" to the folder context menus
    AddMenu,
    /// additionally make it the default action for folders and drives
    MakeDefault,
    /// remove everything this app added
    Remove,
}

/// One registry string under HKEY_CURRENT_USER: (key path, value name or default, data).
pub type RegEntry = (String, Option<String>, String);

pub const VERB: &str = "FastExplorer";

/// Entries written for `AddMenu` / `MakeDefault`. Pure, so it can be unit-tested anywhere.
pub fn shell_entries(exe: &str, mode: ShellMode) -> Vec<RegEntry> {
    let cmd = |arg: &str| format!("\"{exe}\" \"{arg}\"");
    let mut v: Vec<RegEntry> = Vec::new();
    if mode == ShellMode::Remove {
        return v;
    }
    for (base, arg) in [("Directory", "%1"), ("Directory\\Background", "%V"), ("Drive", "%1")] {
        let key = format!("Software\\Classes\\{base}\\shell\\{VERB}");
        v.push((key.clone(), None, "Mở bằng FastExplorer".into()));
        v.push((key.clone(), Some("Icon".into()), format!("\"{exe}\",0")));
        v.push((format!("{key}\\command"), None, cmd(arg)));
    }
    if mode == ShellMode::MakeDefault {
        v.push(("Software\\Classes\\Directory\\shell".into(), None, VERB.into()));
        v.push(("Software\\Classes\\Drive\\shell".into(), None, VERB.into()));
    }
    v
}

/// Keys deleted (recursively) by `Remove`, and values cleared.
pub fn shell_removals() -> (Vec<String>, Vec<String>) {
    let keys = ["Directory", "Directory\\Background", "Drive"].iter().map(|b| format!("Software\\Classes\\{b}\\shell\\{VERB}")).collect();
    let vals = ["Directory", "Drive"].iter().map(|b| format!("Software\\Classes\\{b}\\shell")).collect();
    (keys, vals)
}

#[cfg(any(windows, fe_wincheck))]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    use windows_sys::Win32::NetworkManagement::WNet::WNetGetConnectionW;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS};
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
    };
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    use windows_sys::Win32::UI::Shell::{
        DragQueryFileW, SHGetKnownFolderPath, ShellExecuteW, FOLDERID_Desktop,
        FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures,
        FOLDERID_Videos,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    /// True while Ctrl+V is physically held (egui-winit swallows Ctrl+V when the
    /// clipboard holds files rather than text, so we poll it ourselves).
    pub fn ctrl_v_down() -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        unsafe { (GetAsyncKeyState(0x11) as u16 & 0x8000 != 0) && (GetAsyncKeyState(0x56) as u16 & 0x8000 != 0) }
    }

    /// Cheap check (doesn't open the clipboard).
    pub fn clipboard_has_files() -> bool {
        unsafe { IsClipboardFormatAvailable(CF_HDROP) != 0 }
    }

    const CF_HDROP: u32 = 15;
    const DROPEFFECT_COPY: u32 = 1;
    const DROPEFFECT_MOVE: u32 = 2;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Don't show "There is no disk in the drive" style dialogs.
    pub fn init_process() {
        unsafe {
            SetErrorMode(SEM_FAILCRITICALERRORS);
        }
    }

    pub fn home_dir() -> Option<PathBuf> {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }

    pub fn config_dir() -> PathBuf {
        if let Some(d) = super::portable_dir() {
            return d;
        }
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("FastExplorer")
    }

    /// Bytes available to the current user on the volume that holds `p` (nearest existing folder).
    pub fn free_space(p: &Path) -> Option<u64> {
        let dir = p.ancestors().find(|a| a.is_dir())?;
        let w = wide(&dir.to_string_lossy());
        let (mut caller, mut total, mut free) = (0u64, 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut caller, &mut total, &mut free) };
        (ok != 0).then_some(caller)
    }


    /// Map `letter:` to a share via WNetAddConnection2. The password lives only in a buffer that
    /// is zeroed right after the call; it is never logged or stored.
    pub fn map_drive(letter: char, remote: &str, user: &str, password: &str, persistent: bool) -> Result<(), String> {
        use windows_sys::Win32::NetworkManagement::WNet::{WNetAddConnection2W, NETRESOURCEW, RESOURCETYPE_DISK};
        if !letter.is_ascii_alphabetic() || !valid_remote(remote) {
            return Err("Đường dẫn hoặc chữ ổ đĩa không hợp lệ".into());
        }
        let mut local = wide(&format!("{}:", letter.to_ascii_uppercase()));
        let mut rem = wide(remote.trim());
        let nr = NETRESOURCEW {
            dwScope: 0,
            dwType: RESOURCETYPE_DISK,
            dwDisplayType: 0,
            dwUsage: 0,
            lpLocalName: local.as_mut_ptr(),
            lpRemoteName: rem.as_mut_ptr(),
            lpComment: null_mut(),
            lpProvider: null_mut(),
        };
        let u = wide(user);
        let mut p = wide(password);
        let r = unsafe {
            WNetAddConnection2W(
                &nr,
                if password.is_empty() { null() } else { p.as_ptr() },
                if user.is_empty() { null() } else { u.as_ptr() },
                if persistent { 1 } else { 0 }, // CONNECT_UPDATE_PROFILE
            )
        };
        for c in p.iter_mut() {
            unsafe { std::ptr::write_volatile(c, 0) };
        }
        if r == 0 {
            Ok(())
        } else {
            Err(super::wnet_error(r))
        }
    }

    pub fn unmap_drive(letter: char, force: bool) -> Result<(), String> {
        use windows_sys::Win32::NetworkManagement::WNet::WNetCancelConnection2W;
        let name = wide(&format!("{}:", letter.to_ascii_uppercase()));
        let r = unsafe { WNetCancelConnection2W(name.as_ptr(), 1, if force { 1 } else { 0 }) };
        if r == 0 {
            Ok(())
        } else {
            Err(super::wnet_error(r))
        }
    }

    pub fn drives() -> Vec<DriveInfo> {
        let mask = unsafe { GetLogicalDrives() };
        let mut out = Vec::new();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = (b'A' + i as u8) as char;
            let root = format!("{letter}:\\");
            let w = wide(&root);
            let t = unsafe { GetDriveTypeW(w.as_ptr()) };
            let kind = match t {
                3 => DriveKind::Fixed,
                2 => DriveKind::Removable,
                4 => DriveKind::Network,
                5 => DriveKind::Optical,
                1 => continue, // no root dir
                _ => DriveKind::Other,
            };
            let mut label_buf = [0u16; 261];
            let ok = unsafe {
                GetVolumeInformationW(
                    w.as_ptr(),
                    label_buf.as_mut_ptr(),
                    label_buf.len() as u32,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    0,
                )
            };
            let mut label = if ok != 0 {
                let n = label_buf.iter().position(|&c| c == 0).unwrap_or(0);
                String::from_utf16_lossy(&label_buf[..n])
            } else {
                String::new()
            };
            if kind == DriveKind::Network {
                // mapped drive: show "share (\\server)" like Explorer does
                let local = wide(&format!("{letter}:"));
                let mut remote = [0u16; 520];
                let mut len = remote.len() as u32;
                let r = unsafe { WNetGetConnectionW(local.as_ptr(), remote.as_mut_ptr(), &mut len) };
                if r == 0 {
                    let n = remote.iter().position(|&c| c == 0).unwrap_or(0);
                    label = crate::util::unc_label(&String::from_utf16_lossy(&remote[..n]));
                }
            }
            let (mut caller, mut total, mut free) = (0u64, 0u64, 0u64);
            let ok2 = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut caller, &mut total, &mut free) };
            if ok2 == 0 {
                total = 0;
                free = 0;
            }
            out.push(DriveInfo { path: PathBuf::from(root), label, kind, total, free });
        }
        out
    }

    pub fn known_folder(which: KnownFolder) -> Option<PathBuf> {
        let id = match which {
            KnownFolder::Desktop => &FOLDERID_Desktop,
            KnownFolder::Documents => &FOLDERID_Documents,
            KnownFolder::Downloads => &FOLDERID_Downloads,
            KnownFolder::Pictures => &FOLDERID_Pictures,
            KnownFolder::Music => &FOLDERID_Music,
            KnownFolder::Videos => &FOLDERID_Videos,
        };
        let mut p: *mut u16 = null_mut();
        let hr = unsafe { SHGetKnownFolderPath(id, 0, null_mut(), &mut p) };
        if hr < 0 || p.is_null() {
            return None;
        }
        let s = unsafe {
            let mut n = 0usize;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            CoTaskMemFree(p as *const c_void);
            s
        };
        Some(PathBuf::from(s))
    }

    /// Local time of a unix timestamp (handles DST for that date).
    pub fn local_time(unix_secs: i64) -> (i32, u32, u32, u32, u32) {
        let ft100 = unix_secs.saturating_add(11_644_473_600);
        if ft100 >= 0 {
            let v = (ft100 as u64).saturating_mul(10_000_000);
            let ft = FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 };
            let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
            let mut loc: SYSTEMTIME = unsafe { std::mem::zeroed() };
            let ok = unsafe {
                FileTimeToSystemTime(&ft, &mut utc) != 0
                    && SystemTimeToTzSpecificLocalTime(null(), &utc, &mut loc) != 0
            };
            if ok {
                return (
                    loc.wYear as i32,
                    loc.wMonth as u32,
                    loc.wDay as u32,
                    loc.wHour as u32,
                    loc.wMinute as u32,
                );
            }
        }
        crate::util::utc_ymdhm(unix_secs)
    }

    fn shell_execute(verb: &str, file: &str, params: Option<&str>, dir: Option<&str>) -> bool {
        let v = wide(verb);
        let f = wide(file);
        let p = params.map(wide);
        let d = dir.map(wide);
        let r = unsafe {
            ShellExecuteW(
                null_mut(),
                v.as_ptr(),
                f.as_ptr(),
                p.as_ref().map_or(null(), |x| x.as_ptr()),
                d.as_ref().map_or(null(), |x| x.as_ptr()),
                SW_SHOWNORMAL,
            )
        };
        (r as usize) > 32
    }

    /// The classic Windows Properties dialog (Security tab with editable permissions, Previous versions, ...).
    pub fn shell_properties(path: &Path) -> bool {
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
        let file = wide(&path.to_string_lossy());
        let verb = wide("properties");
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = 0x0000_000C; // SEE_MASK_INVOKEIDLIST
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.nShow = SW_SHOWNORMAL;
            ShellExecuteExW(&mut info) != 0
        }
    }

    pub fn open_default(path: &Path) -> bool {
        let dir = path.parent().map(|p| p.to_string_lossy().into_owned());
        shell_execute("open", &path.to_string_lossy(), None, dir.as_deref())
    }

    /// Ask the shell to open a shortcut with files as parameters (Send-to fallback).
    pub fn open_shortcut_with(lnk: &Path, files: &[PathBuf]) -> bool {
        let params = files.iter().map(|f| format!("\"{}\"", f.to_string_lossy())).collect::<Vec<_>>().join(" ");
        if params.len() > 30_000 {
            return false;
        }
        shell_execute("open", &lnk.to_string_lossy(), Some(&params), None)
    }

    pub fn open_with(path: &Path) -> bool {
        shell_execute("openas", &path.to_string_lossy(), None, None)
    }

    fn to_w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Write / remove the per-user (HKCU) shell registration. Needs no administrator rights.
    pub fn shell_integration(mode: super::ShellMode) -> Result<(), String> {
        use windows_sys::Win32::System::Registry::*;
        let err = |what: &str, code: u32| format!("{what}: lỗi {code}");
        if mode == super::ShellMode::Remove {
            let (keys, vals) = super::shell_removals();
            // the default-verb value only counts as ours while it still names our verb
            for k in vals {
                let kw = to_w(&k);
                let mut hk: HKEY = std::ptr::null_mut();
                if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, kw.as_ptr(), 0, KEY_READ | KEY_WRITE, &mut hk) } == 0 {
                    let mut buf = [0u16; 64];
                    let mut len = (buf.len() * 2) as u32;
                    let rc = unsafe { RegQueryValueExW(hk, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), buf.as_mut_ptr() as *mut u8, &mut len) };
                    if rc == 0 {
                        let n = (len as usize / 2).min(buf.len());
                        let cur = String::from_utf16_lossy(&buf[..n]);
                        if cur.trim_end_matches('\0') == super::VERB {
                            unsafe { RegDeleteValueW(hk, std::ptr::null()) };
                        }
                    }
                    unsafe { RegCloseKey(hk) };
                }
            }
            for k in keys {
                let kw = to_w(&k);
                let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, kw.as_ptr()) };
                if rc != 0 && rc != 2 {
                    return Err(err(&k, rc));
                }
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        for (key, name, data) in super::shell_entries(&exe.to_string_lossy(), mode) {
            let kw = to_w(&key);
            let mut hk: HKEY = std::ptr::null_mut();
            let rc = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, kw.as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut hk, std::ptr::null_mut()) };
            if rc != 0 {
                return Err(err(&key, rc));
            }
            let nw = name.as_deref().map(to_w);
            let dw = to_w(&data);
            let rc = unsafe {
                RegSetValueExW(hk, nw.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), 0, REG_SZ, dw.as_ptr() as *const u8, (dw.len() * 2) as u32)
            };
            unsafe { RegCloseKey(hk) };
            if rc != 0 {
                return Err(err(&key, rc));
            }
        }
        Ok(())
    }

    /// Run a program elevated (UAC prompt).
    pub fn run_as_admin(path: &Path) -> bool {
        let dir = path.parent().map(|p| p.to_string_lossy().into_owned());
        shell_execute("runas", &path.to_string_lossy(), None, dir.as_deref())
    }

    pub fn open_terminal_admin(dir: &Path) -> bool {
        let d = dir.to_string_lossy().into_owned();
        let param = format!("-d \"{d}\"");
        if shell_execute("runas", "wt.exe", Some(&param), Some(&d)) {
            return true;
        }
        shell_execute("runas", "cmd.exe", Some(&format!("/k cd /d \"{d}\"")), Some(&d))
    }

    /// Command-line tool in `dir`: kind 0 = Windows Terminal (falls back to cmd), 1 = PowerShell, 2 = cmd.
    /// `admin` asks Windows for elevation (UAC prompt). Works from a folder path that contains `'` too.
    pub fn open_shell(dir: &Path, kind: u8, admin: bool) -> bool {
        let d = dir.to_string_lossy().into_owned();
        if d.contains('"') {
            return false;
        }
        let verb = if admin { "runas" } else { "open" };
        match kind {
            1 => {
                let ps = format!("-NoExit -Command \"Set-Location -LiteralPath '{}'\"", d.replace('\'', "''"));
                shell_execute(verb, "powershell.exe", Some(&ps), Some(&d))
            }
            2 => shell_execute(verb, "cmd.exe", Some(&format!("/k cd /d \"{d}\"")), Some(&d)),
            _ => {
                if shell_execute(verb, "wt.exe", Some(&format!("-d \"{d}\"")), Some(&d)) {
                    return true;
                }
                shell_execute(verb, "cmd.exe", Some(&format!("/k cd /d \"{d}\"")), Some(&d))
            }
        }
    }

    /// Start a program with a ready-made argument string (the caller quotes paths and rejects `"`).
    pub fn run_program(exe: &Path, args: &str, dir: Option<&Path>) -> bool {
        let d = dir.map(|d| d.to_string_lossy().into_owned());
        shell_execute("open", &exe.to_string_lossy(), if args.is_empty() { None } else { Some(args) }, d.as_deref())
    }

    pub fn open_terminal(dir: &Path) -> bool {
        let d = dir.to_string_lossy().into_owned();
        let param = format!("-d \"{d}\"");
        if shell_execute("open", "wt.exe", Some(&param), Some(&d)) {
            return true;
        }
        shell_execute("open", "cmd.exe", None, Some(&d))
    }

    /// The system "Safely Remove Hardware" dialog.
    pub fn safely_remove_dialog() -> bool {
        shell_execute("open", "rundll32.exe", Some("shell32.dll,Control_RunDLL hotplug.dll"), None)
    }

    /// Open the real Windows Explorer, optionally selecting a file.
    pub fn open_in_explorer(path: &Path, select: bool) -> bool {
        if select {
            let param = format!("/select,\"{}\"", path.to_string_lossy());
            shell_execute("open", "explorer.exe", Some(&param), None)
        } else {
            let param = format!("\"{}\"", path.to_string_lossy());
            shell_execute("open", "explorer.exe", Some(&param), None)
        }
    }

    struct Clip;
    impl Clip {
        fn open() -> Option<Clip> {
            for _ in 0..10 {
                if unsafe { OpenClipboard(null_mut()) } != 0 {
                    return Some(Clip);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            None
        }
    }
    impl Drop for Clip {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    unsafe fn alloc_global(bytes: &[u8]) -> *mut c_void {
        let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len());
        if h.is_null() {
            return null_mut();
        }
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        GlobalUnlock(h);
        h
    }

    /// Put files on the system clipboard (CF_HDROP + Preferred DropEffect),
    /// so Explorer and other apps can paste them.
    pub fn set_clipboard_files(paths: &[PathBuf], cut: bool) -> bool {
        // DROPFILES: pFiles(u32) pt.x(i32) pt.y(i32) fNC(i32) fWide(i32)
        let mut data: Vec<u8> = Vec::new();
        data.extend_from_slice(&20u32.to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes());
        data.extend_from_slice(&0i32.to_le_bytes());
        data.extend_from_slice(&1i32.to_le_bytes());
        for p in paths {
            for u in p.to_string_lossy().encode_utf16() {
                data.extend_from_slice(&u.to_le_bytes());
            }
            data.extend_from_slice(&0u16.to_le_bytes());
        }
        data.extend_from_slice(&0u16.to_le_bytes());

        let effect = if cut { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
        let Some(_clip) = Clip::open() else { return false };
        unsafe {
            EmptyClipboard();
            let h = alloc_global(&data);
            if h.is_null() {
                return false;
            }
            if SetClipboardData(CF_HDROP, h).is_null() {
                return false;
            }
            let fmt = RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr());
            if fmt != 0 {
                let h2 = alloc_global(&effect.to_le_bytes());
                if !h2.is_null() {
                    SetClipboardData(fmt, h2);
                }
            }
        }
        true
    }

    /// Read files from the system clipboard. Returns (paths, is_cut).
    pub fn get_clipboard_files() -> Option<(Vec<PathBuf>, bool)> {
        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP) == 0 {
                return None;
            }
        }
        let _clip = Clip::open()?;
        unsafe {
            let h = GetClipboardData(CF_HDROP);
            if h.is_null() {
                return None;
            }
            let count = DragQueryFileW(h, 0xFFFF_FFFF, null_mut(), 0);
            let mut paths = Vec::new();
            for i in 0..count {
                let len = DragQueryFileW(h, i, null_mut(), 0) as usize;
                let mut buf = vec![0u16; len + 1];
                let n = DragQueryFileW(h, i, buf.as_mut_ptr(), buf.len() as u32) as usize;
                paths.push(PathBuf::from(String::from_utf16_lossy(&buf[..n])));
            }
            let mut cut = false;
            let fmt = RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr());
            if fmt != 0 && IsClipboardFormatAvailable(fmt) != 0 {
                let h2 = GetClipboardData(fmt);
                if !h2.is_null() && GlobalSize(h2) >= 4 {
                    let p = GlobalLock(h2) as *const u8;
                    if !p.is_null() {
                        let v = u32::from_le_bytes([*p, *p.add(1), *p.add(2), *p.add(3)]);
                        cut = v & DROPEFFECT_MOVE != 0 && v & DROPEFFECT_COPY == 0;
                        GlobalUnlock(h2);
                    }
                }
            }
            if paths.is_empty() {
                None
            } else {
                Some((paths, cut))
            }
        }
    }
}

#[cfg(not(any(windows, fe_wincheck)))]
mod imp {
    use super::*;
    use std::process::Command;


    pub fn map_drive(_letter: char, _remote: &str, _user: &str, _password: &str, _persistent: bool) -> Result<(), String> {
        Err("Chỉ có trên Windows".into())
    }
    pub fn unmap_drive(_letter: char, _force: bool) -> Result<(), String> {
        Err("Chỉ có trên Windows".into())
    }
    pub fn init_process() {}
    pub fn ctrl_v_down() -> bool {
        false
    }
    pub fn clipboard_has_files() -> bool {
        false
    }

    pub fn home_dir() -> Option<PathBuf> {
        std::env::var_os("HOME").map(PathBuf::from)
    }

    pub fn config_dir() -> PathBuf {
        if let Some(d) = super::portable_dir() {
            return d;
        }
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("fastexplorer")
    }

    pub fn free_space(_p: &Path) -> Option<u64> {
        None
    }

    pub fn drives() -> Vec<DriveInfo> {
        vec![DriveInfo {
            path: PathBuf::from("/"),
            label: String::new(),
            kind: DriveKind::Fixed,
            total: 0,
            free: 0,
        }]
    }

    pub fn known_folder(which: KnownFolder) -> Option<PathBuf> {
        let name = match which {
            KnownFolder::Desktop => "Desktop",
            KnownFolder::Documents => "Documents",
            KnownFolder::Downloads => "Downloads",
            KnownFolder::Pictures => "Pictures",
            KnownFolder::Music => "Music",
            KnownFolder::Videos => "Videos",
        };
        home_dir().map(|h| h.join(name))
    }

    pub fn local_time(unix_secs: i64) -> (i32, u32, u32, u32, u32) {
        crate::util::utc_ymdhm(unix_secs)
    }

    pub fn open_default(path: &Path) -> bool {
        Command::new("xdg-open").arg(path).spawn().is_ok()
    }
    pub fn open_shortcut_with(_lnk: &Path, _files: &[PathBuf]) -> bool {
        false
    }
    pub fn open_with(path: &Path) -> bool {
        open_default(path)
    }
    pub fn open_terminal(_dir: &Path) -> bool {
        false
    }
    pub fn shell_properties(_path: &Path) -> bool {
        false
    }
    pub fn open_shell(_dir: &Path, _kind: u8, _admin: bool) -> bool {
        false
    }
    pub fn run_program(_exe: &Path, _args: &str, _dir: Option<&Path>) -> bool {
        false
    }
    pub fn shell_integration(_mode: super::ShellMode) -> Result<(), String> {
        Err("chỉ hỗ trợ trên Windows".into())
    }
    pub fn run_as_admin(_path: &Path) -> bool {
        false
    }
    pub fn open_terminal_admin(_dir: &Path) -> bool {
        false
    }
    pub fn open_in_explorer(path: &Path, _select: bool) -> bool {
        open_default(path)
    }
    pub fn safely_remove_dialog() -> bool {
        false
    }
    pub fn set_clipboard_files(_paths: &[PathBuf], _cut: bool) -> bool {
        false
    }
    pub fn get_clipboard_files() -> Option<(Vec<PathBuf>, bool)> {
        None
    }
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    #[test]
    fn entries_quote_the_exe_and_scope_to_hkcu_classes() {
        let e = shell_entries(r"C:\Program Files\FE\fastexplorer.exe", ShellMode::AddMenu);
        assert!(e.iter().all(|(k, _, _)| k.starts_with(r"Software\Classes\")));
        let cmd = e.iter().find(|(k, _, _)| k == r"Software\Classes\Directory\shell\FastExplorer\command").unwrap();
        assert_eq!(cmd.2, r#""C:\Program Files\FE\fastexplorer.exe" "%1""#);
        let bg = e.iter().find(|(k, _, _)| k.contains(r"Background\shell\FastExplorer\command")).unwrap();
        assert!(bg.2.ends_with(r#""%V""#));
        // AddMenu must not touch the default verb
        assert!(!e.iter().any(|(k, n, _)| k == r"Software\Classes\Directory\shell" && n.is_none()));
        let d = shell_entries("x.exe", ShellMode::MakeDefault);
        assert!(d.iter().any(|(k, n, v)| k == r"Software\Classes\Directory\shell" && n.is_none() && v == VERB));
        assert!(shell_entries("x.exe", ShellMode::Remove).is_empty());
        let (keys, vals) = shell_removals();
        assert_eq!(keys.len(), 3);
        assert_eq!(vals.len(), 2);
    }
}

#[cfg(test)]
mod net_tests {
    use super::*;

    #[test]
    fn remote_names() {
        assert!(valid_remote(r"\\nas\media"));
        assert!(valid_remote(r"\\192.168.1.5\share\sub"));
        assert!(valid_remote("https://dav.example.com/remote.php/webdav"));
        assert!(!valid_remote(r"\\nas"));
        assert!(!valid_remote(r"\\\\share"));
        assert!(!valid_remote(r"C:\x"));
        assert!(!valid_remote(""));
        assert!(!valid_remote("ftp://x/y"));
        assert!(!valid_remote("http://"));
        assert!(!valid_remote("\\\\a\\b\nc"));
    }

    #[test]
    fn portable_flag() {
        let d = std::env::temp_dir().join(format!("fe_portable_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("fastexplorer.exe");
        assert!(portable_dir_for(&exe).is_none());
        std::fs::write(d.join("portable.txt"), "").unwrap();
        assert_eq!(portable_dir_for(&exe), Some(d.join("data")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn letters() {
        let f = free_letters(&['C', 'D', 'Z']);
        assert!(!f.contains(&'C') && !f.contains(&'Z') && f.contains(&'E') && !f.contains(&'A'));
    }
}
