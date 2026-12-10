//! All drawing code.

use crate::app::{Act, App, Dialog, DragPaths, Rename};
use crate::fsx::SortCol;
use crate::icons::{self, Icon};
use crate::ops::Resolution;
use crate::util::{display_path, expand_input, format_date, format_size, Lang};
use crate::winsys::{DriveInfo, DriveKind};
use egui::{
    pos2, vec2, Align2, Color32, Context, CornerRadius, CursorIcon, FontId, Frame, Id, Key, Margin, Panel, Rect,
    Response, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering as AO;

const ROW_H: f32 = 28.0;
fn row_height(density: u8) -> f32 {
    match density {
        0 => 24.0,
        2 => 34.0,
        _ => ROW_H,
    }
}

fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

fn font_semibold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

fn text_w(ui: &Ui, s: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(s.to_owned(), font(size), Color32::WHITE).size().x
}

fn icon_btn(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), sense);
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let col = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color().gamma_multiply(0.5) };
    icons::paint(ui.painter(), rect.shrink(7.0), icon, col);
    resp.on_hover_text(tip)
}

fn cmd_btn(ui: &mut Ui, icon: Icon, label: &str, enabled: bool) -> Response {
    let w = 34.0 + text_w(ui, label, 13.5);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), sense);
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let col = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color().gamma_multiply(0.5) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(18.0, 18.0)), icon, col);
    ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, label, font(13.5), col);
    resp
}

fn menu_item(ui: &mut Ui, label: &str, shortcut: &str) -> bool {
    let w = ui.available_width().max(220.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let hot = resp.hovered() || resp.has_focus();
    let acc = App::accent(ui.visuals().dark_mode);
    if hot {
        // macOS-style: the item under the pointer is filled with the accent colour
        ui.painter().rect_filled(rect.shrink2(vec2(2.0, 0.0)), CornerRadius::same(6), acc);
    }
    let col = if hot { Color32::WHITE } else { ui.visuals().text_color() };
    let p = ui.painter();
    p.text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.0), col);
    if !shortcut.is_empty() {
        let sc = if hot { Color32::from_white_alpha(210) } else { ui.visuals().weak_text_color() };
        p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, shortcut, FontId::proportional(12.5), sc);
    }
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// Hover look for everything inside a menu (sub-menu buttons included): accent fill, white text.
fn menu_style(ui: &mut Ui) {
    let acc = App::accent(ui.visuals().dark_mode);
    let v = ui.visuals_mut();
    for w in [&mut v.widgets.hovered, &mut v.widgets.active] {
        w.weak_bg_fill = acc;
        w.bg_fill = acc;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    }
    v.widgets.open.weak_bg_fill = acc.gamma_multiply(0.55);
    v.widgets.open.bg_stroke = Stroke::NONE;
    v.widgets.open.fg_stroke = Stroke::new(1.0, Color32::WHITE);
}

/// A small non-clickable caption inside a menu.
fn menu_caption(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(ui.visuals().weak_text_color()));
}

/// Command-line submenu for folder `dir`.
fn shell_menu_items(ui: &mut Ui, lang: Lang, acts: &mut Vec<Act>, dir: &Path) {
    menu_style(ui);
    let items: [(&str, &str, u8, bool); 6] = [
        ("Windows Terminal", "Windows Terminal", 0, false),
        ("PowerShell", "PowerShell", 1, false),
        ("Dấu nhắc lệnh (CMD)", "Command Prompt (CMD)", 2, false),
        ("Windows Terminal (Admin)", "Windows Terminal (Admin)", 0, true),
        ("PowerShell (Admin)", "PowerShell (Admin)", 1, true),
        ("CMD (Admin)", "CMD (Admin)", 2, true),
    ];
    for (i, (vi, en, kind, admin)) in items.into_iter().enumerate() {
        if i == 3 {
            ui.separator();
        }
        if menu_item(ui, lang.t(vi, en), "") {
            acts.push(Act::OpenShell(dir.to_path_buf(), kind, admin));
        }
    }
}

/// "Other programs": programs found on this PC and entries other programs add to the Windows menu.
fn other_programs_menu(ui: &mut Ui, lang: Lang, acts: &mut Vec<Act>, paths: &[PathBuf], path: &Path, is_dir: bool) {
    menu_style(ui);
    ui.set_min_width(300.0);
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let audio = crate::audiotag::handles(&ext) || matches!(ext.as_str(), "wav" | "ogg" | "opus" | "wma" | "ape" | "wv" | "aac");
    let mut any = false;
    for t in crate::othertools::installed() {
        let (vi, en) = match t.id {
            "7zfm" => (format!("Mở bằng {} File Manager", t.name), format!("Open with {} File Manager", t.name)),
            "defender" => ("Quét bằng Microsoft Defender".to_string(), "Scan with Microsoft Defender".to_string()),
            "mbam" => (format!("Mở {}", t.name), format!("Open {}", t.name)),
            "mp3tag" if !(audio || is_dir) => continue,
            _ => (format!("Mở bằng {}", t.name), format!("Open with {}", t.name)),
        };
        if t.id == "mbam" || (t.id == "defender" && paths.len() != 1) {
            continue;
        }
        any = true;
        if menu_item(ui, if lang == Lang::Vi { &vi } else { &en }, "") {
            acts.push(Act::RunTool(t.id.to_string(), paths.to_vec()));
        }
    }
    if cfg!(windows) {
        let entries = crate::othertools::shell_entries(paths);
        if any && !entries.is_empty() {
            ui.separator();
        }
        for e in &entries {
            if e.header {
                menu_caption(ui, &e.label);
            } else if menu_item(ui, &format!("{}{}", if e.depth > 0 { "    " } else { "" }, e.label), "") {
                acts.push(Act::ShellInvoke(paths.to_vec(), e.id));
            }
        }
        if entries.is_empty() && !any {
            menu_caption(ui, lang.t("Không tìm thấy phần mềm nào bổ sung vào menu chuột phải.", "No program adds items to the context menu."));
        }
        ui.separator();
        menu_caption(ui, lang.t("Mục do 7-Zip, Bitdefender, Malwarebytes, Mp3tag… tự thêm vào Windows.", "Items added to Windows by 7-Zip, Bitdefender, Malwarebytes, Mp3tag…"));
    } else if !any {
        menu_caption(ui, lang.t("Chỉ có trên Windows.", "Windows only."));
    }
}

/// Paint highlight + collect drops for a widget that accepts dragged files.
fn drop_target(ui: &Ui, resp: &Response, dest: &Path, acts: &mut Vec<Act>) {
    if let Some(pl) = resp.dnd_hover_payload::<DragPaths>() {
        if !pl.0.iter().any(|p| p == dest) {
            let acc = App::accent(ui.visuals().dark_mode);
            ui.painter().rect_filled(resp.rect, CornerRadius::same(6), acc.gamma_multiply(0.25));
            ui.painter().rect_stroke(resp.rect, CornerRadius::same(6), Stroke::new(1.5, acc), StrokeKind::Inside);
        }
    }
    if let Some(pl) = resp.dnd_release_payload::<DragPaths>() {
        let m = ui.input(|i| i.modifiers);
        acts.push(Act::DropOn { paths: pl.0.clone(), dest: dest.to_path_buf(), ctrl: m.ctrl || m.command, shift: m.shift });
    }
}

