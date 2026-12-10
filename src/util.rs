//! Small helpers: formatting, natural sort, wildcard matching, i18n.

use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Vi,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
        }
    }
    pub fn from_code(s: &str) -> Lang {
        if s == "en" {
            Lang::En
        } else {
            Lang::Vi
        }
    }
    /// Pick the string for the current language.
    #[inline]
    pub fn t(self, vi: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Vi => vi,
            Lang::En => en,
        }
    }
}

/// Human readable size: 1.5 MB (1024 based, like Explorer).
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if v >= 100.0 {
        format!("{:.0} {}", v, UNITS[u])
    } else if v >= 10.0 {
        format!("{:.1} {}", v, UNITS[u])
    } else {
        format!("{:.2} {}", v, UNITS[u])
    }
}

/// dd/mm/yyyy HH:mm in local time.
pub fn format_date(unix_secs: Option<i64>) -> String {
    match unix_secs {
        None => String::new(),
        Some(s) => {
            let (y, mo, d, h, mi) = crate::winsys::local_time(s);
            format!("{d:02}/{mo:02}/{y:04} {h:02}:{mi:02}")
        }
    }
}

/// Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + if m <= 2 { 1 } else { 0 }) as i32, m, d)
}

/// UTC breakdown used as a fallback when no time zone API is available.
pub fn utc_ymdhm(secs: i64) -> (i32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, (rem / 3600) as u32, ((rem % 3600) / 60) as u32)
}

/// Natural ("file2" < "file10") comparison. Inputs should already be lowercase.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if x.is_ascii_digit() && y.is_ascii_digit() {
                    let mut na = String::new();
                    while let Some(&c) = ai.peek() {
                        if c.is_ascii_digit() {
                            na.push(c);
                            ai.next();
                        } else {
                            break;
                        }
                    }
                    let mut nb = String::new();
                    while let Some(&c) = bi.peek() {
                        if c.is_ascii_digit() {
                            nb.push(c);
                            bi.next();
                        } else {
                            break;
                        }
                    }
                    let ta = na.trim_start_matches('0');
                    let tb = nb.trim_start_matches('0');
                    let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                    if o != Ordering::Equal {
                        return o;
                    }
                } else {
                    let o = x.cmp(&y);
                    if o != Ordering::Equal {
                        return o;
                    }
                    ai.next();
                    bi.next();
                }
            }
        }
    }
}

pub fn has_wildcard(s: &str) -> bool {
    s.contains('*') || s.contains('?')
}

/// Simple `*` / `?` matcher (both inputs lowercase). Whole-string match.
pub fn glob_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// "1 min 05 s" / "2 h 03 min" style remaining time.
pub fn format_eta(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s")
    } else if secs < 3600 {
        format!("{} min {:02} s", secs / 60, secs % 60)
    } else {
        format!("{} h {:02} min", secs / 3600, (secs % 3600) / 60)
    }
}

/// Select-by-pattern: `;`-separated patterns, case-insensitive; `*` `?` glob, no wildcard = substring.
pub fn pattern_match(pats: &str, name: &str) -> bool {
    let n = name.to_lowercase();
    pats.split(';').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).any(|p| if has_wildcard(&p) { glob_match(&p, &n) } else { n.contains(&p) })
}

/// Does `key` (lowercase name) match the user's query?
/// Plain text = substring; with wildcards = glob.
pub fn query_matches(query_lower: &str, key: &str) -> bool {
    if has_wildcard(query_lower) {
        glob_match(query_lower, key)
    } else {
        key.contains(query_lower)
    }
}

/// Remove the verbatim prefix Windows adds to long paths.
pub fn display_path(p: &std::path::Path) -> String {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    }
}

/// Windows path-length workaround: absolute paths of 240+ characters get the `\\?\` (or
/// `\\?\UNC\`) prefix so file APIs accept more than 260 characters. Pure string logic.
pub fn long_path_str(s: &str) -> Option<String> {
    if s.len() < 240 || s.starts_with(r"\\?\") {
        return None;
    }
    if let Some(rest) = s.strip_prefix(r"\\") {
        return Some(format!(r"\\?\UNC\{rest}"));
    }
    let b = s.as_bytes();
    if b.len() > 3 && b[1] == b':' && (b[2] == b'\\') {
        return Some(format!(r"\\?\{s}"));
    }
    None
}

#[cfg(windows)]
pub fn long(p: &std::path::Path) -> std::path::PathBuf {
    match long_path_str(&p.to_string_lossy().replace('/', "\\")) {
        Some(s) => s.into(),
        None => p.to_path_buf(),
    }
}
#[cfg(not(windows))]
pub fn long(p: &std::path::Path) -> std::path::PathBuf {
    p.to_path_buf()
}

