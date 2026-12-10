//! Tiny file log so problems on a user's machine can be reported with real data instead of
//! screenshots. Panics are written with a backtrace; toasts and key events are appended.
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_BYTES: u64 = 1_000_000;
static LOCK: Mutex<()> = Mutex::new(());

pub fn path() -> PathBuf {
    crate::winsys::config_dir().join("fastexplorer.log")
}

/// Append one timestamped line (never panics, never blocks the UI for long).
pub fn line(msg: &str) {
    let Ok(_g) = LOCK.lock() else { return };
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{}] {}", secs, msg.replace('\n', " | "));
    }
}

/// Keep the log small: when it passes 1 MB keep only the newest half.
pub fn trim() {
    let p = path();
    let Ok(md) = std::fs::metadata(&p) else { return };
    if md.len() <= MAX_BYTES {
        return;
    }
    if let Ok(s) = std::fs::read(&p) {
        let cut = s.len() / 2;
        // restart at a line boundary
        let from = s[cut..].iter().position(|&b| b == b'\n').map(|i| cut + i + 1).unwrap_or(cut);
        let _ = std::fs::write(&p, &s[from..]);
    }
}

pub fn init() {
    trim();
    line(&format!("start FastExplorer {} {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        line(&format!("PANIC {info} | {bt}"));
        prev(info);
    }));
}

/// Last `n` lines of the log.
pub fn tail(n: usize) -> String {
    let s = std::fs::read_to_string(path()).unwrap_or_default();
    let lines: Vec<&str> = s.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Text to paste into a bug report.
pub fn report() -> String {
    format!("FastExplorer {} ({} {})\n--- log (last lines) ---\n{}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, tail(60))
}

#[cfg(test)]
mod tests {
    #[test]
    fn report_has_version() {
        assert!(super::report().contains(env!("CARGO_PKG_VERSION")));
    }
}
