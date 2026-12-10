//! Git awareness: the current branch (read straight from `.git/HEAD`, no program is run) and, when the user turns it
//! on, per-item status letters from `git status --porcelain` (runs the installed `git`, hardened, with a time limit).
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Status badges (needs `git`); the branch name is always shown.
pub static ENABLED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub struct Repo {
    /// folder that contains `.git`
    pub root: PathBuf,
    /// branch name, or a short commit id when HEAD is detached
    pub head: String,
}

fn read_small(p: &Path) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    fs::File::open(p).ok()?.take(4096).read_to_string(&mut s).ok()?;
    Some(s)
}

/// Find the repository that contains `dir` and its current HEAD. Pure file reads.
pub fn find_repo(dir: &Path) -> Option<Repo> {
    for (depth, a) in dir.ancestors().enumerate() {
        if depth > 40 || a.as_os_str().is_empty() {
            break;
        }
        let dot = a.join(".git");
        let Ok(md) = fs::symlink_metadata(&dot) else { continue };
        let gitdir = if md.is_dir() {
            dot
        } else if md.is_file() {
            // worktree / submodule: ".git" is a file "gitdir: <path>"
            let t = read_small(&dot)?;
            let p = t.strip_prefix("gitdir:")?.trim();
            let p = Path::new(p);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                a.join(p)
            }
        } else {
            continue;
        };
        let head = read_small(&gitdir.join("HEAD"))?;
        let head = head.trim();
        let name = match head.strip_prefix("ref:") {
            Some(r) => r.trim().strip_prefix("refs/heads/").unwrap_or(r.trim()).to_string(),
            None if head.len() >= 7 && head.chars().all(|c| c.is_ascii_hexdigit()) => head[..7].to_string(),
            None => return None,
        };
        if name.is_empty() || name.chars().any(|c| c.is_control()) {
            return None;
        }
        return Some(Repo { root: a.to_path_buf(), head: name });
    }
    None
}

fn rank(c: char) -> u8 {
    match c {
        'U' => 5,
        'D' => 4,
        'M' => 3,
        'R' => 2,
        'A' => 1,
        _ => 0, // '?'
    }
}

fn letter(x: u8, y: u8) -> char {
    let (x, y) = (x as char, y as char);
    if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
        return 'U';
    }
    if x == '?' {
        return '?';
    }
    let pick = |c: char| matches!(c, 'M' | 'T' | 'D' | 'A' | 'R' | 'C');
    let c = if pick(y) { y } else if pick(x) { x } else { return ' ' };
    match c {
        'T' => 'M',
        'C' => 'A',
        c => c,
    }
}

/// Parse `git status --porcelain=v1 -z` output into: name of an item in the folder `rel_dir` (path relative to the
/// repository root, `/`-separated, "" = root) -> status letter. Folders get the strongest status found inside.
pub fn parse_porcelain(out: &[u8], rel_dir: &str) -> HashMap<String, char> {
    let mut map: HashMap<String, char> = HashMap::new();
    let prefix = if rel_dir.is_empty() { String::new() } else { format!("{}/", rel_dir.trim_end_matches('/')) };
    let mut it = out.split(|&b| b == 0).filter(|s| !s.is_empty());
    while let Some(rec) = it.next() {
        if rec.len() < 4 || rec[2] != b' ' {
            continue;
        }
        let (x, y) = (rec[0], rec[1]);
        if x == b'R' || x == b'C' || y == b'R' || y == b'C' {
            it.next(); // the original path of a rename / copy
        }
        let Ok(path) = std::str::from_utf8(&rec[3..]) else { continue };
        let Some(rest) = path.strip_prefix(prefix.as_str()) else { continue };
        let rest = rest.trim_end_matches('/');
        let first = rest.split('/').next().unwrap_or("");
        if first.is_empty() {
            continue;
        }
        let c = letter(x, y);
        if c == ' ' {
            continue;
        }
        let e = map.entry(first.to_string()).or_insert(c);
        if rank(c) > rank(*e) {
            *e = c;
        }
    }
    map
}

/// Run git for the repository `root` (hardened: no fsmonitor program, no optional locks, no prompts, 8 s limit).
pub fn run_status(root: &Path, rel_dir: &str) -> Result<HashMap<String, char>, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut c = Command::new("git");
    c.arg("-C")
        .arg(root)
        .args(["-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", "status", "--porcelain=v1", "-z", "--untracked-files=normal"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(32 * 1024 * 1024).read_to_end(&mut buf);
        buf
    });
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let out = reader.join().unwrap_or_default();
                return if st.success() { Ok(parse_porcelain(&out, rel_dir)) } else { Err("git failed".into()) };
            }
            Ok(None) if t0.elapsed() > Duration::from_secs(8) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("git timed out".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

struct State {
    dir: PathBuf,
    repo: Option<Repo>,
    badges: HashMap<String, char>,
    requested: Option<Instant>,
    stale: bool,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { dir: PathBuf::new(), repo: None, badges: HashMap::new(), requested: None, stale: true }))
}

