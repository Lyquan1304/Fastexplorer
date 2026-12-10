//! Create symbolic links, hard links and directory junctions. Never overwrites anything.
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkKind {
    Symlink,
    Hardlink,
    Junction,
}

/// Free name next to `target`: "name - link", "name - link (2)", ...
pub fn link_path(target: &Path) -> PathBuf {
    let dir = target.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "link".into());
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem} - link") } else { format!("{stem} - link ({n})") };
        let p = dir.join(name);
        if fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

/// Create `link` pointing at `target`. Errors are short messages for the user.
pub fn make_link(kind: LinkKind, target: &Path, link: &Path) -> Result<(), String> {
    let tmd = fs::symlink_metadata(target).map_err(|e| e.to_string())?;
    if fs::symlink_metadata(link).is_ok() {
        return Err("exists".into());
    }
    if link.parent().map(|d| !d.is_dir()).unwrap_or(true) {
        return Err("no parent".into());
    }
    match kind {
        LinkKind::Hardlink => {
            if !tmd.is_file() {
                return Err("hardlink needs a regular file".into());
            }
            if crate::fsx::is_cloud(&tmd) {
                return Err("cloud placeholder".into());
            }
            fs::hard_link(target, link).map_err(|e| e.to_string())
        }
        LinkKind::Symlink => sym(target, link, tmd.is_dir()),
        LinkKind::Junction => {
            if !tmd.is_dir() || tmd.file_type().is_symlink() {
                return Err("junction needs a real folder".into());
            }
            junction(target, link)
        }
    }
}

#[cfg(unix)]
fn sym(target: &Path, link: &Path, _dir: bool) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn sym(target: &Path, link: &Path, dir: bool) -> Result<(), String> {
    mklink(if dir { &["/D"] } else { &[] }, target, link)
}

#[cfg(unix)]
fn junction(_target: &Path, _link: &Path) -> Result<(), String> {
    Err("junctions exist only on Windows".into())
}

#[cfg(not(unix))]
fn junction(target: &Path, link: &Path) -> Result<(), String> {
    mklink(&["/J"], target, link)
}

/// `cmd /c mklink`: arguments are passed separately (quoted by Rust); `%` would be expanded by cmd, so refuse it.
#[cfg(not(unix))]
fn mklink(flags: &[&str], target: &Path, link: &Path) -> Result<(), String> {
    for p in [target, link] {
        let s = p.to_string_lossy();
        if s.contains(['%', '"', '^', '\n', '\r']) {
            return Err("unsupported character in path (% \" ^)".into());
        }
    }
    let sys = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("cmd.exe")).filter(|p| p.is_file());
    let mut c = std::process::Command::new(sys.unwrap_or_else(|| "cmd".into()));
    c.arg("/c").arg("mklink");
    for f in flags {
        c.arg(f);
    }
    c.arg(link).arg(target);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string() + &String::from_utf8_lossy(&out.stdout);
        Err(msg.trim().chars().take(200).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_links_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names_are_unique() {
        let d = tmp("names");
        let f = d.join("a.txt");
        fs::write(&f, "x").unwrap();
        let l1 = link_path(&f);
        assert_eq!(l1.file_name().unwrap(), "a.txt - link");
        fs::write(&l1, "y").unwrap();
        assert_eq!(link_path(&f).file_name().unwrap(), "a.txt - link (2)");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn hardlink_and_refusals() {
        let d = tmp("hard");
        let f = d.join("a.txt");
        fs::write(&f, "hello").unwrap();
        let l = d.join("b.txt");
        make_link(LinkKind::Hardlink, &f, &l).unwrap();
        assert_eq!(fs::read_to_string(&l).unwrap(), "hello");
        // never overwrite
        assert!(make_link(LinkKind::Hardlink, &f, &l).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "hello");
        // directories cannot be hard-linked
        assert!(make_link(LinkKind::Hardlink, &d, &d.join("dl")).is_err());
        // missing target
        assert!(make_link(LinkKind::Hardlink, &d.join("zz"), &d.join("q")).is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlink_and_junction() {
        let d = tmp("sym");
        let sub = d.join("sub");
        fs::create_dir(&sub).unwrap();
        let l = d.join("s");
        make_link(LinkKind::Symlink, &sub, &l).unwrap();
        assert!(fs::symlink_metadata(&l).unwrap().file_type().is_symlink());
        assert!(make_link(LinkKind::Symlink, &sub, &l).is_err());
        assert!(make_link(LinkKind::Junction, &sub, &d.join("j")).is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
