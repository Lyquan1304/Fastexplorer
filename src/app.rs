//! Application state, frame loop, keyboard handling and actions.

use crate::config::Config;
use crate::fsx::{self, SizeState, SortCol};
use crate::archivefs;
use crate::ops::{self, ConflictReq, Op, OpKind};
use crate::tab::Tab;
use crate::util::{display_path, format_date, Lang};
use crate::winsys::{self, DriveInfo, KnownFolder};
use egui::{Color32, Context, CornerRadius, Key, Modifiers, Stroke};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AO};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct DragPaths(pub Vec<PathBuf>);

pub struct Rename {
    pub path: PathBuf,
    pub text: String,
    pub fresh: bool,
}

pub struct Props {
    pub paths: Vec<PathBuf>,
    pub size: Arc<SizeState>,
    pub info: Vec<(String, String)>,
    /// 0 = General, 1 = Details (tags, EXIF, media), 2 = Security
    pub tab: u8,
    pub details: Vec<(String, String)>,
    pub motw: Option<crate::security::Motw>,
}

pub enum Dialog {
    ConfirmDelete(Vec<PathBuf>, bool),
    Props(Props),
    About,
    Extract7z(PathBuf),
    Compress7z(Vec<PathBuf>),
    CompressZip(Vec<PathBuf>),
}

#[derive(Default)]
pub struct AddrAc {
    pub dir: String,
    pub dirs: Vec<String>,
    pub list: Vec<String>,
    pub parent: String,
    pub sel: usize,
    pub prev: String,
    pub popup: Option<egui::Rect>,
    pub end: bool,
}

pub struct XferDlg {
    pub mv: bool,
    pub src: Vec<PathBuf>,
    pub text: String,
    pub first: bool,
    pub cache_for: PathBuf,
    pub subs: Vec<String>,
}

