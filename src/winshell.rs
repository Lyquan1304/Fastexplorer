//! Windows shell integration: real icons / thumbnails, the native context menu
//! (7-Zip, Git, "Send to", ...), drag-out to other applications and the
//! acrylic "glass" window effect.
//!
//! Everything here is Windows-only; other platforms get inert fallbacks so the
//! rest of the program builds and can be tested. Type-check the real code from
//! Linux with `RUSTFLAGS="--cfg fe_wincheck" cargo check`.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuResult {
    /// nothing chosen / failed
    None,
    /// the shell ran the command itself
    Invoked,
    /// user picked "Rename" - the app should start inline rename
    Rename,
    /// user picked "Delete" - the app should recycle with progress
    Delete,
}

/// One entry of the Windows context menu that comes from other programs (7-Zip, Bitdefender, Mp3tag...).
#[derive(Clone, Debug, PartialEq)]
pub struct ShellEntry {
    /// command id to pass to `shell_invoke` (meaningless when `header`)
    pub id: u32,
    pub label: String,
    /// 0 = top level, 1 = inside a submenu
    pub depth: u8,
    /// a submenu title (its children follow)
    pub header: bool,
}

/// Entries the app already offers itself or that every file has; hidden from the "other programs" list.
pub fn is_native_entry(label: &str, verb: &str) -> bool {
    const VERBS: &[&str] = &["open", "opennew", "cut", "copy", "paste", "delete", "rename", "properties", "link", "pintohome", "pintostartscreen", "print", "play", "edit", "explore", "find", "runas", "opencontaining", "cast", "sendto", "openas", "pastelink", "undelete", "format", "eject"];
    if VERBS.contains(&verb) {
        return true;
    }
    const LABELS: &[&str] = &[
        "open", "cut", "copy", "paste", "delete", "rename", "properties", "send to", "open with", "create shortcut", "share", "give access to", "restore previous versions", "pin to start", "pin to quick access", "unpin from quick access", "scan with microsoft defender", "include in library", "copy as path", "print", "edit", "play", "show more options", "open in terminal", "open in new window", "open in new tab", "compress to zip file", "rotate right", "rotate left", "set as desktop background", "preview", "cast to device", "troubleshoot compatibility", "customize this folder", "add to favorites", "mở", "cắt", "sao chép", "dán", "xóa", "đổi tên", "thuộc tính", "gửi tới", "mở bằng", "tạo lối tắt", "chia sẻ", "cấp quyền truy nhập cho", "cấp quyền truy cập cho", "khôi phục phiên bản trước", "ghim vào start", "ghim vào truy cập nhanh", "in", "chỉnh sửa", "phát", "hiển thị thêm tùy chọn",
    ];
    let l = label.to_lowercase();
    LABELS.contains(&l.as_str())
}

pub use imp::*;

