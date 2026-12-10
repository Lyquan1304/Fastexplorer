//! "Other programs" menu: well-known programs found on this PC (7-Zip, Mp3tag, Notepad++, VS Code,
//! Windows Defender, Malwarebytes) plus whatever other programs add to the Windows context menu
//! (Bitdefender, Malwarebytes, WinRAR ...), read from the system menu and cached for a short time.
use crate::winshell::ShellEntry;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Handle of the main window (set once it is known); needed to ask the shell for its menu.
pub static HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Debug)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub exe: PathBuf,
}

/// (id, name, locations relative to a Program Files / Programs folder)
const KNOWN: &[(&str, &str, &[&str])] = &[
    ("7zfm", "7-Zip", &["7-Zip\\7zFM.exe"]),
    ("mp3tag", "Mp3tag", &["Mp3tag\\Mp3tag.exe"]),
    ("npp", "Notepad++", &["Notepad++\\notepad++.exe"]),
    ("code", "Visual Studio Code", &["Microsoft VS Code\\Code.exe"]),
    ("defender", "Microsoft Defender", &["Windows Defender\\MpCmdRun.exe"]),
    ("mbam", "Malwarebytes", &["Malwarebytes\\Anti-Malware\\mbam.exe"]),
];

fn roots() -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain(std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Programs")))
        .collect()
}

/// Known programs that exist on this PC (looked up once).
pub fn installed() -> &'static [Tool] {
    static T: OnceLock<Vec<Tool>> = OnceLock::new();
    T.get_or_init(|| {
        if !cfg!(windows) {
            return Vec::new();
        }
        let roots = roots();
        KNOWN
            .iter()
            .filter_map(|(id, name, rels)| {
                roots.iter().flat_map(|r| rels.iter().map(move |rel| r.join(rel))).find(|p| p.is_file()).map(|exe| Tool { id, name, exe })
            })
            .collect()
    })
}

pub fn tool(id: &str) -> Option<&'static Tool> {
    installed().iter().find(|t| t.id == id)
}

/// Arguments for `id` on `paths`; `None` when the program cannot take them (or a path is unsafe to quote).
pub fn args_for(id: &str, paths: &[PathBuf]) -> Option<String> {
    if paths.is_empty() || paths.iter().any(|p| p.to_string_lossy().contains('"')) {
        return None;
    }
    let q = |p: &Path| format!("\"{}\"", p.to_string_lossy());
    Some(match id {
        "7zfm" | "npp" | "mbam" => q(&paths[0]),
        "mp3tag" => paths.iter().take(200).map(|p| q(p)).collect::<Vec<_>>().join(" "),
        "code" => q(&paths[0]),
        _ => return None,
    })
}

/// `cmd /k` line that scans one path with Microsoft Defender's command-line scanner (output stays visible).
/// Refused for paths that `cmd` would expand (`%`) or treat specially.
pub fn defender_cmdline(exe: &Path, path: &Path) -> Option<String> {
    let (e, p) = (exe.to_string_lossy(), path.to_string_lossy());
    if p.contains(['"', '%', '^', '!']) || e.contains(['"', '%', '^', '!']) {
        return None;
    }
    // ScanType 3 = custom scan of -File
    Some(format!("/k \"\"{e}\" -Scan -ScanType 3 -File \"{p}\"\""))
}

thread_local! {
    static CACHE: RefCell<Option<(Vec<PathBuf>, Instant, Vec<ShellEntry>)>> = const { RefCell::new(None) };
}

/// Menu entries other programs add for `paths`. Loaded on first use, then reused for 30 s (loading asks every
/// installed shell extension, which can take a moment).
pub fn shell_entries(paths: &[PathBuf]) -> Vec<ShellEntry> {
    let hwnd = HWND.load(Ordering::Relaxed);
    if hwnd == 0 || paths.is_empty() {
        return Vec::new();
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((p, t, e)) = c.as_ref() {
            if p == paths && t.elapsed() < Duration::from_secs(30) {
                return e.clone();
            }
        }
        let e = crate::winshell::shell_entries(hwnd, paths);
        *c = Some((paths.to_vec(), Instant::now(), e.clone()));
        e
    })
}

pub fn forget_cache() {
    CACHE.with(|c| *c.borrow_mut() = None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_refuses_unsafe_paths() {
        let p = vec![PathBuf::from("C:\\a b\\x.mp3"), PathBuf::from("C:\\c.mp3")];
        assert_eq!(args_for("mp3tag", &p).unwrap(), "\"C:\\a b\\x.mp3\" \"C:\\c.mp3\"");
        assert_eq!(args_for("7zfm", &p).unwrap(), "\"C:\\a b\\x.mp3\"");
        assert!(args_for("mp3tag", &[PathBuf::from("C:\\a\"b")]).is_none());
        assert!(args_for("unknown", &p).is_none());
        assert!(args_for("code", &[]).is_none());
    }

    #[test]
    fn defender_line_refuses_cmd_metacharacters() {
        let exe = Path::new("C:\\Program Files\\Windows Defender\\MpCmdRun.exe");
        let l = defender_cmdline(exe, Path::new("C:\\x\\a.exe")).unwrap();
        assert!(l.starts_with("/k ") && l.contains("-File \"C:\\x\\a.exe\""));
        for bad in ["C:\\%PATH%\\a", "C:\\a^b", "C:\\a!b"] {
            assert!(defender_cmdline(exe, Path::new(bad)).is_none());
        }
    }

    #[test]
    fn native_filter() {
        assert!(crate::winshell::is_native_entry("Cut", ""));
        assert!(crate::winshell::is_native_entry("Sao chép", ""));
        assert!(crate::winshell::is_native_entry("Whatever", "properties"));
        assert!(!crate::winshell::is_native_entry("Scan with Bitdefender", ""));
        assert!(!crate::winshell::is_native_entry("Edit with Mp3tag", ""));
    }
}