pub enum Act {
    TransferTo(bool, Vec<PathBuf>),
    SelectSameExt,
    ShellProps(PathBuf),
    RunTool(String, Vec<PathBuf>),
    ShellInvoke(Vec<PathBuf>, u32),
    OpenShell(PathBuf, u8, bool),
    SelectPattern,
    DiskUsage,
    DiskDrill(PathBuf),
    AddBookmark,
    BookmarkEdit(usize),
    BookmarkRename(usize, String),
    BookmarkDelete(usize),
    WorkspaceAsk,
    WorkspaceSave(String),
    WorkspaceOpen(usize),
    WorkspaceDelete(usize),
    OpenExternal(PathBuf),
    ExtractArc(Vec<PathBuf>),
    HexView(PathBuf),
    Security(PathBuf),
    Unblock(Vec<PathBuf>),
    NewFrom(crate::newfile::Tpl),
    MakeShortcut(PathBuf),
    SafelyRemove,
    PauseOp(u64),
    MakeLink(crate::links::LinkKind, PathBuf),
    Navigate(PathBuf),
    Open(PathBuf),
    OpenWith(PathBuf),
    NewTab(Option<PathBuf>),
    DupTab(usize),
    CloseOthers(usize),
    MoveTab(usize, i32),
    MoveTabTo(usize, usize),
    SendTo(PathBuf, Vec<PathBuf>),
    NewWindow(Option<PathBuf>),
    TreeToggle(PathBuf),
    OpenLog,
    CopyReport,
    Checksum(PathBuf),
    Duplicates,
    FlatView,
    NetDrive,
    NetUnmap(char),
    ColorRules,
    Diff(PathBuf, PathBuf),
    SplitFile(PathBuf),
    JoinFile(PathBuf),
    CloseTab(usize),
    ReopenTab,
    InvertSel,
    SwitchTab(usize),
    Click(usize, bool, bool),
    ClearSel,
    Copy(Vec<PathBuf>),
    Cut(Vec<PathBuf>),
    Paste(Option<PathBuf>),
    CopyPath(Vec<PathBuf>),
    Rename(PathBuf),
    CommitRename(String),
    CancelRename,
    Trash(Vec<PathBuf>),
    Delete(Vec<PathBuf>),
    NewFolder,
    NewFile,
    Pin(PathBuf),
    Unpin(PathBuf),
    Props(Vec<PathBuf>),
    Refresh,
    Terminal,
    Explorer(Option<PathBuf>),
    Sort(SortCol),
    DropOn { paths: Vec<PathBuf>, dest: PathBuf, ctrl: bool, shift: bool },
    Back,
    Forward,
    Up,
    SelectAll,
    StartSearch,
    EndSearch,
    ToggleHidden,
    SetTheme(u8),
    SetLang(Lang),
    DismissOp(u64),
    CancelOp(u64),
    ConfirmedDelete(Vec<PathBuf>, bool),
    Undo,
    Redo,
    SetView(u8),
    ShellMenu(Vec<PathBuf>, bool),
    ShellBgMenu(bool),
    SetAccent(u8),
    SetGlass(bool),
    SetTitlebar(u8),
    TogglePreview,
    Zip(Vec<PathBuf>),
    Unzip(PathBuf),
    UnzipPw(PathBuf, String),
    Ask7zExtract(PathBuf),
    Ask7zCompress(Vec<PathBuf>),
    Compress7z(Vec<PathBuf>, String),
    ZipPw(Vec<PathBuf>, String),
    AskZipCompress(Vec<PathBuf>),
    CheckUpdate,
    BuildIndex,
    DropIndex,
    SetScale(f32),
    ToggleContrast,
    Shell(winsys::ShellMode),
    BatchRename(Vec<PathBuf>),
    ToggleSplit,
    UserEdit,
    UserReload,
    UserCmd(&'static str),
    SetTag(Vec<PathBuf>, u8),
    Compare,
    TarGz(Vec<PathBuf>),
    RunAdmin(PathBuf),
    CloudPin(Vec<PathBuf>, bool),
    TerminalAdmin,
    SetGroup(u8),
    SetFilterToken(&'static str, String),
    SaveSearch,
    RunSaved(String),
    DeleteSaved(String),
    ToOtherPane(bool),
    Command(&'static str),
}

/// One reversible step. `Created` is undone by recycling, `Trashed` by restoring.
#[derive(Clone, Debug)]
pub enum UndoItem {
    Created(Vec<PathBuf>),
    Trashed(Vec<PathBuf>),
    Moved(Vec<(PathBuf, PathBuf)>),
}

pub struct CompareState {
    pub left: PathBuf,
    pub right: PathBuf,
    pub rows: Vec<crate::compare::DiffRow>,
    pub scan_rx: Option<std::sync::mpsc::Receiver<Vec<crate::compare::DiffRow>>>,
    pub apply_rx: Option<std::sync::mpsc::Receiver<usize>>,
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
    pub done: Arc<std::sync::atomic::AtomicUsize>,
    pub apply_total: usize,
}

pub struct HashState {
    pub path: PathBuf,
    pub size: u64,
    pub rx: Option<std::sync::mpsc::Receiver<Result<crate::hashx::Hashes, String>>>,
    pub cancel: Arc<AtomicBool>,
    pub done: Arc<std::sync::atomic::AtomicU64>,
    pub result: Option<Result<crate::hashx::Hashes, String>>,
    pub paste: String,
}

pub struct DiskState {
    pub root: PathBuf,
    pub rx: Option<std::sync::mpsc::Receiver<crate::diskusage::Usage>>,
    pub cancel: Arc<AtomicBool>,
    pub seen: Arc<std::sync::atomic::AtomicU64>,
    pub usage: Option<crate::diskusage::Usage>,
}

pub struct DupState {
    pub root: PathBuf,
    pub rx: Option<std::sync::mpsc::Receiver<Vec<crate::hashx::DupGroup>>>,
    pub cancel: Arc<AtomicBool>,
    pub seen: Arc<std::sync::atomic::AtomicU64>,
    pub phase: Arc<std::sync::atomic::AtomicU8>,
    pub groups: Vec<crate::hashx::DupGroup>,
    pub marked: std::collections::HashSet<PathBuf>,
    pub scanned: bool,
}

pub struct NetState {
    pub letter: char,
    pub remote: String,
    pub user: String,
    pub password: String,
    pub persistent: bool,
    pub msg: Option<(bool, String)>,
    pub rx: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}

pub struct DiffState {
    pub a: PathBuf,
    pub b: PathBuf,
    pub rx: Option<std::sync::mpsc::Receiver<Result<crate::filediff::Outcome, String>>>,
    pub cancel: Arc<AtomicBool>,
    pub outcome: Option<Result<crate::filediff::Outcome, String>>,
    pub only_changes: bool,
}

#[derive(Default)]
pub struct QlState {
    pub path: PathBuf,
    pub text: Option<(String, bool)>,
    pub find: String,
    pub cur: usize,
    pub jump: Option<f32>,
    pub lines: bool,
}

pub struct SecState {
    pub path: PathBuf,
    pub motw: Option<crate::security::Motw>,
    pub acl: Option<Result<String, String>>,
    pub rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
}

pub struct HexState {
    pub path: PathBuf,
    pub offset: u64,
    pub goto: String,
    pub page: Result<(Vec<u8>, u64), String>,
}

pub struct SplitState {
    pub path: PathBuf,
    pub join: bool,
    pub size_mb: String,
    pub rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    pub cancel: Arc<AtomicBool>,
    pub done: Arc<std::sync::atomic::AtomicU64>,
    pub total: u64,
    pub msg: Option<(bool, String)>,
}

pub struct BatchState {
    pub items: Vec<(PathBuf, bool)>,
    pub opts: crate::batch::Opts,
}

pub struct Palette {
    pub query: String,
    pub sel: usize,
    pub fresh: bool,
}

/// What the preview pane shows for the selected item (loaded once per selection).
pub struct PreviewData {
    pub path: PathBuf,
    pub text: Option<String>,
    pub dims: Option<(u32, u32)>,
    pub children: Option<usize>,
    pub media: Option<crate::media::Info>,
    /// photo facts (camera, lens, exposure, GPS...) as (label, value)
    pub exif: Vec<(String, String)>,
}

/// (id, Vietnamese, English) of commands in the palette.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("newtab", "Tab mới", "New tab"),
    ("closetab", "Đóng tab", "Close tab"),
    ("copyto", "Sao chép mục đã chọn tới…", "Copy selection to…"),
    ("moveto", "Di chuyển mục đã chọn tới…", "Move selection to…"),
    ("sameext", "Chọn cùng loại với mục hiện tại", "Select all of the same type"),
    ("reopentab", "Mở lại tab vừa đóng (Ctrl+Shift+T)", "Reopen closed tab (Ctrl+Shift+T)"),
    ("invertsel", "Đảo vùng chọn (Ctrl+Shift+I)", "Invert selection (Ctrl+Shift+I)"),
    ("newfolder", "Thư mục mới", "New folder"),
    ("newfile", "Tệp văn bản mới", "New text document"),
    ("refresh", "Làm mới", "Refresh"),
    ("selectall", "Chọn tất cả", "Select all"),
    ("details", "Xem dạng chi tiết", "Details view"),
    ("gallery", "Xem dạng Gallery", "Gallery view"),
    ("columns", "Xem dạng Cột", "Columns view"),
    ("icons", "Xem dạng biểu tượng", "Icon view"),
    ("preview", "Bật / tắt khung xem trước", "Toggle preview pane"),
    ("split", "Chia đôi cửa sổ", "Toggle dual pane"),
    ("selpattern", "Chọn theo mẫu (*.jpg)…", "Select by pattern (*.jpg)…"),
    ("diskusage", "Phân tích dung lượng thư mục…", "Analyse folder disk usage…"),
    ("safeeject", "Tháo thiết bị phần cứng an toàn…", "Safely remove hardware…"),
    ("update", "Kiểm tra bản cập nhật", "Check for updates"),
    ("index", "Lập chỉ mục NTFS cho ổ này", "Build NTFS index for this drive"),
    ("shellmenu", "Windows: thêm mục \"Mở bằng FastExplorer\" vào menu chuột phải thư mục", "Windows: add \"Open with FastExplorer\" to folder context menus"),
    ("shelldefault", "Windows: đặt FastExplorer làm trình mở thư mục mặc định", "Windows: make FastExplorer the default folder opener"),
    ("shellremove", "Windows: gỡ tích hợp FastExplorer khỏi Windows", "Windows: remove FastExplorer's Windows integration"),
    ("zoomin", "Phóng to giao diện", "Zoom the interface in"),
    ("zoomout", "Thu nhỏ giao diện", "Zoom the interface out"),
    ("zoomreset", "Giao diện 100%", "Interface zoom 100%"),
    ("contrast", "Bật / tắt tương phản cao", "Toggle high contrast"),
    ("useredit", "Sửa tuỳ biến (theme, phím tắt, lệnh) - user.json", "Edit customisation (theme, shortcuts, commands) - user.json"),
    ("userreload", "Tải lại tuỳ biến từ user.json", "Reload customisation from user.json"),
    ("compare", "So sánh hai ngăn (chia đôi)", "Compare the two panes"),
    ("colorrules", "Quy tắc tô màu tên tệp…", "File name colour rules…"),
    ("netdrive", "Ánh xạ ổ đĩa mạng (SMB / WebDAV)…", "Map network drive (SMB / WebDAV)…"),
    ("duplicates", "Tìm tệp trùng lặp trong thư mục này", "Find duplicate files in this folder"),
    ("flatview", "Xem phẳng: tất cả tệp trong mọi thư mục con", "Flat view: all files in subfolders"),
    ("checksum", "Tính checksum của tệp đang chọn", "Checksum of selected file"),
    ("tagclear", "Xóa thẻ màu của mục đã chọn", "Clear colour tag of selection"),
    ("terminaladmin", "Mở Terminal quyền Admin tại đây", "Open elevated terminal here"),
    ("savesearch", "Lưu tìm kiếm hiện tại", "Save current search"),
    ("groupkind", "Nhóm theo loại", "Group by type"),
    ("groupdate", "Nhóm theo ngày sửa", "Group by date"),
    ("groupsize", "Nhóm theo kích thước", "Group by size"),
    ("groupnone", "Bỏ nhóm", "No grouping"),
    ("hidden", "Hiện / ẩn tệp ẩn", "Show / hide hidden files"),
    ("undo", "Hoàn tác", "Undo"),
    ("redo", "Làm lại", "Redo"),
    ("batch", "Đổi tên hàng loạt", "Batch rename"),
    ("zip", "Nén mục đã chọn thành .zip", "Compress selection to .zip"),
    ("props", "Thuộc tính", "Properties"),
    ("terminal", "Mở Terminal tại đây", "Open terminal here"),
    ("powershell", "Mở PowerShell tại đây", "Open PowerShell here"),
    ("cmd", "Mở CMD tại đây", "Open Command Prompt here"),
    ("glass", "Bật / tắt kính mờ", "Toggle Liquid Glass"),
    ("dark", "Giao diện tối", "Dark theme"),
    ("light", "Giao diện sáng", "Light theme"),
];

pub struct App {
    pub cfg: Config,
    pub lang: Lang,
    pub tabs: Vec<Tab>,
    pub active: usize,
    next_tab_id: u64,
    closed_tabs: Vec<PathBuf>,
    pub drives: Vec<DriveInfo>,
    drives_rx: Receiver<Vec<DriveInfo>>,
    pub quick: Vec<(String, PathBuf, crate::icons::Icon)>,
    pub clip: Vec<PathBuf>,
    pub clip_cut: bool,
    pub ops: Vec<Op>,
    next_op_id: u64,
    pub conflict: Option<ConflictReq>,
    pub conflict_all: bool,
    pub dialog: Option<Dialog>,
    pub toasts: Vec<(String, Instant)>,
    pub rename: Option<Rename>,
    pub addr_edit: Option<String>,
    pub addr_ac: AddrAc,
    pub focus_search: bool,
    pub acts: Vec<Act>,
    watcher: Option<RecommendedWatcher>,
    watch_path: Option<PathBuf>,
    fs_dirty: Arc<AtomicBool>,
    last_fs_event: Instant,
    type_buf: String,
    type_at: Instant,
    prev_ctrl_v: bool,
    pub ops_hidden: bool,
    glass_done: bool,
    pub hwnd: isize,
    pub undo: Vec<UndoItem>,
    pub redo: Vec<UndoItem>,
    pub thumbs: crate::thumbs::Thumbs,
    pub batch: Option<BatchState>,
    pub compare: Option<CompareState>,
    pub hash: Option<HashState>,
    pub quick_look: bool,
    pub ql: QlState,
    pub net: Option<NetState>,
    pub rules_open: bool,
    pub diff: Option<DiffState>,
    pub splitter: Option<SplitState>,
    /// select-by-pattern dialog: (text, focus-on-open)
    pub selpat: Option<(String, bool)>,
    pub xfer: Option<XferDlg>,
    /// rename-bookmark dialog: (index, text, focus-on-open)
    pub bm_edit: Option<(usize, String, bool)>,
    /// save-tab-group dialog: (name, focus-on-open)
    pub ws_name: Option<(String, bool)>,
    /// hex viewer window
    pub hexv: Option<HexState>,
    pub sec: Option<SecState>,
    pub dups: Option<DupState>,
    pub disk: Option<DiskState>,
    pub user: crate::user::User,
    pub pw_text: String,
    pub miller_cache: std::collections::HashMap<PathBuf, (Instant, std::sync::Arc<Vec<(String, bool, PathBuf, crate::fsx::Kind)>>)>,
    pub palette: Option<Palette>,
    pub preview: Option<PreviewData>,
    last_recent: PathBuf,
    /// dual pane: tab indices shown left / right (the active tab is one of them)
    pub split: Option<[usize; 2]>,
    pub focus_side: usize,
    pub draw_tab: usize,
    wsl_rx: Option<std::sync::mpsc::Receiver<PathBuf>>,
    index_rx: Option<std::sync::mpsc::Receiver<Result<(char, usize), String>>>,
    /// sidebar folder tree: expanded folders and their cached sub-folders
    pub tree_open: std::collections::HashSet<PathBuf>,
    pub tree_cache: std::collections::HashMap<PathBuf, Vec<PathBuf>>,
    pub tree_last_cur: PathBuf,
    /// last (folder, view, sort col, sort asc) seen, to notice user changes per folder
    fv_last: Option<(PathBuf, (u8, u8, bool))>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config, dir: Option<PathBuf>, select: Option<PathBuf>) -> App {
        let ctx = cc.egui_ctx.clone();
        setup_fonts(&ctx);
        archivefs::cleanup_temp();
        let lang = Lang::from_code(&cfg.lang);

        // drive list refreshes on a worker thread (network drives can block)
        let (dtx, drx) = channel();
        {
            let ctx = ctx.clone();
            std::thread::spawn(move || loop {
                if dtx.send(winsys::drives()).is_err() {
                    break;
                }
                ctx.request_repaint();
                std::thread::sleep(Duration::from_secs(4));
            });
        }

        let mut quick = Vec::new();
        if let Some(h) = winsys::home_dir() {
            quick.push((lang.t("Thư mục cá nhân", "Home").to_string(), h, crate::icons::Icon::Home));
        }
        for (k, vi, en, ic) in [
            (KnownFolder::Desktop, "Màn hình nền", "Desktop", crate::icons::Icon::Desktop),
            (KnownFolder::Downloads, "Tải xuống", "Downloads", crate::icons::Icon::Downloads),
            (KnownFolder::Documents, "Tài liệu", "Documents", crate::icons::Icon::Documents),
            (KnownFolder::Pictures, "Hình ảnh", "Pictures", crate::icons::Icon::Pictures),
            (KnownFolder::Music, "Nhạc", "Music", crate::icons::Icon::Music),
            (KnownFolder::Videos, "Video", "Videos", crate::icons::Icon::Videos),
        ] {
            if let Some(p) = winsys::known_folder(k) {
                quick.push((lang.t(vi, en).to_string(), p, ic));
            }
        }

        // cloud / network locations that exist on this machine
        for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(p) = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_dir()) {
                if !quick.iter().any(|q| q.1 == p) {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "OneDrive".into());
                    quick.push((name, p, crate::icons::Icon::Network));
                }
            }
        }

        crate::tags::load(&cfg.tags);
        let wsl_rx = Self::probe_wsl();
        let mut app = App {
            lang,
            tabs: vec![],
            active: 0,
            next_tab_id: 1,
            closed_tabs: Vec::new(),
            drives: vec![],
            drives_rx: drx,
            quick,
            clip: vec![],
            clip_cut: false,
            ops: vec![],
            next_op_id: 1,
            conflict: None,
            conflict_all: false,
            dialog: None,
            toasts: vec![],
            rename: None,
            addr_edit: None,
            addr_ac: AddrAc::default(),
            focus_search: false,
            acts: vec![],
            watcher: None,
            watch_path: None,
            fs_dirty: Arc::new(AtomicBool::new(false)),
            last_fs_event: Instant::now(),
            type_buf: String::new(),
            type_at: Instant::now(),
            prev_ctrl_v: false,
            ops_hidden: false,
            glass_done: false,
            hwnd: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            thumbs: crate::thumbs::Thumbs::new(&ctx),
            batch: None,
            compare: None,
            hash: None,
            quick_look: false,
            ql: QlState { lines: true, ..Default::default() },
            net: None,
            rules_open: false,
            diff: None,
            splitter: None,
            selpat: None,
            xfer: None,
            bm_edit: None,
            ws_name: None,
            hexv: None,
            sec: None,
            dups: None,
            disk: None,
            user: crate::user::User::load(),
            pw_text: String::new(),
            miller_cache: Default::default(),
            palette: None,
            preview: None,
            last_recent: PathBuf::new(),
            split: None,
            focus_side: 0,
            draw_tab: 0,
            wsl_rx,
            index_rx: None,
            tree_open: Default::default(),
            tree_cache: Default::default(),
            tree_last_cur: PathBuf::new(),
            fv_last: None,
            cfg,
        };
        app.apply_theme(&ctx);
        if !app.user.errors.is_empty() {
            let m = format!("user.json: {}", app.user.errors.join("; "));
            app.toast(m);
        }

        let mut starts: Vec<PathBuf> = Vec::new();
        if let Some(d) = dir {
            starts.push(d);
        } else {
            for t in &app.cfg.tabs {
                let p = PathBuf::from(t);
                if t.is_empty() || p.is_dir() {
                    starts.push(p);
                }
            }
        }
        if starts.is_empty() {
            starts.push(winsys::home_dir().unwrap_or_default());
        }
        for p in starts {
            app.new_tab(Some(p), &ctx);
        }
        app.active = app.cfg.active_tab.min(app.tabs.len() - 1);
        if let Some(s) = select {
            app.tabs[app.active].select_after_load = Some(s);
        }
        app
    }

    // ------------------------------------------------------------ helpers

    pub fn tab(&mut self) -> &mut Tab {
        let i = self.active.min(self.tabs.len() - 1);
        &mut self.tabs[i]
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        crate::log::line(&format!("toast: {msg}"));
        self.toasts.push((msg, Instant::now()));
    }

    fn new_tab(&mut self, path: Option<PathBuf>, ctx: &Context) {
        let mut t = Tab::new(
            self.next_tab_id,
            self.cfg.show_hidden,
            SortCol::from_u8(self.cfg.sort_col),
            self.cfg.sort_asc,
        );
        self.next_tab_id += 1;
        t.path = path.unwrap_or_default();
        t.reload(false, ctx);
        self.tabs.push(t);
        self.active = self.tabs.len() - 1;
    }

    pub fn accent(dark: bool) -> Color32 {
        crate::theme::accent(dark)
    }

    pub fn apply_theme(&self, ctx: &Context) {
        ctx.set_zoom_factor(self.cfg.ui_scale.clamp(0.7, 2.5));
        crate::theme::set_custom(self.user.file.theme.accent.as_deref().and_then(crate::user::hex_rgb), self.user.file.theme.card_opacity);
        crate::theme::set_accent(self.cfg.accent);
        crate::theme::set_glass(self.cfg.glass);
        for dark in [true, false] {
            let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            let acc = Self::accent(dark);
            v.selection.bg_fill = acc.gamma_multiply(if dark { 0.7 } else { 0.5 });
            v.selection.stroke = Stroke::new(1.0, acc);
            v.hyperlink_color = acc;
            let g = crate::theme::glass();
            if dark && g {
                v.panel_fill = Color32::TRANSPARENT;
                v.window_fill = Color32::from_rgba_unmultiplied(40, 40, 46, 235);
                v.extreme_bg_color = Color32::from_rgba_unmultiplied(0, 0, 0, 70);
                v.faint_bg_color = Color32::from_white_alpha(8);
            } else if g {
                v.panel_fill = Color32::TRANSPARENT;
                v.window_fill = Color32::from_rgba_unmultiplied(252, 252, 254, 240);
                v.extreme_bg_color = Color32::from_rgba_unmultiplied(255, 255, 255, 120);
                v.faint_bg_color = Color32::from_black_alpha(8);
            } else if dark {
                v.panel_fill = Color32::from_rgb(32, 32, 34);
                v.window_fill = Color32::from_rgb(44, 44, 47);
                v.extreme_bg_color = Color32::from_rgb(24, 24, 26);
                v.faint_bg_color = Color32::from_rgb(38, 38, 41);
            } else {
                v.panel_fill = Color32::from_rgb(249, 249, 251);
                v.window_fill = Color32::WHITE;
                v.extreme_bg_color = Color32::WHITE;
                v.faint_bg_color = Color32::from_rgb(240, 240, 244);
            }
            // readable by default: egui's stock grey body text (gray 140 on dark) is too dim on dark / glass surfaces
            let (body, strong, weak_c) = if dark { (225u8, 245u8, 168u8) } else { (28, 10, 85) };
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_gray(body));
            v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_gray(body));
            v.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::from_gray(strong));
            v.widgets.active.fg_stroke = Stroke::new(2.0, Color32::from_gray(strong));
            v.widgets.open.fg_stroke = Stroke::new(1.0, Color32::from_gray(strong));
            v.weak_text_color = Some(Color32::from_gray(weak_c));
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, if dark { Color32::from_white_alpha(46) } else { Color32::from_black_alpha(46) });
            if self.cfg.high_contrast {
                let fg = if dark { Color32::WHITE } else { Color32::BLACK };
                v.override_text_color = Some(fg);
                v.selection.bg_fill = acc;
                v.selection.stroke = Stroke::new(2.0, fg);
                v.window_stroke = Stroke::new(1.5, fg);
                for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                    w.bg_stroke = Stroke::new(1.5, fg);
                    w.fg_stroke = Stroke::new(1.5, fg);
                }
            }
            v.window_corner_radius = CornerRadius::same(14);
            v.menu_corner_radius = CornerRadius::same(10);
            v.window_stroke = Stroke::new(1.0, if dark { Color32::from_white_alpha(30) } else { Color32::from_black_alpha(26) });
            v.popup_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(if dark { 120 } else { 50 }) };
            v.window_shadow = v.popup_shadow;
            for w in [
                &mut v.widgets.noninteractive,
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = CornerRadius::same(8);
            }
            ctx.set_visuals_of(if dark { egui::Theme::Dark } else { egui::Theme::Light }, v);
        }
        ctx.set_theme(match self.cfg.theme {
            1 => egui::ThemePreference::Light,
            2 => egui::ThemePreference::Dark,
            _ => egui::ThemePreference::System,
        });
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = egui::vec2(6.0, 4.0);
            s.spacing.button_padding = egui::vec2(8.0, 4.0);
            s.spacing.scroll.bar_width = 10.0;
            for (_, f) in s.text_styles.iter_mut() {
                if f.size > 12.0 && f.size < 15.0 {
                    f.size = 14.0;
                }
            }
        });
    }

    pub fn drive_of(p: &Path) -> Option<String> {
        use std::path::Component;
        match p.components().next() {
            Some(Component::Prefix(pre)) => Some(pre.as_os_str().to_string_lossy().to_uppercase()),
            _ => None,
        }
    }

    fn new_op_id(&mut self) -> u64 {
        self.next_op_id += 1;
        self.next_op_id
    }

    pub fn start_transfer(&mut self, kind: OpKind, sources: Vec<PathBuf>, dest: PathBuf, ctx: &Context) {
        if sources.is_empty() {
            return;
        }
        // items inside an archive are extracted (never moved out of it); nothing can be written into one
        if archivefs::split(&dest).is_some() {
            self.toast(self.lang.t("File nén chỉ đọc", "Archives are read-only"));
            return;
        }
        let (virt, sources): (Vec<PathBuf>, Vec<PathBuf>) = sources.into_iter().partition(|p| archivefs::split(p).is_some_and(|(a, _)| a != *p));
        if !virt.is_empty() {
            self.extract_from_archive(virt, Some(dest.clone()), ctx);
        }
        if sources.is_empty() {
            return;
        }
        let n = sources.len();
        let title = match kind {
            OpKind::Move => format!("{} {n} {}", self.lang.t("Di chuyển", "Moving"), self.lang.t("mục", "item(s)")),
            _ => format!("{} {n} {}", self.lang.t("Sao chép", "Copying"), self.lang.t("mục", "item(s)")),
        };
        let id = self.new_op_id();
        self.ops.push(ops::spawn_transfer(id, kind, sources, dest, title, ctx.clone()));
        self.ops_hidden = false;
    }

    pub fn start_delete(&mut self, permanent: bool, paths: Vec<PathBuf>, ctx: &Context) {
        if paths.is_empty() {
            return;
        }
        let title = format!(
            "{} {} {}",
            if permanent { self.lang.t("Xóa vĩnh viễn", "Deleting") } else { self.lang.t("Chuyển vào Thùng rác", "Recycling") },
            paths.len(),
            self.lang.t("mục", "item(s)")
        );
        let id = self.new_op_id();
        self.ops.push(ops::spawn_delete(id, permanent, paths, title, ctx.clone()));
        self.ops_hidden = false;
    }

    fn unique_new(dir: &Path, base: &str, ext: &str) -> PathBuf {
        let mut n = 1;
        loop {
            let name = if n == 1 { format!("{base}{ext}") } else { format!("{base} ({n}){ext}") };
            let p = dir.join(name);
            if std::fs::symlink_metadata(&p).is_err() {
                return p;
            }
            n += 1;
        }
    }

    fn clipboard_paths(&self) -> Option<(Vec<PathBuf>, bool)> {
        winsys::get_clipboard_files().or_else(|| {
            if self.clip.is_empty() {
                None
            } else {
                Some((self.clip.clone(), self.clip_cut))
            }
        })
    }

    pub fn has_clipboard(&self) -> bool {
        !self.clip.is_empty() || {
            // cheap check only on Windows; elsewhere internal clipboard is the truth
            false
        }
    }

    fn set_clipboard(&mut self, paths: Vec<PathBuf>, cut: bool) {
        winsys::set_clipboard_files(&paths, cut);
        self.clip = paths;
        self.clip_cut = cut;
    }

    // ------------------------------------------------------------ per-frame

    /// Remember view mode / sort per folder: restore when arriving, store when the user changes them.
    fn folder_view_memory(&mut self) {
        let t = &self.tabs[self.active];
        if t.path.as_os_str().is_empty() || t.search.is_some() {
            return;
        }
        let path = t.path.clone();
        let key = path.to_string_lossy().to_lowercase();
        let st = (self.cfg.view_mode, t.sort_col.to_u8(), t.sort_asc);
        match &self.fv_last {
            Some((p, last)) if *p == path => {
                if *last != st {
                    crate::config::remember_view(&mut self.cfg.folder_views, &key, st, 500);
                    self.fv_last = Some((path, st));
                }
            }
            _ => {
                let mut now = st;
                if let Some(fv) = self.cfg.folder_views.iter().find(|f| f.path == key).cloned() {
                    now = (fv.view, fv.col, fv.asc);
                    self.cfg.view_mode = fv.view;
                    let t = &mut self.tabs[self.active];
                    if (t.sort_col.to_u8(), t.sort_asc) != (fv.col, fv.asc) {
                        t.sort_col = SortCol::from_u8(fv.col);
                        t.sort_asc = fv.asc;
                        t.rebuild_view(true);
                    }
                }
                self.fv_last = Some((path, now));
            }
        }
    }

    fn frame_begin(&mut self, ctx: &Context) {
        self.thumbs.poll();
        self.folder_view_memory();
        if let Some(rx) = &self.wsl_rx {
            if let Ok(p) = rx.try_recv() {
                self.quick.push(("WSL".to_string(), p, crate::icons::Icon::Network));
                self.wsl_rx = None;
            }
        }
        if let Some(rx) = &self.index_rx {
            if let Ok(r) = rx.try_recv() {
                self.index_rx = None;
                let msg = match r {
                    Ok((d, n)) => format!("{} {}: {} {}", self.lang.t("Đã lập chỉ mục ổ", "Indexed drive"), d, n, self.lang.t("mục", "items")),
                    Err(e) => format!("{}: {e}", self.lang.t("Không lập được chỉ mục", "Couldn't build the index")),
                };
                self.toast(msg);
            }
        }
        // viewport info for session restore
        ctx.input(|i| {
            let vp = i.viewport();
            if let Some(m) = vp.maximized {
                self.cfg.maximized = m;
            }
            if !self.cfg.maximized {
                if let Some(r) = vp.inner_rect {
                    self.cfg.win_size = Some([r.width(), r.height()]);
                }
                if let Some(r) = vp.outer_rect {
                    self.cfg.win_pos = Some([r.min.x, r.min.y]);
                }
            }
        });

        while let Ok(d) = self.drives_rx.try_recv() {
            self.drives = d;
        }

        let sh = self.cfg.show_hidden;
        for t in &mut self.tabs {
            if t.show_hidden != sh {
                t.show_hidden = sh;
                t.rebuild_view(true);
            }
            t.poll();
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        self.tab().refresh_summary();

        self.update_watch(ctx);
        self.update_ops(ctx);

        self.toasts.retain(|(_, t)| t.elapsed() < Duration::from_secs(5));
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // files dropped from outside (Explorer, desktop...)
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| Some(f.path().to_path_buf())).collect());
        if !dropped.is_empty() {
            let dest = self.tab().path.clone();
            if !dest.as_os_str().is_empty() {
                self.start_transfer(OpKind::Copy, dropped, dest, ctx);
            }
        }
    }

    fn update_watch(&mut self, ctx: &Context) {
        let ai = self.active.min(self.tabs.len() - 1);
        let want = {
            let t = &self.tabs[ai];
            if t.is_this_pc() || t.search.is_some() {
                None
            } else {
                Some(t.path.clone())
            }
        };
        if want != self.watch_path {
            self.watcher = None;
            if let Some(p) = &want {
                let flag = self.fs_dirty.clone();
                let c = ctx.clone();
                if let Ok(mut w) = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                    if res.is_ok() {
                        flag.store(true, AO::Relaxed);
                        c.request_repaint_after(Duration::from_millis(400));
                    }
                }) {
                    if w.watch(p, RecursiveMode::NonRecursive).is_ok() {
                        self.watcher = Some(w);
                    }
                }
            }
            self.watch_path = want;
            self.fs_dirty.store(false, AO::Relaxed);
        }
        if self.fs_dirty.swap(false, AO::Relaxed) {
            self.tabs[ai].dirty = true;
            self.last_fs_event = Instant::now();
        }
        let t = &mut self.tabs[ai];
        if t.dirty {
            if self.last_fs_event.elapsed() > Duration::from_millis(350) {
                if !t.loading {
                    t.reload(true, ctx);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(400));
            }
        }
    }

    fn update_ops(&mut self, ctx: &Context) {
        if self.ops.is_empty() {
            return;
        }
        let mut refresh: Vec<PathBuf> = vec![];
        let mut new_undo: Vec<UndoItem> = vec![];
        for op in &mut self.ops {
            if self.conflict.is_none() {
                if let Ok(c) = op.conflicts.try_recv() {
                    self.conflict = Some(c);
                    self.conflict_all = false;
                }
            }
            if op.progress.finished.load(AO::Relaxed) && op.finished_at.is_none() {
                op.finished_at = Some(Instant::now());
                let j = op.progress.journal.lock().unwrap().clone();
                if !j.is_empty() {
                    new_undo.push(match op.kind {
                        OpKind::Copy | OpKind::Zip | OpKind::Unzip => UndoItem::Created(j.into_iter().map(|x| x.1).collect()),
                        OpKind::Move => UndoItem::Moved(j),
                        OpKind::Trash => UndoItem::Trashed(j.into_iter().map(|x| x.0).collect()),
                        OpKind::Delete => continue,
                    });
                }
                refresh.extend(op.dirs.iter().cloned());
            }
        }
        for u in new_undo {
            self.push_undo(u);
        }
        if !refresh.is_empty() {
            for t in &mut self.tabs {
                if refresh.iter().any(|d| *d == t.path) && t.search.is_none() {
                    t.reload(true, ctx);
                }
            }
        }
        // drop successfully finished ops after a few seconds
        self.ops.retain(|op| match op.finished_at {
            Some(t) => !(t.elapsed() > Duration::from_secs(4) && op.progress.errors.lock().unwrap().is_empty()),
            None => true,
        });
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    // ------------------------------------------------------------ keys

    fn handle_keys(&mut self, ctx: &Context) {
        if self.dialog.is_some() || self.conflict.is_some() || self.batch.is_some() || self.palette.is_some() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let ai = self.active;

        // clipboard events from egui
        let (copy_ev, cut_ev, paste_ev) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))),
            )
        });
        let ctrl_v = winsys::ctrl_v_down() && ctx.input(|i| i.focused);
        let paste_edge = (ctrl_v && !self.prev_ctrl_v) || paste_ev;
        self.prev_ctrl_v = ctrl_v;

        let mut acts = Vec::new();
        if !typing {
            let sel = self.tabs[ai].selected_paths();
            if copy_ev && !sel.is_empty() {
                acts.push(Act::Copy(sel.clone()));
            }
            if cut_ev && !sel.is_empty() {
                acts.push(Act::Cut(sel.clone()));
            }
            if paste_edge {
                acts.push(Act::Paste(None));
            }
        }

        // Use the modifiers carried by each key event (robust when press/release
        // and modifier changes land in the same frame).
        let m = ctx.input(|i| i.modifiers);
        let ev = |k: Key| -> Option<Modifiers> {
            ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k => Some(*modifiers),
                    _ => None,
                })
            })
        };
        let pressed = |k: Key| ev(k).is_some();
        let kc = |k: Key| ev(k).is_some_and(|m| m.ctrl || m.command);
        let ka = |k: Key| ev(k).is_some_and(|m| m.alt);
        let ks = |k: Key| ev(k).is_some_and(|m| m.shift);
        let ctrl = m.ctrl || m.command;

        // user-defined shortcuts (user.json)
        if !self.user.shortcuts.is_empty() {
            let hit = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, repeat: false, .. } => self
                        .user
                        .shortcuts
                        .iter()
                        .find(|(s, _)| s.key == *key && s.ctrl == (modifiers.ctrl || modifiers.command) && s.shift == modifiers.shift && s.alt == modifiers.alt)
                        .map(|(s, id)| (*s, *id)),
                    _ => None,
                })
            });
            if let Some((s, id)) = hit {
                if !typing || s.ctrl || s.alt {
                    self.run_command(id, ctx);
                    return;
                }
            }
        }

        // global shortcuts that work even while typing in the search box
        if kc(Key::L) || pressed(Key::F4) {
            self.addr_edit = Some(display_path(&self.tabs[ai].path));
        }
        if kc(Key::F) || kc(Key::E) || pressed(Key::F3) {
            self.focus_search = true;
        }
        if kc(Key::K) {
            self.palette = Some(Palette { query: String::new(), sel: 0, fresh: true });
        }
        if kc(Key::P) && !typing {
            acts.push(Act::TogglePreview);
        }
        if kc(Key::D) && !typing {
            acts.push(Act::AddBookmark);
        }
        if kc(Key::T) {
            acts.push(if ks(Key::T) { Act::ReopenTab } else { Act::NewTab(None) });
        }
        if !typing {
            if kc(Key::Z) && !ks(Key::Z) {
                acts.push(Act::Undo);
            }
            if kc(Key::Y) || (kc(Key::Z) && ks(Key::Z)) {
                acts.push(Act::Redo);
            }
        }
        if kc(Key::W) {
            acts.push(Act::CloseTab(ai));
        }
        if kc(Key::Tab) {
            let n = self.tabs.len();
            let next = if ks(Key::Tab) { (ai + n - 1) % n } else { (ai + 1) % n };
            acts.push(Act::SwitchTab(next));
        }
        if kc(Key::Backslash) {
            acts.push(Act::ToggleSplit);
        }
        if self.split.is_some() && !typing {
            if pressed(Key::Tab) && !kc(Key::Tab) {
                self.focus_side ^= 1;
                if let Some(sp) = self.split {
                    acts.push(Act::SwitchTab(sp[self.focus_side]));
                }
            }
            if pressed(Key::F5) {
                acts.push(Act::ToOtherPane(false));
            }
            if pressed(Key::F6) {
                acts.push(Act::ToOtherPane(true));
            }
        }
        if (pressed(Key::F5) && self.split.is_none()) || kc(Key::R) {
            acts.push(Act::Refresh);
        }
        let (mb_back, mb_fwd) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Extra1), i.pointer.button_pressed(egui::PointerButton::Extra2)));
        if ka(Key::ArrowLeft) || mb_back {
            acts.push(Act::Back);
        }
        if mb_fwd {
            acts.push(Act::Forward);
        }
        if ka(Key::ArrowRight) {
            acts.push(Act::Forward);
        }
        if ka(Key::ArrowUp) {
            acts.push(Act::Up);
        }

        if typing {
            for a in acts {
                self.acts.push(a);
            }
            return;
        }

        let sel = self.tabs[ai].selected_paths();
        if pressed(Key::Backspace) {
            acts.push(Act::Up);
        }
        if pressed(Key::Escape) && self.quick_look {
            self.quick_look = false;
        } else if pressed(Key::Escape) {
            if self.tabs[ai].search.is_some() || !self.tabs[ai].filter.is_empty() {
                acts.push(Act::EndSearch);
            } else {
                acts.push(Act::ClearSel);
            }
        }
        if pressed(Key::F2) {
            if sel.len() > 1 {
                acts.push(Act::BatchRename(sel.clone()));
            } else if let Some(p) = sel.first() {
                acts.push(Act::Rename(p.clone()));
            }
        }
        if pressed(Key::Delete) && !sel.is_empty() {
            acts.push(if ks(Key::Delete) { Act::Delete(sel.clone()) } else { Act::Trash(sel.clone()) });
        }
        if kc(Key::N) && ks(Key::N) {
            acts.push(Act::NewFolder);
        } else if kc(Key::A) {
            acts.push(Act::SelectAll);
        }
        if kc(Key::I) && ks(Key::I) && !typing {
            acts.push(Act::InvertSel);
        }
        if ka(Key::Enter) {
            if !sel.is_empty() {
                acts.push(Act::Props(sel.clone()));
            }
        } else if pressed(Key::Enter) {
            for p in &sel {
                acts.push(Act::Open(p.clone()));
            }
        }

        // columns view: Left goes up, Right enters the highlighted folder
        if self.cfg.view_mode == 3 && !typing {
            if let Some(mm) = ev(Key::ArrowLeft) {
                if !mm.alt && !mm.shift {
                    acts.push(Act::Up);
                }
            }
            if let Some(mm) = ev(Key::ArrowRight) {
                if !mm.alt && !mm.shift {
                    if let Some(p) = self.tabs[ai].cursor.clone().filter(|p| p.is_dir()) {
                        acts.push(Act::Navigate(p));
                    }
                }
            }
        }

        // cursor movement
        let cols = self.tabs[ai].grid_cols.max(1) as isize;
        let page = (self.tabs[ai].view_h / self.tabs[ai].row_h.max(1.0)).max(1.0) as isize * cols;
        let moves: [(Key, isize); 8] = [
            (Key::ArrowDown, cols),
            (Key::ArrowUp, -cols),
            (Key::ArrowRight, if cols > 1 || self.cfg.view_mode == 2 { 1 } else { 0 }),
            (Key::ArrowLeft, if cols > 1 || self.cfg.view_mode == 2 { -1 } else { 0 }),
            (Key::PageDown, page),
            (Key::PageUp, -page),
            (Key::Home, isize::MIN / 2),
            (Key::End, isize::MAX / 2),
        ];
        for (k, d) in moves {
            if let Some(mm) = ev(k) {
                if !mm.alt && d != 0 {
                    self.tabs[ai].move_cursor(d, mm.shift, mm.ctrl || mm.command);
                }
            }
        }
        // Space alone = Quick Look (unless it continues a type-to-select word)
        if ev(Key::Space).is_some_and(|mm| !mm.ctrl && !mm.command && !mm.alt && !mm.shift) && self.type_at.elapsed() > Duration::from_millis(900) {
            if self.quick_look {
                self.quick_look = false;
            } else {
                if self.tabs[ai].selected_paths().is_empty() {
                    if let Some(i) = self.tabs[ai].cursor.clone().and_then(|c| self.tabs[ai].index_of(&c)) {
                        self.tabs[ai].click(i, false, false);
                    }
                }
                self.quick_look = !self.tabs[ai].selected_paths().is_empty();
            }
        }
        if kc(Key::Space) {
            if let Some(i) = self.tabs[ai].cursor.clone().and_then(|c| self.tabs[ai].index_of(&c)) {
                self.tabs[ai].click(i, true, false);
            }
        }

        // type-to-select
        if !ctrl && !m.alt {
            let typed: String = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Text(t) => Some(t.clone()),
                        _ => None,
                    })
                    .collect()
            });
            let typed: String = typed.chars().filter(|c| !c.is_control()).collect();
            if !typed.is_empty() {
                if self.type_at.elapsed() > Duration::from_millis(900) {
                    self.type_buf.clear();
                }
                self.type_at = Instant::now();
                self.type_buf.push_str(&typed);
                let buf = self.type_buf.clone();
                self.tabs[ai].select_prefix(&buf);
            }
        }

        for a in acts {
            self.acts.push(a);
        }
    }

    // ------------------------------------------------------------ actions

    fn run_acts(&mut self, ctx: &Context) {
        let acts = std::mem::take(&mut self.acts);
        for a in acts {
            self.run(a, ctx);
        }
        ctx.request_repaint();
    }

    fn rename_commit(&mut self, text: String, ctx: &Context) {
        let Some(r) = self.rename.take() else { return };
        let name = text.trim().to_string();
        let old_name = r.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.is_empty() || name == old_name {
            return;
        }
        if name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')) {
            let msg = self.lang.t(
                "Tên không được chứa các ký tự: \\ / : * ? \" < > |",
                "A name can't contain any of: \\ / : * ? \" < > |",
            );
            self.toast(msg);
            return;
        }
        if cfg!(windows) && crate::util::is_reserved_windows_name(&name) {
            let msg = self.lang.t("Tên này bị Windows dành riêng hoặc kết thúc bằng dấu chấm / khoảng trắng", "Windows reserves this name, or it ends with a dot or space");
            self.toast(msg);
            return;
        }
        let Some(parent) = r.path.parent() else { return };
        let new = parent.join(&name);
        if new.exists() && !new.to_string_lossy().eq_ignore_ascii_case(&r.path.to_string_lossy()) {
            let msg = format!("{}: {name}", self.lang.t("Đã tồn tại", "Already exists"));
            self.toast(msg);
            return;
        }
        match std::fs::rename(&r.path, &new) {
            Ok(()) => {
                self.move_tag(&r.path, &new);
                self.push_undo(UndoItem::Moved(vec![(r.path.clone(), new.clone())]));
                let t = self.tab();
                t.select_after_load = Some(new);
                t.reload(true, ctx);
            }
            Err(e) => self.toast(format!("{}: {e}", self.lang.t("Không đổi tên được", "Rename failed"))),
        }
    }

    fn make_props(&self, paths: Vec<PathBuf>, ctx: &Context) -> Props {
        let l = self.lang;
        let mut info = Vec::new();
        if paths.len() == 1 {
            let p = &paths[0];
            let md = std::fs::metadata(p).ok();
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(p));
            info.push((l.t("Tên", "Name").to_string(), name));
            let kind = if md.as_ref().is_some_and(|m| m.is_dir()) {
                l.t("Thư mục", "Folder").to_string()
            } else {
                p.extension()
                    .map(|e| format!("{} {}", e.to_string_lossy().to_uppercase(), l.t("(tệp)", "file")))
                    .unwrap_or_else(|| l.t("Tệp", "File").to_string())
            };
            info.push((l.t("Loại", "Type").to_string(), kind));
            info.push((
                l.t("Vị trí", "Location").to_string(),
                p.parent().map(display_path).unwrap_or_default(),
            ));
            if let Some(m) = &md {
                let secs = |t: std::io::Result<std::time::SystemTime>| {
                    t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64)
                };
                info.push((l.t("Ngày tạo", "Created").to_string(), format_date(secs(m.created()))));
                info.push((l.t("Ngày sửa", "Modified").to_string(), format_date(secs(m.modified()))));
                info.push((l.t("Lần truy cập", "Accessed").to_string(), format_date(secs(m.accessed()))));
                info.push((l.t("Thuộc tính", "Attributes").to_string(), attr_text(p, m, l)));
            }
            if let Ok(t) = std::fs::read_link(p) {
                info.push((l.t("Liên kết tới", "Link target").to_string(), display_path(&t)));
            }
        } else {
            info.push((l.t("Đã chọn", "Selected").to_string(), format!("{} {}", paths.len(), l.t("mục", "items"))));
        }
        let size = Arc::new(SizeState::default());
        fsx::spawn_size(paths.clone(), size.clone(), ctx.clone());
        let (details, motw) = if paths.len() == 1 { file_details(&paths[0], l) } else { (Vec::new(), None) };
        Props { paths, size, info, tab: 0, details, motw }
    }

    fn run(&mut self, act: Act, ctx: &Context) {
        if self.tab().arc.is_some()
            && matches!(
                act,
                Act::Cut(_) | Act::Copy(_) | Act::Paste(_) | Act::Rename(_) | Act::Trash(_) | Act::Delete(_) | Act::MakeLink(..) | Act::MakeShortcut(_) | Act::Zip(_) | Act::TarGz(_) | Act::Compress7z(..) | Act::ZipPw(..)
            )
        {
            self.toast(self.lang.t("Đang xem bên trong file nén (chỉ đọc). Dùng \"Trích xuất\" hoặc kéo ra ngăn bên.", "Browsing inside an archive (read-only). Use \"Extract\" or drag to the other pane."));
            return;
        }
        match act {
            Act::Navigate(p) => {
                if p.is_file() {
                    self.run(Act::Open(p), ctx);
                } else {
                    self.rename = None;
                    self.tab().navigate(p, ctx);
                }
            }
            Act::OpenExternal(p) => {
                if !winsys::open_default(&p) {
                    self.toast(self.lang.t("Không mở được tệp", "Couldn't open the file"));
                }
            }
            Act::ExtractArc(paths) => self.extract_from_archive(paths, None, ctx),
            Act::Open(p) if archivefs::split(&p).is_some() => {
                let (arc, inner) = archivefs::split(&p).unwrap();
                let is_dir_entry = self.tab().entries.iter().any(|e| e.path == p && e.is_dir);
                if inner.is_empty() || is_dir_entry {
                    self.rename = None;
                    self.tab().navigate(p, ctx);
                } else {
                    self.open_from_archive(arc, inner, &p);
                }
            }
            Act::Open(p) => {
                if p.is_dir() {
                    self.rename = None;
                    self.tab().navigate(p, ctx);
                } else if !winsys::open_default(&p) {
                    self.toast(self.lang.t("Không mở được tệp", "Couldn't open the file"));
                }
            }
            Act::OpenWith(p) => {
                winsys::open_with(&p);
            }
            Act::NewTab(p) => {
                let p = p.or_else(|| Some(self.tab().path.clone()));
                self.new_tab(p, ctx);
            }
            Act::DupTab(i) => {
                if let Some(t) = self.tabs.get(i) {
                    let p = t.path.clone();
                    self.new_tab(Some(p), ctx);
                }
            }
            Act::CloseOthers(i) => {
                if i < self.tabs.len() && self.tabs.len() > 1 {
                    for t in &mut self.tabs {
                        t.cancel_search();
                    }
                    let keep = self.tabs.remove(i);
                    self.tabs = vec![keep];
                    self.active = 0;
                    self.split = None;
                    self.rename = None;
                }
            }
            Act::MoveTab(i, d) => {
                let j = i as i64 + d as i64;
                if j >= 0 && (j as usize) < self.tabs.len() && i < self.tabs.len() {
                    let j = j as usize;
                    self.tabs.swap(i, j);
                    if self.active == i {
                        self.active = j;
                    } else if self.active == j {
                        self.active = i;
                    }
                    self.split = None;
                }
            }
            Act::MoveTabTo(from, to) => {
                if from < self.tabs.len() && to < self.tabs.len() && from != to {
                    let t = self.tabs.remove(from);
                    self.tabs.insert(to, t);
                    self.active = crate::sendto::active_after_move(self.active, from, to);
                    self.split = None;
                }
            }
            Act::SendTo(item, paths) => {
                if paths.is_empty() || paths.len() > 500 {
                    return;
                }
                match crate::sendto::resolve(&item) {
                    crate::sendto::Target::Folder(dest) => self.start_transfer(OpKind::Copy, paths, dest, ctx),
                    crate::sendto::Target::Program(exe) => {
                        let ok = std::process::Command::new(&exe).args(&paths).spawn().is_ok();
                        if !ok {
                            self.toast(self.lang.t("Không chạy được chương trình", "Could not start the program"));
                        }
                    }
                    crate::sendto::Target::Shell(lnk) => {
                        if !winsys::open_shortcut_with(&lnk, &paths) {
                            self.toast(self.lang.t("Không gửi được tới mục này", "Could not send to this item"));
                        }
                    }
                }
            }
            Act::NewWindow(p) => {
                let p = p.unwrap_or_else(|| self.tab().path.clone());
                let spawned = std::env::current_exe().ok().is_some_and(|exe| {
                    let mut c = std::process::Command::new(exe);
                    if !p.as_os_str().is_empty() {
                        c.arg(&p);
                    }
                    c.spawn().is_ok()
                });
                if !spawned {
                    self.toast(self.lang.t("Không mở được cửa sổ mới", "Couldn't open a new window"));
                }
            }
            Act::TreeToggle(p) => {
                if !self.tree_open.remove(&p) {
                    let kids = crate::tree::subdirs(&p, self.cfg.show_hidden);
                    self.tree_cache.insert(p.clone(), kids);
                    self.tree_open.insert(p);
                }
            }
            Act::OpenLog => {
                let lp = crate::log::path();
                if !lp.exists() {
                    crate::log::line("log opened");
                }
                winsys::open_in_explorer(&lp, true);
            }
            Act::CopyReport => {
                ctx.copy_text(crate::log::report());
                self.toast(self.lang.t("Đã sao chép thông tin lỗi, hãy dán vào báo cáo", "Copied diagnostic info; paste it into your report"));
            }
            Act::CloseTab(i) => {
                if self.tabs.len() > 1 && i < self.tabs.len() {
                    self.tabs[i].cancel_search();
                    let gone = self.tabs.remove(i);
                    if !gone.path.as_os_str().is_empty() && gone.arc.is_none() {
                        self.closed_tabs.push(gone.path);
                        if self.closed_tabs.len() > 20 {
                            self.closed_tabs.remove(0);
                        }
                    }
                    self.split = None;
                    if self.active > i || self.active >= self.tabs.len() {
                        self.active = self.active.saturating_sub(1);
                    }
                    self.rename = None;
                }
            }
            Act::SwitchTab(i) => {
                if i < self.tabs.len() && i != self.active {
                    self.active = i;
                    if let Some(sp) = &mut self.split {
                        if let Some(side) = sp.iter().position(|&t| t == i) {
                            self.focus_side = side;
                        } else {
                            sp[self.focus_side] = i;
                        }
                    }
                    self.rename = None;
                    self.addr_edit = None;
                    self.tabs[i].reload(true, ctx);
                }
            }
            Act::Click(i, ctrl, shift) => self.tab().click(i, ctrl, shift),
            Act::ClearSel => self.tab().clear_selection(),
            Act::SelectAll => self.tab().select_all(),
            Act::InvertSel => self.tab().invert_selection(),
            Act::ReopenTab => match self.closed_tabs.pop() {
                Some(p) => self.new_tab(Some(p), ctx),
                None => self.toast(self.lang.t("Không có tab nào để mở lại", "No closed tab to reopen")),
            },
            Act::Copy(p) => self.set_clipboard(p, false),
            Act::Cut(p) => self.set_clipboard(p, true),
            Act::Paste(dest) => {
                let dest = dest.unwrap_or_else(|| self.tab().path.clone());
                if dest.as_os_str().is_empty() {
                    return;
                }
                if let Some((paths, cut)) = self.clipboard_paths() {
                    let kind = if cut { OpKind::Move } else { OpKind::Copy };
                    self.start_transfer(kind, paths, dest, ctx);
                    if cut {
                        self.clip.clear();
                        self.clip_cut = false;
                    }
                }
            }
            Act::CopyPath(paths) => {
                let s = paths.iter().map(|p| format!("\"{}\"", display_path(p))).collect::<Vec<_>>().join("\n");
                ctx.copy_text(s);
            }
            Act::Rename(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.rename = Some(Rename { path: p, text: name, fresh: true });
            }
            Act::CommitRename(t) => self.rename_commit(t, ctx),
            Act::CancelRename => self.rename = None,
            Act::Trash(p) => {
                if self.cfg.confirm_trash {
                    self.dialog = Some(Dialog::ConfirmDelete(p, false));
                } else {
                    self.start_delete(false, p, ctx);
                }
            }
            Act::Delete(p) => self.dialog = Some(Dialog::ConfirmDelete(p, true)),
            Act::ConfirmedDelete(p, perm) => self.start_delete(perm, p, ctx),
            Act::NewFolder | Act::NewFile | Act::NewFrom(_) => unreachable!(),
            Act::BatchRename(paths) => {
                let items: Vec<(PathBuf, bool)> = paths.into_iter().map(|p| { let d = p.is_dir(); (p, d) }).collect();
                if items.len() < 2 {
                    if let Some((p, _)) = items.into_iter().next() {
                        self.acts.push(Act::Rename(p));
                    }
                } else {
                    self.batch = Some(BatchState { items, opts: crate::batch::Opts::default() });
                }
            }
            Act::Command(id) => self.run_command(id, ctx),
            Act::SetGroup(g) => {
                let t = self.tab();
                t.group = g;
                t.rebuild_view(true);
            }
            Act::SetFilterToken(key, val) => {
                let t = self.tab();
                t.filter = crate::query::set_token(&t.filter, key, &val);
                t.rebuild_view(true);
            }
            Act::SaveSearch => {
                let q = self.tab().filter.trim().to_string();
                if !q.is_empty() && !self.cfg.saved_searches.contains(&q) {
                    self.cfg.saved_searches.push(q);
                    self.toast(self.lang.t("Đã lưu tìm kiếm", "Search saved"));
                }
            }
            Act::RunSaved(q) => {
                let t = self.tab();
                if !t.is_this_pc() {
                    t.filter = q.clone();
                    t.start_search(q, ctx);
                }
            }
            Act::DeleteSaved(q) => self.cfg.saved_searches.retain(|x| *x != q),
            Act::SetTag(paths, idx) => {
                for p in &paths {
                    let k = crate::tags::set(p, idx);
                    if idx == 0 {
                        self.cfg.tags.remove(&k);
                    } else {
                        self.cfg.tags.insert(k, idx);
                    }
                }
            }
            Act::Checksum(p) => {
                if !p.is_file() {
                    return;
                }
                let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                if std::fs::metadata(&p).map(|m| crate::fsx::is_cloud(&m)).unwrap_or(false) {
                    self.toast(self.lang.t("Tệp OneDrive chưa tải về - không tính để tránh tải xuống", "OneDrive placeholder - not hashed to avoid downloading it"));
                    return;
                }
                let st = HashState { path: p.clone(), size, rx: None, cancel: Arc::new(AtomicBool::new(false)), done: Arc::new(Default::default()), result: None, paste: String::new() };
                let (tx, rx) = channel();
                let (cancel, done, ctx2) = (st.cancel.clone(), st.done.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let r = crate::hashx::hash_file(&p, &cancel, &done);
                    let _ = tx.send(r);
                    ctx2.request_repaint();
                });
                let mut st = st;
                st.rx = Some(rx);
                if let Some(old) = self.hash.replace(st) {
                    old.cancel.store(true, AO::Relaxed);
                }
            }
            Act::Duplicates => {
                let root = self.tab().path.clone();
                if root.as_os_str().is_empty() || self.tab().is_this_pc() {
                    self.toast(self.lang.t("Hãy mở một thư mục trước", "Open a folder first"));
                    return;
                }
                let st = DupState {
                    root: root.clone(),
                    rx: None,
                    cancel: Arc::new(AtomicBool::new(false)),
                    seen: Arc::new(Default::default()),
                    phase: Arc::new(Default::default()),
                    groups: Vec::new(),
                    marked: Default::default(),
                    scanned: false,
                };
                let (tx, rx) = channel();
                let (cancel, seen, phase, ctx2) = (st.cancel.clone(), st.seen.clone(), st.phase.clone(), ctx.clone());
                let hidden = self.cfg.show_hidden;
                std::thread::spawn(move || {
                    let g = crate::hashx::find_duplicates(&root, hidden, &cancel, &seen, &phase);
                    let _ = tx.send(g);
                    ctx2.request_repaint();
                });
                let mut st = st;
                st.rx = Some(rx);
                if let Some(old) = self.dups.replace(st) {
                    old.cancel.store(true, AO::Relaxed);
                }
            }
            Act::NetDrive => {
                let used: Vec<char> = self.drives.iter().filter_map(|d| d.path.to_string_lossy().chars().next()).map(|c| c.to_ascii_uppercase()).collect();
                let letter = winsys::free_letters(&used).last().copied().unwrap_or('Z');
                self.net = Some(NetState { letter, remote: String::new(), user: String::new(), password: String::new(), persistent: true, msg: None, rx: None });
            }
            Act::ColorRules => self.rules_open = true,
            Act::ShellProps(p) => {
                if !winsys::shell_properties(&p) {
                    self.toast(self.lang.t("Không mở được thuộc tính Windows", "Couldn't open the Windows properties"));
                }
            }
            Act::RunTool(id, paths) => {
                let ok = match (crate::othertools::tool(&id), id.as_str()) {
                    (Some(t), "defender") => paths.first().and_then(|p| crate::othertools::defender_cmdline(&t.exe, p)).is_some_and(|l| winsys::run_program(std::path::Path::new("cmd.exe"), &l, None)),
                    (Some(t), _) => crate::othertools::args_for(&id, &paths).is_some_and(|args| winsys::run_program(&t.exe, &args, paths[0].parent())),
                    _ => false,
                };
                if !ok {
                    self.toast(self.lang.t("Không chạy được chương trình này với tệp đã chọn", "Couldn't run that program on the selected items"));
                }
            }
            Act::ShellInvoke(paths, id) => {
                if self.hwnd == 0 || !crate::winshell::shell_invoke(self.hwnd, &paths, id) {
                    self.toast(self.lang.t("Không chạy được lệnh này (thử \"Thêm tùy chọn… (menu Windows)\")", "Couldn't run that command (try \"More options… (Windows menu)\")"));
                } else {
                    self.refresh_all(ctx);
                }
            }
            Act::OpenShell(dir, kind, admin) => {
                if dir.as_os_str().is_empty() || !winsys::open_shell(&dir, kind, admin) {
                    self.toast(self.lang.t("Không mở được cửa sổ dòng lệnh", "Couldn't open a command window"));
                }
            }
            Act::Security(p) => {
                let motw = crate::security::read_motw(&p);
                let (tx, rx) = std::sync::mpsc::channel();
                let pp = p.clone();
                let c = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::security::read_acl(&pp));
                    c.request_repaint();
                });
                self.sec = Some(SecState { path: p, motw, acl: None, rx: Some(rx) });
            }
            Act::Unblock(ps) => {
                let n = crate::security::unblock(&ps);
                self.toast(&if self.lang == Lang::Vi { format!("Đã bỏ chặn {n} tệp") } else { format!("Unblocked {n} file(s)") });
                if let Some(s) = self.sec.as_mut() {
                    s.motw = crate::security::read_motw(&s.path);
                }
            }
            Act::HexView(p) => {
                let page = crate::hexview::read_page(&p, 0);
                self.hexv = Some(HexState { path: p, offset: 0, goto: String::new(), page });
            }
            Act::AddBookmark => {
                let t = self.tab();
                if t.is_this_pc() || t.arc.is_some() {
                    return;
                }
                let path = t.path.to_string_lossy().into_owned();
                let name = t.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(&t.path));
                if let Some(i) = crate::bookmarks::index_of(&self.cfg.bookmarks, &path) {
                    crate::bookmarks::remove(&mut self.cfg.bookmarks, i);
                    self.toast(self.lang.t("Đã bỏ dấu trang", "Bookmark removed"));
                } else if crate::bookmarks::add(&mut self.cfg.bookmarks, &name, &path) {
                    self.toast(self.lang.t("Đã thêm dấu trang (chuột phải trong thanh bên để đổi tên)", "Bookmark added (right-click it in the sidebar to rename)"));
                } else {
                    self.toast(self.lang.t("Không thêm được dấu trang (đã đủ 100?)", "Couldn't add the bookmark (limit of 100?)"));
                }
            }
            Act::BookmarkEdit(i) => {
                if let Some(b) = self.cfg.bookmarks.get(i) {
                    self.bm_edit = Some((i, b.name.clone(), true));
                }
            }
            Act::BookmarkRename(i, n) => {
                crate::bookmarks::rename(&mut self.cfg.bookmarks, i, &n);
            }
            Act::BookmarkDelete(i) => {
                crate::bookmarks::remove(&mut self.cfg.bookmarks, i);
            }
            Act::WorkspaceAsk => self.ws_name = Some((String::new(), true)),
            Act::WorkspaceSave(name) => {
                let tabs: Vec<String> = self.tabs.iter().map(|t| t.path.to_string_lossy().into_owned()).collect();
                if crate::bookmarks::save_workspace(&mut self.cfg.workspaces, &name, &tabs) {
                    self.toast(self.lang.t("Đã lưu nhóm tab", "Tab group saved"));
                } else {
                    self.toast(self.lang.t("Không lưu được nhóm tab (tên trống hoặc đủ 30 nhóm)", "Couldn't save the tab group (empty name or 30 groups)"));
                }
            }
            Act::WorkspaceOpen(i) => {
                if let Some(w) = self.cfg.workspaces.get(i).cloned() {
                    let first = self.tabs.len();
                    for p in w.tabs {
                        let pb = PathBuf::from(&p);
                        self.new_tab(Some(pb), ctx);
                    }
                    if first < self.tabs.len() {
                        self.run(Act::SwitchTab(first), ctx);
                    }
                }
            }
            Act::WorkspaceDelete(i) => {
                if i < self.cfg.workspaces.len() {
                    self.cfg.workspaces.remove(i);
                }
            }
            Act::DiskUsage => {
                let t = self.tab();
                if t.path.as_os_str().is_empty() || t.is_this_pc() || t.arc.is_some() {
                    self.toast(self.lang.t("Hãy mở một thư mục trước", "Open a folder first"));
                    return;
                }
                let root = t.path.clone();
                self.disk_start(root, ctx);
            }
            Act::DiskDrill(p) => self.disk_start(p, ctx),
            Act::SelectPattern => self.selpat = Some((String::new(), true)),
            Act::SelectSameExt => {
                let n = self.tab().select_same_ext();
                if n == 0 {
                    self.toast(self.lang.t("Hãy chọn một mục trước", "Select an item first"));
                } else {
                    self.toast(format!("{} {}", n, self.lang.t("mục cùng loại", "items of the same type")));
                }
            }
            Act::TransferTo(mv, src) => {
                if src.is_empty() {
                    return;
                }
                let start = self.tabs.iter().enumerate().filter(|(i, t)| *i != self.active && !t.path.as_os_str().is_empty() && t.arc.is_none()).map(|(_, t)| t.path.clone()).next().unwrap_or_else(|| self.tab().path.clone());
                self.xfer = Some(XferDlg { mv, src, text: display_path(&start), first: true, cache_for: PathBuf::new(), subs: vec![] });
            }
            Act::SafelyRemove => {
                if !winsys::safely_remove_dialog() {
                    self.toast(self.lang.t("Chỉ có trên Windows", "Windows only"));
                }
            }
            Act::MakeShortcut(target) => {
                let link = crate::shortcut::link_path(&target);
                match crate::shortcut::create(&target, &link) {
                    Ok(()) => {
                        self.push_undo(UndoItem::Created(vec![link.clone()]));
                        self.toast(self.lang.t("Đã tạo lối tắt", "Shortcut created"));
                        self.tab().reload(true, &ctx);
                    }
                    Err(e) => self.toast(format!("{}: {e}", self.lang.t("Không tạo được lối tắt", "Could not create shortcut"))),
                }
            }
            Act::MakeLink(kind, target) => {
                let link = crate::links::link_path(&target);
                let name = link.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                match crate::links::make_link(kind, &target, &link) {
                    Ok(()) => {
                        self.toast(format!("{}: {}", self.lang.t("Đã tạo liên kết", "Link created"), name));
                        self.tab().reload(true, &ctx);
                    }
                    Err(e) => self.toast(format!("{}: {}", self.lang.t("Không tạo được liên kết (symlink cần Developer Mode hoặc quyền Admin)", "Could not create link (symlinks need Developer Mode or Admin)"), e)),
                }
            }
            Act::Diff(x, y) => {
                let (tx, rx) = channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let (c2, ctx2, (x2, y2)) = (cancel.clone(), ctx.clone(), (x.clone(), y.clone()));
                std::thread::spawn(move || {
                    let _ = tx.send(crate::filediff::compare(&x2, &y2, &c2));
                    ctx2.request_repaint();
                });
                if let Some(old) = self.diff.replace(DiffState { a: x, b: y, rx: Some(rx), cancel, outcome: None, only_changes: true }) {
                    old.cancel.store(true, AO::Relaxed);
                }
            }
            Act::SplitFile(p) => {
                let total = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                self.splitter = Some(SplitState { path: p, join: false, size_mb: "100".into(), rx: None, cancel: Arc::new(AtomicBool::new(false)), done: Arc::new(Default::default()), total, msg: None });
            }
            Act::JoinFile(p) => {
                if let Some(base) = crate::splitjoin::base_of_first_part(&p) {
                    let total: u64 = crate::splitjoin::find_parts(&base).iter().map(|x| std::fs::metadata(x).map(|m| m.len()).unwrap_or(0)).sum();
                    self.splitter = Some(SplitState { path: p, join: true, size_mb: String::new(), rx: None, cancel: Arc::new(AtomicBool::new(false)), done: Arc::new(Default::default()), total, msg: None });
                }
            }
            Act::NetUnmap(l) => {
                let r = winsys::unmap_drive(l, false);
                self.toast(match r {
                    Ok(()) => format!("{}: {}", l, self.lang.t("đã ngắt kết nối", "disconnected")),
                    Err(e) => e,
                });
            }
            Act::FlatView => {
                let t = self.tab();
                let q = "kind:file *".to_string();
                t.filter = q.clone();
                t.start_search(q, ctx);
            }
            Act::Compare => match self.split {
                Some(sp) if sp.iter().all(|&t| t < self.tabs.len()) => {
                    let (l, r) = (self.tabs[sp[0]].path.clone(), self.tabs[sp[1]].path.clone());
                    if l.as_os_str().is_empty() || r.as_os_str().is_empty() {
                        self.toast(self.lang.t("Hãy mở một thư mục ở mỗi ngăn", "Open a folder in each pane"));
                    } else {
                        let mut st = CompareState {
                            left: l,
                            right: r,
                            rows: Vec::new(),
                            scan_rx: None,
                            apply_rx: None,
                            cancel: Arc::new(Default::default()),
                            done: Arc::new(Default::default()),
                            apply_total: 0,
                        };
                        Self::start_compare_scan(&mut st, ctx);
                        self.compare = Some(st);
                    }
                }
                _ => self.toast(self.lang.t("Bật chia đôi cửa sổ trước (Ctrl+\\)", "Turn on dual pane first (Ctrl+\\)")),
            },
            Act::TarGz(paths) => {
                let Some(first) = paths.first() else { return };
                let Some(dir) = first.parent().map(|p| p.to_path_buf()) else { return };
                let stem = if paths.len() == 1 {
                    first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into())
                } else {
                    dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into())
                };
                let dest = Self::unique_new(&dir, &stem, ".tar.gz");
                let title = format!("{} {}", self.lang.t("Nén", "Compressing"), dest.file_name().unwrap_or_default().to_string_lossy());
                let id = self.new_op_id();
                self.ops.push(ops::spawn_targz(id, paths, dest, title, ctx.clone()));
                self.ops_hidden = false;
            }
            Act::CloudPin(paths, pin) => {
                let n = ops::set_pin(&paths, pin);
                if n == 0 {
                    self.toast(self.lang.t("Không đổi được trạng thái OneDrive", "Couldn't change the OneDrive state"));
                } else if pin {
                    self.toast(self.lang.t("OneDrive sẽ giữ trên thiết bị này", "OneDrive will keep it on this device"));
                } else {
                    self.toast(self.lang.t("OneDrive sẽ giải phóng dung lượng", "OneDrive will free up space"));
                }
                self.refresh_all(ctx);
            }
            Act::RunAdmin(p) => {
                if !winsys::run_as_admin(&p) {
                    self.toast(self.lang.t("Không chạy được với quyền Quản trị", "Couldn't run as administrator"));
                }
            }
            Act::TerminalAdmin => {
                let p = self.tab().path.clone();
                if p.as_os_str().is_empty() || !winsys::open_terminal_admin(&p) {
                    self.toast(self.lang.t("Không mở được terminal", "Couldn't open a terminal"));
                }
            }
            Act::BuildIndex => {
                let p = self.tab().path.clone();
                match crate::mft::drive_of(&p) {
                    None => self.toast(self.lang.t("Hãy mở một thư mục trên ổ đĩa cục bộ trước", "Open a folder on a local drive first")),
                    Some(d) if self.index_rx.is_some() => {
                        let _ = d;
                        self.toast(self.lang.t("Đang lập chỉ mục, vui lòng đợi", "An index is already being built"));
                    }
                    Some(d) => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.index_rx = Some(rx);
                        self.toast(format!("{} {d}:…", self.lang.t("Đang lập chỉ mục ổ", "Indexing drive")));
                        let ctx2 = ctx.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::mft::build(d).map(|n| (d, n)));
                            ctx2.request_repaint();
                        });
                    }
                }
            }
            Act::DropIndex => {
                let p = self.tab().path.clone();
                if let Some(d) = crate::mft::drive_of(&p) {
                    crate::mft::forget(d);
                    self.toast(format!("{} {d}:", self.lang.t("Đã xoá chỉ mục ổ", "Dropped the index of drive")));
                }
            }
            Act::CheckUpdate => {
                let repo = env!("CARGO_PKG_REPOSITORY");
                if repo.contains("YOUR-USER") {
                    self.toast(self.lang.t("Hãy đặt repository thật trong Cargo.toml trước (xem GITHUB_SETUP.md)", "Set your real repository in Cargo.toml first (see GITHUB_SETUP.md)"));
                } else if !winsys::open_default(std::path::Path::new(&format!("{repo}/releases/latest"))) {
                    self.toast(self.lang.t("Không mở được trình duyệt", "Couldn't open the browser"));
                }
            }
            Act::UserEdit => {
                let p = crate::user::file_path();
                if !p.exists() {
                    if let Some(d) = p.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(&p, crate::user::TEMPLATE);
                }
                if !winsys::open_default(&p) {
                    self.toast(self.lang.t("Không mở được user.json", "Couldn't open user.json"));
                }
            }
            Act::UserReload => {
                self.user = crate::user::User::load();
                self.apply_theme(ctx);
                let msg = if self.user.errors.is_empty() {
                    self.lang.t("Đã tải lại tuỳ biến", "Customisation reloaded").to_string()
                } else {
                    format!("user.json: {}", self.user.errors.join("; "))
                };
                self.toast(msg);
            }
            Act::UserCmd(id) => {
                let sel = self.tab().selected_paths();
                let cwd = self.tab().path.clone();
                match self.user.command(id).map(|c| crate::user::run(c, &sel, &cwd)) {
                    Some(Ok(_)) => {}
                    Some(Err(e)) => self.toast(format!("{}: {e}", self.lang.t("Lệnh lỗi", "Command failed"))),
                    None => {}
                }
            }
            Act::ToggleSplit => {
                if self.split.is_some() {
                    self.split = None;
                } else {
                    let p = self.tab().path.clone();
                    let cur = self.active;
                    self.run(Act::NewTab(Some(p)), ctx);
                    let other = self.active;
                    self.split = Some([cur, other]);
                    self.focus_side = 1;
                }
            }
            Act::ToOtherPane(is_move) => {
                if let Some(sp) = self.split {
                    let other = sp[self.focus_side ^ 1].min(self.tabs.len() - 1);
                    let dest = self.tabs[other].path.clone();
                    let paths = self.tab().selected_paths();
                    if !paths.is_empty() && !dest.as_os_str().is_empty() {
                        self.acts.push(Act::DropOn { paths, dest, ctrl: !is_move, shift: is_move });
                    }
                }
            }
            Act::Undo => self.step_history(true, ctx),
            Act::Redo => self.step_history(false, ctx),
            Act::SetView(v) => self.cfg.view_mode = v,
            Act::TogglePreview => self.cfg.preview = !self.cfg.preview,
            Act::SetAccent(i) => {
                self.cfg.accent = i;
                self.apply_theme(ctx);
            }
            Act::SetGlass(on) => {
                self.cfg.glass = on;
                self.apply_theme(ctx);
                ctx.send_viewport_cmd(egui::ViewportCommand::Transparent(on));
                self.apply_os_glass(ctx);
            }
            Act::SetTitlebar(t) => {
                self.cfg.titlebar = t;
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(t == 0));
            }
            Act::ShellMenu(paths, shift) => {
                if self.hwnd != 0 && !paths.is_empty() {
                    let at = crate::winshell::cursor_pos();
                    match crate::winshell::shell_menu(self.hwnd, &paths, at, shift) {
                        crate::winshell::MenuResult::Rename => self.acts.push(Act::Rename(paths[0].clone())),
                        crate::winshell::MenuResult::Delete => self.acts.push(Act::Trash(paths)),
                        crate::winshell::MenuResult::Invoked => self.refresh_all(ctx),
                        crate::winshell::MenuResult::None => {}
                    }
                } else {
                    self.toast(self.lang.t("Menu hệ thống chỉ có trên Windows", "The system menu is only available on Windows"));
                }
            }
            Act::ShellBgMenu(shift) => {
                let dir = self.tab().path.clone();
                if self.hwnd != 0 && !dir.as_os_str().is_empty() {
                    let at = crate::winshell::cursor_pos();
                    if crate::winshell::shell_background_menu(self.hwnd, &dir, at, shift) == crate::winshell::MenuResult::Invoked {
                        self.refresh_all(ctx);
                    }
                }
            }
            Act::Zip(paths) => self.zip_to(paths, String::new(), ctx),
            Act::ZipPw(paths, pw) => self.zip_to(paths, pw, ctx),
            Act::AskZipCompress(paths) => {
                self.pw_text.clear();
                self.dialog = Some(Dialog::CompressZip(paths));
            }
            Act::Unzip(p) => self.extract(p, String::new(), ctx),
            Act::UnzipPw(p, pw) => self.extract(p, pw, ctx),
            Act::Ask7zExtract(p) => {
                self.pw_text.clear();
                self.dialog = Some(Dialog::Extract7z(p));
            }
            Act::Ask7zCompress(paths) => {
                self.pw_text.clear();
                self.dialog = Some(Dialog::Compress7z(paths));
            }
            Act::Compress7z(paths, pw) => {
                let Some(first) = paths.first() else { return };
                let Some(dir) = first.parent().map(|p| p.to_path_buf()) else { return };
                let stem = if paths.len() == 1 {
                    first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into())
                } else {
                    dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into())
                };
                let dest = Self::unique_new(&dir, &stem, ".7z");
                let title = format!("{} {}", self.lang.t("Nén", "Compressing"), dest.file_name().unwrap_or_default().to_string_lossy());
                let id = self.new_op_id();
                self.ops.push(ops::spawn_7z(id, paths, dest, pw, title, ctx.clone()));
                self.ops_hidden = false;
            }
            Act::Pin(p) => {
                let s = p.to_string_lossy().into_owned();
                if !self.cfg.pinned.contains(&s) {
                    self.cfg.pinned.push(s);
                }
            }
            Act::Unpin(p) => {
                let s = p.to_string_lossy().into_owned();
                self.cfg.pinned.retain(|x| *x != s);
            }
            Act::Props(p) => {
                let pr = self.make_props(p, ctx);
                self.dialog = Some(Dialog::Props(pr));
            }
            Act::Refresh => {
                crate::foldersize::clear();
                crate::gitx::invalidate();
                self.tab().reload(true, ctx)
            }
            Act::Terminal => {
                let p = self.tab().path.clone();
                if !p.as_os_str().is_empty() && !winsys::open_terminal(&p) {
                    self.toast(self.lang.t("Không mở được terminal", "Couldn't open a terminal"));
                }
            }
            Act::Explorer(p) => {
                let target = p.map(|p| (p, true)).unwrap_or_else(|| (self.tab().path.clone(), false));
                winsys::open_in_explorer(&target.0, target.1);
            }
            Act::Sort(c) => {
                let t = self.tab();
                t.set_sort(c);
                let (col, asc) = (t.sort_col, t.sort_asc);
                self.cfg.sort_col = col.to_u8();
                self.cfg.sort_asc = asc;
            }
            Act::DropOn { paths, dest, ctrl, shift } => {
                if paths.iter().any(|p| *p == dest) {
                    return;
                }
                let first = paths.first().cloned().unwrap_or_default();
                let same_drive = Self::drive_of(&first) == Self::drive_of(&dest);
                let copy = ctrl || (!shift && !same_drive);
                self.start_transfer(if copy { OpKind::Copy } else { OpKind::Move }, paths, dest, ctx);
            }
            Act::Back => self.tab().go_back(ctx),
            Act::Forward => self.tab().go_forward(ctx),
            Act::Up => self.tab().go_up(ctx),
            Act::StartSearch => {
                let t = self.tab();
                let q = t.filter.clone();
                t.start_search(q, ctx);
            }
            Act::EndSearch => {
                let t = self.tab();
                t.filter.clear();
                if t.search.is_some() {
                    t.end_search(ctx);
                } else {
                    t.rebuild_view(true);
                }
            }
            Act::SetScale(s) => {
                self.cfg.ui_scale = (s * 20.0).round() / 20.0;
                self.cfg.ui_scale = self.cfg.ui_scale.clamp(0.7, 2.5);
                self.apply_theme(ctx);
            }
            Act::Shell(mode) => {
                let msg = match winsys::shell_integration(mode) {
                    Ok(()) => match mode {
                        winsys::ShellMode::AddMenu => self.lang.t("Đã thêm \"Mở bằng FastExplorer\" vào menu thư mục", "Added \"Open with FastExplorer\" to folder menus").to_string(),
                        winsys::ShellMode::MakeDefault => self.lang.t("Đã đặt làm trình mở thư mục mặc định (Explorer trong cửa sổ riêng vẫn như cũ)", "Set as the default folder opener (Explorer windows stay as they are)").to_string(),
                        winsys::ShellMode::Remove => self.lang.t("Đã gỡ tích hợp khỏi Windows", "Windows integration removed").to_string(),
                    },
                    Err(e) => format!("{}: {e}", self.lang.t("Không thực hiện được", "Failed")),
                };
                self.toast(msg);
            }
            Act::ToggleContrast => {
                self.cfg.high_contrast = !self.cfg.high_contrast;
                self.apply_theme(ctx);
            }
            Act::ToggleHidden => {
                self.cfg.show_hidden = !self.cfg.show_hidden;
            }
            Act::SetTheme(t) => {
                self.cfg.theme = t;
                self.apply_theme(ctx);
            }
            Act::SetLang(l) => {
                self.lang = l;
                self.cfg.lang = l.code().to_string();
                // refresh localized quick-access labels
                for (label, p, _) in self.quick.iter_mut() {
                    let _ = (label, p);
                }
            }
            Act::DismissOp(id) => self.ops.retain(|o| o.id != id),
            Act::PauseOp(id) => {
                if let Some(o) = self.ops.iter().find(|o| o.id == id) {
                    let p = &o.progress;
                    p.paused.store(!p.paused.load(AO::Relaxed), AO::Relaxed);
                }
            }
            Act::CancelOp(id) => {
                if let Some(o) = self.ops.iter().find(|o| o.id == id) {
                    o.progress.cancel.store(true, AO::Relaxed);
                }
            }
        }
    }

    /// New folder / new text file in the current directory, then start renaming it.
    fn create_new(&mut self, folder: bool, ctx: &Context) {
        let dir = self.tab().path.clone();
        if dir.as_os_str().is_empty() {
            return;
        }
        if self.tab().arc.is_some() {
            self.toast(self.lang.t("File nén chỉ đọc", "Archives are read-only"));
            return;
        }
        let p = if folder {
            Self::unique_new(&dir, self.lang.t("Thư mục mới", "New folder"), "")
        } else {
            Self::unique_new(&dir, self.lang.t("Tệp văn bản mới", "New Text Document"), ".txt")
        };
        let r = if folder { std::fs::create_dir(&p) } else { std::fs::File::create(&p).map(|_| ()) };
        match r {
            Ok(()) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.push_undo(UndoItem::Created(vec![p.clone()]));
                let t = self.tab();
                t.select_after_load = Some(p.clone());
                t.reload(true, ctx);
                self.rename = Some(Rename { path: p, text: name, fresh: true });
            }
            Err(e) => self.toast(format!("{}: {e}", self.lang.t("Không tạo được", "Couldn't create"))),
        }
    }

    fn disk_start(&mut self, root: PathBuf, ctx: &Context) {
        let cancel = Arc::new(AtomicBool::new(false));
        let seen: Arc<std::sync::atomic::AtomicU64> = Arc::new(Default::default());
        let (tx, rx) = channel();
        let (c2, s2, ctx2, r2, hidden) = (cancel.clone(), seen.clone(), ctx.clone(), root.clone(), self.cfg.show_hidden);
        std::thread::spawn(move || {
            let u = crate::diskusage::analyze(&r2, hidden, &c2, &s2);
            let _ = tx.send(u);
            ctx2.request_repaint();
        });
        let keep = self.disk.as_ref().and_then(|d| d.usage.clone());
        if let Some(old) = self.disk.replace(DiskState { root, rx: Some(rx), cancel, seen, usage: keep }) {
            old.cancel.store(true, AO::Relaxed);
        }
    }

    fn create_from(&mut self, tpl: &crate::newfile::Tpl, ctx: &Context) {
        let dir = self.tab().path.clone();
        if dir.as_os_str().is_empty() {
            return;
        }
        if self.tab().arc.is_some() {
            self.toast(self.lang.t("File nén chỉ đọc", "Archives are read-only"));
            return;
        }
        match crate::newfile::create(&dir, tpl, self.lang == Lang::Vi) {
            Ok(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.push_undo(UndoItem::Created(vec![p.clone()]));
                let t = self.tab();
                t.select_after_load = Some(p.clone());
                t.reload(true, ctx);
                self.rename = Some(Rename { path: p, text: name, fresh: true });
            }
            Err(e) => self.toast(format!("{}: {e}", self.lang.t("Không tạo được", "Couldn't create"))),
        }
    }

    /// (Re)apply acrylic / blur behind the window according to the config.
    pub fn apply_os_glass(&mut self, ctx: &Context) {
        if self.hwnd == 0 {
            return;
        }
        if self.cfg.titlebar == 1 && crate::winshell::ensure_frameless(self.hwnd) {
            crate::log::line("removed a native caption from the frameless window");
        }
        let ok = self.cfg.glass && crate::winshell::enable_glass(self.hwnd, ctx.theme() == egui::Theme::Dark);
        crate::theme::set_os_blur(ok);
    }

    /// Look for WSL on a worker thread (UNC paths can block for seconds).
    fn probe_wsl() -> Option<std::sync::mpsc::Receiver<PathBuf>> {
        #[cfg(windows)]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                for unc in [r"\\wsl.localhost", r"\\wsl$"] {
                    let p = PathBuf::from(unc);
                    if std::fs::read_dir(&p).is_ok() {
                        let _ = tx.send(p);
                        return;
                    }
                }
            });
            Some(rx)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// Keep a colour tag attached when an item is renamed.
    pub fn move_tag(&mut self, old: &Path, new: &Path) {
        if let Some((ko, kn, v)) = crate::tags::moved(old, new) {
            self.cfg.tags.remove(&ko);
            self.cfg.tags.insert(kn, v);
        }
    }

    fn zip_to(&mut self, paths: Vec<PathBuf>, pw: String, ctx: &Context) {
        let Some(first) = paths.first() else { return };
        let Some(dir) = first.parent().map(|p| p.to_path_buf()) else { return };
        let stem = if paths.len() == 1 {
            first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into())
        } else {
            dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "archive".into())
        };
        let dest = Self::unique_new(&dir, &stem, ".zip");
        let title = format!("{} {}", self.lang.t("Nén", "Compressing"), dest.file_name().unwrap_or_default().to_string_lossy());
        let id = self.new_op_id();
        self.ops.push(ops::spawn_zip(id, paths, dest, pw, title, ctx.clone()));
        self.ops_hidden = false;
    }

    /// Extract chosen items of the archive being browsed. `dest` None = other pane (if real) or next to the archive.
    fn extract_from_archive(&mut self, paths: Vec<PathBuf>, dest: Option<PathBuf>, ctx: &Context) {
        let mut by_arc: Vec<(PathBuf, Vec<String>)> = Vec::new();
        for p in &paths {
            if let Some((a, inner)) = archivefs::split(p) {
                if inner.is_empty() {
                    continue;
                }
                match by_arc.iter_mut().find(|(x, _)| *x == a) {
                    Some((_, v)) => v.push(inner),
                    None => by_arc.push((a, vec![inner])),
                }
            }
        }
        for (arc, inners) in by_arc {
            let dest = dest.clone().unwrap_or_else(|| {
                let other = self.split.and_then(|sp| self.tabs.get(sp[1 - self.focus_side]).map(|t| t.path.clone()));
                other.filter(|p| !p.as_os_str().is_empty() && archivefs::split(p).is_none()).unwrap_or_else(|| arc.parent().map(Path::to_path_buf).unwrap_or_default())
            });
            let title = format!("{} {}", self.lang.t("Trích xuất từ", "Extracting from"), arc.file_name().unwrap_or_default().to_string_lossy());
            let id = self.new_op_id();
            self.ops.push(ops::spawn_extract_arc(id, arc, inners, dest, title, ctx.clone()));
            self.ops_hidden = false;
        }
    }

    /// Double-click on a file inside an archive: extract it to a temp folder and open it.
    fn open_from_archive(&mut self, arc: PathBuf, inner: String, virt: &Path) {
        let size = self.tab().entries.iter().find(|e| e.path == virt).map(|e| e.size).unwrap_or(0);
        if size > 200 * 1024 * 1024 {
            self.toast(self.lang.t("Tệp lớn hơn 200 MB: dùng \"Trích xuất\" rồi mở", "File is over 200 MB: use \"Extract\", then open it"));
            return;
        }
        let tmp = archivefs::temp_dir().join(format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        match archivefs::extract(&arc, &[inner], &tmp, &AtomicBool::new(false), |_, _| {}) {
            Ok(made) => {
                if let Some(p) = made.first() {
                    if !winsys::open_default(p) {
                        self.toast(self.lang.t("Không mở được tệp", "Couldn't open the file"));
                    }
                }
            }
            Err(e) => self.toast(format!("{}: {e}", self.lang.t("Không đọc được từ file nén", "Couldn't read from the archive"))),
        }
    }

    fn extract(&mut self, p: PathBuf, pw: String, ctx: &Context) {
        let Some(dir) = p.parent().map(|p| p.to_path_buf()) else { return };
        let fname = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let tar = ops::is_tar_name(&fname);
        let sevenz = fname.to_lowercase().ends_with(".7z");
        let mut stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "extracted".into());
        if tar && stem.to_lowercase().ends_with(".tar") {
            stem.truncate(stem.len() - 4);
        }
        let dest = Self::unique_new(&dir, &stem, "");
        let title = format!("{} {}", self.lang.t("Giải nén", "Extracting"), p.file_name().unwrap_or_default().to_string_lossy());
        let id = self.new_op_id();
        self.ops.push(if sevenz {
            ops::spawn_un7z(id, p, dest, pw, title, ctx.clone())
        } else if tar {
            ops::spawn_untar(id, p, dest, title, ctx.clone())
        } else {
            ops::spawn_unzip(id, p, dest, pw, title, ctx.clone())
        });
        self.ops_hidden = false;
    }

    pub fn start_compare_scan(st: &mut CompareState, ctx: &Context) {
        st.cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        let (l, r, c, ctx) = (st.left.clone(), st.right.clone(), st.cancel.clone(), ctx.clone());
        std::thread::spawn(move || {
            let rows = crate::compare::diff(&l, &r, &c);
            let _ = tx.send(rows);
            ctx.request_repaint();
        });
        st.scan_rx = Some(rx);
    }

    /// Copy the differences in one direction on a worker thread.
    pub fn start_compare_apply(st: &mut CompareState, left_to_right: bool, ctx: &Context) {
        let rows: Vec<crate::compare::DiffRow> = crate::compare::copy_rows(&st.rows, left_to_right).into_iter().cloned().collect();
        if rows.is_empty() {
            return;
        }
        let (from, to) = if left_to_right { (st.left.clone(), st.right.clone()) } else { (st.right.clone(), st.left.clone()) };
        st.apply_total = rows.len();
        st.done.store(0, std::sync::atomic::Ordering::Relaxed);
        st.cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        let (done, cancel, ctx) = (st.done.clone(), st.cancel.clone(), ctx.clone());
        std::thread::spawn(move || {
            let failed = crate::compare::apply(&rows, &from, &to, &done, &cancel);
            let _ = tx.send(failed);
            ctx.request_repaint();
        });
        st.apply_rx = Some(rx);
    }

    fn run_command(&mut self, id: &'static str, ctx: &Context) {
        let sel = self.tab().selected_paths();
        let a = match id {
            "newtab" => Act::NewTab(None),
            "closetab" => Act::CloseTab(self.active),
            "copyto" => Act::TransferTo(false, self.tabs[self.active].selected_paths()),
            "moveto" => Act::TransferTo(true, self.tabs[self.active].selected_paths()),
            "sameext" => Act::SelectSameExt,
            "reopentab" => Act::ReopenTab,
            "invertsel" => Act::InvertSel,
            "newfolder" => Act::NewFolder,
            "newfile" => Act::NewFile,
            "refresh" => Act::Refresh,
            "selectall" => Act::SelectAll,
            "details" => Act::SetView(0),
            "icons" => Act::SetView(1),
            "gallery" => Act::SetView(2),
            "columns" => Act::SetView(3),
            "preview" => Act::TogglePreview,
            "split" => Act::ToggleSplit,
            "useredit" => Act::UserEdit,
            "update" => Act::CheckUpdate,
            "index" => Act::BuildIndex,
            "shellmenu" => Act::Shell(winsys::ShellMode::AddMenu),
            "shelldefault" => Act::Shell(winsys::ShellMode::MakeDefault),
            "shellremove" => Act::Shell(winsys::ShellMode::Remove),
            "zoomin" => Act::SetScale(self.cfg.ui_scale + 0.1),
            "zoomout" => Act::SetScale(self.cfg.ui_scale - 0.1),
            "zoomreset" => Act::SetScale(1.0),
            "contrast" => Act::ToggleContrast,
            "userreload" => Act::UserReload,
            _ if id.starts_with("user:") => Act::UserCmd(id),
            "compare" => Act::Compare,
            "duplicates" => Act::Duplicates,
            "netdrive" => Act::NetDrive,
            "colorrules" => Act::ColorRules,
            "selpattern" => Act::SelectPattern,
            "diskusage" => Act::DiskUsage,
            "safeeject" => Act::SafelyRemove,
            "flatview" => Act::FlatView,
            "checksum" if sel.len() == 1 => Act::Checksum(sel[0].clone()),
            "tagclear" if !sel.is_empty() => Act::SetTag(sel, 0),
            "terminaladmin" => Act::TerminalAdmin,
            "savesearch" => Act::SaveSearch,
            "groupkind" => Act::SetGroup(1),
            "groupdate" => Act::SetGroup(2),
            "groupsize" => Act::SetGroup(3),
            "groupnone" => Act::SetGroup(0),
            "hidden" => Act::ToggleHidden,
            "undo" => Act::Undo,
            "redo" => Act::Redo,
            "batch" => Act::BatchRename(sel),
            "zip" if !sel.is_empty() => Act::Zip(sel),
            "props" if !sel.is_empty() => Act::Props(sel),
            "terminal" => Act::Terminal,
            "powershell" => Act::OpenShell(self.tabs[self.active].path.clone(), 1, false),
            "cmd" => Act::OpenShell(self.tabs[self.active].path.clone(), 2, false),
            "glass" => Act::SetGlass(!self.cfg.glass),
            "dark" => Act::SetTheme(2),
            "light" => Act::SetTheme(1),
            _ => return,
        };
        self.acts.push(a);
        ctx.request_repaint();
    }

    /// Palette entries for `query`: (label, hint, command id or folder).
    pub fn palette_results(&self, query: &str) -> Vec<(String, String, Result<&'static str, PathBuf>)> {
        let q = query.trim().to_lowercase();
        // 0 = starts with, 1 = contains, 2 = letters in order
        let score = |hay: &str| -> Option<u8> {
            if q.is_empty() {
                return Some(0);
            }
            let h = hay.to_lowercase();
            if h.starts_with(&q) {
                return Some(0);
            }
            if h.contains(&q) {
                return Some(1);
            }
            let mut it = h.chars();
            q.chars().all(|c| it.any(|x| x == c)).then_some(2)
        };
        let mut scored: Vec<(u8, (String, String, Result<&'static str, PathBuf>))> = Vec::new();
        let mut out = Vec::new();
        for (id, vi, en) in COMMANDS {
            if let Some(s) = score(&format!("{vi} {en}")) {
                scored.push((s, (self.lang.t(vi, en).to_string(), self.lang.t("Lệnh", "Command").to_string(), Ok(*id))));
            }
        }
        for (id, name, _) in crate::user::menu_items() {
            if let Some(s) = score(&name) {
                scored.push((s, (name, self.lang.t("Lệnh của bạn", "Your command").to_string(), Ok(id))));
            }
        }
        let mut places: Vec<(String, PathBuf)> = Vec::new();
        for (l, p, _) in &self.quick {
            places.push((l.clone(), p.clone()));
        }
        for s in &self.cfg.pinned {
            let p = PathBuf::from(s);
            places.push((p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| s.clone()), p));
        }
        for s in &self.cfg.recent {
            let p = PathBuf::from(s);
            places.push((p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| s.clone()), p));
        }
        for d in &self.drives {
            places.push((if d.label.is_empty() { display_path(&d.path) } else { d.label.clone() }, d.path.clone()));
        }
        let mut seen = std::collections::HashSet::new();
        for (l, p) in places {
            if p.as_os_str().is_empty() || !seen.insert(p.clone()) {
                continue;
            }
            let full = display_path(&p);
            // folders are matched on their name first, path only as a weaker hit
            let s = score(&l).or_else(|| score(&full).map(|s| s.max(1)));
            if let Some(s) = s {
                scored.push((s, (l, full, Err(p))));
            }
        }
        scored.sort_by_key(|x| x.0);
        out.extend(scored.into_iter().map(|x| x.1));
        // typed path that exists
        let typed = PathBuf::from(query.trim());
        if query.trim().len() > 2 && typed.is_dir() && seen.insert(typed.clone()) {
            out.insert(0, (display_path(&typed), self.lang.t("Mở thư mục", "Open folder").to_string(), Err(typed)));
        }
        out.truncate(12);
        out
    }

    /// Track visited folders for the "Recent" list.
    fn track_recent(&mut self) {
        let p = self.tabs[self.active].path.clone();
        if p == self.last_recent || p.as_os_str().is_empty() || self.tabs[self.active].is_this_pc() {
            return;
        }
        self.last_recent = p.clone();
        let s = p.to_string_lossy().into_owned();
        self.cfg.recent.retain(|x| *x != s);
        self.cfg.recent.insert(0, s);
        self.cfg.recent.truncate(12);
    }

    /// Load preview data for the single selected item (cheap: header + first KB).
    fn update_preview(&mut self) {
        if !self.cfg.preview && !self.quick_look {
            return;
        }
        let t = &self.tabs[self.active];
        let sel = t.selected_paths();
        let target = if sel.len() == 1 { Some(sel[0].clone()) } else { None };
        match (&target, &self.preview) {
            (Some(p), Some(cur)) if cur.path == *p => return,
            (None, None) => return,
            _ => {}
        }
        self.preview = target.map(|p| {
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let mut data = PreviewData { path: p.clone(), text: None, dims: None, children: None, media: None, exif: Vec::new() };
            // reading a cloud-only file would make OneDrive download it
            let cloud_only = std::fs::symlink_metadata(&p).map(|m| crate::fsx::is_cloud(&m)).unwrap_or(false);
            if !cloud_only && crate::audiotag::handles(&ext) {
                if let Some(t) = crate::audiotag::read(&p) {
                    for (l, v) in [("Title", t.title), ("Artist", t.artist), ("Album", t.album)] {
                        if !v.is_empty() {
                            data.exif.push((l.to_string(), v));
                        }
                    }
                }
            }
            if cloud_only {
                // metadata only
            } else if p.is_dir() {
                data.children = std::fs::read_dir(&p).ok().map(|r| r.take(10_000).count());
            } else if crate::thumbs::is_image_ext(&ext) {
                data.dims = image::image_dimensions(&p).ok();
                if crate::exifx::handles(&ext) {
                    data.exif = crate::exifx::read(&p);
                }
            } else if crate::media::handles(&ext) {
                data.media = crate::media::probe(&p, &ext);
            } else if matches!(ext.as_str(), "txt" | "md" | "log" | "json" | "toml" | "yaml" | "yml" | "xml" | "csv" | "ini" | "cfg" | "rs" | "py" | "js" | "ts" | "html" | "css" | "c" | "cpp" | "h" | "java" | "cs" | "go" | "sh" | "bat" | "ps1" | "sql") {
                use std::io::Read;
                if let Ok(mut f) = std::fs::File::open(&p) {
                    let mut buf = vec![0u8; 16000];
                    let n = f.read(&mut buf).unwrap_or(0);
                    buf.truncate(n);
                    // cut on a char boundary instead of failing on a split UTF-8 sequence
                    let s = match String::from_utf8(buf) {
                        Ok(s) => Some(s),
                        Err(e) => {
                            let v = e.utf8_error().valid_up_to();
                            let b = e.into_bytes();
                            if v > 0 { String::from_utf8(b[..v].to_vec()).ok() } else { None }
                        }
                    };
                    data.text = s;
                }
            }
            data
        });
    }

    pub fn push_undo(&mut self, u: UndoItem) {
        self.undo.push(u);
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn refresh_all(&mut self, ctx: &Context) {
        for t in &mut self.tabs {
            if t.search.is_none() && !t.is_this_pc() {
                t.reload(true, ctx);
            }
        }
    }

    /// Undo (`back == true`) or redo the last recorded step.
    fn step_history(&mut self, back: bool, ctx: &Context) {
        let item = if back { self.undo.pop() } else { self.redo.pop() };
        let Some(item) = item else {
            self.toast(self.lang.t("Không có gì để hoàn tác", "Nothing to undo"));
            return;
        };
        match Self::exec_history(&item) {
            Ok(inverse) => {
                if back {
                    self.redo.push(inverse);
                } else {
                    self.undo.push(inverse);
                }
                self.refresh_all(ctx);
                self.toast(if back { self.lang.t("Đã hoàn tác", "Undone") } else { self.lang.t("Đã làm lại", "Redone") });
            }
            Err(e) => self.toast(format!("{}: {e}", self.lang.t("Không thực hiện được", "Couldn't do that"))),
        }
    }

    /// Perform one history item and return the item that reverses it.
    fn exec_history(item: &UndoItem) -> Result<UndoItem, String> {
        match item {
            UndoItem::Created(paths) => {
                let existing: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
                if existing.is_empty() {
                    return Err("items no longer exist".into());
                }
                trash::delete_all(&existing).map_err(|e| e.to_string())?;
                Ok(UndoItem::Trashed(existing))
            }
            UndoItem::Trashed(paths) => {
                let n = ops::restore_from_trash(paths)?;
                if n == 0 {
                    return Err("not found in the Recycle Bin".into());
                }
                Ok(UndoItem::Created(paths.clone()))
            }
            UndoItem::Moved(pairs) => {
                let mut done = Vec::new();
                for (from, to) in pairs {
                    if !to.exists() || from.exists() {
                        continue;
                    }
                    if let Some(p) = from.parent() {
                        let _ = std::fs::create_dir_all(p);
                    }
                    std::fs::rename(to, from).map_err(|e| format!("{}: {e}", to.display()))?;
                    done.push((to.clone(), from.clone()));
                }
                if done.is_empty() {
                    return Err("nothing to move back".into());
                }
                Ok(UndoItem::Moved(done))
            }
        }
    }

    pub fn save_config(&mut self) {
        self.cfg.tabs = self.tabs.iter().map(|t| t.path.to_string_lossy().into_owned()).collect();
        self.cfg.active_tab = self.active;
        self.cfg.save();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // Ctrl +/- /0 (built into egui) change the zoom factor: remember it
        let z = ui.ctx().zoom_factor();
        if (z - self.cfg.ui_scale).abs() > 0.005 {
            self.cfg.ui_scale = (z * 100.0).round() / 100.0;
        }
        let ctx = ui.ctx().clone();
        if !self.glass_done {
            self.glass_done = true;
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = frame.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    self.hwnd = w.hwnd.get();
                    crate::othertools::HWND.store(self.hwnd, AO::Relaxed);
                }
            }
            self.apply_os_glass(&ctx);
        }
        // the first frames matter most: a caption added later by the system would double the title bar
        if self.hwnd != 0 && self.cfg.titlebar == 1 && (ctx.cumulative_frame_nr() < 120 || ctx.cumulative_frame_nr() % 60 == 0) && crate::winshell::ensure_frameless(self.hwnd) {
            crate::log::line("removed a native caption from the frameless window");
        }
        self.frame_begin(&ctx);
        crate::colorrules::sync(&self.cfg.color_rules);
        crate::foldersize::set_focus(&self.tabs[self.active].path);
        crate::gitx::sync(if self.tabs[self.active].arc.is_some() { std::path::Path::new("") } else { &self.tabs[self.active].path }, &ctx);
        crate::foldersize::SUSPEND.store(self.tabs[self.active].arc.is_some(), AO::Relaxed);
        self.track_recent();
        self.update_preview();
        self.handle_keys(&ctx);

        self.draw(ui, &ctx);

        // NewFolder / NewFile need &mut self with ctx, handle before generic dispatch
        let mut rest = Vec::new();
        for a in std::mem::take(&mut self.acts) {
            match a {
                Act::NewFolder => self.create_new(true, &ctx),
                Act::NewFile => self.create_new(false, &ctx),
                Act::NewFrom(t) => self.create_from(&t, &ctx),
                other => rest.push(other),
            }
        }
        self.acts = rest;
        self.run_acts(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if crate::theme::glass() { [0.0, 0.0, 0.0, 0.0] } else { _visuals.panel_fill.to_normalized_gamma_f32() }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config();
    }
}