#[cfg(any(windows, fe_wincheck))]
mod imp {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU32, Ordering};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS,
    };
    use windows_sys::Win32::System::Com::CoInitializeEx;
    use windows_sys::Win32::System::Ole::{DoDragDrop, OleInitialize};
    use windows_sys::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows_sys::Win32::UI::Shell::{
        DefSubclassProc, ILFindLastID, ILFree, SHBindToParent, SHCreateDataObject, SHCreateItemFromParsingName,
        SHParseDisplayName, SetWindowSubclass, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreatePopupMenu, DestroyMenu, TrackPopupMenuEx, HMENU, WM_DRAWITEM, WM_INITMENUPOPUP, WM_MEASUREITEM,
        WM_MENUCHAR,
    };

    type HRES = i32;

    const fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> GUID {
        GUID { data1: d1, data2: d2, data3: d3, data4: d4 }
    }
    const IID_UNKNOWN: GUID = guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_SHELL_FOLDER: GUID = guid(0x000214E6, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_CONTEXT_MENU: GUID = guid(0x000214E4, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_CONTEXT_MENU2: GUID = guid(0x000214F4, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_CONTEXT_MENU3: GUID = guid(0xBCFCE0A0, 0xEC17, 0x11D0, [0x8D, 0x10, 0x00, 0xA0, 0xC9, 0x0F, 0x27, 0x19]);
    const IID_IMAGE_FACTORY: GUID = guid(0xBCC18B79, 0xBA16, 0x442F, [0x80, 0xC4, 0x8A, 0x59, 0xC3, 0x0C, 0x46, 0x3B]);
    const IID_DATA_OBJECT: GUID = guid(0x0000010E, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_DROP_SOURCE: GUID = guid(0x00000121, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);

    fn same(a: &GUID, b: &GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    // ---- minimal COM vtables (only the slots we call; the rest are placeholders)
    #[repr(C)]
    struct UnkVtbl {
        qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRES,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }
    #[repr(C)]
    struct ImgFactoryVtbl {
        base: UnkVtbl,
        get_image: unsafe extern "system" fn(*mut c_void, SIZE, u32, *mut *mut c_void) -> HRES,
    }
    #[repr(C)]
    struct FolderVtbl {
        base: UnkVtbl,
        parse_display_name: usize,
        enum_objects: usize,
        bind_to_object:
            unsafe extern "system" fn(*mut c_void, *const ITEMIDLIST, *mut c_void, *const GUID, *mut *mut c_void) -> HRES,
        bind_to_storage: usize,
        compare_ids: usize,
        create_view_object: unsafe extern "system" fn(*mut c_void, HWND, *const GUID, *mut *mut c_void) -> HRES,
        get_attributes_of: usize,
        get_ui_object_of: unsafe extern "system" fn(
            *mut c_void,
            HWND,
            u32,
            *const *const ITEMIDLIST,
            *const GUID,
            *mut u32,
            *mut *mut c_void,
        ) -> HRES,
    }
    #[repr(C)]
    struct CmVtbl {
        base: UnkVtbl,
        query_context_menu: unsafe extern "system" fn(*mut c_void, HMENU, u32, u32, u32, u32) -> HRES,
        invoke_command: unsafe extern "system" fn(*mut c_void, *const CMINVOKECOMMANDINFO) -> HRES,
        get_command_string: unsafe extern "system" fn(*mut c_void, usize, u32, *mut u32, *mut u8, u32) -> HRES,
    }
    #[repr(C)]
    struct Cm2Vtbl {
        base: CmVtbl,
        handle_menu_msg: unsafe extern "system" fn(*mut c_void, u32, WPARAM, LPARAM) -> HRES,
    }
    #[repr(C)]
    struct Cm3Vtbl {
        base: Cm2Vtbl,
        handle_menu_msg2: unsafe extern "system" fn(*mut c_void, u32, WPARAM, LPARAM, *mut LRESULT) -> HRES,
    }

    /// Owned COM interface pointer.
    struct Com(*mut c_void);
    impl Com {
        unsafe fn vt<T>(&self) -> &T {
            &**(self.0 as *const *const T)
        }
        fn query(&self, iid: &GUID) -> Option<Com> {
            let mut out: *mut c_void = null_mut();
            let hr = unsafe { (self.vt::<UnkVtbl>().qi)(self.0, iid, &mut out) };
            if hr >= 0 && !out.is_null() {
                Some(Com(out))
            } else {
                None
            }
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe {
                (self.vt::<UnkVtbl>().release)(self.0);
            }
        }
    }

    pub fn com_init() {
        unsafe {
            // COINIT_APARTMENTTHREADED = 2
            CoInitializeEx(null(), 2);
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    // ------------------------------------------------------------ icons / thumbnails

    /// Icon or thumbnail of a file as straight RGBA, `px` pixels on the long side.
    pub fn shell_image(path: &Path, px: i32, thumb: bool) -> Option<(usize, usize, Vec<u8>)> {
        unsafe {
            let w = wide(&path.to_string_lossy());
            let mut raw: *mut c_void = null_mut();
            if SHCreateItemFromParsingName(w.as_ptr(), null_mut(), &IID_IMAGE_FACTORY, &mut raw) < 0 || raw.is_null() {
                return None;
            }
            let factory = Com(raw);
            // SIIGBF_BIGGERSIZEOK = 1, SIIGBF_ICONONLY = 4
            let flags: u32 = if thumb { 1 } else { 1 | 4 };
            let mut hbmp: *mut c_void = null_mut();
            let hr = (factory.vt::<ImgFactoryVtbl>().get_image)(factory.0, SIZE { cx: px, cy: px }, flags, &mut hbmp);
            if hr < 0 || hbmp.is_null() {
                return None;
            }
            let mut bm: BITMAP = std::mem::zeroed();
            let got = GetObjectW(hbmp, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut BITMAP as *mut c_void);
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                DeleteObject(hbmp);
                return None;
            }
            let (wd, ht) = (bm.bmWidth, bm.bmHeight);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: wd,
                biHeight: -ht, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let mut buf = vec![0u8; (wd * ht * 4) as usize];
            let hdc = GetDC(null_mut());
            let lines = GetDIBits(hdc, hbmp, 0, ht as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
            ReleaseDC(null_mut(), hdc);
            DeleteObject(hbmp);
            if lines == 0 {
                return None;
            }
            // BGRA (premultiplied) -> RGBA (straight)
            for p in buf.chunks_exact_mut(4) {
                let (b, g, r, a) = (p[0], p[1], p[2], p[3]);
                if a > 0 && a < 255 {
                    let up = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                    p[0] = up(r);
                    p[1] = up(g);
                    p[2] = up(b);
                } else {
                    p[0] = r;
                    p[1] = g;
                    p[2] = b;
                }
            }
            Some((wd as usize, ht as usize, buf))
        }
    }

    // ------------------------------------------------------------ PIDL helpers

    struct Pidl(*mut ITEMIDLIST);
    impl Drop for Pidl {
        fn drop(&mut self) {
            unsafe { ILFree(self.0) }
        }
    }

    fn parse_pidl(p: &Path) -> Option<Pidl> {
        unsafe {
            let w = wide(&p.to_string_lossy());
            let mut pidl: *mut ITEMIDLIST = null_mut();
            let hr = SHParseDisplayName(w.as_ptr(), null_mut(), &mut pidl, 0, null_mut());
            if hr < 0 || pidl.is_null() {
                None
            } else {
                Some(Pidl(pidl))
            }
        }
    }

    /// Parent folder + absolute PIDLs of items that share that parent.
    struct Items {
        folder: Com,
        pidls: Vec<Pidl>,
    }

    impl Items {
        fn new(paths: &[PathBuf]) -> Option<Items> {
            let pidls: Vec<Pidl> = paths.iter().filter_map(|p| parse_pidl(p)).collect();
            if pidls.is_empty() {
                return None;
            }
            let mut raw: *mut c_void = null_mut();
            let mut last: *mut ITEMIDLIST = null_mut();
            let hr = unsafe { SHBindToParent(pidls[0].0, &IID_SHELL_FOLDER, &mut raw, &mut last) };
            if hr < 0 || raw.is_null() {
                return None;
            }
            Some(Items { folder: Com(raw), pidls })
        }
        fn children(&self) -> Vec<*const ITEMIDLIST> {
            self.pidls.iter().map(|p| unsafe { ILFindLastID(p.0) as *const ITEMIDLIST }).collect()
        }
    }

    // ------------------------------------------------------------ shell context menu

    thread_local! {
        static ACTIVE: RefCell<Option<(Option<Com>, Option<Com>)>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if matches!(msg, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
            let handled = ACTIVE.with(|a| {
                let a = a.borrow();
                if let Some((cm2, cm3)) = a.as_ref() {
                    if let Some(c3) = cm3 {
                        let mut res: LRESULT = 0;
                        if (c3.vt::<Cm3Vtbl>().handle_menu_msg2)(c3.0, msg, wp, lp, &mut res) >= 0 {
                            return Some(res);
                        }
                    } else if let Some(c2) = cm2 {
                        if (c2.vt::<Cm2Vtbl>().handle_menu_msg)(c2.0, msg, wp, lp) >= 0 {
                            return Some(0);
                        }
                    }
                }
                None
            });
            if let Some(r) = handled {
                return r;
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }

    fn run_menu(hwnd: isize, cm: Com, at: (i32, i32), shift: bool) -> MenuResult {
        unsafe {
            let hwnd = hwnd as HWND;
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return MenuResult::None;
            }
            // CMF_NORMAL = 0, CMF_EXTENDEDVERBS = 0x100
            let flags: u32 = if shift { 0x100 } else { 0 };
            let v = cm.vt::<CmVtbl>();
            if (v.query_context_menu)(cm.0, hmenu, 0, 1, 0x7FFF, flags) < 0 {
                DestroyMenu(hmenu);
                return MenuResult::None;
            }
            ACTIVE.with(|a| *a.borrow_mut() = Some((cm.query(&IID_CONTEXT_MENU2), cm.query(&IID_CONTEXT_MENU3))));
            SetWindowSubclass(hwnd, Some(subclass_proc), 0xFE01, 0);
            // TPM_RIGHTBUTTON = 2, TPM_RETURNCMD = 0x100
            let cmd = TrackPopupMenuEx(hmenu, 0x102, at.0, at.1, hwnd, null()) as u32;
            ACTIVE.with(|a| *a.borrow_mut() = None);
            let mut result = MenuResult::None;
            if cmd > 0 {
                let id = cmd - 1;
                // GCS_VERBW = 4: intercept the verbs the app handles better itself
                let mut buf = [0u16; 64];
                let verb = if (v.get_command_string)(cm.0, id as usize, 4, null_mut(), buf.as_mut_ptr() as *mut u8, buf.len() as u32) >= 0 {
                    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                    String::from_utf16_lossy(&buf[..n]).to_lowercase()
                } else {
                    String::new()
                };
                result = match verb.as_str() {
                    "rename" => MenuResult::Rename,
                    "delete" => MenuResult::Delete,
                    _ => {
                        let mut info: CMINVOKECOMMANDINFOEX = std::mem::zeroed();
                        info.cbSize = std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32;
                        // CMIC_MASK_UNICODE = 0x4000, CMIC_MASK_PTINVOKE = 0x20000000
                        info.fMask = 0x4000 | 0x2000_0000;
                        info.hwnd = hwnd;
                        info.lpVerb = id as usize as *const u8;
                        info.lpVerbW = id as usize as *const u16;
                        info.nShow = 1; // SW_SHOWNORMAL
                        info.ptInvoke = POINT { x: at.0, y: at.1 };
                        if (v.invoke_command)(cm.0, &info as *const CMINVOKECOMMANDINFOEX as *const CMINVOKECOMMANDINFO) >= 0 {
                            MenuResult::Invoked
                        } else {
                            MenuResult::None
                        }
                    }
                };
            }
            DestroyMenu(hmenu);
            result
        }
    }

    /// Windows' own context menu for files/folders that share a parent folder.
    pub fn shell_menu(hwnd: isize, paths: &[PathBuf], at: (i32, i32), shift: bool) -> MenuResult {
        let Some(items) = Items::new(paths) else { return MenuResult::None };
        let children = items.children();
        let mut raw: *mut c_void = null_mut();
        let hr = unsafe {
            (items.folder.vt::<FolderVtbl>().get_ui_object_of)(
                items.folder.0,
                hwnd as HWND,
                children.len() as u32,
                children.as_ptr(),
                &IID_CONTEXT_MENU,
                null_mut(),
                &mut raw,
            )
        };
        if hr < 0 || raw.is_null() {
            return MenuResult::None;
        }
        run_menu(hwnd, Com(raw), at, shift)
    }

    /// Windows' menu for the empty area of a folder (New, View, ...).
    pub fn shell_background_menu(hwnd: isize, folder: &Path, at: (i32, i32), shift: bool) -> MenuResult {
        let Some(items) = Items::new(&[folder.to_path_buf()]) else { return MenuResult::None };
        let children = items.children();
        unsafe {
            let mut sub: *mut c_void = null_mut();
            let hr = (items.folder.vt::<FolderVtbl>().bind_to_object)(
                items.folder.0,
                children[0],
                null_mut(),
                &IID_SHELL_FOLDER,
                &mut sub,
            );
            if hr < 0 || sub.is_null() {
                return MenuResult::None;
            }
            let sub = Com(sub);
            let mut raw: *mut c_void = null_mut();
            let hr = (sub.vt::<FolderVtbl>().create_view_object)(sub.0, hwnd as HWND, &IID_CONTEXT_MENU, &mut raw);
            if hr < 0 || raw.is_null() {
                return MenuResult::None;
            }
            run_menu(hwnd, Com(raw), at, shift)
        }
    }


    // ------------------------------------------------------------ entries added by other programs

    fn open_cm(hwnd: isize, items: &Items) -> Option<Com> {
        let children = items.children();
        let mut raw: *mut c_void = null_mut();
        let hr = unsafe {
            (items.folder.vt::<FolderVtbl>().get_ui_object_of)(items.folder.0, hwnd as HWND, children.len() as u32, children.as_ptr(), &IID_CONTEXT_MENU, null_mut(), &mut raw)
        };
        (hr >= 0 && !raw.is_null()).then(|| Com(raw))
    }

    fn clean_label(s: &str) -> String {
        let s = s.split('\t').next().unwrap_or("");
        s.replace('&', "").trim().trim_end_matches('\u{2026}').trim_end_matches("...").trim().to_string()
    }

    /// Items that other installed programs add to the Windows context menu of `paths`
    /// (7-Zip, Bitdefender, Malwarebytes, Mp3tag, Notepad++ ...), one submenu level deep.
    /// Nothing is shown or run; use `shell_invoke` with an entry's id.
    pub fn shell_entries(hwnd: isize, paths: &[PathBuf]) -> Vec<ShellEntry> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemInfoW, MENUITEMINFOW};
        let mut out: Vec<ShellEntry> = Vec::new();
        let Some(items) = Items::new(paths) else { return out };
        let Some(cm) = open_cm(hwnd, &items) else { return out };
        unsafe {
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return out;
            }
            let v = cm.vt::<CmVtbl>();
            if (v.query_context_menu)(cm.0, hmenu, 0, 1, 0x7FFF, 0) < 0 {
                DestroyMenu(hmenu);
                return out;
            }
            let cm2 = cm.query(&IID_CONTEXT_MENU2);
            let verb_of = |id: u32| -> String {
                let mut buf = [0u16; 64];
                if id >= 1 && (v.get_command_string)(cm.0, (id - 1) as usize, 4, null_mut(), buf.as_mut_ptr() as *mut u8, buf.len() as u32) >= 0 {
                    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                    String::from_utf16_lossy(&buf[..n]).to_lowercase()
                } else {
                    String::new()
                }
            };
            // (label, id, submenu, disabled-or-separator) of item `pos`
            let read = |menu: HMENU, pos: u32| -> Option<(String, u32, HMENU, bool)> {
                let mut buf = [0u16; 256];
                let mut mi: MENUITEMINFOW = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MENUITEMINFOW>() as u32;
                // MIIM_STATE 1 | MIIM_ID 2 | MIIM_SUBMENU 4 | MIIM_STRING 0x40 | MIIM_FTYPE 0x100
                mi.fMask = 0x1 | 0x2 | 0x4 | 0x40 | 0x100;
                mi.dwTypeData = buf.as_mut_ptr();
                mi.cch = buf.len() as u32 - 1;
                if GetMenuItemInfoW(menu, pos, 1, &mut mi) == 0 {
                    return None;
                }
                let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                let label = clean_label(&String::from_utf16_lossy(&buf[..n]));
                let skip = mi.fType & 0x800 != 0 || mi.fState & 0x3 != 0 || label.is_empty(); // separator / disabled / owner-drawn
                Some((label, mi.wID, mi.hSubMenu, skip))
            };
            let n = GetMenuItemCount(hmenu).clamp(0, 200) as u32;
            for pos in 0..n {
                if out.len() >= 80 {
                    break;
                }
                let Some((label, id, sub, skip)) = read(hmenu, pos) else { continue };
                if skip {
                    continue;
                }
                if !sub.is_null() {
                    if is_native_entry(&label, "") {
                        continue;
                    }
                    if let Some(c2) = &cm2 {
                        (c2.vt::<Cm2Vtbl>().handle_menu_msg)(c2.0, 0x117, sub as WPARAM, pos as LPARAM); // WM_INITMENUPOPUP
                    }
                    let mut kids = Vec::new();
                    for k in 0..GetMenuItemCount(sub).clamp(0, 60) as u32 {
                        if let Some((kl, kid, ksub, kskip)) = read(sub, k) {
                            if !kskip && ksub.is_null() && !is_native_entry(&kl, &verb_of(kid)) {
                                kids.push(ShellEntry { id: kid, label: kl, depth: 1, header: false });
                            }
                        }
                    }
                    if !kids.is_empty() {
                        out.push(ShellEntry { id: 0, label, depth: 0, header: true });
                        out.extend(kids);
                    }
                } else if !is_native_entry(&label, &verb_of(id)) {
                    out.push(ShellEntry { id, label, depth: 0, header: false });
                }
            }
            DestroyMenu(hmenu);
        }
        out
    }

    /// Run entry `id` (from `shell_entries`) on `paths`. Returns true when the shell accepted the command.
    pub fn shell_invoke(hwnd: isize, paths: &[PathBuf], id: u32) -> bool {
        let Some(items) = Items::new(paths) else { return false };
        let Some(cm) = open_cm(hwnd, &items) else { return false };
        unsafe {
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return false;
            }
            let v = cm.vt::<CmVtbl>();
            let mut ok = false;
            if id >= 1 && (v.query_context_menu)(cm.0, hmenu, 0, 1, 0x7FFF, 0) >= 0 {
                let cmd = id - 1;
                let mut info: CMINVOKECOMMANDINFOEX = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32;
                info.fMask = 0x4000; // CMIC_MASK_UNICODE
                info.hwnd = hwnd as HWND;
                info.lpVerb = cmd as usize as *const u8;
                info.lpVerbW = cmd as usize as *const u16;
                info.nShow = 1;
                ok = (v.invoke_command)(cm.0, &info as *const CMINVOKECOMMANDINFOEX as *const CMINVOKECOMMANDINFO) >= 0;
            }
            DestroyMenu(hmenu);
            ok
        }
    }

    // ------------------------------------------------------------ drag out (OLE)

    #[repr(C)]
    struct DropSourceVtbl {
        base: UnkVtbl,
        query_continue_drag: unsafe extern "system" fn(*mut c_void, i32, u32) -> HRES,
        give_feedback: unsafe extern "system" fn(*mut c_void, u32) -> HRES,
    }
    #[repr(C)]
    struct DropSource {
        vtbl: *const DropSourceVtbl,
        refs: AtomicU32,
    }

    unsafe extern "system" fn ds_qi(this: *mut c_void, riid: *const GUID, out: *mut *mut c_void) -> HRES {
        let r = &*riid;
        if same(r, &IID_UNKNOWN) || same(r, &IID_DROP_SOURCE) {
            *out = this;
            ds_add_ref(this);
            0
        } else {
            *out = null_mut();
            0x8000_4002u32 as i32 // E_NOINTERFACE
        }
    }
    unsafe extern "system" fn ds_add_ref(this: *mut c_void) -> u32 {
        (*(this as *const DropSource)).refs.fetch_add(1, Ordering::Relaxed) + 1
    }
    unsafe extern "system" fn ds_release(this: *mut c_void) -> u32 {
        // the object lives on the caller's stack; never freed here
        (*(this as *const DropSource)).refs.fetch_sub(1, Ordering::Relaxed).saturating_sub(1)
    }
    unsafe extern "system" fn ds_query_continue(_this: *mut c_void, escape: i32, keys: u32) -> HRES {
        if escape != 0 {
            0x0004_0101 // DRAGDROP_S_CANCEL
        } else if keys & 1 == 0 {
            0x0004_0100 // DRAGDROP_S_DROP
        } else {
            0 // S_OK
        }
    }
    unsafe extern "system" fn ds_feedback(_this: *mut c_void, _effect: u32) -> HRES {
        0x0004_0102 // DRAGDROP_S_USEDEFAULTCURSORS
    }

    static DROP_VTBL: DropSourceVtbl = DropSourceVtbl {
        base: UnkVtbl { qi: ds_qi, add_ref: ds_add_ref, release: ds_release },
        query_continue_drag: ds_query_continue,
        give_feedback: ds_feedback,
    };

    /// Start a native drag of files to other applications. Blocks until the drop
    /// finished; returns true when the target accepted (copy/move/link).
    pub fn drag_out(paths: &[PathBuf]) -> bool {
        let Some(items) = Items::new(paths) else { return false };
        let Some(parent) = paths[0].parent().and_then(parse_pidl) else { return false };
        let children = items.children();
        unsafe {
            OleInitialize(null());
            let mut data: *mut c_void = null_mut();
            let hr = SHCreateDataObject(
                parent.0 as *const ITEMIDLIST,
                children.len() as u32,
                children.as_ptr(),
                null_mut(),
                &IID_DATA_OBJECT,
                &mut data,
            );
            if hr < 0 || data.is_null() {
                return false;
            }
            let data = Com(data);
            let mut src = DropSource { vtbl: &DROP_VTBL, refs: AtomicU32::new(1) };
            let mut effect: u32 = 0;
            // DROPEFFECT_COPY | MOVE | LINK = 1 | 2 | 4
            let hr = DoDragDrop(data.0, &mut src as *mut DropSource as *mut c_void, 7, &mut effect);
            hr == 0x0004_0100 && effect != 0
        }
    }

    // ------------------------------------------------------------ cursor / glass

    pub fn cursor_pos() -> (i32, i32) {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut p = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut p);
        }
        (p.x, p.y)
    }

    pub fn release_capture() {
        unsafe {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        }
    }

    /// The app draws its own title row, so the window must have no native caption. If the system added one
    /// (a second title bar with min / max / close, and mouse positions that no longer match what is drawn),
    /// remove the caption bits and tell Windows to recompute the frame. Returns true when something changed.
    pub fn ensure_frameless(hwnd: isize) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION, WS_SYSMENU,
        };
        let h = hwnd as HWND;
        unsafe {
            let style = GetWindowLongPtrW(h, GWL_STYLE);
            let cap = WS_CAPTION as isize;
            if style & cap != cap {
                return false;
            }
            SetWindowLongPtrW(h, GWL_STYLE, style & !(cap | WS_SYSMENU as isize));
            SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            true
        }
    }

    /// Acrylic / blur-behind for a transparent window. Returns true on success.
    pub fn enable_glass(hwnd: isize, dark: bool) -> bool {
        use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        use windows_sys::Win32::UI::Controls::MARGINS;
        let h = hwnd as HWND;
        let set = |attr: u32, v: i32| -> i32 {
            unsafe { DwmSetWindowAttribute(h, attr, &v as *const i32 as *const c_void, 4) }
        };
        set(20, dark as i32); // DWMWA_USE_IMMERSIVE_DARK_MODE
        set(33, 2); // DWMWA_WINDOW_CORNER_PREFERENCE = round
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        unsafe {
            DwmExtendFrameIntoClientArea(h, &m);
        }
        // Windows 11 22H2+: system backdrop = acrylic (3)
        if set(38, 3) >= 0 {
            return true;
        }
        // Windows 10: undocumented SetWindowCompositionAttribute
        #[repr(C)]
        struct AccentPolicy {
            state: u32,
            flags: u32,
            color: u32,
            anim: u32,
        }
        #[repr(C)]
        struct CompAttr {
            attr: u32,
            data: *mut c_void,
            size: usize,
        }
        type SetWca = unsafe extern "system" fn(HWND, *mut CompAttr) -> i32;
        unsafe {
            let user32 = wide("user32.dll");
            let module = GetModuleHandleW(user32.as_ptr());
            if module.is_null() {
                return false;
            }
            let Some(f) = GetProcAddress(module, b"SetWindowCompositionAttribute\0".as_ptr()) else {
                return false;
            };
            let f: SetWca = std::mem::transmute(f);
            // ABGR tint; low alpha keeps the blur visible
            let tint: u32 = if dark { 0x66_20_1C_1C } else { 0x66_F4_F2_F2 };
            let mut policy = AccentPolicy { state: 3, flags: 0, color: tint, anim: 0 };
            let mut data = CompAttr {
                attr: 19,
                data: &mut policy as *mut AccentPolicy as *mut c_void,
                size: std::mem::size_of::<AccentPolicy>(),
            };
            f(h, &mut data) != 0
        }
    }
}

