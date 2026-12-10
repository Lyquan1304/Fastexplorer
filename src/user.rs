//! User customisation, read from a hand-editable `user.json` next to `config.json`:
//! a theme override, keyboard shortcuts and external commands ("plugins").
//!
//! ```json
//! {
//!   "theme": { "accent": "#FF6B35", "card_opacity": 70 },
//!   "shortcuts": { "Ctrl+Shift+T": "terminal", "Ctrl+Alt+C": "user:Mở bằng VS Code" },
//!   "commands": [
//!     { "name": "Mở bằng VS Code", "program": "code", "args": ["{path}"], "on": "selection" }
//!   ]
//! }
//! ```
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct ThemeCfg {
    /// "#RRGGBB" accent colour overriding the built-in accent choice.
    pub accent: Option<String>,
    /// Opacity of the glass cards, 0..=100.
    pub card_opacity: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct UserCmd {
    pub name: String,
    pub program: String,
    /// Arguments; `{path}` `{dir}` `{name}` `{stem}` `{ext}` are replaced.
    pub args: Vec<String>,
    /// "selection" (runs for the selected items) or "folder" (runs once in the current folder).
    pub on: String,
}

impl Default for UserCmd {
    fn default() -> Self {
        UserCmd { name: String::new(), program: String::new(), args: vec![], on: "selection".into() }
    }
}

impl UserCmd {
    pub fn needs_selection(&self) -> bool {
        self.on != "folder"
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct UserFile {
    pub theme: ThemeCfg,
    pub shortcuts: BTreeMap<String, String>,
    pub commands: Vec<UserCmd>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: egui::Key,
}

/// Parse "Ctrl+Shift+T", "Alt+Left", "F5"...
pub fn parse_shortcut(s: &str) -> Option<Shortcut> {
    let mut sc = Shortcut { ctrl: false, shift: false, alt: false, key: egui::Key::A };
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => sc.ctrl = true,
            "shift" => sc.shift = true,
            "alt" | "option" => sc.alt = true,
            "del" => key = Some(egui::Key::Delete),
            "esc" => key = Some(egui::Key::Escape),
            "\\" | "backslash" => key = Some(egui::Key::Backslash),
            other => {
                let name = {
                    let mut c = other.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                };
                key = egui::Key::from_name(&name).or_else(|| egui::Key::from_name(part));
                key?;
            }
        }
    }
    sc.key = key?;
    Some(sc)
}

pub fn hex_rgb(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Replace `{path}`-style placeholders for one item.
pub fn expand(arg: &str, path: &Path, dir: &Path) -> String {
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    arg.replace("{path}", &path.to_string_lossy())
        .replace("{dir}", &dir.to_string_lossy())
        .replace("{name}", &name)
        .replace("{stem}", &stem)
        .replace("{ext}", &ext)
}

fn uses_item(cmd: &UserCmd) -> bool {
    cmd.args.iter().any(|a| ["{path}", "{name}", "{stem}", "{ext}"].iter().any(|k| a.contains(k)))
}

/// Run a user command. Returns how many processes were started, or an error text.
pub fn run(cmd: &UserCmd, selection: &[PathBuf], cwd: &Path) -> Result<usize, String> {
    if cmd.program.trim().is_empty() {
        return Err("program trống".into());
    }
    let items: Vec<PathBuf> = if cmd.needs_selection() {
        if selection.is_empty() {
            return Err("chưa chọn mục nào".into());
        }
        if uses_item(cmd) {
            selection.to_vec()
        } else {
            vec![selection[0].clone()]
        }
    } else {
        vec![cwd.to_path_buf()]
    };
    let mut started = 0;
    for it in items {
        let dir = if cmd.needs_selection() { it.parent().unwrap_or(cwd).to_path_buf() } else { cwd.to_path_buf() };
        let mut c = std::process::Command::new(&cmd.program);
        c.args(cmd.args.iter().map(|a| expand(a, &it, &dir))).current_dir(cwd);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = c.spawn().map_err(|e| format!("{}: {e}", cmd.program))?;
        // reap the child so finished commands don't linger as zombie processes
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        started += 1;
    }
    Ok(started)
}

/// Loaded customisation, ready for use at run time.
#[derive(Default, Clone)]
pub struct User {
    pub file: UserFile,
    /// (shortcut, command id) — ids are builtin ids or "user:N".
    pub shortcuts: Vec<(Shortcut, &'static str)>,
    /// Problems found while loading, shown to the user.
    pub errors: Vec<String>,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

pub fn file_path() -> PathBuf {
    crate::winsys::config_dir().join("user.json")
}

/// Template written the first time the user asks to edit the file.
pub const TEMPLATE: &str = r##"{
  "theme": {
    "accent": "#0A84FF",
    "card_opacity": 60
  },
  "shortcuts": {
    "Ctrl+Shift+T": "terminal",
    "Ctrl+Alt+C": "user:Mở bằng VS Code"
  },
  "commands": [
    { "name": "Mở bằng VS Code", "program": "code", "args": ["{path}"], "on": "selection" },
    { "name": "Mở Git Bash tại đây", "program": "git-bash", "args": ["--cd={dir}"], "on": "folder" }
  ]
}
"##;

static MENU: RwLock<Vec<(&'static str, String, bool)>> = RwLock::new(Vec::new());

/// Commands for context menus: (command id, name, needs selection).
pub fn menu_items() -> Vec<(&'static str, String, bool)> {
    MENU.read().map(|m| m.clone()).unwrap_or_default()
}

impl User {
    pub fn from_file(file: UserFile) -> User {
        let mut errors = Vec::new();
        let mut ids: Vec<(String, &'static str)> = Vec::new();
        let mut menu = Vec::new();
        for (i, c) in file.commands.iter().enumerate() {
            if c.name.trim().is_empty() {
                errors.push(format!("commands[{i}]: thiếu name"));
                continue;
            }
            let id = leak(format!("user:{i}"));
            ids.push((c.name.clone(), id));
            menu.push((id, c.name.clone(), c.needs_selection()));
        }
        if let Ok(mut m) = MENU.write() {
            *m = menu;
        }
        let mut shortcuts = Vec::new();
        for (k, v) in &file.shortcuts {
            let Some(sc) = parse_shortcut(k) else {
                errors.push(format!("phím tắt không hiểu: {k}"));
                continue;
            };
            let target: Option<&'static str> = if let Some(name) = v.strip_prefix("user:") {
                ids.iter().find(|(n, _)| n == name).map(|(_, id)| *id)
            } else {
                crate::app::COMMANDS.iter().find(|(id, _, _)| id == v).map(|(id, _, _)| *id)
            };
            match target {
                Some(t) => shortcuts.push((sc, t)),
                None => errors.push(format!("{k}: không có lệnh \"{v}\"")),
            }
        }
        User { file, shortcuts, errors }
    }

    /// Read `user.json`; a missing file is fine, a broken one reports an error.
    pub fn load() -> User {
        match std::fs::read_to_string(file_path()) {
            Ok(s) => match serde_json::from_str::<UserFile>(&s) {
                Ok(f) => User::from_file(f),
                Err(e) => {
                    let mut u = User::from_file(UserFile::default());
                    u.errors.push(format!("user.json: {e}"));
                    u
                }
            },
            Err(_) => User::from_file(UserFile::default()),
        }
    }

    pub fn command(&self, id: &str) -> Option<&UserCmd> {
        self.file.commands.get(id.strip_prefix("user:")?.parse::<usize>().ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_parse() {
        let s = parse_shortcut("Ctrl+Shift+T").unwrap();
        assert!(s.ctrl && s.shift && !s.alt && s.key == egui::Key::T);
        assert_eq!(parse_shortcut("alt+left").unwrap().key, egui::Key::ArrowLeft);
        assert_eq!(parse_shortcut("F5").unwrap().key, egui::Key::F5);
        assert_eq!(parse_shortcut("Ctrl+Del").unwrap().key, egui::Key::Delete);
        assert_eq!(parse_shortcut("Ctrl+\\").unwrap().key, egui::Key::Backslash);
        assert!(parse_shortcut("Ctrl+").is_none());
        assert!(parse_shortcut("Ctrl+Banana").is_none());
    }

    #[test]
    fn hex_and_expand() {
        assert_eq!(hex_rgb("#FF6B35"), Some([255, 107, 53]));
        assert_eq!(hex_rgb("ff6b35"), Some([255, 107, 53]));
        assert_eq!(hex_rgb("#12"), None);
        let p = Path::new("/a/b/report.final.txt");
        assert_eq!(expand("{dir}|{name}|{stem}|{ext}|{path}", p, Path::new("/a/b")), "/a/b|report.final.txt|report.final|txt|/a/b/report.final.txt");
    }

    #[test]
    fn load_and_resolve() {
        let f: UserFile = serde_json::from_str(
            r#"{"shortcuts":{"Ctrl+Alt+C":"user:Hi","Ctrl+Shift+T":"terminal","Ctrl+X+Y":"nope","F9":"missing"},
                "commands":[{"name":"Hi","program":"echo","args":["{name}"]},{"name":"","program":"x"}]}"#,
        )
        .unwrap();
        let u = User::from_file(f);
        assert!(u.shortcuts.iter().any(|(_, id)| *id == "user:0"));
        assert!(u.shortcuts.iter().any(|(_, id)| *id == "terminal"));
        assert_eq!(u.errors.len(), 3, "{:?}", u.errors);
        assert!(u.command("user:0").is_some());
        assert!(u.command("user:7").is_none());
    }

    #[test]
    fn run_requires_selection() {
        let c = UserCmd { name: "x".into(), program: "true".into(), args: vec!["{path}".into()], on: "selection".into() };
        assert!(run(&c, &[], Path::new("/")).is_err());
        #[cfg(unix)]
        assert_eq!(run(&c, &[PathBuf::from("/tmp"), PathBuf::from("/")], Path::new("/")).unwrap(), 2);
    }
}
