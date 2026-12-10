#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(deprecated, dead_code)]

mod app;
mod batch;
mod colorrules;
mod compare;
mod config;
mod filediff;
mod fsx;
mod gitx;
mod hashx;
mod highlight;
mod foldersize;
mod archivefs;
mod audiotag;
mod bookmarks;
mod diskusage;
mod exifx;
mod hexview;
mod links;
mod newfile;
mod addrac;
mod othertools;
mod shortcut;
mod icons;
mod media;
mod log;
mod mft;
mod ops;
mod query;
mod sendto;
mod splitjoin;
mod tab;
mod tags;
mod thumbs;
mod theme;
mod tree;
mod ui;
mod user;
mod qlview;
mod rowinfo;
mod security;
mod util;
mod winshell;
mod winsys;

use std::path::PathBuf;

/// Windows passes a drive root as `"D:\"`, which command-line parsing turns into `D:"`
/// (the backslash escapes the quote). Undo that, and never leave a bare `D:` (= "current
/// directory of drive D").
fn normalize_cli_path(a: &str) -> String {
    let t = a.trim_matches('"');
    let b = t.as_bytes();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return format!("{t}\\");
    }
    t.to_string()
}

/// Parse command line: `fastexplorer [path]`, also understands Explorer's
/// `/select,<file>` and `/root,<dir>` so it can be used as a drop-in handler.
fn parse_args() -> (Option<PathBuf>, Option<PathBuf>) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    parse_from(&args)
}

/// Case-insensitive (ASCII only) prefix strip that works on the original string, so byte
/// offsets stay valid even when the rest contains characters whose lowercase form is longer.
fn strip_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

fn parse_from(args: &[String]) -> (Option<PathBuf>, Option<PathBuf>) {
    let mut dir = None;
    let mut select = None;
    for a in args {
        if let Some(rest) = strip_ci(a, "/select,").or_else(|| strip_ci(a, "--select=")) {
            let p = PathBuf::from(rest.trim_matches('"'));
            dir = p.parent().map(|x| x.to_path_buf());
            select = Some(p);
        } else if let Some(rest) = strip_ci(a, "/root,") {
            dir = Some(PathBuf::from(rest.trim_matches('"')));
        } else if strip_ci(a, "/e,").is_some() || a.starts_with('-') || a.eq_ignore_ascii_case("/n") || a.eq_ignore_ascii_case("/separate") {
            continue;
        } else if dir.is_none() {
            let p = PathBuf::from(normalize_cli_path(a));
            if p.is_dir() {
                dir = Some(p);
            } else if p.exists() {
                dir = p.parent().map(|x| x.to_path_buf());
                select = Some(p);
            }
        }
    }
    (dir, select)
}

#[cfg(test)]
mod arg_tests {
    use super::*;

    #[test]
    fn select_with_unicode_never_panics() {
        // 'İ' lowercases to two chars; the old offset arithmetic sliced mid-character
        for a in ["/SELECT,C:\\İİİ\\ǅ.txt", "/select,\"C:\\a b\\c.txt\"", "/ROOT,D:\\ß", "--SELECT=İ", "/Kelvin", "/", "", "/sel", "ÀÀÀÀÀÀÀÀ"] {
            let _ = parse_from(&[a.to_string()]);
        }
        let (dir, sel) = parse_from(&["/select,C:\\x\\İ.txt".to_string()]);
        assert_eq!(sel.unwrap().to_string_lossy(), "C:\\x\\İ.txt");
        let _ = dir;
        let (d, _) = parse_from(&["/Root,D:\\Data".to_string()]);
        assert_eq!(d.unwrap().to_string_lossy(), "D:\\Data");
    }
}

fn app_icon() -> egui::IconData {
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    let mut put = |x0: usize, y0: usize, x1: usize, y1: usize, c: [u8; 4]| {
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * n + x) * 4;
                rgba[i..i + 4].copy_from_slice(&c);
            }
        }
    };
    put(6, 12, 28, 22, [224, 168, 46, 255]);
    put(6, 18, 58, 54, [224, 168, 46, 255]);
    put(6, 26, 58, 54, [255, 208, 84, 255]);
    put(20, 34, 44, 38, [255, 255, 255, 230]);
    put(20, 42, 36, 46, [255, 255, 255, 230]);
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

fn main() -> eframe::Result {
    winsys::init_process();
    log::init();
    let cfg = config::Config::load();
    let (dir, select) = parse_args();

    let mut vp = egui::ViewportBuilder::default()
        .with_title("FastExplorer")
        .with_min_inner_size([640.0, 400.0])
        .with_drag_and_drop(true)
        .with_transparent(cfg.glass)
        .with_decorations(cfg.titlebar == 0)
        .with_icon(app_icon());
    let size = cfg.win_size.unwrap_or([1180.0, 720.0]);
    vp = vp.with_inner_size(size);
    if let Some(p) = cfg.win_pos {
        vp = vp.with_position(p);
    }
    if cfg.maximized {
        vp = vp.with_maximized(true);
    }
    let options = eframe::NativeOptions {
        viewport: vp,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "FastExplorer",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, cfg, dir, select)))),
    )
}

#[cfg(test)]
mod tests {
    use super::normalize_cli_path;

    #[test]
    fn drive_root_from_shell_verb() {
        assert_eq!(normalize_cli_path("D:\""), "D:\\");
        assert_eq!(normalize_cli_path("D:"), "D:\\");
        assert_eq!(normalize_cli_path("\"C:\\Users\\me\""), "C:\\Users\\me");
        assert_eq!(normalize_cli_path("/tmp/x"), "/tmp/x");
    }
}