#[cfg(not(any(windows, fe_wincheck)))]
mod imp {
    use super::*;

    pub fn com_init() {}
    pub fn shell_image(_path: &Path, _px: i32, _thumb: bool) -> Option<(usize, usize, Vec<u8>)> {
        None
    }
    pub fn shell_menu(_hwnd: isize, _paths: &[PathBuf], _at: (i32, i32), _shift: bool) -> MenuResult {
        MenuResult::None
    }
    pub fn shell_background_menu(_hwnd: isize, _folder: &Path, _at: (i32, i32), _shift: bool) -> MenuResult {
        MenuResult::None
    }
    pub fn shell_entries(_hwnd: isize, _paths: &[PathBuf]) -> Vec<ShellEntry> {
        Vec::new()
    }
    pub fn shell_invoke(_hwnd: isize, _paths: &[PathBuf], _id: u32) -> bool {
        false
    }
    pub fn drag_out(_paths: &[PathBuf]) -> bool {
        false
    }
    pub fn cursor_pos() -> (i32, i32) {
        (0, 0)
    }
    pub fn release_capture() {}
    pub fn enable_glass(_hwnd: isize, _dark: bool) -> bool {
        false
    }
    pub fn ensure_frameless(_hwnd: isize) -> bool {
        false
    }
}