/// Expand %VAR% and a leading ~ in a typed path.
pub fn expand_input(s: &str) -> String {
    let s = s.trim().trim_matches('"');
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(j) = after.find('%') {
            let name = &after[..j];
            match std::env::var(name) {
                Ok(v) if !name.is_empty() => out.push_str(&v),
                _ => {
                    out.push('%');
                    out.push_str(name);
                    out.push('%');
                }
            }
            rest = &after[j + 1..];
        } else {
            out.push('%');
            rest = after;
            break;
        }
    }
    out.push_str(rest);
    if out == "~" || out.starts_with("~/") || out.starts_with("~\\") {
        if let Some(h) = crate::winsys::home_dir() {
            return format!("{}{}", h.display(), &out[1..]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_paths() {
        let deep = format!(r"C:\{}\f.txt", "a".repeat(250));
        assert_eq!(super::long_path_str(&deep).unwrap(), format!(r"\\?\{deep}"));
        assert!(super::long_path_str(r"C:\short\f.txt").is_none());
        let unc = format!(r"\\srv\share\{}", "b".repeat(250));
        assert!(super::long_path_str(&unc).unwrap().starts_with(r"\\?\UNC\srv\share"));
        assert!(super::long_path_str(&format!(r"\\?\C:\{}", "a".repeat(250))).is_none());
        assert!(super::long_path_str(&format!("/home/{}", "a".repeat(250))).is_none());
    }

    use super::*;

    #[test]
    fn natural_order() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Equal);
        assert_eq!(natural_cmp("abc", "abd"), Ordering::Less);
        assert_eq!(natural_cmp("img9.png", "img10.png"), Ordering::Less);
    }

    #[test]
    fn eta_format() {
        assert_eq!(format_eta(5), "5 s");
        assert_eq!(format_eta(65), "1 min 05 s");
        assert_eq!(format_eta(7380), "2 h 03 min");
    }

    #[test]
    fn select_patterns() {
        assert!(pattern_match("*.JPG;*.png", "a.jpg"));
        assert!(pattern_match("*.jpg; *.png", "B.PNG"));
        assert!(!pattern_match("*.jpg", "a.jpeg"));
        assert!(pattern_match("report", "My Report 2024.docx"));
        assert!(!pattern_match("", "a"));
        assert!(!pattern_match(" ; ", "a"));
        assert!(pattern_match("img_??.*", "IMG_01.heic"));
    }

    #[test]
    fn glob() {
        assert!(glob_match("*.txt", "notes.txt"));
        assert!(!glob_match("*.txt", "notes.txt.bak"));
        assert!(glob_match("a?c*", "abcdef"));
        assert!(glob_match("*", ""));
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1536), "1.50 KB");
        assert_eq!(format_size(10 * 1024 * 1024), "10.0 MB");
    }

    #[test]
    fn dates() {
        assert_eq!(utc_ymdhm(0), (1970, 1, 1, 0, 0));
        assert_eq!(utc_ymdhm(1_700_000_000), (2023, 11, 14, 22, 13));
    }

    #[test]
    fn expand() {
        std::env::set_var("FE_TEST_VAR", "/x");
        assert_eq!(expand_input("%FE_TEST_VAR%/y"), "/x/y");
        assert_eq!(expand_input("\"/a b\""), "/a b");
    }
}

/// `\\server\share\sub` -> `sub (\\server)`; anything that is not a UNC path is returned unchanged.
pub fn unc_label(unc: &str) -> String {
    let rest = match unc.strip_prefix(r"\\") {
        Some(r) => r,
        None => return unc.to_string(),
    };
    let parts: Vec<&str> = rest.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 {
        return unc.to_string();
    }
    format!(r"{} (\\{})", parts[parts.len() - 1], parts[0])
}

#[cfg(test)]
mod unc_tests {
    use super::unc_label;

    #[test]
    fn unc() {
        assert_eq!(unc_label(r"\\nas\media"), r"media (\\nas)");
        assert_eq!(unc_label(r"\\nas\media\films"), r"films (\\nas)");
        assert_eq!(unc_label(r"C:\x"), r"C:\x");
        assert_eq!(unc_label(r"\\nas"), r"\\nas");
    }
}

/// Names Windows treats specially: device names (`CON`, `NUL`, `COM1`… also with an extension)
/// and names ending in a dot or space. Renaming a file to one of these can make it unreachable.
pub fn is_reserved_windows_name(name: &str) -> bool {
    if name.ends_with('.') || name.ends_with(' ') {
        return true;
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0')
}

#[cfg(test)]
mod reserved_tests {
    use super::is_reserved_windows_name as r;

    #[test]
    fn reserved() {
        for n in ["con", "NUL", "nul.txt", "Com1", "lpt9.log", "aux.tar.gz", "name.", "name "] {
            assert!(r(n), "{n}");
        }
        for n in ["console", "com0", "com10", "a.txt", "nulled", "lpt", ".gitignore"] {
            assert!(!r(n), "{n}");
        }
    }
}
