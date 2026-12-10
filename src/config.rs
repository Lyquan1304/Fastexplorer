use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// 0 = follow system, 1 = light, 2 = dark
    pub theme: u8,
    pub lang: String,
    pub show_hidden: bool,
    pub pinned: Vec<String>,
    pub tabs: Vec<String>,
    pub active_tab: usize,
    /// widths of: modified, type, size, location
    pub col_w: [f32; 4],
    pub sidebar_w: f32,
    pub win_size: Option<[f32; 2]>,
    pub win_pos: Option<[f32; 2]>,
    pub maximized: bool,
    pub sort_col: u8,
    pub sort_asc: bool,
    pub confirm_trash: bool,
    pub color_rules: Vec<crate::colorrules::Rule>,
    pub verify_copy: bool,
    /// show folder sizes in the Size column (computed in the background)
    pub folder_sizes: bool,
    /// run copy / move jobs one after another
    pub queue_ops: bool,
    /// Git status letters on files (runs the installed `git`); the branch name needs no setting
    pub git_status: bool,
    /// details list: extra column with artist / title or camera
    pub info_col: bool,
    /// liquid-glass look (translucent panels, OS blur on Windows)
    pub glass: bool,
    /// accent colour index (see App::accent_of)
    pub accent: u8,
    /// 0 = native title bar, 1 = macOS-style (traffic lights, drawn by the app)
    pub titlebar: u8,
    /// 0 = details, 1 = icons
    pub view_mode: u8,
    /// UI zoom factor (1.0 = 100%)
    pub ui_scale: f32,
    pub high_contrast: bool,
    pub icon_size: f32,
    pub preview: bool,
    pub preview_w: f32,
    /// use real Windows shell icons for files
    pub sys_icons: bool,
    pub zebra: bool,
    /// row height: 0 compact, 1 normal, 2 relaxed
    pub density: u8,
    pub saved_searches: Vec<String>,
    /// colour tags: path -> colour index (1..=7)
    pub tags: std::collections::HashMap<String, u8>,
    pub recent: Vec<String>,
    /// remembered view mode and sort per folder (newest last, capped)
    pub folder_views: Vec<FolderView>,
    /// named bookmarks shown in the sidebar
    pub bookmarks: Vec<Bookmark>,
    /// saved groups of tabs
    pub workspaces: Vec<Workspace>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Bookmark {
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Workspace {
    pub name: String,
    pub tabs: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct FolderView {
    pub path: String,
    pub view: u8,
    pub col: u8,
    pub asc: bool,
}

/// Remember `(view, col, asc)` for `path`, newest last, at most `cap` entries.
pub fn remember_view(list: &mut Vec<FolderView>, path: &str, st: (u8, u8, bool), cap: usize) {
    list.retain(|f| f.path != path);
    list.push(FolderView { path: path.to_string(), view: st.0, col: st.1, asc: st.2 });
    if list.len() > cap {
        let drop = list.len() - cap;
        list.drain(..drop);
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: 0,
            lang: "vi".into(),
            show_hidden: false,
            pinned: vec![],
            tabs: vec![],
            active_tab: 0,
            col_w: [150.0, 120.0, 90.0, 220.0],
            sidebar_w: 230.0,
            win_size: None,
            win_pos: None,
            maximized: false,
            sort_col: 0,
            sort_asc: true,
            confirm_trash: false,
            color_rules: Vec::new(),
            verify_copy: false,
            folder_sizes: false,
            queue_ops: true,
            git_status: false,
            info_col: false,
            glass: true,
            accent: 0,
            titlebar: 1,
            view_mode: 0,
            ui_scale: 1.0,
            high_contrast: false,
            icon_size: 96.0,
            preview: false,
            preview_w: 300.0,
            sys_icons: true,
            zebra: true,
            density: 1,
            saved_searches: Vec::new(),
            tags: Default::default(),
            recent: vec![],
            folder_views: vec![],
            bookmarks: vec![],
            workspaces: vec![],
        }
    }
}

fn path() -> PathBuf {
    crate::winsys::config_dir().join("config.json")
}

impl Config {
    pub fn load() -> Config {
        Self::load_from(&path())
    }

    /// Read a config; a file that exists but can't be parsed is kept as `*.bad` (so the next
    /// save doesn't silently destroy the user's tags / pins / saved searches) and defaults are used.
    pub fn load_from(p: &std::path::Path) -> Config {
        let Ok(s) = std::fs::read_to_string(p) else { return Config::default() };
        match serde_json::from_str::<Config>(&s) {
            Ok(mut c) => {
                c.sanitize();
                c
            }
            Err(_) => {
                let _ = std::fs::copy(p, p.with_extension("json.bad"));
                Config::default()
            }
        }
    }

    /// Clamp lists that drive per-frame work, so a hand-edited or damaged file cannot freeze the UI.
    pub fn sanitize(&mut self) {
        self.color_rules.truncate(crate::colorrules::MAX_RULES);
        for r in &mut self.color_rules {
            if r.query.len() > 200 {
                r.query = r.query.chars().take(200).collect();
            }
            r.color = r.color.clamp(1, 7);
        }
        self.folder_views.truncate(500);
        crate::bookmarks::sanitize(&mut self.bookmarks, &mut self.workspaces);
    }

    pub fn save(&self) {
        let p = path();
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = write_atomic(&p, &s);
        }
    }
}

/// Write via a temporary file and rename, so a crash or power loss can't leave a half-written file.
pub fn write_atomic(p: &std::path::Path, data: &str) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, p).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn sanitize_clamps_lists() {
        let mut c = super::Config::default();
        c.color_rules = (0..500).map(|i| crate::colorrules::Rule { query: "x".repeat(10_000 + i), color: 200 }).collect();
        c.sanitize();
        assert_eq!(c.color_rules.len(), crate::colorrules::MAX_RULES);
        assert!(c.color_rules.iter().all(|r| r.query.len() <= 200 && r.color == 7));
    }

    use super::*;

    #[test]
    fn atomic_save_and_corrupt_backup() {
        let d = std::env::temp_dir().join(format!("fe_cfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("sub/config.json");
        let mut c = Config::default();
        c.tags.insert("/x".into(), 3);
        write_atomic(&p, &serde_json::to_string(&c).unwrap()).unwrap();
        assert!(!p.with_extension("json.tmp").exists());
        assert_eq!(Config::load_from(&p).tags.get("/x"), Some(&3));
        // corrupt file: defaults are used but the original is preserved
        std::fs::write(&p, "{ not json").unwrap();
        assert!(Config::load_from(&p).tags.is_empty());
        assert_eq!(std::fs::read_to_string(p.with_extension("json.bad")).unwrap(), "{ not json");
        // missing file is not an error and makes no backup
        assert!(Config::load_from(&d.join("none.json")).tags.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;

    #[test]
    fn remember_view_dedups_and_caps() {
        let mut v = Vec::new();
        remember_view(&mut v, "a", (1, 0, true), 2);
        remember_view(&mut v, "b", (0, 1, false), 2);
        remember_view(&mut v, "a", (2, 0, true), 2); // moves a to the end with new state
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].path, "a");
        assert_eq!(v[1].view, 2);
        remember_view(&mut v, "c", (0, 0, true), 2);
        assert_eq!(v.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["a", "c"]);
    }
}