/// Context menu shared by the details and icon views.
fn entry_menu(ui: &mut Ui, lang: Lang, acts: &mut Vec<Act>, paths: Vec<PathBuf>, path: &Path, is_dir: bool, ext: &str, can_paste: bool) {
    menu_style(ui);
    ui.set_min_width(260.0);
    let single = paths.len() == 1;
    let shift = ui.input(|i| i.modifiers.shift);
    if menu_item(ui, lang.t("Mở", "Open"), "Enter") {
        for p in &paths {
            acts.push(Act::Open(p.clone()));
        }
    }
    // inside an archive (read-only): only open / extract / copy path make sense
    if paths.iter().any(|p| crate::archivefs::split(p).is_some_and(|(a, inner)| a != *p && !inner.is_empty())) {
        if menu_item(ui, lang.t("Trích xuất…", "Extract…"), "") {
            acts.push(Act::ExtractArc(paths.clone()));
            ui.close();
        }
        if menu_item(ui, lang.t("Sao chép đường dẫn", "Copy as path"), "") {
            acts.push(Act::CopyPath(paths.clone()));
        }
        return;
    }
    if single && !is_dir && crate::archivefs::is_archive_name(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) && menu_item(ui, lang.t("Mở bằng ứng dụng mặc định", "Open with default app"), "") {
        acts.push(Act::OpenExternal(path.to_path_buf()));
    }
    if single && is_dir && menu_item(ui, lang.t("Mở trong tab mới", "Open in new tab"), "") {
        acts.push(Act::NewTab(Some(path.to_path_buf())));
    }
    if single && !is_dir && menu_item(ui, lang.t("Mở bằng…", "Open with…"), "") {
        acts.push(Act::OpenWith(path.to_path_buf()));
    }
    ui.separator();
    if menu_item(ui, lang.t("Cắt", "Cut"), "Ctrl+X") {
        acts.push(Act::Cut(paths.clone()));
    }
    if menu_item(ui, lang.t("Sao chép", "Copy"), "Ctrl+C") {
        acts.push(Act::Copy(paths.clone()));
    }
    if single && is_dir && can_paste && menu_item(ui, lang.t("Dán vào thư mục này", "Paste into folder"), "") {
        acts.push(Act::Paste(Some(path.to_path_buf())));
    }
    if menu_item(ui, lang.t("Sao chép đường dẫn", "Copy as path"), "") {
        acts.push(Act::CopyPath(paths.clone()));
    }
    if menu_item(ui, lang.t("Sao chép tới…", "Copy to…"), "") {
        acts.push(Act::TransferTo(false, paths.clone()));
    }
    if menu_item(ui, lang.t("Di chuyển tới…", "Move to…"), "") {
        acts.push(Act::TransferTo(true, paths.clone()));
    }
    if single && menu_item(ui, lang.t("Chọn cùng loại", "Select all of this type"), "") {
        acts.push(Act::SelectSameExt);
    }
    ui.separator();
    if single && menu_item(ui, lang.t("Đổi tên", "Rename"), "F2") {
        acts.push(Act::Rename(path.to_path_buf()));
    }
    if !single && menu_item(ui, lang.t("Đổi tên hàng loạt…", "Batch rename…"), "F2") {
        acts.push(Act::BatchRename(paths.clone()));
    }
    if menu_item(ui, lang.t("Xóa", "Delete"), "Del") {
        acts.push(Act::Trash(paths.clone()));
    }
    if menu_item(ui, lang.t("Xóa vĩnh viễn", "Delete permanently"), "Shift+Del") {
        acts.push(Act::Delete(paths.clone()));
    }
    ui.separator();
    ui.menu_button(lang.t("Gắn thẻ màu", "Colour tag"), |ui| {
        for i in 1..=7u8 {
            let (_, vi, en) = crate::tags::NAMES[(i - 1) as usize];
            let c = crate::tags::rgb(i);
            let (r, resp) = ui.allocate_exact_size(vec2(220.0, 24.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
            }
            ui.painter().circle_filled(pos2(r.left() + 14.0, r.center().y), 6.0, Color32::from_rgb(c[0], c[1], c[2]));
            ui.painter().text(pos2(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, lang.t(vi, en), FontId::proportional(13.0), ui.visuals().text_color());
            if resp.clicked() {
                acts.push(Act::SetTag(paths.clone(), i));
                ui.close();
            }
        }
        ui.separator();
        if menu_item(ui, lang.t("Xóa thẻ", "Clear tag"), "") {
            acts.push(Act::SetTag(paths.clone(), 0));
        }
    });
    ui.separator();
    if single && !is_dir && menu_item(ui, lang.t("Tính checksum…", "Checksum…"), "") {
        acts.push(Act::Checksum(path.to_path_buf()));
    }
    if paths.len() == 2 && paths.iter().all(|p| p.is_file()) && menu_item(ui, lang.t("So sánh nội dung hai tệp…", "Compare contents of the two files…"), "") {
        acts.push(Act::Diff(paths[0].clone(), paths[1].clone()));
    }
    if single && !is_dir && menu_item(ui, lang.t("Tách tệp thành nhiều phần…", "Split into parts…"), "") {
        acts.push(Act::SplitFile(path.to_path_buf()));
    }
    if single && !is_dir && path.extension().is_some_and(|e| e == "001") && menu_item(ui, lang.t("Ghép các phần (.001, .002…)…", "Join parts (.001, .002…)…"), "") {
        acts.push(Act::JoinFile(path.to_path_buf()));
    }
    if single {
        let tmd = std::fs::symlink_metadata(path).ok();
        if tmd.as_ref().is_some_and(|m| m.is_file()) && menu_item(ui, lang.t("Xem hex", "Hex view"), "") {
            acts.push(Act::HexView(path.to_path_buf()));
            ui.close();
        }
        if cfg!(windows) && tmd.as_ref().is_some_and(|m| !m.file_type().is_symlink()) && menu_item(ui, lang.t("Bảo mật: quyền & bỏ chặn…", "Security: permissions & unblock…"), "") {
            acts.push(Act::Security(path.to_path_buf()));
            ui.close();
        }
        ui.menu_button(lang.t("Tạo liên kết", "Create link"), |ui| {
            if cfg!(windows) && menu_item(ui, lang.t("Lối tắt (.lnk)", "Shortcut (.lnk)"), "") {
                acts.push(Act::MakeShortcut(path.to_path_buf()));
                ui.close();
            }
            if menu_item(ui, lang.t("Liên kết mềm (symlink)", "Symbolic link"), "") {
                acts.push(Act::MakeLink(crate::links::LinkKind::Symlink, path.to_path_buf()));
                ui.close();
            }
            if tmd.as_ref().is_some_and(|m| m.is_file()) && menu_item(ui, lang.t("Liên kết cứng (hardlink)", "Hard link"), "") {
                acts.push(Act::MakeLink(crate::links::LinkKind::Hardlink, path.to_path_buf()));
                ui.close();
            }
            if cfg!(windows) && tmd.as_ref().is_some_and(|m| m.is_dir() && !m.file_type().is_symlink()) && menu_item(ui, lang.t("Junction", "Junction"), "") {
                acts.push(Act::MakeLink(crate::links::LinkKind::Junction, path.to_path_buf()));
                ui.close();
            }
        });
    }
    let send = crate::sendto::items();
    if !send.is_empty() {
        ui.menu_button(lang.t("Gửi tới", "Send to"), |ui| {
            for it in &send {
                if menu_item(ui, &it.name, "") {
                    acts.push(Act::SendTo(it.path.clone(), paths.clone()));
                    ui.close();
                }
            }
        });
    }
    if menu_item(ui, lang.t("Nén thành .zip", "Compress to .zip"), "") {
        acts.push(Act::Zip(paths.clone()));
    }
    if menu_item(ui, lang.t("Nén thành .tar.gz", "Compress to .tar.gz"), "") {
        acts.push(Act::TarGz(paths.clone()));
    }
    if menu_item(ui, lang.t("Nén .zip có mật khẩu…", "Compress to .zip with password…"), "") {
        acts.push(Act::AskZipCompress(paths.clone()));
    }
    if menu_item(ui, lang.t("Nén thành .7z…", "Compress to .7z…"), "") {
        acts.push(Act::Ask7zCompress(paths.clone()));
    }
    if single && !is_dir && (ext.eq_ignore_ascii_case("7z") || ext.eq_ignore_ascii_case("zip")) && menu_item(ui, lang.t("Giải nén bằng mật khẩu…", "Extract with password…"), "") {
        acts.push(Act::Ask7zExtract(path.to_path_buf()));
    }
    if single && !is_dir && (ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("7z") || crate::ops::is_tar_name(&path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())) && menu_item(ui, lang.t("Giải nén tại đây", "Extract here"), "") {
        acts.push(Act::Unzip(path.to_path_buf()));
    }
    if single && !is_dir && ["exe", "bat", "cmd", "msi"].iter().any(|x| ext.eq_ignore_ascii_case(x)) && menu_item(ui, lang.t("Chạy với quyền Quản trị", "Run as administrator"), "") {
        acts.push(Act::RunAdmin(path.to_path_buf()));
    }
    if cfg!(windows) && !path.as_os_str().is_empty() && crate::fsx::in_onedrive(path) {
        if menu_item(ui, lang.t("Luôn giữ trên thiết bị này", "Always keep on this device"), "") {
            acts.push(Act::CloudPin(paths.clone(), true));
        }
        if menu_item(ui, lang.t("Giải phóng dung lượng", "Free up space"), "") {
            acts.push(Act::CloudPin(paths.clone(), false));
        }
    }
    if single && is_dir && menu_item(ui, lang.t("Ghim vào Truy cập nhanh", "Pin to quick access"), "") {
        acts.push(Act::Pin(path.to_path_buf()));
    }
    ui.separator();
    let mine: Vec<_> = crate::user::menu_items().into_iter().filter(|m| m.2).collect();
    if !mine.is_empty() {
        ui.menu_button(lang.t("Lệnh của bạn", "Your commands"), |ui| {
            for (id, name, _) in mine {
                if menu_item(ui, &name, "") {
                    acts.push(Act::UserCmd(id));
                }
            }
        });
    }
    ui.menu_button(lang.t("Phần mềm khác", "Other programs"), |ui| other_programs_menu(ui, lang, acts, &paths, path, is_dir));
    if single {
        let dir = if is_dir { path.to_path_buf() } else { path.parent().map(Path::to_path_buf).unwrap_or_default() };
        ui.menu_button(lang.t("Dòng lệnh (CMD, PowerShell)", "Command line (CMD, PowerShell)"), |ui| shell_menu_items(ui, lang, acts, &dir));
    }
    if menu_item(ui, lang.t("Thuộc tính", "Properties"), "Alt+Enter") {
        acts.push(Act::Props(paths.clone()));
    }
    if menu_item(ui, lang.t("Thêm tùy chọn… (menu Windows)", "More options… (Windows menu)"), if shift { "" } else { "Shift: mở rộng" }) {
        acts.push(Act::ShellMenu(paths, shift));
    }
}

/// Context menu of the empty area of a folder.
fn new_menu(ui: &mut Ui, lang: Lang, acts: &mut Vec<Act>) {
    menu_style(ui);
    if menu_item(ui, lang.t("Thư mục", "Folder"), "Ctrl+Shift+N") {
        acts.push(Act::NewFolder);
        ui.close();
    }
    ui.separator();
    for (i, b) in crate::newfile::BUILTIN.iter().enumerate() {
        if menu_item(ui, lang.t(b.0, b.1), "") {
            acts.push(Act::NewFrom(crate::newfile::Tpl::Builtin(i)));
            ui.close();
        }
    }
    let files = crate::newfile::user_files();
    if !files.is_empty() {
        ui.separator();
        for p in files {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if menu_item(ui, &name, "") {
                acts.push(Act::NewFrom(crate::newfile::Tpl::File(p)));
                ui.close();
            }
        }
    }
}

fn bg_menu(ui: &mut Ui, lang: Lang, acts: &mut Vec<Act>, can_paste: bool, path: &Path) {
    menu_style(ui);
    ui.set_min_width(250.0);
    let shift = ui.input(|i| i.modifiers.shift);
    ui.menu_button(lang.t("Mới", "New"), |ui| new_menu(ui, lang, acts));
    if can_paste && menu_item(ui, lang.t("Dán", "Paste"), "Ctrl+V") {
        acts.push(Act::Paste(None));
    }
    ui.separator();
    if menu_item(ui, lang.t("Chọn tất cả", "Select all"), "Ctrl+A") {
        acts.push(Act::SelectAll);
    }
    if menu_item(ui, lang.t("Làm mới", "Refresh"), "F5") {
        acts.push(Act::Refresh);
    }
    ui.separator();
    if menu_item(ui, lang.t("Mở Terminal tại đây", "Open terminal here"), "") {
        acts.push(Act::Terminal);
    }
    ui.menu_button(lang.t("Dòng lệnh (CMD, PowerShell)", "Command line (CMD, PowerShell)"), |ui| shell_menu_items(ui, lang, acts, path));
    let mine: Vec<_> = crate::user::menu_items().into_iter().filter(|m| !m.2).collect();
    if !mine.is_empty() {
        ui.menu_button(lang.t("Lệnh của bạn", "Your commands"), |ui| {
            for (id, name, _) in mine {
                if menu_item(ui, &name, "") {
                    acts.push(Act::UserCmd(id));
                }
            }
        });
    }
    if menu_item(ui, lang.t("Mở Terminal (Admin) tại đây", "Open terminal (Admin) here"), "") {
        acts.push(Act::TerminalAdmin);
    }
    if menu_item(ui, lang.t("Mở bằng Windows Explorer", "Open in Windows Explorer"), "") {
        acts.push(Act::Explorer(None));
    }
    if menu_item(ui, lang.t("Ghim thư mục này", "Pin this folder"), "") {
        acts.push(Act::Pin(path.to_path_buf()));
    }
    ui.separator();
    if menu_item(ui, lang.t("Thêm tùy chọn… (menu Windows)", "More options… (Windows menu)"), "") {
        acts.push(Act::ShellBgMenu(shift));
    }
}

/// Small coloured dot for tagged items.
fn tag_dot(p: &egui::Painter, e: &crate::fsx::Entry, at: egui::Pos2, r: f32) {
    let t = crate::tags::get(&e.path);
    if t > 0 && t < 255 {
        let c = crate::tags::rgb(t);
        p.circle_filled(at, r + 1.2, Color32::from_black_alpha(90));
        p.circle_filled(at, r, Color32::from_rgb(c[0], c[1], c[2]));
    }
}

/// Texture-backed icon for a file. Returns false when the caller should paint its own.
fn shell_icon(ui: &Ui, thumbs: &mut crate::thumbs::Thumbs, e: &crate::fsx::Entry, rect: Rect, px: u32, want_thumb: bool) -> bool {
    use crate::thumbs::{is_image_ext, JobKind};
    if e.is_dir {
        return false;
    }
    let by_path = !e.cloud && matches!(e.ext.as_str(), "exe" | "lnk" | "ico" | "url" | "msi" | "scr" | "");
    // never open a cloud-only (OneDrive placeholder) file just to draw it: that would download it
    let want_thumb = want_thumb && !e.cloud;
    let (key, kind) = if want_thumb && (is_image_ext(&e.ext) || matches!(e.kind, crate::fsx::Kind::Video | crate::fsx::Kind::Document)) {
        (format!("t{px}|{}|{}", e.path.display(), e.modified.unwrap_or(0)), JobKind::Thumb)
    } else if by_path {
        (format!("i{px}|{}", e.path.display()), JobKind::ShellIcon)
    } else {
        (format!("i{px}|.{}", e.ext), JobKind::ShellIcon)
    };
    if thumbs.is_failed(&key) {
        return false;
    }
    match thumbs.get(&key, &e.path, px, kind) {
        Some(tex) => {
            let sz = tex.size_vec2();
            let k = (rect.width() / sz.x).min(rect.height() / sz.y);
            let r = Rect::from_center_size(rect.center(), sz * k);
            ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            true
        }
        None => false,
    }
}

/// Text a screen reader announces for a file row: name, kind, size, OneDrive state.
fn entry_label(lang: Lang, e: &crate::fsx::Entry) -> String {
    let mut s = e.name.clone();
    if e.is_dir {
        s.push_str(lang.t(", thư mục", ", folder"));
    } else {
        if !e.ext.is_empty() {
            s.push_str(&format!(", {}", e.ext.to_uppercase()));
        }
        s.push_str(&format!(", {}", format_size(e.size)));
    }
    if e.cloud {
        s.push_str(lang.t(", chỉ có trên OneDrive", ", online only"));
    } else if e.pinned {
        s.push_str(lang.t(", luôn giữ trên thiết bị", ", always kept on device"));
    }
    if e.hidden {
        s.push_str(lang.t(", ẩn", ", hidden"));
    }
    s
}

fn crumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut v = Vec::new();
    for a in path.ancestors() {
        if a.as_os_str().is_empty() {
            continue;
        }
        let mut label = match a.file_name() {
            Some(n) => n.to_string_lossy().into_owned(),
            None => display_path(a).trim_end_matches(['\\', '/']).to_string(),
        };
        if label.is_empty() {
            label = "/".into();
        }
        v.push((label, a.to_path_buf()));
    }
    v.reverse();
    v
}

pub fn drive_name(d: &DriveInfo, lang: Lang) -> String {
    let letter = d.path.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    let base = if !d.label.is_empty() {
        d.label.clone()
    } else {
        match d.kind {
            DriveKind::Fixed => lang.t("Ổ đĩa cục bộ", "Local Disk").to_string(),
            DriveKind::Removable => lang.t("Ổ đĩa di động", "Removable Disk").to_string(),
            DriveKind::Network => lang.t("Ổ đĩa mạng", "Network Drive").to_string(),
            DriveKind::Optical => lang.t("Ổ đĩa quang", "DVD Drive").to_string(),
            DriveKind::Other => lang.t("Ổ đĩa", "Drive").to_string(),
        }
    };
    if letter.is_empty() {
        "/".to_string()
    } else {
        format!("{base} ({letter})")
    }
}

fn drive_icon(k: DriveKind) -> Icon {
    match k {
        DriveKind::Removable => Icon::Usb,
        DriveKind::Network => Icon::Network,
        _ => Icon::Drive,
    }
}

fn drive_sub(d: &DriveInfo, lang: Lang) -> Option<(f32, String)> {
    if d.total == 0 {
        return None;
    }
    let used = d.total.saturating_sub(d.free);
    Some((
        used as f32 / d.total as f32,
        format!("{} {} / {}", format_size(d.free), lang.t("trống", "free"), format_size(d.total)),
    ))
}

const INFO_W: f32 = 200.0;

struct Cols {
    name: Rect,
    loc: Option<Rect>,
    modified: Rect,
    typ: Rect,
    size: Rect,
    info: Option<Rect>,
}

fn cols(r: Rect, cw: &[f32; 4], search: bool, info: bool) -> Cols {
    // narrow lists (split view) drop the Type, then the Date column so names stay readable
    let mut cw = *cw;
    if r.width() < 560.0 {
        cw[1] = 0.0;
    }
    if r.width() < 400.0 {
        cw[0] = 0.0;
    }
    let cw = &cw;
    let mut x = r.right() - 6.0;
    let mut take = |w: f32| {
        let rc = Rect::from_min_max(pos2(x - w, r.top()), pos2(x, r.bottom()));
        x -= w;
        rc
    };
    let size = take(cw[2]);
    let typ = take(cw[1]);
    let modified = take(cw[0]);
    let info = if info && r.width() >= 760.0 { Some(take(INFO_W)) } else { None };
    let loc = if search { Some(take(cw[3])) } else { None };
    Cols { name: Rect::from_min_max(r.min, pos2(x, r.bottom())), loc, modified, typ, size, info }
}

fn cell(ui: &Ui, rect: Rect, text: &str, size: f32, color: Color32, right: bool) {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let g = p.layout_no_wrap(text.to_owned(), font(size), color);
    let y = rect.center().y - g.size().y / 2.0;
    let x = if right { rect.right() - 8.0 - g.size().x } else { rect.left() + 8.0 };
    p.galley(pos2(x, y), g, color);
}

fn side_item(
    ui: &mut Ui,
    icon: Icon,
    icon_col: Color32,
    label: &str,
    selected: bool,
    sub: Option<(f32, String)>,
) -> Response {
    let h = if sub.is_some() { 52.0 } else { 30.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let acc = App::accent(ui.visuals().dark_mode);
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(6), acc.gamma_multiply(0.22));
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let ic = Rect::from_center_size(pos2(rect.left() + 18.0, rect.top() + 15.0), vec2(18.0, 18.0));
    icons::paint(p, ic, icon, icon_col);
    let clip = p.with_clip_rect(rect.shrink2(vec2(2.0, 0.0)));
    clip.text(pos2(rect.left() + 34.0, rect.top() + 15.0), Align2::LEFT_CENTER, label, font(14.0), ui.visuals().text_color());
    if let Some((frac, text)) = sub {
        let bar = Rect::from_min_size(pos2(rect.left() + 34.0, rect.top() + 28.0), vec2(rect.width() - 46.0, 5.0));
        p.rect_filled(bar, CornerRadius::same(3), ui.visuals().widgets.inactive.bg_fill);
        let mut f = bar;
        f.set_width(bar.width() * frac.clamp(0.0, 1.0));
        let col = if frac > 0.9 { Color32::from_rgb(220, 70, 70) } else { acc };
        p.rect_filled(f, CornerRadius::same(3), col);
        clip.text(pos2(rect.left() + 34.0, rect.top() + 36.0), Align2::LEFT_TOP, text, font(11.5), ui.visuals().weak_text_color());
    }
    resp
}

impl App {
    pub fn draw(&mut self, ui: &mut Ui, ctx: &Context) {
        let dark = ui.visuals().dark_mode;
        let glass = crate::theme::glass();
        if glass && !crate::theme::os_blur() {
            crate::theme::paint_backdrop(ctx, ctx.content_rect(), dark);
        }
        let mac = self.cfg.titlebar == 1;
        let top_fill = if glass { Color32::TRANSPARENT } else if dark { Color32::from_rgb(22, 22, 24) } else { Color32::from_rgb(232, 233, 238) };
        let panel = if glass { Color32::TRANSPARENT } else { ui.visuals().panel_fill };

        Panel::top("tabs").show_separator_line(false)
            .frame(Frame::new().fill(top_fill).inner_margin(Margin { left: 10, right: 10, top: 8, bottom: 2 }))
            .show(ui, |ui| self.title_row(ui, ctx, dark, mac));
        Panel::top("toolbar").show_separator_line(false)
            .frame(Frame::new().fill(panel).inner_margin(Margin { left: 10, right: 10, top: 4, bottom: 4 }))
            .show(ui, |ui| self.toolbar(ui, ctx));
        Panel::top("cmdbar").show_separator_line(false)
            .frame(Frame::new().fill(panel).inner_margin(Margin::symmetric(10, 0)))
            .show(ui, |ui| self.command_bar(ui));
        Panel::bottom("status").show_separator_line(false)
            .frame(Frame::new().fill(panel).inner_margin(Margin::symmetric(16, 4)))
            .show(ui, |ui| self.status_bar(ui));
        let side = Panel::left("sidebar").show_separator_line(false)
            .resizable(true)
            .default_size(self.cfg.sidebar_w)
            .size_range(150.0..=420.0)
            .frame(crate::theme::card_frame(dark, Margin { left: 10, right: 2, top: 4, bottom: 4 }, Margin::symmetric(6, 8)))
            .show(ui, |ui| self.sidebar(ui));
        self.cfg.sidebar_w = side.response.rect.width();
        if self.cfg.preview {
            let pw = Panel::right("preview")
                .show_separator_line(false)
                .resizable(true)
                .default_size(self.cfg.preview_w)
                .size_range(180.0..=520.0)
                .frame(crate::theme::card_frame(dark, Margin { left: 2, right: 10, top: 4, bottom: 4 }, Margin::same(12)))
                .show(ui, |ui| self.preview_ui(ui));
            self.cfg.preview_w = pw.response.rect.width();
        }
        let right_margin = if self.cfg.preview { 4 } else { 10 };
        if let Some(mut sp) = self.split.filter(|sp| sp.iter().all(|&t| t < self.tabs.len())) {
            if !sp.contains(&self.active) {
                sp[self.focus_side] = self.active;
                self.split = Some(sp);
            }
            egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 4, right: right_margin, top: 4, bottom: 4 })).show(ui, |ui| {
                let full = ui.available_rect_before_wrap();
                let gap = 8.0;
                let w = (full.width() - gap) / 2.0;
                for side in 0..2usize {
                    let r = Rect::from_min_size(pos2(full.left() + side as f32 * (w + gap), full.top()), vec2(w, full.height()));
                    let tab_idx = sp[side];
                    // pressing inside a pane focuses it before its rows handle the click
                    let pressed_here = ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(r);
                    if pressed_here && self.active != tab_idx {
                        self.active = tab_idx;
                        self.focus_side = side;
                        self.rename = None;
                    }
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
                    child.set_clip_rect(r);
                    let focused = self.active == tab_idx;
                    crate::theme::card_frame(dark, Margin::ZERO, Margin::ZERO).show(&mut child, |ui| {
                        ui.set_min_size(r.size() - vec2(2.0, 2.0));
                        self.draw_tab = tab_idx;
                        // small path caption so it is clear which folder the pane shows
                        let path = self.tabs[tab_idx].path.clone();
                        let cap = if path.as_os_str().is_empty() { self.lang.t("Máy tính này", "This PC").to_string() } else { display_path(&path) };
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            let col = if focused { App::accent(dark) } else { ui.visuals().weak_text_color() };
                            ui.label(egui::RichText::new(elide_mid(&cap, 60)).size(12.0).color(col));
                        });
                        if self.tabs[tab_idx].is_this_pc() {
                            self.this_pc_view(ui);
                        } else {
                            self.file_list(ui, ctx);
                        }
                    });
                    if focused {
                        ui.painter().rect_stroke(r.shrink(0.5), CornerRadius::same(14), Stroke::new(1.5, App::accent(dark).gamma_multiply(0.8)), StrokeKind::Inside);
                    }
                }
                self.draw_tab = self.active;
            });
        } else {
            self.split = None;
            self.draw_tab = self.active;
            egui::CentralPanel::default()
                .frame(crate::theme::card_frame(dark, Margin { left: 4, right: right_margin, top: 4, bottom: 4 }, Margin::same(0)))
                .show(ui, |ui| {
                    if self.tabs[self.active].is_this_pc() {
                        self.this_pc_view(ui);
                    } else {
                        self.file_list(ui, ctx);
                    }
                });
        }

        if mac {
            self.resize_edges(ctx);
        }
        self.dialogs(ctx);
        self.batch_ui(ctx);
        self.compare_ui(ctx);
        self.hash_ui(ctx);
        self.dups_ui(ctx);
        self.disk_ui(ctx);
        self.quick_ui(ctx);
        self.net_ui(ctx);
        self.rules_ui(ctx);
        self.diff_ui(ctx);
        self.split_ui(ctx);
        self.selpat_ui(ctx);
        self.xfer_ui(ctx);
        self.bm_ui(ctx);
        self.hex_ui(ctx);
        self.sec_ui(ctx);
        self.palette_ui(ctx);
        self.ops_window(ctx);
        self.toasts_ui(ctx);
        self.dnd_ghost(ctx);
    }

    /// Invisible resize handles around the window (needed without native decorations).
    fn resize_edges(&mut self, ctx: &Context) {
        use egui::viewport::ResizeDirection as D;
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let r = ctx.content_rect();
        let t = 5.0;
        let edges = [
            ("n", Rect::from_min_max(pos2(r.left() + t, r.top()), pos2(r.right() - t, r.top() + t)), D::North, egui::CursorIcon::ResizeVertical),
            ("s", Rect::from_min_max(pos2(r.left() + t, r.bottom() - t), pos2(r.right() - t, r.bottom())), D::South, egui::CursorIcon::ResizeVertical),
            ("w", Rect::from_min_max(pos2(r.left(), r.top() + t), pos2(r.left() + t, r.bottom() - t)), D::West, egui::CursorIcon::ResizeHorizontal),
            ("e", Rect::from_min_max(pos2(r.right() - t, r.top() + t), pos2(r.right(), r.bottom() - t)), D::East, egui::CursorIcon::ResizeHorizontal),
            ("nw", Rect::from_min_size(r.left_top(), vec2(t, t)), D::NorthWest, egui::CursorIcon::ResizeNwSe),
            ("ne", Rect::from_min_size(pos2(r.right() - t, r.top()), vec2(t, t)), D::NorthEast, egui::CursorIcon::ResizeNeSw),
            ("sw", Rect::from_min_size(pos2(r.left(), r.bottom() - t), vec2(t, t)), D::SouthWest, egui::CursorIcon::ResizeNeSw),
            ("se", Rect::from_min_size(pos2(r.right() - t, r.bottom() - t), vec2(t, t)), D::SouthEast, egui::CursorIcon::ResizeNwSe),
        ];
        egui::Area::new(Id::new("resize_edges")).order(egui::Order::Foreground).fixed_pos(r.min).interactable(true).show(ctx, |ui| {
            for (name, rect, dir, cur) in edges {
                let resp = ui.interact(rect, Id::new(("edge", name)), Sense::drag());
                if resp.hovered() || resp.dragged() {
                    ctx.set_cursor_icon(cur);
                }
                if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                }
            }
        });
    }

    /// Title row: macOS traffic lights, tabs, draggable empty space.
    fn title_row(&mut self, ui: &mut Ui, ctx: &Context, dark: bool, mac: bool) {
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if mac {
                let colors = [
                    (Color32::from_rgb(255, 95, 87), "×"),
                    (Color32::from_rgb(254, 188, 46), "–"),
                    (Color32::from_rgb(40, 200, 64), "+"),
                ];
                let group_hover = {
                    let r = Rect::from_min_size(ui.cursor().min, vec2(3.0 * 12.0 + 2.0 * 8.0, 14.0));
                    ui.rect_contains_pointer(r)
                };
                for (k, (col, sym)) in colors.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(vec2(12.0, 28.0), Sense::click());
                    let c = Rect::from_center_size(rect.center(), vec2(12.0, 12.0));
                    let p = ui.painter();
                    p.circle_filled(c.center(), 6.0, if resp.is_pointer_button_down_on() { col.gamma_multiply(0.7) } else { *col });
                    p.circle_stroke(c.center(), 6.0, Stroke::new(0.5, Color32::from_black_alpha(60)));
                    if group_hover {
                        p.text(c.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, sym, font(10.0), Color32::from_black_alpha(170));
                    }
                    if resp.clicked() {
                        match k {
                            0 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            1 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                            _ => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                        }
                    }
                }
                ui.add_space(8.0);
            }
            let end_w = if mac { 8.0 } else { 140.0 };
            self.tab_bar(ui, dark, (ui.available_width() - end_w - 60.0).max(120.0));
            // draggable empty space
            let w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(vec2(w.max(0.0), 28.0), Sense::click_and_drag());
            if mac {
                if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
            }
            let _ = (rect, lang);
        });
    }

    // ------------------------------------------------------------ tabs

    fn tab_bar(&mut self, ui: &mut Ui, dark: bool, avail: f32) {
        let lang = self.lang;
        let n = self.tabs.len();
        let w = ((avail - 44.0) / n as f32).clamp(90.0, 200.0);
        let mut acts = Vec::new();
        let active = self.active;
        let panel = ui.visuals().panel_fill;
        let mut tab_rects: Vec<Rect> = Vec::new();
        let mut drag_from: Option<usize> = None;
        let mut dropped_from: Option<usize> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for i in 0..n {
                let title = self.tabs[i].title(lang);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click_and_drag());
                tab_rects.push(rect);
                if resp.dragged() {
                    drag_from = Some(i);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if resp.drag_stopped() {
                    dropped_from = Some(i);
                }
                let is_active = i == active;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Tab, true, is_active, format!("{} {}", lang.t("Thẻ", "Tab"), title)));
                let p = ui.painter();
                let radius = CornerRadius::same(8);
                if is_active {
                    p.rect_filled(rect, radius, if crate::theme::glass() { crate::theme::card_fill(dark) } else { panel });
                    p.rect_stroke(rect, radius, crate::theme::card_stroke(dark), egui::StrokeKind::Inside);
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(8), crate::theme::hover_fill(dark));
                }
                icons::folder(p, Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 14.0)));
                let tw = if n > 1 { rect.width() - 62.0 } else { rect.width() - 40.0 };
                let tr = Rect::from_min_size(pos2(rect.left() + 30.0, rect.top()), vec2(tw.max(10.0), rect.height()));
                let col = if is_active { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
                p.with_clip_rect(tr).text(pos2(tr.left(), rect.center().y), Align2::LEFT_CENTER, &title, font(13.5), col);
                let mut close_clicked = false;
                if n > 1 {
                    let cr = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(20.0, 20.0));
                    let cresp = ui.interact(cr, resp.id.with("close"), Sense::click());
                    cresp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, lang.t("Đóng thẻ", "Close tab")));
                    if cresp.hovered() {
                        ui.painter().rect_filled(cr, CornerRadius::same(5), ui.visuals().widgets.hovered.bg_fill);
                    }
                    icons::paint(ui.painter(), cr.shrink(4.0), Icon::Close, col);
                    close_clicked = cresp.clicked();
                }
                resp.context_menu(|ui| {
                    if menu_item(ui, lang.t("Nhân đôi tab", "Duplicate tab"), "") {
                        acts.push(Act::DupTab(i));
                        ui.close();
                    }
                    if menu_item(ui, lang.t("Mở trong cửa sổ mới", "Open in new window"), "") {
                        acts.push(Act::NewWindow(Some(self.tabs[i].path.clone())));
                        ui.close();
                    }
                    if i > 0 && menu_item(ui, lang.t("Chuyển sang trái", "Move left"), "") {
                        acts.push(Act::MoveTab(i, -1));
                        ui.close();
                    }
                    if i + 1 < n && menu_item(ui, lang.t("Chuyển sang phải", "Move right"), "") {
                        acts.push(Act::MoveTab(i, 1));
                        ui.close();
                    }
                    if n > 1 && menu_item(ui, lang.t("Đóng các tab khác", "Close other tabs"), "") {
                        acts.push(Act::CloseOthers(i));
                        ui.close();
                    }
                    if n > 1 && menu_item(ui, lang.t("Đóng tab", "Close tab"), "") {
                        acts.push(Act::CloseTab(i));
                        ui.close();
                    }
                });
                if close_clicked || resp.middle_clicked() {
                    acts.push(Act::CloseTab(i));
                } else if resp.clicked() {
                    acts.push(Act::SwitchTab(i));
                }
                let path = self.tabs[i].path.clone();
                if !path.as_os_str().is_empty() {
                    drop_target(ui, &resp, &path, &mut acts);
                }
            }
            let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
            }
            icons::paint(ui.painter(), rect.shrink(8.0), Icon::Plus, if dark { Color32::WHITE } else { Color32::BLACK });
            if resp.on_hover_text(lang.t("Tab mới (Ctrl+T)", "New tab (Ctrl+T)")).clicked() {
                acts.push(Act::NewTab(None));
            }
        });
        // drag a tab sideways to reorder; the target is the tab under the pointer
        let target = |x: f32| -> Option<usize> { tab_rects.iter().enumerate().min_by(|a, b| (a.1.center().x - x).abs().total_cmp(&(b.1.center().x - x).abs())).map(|(k, _)| k) };
        if let Some(from) = drag_from {
            if let (Some(p), true) = (ui.input(|i| i.pointer.interact_pos()), tab_rects.len() > 1) {
                if let Some(to) = target(p.x) {
                    if to != from {
                        let r = tab_rects[to];
                        let x = if to > from { r.right() + 1.0 } else { r.left() - 1.0 };
                        ui.painter().vline(x, r.y_range(), egui::Stroke::new(2.5, App::accent(dark)));
                    }
                }
            }
        }
        if let Some(from) = dropped_from {
            if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                if let Some(to) = target(p.x) {
                    if to != from {
                        acts.push(Act::MoveTabTo(from, to));
                    }
                }
            }
        }
        self.acts.append(&mut acts);
    }

    // ------------------------------------------------------------ toolbar

    fn toolbar(&mut self, ui: &mut Ui, ctx: &Context) {
        let lang = self.lang;
        let ai = self.active;
        let mut acts = Vec::new();
        let (can_back, can_fwd, can_up, loading) = {
            let t = &self.tabs[ai];
            (!t.back.is_empty(), !t.fwd.is_empty(), t.parent_path().is_some(), t.loading)
        };
        ui.horizontal(|ui| {
            if icon_btn(ui, Icon::Back, lang.t("Quay lại (Alt+←)", "Back (Alt+Left)"), can_back).clicked() {
                acts.push(Act::Back);
            }
            if icon_btn(ui, Icon::Forward, lang.t("Tiến tới (Alt+→)", "Forward (Alt+Right)"), can_fwd).clicked() {
                acts.push(Act::Forward);
            }
            if icon_btn(ui, Icon::Up, lang.t("Lên một cấp (Alt+↑)", "Up (Alt+Up)"), can_up).clicked() {
                acts.push(Act::Up);
            }
            let r = icon_btn(ui, Icon::Refresh, lang.t("Làm mới (F5)", "Refresh (F5)"), true);
            if r.clicked() {
                acts.push(Act::Refresh);
            }
            let (cu, cr) = (!self.undo.is_empty(), !self.redo.is_empty());
            if icon_btn(ui, Icon::Undo, lang.t("Hoàn tác (Ctrl+Z)", "Undo (Ctrl+Z)"), cu).clicked() {
                acts.push(Act::Undo);
            }
            if icon_btn(ui, Icon::Redo, lang.t("Làm lại (Ctrl+Y)", "Redo (Ctrl+Y)"), cr).clicked() {
                acts.push(Act::Redo);
            }
            if loading {
                ui.add(egui::Spinner::new().size(14.0));
            }

            let search_w = 200.0;
            let menu_w = 40.0 + 76.0 + 32.0 + 32.0 + 64.0;
            let addr_w = (ui.available_width() - search_w - menu_w - 20.0).max(160.0);
            self.address_bar(ui, ctx, addr_w, &mut acts);

            // search box
            let hint = format!(
                "{} {}",
                lang.t("Tìm trong", "Search"),
                self.tabs[ai].title(lang)
            );
            let id = Id::new("search_box");
            let focus = std::mem::take(&mut self.focus_search);
            let t = &mut self.tabs[ai];
            let resp = ui.add_sized(
                [search_w, 28.0],
                TextEdit::singleline(&mut t.filter).id(id).hint_text(hint).margin(vec2(8.0, 5.0)),
            );
            if focus {
                resp.request_focus();
            }
            if resp.changed() {
                t.rebuild_view(true);
            }
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                acts.push(Act::StartSearch);
            }
            if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                acts.push(Act::EndSearch);
                resp.surrender_focus();
            }
            resp.on_hover_text(lang.t(
                "Gõ để lọc ngay · Enter: tìm trong cả thư mục con · hỗ trợ * và ? · bộ lọc: kind:image size:>10mb date:7d ext:jpg content:chữ -loại-trừ re:regex path:thư-mục",
                "Type to filter · Enter: search subfolders · supports * and ? · filters: kind:image size:>10mb date:7d ext:jpg content:text -exclude re:regex path:folder",
            ));
            let fb = icon_btn(ui, Icon::Sort, lang.t("Bộ lọc tìm kiếm", "Search filters"), true);
            let cur_q = self.tabs[ai].filter.clone();
            egui::Popup::menu(&fb).show(|ui| {
                ui.set_min_width(220.0);
                let mut pick = |ui: &mut Ui, key: &'static str, title: &str, opts: &[(&str, &str)]| {
                    ui.label(egui::RichText::new(title).color(ui.visuals().weak_text_color()).size(12.0));
                    let curv = crate::query::get_token(&cur_q, key).unwrap_or_default();
                    ui.horizontal_wrapped(|ui| {
                        for (val, label) in opts {
                            if ui.selectable_label(curv == *val, *label).clicked() {
                                acts.push(Act::SetFilterToken(key, val.to_string()));
                            }
                        }
                    });
                };
                pick(ui, "kind", lang.t("Loại", "Type"), &[("", lang.t("Tất cả", "All")), ("folder", lang.t("Thư mục", "Folder")), ("image", lang.t("Ảnh", "Image")), ("video", "Video"), ("audio", lang.t("Nhạc", "Music")), ("doc", lang.t("Tài liệu", "Document")), ("archive", lang.t("Nén", "Archive")), ("code", lang.t("Mã", "Code"))]);
                ui.separator();
                pick(ui, "size", lang.t("Kích thước", "Size"), &[("", lang.t("Bất kỳ", "Any")), ("<1mb", "< 1 MB"), (">1mb", "> 1 MB"), (">100mb", "> 100 MB"), (">1gb", "> 1 GB")]);
                ui.separator();
                pick(ui, "date", lang.t("Ngày sửa", "Modified"), &[("", lang.t("Bất kỳ", "Any")), ("today", lang.t("Hôm nay", "Today")), ("7d", lang.t("7 ngày", "7 days")), ("30d", lang.t("30 ngày", "30 days")), ("1y", lang.t("1 năm", "1 year"))]);
                ui.separator();
                ui.label(egui::RichText::new(lang.t("Tìm theo nội dung: gõ content:từ-khóa rồi Enter", "Content search: type content:word then Enter")).color(ui.visuals().weak_text_color()).size(11.5));
                ui.separator();
                if !cur_q.trim().is_empty() && ui.button(lang.t("Lưu tìm kiếm này", "Save this search")).clicked() {
                    acts.push(Act::SaveSearch);
                    ui.close();
                }
                if !cur_q.trim().is_empty() && ui.button(lang.t("Xóa bộ lọc", "Clear")).clicked() {
                    acts.push(Act::EndSearch);
                    ui.close();
                }
            });

            if icon_btn(ui, Icon::Preview, lang.t("Khung xem trước (Ctrl+P)", "Preview pane (Ctrl+P)"), true).clicked() {
                acts.push(Act::TogglePreview);
            }
            // view switcher (segmented control)
            let dark = ui.visuals().dark_mode;
            let vm = self.cfg.view_mode;
            let (seg, _) = ui.allocate_exact_size(vec2(132.0, 28.0), Sense::hover());
            ui.painter().rect_filled(seg, CornerRadius::same(8), crate::theme::pill_fill(dark));
            for (k, icon, tip) in [(0u8, Icon::ViewList, lang.t("Chi tiết", "Details")), (1, Icon::ViewGrid, lang.t("Biểu tượng", "Icons")), (2, Icon::ViewGallery, lang.t("Gallery", "Gallery")), (3, Icon::ViewColumns, lang.t("Cột", "Columns"))] {
                let r = Rect::from_min_size(pos2(seg.left() + 2.0 + k as f32 * 32.0, seg.top() + 2.0), vec2(32.0, 24.0));
                let resp = ui.interact(r, Id::new(("view_seg", k)), Sense::click()).on_hover_text(tip);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, vm == k, format!("{} {}", lang.t("Chế độ xem", "View"), tip)));
                if vm == k {
                    ui.painter().rect_filled(r, CornerRadius::same(6), crate::theme::card_fill(dark).gamma_multiply(1.6));
                }
                icons::paint(ui.painter(), r.shrink(5.0), icon, if vm == k { crate::theme::accent(dark) } else { ui.visuals().weak_text_color() });
                if resp.clicked() {
                    acts.push(Act::SetView(k));
                }
            }

            // menu
            let mr = icon_btn(ui, Icon::Menu, lang.t("Menu", "Menu"), true);
            let mut hidden = self.cfg.show_hidden;
            let mut ct = self.cfg.confirm_trash;
            let mut vc = self.cfg.verify_copy;
            let ws_list: Vec<(String, usize)> = self.cfg.workspaces.iter().map(|w| (w.name.clone(), w.tabs.len())).collect();
            let mut fs_on = self.cfg.folder_sizes;
            let mut qo = self.cfg.queue_ops;
            let mut gs = self.cfg.git_status;
            let mut ic = self.cfg.info_col;
            let theme = self.cfg.theme;
            egui::Popup::menu(&mr).show(|ui| {
                menu_style(ui);
                ui.set_min_width(240.0);
                ui.checkbox(&mut hidden, lang.t("Hiện tệp ẩn", "Show hidden files"));
                ui.checkbox(&mut ct, lang.t("Hỏi trước khi xóa vào Thùng rác", "Confirm before recycling"));
                ui.checkbox(&mut vc, lang.t("Xác minh sau khi chép (chậm hơn)", "Verify after copying (slower)"));
                ui.checkbox(&mut fs_on, lang.t("Hiện dung lượng thư mục (tính nền)", "Show folder sizes (computed in background)"));
                ui.checkbox(&mut qo, lang.t("Sao chép / di chuyển lần lượt (hàng đợi)", "Run copy / move one at a time (queue)"));
                ui.checkbox(&mut gs, lang.t("Hiện trạng thái Git trên tệp (cần cài Git)", "Show Git status on files (needs Git installed)"));
                ui.checkbox(&mut ic, lang.t("Cột Thông tin (nghệ sĩ - bài hát, máy ảnh)", "Info column (artist - title, camera)"));
                ui.separator();
                ui.label(lang.t("Giao diện", "Theme"));
                ui.horizontal(|ui| {
                    for (i, n) in [(0u8, lang.t("Hệ thống", "System")), (1, lang.t("Sáng", "Light")), (2, lang.t("Tối", "Dark"))] {
                        if ui.selectable_label(theme == i, n).clicked() {
                            acts.push(Act::SetTheme(i));
                        }
                    }
                });
                ui.label(lang.t("Màu nhấn", "Accent"));
                ui.horizontal(|ui| {
                    let dk = ui.visuals().dark_mode;
                    for i in 0..7u8 {
                        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                        let c = crate::theme::accent_of(dk, i);
                        ui.painter().circle_filled(r.center(), 7.0, c);
                        if self.cfg.accent == i {
                            ui.painter().circle_stroke(r.center(), 9.0, Stroke::new(1.5, c));
                        }
                        if resp.on_hover_text(lang.t(crate::theme::ACCENT_NAMES[i as usize].0, crate::theme::ACCENT_NAMES[i as usize].1)).clicked() {
                            acts.push(Act::SetAccent(i));
                        }
                    }
                });
                let mut glass = self.cfg.glass;
                if ui.checkbox(&mut glass, lang.t("Hiệu ứng kính mờ (Liquid Glass)", "Liquid Glass effect")).changed() {
                    acts.push(Act::SetGlass(glass));
                }
                let mut mac = self.cfg.titlebar == 1;
                if ui.checkbox(&mut mac, lang.t("Thanh tiêu đề kiểu macOS", "macOS-style title bar")).changed() {
                    acts.push(Act::SetTitlebar(mac as u8));
                }
                ui.checkbox(&mut self.cfg.sys_icons, lang.t("Icon tệp của Windows", "Windows file icons"));
                ui.checkbox(&mut self.cfg.zebra, lang.t("Dòng sọc xen kẽ", "Alternating row shading"));
                ui.horizontal(|ui| {
                    ui.label(lang.t("Mật độ hàng", "Row density"));
                    for (k, l) in [(0u8, lang.t("Gọn", "Compact")), (1, lang.t("Thường", "Normal")), (2, lang.t("Rộng", "Relaxed"))] {
                        ui.selectable_value(&mut self.cfg.density, k, l);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(lang.t("Cỡ icon", "Icon size"));
                    ui.add(egui::Slider::new(&mut self.cfg.icon_size, 48.0..=160.0).show_value(false));
                });
                ui.horizontal(|ui| {
                    ui.label(lang.t("Tỉ lệ giao diện", "Interface scale"));
                    let mut s = self.cfg.ui_scale;
                    let r = ui.add(egui::Slider::new(&mut s, 0.7..=2.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        acts.push(Act::SetScale(s));
                    }
                });
                let mut hc = self.cfg.high_contrast;
                if ui.checkbox(&mut hc, lang.t("Tương phản cao", "High contrast")).changed() {
                    acts.push(Act::ToggleContrast);
                }
                ui.label(lang.t("Ngôn ngữ", "Language"));
                ui.horizontal(|ui| {
                    if ui.selectable_label(lang == Lang::Vi, "Tiếng Việt").clicked() {
                        acts.push(Act::SetLang(Lang::Vi));
                    }
                    if ui.selectable_label(lang == Lang::En, "English").clicked() {
                        acts.push(Act::SetLang(Lang::En));
                    }
                });
                ui.separator();
                if menu_item(ui, lang.t("Chia đôi cửa sổ", "Dual pane"), "Ctrl+\\") {
                    acts.push(Act::ToggleSplit);
                }
                if menu_item(ui, lang.t("Mở bằng Windows Explorer", "Open in Windows Explorer"), "") {
                    acts.push(Act::Explorer(None));
                }
                ui.menu_button(lang.t("Tích hợp Windows", "Windows integration"), |ui| {
                    if menu_item(ui, lang.t("Thêm \"Mở bằng FastExplorer\"", "Add \"Open with FastExplorer\""), "") {
                        acts.push(Act::Shell(crate::winsys::ShellMode::AddMenu));
                    }
                    if menu_item(ui, lang.t("Đặt làm trình mở thư mục mặc định", "Make default folder opener"), "") {
                        acts.push(Act::Shell(crate::winsys::ShellMode::MakeDefault));
                    }
                    if menu_item(ui, lang.t("Gỡ tích hợp", "Remove integration"), "") {
                        acts.push(Act::Shell(crate::winsys::ShellMode::Remove));
                    }
                });
                if cfg!(windows) {
                    if menu_item(ui, lang.t("Lập chỉ mục NTFS cho ổ này (tìm nhanh, cần Quản trị)", "Build NTFS index for this drive (fast search, needs admin)"), "") {
                        acts.push(Act::BuildIndex);
                    }
                    if menu_item(ui, lang.t("Xoá chỉ mục NTFS của ổ này", "Drop NTFS index of this drive"), "") {
                        acts.push(Act::DropIndex);
                    }
                }
                if menu_item(ui, lang.t("Cửa sổ mới", "New window"), "") {
                    acts.push(Act::NewWindow(None));
                }
                if menu_item(ui, lang.t("Thêm / bỏ dấu trang thư mục này", "Bookmark / unbookmark this folder"), "Ctrl+D") {
                    acts.push(Act::AddBookmark);
                    ui.close();
                }
                ui.menu_button(lang.t("Nhóm tab", "Tab groups"), |ui| {
                    if menu_item(ui, lang.t("Lưu các tab hiện tại…", "Save current tabs…"), "") {
                        acts.push(Act::WorkspaceAsk);
                        ui.close();
                    }
                    if !ws_list.is_empty() {
                        ui.separator();
                    }
                    for (i, (name, n)) in ws_list.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.button(format!("{name} ({n})")).clicked() {
                                acts.push(Act::WorkspaceOpen(i));
                                ui.close();
                            }
                            if ui.small_button("🗑").on_hover_text(lang.t("Xóa nhóm", "Delete group")).clicked() {
                                acts.push(Act::WorkspaceDelete(i));
                            }
                        });
                    }
                });
                if menu_item(ui, lang.t("Quy tắc tô màu…", "Colour rules…"), "") {
                    acts.push(Act::ColorRules);
                }
                if menu_item(ui, lang.t("Ánh xạ ổ đĩa mạng…", "Map network drive…"), "") {
                    acts.push(Act::NetDrive);
                }
                if menu_item(ui, lang.t("Phân tích dung lượng thư mục…", "Analyse folder disk usage…"), "") {
                    acts.push(Act::DiskUsage);
                }
                if menu_item(ui, lang.t("Tìm tệp trùng lặp…", "Find duplicate files…"), "") {
                    acts.push(Act::Duplicates);
                }
                if menu_item(ui, lang.t("Xem phẳng (mọi tệp con)", "Flat view (all subfolder files)"), "") {
                    acts.push(Act::FlatView);
                }
                if menu_item(ui, lang.t("Sao chép thông tin lỗi", "Copy diagnostic info"), "") {
                    acts.push(Act::CopyReport);
                }
                if menu_item(ui, lang.t("Mở tệp nhật ký lỗi", "Open the log file"), "") {
                    acts.push(Act::OpenLog);
                }
                if menu_item(ui, lang.t("Kiểm tra bản cập nhật", "Check for updates"), "") {
                    acts.push(Act::CheckUpdate);
                }
                if menu_item(ui, lang.t("Phím tắt & giới thiệu", "Shortcuts & about"), "") {
                    self.dialog = Some(Dialog::About);
                }
            });
            if hidden != self.cfg.show_hidden {
                acts.push(Act::ToggleHidden);
            }
            self.cfg.confirm_trash = ct;
            self.cfg.verify_copy = vc;
            crate::ops::VERIFY.store(vc, AO::Relaxed);
            if fs_on != self.cfg.folder_sizes {
                crate::foldersize::clear();
            }
            self.cfg.folder_sizes = fs_on;
            crate::foldersize::ENABLED.store(fs_on, AO::Relaxed);
            self.cfg.queue_ops = qo;
            if gs != self.cfg.git_status {
                crate::gitx::invalidate();
            }
            self.cfg.git_status = gs;
            crate::gitx::ENABLED.store(gs, AO::Relaxed);
            self.cfg.info_col = ic;
            crate::ops::SEQUENTIAL.store(qo, AO::Relaxed);
        });
        self.acts.append(&mut acts);
    }

    fn address_bar(&mut self, ui: &mut Ui, ctx: &Context, width: f32, acts: &mut Vec<Act>) {
        let lang = self.lang;
        let ai = self.active;
        let stroke = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
        Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .corner_radius(8)
            .stroke(stroke)
            .inner_margin(Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.set_width(width - 14.0);
                ui.set_height(26.0);
                if self.addr_edit.is_some() {
                    let id = Id::new("addr_edit");
                    let ac = &mut self.addr_ac;
                    // keys that drive the suggestion list must be taken before the text box sees them
                    let had = !ac.list.is_empty();
                    let (k_tab, k_down, k_up) = ui.input_mut(|i| {
                        (
                            i.consume_key(egui::Modifiers::NONE, Key::Tab),
                            had && i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                            had && i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                        )
                    });
                    let text = self.addr_edit.as_mut().unwrap();
                    let resp = ui.add_sized(
                        [ui.available_width(), 26.0],
                        TextEdit::singleline(text).frame(Frame::NONE).id(id).margin(vec2(4.0, 5.0)),
                    );
                    if !resp.has_focus() && !resp.lost_focus() {
                        resp.request_focus();
                    }
                    if resp.gained_focus() {
                        if let Some(mut st) = TextEdit::load_state(ctx, id) {
                            let n = text.chars().count();
                            let from = if ac.end { n } else { 0 };
                            ac.end = false;
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(from),
                                egui::text::CCursor::new(n),
                            )));
                            st.store(ctx, id);
                        }
                    }
                    // ---- suggestions
                    if *text != ac.prev {
                        ac.prev = text.clone();
                        ac.sel = 0;
                        match crate::addrac::split_typed(text) {
                            Some((parent, prefix)) => {
                                if ac.dir != parent {
                                    ac.dir = parent.clone();
                                    ac.dirs = crate::addrac::list_dirs(&crate::addrac::parent_dir(&parent), 400);
                                }
                                ac.list = crate::addrac::filter(&ac.dirs, &prefix, 8);
                                ac.parent = parent;
                            }
                            None => {
                                ac.list.clear();
                                ac.dir.clear();
                            }
                        }
                    }
                    let n = ac.list.len();
                    if n > 0 {
                        if k_down {
                            ac.sel = (ac.sel + 1) % n;
                        }
                        if k_up {
                            ac.sel = (ac.sel + n - 1) % n;
                        }
                    }
                    let sep = if ac.parent.contains('/') && !ac.parent.contains('\\') { '/' } else { std::path::MAIN_SEPARATOR };
                    let mut chosen: Option<String> = None;
                    if k_tab && n > 0 {
                        chosen = ac.list.get(ac.sel).cloned();
                    }
                    let mut pressed_inside = false;
                    ac.popup = None;
                    if n > 0 && resp.has_focus() {
                        let pos = resp.rect.left_bottom() + vec2(0.0, 6.0);
                        let w = resp.rect.width().clamp(240.0, 560.0);
                        let area = egui::Area::new(Id::new("addr_sugg")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
                            Frame::popup(ui.style()).show(ui, |ui| {
                                ui.set_width(w);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let accc = App::accent(ui.visuals().dark_mode);
                                for (k, name) in ac.list.iter().enumerate() {
                                    let (r, rr) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                                    let hot = k == ac.sel || rr.hovered();
                                    if hot {
                                        ui.painter().rect_filled(r, CornerRadius::same(5), accc);
                                    }
                                    let tc = if hot { Color32::WHITE } else { ui.visuals().text_color() };
                                    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, format!("📁 {name}"), font(13.5), tc);
                                    if rr.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
                                        chosen = Some(name.clone());
                                        pressed_inside = true;
                                    }
                                }
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new(lang.t("Tab: chèn · ↑↓: chọn · Enter: mở", "Tab: insert · ↑↓: pick · Enter: open")).size(11.5).color(ui.visuals().weak_text_color()));
                            });
                        });
                        ac.popup = Some(area.response.rect);
                    }
                    if let Some(name) = chosen {
                        let full = format!("{}{}{}", ac.parent, name, sep);
                        *text = full.clone();
                        ac.prev = String::new();
                        ac.end = true;
                        if let Some(mut st) = TextEdit::load_state(ctx, id) {
                            let c = full.chars().count();
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(c))));
                            st.store(ctx, id);
                        }
                        resp.request_focus();
                        ctx.request_repaint();
                    }
                    if resp.lost_focus() && pressed_inside {
                        resp.request_focus();
                    } else if resp.lost_focus() {
                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                        let esc = ui.input(|i| i.key_pressed(Key::Escape));
                        let typed = self.addr_edit.take().unwrap_or_default();
                        self.addr_ac.list.clear();
                        self.addr_ac.prev.clear();
                        self.addr_ac.popup = None;
                        if enter && !esc {
                            let s = expand_input(&typed);
                            if s.is_empty() {
                                acts.push(Act::Navigate(PathBuf::new()));
                            } else {
                                let p = PathBuf::from(&s);
                                if p.exists() {
                                    acts.push(Act::Navigate(p));
                                } else {
                                    let msg = format!("{}: {s}", lang.t("Không tìm thấy", "Path not found"));
                                    self.toast(msg);
                                }
                            }
                        }
                    }
                    return;
                }
                self.addr_ac.list.clear();
                self.addr_ac.prev.clear();

                let t = &self.tabs[ai];
                let mut items: Vec<(String, PathBuf)> = vec![(lang.t("Máy tính này", "This PC").to_string(), PathBuf::new())];
                items.extend(crumbs(&t.path));
                if t.is_this_pc() {
                    items.truncate(1);
                }
                // keep the trailing crumbs that fit
                let avail = ui.available_width() - 40.0;
                let widths: Vec<f32> = items.iter().map(|(l, _)| text_w(ui, l, 14.0) + 20.0 + 14.0).collect();
                let mut start = items.len();
                let mut used = 0.0;
                while start > 0 && used + widths[start - 1] <= avail {
                    used += widths[start - 1];
                    start -= 1;
                }
                if start >= items.len() {
                    start = items.len() - 1;
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if start > 0 {
                        ui.label("…");
                        ui.label("›");
                    }
                    for (idx, (label, path)) in items.iter().enumerate().skip(start) {
                        let w = text_w(ui, label, 14.0) + 16.0;
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, CornerRadius::same(5), ui.visuals().widgets.hovered.weak_bg_fill);
                        }
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font(14.0), ui.visuals().text_color());
                        if resp.clicked() {
                            acts.push(Act::Navigate(path.clone()));
                        }
                        if resp.middle_clicked() {
                            acts.push(Act::NewTab(Some(path.clone())));
                        }
                        if !path.as_os_str().is_empty() {
                            drop_target(ui, &resp, path, acts);
                        }
                        if idx + 1 < items.len() {
                            let (r2, rs) = ui.allocate_exact_size(vec2(14.0, 24.0), Sense::click());
                            let hot = rs.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&rs));
                            if hot {
                                ui.painter().rect_filled(r2, CornerRadius::same(5), ui.visuals().widgets.hovered.weak_bg_fill);
                            }
                            ui.painter().text(r2.center(), Align2::CENTER_CENTER, "›", font(14.0), if hot { ui.visuals().text_color() } else { ui.visuals().weak_text_color() });
                            // the arrow opens a list of the sub-folders of this crumb (jump to a sibling of the next crumb)
                            if !path.as_os_str().is_empty() {
                                let key = Id::new(("crumb_dirs", path.clone()));
                                if rs.clicked() {
                                    let v = crate::addrac::list_dirs(path, 300);
                                    ui.data_mut(|d| d.insert_temp(key, v));
                                }
                                let next = items[idx + 1].1.file_name().map(|n| n.to_string_lossy().into_owned());
                                egui::Popup::menu(&rs).show(|ui| {
                                    menu_style(ui);
                                    ui.set_min_width(200.0);
                                    let list: Vec<String> = ui.data(|d| d.get_temp(key)).unwrap_or_default();
                                    if list.is_empty() {
                                        ui.label(egui::RichText::new(lang.t("(không có thư mục con)", "(no sub-folders)")).color(ui.visuals().weak_text_color()));
                                    }
                                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                        for name in &list {
                                            let cur = next.as_deref() == Some(name.as_str());
                                            let label = if cur { format!("● {name}") } else { format!("   {name}") };
                                            if menu_item(ui, &label, "") {
                                                acts.push(Act::Navigate(path.join(name)));
                                            }
                                        }
                                    });
                                });
                            }
                        }
                    }
                    let rest = ui.available_width().max(10.0);
                    let r = ui.allocate_response(vec2(rest, 24.0), Sense::click());
                    if r.clicked() {
                        self.addr_edit = Some(display_path(&self.tabs[ai].path));
                    }
                });
            });
    }

    // ------------------------------------------------------------ command bar

    fn command_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut acts = Vec::new();
        let ai = self.active;
        let (has_sel, single, in_dir) = {
            let t = &self.tabs[ai];
            (!t.selection.is_empty(), t.selection.len() == 1, !t.is_this_pc())
        };
        let can_paste = in_dir && (!self.clip.is_empty() || crate::winsys::clipboard_has_files());
        ui.horizontal(|ui| {
            let nb = cmd_btn(ui, Icon::NewFolder, lang.t("Mới", "New"), in_dir);
            egui::Popup::menu(&nb).show(|ui| new_menu(ui, lang, &mut acts));
            ui.separator();
            if cmd_btn(ui, Icon::Cut, lang.t("Cắt", "Cut"), has_sel).clicked() {
                acts.push(Act::Cut(self.tabs[ai].selected_paths()));
            }
            if cmd_btn(ui, Icon::Copy, lang.t("Sao chép", "Copy"), has_sel).clicked() {
                acts.push(Act::Copy(self.tabs[ai].selected_paths()));
            }
            if cmd_btn(ui, Icon::Paste, lang.t("Dán", "Paste"), can_paste).clicked() {
                acts.push(Act::Paste(None));
            }
            if cmd_btn(ui, Icon::Rename, lang.t("Đổi tên", "Rename"), single).clicked() {
                if let Some(p) = self.tabs[ai].selected_paths().first() {
                    acts.push(Act::Rename(p.clone()));
                }
            }
            if cmd_btn(ui, Icon::Trash, lang.t("Xóa", "Delete"), has_sel).clicked() {
                acts.push(Act::Trash(self.tabs[ai].selected_paths()));
            }
            ui.separator();
            let sb = cmd_btn(ui, Icon::Sort, lang.t("Sắp xếp", "Sort"), in_dir);
            let (cur, asc) = (self.tabs[ai].sort_col, self.tabs[ai].sort_asc);
            egui::Popup::menu(&sb).show(|ui| {
                for (c, n) in [
                    (SortCol::Name, lang.t("Tên", "Name")),
                    (SortCol::Modified, lang.t("Ngày sửa đổi", "Date modified")),
                    (SortCol::Type, lang.t("Loại", "Type")),
                    (SortCol::Size, lang.t("Kích thước", "Size")),
                ] {
                    let mark = if cur == c { if asc { lang.t("  (tăng dần)", "  (ascending)") } else { lang.t("  (giảm dần)", "  (descending)") } } else { "" };
                    if ui.selectable_label(cur == c, format!("{n}{mark}")).clicked() {
                        acts.push(Act::Sort(c));
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new(lang.t("Nhóm theo", "Group by")).color(ui.visuals().weak_text_color()).size(12.0));
                let g = self.tabs[ai].group;
                for (k, n) in [
                    (0u8, lang.t("Không nhóm", "None")),
                    (1, lang.t("Loại", "Type")),
                    (2, lang.t("Ngày sửa đổi", "Date modified")),
                    (3, lang.t("Kích thước", "Size")),
                ] {
                    if ui.selectable_label(g == k, n).clicked() {
                        acts.push(Act::SetGroup(k));
                        ui.close();
                    }
                }
            });
        });
        self.acts.append(&mut acts);
    }

    // ------------------------------------------------------------ status

    fn status_bar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let t = &self.tabs[self.active];
        let mut s = if t.is_this_pc() {
            format!("{} {}", self.drives.len(), lang.t("ổ đĩa", "drives"))
        } else if t.loading && t.search.is_some() {
            format!("{} {} … {}", t.view.len(), lang.t("kết quả", "results"), lang.t("đang tìm", "searching"))
        } else if t.loading && t.view.is_empty() {
            lang.t("Đang tải…", "Loading…").to_string()
        } else {
            format!("{} {}", t.view.len(), lang.t("mục", "items"))
        };
        if t.sel_count > 0 {
            s.push_str(&format!("   |   {} {} ", t.sel_count, lang.t("mục đã chọn", "selected")));
            if t.sel_bytes > 0 {
                s.push_str(&format!("({})", format_size(t.sel_bytes)));
            }
        }
        if !t.filter.is_empty() && t.search.is_none() {
            s.push_str(&format!("   |   {}: {}", lang.t("lọc", "filter"), t.filter));
        }
        if let Some(r) = crate::gitx::repo() {
            s.push_str(&format!("   |   ⎇ {}", r.head));
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(s).size(13.0).color(ui.visuals().weak_text_color()));
            if !self.ops.is_empty() && self.ops_hidden {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(lang.t("Hiện tiến trình", "Show progress")).clicked() {
                        self.ops_hidden = false;
                    }
                });
            }
        });
    }

    // ------------------------------------------------------------ sidebar

    fn sidebar(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let dark = ui.visuals().dark_mode;
        let acc = App::accent(dark);
        let cur = self.tabs[self.active].path.clone();
        let mut acts = Vec::new();
        let quick = self.quick.clone();
        let pinned: Vec<PathBuf> = self.cfg.pinned.iter().map(PathBuf::from).collect();
        let bookmarks: Vec<(String, PathBuf)> = self.cfg.bookmarks.iter().map(|b| (b.name.clone(), PathBuf::from(&b.path))).collect();
        let drives = self.drives.clone();
        let saved: Vec<String> = self.cfg.saved_searches.clone();
        // keep the tree open along the current path (only when the location changed, so a
        // folder the user collapsed stays collapsed)
        if cur != self.tree_last_cur {
            self.tree_last_cur = cur.clone();
            for a in crate::tree::ancestors_of(&cur) {
                if !self.tree_cache.contains_key(&a) {
                    let kids = crate::tree::subdirs(&a, self.cfg.show_hidden);
                    self.tree_cache.insert(a.clone(), kids);
                }
                self.tree_open.insert(a);
            }
        }
        let tree_open = self.tree_open.clone();
        let mut tree_rows: Vec<(PathBuf, usize)> = Vec::new();
        {
            fn walk(p: &Path, depth: usize, open: &std::collections::HashSet<PathBuf>, cache: &std::collections::HashMap<PathBuf, Vec<PathBuf>>, out: &mut Vec<(PathBuf, usize)>) {
                out.push((p.to_path_buf(), depth));
                if open.contains(p) {
                    if let Some(kids) = cache.get(p) {
                        for k in kids {
                            if out.len() > 4000 {
                                return;
                            }
                            walk(k, depth + 1, open, cache, out);
                        }
                    }
                }
            }
            for d in &self.drives {
                walk(&d.path, 0, &self.tree_open, &self.tree_cache, &mut tree_rows);
            }
        }
        let recent: Vec<PathBuf> = self.cfg.recent.iter().skip(1).take(5).map(PathBuf::from).filter(|p| *p != cur).collect();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let head = |ui: &mut Ui, s: &str| {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(s).size(12.0).strong().color(ui.visuals().weak_text_color()));
            };
            head(ui, lang.t("TRUY CẬP NHANH", "QUICK ACCESS"));
            for (label, p, icon) in &quick {
                let r = side_item(ui, *icon, acc, label, *p == cur, None);
                if r.clicked() {
                    acts.push(Act::Navigate(p.clone()));
                }
                if r.middle_clicked() {
                    acts.push(Act::NewTab(Some(p.clone())));
                }
                drop_target(ui, &r, p, &mut acts);
            }
            for p in &pinned {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(p));
                let r = side_item(ui, Icon::Star, Color32::from_rgb(240, 180, 40), &name, *p == cur, None);
                if r.clicked() {
                    acts.push(Act::Navigate(p.clone()));
                }
                if r.middle_clicked() {
                    acts.push(Act::NewTab(Some(p.clone())));
                }
                drop_target(ui, &r, p, &mut acts);
                r.on_hover_text(display_path(p)).context_menu(|ui| {
                    if menu_item(ui, lang.t("Mở trong tab mới", "Open in new tab"), "") {
                        acts.push(Act::NewTab(Some(p.clone())));
                    }
                    if menu_item(ui, lang.t("Bỏ ghim", "Unpin"), "") {
                        acts.push(Act::Unpin(p.clone()));
                    }
                });
            }
            if !bookmarks.is_empty() {
                ui.add_space(8.0);
                head(ui, lang.t("DẤU TRANG", "BOOKMARKS"));
                for (i, (name, p)) in bookmarks.iter().enumerate() {
                    let r = side_item(ui, Icon::Folder, acc, name, *p == cur, None);
                    if r.clicked() {
                        acts.push(Act::Navigate(p.clone()));
                    }
                    if r.middle_clicked() {
                        acts.push(Act::NewTab(Some(p.clone())));
                    }
                    drop_target(ui, &r, p, &mut acts);
                    r.on_hover_text(display_path(p)).context_menu(|ui| {
                        if menu_item(ui, lang.t("Mở trong tab mới", "Open in new tab"), "") {
                            acts.push(Act::NewTab(Some(p.clone())));
                            ui.close();
                        }
                        if menu_item(ui, lang.t("Đổi tên dấu trang…", "Rename bookmark…"), "") {
                            acts.push(Act::BookmarkEdit(i));
                            ui.close();
                        }
                        if menu_item(ui, lang.t("Xóa dấu trang", "Remove bookmark"), "") {
                            acts.push(Act::BookmarkDelete(i));
                            ui.close();
                        }
                    });
                }
            }
            if !saved.is_empty() {
                ui.add_space(8.0);
                head(ui, lang.t("TÌM KIẾM ĐÃ LƯU", "SAVED SEARCHES"));
                for q in &saved {
                    let r = side_item(ui, Icon::Preview, acc, &elide_mid(q, 26), false, None).on_hover_text(q.as_str());
                    if r.clicked() {
                        acts.push(Act::RunSaved(q.clone()));
                    }
                    r.context_menu(|ui| {
                        if ui.button(lang.t("Xóa tìm kiếm đã lưu", "Delete saved search")).clicked() {
                            acts.push(Act::DeleteSaved(q.clone()));
                            ui.close();
                        }
                    });
                }
            }
            if !recent.is_empty() {
                ui.add_space(8.0);
                head(ui, lang.t("GẦN ĐÂY", "RECENT"));
                for p in &recent {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(p));
                    let r = side_item(ui, Icon::Folder, acc, &name, false, None).on_hover_text(display_path(p));
                    if r.clicked() {
                        acts.push(Act::Navigate(p.clone()));
                    }
                    if r.middle_clicked() {
                        acts.push(Act::NewTab(Some(p.clone())));
                    }
                }
            }
            ui.add_space(8.0);
            head(ui, lang.t("MÁY TÍNH NÀY", "THIS PC"));
            let r = side_item(ui, Icon::ThisPc, acc, lang.t("Máy tính này", "This PC"), cur.as_os_str().is_empty(), None);
            if r.clicked() {
                acts.push(Act::Navigate(PathBuf::new()));
            }
            for d in &drives {
                let r = side_item(
                    ui,
                    drive_icon(d.kind),
                    ui.visuals().text_color(),
                    &drive_name(d, lang),
                    d.path == cur,
                    drive_sub(d, lang),
                );
                if r.clicked() {
                    acts.push(Act::Navigate(d.path.clone()));
                }
                if r.middle_clicked() {
                    acts.push(Act::NewTab(Some(d.path.clone())));
                }
                drop_target(ui, &r, &d.path, &mut acts);
                if d.kind == DriveKind::Removable {
                    r.context_menu(|ui| {
                        if menu_item(ui, lang.t("Tháo thiết bị an toàn…", "Safely remove…"), "") {
                            acts.push(Act::SafelyRemove);
                            ui.close();
                        }
                    });
                }
            }
            if !tree_rows.is_empty() {
                ui.add_space(8.0);
                head(ui, lang.t("CÂY THƯ MỤC", "FOLDER TREE"));
                for (p, depth) in &tree_rows {
                    let open = tree_open.contains(p);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
                    let selected = *p == cur;
                    let painter = ui.painter();
                    if selected {
                        painter.rect_filled(rect, CornerRadius::same(6), acc.gamma_multiply(0.22));
                    } else if resp.hovered() {
                        painter.rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
                    }
                    let x0 = rect.left() + 4.0 + *depth as f32 * 14.0;
                    let tri = Rect::from_center_size(pos2(x0 + 7.0, rect.center().y), vec2(14.0, 20.0));
                    let tri_resp = ui.interact(tri, resp.id.with("tri"), Sense::click());
                    tri_resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, if open { lang.t("Thu gọn", "Collapse") } else { lang.t("Mở rộng", "Expand") }));
                    let c = tri.center();
                    let col = ui.visuals().weak_text_color();
                    let pts = if open {
                        vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 3.0)]
                    } else {
                        vec![c + vec2(-2.0, -3.5), c + vec2(3.0, 0.0), c + vec2(-2.0, 3.5)]
                    };
                    ui.painter().add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
                    icons::folder(ui.painter(), Rect::from_center_size(pos2(x0 + 26.0, rect.center().y), vec2(16.0, 14.0)));
                    let name = if *depth == 0 { display_path(p) } else { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(p)) };
                    ui.painter().with_clip_rect(rect.shrink2(vec2(2.0, 0.0))).text(pos2(x0 + 40.0, rect.center().y), Align2::LEFT_CENTER, name, font(13.5), ui.visuals().text_color());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::ListItem, true, selected, display_path(p)));
                    if tri_resp.clicked() {
                        acts.push(Act::TreeToggle(p.clone()));
                    } else if resp.clicked() {
                        acts.push(Act::Navigate(p.clone()));
                    }
                    if resp.middle_clicked() {
                        acts.push(Act::NewTab(Some(p.clone())));
                    }
                    drop_target(ui, &resp, p, &mut acts);
                }
            }
        });
        self.acts.append(&mut acts);
    }

    // ------------------------------------------------------------ This PC

    fn this_pc_view(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let dark = ui.visuals().dark_mode;
        let acc = App::accent(dark);
        let mut acts = Vec::new();
        let drives = self.drives.clone();
        let quick = self.quick.clone();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(lang.t("Ổ đĩa", "Drives")).size(16.0).strong());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                for d in &drives {
                    let (rect, resp) = ui.allocate_exact_size(vec2(300.0, 86.0), Sense::click());
                    let fill = if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color };
                    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
                    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 30.0, rect.top() + 32.0), vec2(36.0, 36.0)), drive_icon(d.kind), acc);
                    ui.painter().text(pos2(rect.left() + 62.0, rect.top() + 16.0), Align2::LEFT_CENTER, drive_name(d, lang), font(14.5), ui.visuals().text_color());
                    if let Some((frac, text)) = drive_sub(d, lang) {
                        let bar = Rect::from_min_size(pos2(rect.left() + 62.0, rect.top() + 34.0), vec2(rect.width() - 76.0, 8.0));
                        ui.painter().rect_filled(bar, CornerRadius::same(4), ui.visuals().widgets.inactive.bg_fill);
                        let mut f = bar;
                        f.set_width(bar.width() * frac.clamp(0.0, 1.0));
                        ui.painter().rect_filled(f, CornerRadius::same(4), if frac > 0.9 { Color32::from_rgb(220, 70, 70) } else { acc });
                        ui.painter().text(pos2(rect.left() + 62.0, rect.top() + 52.0), Align2::LEFT_TOP, text, font(12.0), ui.visuals().weak_text_color());
                    }
                    if resp.clicked() {
                        acts.push(Act::Navigate(d.path.clone()));
                    }
                    if resp.middle_clicked() {
                        acts.push(Act::NewTab(Some(d.path.clone())));
                    }
                    drop_target(ui, &resp, &d.path, &mut acts);
                }
            });
            ui.add_space(14.0);
            ui.label(egui::RichText::new(lang.t("Thư mục", "Folders")).size(16.0).strong());
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                for (label, p, icon) in &quick {
                    let (rect, resp) = ui.allocate_exact_size(vec2(220.0, 46.0), Sense::click());
                    let fill = if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color };
                    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
                    icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), vec2(22.0, 22.0)), *icon, acc);
                    ui.painter().text(pos2(rect.left() + 50.0, rect.center().y), Align2::LEFT_CENTER, label, font(14.0), ui.visuals().text_color());
                    if resp.clicked() {
                        acts.push(Act::Navigate(p.clone()));
                    }
                    drop_target(ui, &resp, p, &mut acts);
                }
            });
        });
        self.acts.append(&mut acts);
    }

    // ------------------------------------------------------------ file list

    fn file_list(&mut self, ui: &mut Ui, ctx: &Context) {
        match self.cfg.view_mode {
            1 => self.grid_view(ui, ctx),
            2 => self.gallery_view(ui, ctx),
            3 => self.miller_view(ui, ctx),
            _ => self.details_list(ui, ctx),
        }
    }

    fn details_list(&mut self, ui: &mut Ui, ctx: &Context) {
        let lang = self.lang;
        let dark = ui.visuals().dark_mode;
        let acc = App::accent(dark);
        let mods = ui.input(|i| i.modifiers);
        let ctrl = mods.ctrl || mods.command;
        let can_paste = !self.clip.is_empty() || crate::winsys::clipboard_has_files();
        let App { tabs, draw_tab, cfg, rename, clip, clip_cut, acts, thumbs, .. } = &mut *self;
        let ai = (*draw_tab).min(tabs.len() - 1);
        let tab = &mut tabs[ai];
        let search_mode = tab.search.is_some();
        let weak = ui.visuals().weak_text_color();
        let text_col = ui.visuals().text_color();

        // ---- header
        let (hrect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        {
            let cl = cols(hrect, &cfg.col_w, search_mode, cfg.info_col);
            ui.painter().line_segment(
                [hrect.left_bottom(), hrect.right_bottom()],
                Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            );
            let mut heads: Vec<(SortCol, Rect, &str, bool, Option<usize>)> = vec![
                (SortCol::Name, cl.name, lang.t("Tên", "Name"), false, None),
                (SortCol::Modified, cl.modified, lang.t("Ngày sửa đổi", "Date modified"), false, Some(0)),
                (SortCol::Type, cl.typ, lang.t("Loại", "Type"), false, Some(1)),
                (SortCol::Size, cl.size, lang.t("Kích thước", "Size"), true, Some(2)),
            ];
            if let Some(l) = cl.loc {
                heads.push((SortCol::Location, l, lang.t("Vị trí", "Location"), false, Some(3)));
            }
            for (col, rect, label, right, idx) in heads {
                if rect.width() < 1.0 {
                    continue;
                }
                let r = ui.interact(rect, Id::new(("hdr", tab.id, col.to_u8())), Sense::click());
                if r.hovered() {
                    ui.painter().rect_filled(rect.shrink2(vec2(1.0, 2.0)), CornerRadius::same(4), ui.visuals().widgets.hovered.weak_bg_fill);
                }
                cell(ui, rect, label, 13.0, weak, right);
                if tab.sort_col == col {
                    let w = text_w(ui, label, 13.0);
                    let x = if right { rect.right() - 8.0 - w - 11.0 } else { rect.left() + 8.0 + w + 11.0 };
                    let y = rect.center().y;
                    let pts = if tab.sort_asc {
                        vec![pos2(x - 4.0, y + 2.5), pos2(x + 4.0, y + 2.5), pos2(x, y - 2.5)]
                    } else {
                        vec![pos2(x - 4.0, y - 2.5), pos2(x + 4.0, y - 2.5), pos2(x, y + 2.5)]
                    };
                    ui.painter().add(egui::Shape::convex_polygon(pts, weak, egui::epaint::PathStroke::NONE));
                }
                if r.clicked() {
                    acts.push(Act::Sort(col));
                }
                if let Some(i) = idx {
                    let hr = Rect::from_x_y_ranges(rect.left() - 4.0..=rect.left() + 4.0, rect.y_range());
                    let h = ui.interact(hr, Id::new(("hdr_resize", tab.id, i)), Sense::drag());
                    if h.hovered() || h.dragged() {
                        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                        ui.painter().line_segment(
                            [pos2(rect.left(), rect.top() + 4.0), pos2(rect.left(), rect.bottom() - 4.0)],
                            Stroke::new(1.5, acc),
                        );
                    }
                    if h.dragged() {
                        cfg.col_w[i] = (cfg.col_w[i] - h.drag_delta().x).clamp(50.0, 600.0);
                    }
                }
            }
            if let Some(r) = cl.info {
                cell(ui, r, lang.t("Thông tin", "Info"), 13.0, weak, false);
            }
        }
        let cw = cfg.col_w;
        let info_col = cfg.info_col;

        // ---- body
        let body = ui.available_rect_before_wrap();
        let bg = ui.interact(body, Id::new(("list_bg", tab.id)), Sense::click_and_drag());
        if bg.clicked() {
            acts.push(Act::ClearSel);
        }
        bg.context_menu(|ui| bg_menu(ui, lang, acts, can_paste, &tab.path));

        if let Some(err) = &tab.error {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(lang.t("Không mở được thư mục này", "Can't open this folder")).size(16.0).strong());
                ui.label(egui::RichText::new(err).color(weak));
            });
            return;
        }

        let row_h = row_height(cfg.density);
        tab.grid_cols = 1;
        tab.row_h = row_h;
        let cut: HashSet<&PathBuf> = if *clip_cut { clip.iter().collect() } else { HashSet::new() };
        let n = tab.view.len();
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]).id_salt(("rows", tab.id));
        if let Some(y) = tab.pending_scroll.take() {
            scroll = scroll.vertical_scroll_offset(y.max(0.0));
        }
        let group = tab.group;
        let grouped = group != 0 && !search_mode;
        let mut rows: Vec<(bool, usize)> = Vec::new(); // (is header, rank or view index)
        if grouped {
            let now = crate::query::now_secs();
            let mut prev = None;
            for p in 0..n {
                let rank = tab.entry_at(p).map(|e| crate::tab::group_rank(group, e, now)).unwrap_or(0);
                if prev != Some(rank) {
                    rows.push((true, rank as usize));
                    prev = Some(rank);
                }
                rows.push((false, p));
            }
        }
        let rows_n = if grouped { rows.len() } else { n };
        let t: &crate::tab::Tab = tab;
        let out = scroll.show_rows(ui, row_h, rows_n, |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for r in range {
                let i = if grouped {
                    let (is_head, v) = rows[r];
                    if is_head {
                        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
                        ui.painter().text(pos2(hr.left() + 14.0, hr.bottom() - 6.0), Align2::LEFT_BOTTOM, crate::tab::group_label(group, v as u8, lang), font_semibold(12.5), acc);
                        continue;
                    }
                    v
                } else {
                    r
                };
                let Some(e) = t.entry_at(i) else { continue };
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click_and_drag());
                let selected = t.selection.contains(&e.path);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::ListItem, true, selected, entry_label(lang, e)));
                let is_cursor = t.cursor.as_ref() == Some(&e.path);
                let p = ui.painter();
                if cfg.zebra && i % 2 == 1 && !selected {
                    p.rect_filled(rect.shrink2(vec2(2.0, 0.0)), CornerRadius::same(5), crate::theme::zebra_fill(dark));
                }
                if selected {
                    p.rect_filled(rect.shrink2(vec2(2.0, 0.5)), CornerRadius::same(5), acc.gamma_multiply(if dark { 0.30 } else { 0.18 }));
                } else if resp.hovered() {
                    p.rect_filled(rect.shrink2(vec2(2.0, 0.5)), CornerRadius::same(5), ui.visuals().widgets.hovered.weak_bg_fill.gamma_multiply(0.6));
                }
                if is_cursor && !selected {
                    p.rect_stroke(rect.shrink2(vec2(2.0, 0.5)), CornerRadius::same(5), Stroke::new(1.0, acc.gamma_multiply(0.6)), StrokeKind::Inside);
                }
                let c = cols(rect, &cw, search_mode, info_col);
                let dim = if cut.contains(&e.path) { 0.45 } else if e.hidden { 0.6 } else { 1.0 };
                let tc = crate::colorrules::pick(e).unwrap_or(text_col).gamma_multiply(dim);
                let ic = Rect::from_center_size(pos2(c.name.left() + 18.0, rect.center().y), vec2(18.0, 18.0));
                if e.is_dir {
                    icons::folder(p, ic);
                } else if !(cfg.sys_icons && shell_icon(ui, thumbs, e, ic, 32, false)) {
                    icons::file(p, ic, e.kind, dark);
                }
                tag_dot(p, e, ic.right_bottom() + vec2(1.0, 1.0), 4.5);

                if let Some(g) = crate::gitx::badge(&e.name) {
                    let col = match g {
                        'M' => Color32::from_rgb(230, 160, 30),
                        'A' | '?' => Color32::from_rgb(52, 199, 89),
                        'D' => Color32::from_rgb(235, 70, 60),
                        'U' => Color32::from_rgb(200, 60, 200),
                        _ => Color32::from_rgb(80, 150, 240),
                    };
                    p.text(pos2(c.name.right() - 38.0, rect.center().y), Align2::CENTER_CENTER, g.to_string(), FontId::monospace(12.0), col.gamma_multiply(dim));
                }
                if e.cloud {
                    // small cloud: file lives in OneDrive only
                    let cc = pos2(c.name.right() - 16.0, rect.center().y);
                    let col = acc.gamma_multiply(0.9);
                    p.circle_filled(cc + vec2(-3.0, 1.0), 3.0, col);
                    p.circle_filled(cc + vec2(1.0, -1.5), 3.6, col);
                    p.circle_filled(cc + vec2(5.0, 1.0), 2.8, col);
                    p.rect_filled(Rect::from_min_max(cc + vec2(-4.0, 0.0), cc + vec2(5.5, 3.8)), CornerRadius::same(1), col);
                }
                if e.pinned && !e.cloud {
                    // green check: always kept on this device
                    let cc = pos2(c.name.right() - 16.0, rect.center().y);
                    let col = Color32::from_rgb(52, 199, 89);
                    p.circle_filled(cc, 6.0, col);
                    p.line_segment([cc + vec2(-2.8, 0.2), cc + vec2(-0.8, 2.4)], Stroke::new(1.6, Color32::WHITE));
                    p.line_segment([cc + vec2(-0.8, 2.4), cc + vec2(3.0, -2.2)], Stroke::new(1.6, Color32::WHITE));
                }
                let renaming = rename.as_mut().filter(|r| r.path == e.path);
                if let Some(r) = renaming {
                    let id = Id::new("rename_edit");
                    let te = Rect::from_min_max(pos2(c.name.left() + 32.0, rect.top() + 2.0), pos2(c.name.right() - 6.0, rect.bottom() - 2.0));
                    let rr = ui.put(te, TextEdit::singleline(&mut r.text).id(id).margin(vec2(4.0, 3.0)));
                    if r.fresh {
                        rr.request_focus();
                        let stem = if e.is_dir { r.text.chars().count() } else { crate::ops::split_name(&r.text, false).0.chars().count() };
                        if let Some(mut st) = TextEdit::load_state(ctx, id) {
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem))));
                            st.store(ctx, id);
                        }
                        r.fresh = false;
                    }
                    if rr.lost_focus() {
                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                            acts.push(Act::CancelRename);
                        } else {
                            acts.push(Act::CommitRename(r.text.clone()));
                        }
                    }
                    continue;
                }

                let name_rect = Rect::from_min_max(pos2(c.name.left() + 30.0 - 8.0, c.name.top()), c.name.right_bottom());
                cell(ui, name_rect, &e.name, 14.0, tc, false);
                if let Some(l) = c.loc {
                    cell(ui, l, &e.parent_str(), 13.0, weak.gamma_multiply(dim), false);
                }
                if let Some(ir) = c.info {
                    if !e.is_dir && !e.cloud {
                        if let Some(t) = crate::rowinfo::get(&e.path, e.modified, ui.ctx()) {
                            cell(ui, ir, &t, 13.0, weak.gamma_multiply(dim), false);
                        }
                    }
                }
                cell(ui, c.modified, &format_date(e.modified), 13.0, weak.gamma_multiply(dim), false);
                let ty = if e.is_dir {
                    lang.t("Thư mục", "File folder").to_string()
                } else if e.ext.is_empty() {
                    lang.t("Tệp", "File").to_string()
                } else {
                    format!("{} {}", lang.t("Tệp", "File"), e.ext.to_uppercase())
                };
                cell(ui, c.typ, &ty, 13.0, weak.gamma_multiply(dim), false);
                if !e.is_dir {
                    cell(ui, c.size, &format_size(e.size), 13.0, weak.gamma_multiply(dim), true);
                } else if crate::foldersize::ENABLED.load(AO::Relaxed) && !crate::foldersize::SUSPEND.load(AO::Relaxed) && !e.cloud {
                    let txt = match crate::foldersize::get(&e.path, ui.ctx()) {
                        Some(b) => format_size(b),
                        None => "…".to_string(),
                    };
                    cell(ui, c.size, &txt, 13.0, weak.gamma_multiply(dim), true);
                }

                // interactions
                if resp.clicked() {
                    acts.push(Act::Click(i, ctrl, mods.shift));
                }
                if resp.double_clicked() {
                    acts.push(Act::Open(e.path.clone()));
                }
                if resp.middle_clicked() && e.is_dir {
                    acts.push(Act::NewTab(Some(e.path.clone())));
                }
                if resp.secondary_clicked() && !selected {
                    acts.push(Act::Click(i, false, false));
                }
                if resp.drag_started() {
                    let paths = if selected { t.selected_paths() } else { vec![e.path.clone()] };
                    resp.dnd_set_drag_payload(DragPaths(paths));
                    if !selected {
                        acts.push(Act::Click(i, false, false));
                    }
                }
                if e.is_dir {
                    drop_target(ui, &resp, &e.path, acts);
                }
                let path = e.path.clone();
                let is_dir = e.is_dir;
                let ext = e.ext.clone();
                resp.context_menu(|ui| {
                    let paths = if selected { t.selected_paths() } else { vec![path.clone()] };
                    entry_menu(ui, lang, acts, paths, &path, is_dir, &ext, can_paste);
                });
            }
        });
        tab.scroll_y = out.state.clamped_offset().y;
        tab.view_h = out.inner_rect.height();
        band_drive(ui, &bg, tab, body, body.left(), body.right(), body.left(), 0.0, acc, ctrl);

        if n == 0 {
            let msg = if tab.loading {
                lang.t("Đang tải…", "Loading…")
            } else if search_mode {
                lang.t("Không tìm thấy kết quả", "No results")
            } else if !tab.filter.is_empty() {
                lang.t("Không có mục nào khớp", "Nothing matches the filter")
            } else {
                lang.t("Thư mục này trống", "This folder is empty")
            };
            ui.painter().text(body.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, msg, font(15.0), weak);
        }
    }


    // ------------------------------------------------------------ icon view

    /// One big preview of the current item with a thumbnail strip underneath.
    fn gallery_view(&mut self, ui: &mut Ui, _ctx: &Context) {
        let lang = self.lang;
        let dark = ui.visuals().dark_mode;
        let acc = App::accent(dark);
        let mods = ui.input(|i| i.modifiers);
        let ctrl = mods.ctrl || mods.command;
        let can_paste = !self.clip.is_empty() || crate::winsys::clipboard_has_files();
        let App { tabs, draw_tab, acts, thumbs, .. } = &mut *self;
        let ai = (*draw_tab).min(tabs.len() - 1);
        let tab = &mut tabs[ai];
        let weak = ui.visuals().weak_text_color();
        let text_col = ui.visuals().text_color();
        tab.grid_cols = 1;
        tab.row_h = 96.0;
        let _ = tab.pending_scroll.take();
        let body = ui.available_rect_before_wrap();
        tab.view_h = body.height();
        let n = tab.view.len();
        if let Some(err) = &tab.error {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(lang.t("Không mở được thư mục này", "Can't open this folder")).size(16.0).strong());
                ui.label(egui::RichText::new(err).color(weak));
            });
            return;
        }
        if n == 0 {
            let msg = if tab.loading { lang.t("Đang tải…", "Loading…") } else { lang.t("Thư mục này trống", "This folder is empty") };
            ui.painter().text(body.center(), Align2::CENTER_CENTER, msg, font(15.0), weak);
            return;
        }
        let strip_h = 110.0;
        let cur_idx = tab.cursor.as_ref().and_then(|c| tab.index_of(c)).or_else(|| tab.selection.iter().next().and_then(|s| tab.index_of(s))).unwrap_or(0).min(n - 1);
        // ---- big preview
        let big = Rect::from_min_max(body.min + vec2(8.0, 6.0), pos2(body.right() - 8.0, body.bottom() - strip_h - 44.0));
        if let Some(e) = tab.entry_at(cur_idx) {
            let e = e.clone();
            let side = big.width().min(big.height());
            let ir = Rect::from_center_size(big.center(), vec2(side, side).max(vec2(32.0, 32.0)));
            let p = ui.painter();
            let _ = text_col;
            if e.is_dir {
                icons::folder(p, Rect::from_center_size(big.center(), egui::Vec2::splat(side * 0.6)));
            } else if !shell_icon(ui, thumbs, &e, if matches!(e.kind, crate::fsx::Kind::Image) { big } else { ir }, 1024, true) {
                icons::file(p, Rect::from_center_size(big.center(), egui::Vec2::splat(side * 0.5)), e.kind, dark);
            }
            let info = format!(
                "{}{}{}",
                if e.is_dir { String::new() } else { format!("{}  ·  ", format_size(e.size)) },
                format_date(e.modified),
                format!("   ({}/{})", cur_idx + 1, n)
            );
            ui.painter().text(pos2(body.center().x, big.bottom() + 12.0), Align2::CENTER_CENTER, elide_mid(&e.name, 80), font(15.0), text_col);
            ui.painter().text(pos2(body.center().x, big.bottom() + 32.0), Align2::CENTER_CENTER, info, font(12.0), weak);
            let r = Rect::from_min_max(big.min, pos2(big.max.x, big.bottom() + 40.0));
            let resp = ui.interact(r, Id::new(("gal_big", tab.id)), Sense::click());
            if resp.double_clicked() {
                acts.push(Act::Open(e.path.clone()));
            }
        }
        // ---- thumbnail strip
        let strip = Rect::from_min_max(pos2(body.left() + 4.0, body.bottom() - strip_h), pos2(body.right() - 4.0, body.bottom() - 2.0));
        ui.painter().rect_filled(strip, CornerRadius::same(10), Color32::from_black_alpha(if dark { 50 } else { 14 }));
        let cell = 92.0;
        let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip.shrink2(vec2(2.0, 2.0))));
        let t: &crate::tab::Tab = tab;
        let last_key = Id::new(("gal_last", t.id));
        let last: Option<usize> = strip_ui.memory(|m| m.data.get_temp(last_key));
        ScrollArea::horizontal().id_salt(("gal_strip", t.id)).auto_shrink([false, false]).show_viewport(&mut strip_ui, |ui, vp| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let (rect, _) = ui.allocate_exact_size(vec2(n as f32 * cell, strip_h - 8.0), Sense::hover());
            if last != Some(cur_idx) {
                ui.scroll_to_rect(Rect::from_min_size(pos2(rect.left() + cur_idx as f32 * cell, rect.top()), vec2(cell, 10.0)), Some(egui::Align::Center));
            }
            let first = (vp.min.x / cell).floor().max(0.0) as usize;
            let lastv = ((vp.max.x / cell).ceil() as usize + 1).min(n);
            for i in first..lastv {
                let Some(e) = t.entry_at(i) else { break };
                let cr = Rect::from_min_size(pos2(rect.left() + i as f32 * cell, rect.top()), vec2(cell, rect.height())).shrink(3.0);
                let resp = ui.interact(cr, Id::new(("gal_cell", t.id, i)), Sense::click_and_drag());
                let selected = t.selection.contains(&e.path);
                let is_cur = i == cur_idx;
                if selected || is_cur {
                    ui.painter().rect_filled(cr, CornerRadius::same(8), acc.gamma_multiply(if is_cur { 0.4 } else { 0.25 }));
                } else if resp.hovered() {
                    ui.painter().rect_filled(cr, CornerRadius::same(8), crate::theme::hover_fill(dark));
                }
                let ir = Rect::from_min_size(pos2(cr.center().x - 32.0, cr.top() + 4.0), vec2(64.0, 64.0));
                if e.is_dir {
                    icons::folder(ui.painter(), ir.shrink(4.0));
                } else if !shell_icon(ui, thumbs, e, ir, 128, true) {
                    icons::file(ui.painter(), ir.shrink(8.0), e.kind, dark);
                }
                tag_dot(ui.painter(), e, ir.right_bottom() - vec2(6.0, 6.0), 5.0);
                let g = ui.painter().layout(e.name.clone(), font(11.0), crate::colorrules::pick(e).unwrap_or(text_col), cr.width() - 4.0);
                let gp = pos2(cr.center().x - g.size().x.min(cr.width() - 4.0) / 2.0, cr.top() + 72.0);
                ui.painter().with_clip_rect(Rect::from_min_size(pos2(cr.left(), gp.y), vec2(cr.width(), 16.0))).galley(gp, g, text_col);
                if resp.clicked() {
                    acts.push(Act::Click(i, ctrl, mods.shift));
                }
                if resp.double_clicked() {
                    acts.push(Act::Open(e.path.clone()));
                }
                if resp.drag_started() {
                    let paths = if selected { t.selected_paths() } else { vec![e.path.clone()] };
                    resp.dnd_set_drag_payload(DragPaths(paths));
                    if !selected {
                        acts.push(Act::Click(i, false, false));
                    }
                }
                let (path, is_dir, ext) = (e.path.clone(), e.is_dir, e.ext.clone());
                resp.context_menu(|ui| {
                    let paths = if selected { t.selected_paths() } else { vec![path.clone()] };
                    entry_menu(ui, lang, acts, paths, &path, is_dir, &ext, can_paste);
                });
            }
        });
        strip_ui.memory_mut(|m| m.data.insert_temp(last_key, cur_idx));
    }

    /// Finder-style columns: parent folders on the left, the folder in the middle
    /// (full details list) and the contents of the selected folder on the right.
    fn miller_view(&mut self, ui: &mut Ui, ctx: &Context) {
        let body = ui.available_rect_before_wrap();
        let (cur, sel_dir) = {
            let t = &self.tabs[(self.draw_tab).min(self.tabs.len() - 1)];
            let sel = t.selected_paths();
            (t.path.clone(), if sel.len() == 1 && sel[0].is_dir() { Some(sel[0].clone()) } else { None })
        };
        let w = body.width();
        let (n_anc, show_child) = if w >= 820.0 { (2, sel_dir.is_some()) } else if w >= 620.0 { (1, sel_dir.is_some()) } else if w >= 460.0 { (1, false) } else { (0, false) };
        let mut anc: Vec<PathBuf> = Vec::new();
        let mut p = cur.parent().map(|p| p.to_path_buf());
        while let Some(pp) = p {
            if anc.len() >= n_anc {
                break;
            }
            p = pp.parent().map(|x| x.to_path_buf());
            anc.push(pp);
        }
        anc.reverse();
        let (col_w, child_w) = (176.0, 210.0);
        let left = anc.len() as f32 * col_w;
        let right = if show_child { child_w } else { 0.0 };
        let sep = Color32::from_white_alpha(if ui.visuals().dark_mode { 22 } else { 0 }).gamma_multiply(1.0);
        let sep = if ui.visuals().dark_mode { sep } else { Color32::from_black_alpha(22) };
        for (k, dir) in anc.iter().enumerate() {
            let r = Rect::from_min_size(body.min + vec2(k as f32 * col_w, 0.0), vec2(col_w, body.height()));
            let hl = anc.get(k + 1).cloned().unwrap_or_else(|| cur.clone());
            ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(vec2(2.0, 0.0))), |ui| self.miller_col(ui, dir, Some(&hl), false));
            ui.painter().vline(r.right(), r.y_range(), Stroke::new(1.0, sep));
        }
        let mid = Rect::from_min_max(pos2(body.left() + left, body.top()), pos2(body.right() - right, body.bottom()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(mid), |ui| self.details_list(ui, ctx));
        if let (true, Some(d)) = (show_child, sel_dir) {
            let r = Rect::from_min_max(pos2(body.right() - right, body.top()), body.max);
            ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, sep));
            ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(vec2(2.0, 0.0))), |ui| self.miller_col(ui, &d, None, true));
        }
    }

    /// Cached, lightweight folder listing for the side columns.
    fn miller_listing(&mut self, dir: &Path) -> std::sync::Arc<Vec<(String, bool, PathBuf, crate::fsx::Kind)>> {
        if let Some((t, l)) = self.miller_cache.get(dir) {
            if t.elapsed().as_secs() < 5 {
                return l.clone();
            }
        }
        let mut v: Vec<(String, bool, PathBuf, crate::fsx::Kind)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten().take(5000) {
                let name = e.file_name().to_string_lossy().into_owned();
                if !self.cfg.show_hidden && name.starts_with('.') {
                    continue;
                }
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                let ext = std::path::Path::new(&name).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                v.push((name, is_dir, e.path(), crate::fsx::kind_of_ext(&ext)));
            }
        }
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        let l = std::sync::Arc::new(v);
        if self.miller_cache.len() > 64 {
            self.miller_cache.clear();
        }
        self.miller_cache.insert(dir.to_path_buf(), (std::time::Instant::now(), l.clone()));
        l
    }

    fn miller_col(&mut self, ui: &mut Ui, dir: &Path, highlight: Option<&Path>, is_child: bool) {
        let dark = ui.visuals().dark_mode;
        let acc = App::accent(dark);
        let weak = ui.visuals().weak_text_color();
        let text_col = ui.visuals().text_color();
        let list = self.miller_listing(dir);
        let n = list.len();
        if n == 0 {
            ui.add_space(12.0);
            ui.label(egui::RichText::new(self.lang.t("(trống)", "(empty)")).color(weak));
            return;
        }
        let row_h = 26.0;
        let last_key = Id::new(("mcol_last", dir));
        let last: Option<PathBuf> = ui.memory(|m| m.data.get_temp(last_key));
        let hl_idx = highlight.and_then(|h| list.iter().position(|e| e.2 == h));
        ScrollArea::vertical().id_salt(("mcol", dir)).auto_shrink([false, false]).show_rows(ui, row_h, n, |ui, range| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let w = ui.available_width();
            if let (Some(i), true) = (hl_idx, last.as_deref() != highlight) {
                let top = ui.max_rect().top() + (i as f32 - range.start as f32) * row_h;
                ui.scroll_to_rect(Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(w, row_h)), Some(egui::Align::Center));
            }
            for i in range {
                let (name, is_dir, path, kind) = &list[i];
                let (rect, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
                let on = Some(path.as_path()) == highlight;
                if on {
                    ui.painter().rect_filled(rect.shrink2(vec2(2.0, 1.0)), CornerRadius::same(6), acc.gamma_multiply(if dark { 0.32 } else { 0.2 }));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect.shrink2(vec2(2.0, 1.0)), CornerRadius::same(6), crate::theme::hover_fill(dark));
                }
                let ir = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), egui::Vec2::splat(16.0));
                if *is_dir {
                    icons::folder(ui.painter(), ir);
                } else {
                    icons::file(ui.painter(), ir, *kind, dark);
                }
                let g = ui.painter().layout_no_wrap(elide_mid(name, 26), font(13.0), text_col);
                ui.painter().galley(pos2(rect.left() + 30.0, rect.center().y - g.size().y / 2.0), g, text_col);
                if *is_dir {
                    ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, "›", font(14.0), weak);
                }
                if resp.clicked() && *is_dir {
                    self.acts.push(Act::Navigate(path.clone()));
                }
                if resp.double_clicked() && !*is_dir {
                    self.acts.push(Act::Open(path.clone()));
                }
                if is_child && *is_dir && resp.clicked() {
                    // clicking a folder in the preview column enters it
                }
            }
        });
        if let Some(h) = highlight {
            ui.memory_mut(|m| m.data.insert_temp(last_key, h.to_path_buf()));
        }
    }

    fn grid_view(&mut self, ui: &mut Ui, ctx: &Context) {
        let lang = self.lang;
        let dark = ui.visuals().dark_mode;
        let acc = App::accent(dark);
        let mods = ui.input(|i| i.modifiers);
        let ctrl = mods.ctrl || mods.command;
        let can_paste = !self.clip.is_empty() || crate::winsys::clipboard_has_files();
        let App { tabs, draw_tab, cfg, rename, clip, clip_cut, acts, thumbs, .. } = &mut *self;
        let ai = (*draw_tab).min(tabs.len() - 1);
        let tab = &mut tabs[ai];
        let weak = ui.visuals().weak_text_color();
        let text_col = ui.visuals().text_color();
        if ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
            let z = ui.input(|i| i.zoom_delta());
            if (z - 1.0).abs() > 0.001 {
                cfg.icon_size = (cfg.icon_size * z).clamp(48.0, 160.0);
            }
        }
        let isz = cfg.icon_size.clamp(48.0, 192.0);
        let cell_w = isz + 24.0;
        let cell_h = isz + 46.0;
        let body = ui.available_rect_before_wrap();
        let bg = ui.interact(body, Id::new(("grid_bg", tab.id)), Sense::click_and_drag());
        if bg.clicked() {
            acts.push(Act::ClearSel);
        }
        bg.context_menu(|ui| bg_menu(ui, lang, acts, can_paste, &tab.path));
        if let Some(err) = &tab.error {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(lang.t("Không mở được thư mục này", "Can't open this folder")).size(16.0).strong());
                ui.label(egui::RichText::new(err).color(weak));
            });
            return;
        }
        let avail = ui.available_width() - 14.0;
        let per_row = ((avail / cell_w).floor() as usize).max(1);
        tab.grid_cols = per_row;
        tab.row_h = cell_h;
        let n = tab.view.len();
        let rows = n.div_ceil(per_row);
        let cut: HashSet<&PathBuf> = if *clip_cut { clip.iter().collect() } else { HashSet::new() };
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]).id_salt(("grid", tab.id));
        if let Some(y) = tab.pending_scroll.take() {
            scroll = scroll.vertical_scroll_offset(y.max(0.0));
        }
        let t: &crate::tab::Tab = tab;
        let out = scroll.show_rows(ui, cell_h, rows, |ui, range| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let x0 = ui.max_rect().left() + ((avail - per_row as f32 * cell_w) / 2.0).max(4.0);
            for r in range {
                let (row_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), cell_h), Sense::hover());
                for c in 0..per_row {
                    let i = r * per_row + c;
                    let Some(e) = t.entry_at(i) else { break };
                    let rect = Rect::from_min_size(pos2(x0 + c as f32 * cell_w, row_rect.top()), vec2(cell_w, cell_h)).shrink(2.0);
                    let resp = ui.interact(rect, Id::new(("cell", t.id, i)), Sense::click_and_drag());
                    let selected = t.selection.contains(&e.path);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::ListItem, true, selected, entry_label(lang, e)));
                    let is_cursor = t.cursor.as_ref() == Some(&e.path);
                    let p = ui.painter();
                    if selected {
                        p.rect_filled(rect, CornerRadius::same(10), acc.gamma_multiply(if dark { 0.32 } else { 0.2 }));
                    } else if resp.hovered() {
                        p.rect_filled(rect, CornerRadius::same(10), crate::theme::hover_fill(dark));
                    }
                    if is_cursor && !selected {
                        p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, acc.gamma_multiply(0.6)), StrokeKind::Inside);
                    }
                    let dim = if cut.contains(&e.path) { 0.45 } else if e.hidden { 0.6 } else { 1.0 };
                    let ir = Rect::from_center_size(pos2(rect.center().x, rect.top() + 8.0 + isz / 2.0), vec2(isz, isz));
                    if e.is_dir {
                        icons::folder(p, ir.shrink(isz * 0.06));
                    } else if !(shell_icon(ui, thumbs, e, ir.shrink(isz * 0.04), (isz * 1.5) as u32, true)) {
                        icons::file(p, ir.shrink(isz * 0.1), e.kind, dark);
                    }
                    tag_dot(p, e, ir.right_bottom() - vec2(isz * 0.1, isz * 0.1), 6.0);
                    let tr = Rect::from_min_max(pos2(rect.left() + 4.0, ir.bottom() + 4.0), pos2(rect.right() - 4.0, rect.bottom() - 2.0));
                    let renaming = rename.as_mut().filter(|r| r.path == e.path);
                    if let Some(rn) = renaming {
                        let id = Id::new("rename_edit");
                        let rr = ui.put(Rect::from_min_size(tr.min, vec2(tr.width(), 24.0)), TextEdit::singleline(&mut rn.text).id(id).margin(vec2(3.0, 3.0)));
                        if rn.fresh {
                            rr.request_focus();
                            let stem = if e.is_dir { rn.text.chars().count() } else { crate::ops::split_name(&rn.text, false).0.chars().count() };
                            if let Some(mut st) = TextEdit::load_state(ctx, id) {
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem))));
                                st.store(ctx, id);
                            }
                            rn.fresh = false;
                        }
                        if rr.lost_focus() {
                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                acts.push(Act::CancelRename);
                            } else {
                                acts.push(Act::CommitRename(rn.text.clone()));
                            }
                        }
                        continue;
                    }
                    let galley = ui.painter().layout(e.name.clone(), font(12.5), crate::colorrules::pick(e).unwrap_or(text_col).gamma_multiply(dim), tr.width());
                    let lines_h = galley.size().y.min(34.0);
                    let gp = pos2(tr.center().x - galley.size().x.min(tr.width()) / 2.0, tr.top());
                    ui.painter().with_clip_rect(Rect::from_min_size(tr.min, vec2(tr.width(), lines_h + 1.0))).galley(gp, galley, text_col);

                    if resp.clicked() {
                        acts.push(Act::Click(i, ctrl, mods.shift));
                    }
                    if resp.double_clicked() {
                        acts.push(Act::Open(e.path.clone()));
                    }
                    if resp.middle_clicked() && e.is_dir {
                        acts.push(Act::NewTab(Some(e.path.clone())));
                    }
                    if resp.secondary_clicked() && !selected {
                        acts.push(Act::Click(i, false, false));
                    }
                    if resp.drag_started() {
                        let paths = if selected { t.selected_paths() } else { vec![e.path.clone()] };
                        resp.dnd_set_drag_payload(DragPaths(paths));
                        if !selected {
                            acts.push(Act::Click(i, false, false));
                        }
                    }
                    if e.is_dir {
                        drop_target(ui, &resp, &e.path, acts);
                    }
                    let path = e.path.clone();
                    let is_dir = e.is_dir;
                    let ext = e.ext.clone();
                    resp.context_menu(|ui| {
                        let paths = if selected { t.selected_paths() } else { vec![path.clone()] };
                        entry_menu(ui, lang, acts, paths, &path, is_dir, &ext, can_paste);
                    });
                }
            }
        });
        tab.scroll_y = out.state.clamped_offset().y;
        tab.view_h = out.inner_rect.height();
        band_drive(ui, &bg, tab, body, body.left(), body.right(), body.left() + ((avail - per_row as f32 * cell_w) / 2.0).max(4.0), cell_w, acc, ctrl);
        if n == 0 {
            let msg = if tab.loading { lang.t("Đang tải…", "Loading…") } else { lang.t("Thư mục này trống", "This folder is empty") };
            ui.painter().text(body.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, msg, font(15.0), weak);
        }
    }


    // ------------------------------------------------------------ preview pane

    fn preview_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let dark = ui.visuals().dark_mode;
        let weak = ui.visuals().weak_text_color();
        let Some(pv) = self.preview.as_ref() else {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(lang.t("Chọn một tệp để xem trước", "Select a file to preview")).color(weak));
            });
            return;
        };
        let path = pv.path.clone();
        let (text, dims, children, media, exif) = (pv.text.clone(), pv.dims, pv.children, pv.media.clone(), pv.exif.clone());
        let tab = &self.tabs[self.active];
        let entry = tab.index_of(&path).and_then(|i| tab.entry_at(i)).cloned();
        let w = ui.available_width();
        let box_h = (w * 0.75).clamp(120.0, 320.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w, box_h), Sense::hover());
        let is_dir = path.is_dir();
        let mut drawn = false;
        if let Some(e) = &entry {
            if !is_dir {
                drawn = shell_icon(ui, &mut self.thumbs, e, rect.shrink(4.0), 512, true);
            }
        }
        if !drawn {
            let ir = Rect::from_center_size(rect.center(), egui::Vec2::splat(box_h.min(w) * 0.55));
            if is_dir {
                icons::folder(ui.painter(), ir);
            } else {
                icons::file(ui.painter(), ir, entry.as_ref().map(|e| e.kind).unwrap_or(crate::fsx::Kind::Other), dark);
            }
        }
        ui.add_space(8.0);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(&path));
        ui.add(egui::Label::new(egui::RichText::new(name).size(15.0).strong()).wrap());
        ui.add_space(4.0);
        let row = |ui: &mut Ui, k: &str, v: String| {
            if v.is_empty() {
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(k).color(weak));
                ui.label(v);
            });
        };
        if let Some(e) = &entry {
            if !is_dir {
                row(ui, lang.t("Kích thước", "Size"), format_size(e.size));
                if !e.ext.is_empty() {
                    row(ui, lang.t("Loại", "Type"), e.ext.to_uppercase());
                }
            }
            row(ui, lang.t("Sửa đổi", "Modified"), crate::util::format_date(e.modified));
        }
        if let Some((a, b)) = dims {
            row(ui, lang.t("Kích thước ảnh", "Dimensions"), format!("{a} × {b}"));
        }
        for (k, v) in &exif {
            let label = match k.as_str() {
                "Camera" => lang.t("Máy ảnh", "Camera"),
                "Make" => lang.t("Hãng", "Make"),
                "Lens" => lang.t("Ống kính", "Lens"),
                "Taken" => lang.t("Ngày chụp", "Taken"),
                "Exposure" => lang.t("Phơi sáng", "Exposure"),
                "Aperture" => lang.t("Khẩu độ", "Aperture"),
                "Focal length" => lang.t("Tiêu cự", "Focal length"),
                "Software" => lang.t("Phần mềm", "Software"),
                other => other,
            };
            row(ui, label, v.clone());
        }
        if let Some(m) = media {
            if let Some(d) = m.duration {
                row(ui, lang.t("Thời lượng", "Duration"), crate::media::format_duration(d));
            }
            if let Some((w, h)) = m.video {
                row(ui, lang.t("Độ phân giải", "Resolution"), format!("{w} × {h}"));
            }
            if let Some(c) = m.codec {
                row(ui, "Codec", c);
            }
            if let Some(a) = m.audio {
                row(ui, lang.t("Âm thanh", "Audio"), a);
            }
        }
        if let Some(n) = children {
            row(ui, lang.t("Số mục", "Items"), if n >= 10_000 { "10 000+".to_string() } else { n.to_string() });
        }
        row(ui, lang.t("Vị trí", "Location"), path.parent().map(display_path).unwrap_or_default());
        if let Some(t) = text {
            ui.add_space(8.0);
            ui.separator();
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(t).monospace().size(11.5).color(weak)).wrap());
            });
        }
    }

    // ------------------------------------------------------------ batch rename

    /// Quick Look: a large floating preview of the selected item (Space to open / close).
    fn quick_ui(&mut self, ctx: &Context) {
        if !self.quick_look {
            return;
        }
        let lang = self.lang;
        let weak = if ctx.theme() == egui::Theme::Dark { Color32::from_gray(170) } else { Color32::from_gray(90) };
        let Some(pv) = self.preview.as_ref() else {
            self.quick_look = false;
            return;
        };
        let path = pv.path.clone();
        let (text, dims, children, media) = (pv.text.clone(), pv.dims, pv.children, pv.media.clone());
        let tab = &self.tabs[self.active];
        let entry = tab.index_of(&path).and_then(|i| tab.entry_at(i)).cloned();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| display_path(&path));
        let mut open = true;
        egui::Window::new(name)
            .id(Id::new("quick_look"))
            .collapsible(false)
            .resizable(true)
            .default_size([760.0, 560.0])
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                let w = ui.available_width();
                let h = if text.is_some() { 160.0 } else { (ui.available_height() - 60.0).max(240.0) };
                let (rect, _) = ui.allocate_exact_size(vec2(w, h.min(520.0)), Sense::hover());
                let mut drawn = false;
                if let Some(e) = &entry {
                    if !e.is_dir {
                        drawn = shell_icon(ui, &mut self.thumbs, e, rect.shrink(4.0), 1024, true);
                    }
                }
                if !drawn {
                    let ir = Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.height().min(w) * 0.45));
                    if path.is_dir() {
                        icons::folder(ui.painter(), ir);
                    } else {
                        icons::file(ui.painter(), ir, entry.as_ref().map(|e| e.kind).unwrap_or(crate::fsx::Kind::Other), ui.visuals().dark_mode);
                    }
                }
                ui.add_space(6.0);
                let mut bits: Vec<String> = Vec::new();
                if let Some(e) = &entry {
                    if !e.is_dir {
                        bits.push(format_size(e.size));
                    }
                    bits.push(crate::util::format_date(e.modified));
                }
                if let Some((a, b)) = dims {
                    bits.push(format!("{a} × {b}"));
                }
                if let Some(m) = &media {
                    if let Some(d) = m.duration {
                        bits.push(crate::media::format_duration(d));
                    }
                    if let Some((a, b)) = m.video {
                        bits.push(format!("{a} × {b}"));
                    }
                    if let Some(c) = &m.codec {
                        bits.push(c.clone());
                    }
                }
                if let Some(n) = children {
                    bits.push(format!("{} {}", if n >= 10_000 { "10 000+".to_string() } else { n.to_string() }, lang.t("mục", "items")));
                }
                ui.label(egui::RichText::new(bits.join("  ·  ")).color(weak));
                if text.is_some() {
                    if self.ql.path != path {
                        self.ql = crate::app::QlState { path: path.clone(), text: crate::qlview::read_text(&path), lines: self.ql.lines, ..Default::default() };
                    }
                    let qtext = self.ql.text.take();
                    let ql = &mut self.ql;
                    let (t, cut) = match &qtext {
                        Some((t, c)) => (t.as_str(), *c),
                        None => (text.as_deref().unwrap_or(""), false),
                    };
                    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    let dark = ui.visuals().dark_mode;
                    let matches = crate::qlview::find_matches(t, &ql.find, 5000);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let r = ui.add(TextEdit::singleline(&mut ql.find).desired_width(180.0).hint_text(lang.t("Tìm trong tệp…", "Find in file…")).char_limit(100));
                        if r.changed() {
                            ql.cur = 0;
                            ql.jump = crate::qlview::find_matches(t, &ql.find, 1).first().map(|m| crate::qlview::line_of(t, m.0) as f32);
                        }
                        let go = |ql: &mut crate::app::QlState, d: isize| {
                            if !matches.is_empty() {
                                ql.cur = (ql.cur as isize + d).rem_euclid(matches.len() as isize) as usize;
                                ql.jump = Some(crate::qlview::line_of(t, matches[ql.cur].0) as f32);
                            }
                        };
                        if (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || ui.small_button("▼").clicked() {
                            go(ql, 1);
                            if r.lost_focus() {
                                r.request_focus();
                            }
                        }
                        if ui.small_button("▲").clicked() {
                            go(ql, -1);
                        }
                        if !ql.find.is_empty() {
                            let n = matches.len();
                            ui.label(egui::RichText::new(if n == 0 { lang.t("không có", "none").to_string() } else { format!("{} / {}{}", ql.cur.min(n - 1) + 1, n, if n >= 5000 { "+" } else { "" }) }).color(weak));
                        }
                        ui.checkbox(&mut ql.lines, lang.t("Số dòng", "Line numbers"));
                        if cut {
                            ui.label(egui::RichText::new(lang.t("(chỉ 96 KB đầu)", "(first 96 KB only)")).color(weak));
                        }
                    });
                    let fid = FontId::monospace(12.5);
                    let lh = ui.painter().layout_no_wrap("A".into(), fid.clone(), Color32::WHITE).size().y;
                    let base = ui.visuals().text_color();
                    let col = |k: crate::highlight::Tok| {
                        use crate::highlight::Tok::*;
                        match (k, dark) {
                            (Plain, _) => base,
                            (Comment, true) => Color32::from_rgb(120, 130, 120),
                            (Comment, false) => Color32::from_rgb(110, 120, 110),
                            (Str, true) => Color32::from_rgb(120, 200, 120),
                            (Str, false) => Color32::from_rgb(30, 130, 60),
                            (Num, true) => Color32::from_rgb(240, 170, 90),
                            (Num, false) => Color32::from_rgb(190, 100, 20),
                            (Kw, true) => Color32::from_rgb(200, 130, 240),
                            (Kw, false) => Color32::from_rgb(140, 50, 190),
                            (Tag, true) => Color32::from_rgb(100, 170, 255),
                            (Tag, false) => Color32::from_rgb(20, 100, 210),
                        }
                    };
                    let spans = crate::highlight::spans(t, &ext);
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap.max_width = f32::INFINITY;
                    let cur = ql.cur.min(matches.len().saturating_sub(1));
                    for (a, b, k, hit) in crate::qlview::overlay(&spans, &matches) {
                        let mut f = egui::TextFormat { font_id: fid.clone(), color: col(k), ..Default::default() };
                        if hit {
                            let is_cur = matches.get(cur).is_some_and(|m| a >= m.0 && b <= m.1);
                            f.background = if is_cur { Color32::from_rgb(255, 150, 40) } else { Color32::from_rgb(235, 200, 60) };
                            f.color = Color32::BLACK;
                        }
                        job.append(&t[a..b], 0.0, f);
                    }
                    let nums: String = if ql.lines { (1..=crate::qlview::line_count(t)).map(|n| format!("{n}\n")).collect() } else { String::new() };
                    let mut sa = ScrollArea::both().auto_shrink([false, false]);
                    if let Some(l) = ql.jump.take() {
                        sa = sa.vertical_scroll_offset((l * lh - 60.0).max(0.0));
                    }
                    sa.show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            if ql.lines {
                                ui.add(egui::Label::new(egui::RichText::new(nums.trim_end()).font(fid.clone()).color(weak)).extend());
                                ui.add_space(6.0);
                            }
                            ui.add(egui::Label::new(job).extend());
                        });
                    });
                    self.ql.text = qtext;
                }
                ui.label(egui::RichText::new(lang.t("Space hoặc Esc để đóng · phím mũi tên để đổi tệp", "Space or Esc to close · arrow keys to switch file")).small().color(weak));
            });
        if !open {
            self.quick_look = false;
        }
    }

    fn diff_ui(&mut self, ctx: &Context) {
        use crate::filediff::{Kind, Outcome};
        let Some(mut st) = self.diff.take() else { return };
        let lang = self.lang;
        if let Some(rx) = &st.rx {
            if let Ok(r) = rx.try_recv() {
                st.outcome = Some(r);
                st.rx = None;
            }
        }
        if st.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut open = true;
        egui::Window::new(format!("{}  ⇄  {}", name(&st.a), name(&st.b)))
            .id(Id::new("diff_win"))
            .collapsible(false)
            .resizable(true)
            .default_size([820.0, 560.0])
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                match &st.outcome {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(lang.t("Đang so sánh…", "Comparing…"));
                        });
                    }
                    Some(Err(e)) => {
                        ui.colored_label(Color32::from_rgb(255, 69, 58), e.as_str());
                    }
                    Some(Ok(Outcome::Identical)) => {
                        ui.colored_label(Color32::from_rgb(48, 209, 88), lang.t("✓ Hai tệp giống hệt nhau", "✓ The files are identical"));
                    }
                    Some(Ok(Outcome::Binary { same: _, size_a, size_b })) => {
                        ui.label(format!("{} ({} / {})", lang.t("Tệp nhị phân (hoặc không phải văn bản) và khác nhau", "Binary (non-text) files that differ"), format_size(*size_a), format_size(*size_b)));
                    }
                    Some(Ok(Outcome::TooBig)) => {
                        ui.label(lang.t("Tệp quá lớn để so sánh từng dòng (giới hạn 4 MB hoặc 100 000 dòng), nhưng kích thước bằng nhau. Dùng Tính checksum để so sánh chính xác.", "Too large to compare line by line (limit 4 MB or 100,000 lines) but the sizes match. Use Checksum for an exact comparison."));
                    }
                    Some(Ok(Outcome::Text { lines, added, removed })) => {
                        ui.horizontal(|ui| {
                            ui.colored_label(Color32::from_rgb(48, 209, 88), format!("+{added}"));
                            ui.colored_label(Color32::from_rgb(255, 69, 58), format!("−{removed}"));
                            ui.checkbox(&mut st.only_changes, lang.t("Chỉ hiện chỗ khác (kèm 3 dòng quanh)", "Only changes (3 lines of context)"));
                        });
                        ui.separator();
                        let rows: Vec<Option<&crate::filediff::Line>> = if st.only_changes { crate::filediff::collapse(lines, 3) } else { lines.iter().map(Some).collect() };
                        let h = 17.0;
                        ScrollArea::both().auto_shrink([false, false]).show_rows(ui, h, rows.len(), |ui, range| {
                            for r in &rows[range] {
                                match r {
                                    None => {
                                        ui.label(egui::RichText::new("⋯").weak().monospace());
                                    }
                                    Some(l) => {
                                        let (sign, col, bg) = match l.kind {
                                            Kind::Same => (' ', ui.visuals().text_color(), None),
                                            Kind::Add => ('+', Color32::from_rgb(48, 209, 88), Some(Color32::from_rgba_unmultiplied(48, 209, 88, 28))),
                                            Kind::Del => ('−', Color32::from_rgb(255, 69, 58), Some(Color32::from_rgba_unmultiplied(255, 69, 58, 28))),
                                        };
                                        let num = |n: Option<usize>| n.map(|x| format!("{x:>5}")).unwrap_or_else(|| "     ".into());
                                        let text = format!("{} {} {} {}", num(l.old), num(l.new), sign, l.text);
                                        let mut rt = egui::RichText::new(text).monospace().size(12.5).color(col);
                                        if let Some(bg) = bg {
                                            rt = rt.background_color(bg);
                                        }
                                        ui.add(egui::Label::new(rt).extend());
                                    }
                                }
                            }
                        });
                    }
                }
            });
        if open {
            self.diff = Some(st);
        } else {
            st.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn sec_ui(&mut self, ctx: &Context) {
        let Some(mut s) = self.sec.take() else { return };
        let lang = self.lang;
        let vi = lang == crate::util::Lang::Vi;
        if let Some(rx) = &s.rx {
            if let Ok(r) = rx.try_recv() {
                s.acl = Some(r);
                s.rx = None;
            }
        }
        let mut open = true;
        let mut unblock = false;
        let title = format!("{} - {}", lang.t("Bảo mật", "Security"), s.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        egui::Window::new(title).id(Id::new("sec_win")).collapsible(false).open(&mut open).default_width(560.0).show(ctx, |ui| {
            ui.strong(lang.t("Đánh dấu tải từ Internet (Mark of the Web)", "Downloaded-from-Internet mark (Mark of the Web)"));
            match &s.motw {
                Some(m) => {
                    ui.label(format!("{}: {}", lang.t("Vùng", "Zone"), m.zone_name(vi)));
                    if let Some(h) = &m.host {
                        ui.label(format!("{}: {}", lang.t("Tải từ", "Downloaded from"), h));
                    }
                    if let Some(r) = &m.referrer {
                        ui.label(format!("{}: {}", lang.t("Trang nguồn", "Referrer"), r));
                    }
                    ui.label(egui::RichText::new(lang.t("Windows có thể cảnh báo (SmartScreen) khi mở tệp này.", "Windows may show a SmartScreen warning when opening this file.")).weak());
                    if ui.button(lang.t("Bỏ chặn tệp", "Unblock file")).clicked() {
                        unblock = true;
                    }
                }
                None => {
                    ui.label(lang.t("Tệp không bị đánh dấu (hoặc ổ đĩa không phải NTFS).", "File is not marked (or the drive is not NTFS)."));
                }
            }
            ui.separator();
            ui.strong(lang.t("Quyền truy cập (ACL, qua icacls)", "Access permissions (ACL, via icacls)"));
            match &s.acl {
                None => {
                    ui.label(lang.t("Đang đọc…", "Reading…"));
                }
                Some(Err(e)) => {
                    ui.colored_label(Color32::from_rgb(220, 70, 60), format!("{}: {}", lang.t("Không đọc được", "Could not read"), e));
                }
                Some(Ok(t)) => {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(t.as_str()).monospace()).selectable(true));
                    });
                    ui.label(egui::RichText::new(lang.t("F = toàn quyền, M = sửa, RX = đọc & chạy, R = đọc, (I) = kế thừa, (OI)(CI) = áp cho tệp/thư mục con.", "F = full, M = modify, RX = read & execute, R = read, (I) = inherited, (OI)(CI) = applies to children.")).weak().small());
                }
            }
        });
        if unblock {
            self.acts.push(Act::Unblock(vec![s.path.clone()]));
        }
        if open {
            self.sec = Some(s);
        }
    }

    fn hex_ui(&mut self, ctx: &Context) {
        let Some(mut h) = self.hexv.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let title = format!("{} - {}", lang.t("Xem hex", "Hex view"), h.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let mut reload = false;
        egui::Window::new(title).id(Id::new("hex_win")).collapsible(false).open(&mut open).default_width(640.0).show(ctx, |ui| {
            let total = h.page.as_ref().map(|p| p.1).unwrap_or(0);
            ui.horizontal(|ui| {
                if ui.button("⏮").clicked() {
                    h.offset = 0;
                    reload = true;
                }
                if ui.button("◀").clicked() {
                    h.offset = crate::hexview::step(h.offset, total, false);
                    reload = true;
                }
                if ui.button("▶").clicked() {
                    h.offset = crate::hexview::step(h.offset, total, true);
                    reload = true;
                }
                if ui.button("⏭").clicked() {
                    h.offset = (total.saturating_sub(1) / crate::hexview::PAGE) * crate::hexview::PAGE;
                    reload = true;
                }
                ui.label(lang.t("Đến vị trí:", "Go to:"));
                let r = ui.add(TextEdit::singleline(&mut h.goto).desired_width(110.0).hint_text("0x1F0"));
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    if let Some(o) = crate::hexview::parse_offset(&h.goto) {
                        h.offset = o.min(total.saturating_sub(1)) / crate::hexview::PAGE * crate::hexview::PAGE;
                        reload = true;
                    }
                }
                ui.label(egui::RichText::new(format!("{} / {}", h.offset, total)).weak());
            });
            ui.separator();
            match &h.page {
                Ok((bytes, _)) => {
                    let rows = crate::hexview::format_rows(bytes, h.offset);
                    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                        for r in rows {
                            ui.label(egui::RichText::new(r).monospace().size(13.0));
                        }
                    });
                    if bytes.is_empty() {
                        ui.label(egui::RichText::new(lang.t("(trống)", "(empty)")).weak());
                    }
                }
                Err(e) => {
                    ui.colored_label(Color32::from_rgb(220, 70, 70), e.clone());
                }
            }
        });
        if reload {
            h.page = crate::hexview::read_page(&h.path, h.offset);
        }
        if open {
            self.hexv = Some(h);
        }
    }

    /// Small name dialogs: rename a bookmark, name a new tab group.
    fn bm_ui(&mut self, ctx: &Context) {
        let lang = self.lang;
        let mut acts: Vec<Act> = Vec::new();
        if let Some((i, mut text, mut first)) = self.bm_edit.take() {
            let mut open = true;
            let mut done = false;
            egui::Window::new(lang.t("Đổi tên dấu trang", "Rename bookmark")).id(Id::new("bm_edit_win")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).open(&mut open).show(ctx, |ui| {
                let r = ui.add(TextEdit::singleline(&mut text).desired_width(280.0));
                if first {
                    r.request_focus();
                    first = false;
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if ui.button("OK").clicked() || enter {
                    acts.push(Act::BookmarkRename(i, text.clone()));
                    done = true;
                }
            });
            if done {
                open = false;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                open = false;
            }
            if open {
                self.bm_edit = Some((i, text, first));
            }
        }
        if let Some((mut text, mut first)) = self.ws_name.take() {
            let mut open = true;
            let mut done = false;
            egui::Window::new(lang.t("Lưu nhóm tab", "Save tab group")).id(Id::new("ws_name_win")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).open(&mut open).show(ctx, |ui| {
                ui.label(lang.t("Tên nhóm (trùng tên sẽ thay thế nhóm cũ):", "Group name (an existing name is replaced):"));
                let r = ui.add(TextEdit::singleline(&mut text).desired_width(280.0));
                if first {
                    r.request_focus();
                    first = false;
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if (ui.button(lang.t("Lưu", "Save")).clicked() || enter) && !text.trim().is_empty() {
                    acts.push(Act::WorkspaceSave(text.clone()));
                    done = true;
                }
            });
            if done {
                open = false;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                open = false;
            }
            if open {
                self.ws_name = Some((text, first));
            }
        }
        self.acts.extend(acts);
    }

    fn xfer_ui(&mut self, ctx: &Context) {
        let Some(mut d) = self.xfer.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let mut go = false;
        // suggestions: other tabs, bookmarks, recent folders, drives
        let mut sugg: Vec<(String, PathBuf)> = Vec::new();
        let mut add = |label: String, p: PathBuf| {
            if !p.as_os_str().is_empty() && !sugg.iter().any(|(_, q)| *q == p) {
                sugg.push((label, p));
            }
        };
        for (i, t) in self.tabs.iter().enumerate() {
            if i != self.active && t.arc.is_none() {
                add(format!("{} {}", lang.t("Tab", "Tab"), t.title(lang)), t.path.clone());
            }
        }
        for b in &self.cfg.bookmarks {
            add(b.name.clone(), PathBuf::from(&b.path));
        }
        for r in self.cfg.recent.iter().take(6) {
            add(display_path(Path::new(r)), PathBuf::from(r));
        }
        for dr in &self.drives {
            add(format!("{} ({})", dr.label, display_path(&dr.path)), dr.path.clone());
        }
        let title = if d.mv { lang.t("Di chuyển tới…", "Move to…") } else { lang.t("Sao chép tới…", "Copy to…") };
        let trimmed = d.text.trim().trim_matches('"').to_string();
        let dest = PathBuf::from(&trimmed);
        let ok = !trimmed.is_empty() && dest.is_dir() && crate::archivefs::split(&dest).is_none();
        // sub-folder list of the typed folder (or of its parent, filtered by what was typed)
        let (base, prefix) = if ok || trimmed.is_empty() { (dest.clone(), String::new()) } else {
            (dest.parent().map(|p| p.to_path_buf()).unwrap_or_default(), dest.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default())
        };
        if d.cache_for != base {
            d.cache_for = base.clone();
            d.subs.clear();
            if !base.as_os_str().is_empty() {
                if let Ok(rd) = std::fs::read_dir(&base) {
                    for e in rd.flatten().take(4000) {
                        if e.file_type().is_ok_and(|t| t.is_dir()) {
                            d.subs.push(e.file_name().to_string_lossy().into_owned());
                        }
                    }
                    d.subs.sort_by_key(|s| s.to_lowercase());
                }
            }
        }
        let mut pick: Option<PathBuf> = None;
        let mut cancel = false;
        egui::Window::new(title)
            .id(Id::new("xfer_win"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                let names: Vec<String> = d.src.iter().take(3).map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect();
                let more = if d.src.len() > 3 { format!(" +{}", d.src.len() - 3) } else { String::new() };
                ui.label(format!("{}{}", names.join(", "), more));
                let r = ui.add(TextEdit::singleline(&mut d.text).desired_width(f32::INFINITY));
                if d.first {
                    r.request_focus();
                    d.first = false;
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let (msg, col) = if ok {
                    (lang.t("Thư mục đích hợp lệ", "Destination folder found"), Color32::from_rgb(52, 199, 89))
                } else {
                    (lang.t("Thư mục chưa tồn tại hoặc không ghi được vào", "Folder does not exist or is read-only"), Color32::from_rgb(235, 70, 60))
                };
                ui.label(egui::RichText::new(msg).color(col).size(12.5));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(lang.t("Thư mục con", "Sub-folders")).strong());
                egui::ScrollArea::vertical().id_salt("xfer_subs").max_height(150.0).auto_shrink([false, true]).show(ui, |ui| {
                    let mut shown = 0;
                    if let Some(par) = base.parent().filter(|_| ok && !base.as_os_str().is_empty()) {
                        if menu_item(ui, "..", "") {
                            pick = Some(par.to_path_buf());
                        }
                    }
                    for s in &d.subs {
                        if !prefix.is_empty() && !s.to_lowercase().starts_with(&prefix) {
                            continue;
                        }
                        if shown >= 200 {
                            break;
                        }
                        shown += 1;
                        if menu_item(ui, &format!("📁 {s}"), "") {
                            pick = Some(base.join(s));
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label(egui::RichText::new(lang.t("Gợi ý", "Suggestions")).strong());
                egui::ScrollArea::vertical().id_salt("xfer_sugg").max_height(120.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (l, p) in &sugg {
                        if menu_item(ui, l, "") {
                            pick = Some(p.clone());
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let label = if d.mv { lang.t("Di chuyển", "Move") } else { lang.t("Sao chép", "Copy") };
                    if ui.add_enabled(ok, egui::Button::new(label)).clicked() || (enter && ok) {
                        go = true;
                    }
                    if ui.button(lang.t("Hủy", "Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            open = false;
        }
        if let Some(p) = pick {
            d.text = display_path(&p);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            open = false;
        }
        if go {
            let kind = if d.mv { crate::ops::OpKind::Move } else { crate::ops::OpKind::Copy };
            self.start_transfer(kind, d.src.clone(), dest, ctx);
            return;
        }
        if open {
            self.xfer = Some(d);
        }
    }

    fn selpat_ui(&mut self, ctx: &Context) {
        let Some((mut text, mut first)) = self.selpat.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let mut mode: Option<u8> = None;
        egui::Window::new(lang.t("Chọn theo mẫu", "Select by pattern"))
            .id(Id::new("selpat_win"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(lang.t("Ví dụ: *.jpg;*.png hoặc IMG_??.*  (dấu ; ngăn cách các mẫu, không phân biệt hoa thường)", "Example: *.jpg;*.png or IMG_??.*  (; separates patterns, case-insensitive)"));
                let r = ui.add(TextEdit::singleline(&mut text).desired_width(320.0));
                if first {
                    r.request_focus();
                    first = false;
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.horizontal(|ui| {
                    if ui.button(lang.t("Chọn", "Select")).clicked() || enter {
                        mode = Some(0);
                    }
                    if ui.button(lang.t("Thêm vào vùng chọn", "Add to selection")).clicked() {
                        mode = Some(1);
                    }
                    if ui.button(lang.t("Bỏ khỏi vùng chọn", "Remove from selection")).clicked() {
                        mode = Some(2);
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            open = false;
        }
        if let Some(m) = mode {
            if !text.trim().is_empty() {
                let n = self.tab().select_pattern(&text, m);
                self.toast(format!("{} {}", n, lang.t("mục khớp", "matches")));
                open = false;
            }
        }
        if open {
            self.selpat = Some((text, first));
        }
    }

    fn split_ui(&mut self, ctx: &Context) {
        use std::sync::atomic::Ordering;
        let Some(mut st) = self.splitter.take() else { return };
        let lang = self.lang;
        let mut reload = false;
        if let Some(rx) = &st.rx {
            if let Ok(r) = rx.try_recv() {
                st.rx = None;
                reload = true;
                st.msg = Some(match r {
                    Ok(m) => (true, m),
                    Err(e) => (false, e),
                });
            }
        }
        let busy = st.rx.is_some();
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        let mut go = false;
        let title = if st.join { lang.t("Ghép các phần", "Join parts") } else { lang.t("Tách tệp", "Split file") };
        egui::Window::new(title)
            .id(Id::new("split_win"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(st.path.display().to_string()).small().weak());
                ui.label(format!("{}: {}", lang.t("Dung lượng", "Size"), format_size(st.total)));
                if st.join {
                    if let Some(base) = crate::splitjoin::base_of_first_part(&st.path) {
                        let n = crate::splitjoin::find_parts(&base).len();
                        ui.label(format!("{} {}", n, lang.t("phần liên tiếp tìm thấy", "consecutive parts found")));
                        ui.label(format!("{}: {}", lang.t("Tạo ra", "Creates"), base.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.label(lang.t("Mỗi phần tối đa (MB)", "Part size (MB)"));
                        ui.add(TextEdit::singleline(&mut st.size_mb).desired_width(70.0));
                        for (label, mb) in [("10", "10"), ("100", "100"), ("700", "700"), ("1 GB", "1024"), ("FAT32", "4095")] {
                            if ui.small_button(label).clicked() {
                                st.size_mb = mb.to_string();
                            }
                        }
                    });
                    if let Ok(mb) = st.size_mb.trim().parse::<u64>() {
                        if mb > 0 {
                            ui.label(egui::RichText::new(format!("≈ {} {}", st.total.div_ceil(mb * 1024 * 1024).max(1), lang.t("phần", "parts"))).weak());
                        }
                    }
                }
                if busy {
                    ui.add(egui::ProgressBar::new(st.done.load(Ordering::Relaxed) as f32 / st.total.max(1) as f32).show_percentage());
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let valid = st.join || st.size_mb.trim().parse::<u64>().is_ok_and(|m| m > 0);
                    if !busy && ui.add_enabled(valid, egui::Button::new(if st.join { lang.t("Ghép", "Join") } else { lang.t("Tách", "Split") })).clicked() {
                        go = true;
                    }
                    if busy && ui.button(lang.t("Hủy", "Cancel")).clicked() {
                        st.cancel.store(true, Ordering::Relaxed);
                    }
                });
                if let Some((good, m)) = &st.msg {
                    ui.colored_label(if *good { Color32::from_rgb(48, 209, 88) } else { Color32::from_rgb(255, 69, 58) }, m.as_str());
                }
            });
        if go {
            st.cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            st.done = std::sync::Arc::new(Default::default());
            st.msg = None;
            let (cancel, done, path, join, ctx2) = (st.cancel.clone(), st.done.clone(), st.path.clone(), st.join, ctx.clone());
            let part = st.size_mb.trim().parse::<u64>().unwrap_or(0).saturating_mul(1024 * 1024);
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let free = path.parent().and_then(crate::winsys::free_space);
                let r = if join {
                    match crate::splitjoin::base_of_first_part(&path) {
                        Some(base) => crate::splitjoin::join(&base, free, &cancel, &done).map(|(p, t)| format!("✓ {} ({})", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), crate::util::format_size(t))),
                        None => Err("not a .001 file".into()),
                    }
                } else {
                    crate::splitjoin::split(&path, part, free, &cancel, &done).map(|v| format!("✓ {} {}", v.len(), "parts"))
                };
                let _ = tx.send(r);
                ctx2.request_repaint();
            });
            st.rx = Some(rx);
        }
        if reload {
            self.tab().reload(true, ctx);
        }
        if open {
            self.splitter = Some(st);
        } else {
            st.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn rules_ui(&mut self, ctx: &Context) {
        if !self.rules_open {
            return;
        }
        let lang = self.lang;
        let mut open = true;
        let mut changed = false;
        let mut remove: Option<usize> = None;
        egui::Window::new(lang.t("Quy tắc tô màu tên tệp", "File name colour rules"))
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(lang.t(
                    "Mỗi dòng là một truy vấn như trong ô tìm kiếm (ext:log, size:>1gb, date:7d, kind:image). Quy tắc đầu tiên khớp sẽ quyết định màu.",
                    "Each line is a search-box query (ext:log, size:>1gb, date:7d, kind:image). The first matching rule decides the colour.",
                )).small().weak());
                ui.add_space(4.0);
                let n = self.cfg.color_rules.len();
                for i in 0..n {
                    ui.horizontal(|ui| {
                        let r = &mut self.cfg.color_rules[i];
                        let c = crate::tags::rgb(r.color.clamp(1, 7));
                        let col = Color32::from_rgb(c[0], c[1], c[2]);
                        egui::ComboBox::from_id_salt(("rule_col", i)).width(48.0).selected_text(egui::RichText::new("●").color(col)).show_ui(ui, |ui| {
                            for k in 1..=7u8 {
                                let c = crate::tags::rgb(k);
                                if ui.selectable_value(&mut r.color, k, egui::RichText::new("●").color(Color32::from_rgb(c[0], c[1], c[2]))).changed() {
                                    changed = true;
                                }
                            }
                        });
                        if ui.add(TextEdit::singleline(&mut r.query).desired_width(330.0).char_limit(200)).changed() {
                            changed = true;
                        }
                        let q = crate::query::Query::parse(&r.query);
                        if !r.query.trim().is_empty() && (!q.has_filters() || q.content.is_some() || q.inside.is_some() || !q.meta.is_empty()) {
                            ui.label(egui::RichText::new("⚠").color(Color32::from_rgb(255, 159, 10))).on_hover_text(lang.t(
                                "Cần ít nhất một bộ lọc (ext:, size:, date:, kind:…); content: và inside: không dùng được ở đây",
                                "Needs at least one filter (ext:, size:, date:, kind:…); content: and inside: are not usable here",
                            ));
                        }
                        if ui.small_button("🗑").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(n < crate::colorrules::MAX_RULES, egui::Button::new(lang.t("+ Thêm quy tắc", "+ Add rule"))).clicked() {
                        self.cfg.color_rules.push(crate::colorrules::Rule { query: String::new(), color: 4 });
                        changed = true;
                    }
                    if ui.button(lang.t("Thêm ví dụ", "Add examples")).clicked() {
                        for r in crate::colorrules::examples() {
                            if self.cfg.color_rules.len() < crate::colorrules::MAX_RULES && !self.cfg.color_rules.contains(&r) {
                                self.cfg.color_rules.push(r);
                            }
                        }
                        changed = true;
                    }
                });
            });
        if let Some(i) = remove {
            self.cfg.color_rules.remove(i);
            changed = true;
        }
        if changed {
            ctx.request_repaint();
        }
        if !open {
            self.rules_open = false;
            self.save_config();
        }
    }

    fn net_ui(&mut self, ctx: &Context) {
        let Some(mut st) = self.net.take() else { return };
        let lang = self.lang;
        if let Some(rx) = &st.rx {
            if let Ok(r) = rx.try_recv() {
                st.rx = None;
                match r {
                    Ok(()) => {
                        st.msg = Some((true, format!("{}: {}", st.letter, lang.t("đã kết nối", "connected"))));
                        st.password.clear();
                    }
                    Err(e) => st.msg = Some((false, e)),
                }
            }
        }
        let busy = st.rx.is_some();
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let used: Vec<char> = self.drives.iter().filter_map(|d| d.path.to_string_lossy().chars().next()).map(|c| c.to_ascii_uppercase()).collect();
        let letters = crate::winsys::free_letters(&used);
        let mapped: Vec<(char, String)> = self
            .drives
            .iter()
            .filter(|d| d.kind == crate::winsys::DriveKind::Network)
            .filter_map(|d| d.path.to_string_lossy().chars().next().map(|c| (c.to_ascii_uppercase(), d.label.clone())))
            .collect();
        let mut open = true;
        let mut go = false;
        let mut unmap: Option<char> = None;
        egui::Window::new(lang.t("Ánh xạ ổ đĩa mạng", "Map network drive"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("net_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(lang.t("Ổ đĩa", "Drive"));
                    egui::ComboBox::from_id_salt("net_letter").selected_text(format!("{}:", st.letter)).show_ui(ui, |ui| {
                        for &c in &letters {
                            ui.selectable_value(&mut st.letter, c, format!("{c}:"));
                        }
                    });
                    ui.end_row();
                    ui.label(lang.t("Đường dẫn", "Folder"));
                    ui.add(TextEdit::singleline(&mut st.remote).desired_width(300.0).hint_text(r"\\server\share  hoặc  https://host/webdav"));
                    ui.end_row();
                    ui.label(lang.t("Tên người dùng", "User name"));
                    ui.add(TextEdit::singleline(&mut st.user).desired_width(300.0).hint_text(lang.t("để trống = tài khoản hiện tại", "empty = current account")));
                    ui.end_row();
                    ui.label(lang.t("Mật khẩu", "Password"));
                    ui.add(TextEdit::singleline(&mut st.password).password(true).desired_width(300.0));
                    ui.end_row();
                });
                ui.checkbox(&mut st.persistent, lang.t("Kết nối lại khi đăng nhập Windows", "Reconnect at sign-in"));
                ui.label(egui::RichText::new(lang.t("Mật khẩu chỉ gửi cho Windows, FastExplorer không lưu.", "The password goes to Windows only; FastExplorer does not store it.")).small().weak());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok = crate::winsys::valid_remote(&st.remote) && !letters.is_empty();
                    if ui.add_enabled(ok && !busy, egui::Button::new(lang.t("Kết nối", "Connect"))).clicked() {
                        go = true;
                    }
                    if busy {
                        ui.spinner();
                    }
                });
                if let Some((good, m)) = &st.msg {
                    ui.colored_label(if *good { Color32::from_rgb(48, 209, 88) } else { Color32::from_rgb(255, 69, 58) }, m.as_str());
                }
                if !mapped.is_empty() {
                    ui.separator();
                    ui.label(lang.t("Ổ đĩa mạng hiện có", "Current network drives"));
                    for (c, label) in &mapped {
                        ui.horizontal(|ui| {
                            ui.label(format!("{c}:  {label}"));
                            if ui.small_button(lang.t("Ngắt kết nối", "Disconnect")).clicked() {
                                unmap = Some(*c);
                            }
                        });
                    }
                }
            });
        if go {
            let (letter, remote, user, persistent) = (st.letter, st.remote.trim().to_string(), st.user.trim().to_string(), st.persistent);
            let mut pw = std::mem::take(&mut st.password);
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let r = crate::winsys::map_drive(letter, &remote, &user, &pw, persistent);
                // best-effort wipe of the in-memory copy
                unsafe { pw.as_bytes_mut().fill(0) };
                let _ = tx.send(r);
                ctx2.request_repaint();
            });
            st.rx = Some(rx);
            st.msg = None;
        }
        if let Some(c) = unmap {
            self.acts.push(Act::NetUnmap(c));
        }
        if open {
            self.net = Some(st);
        } else {
            // best effort: do not leave a typed password lingering in freed memory
            unsafe { st.password.as_bytes_mut().fill(0) };
        }
    }

    fn hash_ui(&mut self, ctx: &Context) {
        use std::sync::atomic::Ordering;
        let Some(mut st) = self.hash.take() else { return };
        let lang = self.lang;
        if let Some(rx) = &st.rx {
            if let Ok(r) = rx.try_recv() {
                st.result = Some(r);
                st.rx = None;
            }
        }
        let running = st.rx.is_some();
        if running {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        let mut copy: Option<String> = None;
        egui::Window::new(lang.t("Checksum", "Checksum"))
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(st.path.display().to_string()).small().weak());
                ui.add_space(4.0);
                if running {
                    let d = st.done.load(Ordering::Relaxed);
                    ui.add(egui::ProgressBar::new(d as f32 / st.size.max(1) as f32).show_percentage());
                }
                match &st.result {
                    Some(Ok(h)) => {
                        egui::Grid::new("hash_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                            for (name, v) in [("MD5", &h.md5), ("SHA-1", &h.sha1), ("SHA-256", &h.sha256)] {
                                ui.label(name);
                                ui.add(egui::Label::new(egui::RichText::new(v.as_str()).monospace().small()).selectable(true));
                                if ui.small_button(lang.t("Chép", "Copy")).clicked() {
                                    copy = Some(v.clone());
                                }
                                ui.end_row();
                            }
                        });
                        ui.add_space(8.0);
                        ui.label(lang.t("Dán checksum để đối chiếu:", "Paste a checksum to verify:"));
                        ui.add(egui::TextEdit::singleline(&mut st.paste).desired_width(f32::INFINITY).hint_text("sha256sum / md5sum"));
                        if !st.paste.trim().is_empty() {
                            match crate::hashx::check(&st.paste, h) {
                                Some(alg) => {
                                    ui.colored_label(Color32::from_rgb(48, 209, 88), format!("✓ {} {}", lang.t("khớp", "matches"), alg));
                                }
                                None => {
                                    ui.colored_label(Color32::from_rgb(255, 69, 58), format!("✗ {}", lang.t("không khớp (hoặc sai độ dài)", "does not match (or wrong length)")));
                                }
                            }
                        }
                    }
                    Some(Err(e)) => {
                        ui.colored_label(Color32::from_rgb(255, 69, 58), e.as_str());
                    }
                    None => {}
                }
            });
        if let Some(t) = copy {
            ctx.copy_text(t);
        }
        if open {
            self.hash = Some(st);
        } else {
            st.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn disk_ui(&mut self, ctx: &Context) {
        use std::sync::atomic::Ordering;
        let Some(mut st) = self.disk.take() else { return };
        let lang = self.lang;
        if let Some(rx) = &st.rx {
            if let Ok(u) = rx.try_recv() {
                st.usage = Some(u);
                st.rx = None;
            }
        }
        let scanning = st.rx.is_some();
        if scanning {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        let mut acts: Vec<Act> = Vec::new();
        egui::Window::new(lang.t("Phân tích dung lượng", "Disk usage")).id(Id::new("disk_win")).collapsible(false).resizable(true).default_size([720.0, 560.0]).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(st.root.parent().is_some_and(|p| !p.as_os_str().is_empty()), egui::Button::new("↑")).on_hover_text(lang.t("Thư mục cha", "Parent folder")).clicked() {
                    if let Some(p) = st.root.parent() {
                        acts.push(Act::DiskDrill(p.to_path_buf()));
                    }
                }
                if ui.button("⟳").on_hover_text(lang.t("Quét lại", "Rescan")).clicked() {
                    acts.push(Act::DiskDrill(st.root.clone()));
                }
                if ui.button(lang.t("Mở trong cửa sổ chính", "Open in main window")).clicked() {
                    acts.push(Act::Navigate(st.root.clone()));
                }
                ui.label(egui::RichText::new(st.root.display().to_string()).small().weak());
            });
            if scanning {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{} {} {}", lang.t("Đang quét…", "Scanning…"), st.seen.load(Ordering::Relaxed), lang.t("mục", "items")));
                    if ui.small_button(lang.t("Dừng", "Stop")).clicked() {
                        st.cancel.store(true, Ordering::Relaxed);
                    }
                });
            }
            let Some(u) = st.usage.clone() else { return };
            ui.label(format!("{} - {} {}{}", crate::util::format_size(u.total), u.files, lang.t("tệp", "files"), if u.cancelled { lang.t("  (chưa quét xong)", "  (incomplete)") } else { "" }));
            if u.nodes.is_empty() {
                ui.label(lang.t("Thư mục trống hoặc không đọc được", "Empty or unreadable folder"));
                return;
            }
            // treemap of the biggest children (the rest is merged into one grey tile)
            let shown: Vec<&crate::diskusage::Node> = u.nodes.iter().filter(|n| n.size > 0).take(60).collect();
            let rest: u64 = u.nodes.iter().filter(|n| n.size > 0).skip(60).map(|n| n.size).sum();
            let mut sizes: Vec<u64> = shown.iter().map(|n| n.size).collect();
            if rest > 0 {
                sizes.push(rest);
            }
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 250.0), Sense::click());
            let tiles = crate::diskusage::treemap(&sizes, rect.width(), rect.height());
            let painter = ui.painter_at(rect);
            let hover = resp.hover_pos();
            let mut hovered: Option<usize> = None;
            for (i, t) in tiles.iter().enumerate() {
                if t[2] < 1.0 || t[3] < 1.0 {
                    continue;
                }
                let r = egui::Rect::from_min_size(rect.min + vec2(t[0], t[1]), vec2(t[2], t[3])).shrink(0.75);
                if hover.is_some_and(|p| r.contains(p)) {
                    hovered = Some(i);
                }
                let col: Color32 = if i < shown.len() { egui::ecolor::Hsva::new((i as f32 * 0.137).fract(), if shown[i].is_dir { 0.5 } else { 0.25 }, 0.78, 1.0).into() } else { Color32::from_gray(120) };
                painter.rect_filled(r, 3.0, if hovered == Some(i) { col.gamma_multiply(1.15) } else { col });
                if r.width() > 60.0 && r.height() > 30.0 {
                    let (name, size) = if i < shown.len() { (shown[i].name.clone(), shown[i].size) } else { (lang.t("Khác", "Other").to_string(), rest) };
                    let font = egui::FontId::proportional(12.0);
                    painter.text(r.min + vec2(5.0, 4.0), Align2::LEFT_TOP, elide_mid(&name, (r.width() / 7.0) as usize), font.clone(), Color32::from_black_alpha(220));
                    painter.text(r.min + vec2(5.0, 19.0), Align2::LEFT_TOP, crate::util::format_size(size), font, Color32::from_black_alpha(170));
                }
            }
            if let Some(i) = hovered {
                if i < shown.len() {
                    let n = shown[i];
                    resp.clone().on_hover_text(format!("{}\n{} ({:.1}%)", n.path.display(), crate::util::format_size(n.size), n.size as f64 * 100.0 / u.total.max(1) as f64));
                    if resp.clicked() && n.is_dir {
                        acts.push(Act::DiskDrill(n.path.clone()));
                    }
                }
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.label(egui::RichText::new(lang.t("Thư mục và tệp con (nhấp đúp thư mục để xem sâu hơn)", "Children (double-click a folder to drill down)")).strong());
                for n in u.nodes.iter().take(200) {
                    let frac = n.size as f32 / u.total.max(1) as f32;
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(90.0, 12.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, ui.visuals().faint_bg_color);
                        ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * frac, r.height())), 2.0, ui.visuals().selection.bg_fill);
                        ui.label(egui::RichText::new(format!("{:>9}  {:>5.1}%", crate::util::format_size(n.size), frac * 100.0)).monospace().size(12.0));
                        let txt = if n.is_dir { format!("📁 {}", n.name) } else { n.name.clone() };
                        let r = ui.add(egui::Label::new(txt).truncate().sense(Sense::click()));
                        if r.double_clicked() {
                            acts.push(if n.is_dir { Act::DiskDrill(n.path.clone()) } else { Act::Open(n.path.clone()) });
                        }
                    });
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(lang.t("Tệp lớn nhất bên trong", "Largest files inside")).strong());
                for (p, s) in &u.top {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{:>9}", crate::util::format_size(*s))).monospace().size(12.0));
                        let shown = p.strip_prefix(&st.root).unwrap_or(p).display().to_string();
                        let r = ui.add(egui::Label::new(shown).truncate().sense(Sense::click()));
                        if r.double_clicked() {
                            acts.push(Act::Open(p.clone()));
                        }
                        r.on_hover_text(lang.t("Nhấp đúp để mở", "Double-click to open"));
                    });
                }
            });
        });
        self.acts.extend(acts);
        if open {
            self.disk = Some(st);
        } else {
            st.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn dups_ui(&mut self, ctx: &Context) {
        use std::sync::atomic::Ordering;
        let Some(mut st) = self.dups.take() else { return };
        let lang = self.lang;
        if let Some(rx) = &st.rx {
            if let Ok(g) = rx.try_recv() {
                st.groups = g;
                st.scanned = true;
                st.rx = None;
            }
        }
        let scanning = st.rx.is_some();
        if scanning {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        let mut trash: Option<Vec<PathBuf>> = None;
        let mut open_path: Option<PathBuf> = None;
        egui::Window::new(lang.t("Tệp trùng lặp", "Duplicate files"))
            .collapsible(false)
            .resizable(true)
            .default_size([680.0, 460.0])
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(st.root.display().to_string()).small().weak());
                ui.add_space(4.0);
                if scanning {
                    let phase = match st.phase.load(Ordering::Relaxed) {
                        0 => lang.t("Đang liệt kê tệp", "Listing files"),
                        1 => lang.t("So sánh đầu tệp", "Comparing file heads"),
                        _ => lang.t("Băm toàn bộ tệp", "Hashing full files"),
                    };
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("{} ({} {})", phase, st.seen.load(Ordering::Relaxed), lang.t("tệp", "files")));
                    });
                } else if st.groups.is_empty() {
                    ui.label(lang.t("Không có tệp trùng lặp ✓", "No duplicate files ✓"));
                } else {
                    let wasted: u64 = st.groups.iter().map(|g| g.wasted()).sum();
                    ui.label(format!("{} {} - {} {}", st.groups.len(), lang.t("nhóm", "groups"), crate::util::format_size(wasted), lang.t("có thể thu hồi", "reclaimable")));
                    ui.horizontal(|ui| {
                        if ui.button(lang.t("Chọn tất cả trừ bản cũ nhất", "Select all but the oldest")).clicked() {
                            st.marked.clear();
                            for g in &st.groups {
                                let mut v: Vec<(std::time::SystemTime, &PathBuf)> = g
                                    .files
                                    .iter()
                                    .map(|p| (std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::now()), p))
                                    .collect();
                                v.sort();
                                for (_, p) in v.into_iter().skip(1) {
                                    st.marked.insert(p.clone());
                                }
                            }
                        }
                        if ui.button(lang.t("Bỏ chọn", "Clear")).clicked() {
                            st.marked.clear();
                        }
                        let n = st.marked.len();
                        if ui.add_enabled(n > 0, egui::Button::new(format!("🗑 {} ({})", lang.t("Chuyển vào Thùng rác", "Move to Recycle Bin"), n))).clicked() {
                            let mut v: Vec<PathBuf> = st.marked.iter().cloned().collect();
                            v.sort();
                            trash = Some(v);
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for (gi, g) in st.groups.iter().enumerate() {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(format!("{} × {}", g.files.len(), crate::util::format_size(g.size))).strong());
                            for p in &g.files {
                                let mut on = st.marked.contains(p);
                                // never allow marking every copy of a group
                                let others_marked = g.files.iter().filter(|q| *q != p && st.marked.contains(*q)).count();
                                let can = on || others_marked + 1 < g.files.len();
                                ui.horizontal(|ui| {
                                    if ui.add_enabled(can, egui::Checkbox::without_text(&mut on)).changed() {
                                        if on {
                                            st.marked.insert(p.clone());
                                        } else {
                                            st.marked.remove(p);
                                        }
                                    }
                                    let r = ui.add(egui::Label::new(p.display().to_string()).truncate().sense(egui::Sense::click()));
                                    if r.double_clicked() {
                                        open_path = Some(p.clone());
                                    }
                                    r.on_hover_text(lang.t("Nhấp đúp để mở", "Double-click to open"));
                                });
                            }
                            let _ = gi;
                        }
                    });
                }
            });
        if let Some(p) = open_path {
            self.acts.push(Act::Open(p));
        }
        if let Some(mut v) = trash {
            // the scan may be minutes old: only recycle files that still exist and keep their size
            let sizes: std::collections::HashMap<&PathBuf, u64> = st.groups.iter().flat_map(|g| g.files.iter().map(move |f| (f, g.size))).collect();
            let stale = v.iter().filter(|p| std::fs::metadata(p).map(|m| !m.is_file() || Some(&m.len()) != sizes.get(p)).unwrap_or(true)).count();
            v.retain(|p| std::fs::metadata(p).map(|m| m.is_file() && Some(&m.len()) == sizes.get(p)).unwrap_or(false));
            if stale > 0 {
                self.toast(format!("{} {}", stale, lang.t("tệp đã thay đổi từ lúc quét, bỏ qua", "files changed since the scan, skipped")));
            }
            for p in &v {
                st.marked.remove(p);
            }
            for g in &mut st.groups {
                g.files.retain(|f| !v.contains(f));
            }
            st.groups.retain(|g| g.files.len() > 1);
            if !v.is_empty() {
                self.acts.push(Act::Trash(v));
            }
        }
        if open {
            self.dups = Some(st);
        } else {
            st.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn compare_ui(&mut self, ctx: &Context) {
        use crate::compare::DiffKind;
        use std::sync::atomic::Ordering;
        let Some(mut st) = self.compare.take() else { return };
        let lang = self.lang;
        if let Some(rx) = &st.scan_rx {
            if let Ok(rows) = rx.try_recv() {
                st.rows = rows;
                st.scan_rx = None;
            }
        }
        let mut rescan = false;
        if let Some(rx) = &st.apply_rx {
            if let Ok(failed) = rx.try_recv() {
                st.apply_rx = None;
                self.toast(if failed == 0 { lang.t("Đã đồng bộ xong", "Sync finished").to_string() } else { format!("{} {}", failed, lang.t("mục thất bại", "items failed")) });
                rescan = true;
            }
        }
        let scanning = st.scan_rx.is_some();
        let applying = st.apply_rx.is_some();
        if scanning || applying {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        let mut l2r = false;
        let mut r2l = false;
        egui::Window::new(lang.t("So sánh thư mục", "Compare folders"))
            .collapsible(false)
            .resizable(true)
            .default_size([640.0, 440.0])
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(format!("{}  ⇄  {}", st.left.display(), st.right.display())).small().weak());
                ui.add_space(4.0);
                if scanning {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(lang.t("Đang quét…", "Scanning…"));
                    });
                } else if st.rows.is_empty() {
                    ui.label(lang.t("Hai thư mục giống hệt nhau ✓", "The folders are identical ✓"));
                } else {
                    ui.label(format!("{} {}", st.rows.len(), lang.t("khác biệt", "differences")));
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(!applying, |ui| {
                            if ui.button(lang.t("Chép trái → phải", "Copy left → right")).clicked() {
                                l2r = true;
                            }
                            if ui.button(lang.t("Chép phải → trái", "Copy right → left")).clicked() {
                                r2l = true;
                            }
                        });
                        if applying {
                            let d = st.done.load(Ordering::Relaxed);
                            ui.add(egui::ProgressBar::new(d as f32 / st.apply_total.max(1) as f32).desired_width(140.0));
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 22.0, st.rows.len(), |ui, range| {
                        for r in &st.rows[range] {
                            let (txt, col) = match r.kind {
                                DiffKind::OnlyLeft => (lang.t("Chỉ bên trái", "Only left"), Color32::from_rgb(10, 132, 255)),
                                DiffKind::OnlyRight => (lang.t("Chỉ bên phải", "Only right"), Color32::from_rgb(191, 90, 242)),
                                DiffKind::LeftNewer => (lang.t("Trái mới hơn", "Left newer"), Color32::from_rgb(48, 209, 88)),
                                DiffKind::RightNewer => (lang.t("Phải mới hơn", "Right newer"), Color32::from_rgb(255, 159, 10)),
                                DiffKind::SizeDiffers => (lang.t("Khác kích thước", "Size differs"), Color32::from_rgb(255, 69, 58)),
                            };
                            ui.horizontal(|ui| {
                                ui.add_sized([110.0, 20.0], egui::Label::new(egui::RichText::new(txt).color(col).small()));
                                let name = format!("{}{}", if r.is_dir { "📁 " } else { "" }, r.rel.display());
                                ui.add(egui::Label::new(name).truncate());
                            });
                        }
                    });
                }
            });
        if l2r {
            App::start_compare_apply(&mut st, true, ctx);
        }
        if r2l {
            App::start_compare_apply(&mut st, false, ctx);
        }
        if rescan {
            st.rows.clear();
            App::start_compare_scan(&mut st, ctx);
        }
        if open {
            self.compare = Some(st);
        } else {
            st.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn batch_ui(&mut self, ctx: &Context) {
        let Some(mut st) = self.batch.take() else { return };
        let lang = self.lang;
        let plan = crate::batch::plan(&st.items, &st.opts);
        let all: Vec<PathBuf> = st.items.iter().map(|x| x.0.clone()).collect();
        let problem = crate::batch::problem(&plan, &all);
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(format!("{} ({})", lang.t("Đổi tên hàng loạt", "Batch rename"), st.items.len()))
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("batch_opts").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(lang.t("Tìm", "Find"));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut st.opts.regex, "Regex");
                        ui.add(TextEdit::singleline(&mut st.opts.find).desired_width(f32::INFINITY));
                    });
                    ui.end_row();
                    ui.label(lang.t("Thay bằng", "Replace with"));
                    ui.add(TextEdit::singleline(&mut st.opts.replace).desired_width(f32::INFINITY));
                    ui.end_row();
                    ui.label(lang.t("Tiền tố", "Prefix"));
                    ui.add(TextEdit::singleline(&mut st.opts.prefix).desired_width(f32::INFINITY));
                    ui.end_row();
                    ui.label(lang.t("Hậu tố", "Suffix"));
                    ui.add(TextEdit::singleline(&mut st.opts.suffix).desired_width(f32::INFINITY));
                    ui.end_row();
                    ui.label(lang.t("Chữ", "Case"));
                    ui.horizontal(|ui| {
                        for (k, l) in [(0u8, lang.t("Giữ", "Keep")), (1, "abc"), (2, "ABC"), (3, "Abc Def")] {
                            ui.selectable_value(&mut st.opts.case, k, l);
                        }
                    });
                    ui.end_row();
                    ui.label(lang.t("Đánh số", "Numbering"));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut st.opts.number, "");
                        ui.add_enabled_ui(st.opts.number, |ui| {
                            ui.label(lang.t("bắt đầu", "start"));
                            ui.add(egui::DragValue::new(&mut st.opts.start).range(0..=999_999));
                            ui.label(lang.t("số chữ số", "digits"));
                            ui.add(egui::DragValue::new(&mut st.opts.digits).range(1..=8));
                        });
                    });
                    ui.end_row();
                });
                if let Some(e) = crate::batch::regex_error(&st.opts) {
                    ui.colored_label(Color32::from_rgb(255, 69, 58), format!("Regex: {e}"));
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new(lang.t("Xem trước", "Preview")).strong());
                ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, (p, is_dir)) in st.items.iter().enumerate() {
                        let old = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let new = crate::batch::new_name(&old, *is_dir, i, &st.opts);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&old).color(ui.visuals().weak_text_color()));
                            if new != old {
                                ui.label("→");
                                ui.label(egui::RichText::new(new).color(App::accent(ui.visuals().dark_mode)));
                            }
                        });
                    }
                });
                if let Some(pr) = &problem {
                    ui.colored_label(Color32::from_rgb(235, 80, 70), pr);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok = !plan.is_empty() && problem.is_none();
                    if ui.add_enabled(ok, egui::Button::new(format!("{} ({})", lang.t("Đổi tên", "Rename"), plan.len()))).clicked() {
                        apply = true;
                    }
                    if ui.button(lang.t("Hủy", "Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }
        if apply {
            match crate::batch::apply(&plan) {
                Ok(done) => {
                    self.push_undo(crate::app::UndoItem::Moved(done));
                    self.refresh_all(ctx);
                    self.toast(format!("{} {}", plan.len(), lang.t("mục đã đổi tên", "item(s) renamed")));
                }
                Err(e) => {
                    self.toast(format!("{}: {e}", lang.t("Không đổi tên được", "Rename failed")));
                    self.batch = Some(st);
                }
            }
            return;
        }
        if open && !cancel {
            self.batch = Some(st);
        }
    }

    // ------------------------------------------------------------ command palette

    fn palette_ui(&mut self, ctx: &Context) {
        let Some(mut pal) = self.palette.take() else { return };
        let lang = self.lang;
        let results = self.palette_results(&pal.query);
        let n = results.len();
        let (down, up, enter, esc) = ctx.input(|i| {
            (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape))
        });
        if down && n > 0 {
            pal.sel = (pal.sel + 1) % n;
        }
        if up && n > 0 {
            pal.sel = (pal.sel + n - 1) % n;
        }
        if pal.sel >= n {
            pal.sel = n.saturating_sub(1);
        }
        let dark = ctx.theme() == egui::Theme::Dark;
        let mut chosen: Option<usize> = if enter && n > 0 { Some(pal.sel) } else { None };
        let screen = ctx.content_rect();
        let acc = App::accent(dark);
        egui::Area::new(Id::new("palette")).order(egui::Order::Foreground).fixed_pos(pos2(screen.center().x - 280.0, screen.top() + 90.0)).show(ctx, |ui| {
            crate::theme::card_frame(dark, Margin::ZERO, Margin::same(10)).fill(if dark { Color32::from_rgba_unmultiplied(34, 34, 40, 245) } else { Color32::from_rgba_unmultiplied(250, 250, 253, 248) }).shadow(egui::epaint::Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(110) }).show(ui, |ui| {
                ui.set_width(560.0);
                let te = ui.add(TextEdit::singleline(&mut pal.query).hint_text(lang.t("Gõ lệnh hoặc tên thư mục…", "Type a command or folder…")).desired_width(f32::INFINITY).margin(vec2(8.0, 7.0)).font(egui::TextStyle::Heading));
                if pal.fresh {
                    te.request_focus();
                    pal.fresh = false;
                }
                if te.changed() {
                    pal.sel = 0;
                }
                ui.add_space(6.0);
                for (i, (label, hint, _)) in results.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                    if i == pal.sel {
                        ui.painter().rect_filled(rect, CornerRadius::same(7), acc.gamma_multiply(if dark { 0.35 } else { 0.22 }));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(7), crate::theme::hover_fill(dark));
                    }
                    ui.painter().text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, font(14.0), ui.visuals().text_color());
                    ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, elide_mid(hint, 46), font(12.0), ui.visuals().weak_text_color());
                    if resp.clicked() {
                        chosen = Some(i);
                    }
                }
                if n == 0 {
                    ui.label(egui::RichText::new(lang.t("Không có kết quả", "No results")).color(ui.visuals().weak_text_color()));
                }
            });
        });
        if let Some(i) = chosen {
            match &results[i].2 {
                Ok(id) => self.acts.push(Act::Command(id)),
                Err(p) => self.acts.push(Act::Navigate(p.clone())),
            }
            return;
        }
        let clicked_outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.pointer_interact_pos().is_some_and(|p| !Rect::from_min_size(pos2(screen.center().x - 290.0, screen.top() + 80.0), vec2(580.0, 80.0 + n as f32 * 30.0)).contains(p));
        if !(esc || clicked_outside) {
            self.palette = Some(pal);
        }
    }

    // ------------------------------------------------------------ overlays

    fn dnd_ghost(&mut self, ctx: &Context) {
        let Some(pl) = egui::DragAndDrop::payload::<DragPaths>(ctx) else { return };
        let Some(pos) = ctx.pointer_interact_pos() else { return };
        // pointer left the window while dragging: hand over to a native OLE drag
        if self.hwnd != 0 && !ctx.content_rect().contains(pos) && ctx.input(|i| i.pointer.primary_down()) {
            let paths = pl.0.clone();
            egui::DragAndDrop::clear_payload(ctx);
            crate::winshell::release_capture();
            if crate::winshell::drag_out(&paths) {
                self.refresh_all(ctx);
            }
            return;
        }
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        let lang = self.lang;
        let m = ctx.input(|i| i.modifiers);
        let verb = if m.ctrl || m.command {
            lang.t("Sao chép", "Copy")
        } else if m.shift {
            lang.t("Di chuyển", "Move")
        } else {
            ""
        };
        let first = pl.0.first().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = if pl.0.len() == 1 { first } else { format!("{} {}", pl.0.len(), lang.t("mục", "items")) };
        let text = if verb.is_empty() { text } else { format!("{verb} · {text}") };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("dnd_ghost")));
        let g = painter.layout_no_wrap(text, font(13.5), Color32::WHITE);
        let r = Rect::from_min_size(pos + vec2(14.0, 14.0), g.size() + vec2(18.0, 10.0));
        painter.rect_filled(r, CornerRadius::same(8), Self::accent(true).gamma_multiply(0.9));
        painter.galley(r.min + vec2(9.0, 5.0), g, Color32::WHITE);
    }

    fn toasts_ui(&mut self, ctx: &Context) {
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(Id::new("toasts"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -44.0])
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                for (msg, _) in self.toasts.iter().rev().take(4) {
                    Frame::popup(ui.style()).corner_radius(8).show(ui, |ui| {
                        ui.label(msg);
                    });
                }
            });
    }

    fn ops_window(&mut self, ctx: &Context) {
        if self.ops.is_empty() || self.ops_hidden {
            return;
        }
        let lang = self.lang;
        let mut acts = Vec::new();
        let mut hide = false;
        egui::Window::new("ops")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::RIGHT_BOTTOM, [-14.0, -42.0])
            .fixed_size([340.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(lang.t("Tiến trình", "Progress")).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("–").clicked() {
                            hide = true;
                        }
                    });
                });
                for op in &self.ops {
                    ui.separator();
                    let pr = &op.progress;
                    let finished = pr.finished.load(AO::Relaxed);
                    let errs = pr.errors.lock().unwrap().clone();
                    ui.label(&op.title);
                    if finished {
                        let cancelled = pr.cancel.load(AO::Relaxed);
                        let msg = if cancelled {
                            lang.t("Đã hủy", "Cancelled")
                        } else if errs.is_empty() {
                            lang.t("Hoàn tất", "Done")
                        } else {
                            lang.t("Xong, có lỗi", "Finished with errors")
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(msg).color(if errs.is_empty() { Color32::from_rgb(60, 180, 100) } else { Color32::from_rgb(230, 90, 80) }));
                            if ui.small_button(lang.t("Đóng", "Dismiss")).clicked() {
                                acts.push(Act::DismissOp(op.id));
                            }
                        });
                        for e in errs.iter().take(4) {
                            ui.label(egui::RichText::new(e).size(12.0).color(Color32::from_rgb(230, 90, 80)));
                        }
                    } else {
                        let paused = pr.paused.load(AO::Relaxed);
                        if pr.queued.load(AO::Relaxed) {
                            ui.label(egui::RichText::new(lang.t("Đang chờ trong hàng đợi…", "Waiting in queue…")).weak());
                        } else if pr.scanning.load(AO::Relaxed) {
                            ui.label(egui::RichText::new(lang.t("Đang chuẩn bị…", "Preparing…")).weak());
                        } else {
                            ui.add(egui::ProgressBar::new(pr.fraction()).show_percentage());
                            let done = pr.done.load(AO::Relaxed);
                            let total = pr.total.load(AO::Relaxed);
                            let active = (op.started.elapsed().as_secs_f64() - pr.idle_ms.load(AO::Relaxed) as f64 / 1000.0).max(0.1);
                            let bps = done as f64 / active;
                            let mut extra = String::new();
                            if paused {
                                extra.push_str(&format!("  ·  {}", lang.t("Đã tạm dừng", "Paused")));
                            } else if total > 0 {
                                extra.push_str(&format!("  ·  {}/s", format_size(bps as u64)));
                                if bps > 1.0 && done > 0 && done < total {
                                    extra.push_str(&format!("  ·  {}", crate::util::format_eta(((total - done) as f64 / bps) as u64)));
                                }
                            }
                            let cur = pr.current.lock().unwrap().clone();
                            ui.label(egui::RichText::new(format!("{cur}{extra}")).size(12.0).weak());
                        }
                        if matches!(op.kind, crate::ops::OpKind::Copy | crate::ops::OpKind::Move | crate::ops::OpKind::Delete) {
                            if ui.small_button(if paused { lang.t("Tiếp tục", "Resume") } else { lang.t("Tạm dừng", "Pause") }).clicked() {
                                acts.push(Act::PauseOp(op.id));
                            }
                        }
                        if ui.small_button(lang.t("Hủy", "Cancel")).clicked() {
                            acts.push(Act::CancelOp(op.id));
                        }
                    }
                }
            });
        if hide {
            self.ops_hidden = true;
        }
        self.acts.append(&mut acts);
    }

    fn dialogs(&mut self, ctx: &Context) {
        let lang = self.lang;
        let mut acts = Vec::new();

        // file conflict
        if self.conflict.is_some() {
            let name = self.conflict.as_ref().map(|c| c.name.clone()).unwrap_or_default();
            let mut choice: Option<Resolution> = None;
            let mut all = self.conflict_all;
            egui::Window::new(lang.t("Tệp đã tồn tại", "File already exists"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("{}: {name}", lang.t("Đích đã có", "Destination already has")));
                    ui.add_space(6.0);
                    ui.checkbox(&mut all, lang.t("Áp dụng cho tất cả", "Apply to all"));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(lang.t("Thay thế", "Replace")).clicked() {
                            choice = Some(Resolution::Replace);
                        }
                        if ui.button(lang.t("Giữ cả hai", "Keep both")).clicked() {
                            choice = Some(Resolution::KeepBoth);
                        }
                        if ui.button(lang.t("Bỏ qua", "Skip")).clicked() {
                            choice = Some(Resolution::Skip);
                        }
                    });
                });
            self.conflict_all = all;
            if let Some(c) = choice {
                if let Some(req) = self.conflict.take() {
                    let _ = req.resp.send((c, all));
                }
            }
        }

        let mut close = false;
        match &mut self.dialog {
            Some(Dialog::ConfirmDelete(paths, permanent)) => {
                let (paths, permanent) = (paths.clone(), *permanent);
                let msg = if paths.len() == 1 {
                    let n = paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    format!("{} \"{n}\"?", if permanent { lang.t("Xóa vĩnh viễn", "Permanently delete") } else { lang.t("Chuyển vào Thùng rác", "Move to Recycle Bin") })
                } else {
                    format!("{} {} {}?", if permanent { lang.t("Xóa vĩnh viễn", "Permanently delete") } else { lang.t("Chuyển vào Thùng rác", "Recycle") }, paths.len(), lang.t("mục", "items"))
                };
                egui::Window::new(lang.t("Xác nhận", "Confirm"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(msg);
                        if permanent {
                            ui.label(egui::RichText::new(lang.t("Không thể hoàn tác.", "This can't be undone.")).color(Color32::from_rgb(230, 90, 80)));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let yes = ui.button(lang.t("Xóa", "Delete")).clicked() || ui.input(|i| i.key_pressed(Key::Enter));
                            if yes {
                                self.acts.push(Act::ConfirmedDelete(paths.clone(), permanent));
                                close = true;
                            }
                            if ui.button(lang.t("Hủy", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                                close = true;
                            }
                        });
                    });
            }
            Some(Dialog::Props(pr)) => {
                let mut open = true;
                let single = pr.paths.len() == 1;
                let title = if single {
                    format!("{} - {}", lang.t("Thuộc tính", "Properties"), pr.paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                } else {
                    lang.t("Thuộc tính", "Properties").to_string()
                };
                egui::Window::new(title)
                    .id(Id::new("props_win"))
                    .collapsible(false)
                    .resizable(true)
                    .default_width(460.0)
                    .open(&mut open)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        if single {
                            ui.horizontal(|ui| {
                                for (i, (vi, en)) in [("Chung", "General"), ("Chi tiết", "Details"), ("Bảo mật", "Security")].into_iter().enumerate() {
                                    ui.selectable_value(&mut pr.tab, i as u8, lang.t(vi, en));
                                }
                            });
                            ui.separator();
                        } else {
                            pr.tab = 0;
                        }
                        let copy_row = |ui: &mut Ui, k: &str, v: &str| {
                            ui.label(egui::RichText::new(k).color(ui.visuals().weak_text_color()));
                            let r = ui.add(egui::Label::new(v).sense(Sense::click()).wrap());
                            if r.on_hover_text(lang.t("Bấm để sao chép", "Click to copy")).clicked() {
                                ui.ctx().copy_text(v.to_string());
                            }
                            ui.end_row();
                        };
                        match pr.tab {
                            1 => {
                                if pr.details.is_empty() {
                                    ui.label(lang.t("Không có thông tin chi tiết cho loại tệp này (EXIF, thẻ nhạc, thời lượng video / nhạc…).", "No details for this file type (EXIF, audio tags, duration…)."));
                                } else {
                                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                                        egui::Grid::new("props_details").num_columns(2).spacing([16.0, 6.0]).striped(true).show(ui, |ui| {
                                            for (k, v) in &pr.details {
                                                copy_row(ui, k, v);
                                            }
                                        });
                                    });
                                }
                            }
                            2 => {
                                ui.strong(lang.t("Nguồn tải về", "Download origin"));
                                match &pr.motw {
                                    Some(m) => {
                                        ui.label(format!("{}: {}", lang.t("Vùng", "Zone"), m.zone_name(lang == Lang::Vi)));
                                        if let Some(h) = &m.host {
                                            ui.label(format!("{}: {h}", lang.t("Tải từ", "From")));
                                        }
                                    }
                                    None => {
                                        ui.label(lang.t("Không có dấu tải từ Internet.", "No Internet-download mark."));
                                    }
                                }
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(lang.t("Quyền truy cập (ACL) và bỏ chặn…", "Permissions (ACL) and unblock…")).clicked() {
                                        acts.push(Act::Security(pr.paths[0].clone()));
                                    }
                                    if pr.paths[0].is_file() && ui.button(lang.t("Tính checksum (MD5 / SHA)…", "Checksums (MD5 / SHA)…")).clicked() {
                                        acts.push(Act::Checksum(pr.paths[0].clone()));
                                    }
                                });
                                ui.label(egui::RichText::new(lang.t("Quét virus: chuột phải, Phần mềm khác.", "Virus scan: right-click, Other programs.")).small().color(ui.visuals().weak_text_color()));
                            }
                            _ => {
                                egui::Grid::new("props").num_columns(2).spacing([16.0, 6.0]).striped(true).show(ui, |ui| {
                                    for (k, v) in &pr.info {
                                        copy_row(ui, k, v);
                                    }
                                    let b = pr.size.bytes.load(AO::Relaxed);
                                    let done = pr.size.done.load(AO::Relaxed);
                                    ui.label(egui::RichText::new(lang.t("Kích thước", "Size")).color(ui.visuals().weak_text_color()));
                                    ui.label(format!("{} ({} {}){}", format_size(b), b, lang.t("byte", "bytes"), if done { "" } else { " …" }));
                                    ui.end_row();
                                    let f = pr.size.files.load(AO::Relaxed);
                                    let d = pr.size.folders.load(AO::Relaxed);
                                    if f + d > 1 {
                                        ui.label(egui::RichText::new(lang.t("Chứa", "Contains")).color(ui.visuals().weak_text_color()));
                                        ui.label(format!("{f} {}, {} {}", lang.t("tệp", "files"), d.saturating_sub(pr.paths.iter().filter(|p| p.is_dir()).count() as u64), lang.t("thư mục con", "subfolders")));
                                        ui.end_row();
                                    }
                                });
                                ui.add_space(6.0);
                                #[allow(unused_mut)]
                                let (mut ro, mut hid) = pr.paths.first().map(|p| crate::ops::get_attrs(p)).unwrap_or((false, false));
                                let (ro0, hid0) = (ro, hid);
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut ro, lang.t("Chỉ đọc", "Read-only"));
                                    #[cfg(windows)]
                                    ui.checkbox(&mut hid, lang.t("Ẩn", "Hidden"));
                                });
                                if (ro != ro0 || hid != hid0) && !pr.paths.is_empty() {
                                    crate::ops::set_attrs(&pr.paths, (ro != ro0).then_some(ro), (hid != hid0).then_some(hid));
                                }
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(lang.t("Sao chép đường dẫn", "Copy path")).clicked() {
                                        acts.push(Act::CopyPath(pr.paths.clone()));
                                    }
                                    if single && ui.button(lang.t("Mở thư mục chứa", "Show in folder")).clicked() {
                                        if let Some(par) = pr.paths[0].parent() {
                                            acts.push(Act::Navigate(par.to_path_buf()));
                                        }
                                        close = true;
                                    }
                                    if single && cfg!(windows) && ui.button(lang.t("Thuộc tính của Windows…", "Windows properties…")).clicked() {
                                        acts.push(Act::ShellProps(pr.paths[0].clone()));
                                    }
                                });
                            }
                        }
                        ui.add_space(8.0);
                        if ui.button(lang.t("Đóng", "Close")).clicked() {
                            close = true;
                        }
                    });
                if !open {
                    close = true;
                }
                if close {
                    pr.size.cancel.store(true, AO::Relaxed);
                }
            }
            Some(Dialog::Extract7z(_)) | Some(Dialog::Compress7z(_)) | Some(Dialog::CompressZip(_)) => {
                let (title, ok_label, extract_of, compress_of, is_zip) = match &self.dialog {
                    Some(Dialog::Extract7z(p)) => (lang.t("Giải nén có mật khẩu", "Extract with password"), lang.t("Giải nén", "Extract"), Some(p.clone()), None, false),
                    Some(Dialog::Compress7z(v)) => (lang.t("Nén thành .7z", "Compress to .7z"), lang.t("Nén", "Compress"), None, Some(v.clone()), false),
                    Some(Dialog::CompressZip(v)) => (lang.t("Nén thành .zip (AES-256)", "Compress to .zip (AES-256)"), lang.t("Nén", "Compress"), None, Some(v.clone()), true),
                    _ => unreachable!(),
                };
                let mut go = false;
                egui::Window::new(title).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(if extract_of.is_some() {
                        lang.t("Nhập mật khẩu của tệp:", "Enter the archive password:")
                    } else {
                        lang.t("Mật khẩu (để trống nếu không cần mã hóa):", "Password (leave empty for no encryption):")
                    });
                    let te = ui.add(TextEdit::singleline(&mut self.pw_text).password(true).desired_width(260.0));
                    te.request_focus();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(ok_label).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                            go = true;
                        }
                        if ui.button(lang.t("Hủy", "Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            close = true;
                        }
                    });
                });
                if go {
                    let pw = std::mem::take(&mut self.pw_text);
                    if let Some(p) = extract_of {
                        self.acts.push(Act::UnzipPw(p, pw.clone()));
                    }
                    if let Some(v) = compress_of {
                        self.acts.push(if is_zip { Act::ZipPw(v, pw) } else { Act::Compress7z(v, pw) });
                    }
                    close = true;
                }
            }
            Some(Dialog::About) => {
                egui::Window::new("FastExplorer")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(lang.t("Trình quản lý tệp nhanh viết bằng Rust.", "A fast file manager written in Rust."));
                        ui.add_space(6.0);
                        let rows: [(&str, &str); 15] = [
                            ("Ctrl+T / Ctrl+W", lang.t("Mở / đóng tab", "New / close tab")),
                            ("Ctrl+Tab", lang.t("Chuyển tab", "Next tab")),
                            ("Ctrl+L / F4", lang.t("Nhập đường dẫn", "Edit address")),
                            ("Ctrl+F", lang.t("Tìm kiếm / lọc", "Search / filter")),
                            ("Alt+← → ↑ / Backspace", lang.t("Quay lại / tiến / lên", "Back / forward / up")),
                            ("F5", lang.t("Làm mới", "Refresh")),
                            ("F2", lang.t("Đổi tên", "Rename")),
                            ("Del / Shift+Del", lang.t("Xóa (Thùng rác / vĩnh viễn)", "Delete (recycle / permanent)")),
                            ("Ctrl+C / X / V", lang.t("Sao chép / cắt / dán (tương thích Explorer)", "Copy / cut / paste (Explorer compatible)")),
                            ("Ctrl+Shift+N", lang.t("Thư mục mới", "New folder")),
                            ("Ctrl+A", lang.t("Chọn tất cả", "Select all")),
                            ("Alt+Enter", lang.t("Thuộc tính", "Properties")),
                            (lang.t("Kéo thả", "Drag & drop"), lang.t("Mặc định: cùng ổ = di chuyển, khác ổ = sao chép", "Same drive = move, other drive = copy")),
                            ("Ctrl / Shift", lang.t("Khi thả: ép sao chép / di chuyển", "While dropping: force copy / move")),
                            (lang.t("Gõ chữ cái", "Type letters"), lang.t("Nhảy tới tệp theo tên", "Jump to a file by name")),
                        ];
                        egui::Grid::new("keys").num_columns(2).spacing([16.0, 3.0]).show(ui, |ui| {
                            for (k, v) in rows {
                                ui.label(egui::RichText::new(k).strong());
                                ui.label(v);
                                ui.end_row();
                            }
                        });
                        ui.add_space(8.0);
                        if ui.button(lang.t("Đóng", "Close")).clicked() {
                            close = true;
                        }
                    });
            }
            None => {}
        }
        if close {
            self.dialog = None;
        }
        self.acts.append(&mut acts);
    }
}