pub fn setup_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, path: &str, front: bool| {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.to_string(), Arc::new(egui::FontData::from_owned(bytes)));
            let list = fonts.families.entry(egui::FontFamily::Proportional).or_default();
            if front {
                list.insert(0, name.to_string());
            } else {
                list.push(name.to_string());
            }
        }
    };
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let f = |n: &str| format!("{win}\\Fonts\\{n}");
    add("segoe", &f("segoeui.ttf"), false);
    // development fallback (Linux): any font with Vietnamese coverage
    for p in ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"] {
        add("fallback_sans", p, false);
    }
    // fallbacks for CJK file names and symbols
    add("yahei", &f("msyh.ttc"), false);
    add("malgun", &f("malgun.ttf"), false);
    add("yugothic", &f("YuGothR.ttc"), false);
    add("symbols", &f("seguisym.ttf"), false);
    for (name, bytes, family) in [
        ("inter", &include_bytes!("../assets/Inter-Regular.ttf")[..], egui::FontFamily::Proportional),
        ("inter_semibold", &include_bytes!("../assets/Inter-SemiBold.ttf")[..], egui::FontFamily::Name("semibold".into())),
    ] {
        fonts.font_data.insert(name.to_string(), Arc::new(egui::FontData::from_static(bytes)));
        let list = fonts.families.entry(family).or_default();
        list.insert(0, name.to_string());
    }
    // semibold falls back to the regular families for glyphs Inter lacks (Vietnamese is covered)
    let base: Vec<String> = fonts.families[&egui::FontFamily::Proportional].iter().filter(|n| *n != "inter").cloned().collect();
    fonts.families.get_mut(&egui::FontFamily::Name("semibold".into())).unwrap().extend(base);
    ctx.set_fonts(fonts);
}


