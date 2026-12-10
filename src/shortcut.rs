//! Create a Windows shortcut (.lnk) through the Windows Script Host (PowerShell + WScript.Shell).
//! Paths travel in environment variables, never inside the script text, so no path can inject code.
use std::path::{Path, PathBuf};

/// Free name next to `target`: "name - Shortcut.lnk", "name - Shortcut (2).lnk"...
pub fn link_path(target: &Path) -> PathBuf {
    let dir = target.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "link".into());
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem} - Shortcut.lnk") } else { format!("{stem} - Shortcut ({n}).lnk") };
        let p = dir.join(name);
        if std::fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

pub const SCRIPT: &str = "$ErrorActionPreference='Stop';$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:FE_LNK);$s.TargetPath=$env:FE_TARGET;if(Test-Path -LiteralPath $env:FE_TARGET -PathType Container){$s.WorkingDirectory=$env:FE_TARGET}else{$s.WorkingDirectory=Split-Path -Parent $env:FE_TARGET};$s.Save()";

#[cfg(windows)]
pub fn create(target: &Path, link: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if std::fs::symlink_metadata(target).is_err() {
        return Err("target missing".into());
    }
    if std::fs::symlink_metadata(link).is_ok() {
        return Err("exists".into());
    }
    let ps = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")).filter(|p| p.is_file());
    let mut c = std::process::Command::new(ps.unwrap_or_else(|| "powershell.exe".into()));
    c.args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT]).env("FE_TARGET", target).env("FE_LNK", link).creation_flags(0x0800_0000);
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() && std::fs::symlink_metadata(link).is_ok() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect())
    }
}

#[cfg(not(windows))]
pub fn create(_target: &Path, _link: &Path) -> Result<(), String> {
    Err("shortcuts (.lnk) can only be created on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        let d = std::env::temp_dir().join(format!("fe_lnk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.txt");
        assert_eq!(link_path(&f).file_name().unwrap(), "a.txt - Shortcut.lnk");
        std::fs::write(d.join("a.txt - Shortcut.lnk"), "x").unwrap();
        assert_eq!(link_path(&f).file_name().unwrap(), "a.txt - Shortcut (2).lnk");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn script_takes_paths_only_from_environment() {
        assert!(SCRIPT.contains("$env:FE_TARGET") && SCRIPT.contains("$env:FE_LNK"));
        assert!(!SCRIPT.contains('\n'));
    }
}