// keep helpers referenced from app.rs
#[allow(dead_code)]
pub fn _unused(_: &Rename) {}


/// Shorten long text in the middle with an ellipsis.
fn elide_mid(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(1);
    let head: String = s.chars().take(keep / 3).collect();
    let tail: String = s.chars().skip(n - (keep - keep / 3)).collect();
    format!("{head}…{tail}")
}

/// Rubber-band (drag a rectangle on empty space) multi-selection for the list and grid views.
#[allow(clippy::too_many_arguments)]
fn band_drive(ui: &Ui, bg: &Response, tab: &mut crate::tab::Tab, body: Rect, left: f32, right: f32, x0: f32, cell_w: f32, acc: Color32, ctrl: bool) {
    if bg.drag_started_by(egui::PointerButton::Primary) {
        if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
            let base = if ctrl { tab.selection.clone() } else { HashSet::new() };
            tab.band = Some((pos2(o.x, o.y - body.top() + tab.scroll_y), base));
        }
    }
    let Some((o, base)) = tab.band.take() else { return };
    if !ui.input(|i| i.pointer.primary_down()) {
        tab.sel_dirty = true;
        return;
    }
    let Some(p) = ui.input(|i| i.pointer.latest_pos()) else {
        tab.band = Some((o, base));
        return;
    };
    let cy = p.y - body.top() + tab.scroll_y;
    let (xa, xb) = (o.x.min(p.x), o.x.max(p.x));
    let (ya, yb) = (o.y.min(cy), o.y.max(cy));
    let mut sel = base.clone();
    sel.extend(tab.band_hits((xa, xb), (ya, yb), left, right, x0, cell_w));
    if sel != tab.selection {
        tab.selection = sel;
        tab.sel_dirty = true;
    }
    // auto-scroll near / beyond the edges
    let edge = 28.0;
    let d = if p.y < body.top() + edge {
        -((body.top() + edge - p.y).min(90.0) / 90.0 * 26.0 + 3.0)
    } else if p.y > body.bottom() - edge {
        (p.y - (body.bottom() - edge)).min(90.0) / 90.0 * 26.0 + 3.0
    } else {
        0.0
    };
    if d != 0.0 {
        tab.pending_scroll = Some((tab.scroll_y + d).max(0.0));
    }
    let r = Rect::from_min_max(pos2(xa, body.top() + ya - tab.scroll_y), pos2(xb, body.top() + yb - tab.scroll_y));
    let pt = ui.painter().with_clip_rect(body);
    pt.rect_filled(r, CornerRadius::same(2), acc.gamma_multiply(0.16));
    pt.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, acc.gamma_multiply(0.85)), StrokeKind::Inside);
    tab.band = Some((o, base));
    ui.ctx().request_repaint();
}