/// "Read-only, Hidden, System, Archive..." for the Properties window (Windows attribute bits; read-only elsewhere).
fn attr_text(_p: &Path, m: &std::fs::Metadata, l: Lang) -> String {
    let mut v: Vec<&str> = Vec::new();
    if m.permissions().readonly() {
        v.push(l.t("Chỉ đọc", "Read-only"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let a = m.file_attributes();
        for (bit, vi, en) in [
            (0x2, "Ẩn", "Hidden"),
            (0x4, "Hệ thống", "System"),
            (0x20, "Sẵn sàng lưu trữ", "Archive"),
            (0x800, "Nén NTFS", "NTFS-compressed"),
            (0x4000, "Mã hóa (EFS)", "Encrypted (EFS)"),
            (0x400, "Liên kết / điểm phân tích", "Link / reparse point"),
            (0x1000, "Ngoại tuyến (đám mây)", "Offline (cloud)"),
        ] {
            if a & bit != 0 {
                v.push(l.t(vi, en));
            }
        }
    }
    if v.is_empty() {
        "-".to_string()
    } else {
        v.join(", ")
    }
}

/// Rows for the Properties "Details" tab: image size and EXIF, audio tags, media facts, Mark of the Web.
fn file_details(p: &Path, l: Lang) -> (Vec<(String, String)>, Option<crate::security::Motw>) {
    let mut v: Vec<(String, String)> = Vec::new();
    let Ok(md) = std::fs::symlink_metadata(p) else { return (v, None) };
    if !md.is_file() || fsx::is_cloud(&md) {
        return (v, None);
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if crate::thumbs::is_image_ext(&ext) {
        if let Ok((w, h)) = image::image_dimensions(p) {
            v.push((l.t("Kích thước ảnh", "Image size").to_string(), format!("{w} × {h}")));
        }
        v.extend(crate::exifx::read(p));
    }
    if let Some(t) = crate::audiotag::read(p) {
        for (k, val) in [("Title", t.title), ("Artist", t.artist), ("Album", t.album)] {
            if !val.is_empty() {
                v.push((k.to_string(), val));
            }
        }
    }
    if crate::media::handles(&ext) {
        if let Some(m) = crate::media::probe(p, &ext) {
            if let Some(d) = m.duration {
                v.push((l.t("Thời lượng", "Duration").to_string(), crate::media::format_duration(d)));
            }
            if let Some((w, h)) = m.video {
                v.push((l.t("Độ phân giải", "Resolution").to_string(), format!("{w} × {h}")));
            }
            if let Some(c) = m.codec {
                v.push(("Codec".to_string(), c));
            }
            if let Some(a) = m.audio {
                v.push((l.t("Âm thanh", "Audio").to_string(), a));
            }
        }
    }
    (v, crate::security::read_motw(p))
}