/// Call every frame with the folder being shown. Cheap: reads HEAD only when the folder changed.
pub fn sync(dir: &Path, ctx: &egui::Context) {
    let mut s = state().lock().unwrap();
    let changed = s.dir != dir;
    if changed {
        s.dir = dir.to_path_buf();
        s.repo = if dir.as_os_str().is_empty() { None } else { find_repo(dir) };
        s.badges.clear();
        s.stale = true;
        s.requested = None;
    }
    let due = s.requested.map(|t| t.elapsed() > Duration::from_secs(20)).unwrap_or(true);
    if !(ENABLED.load(Ordering::Relaxed) && (s.stale || due)) {
        return;
    }
    let Some(repo) = s.repo.clone() else { return };
    if s.requested.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) && !changed {
        return;
    }
    s.requested = Some(Instant::now());
    s.stale = false;
    let rel = dir.strip_prefix(&repo.root).map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")).unwrap_or_default();
    let (dir, ctx) = (dir.to_path_buf(), ctx.clone());
    std::thread::spawn(move || {
        if let Ok(map) = run_status(&repo.root, &rel) {
            let mut s = state().lock().unwrap();
            if s.dir == dir {
                s.badges = map;
            }
            ctx.request_repaint();
        }
    });
}

/// Ask for a fresh status (after F5 or a file operation).
pub fn invalidate() {
    state().lock().unwrap().stale = true;
}

pub fn repo() -> Option<Repo> {
    state().lock().unwrap().repo.clone()
}

/// Status letter for an item of the folder being shown.
pub fn badge(name: &str) -> Option<char> {
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    state().lock().unwrap().badges.get(name).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_git_{n}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_branch_and_detached_head() {
        let d = tmp("head");
        fs::create_dir_all(d.join(".git")).unwrap();
        fs::create_dir_all(d.join("src/deep")).unwrap();
        fs::write(d.join(".git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        let r = find_repo(&d.join("src/deep")).unwrap();
        assert_eq!(r.head, "feature/x");
        assert_eq!(r.root, d);
        fs::write(d.join(".git/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        assert_eq!(find_repo(&d).unwrap().head, "0123456");
        fs::write(d.join(".git/HEAD"), "garbage").unwrap();
        assert!(find_repo(&d).is_none());
        assert!(find_repo(&std::env::temp_dir().join("fe_git_nothing_here")).is_none());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn worktree_git_file() {
        let d = tmp("wt");
        fs::create_dir_all(d.join("real/wt1")).unwrap();
        fs::write(d.join("real/wt1/HEAD"), "ref: refs/heads/wt-branch\n").unwrap();
        fs::create_dir_all(d.join("work")).unwrap();
        fs::write(d.join("work/.git"), "gitdir: ../real/wt1\n").unwrap();
        assert_eq!(find_repo(&d.join("work")).unwrap().head, "wt-branch");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn parses_porcelain() {
        let out = b" M src/a.rs\0?? new.txt\0A  src/b.rs\0 D gone.txt\0R  moved.rs\0old.rs\0UU conflict.c\0MM both.rs\0?? dir/x\0 M dir/y\0";
        let root = parse_porcelain(out, "");
        assert_eq!(root["src"], 'M', "folder takes the strongest status inside");
        assert_eq!(root["new.txt"], '?');
        assert_eq!(root["gone.txt"], 'D');
        assert_eq!(root["moved.rs"], 'R');
        assert!(!root.contains_key("old.rs"), "the rename source is not a separate entry");
        assert_eq!(root["conflict.c"], 'U');
        assert_eq!(root["both.rs"], 'M');
        assert_eq!(root["dir"], 'M');
        let src = parse_porcelain(out, "src");
        assert_eq!(src.len(), 2);
        assert_eq!(src["a.rs"], 'M');
        assert_eq!(src["b.rs"], 'A');
        assert!(parse_porcelain(b"garbage\0", "").is_empty());
        assert!(parse_porcelain(b"", "").is_empty());
    }

    #[test]
    fn real_git_if_installed() {
        if std::process::Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let d = tmp("real");
        let run = |args: &[&str]| std::process::Command::new("git").arg("-C").arg(&d).args(args).output().unwrap();
        run(&["init", "-q"]);
        fs::write(d.join("tracked.txt"), "a").unwrap();
        run(&["add", "."]);
        run(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "init"]);
        fs::write(d.join("tracked.txt"), "changed").unwrap();
        fs::write(d.join("untracked.txt"), "u").unwrap();
        let m = run_status(&d, "").unwrap();
        assert_eq!(m["tracked.txt"], 'M');
        assert_eq!(m["untracked.txt"], '?');
        assert!(find_repo(&d).is_some());
        fs::remove_dir_all(&d).unwrap();
    }
}
