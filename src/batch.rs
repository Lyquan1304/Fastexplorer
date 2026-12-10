//! Batch rename: pure planning logic (testable) + two-phase apply.
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Opts {
    pub find: String,
    /// treat `find` as a regular expression; `replace` may use `$1`, `${name}`
    pub regex: bool,
    pub replace: String,
    pub prefix: String,
    pub suffix: String,
    pub number: bool,
    pub start: u32,
    pub digits: u8,
    /// 0 = keep, 1 = lower, 2 = UPPER, 3 = Title Case
    pub case: u8,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { find: String::new(), regex: false, replace: String::new(), prefix: String::new(), suffix: String::new(), number: false, start: 1, digits: 2, case: 0 }
    }
}

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = false;
        } else {
            out.push(c);
            start = true;
        }
    }
    out
}

thread_local! {
    static RE_CACHE: std::cell::RefCell<Option<(String, Result<regex::Regex, String>)>> = const { std::cell::RefCell::new(None) };
}

/// Compile (and cache, so the live preview stays cheap) a user pattern. Case-sensitive, linear-time
/// engine, capped at 256 characters and 1 MB of compiled size.
fn compiled(pat: &str) -> Result<regex::Regex, String> {
    RE_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((p, r)) = c.as_ref() {
            if p == pat {
                return r.clone();
            }
        }
        let r = if pat.chars().count() > 256 {
            Err("pattern too long (max 256)".to_string())
        } else {
            regex::RegexBuilder::new(pat).size_limit(1 << 20).dfa_size_limit(1 << 20).build().map_err(|e| e.to_string().lines().last().unwrap_or("invalid pattern").to_string())
        };
        *c = Some((pat.to_string(), r.clone()));
        r
    })
}

/// Why the current options cannot be applied (invalid regular expression), if so.
pub fn regex_error(o: &Opts) -> Option<String> {
    if o.regex && !o.find.is_empty() {
        compiled(&o.find).err()
    } else {
        None
    }
}

/// New file name for the `idx`-th item (0-based). The extension is never touched
/// by find/replace, case or numbering.
pub fn new_name(old: &str, is_dir: bool, idx: usize, o: &Opts) -> String {
    let (stem, ext) = crate::ops::split_name(old, is_dir);
    let mut s = if o.find.is_empty() {
        stem
    } else if o.regex {
        match compiled(&o.find) {
            Ok(re) => re.replace_all(&stem, o.replace.as_str()).into_owned(),
            Err(_) => stem,
        }
    } else {
        stem.replace(&o.find, &o.replace)
    };
    s = match o.case {
        1 => s.to_lowercase(),
        2 => s.to_uppercase(),
        3 => title_case(&s),
        _ => s,
    };
    let mut out = format!("{}{}{}", o.prefix, s, o.suffix);
    if o.number {
        let n = o.start as u64 + idx as u64;
        out = format!("{out} {:0w$}", n, w = o.digits as usize);
    }
    format!("{out}{ext}")
}

/// (old path, new path) for every item whose name changes.
pub fn plan(items: &[(PathBuf, bool)], o: &Opts) -> Vec<(PathBuf, PathBuf)> {
    items
        .iter()
        .enumerate()
        .filter_map(|(i, (p, is_dir))| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            let new = new_name(&name, *is_dir, i, o);
            // A new name holding a path separator would be split into directories by
            // `with_file_name` (even `..\x` would leave the folder). Mark it with '?', which
            // `invalid()` rejects, so `problem()` blocks the whole plan.
            let new = if new.contains(['/', '\\']) { new.replace(['/', '\\'], "?") } else { new };
            (new != name).then(|| (p.clone(), p.with_file_name(new)))
        })
        .collect()
}

fn invalid(name: &str) -> bool {
    name.is_empty()
        || (cfg!(windows) && crate::util::is_reserved_windows_name(name))
        || name.ends_with('.')
        || name.ends_with(' ')
        || name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control())
}

/// First problem that would make applying the plan fail, if any.
pub fn problem(plan: &[(PathBuf, PathBuf)], all: &[PathBuf]) -> Option<String> {
    let mut seen = HashSet::new();
    let olds: HashSet<String> = plan.iter().map(|(a, _)| a.to_string_lossy().to_lowercase()).collect();
    let _ = all;
    for (_, new) in plan {
        let name = new.file_name()?.to_string_lossy().into_owned();
        if invalid(&name) {
            return Some(format!("invalid name: {name}"));
        }
        let key = new.to_string_lossy().to_lowercase();
        if !seen.insert(key.clone()) {
            return Some(format!("duplicate name: {name}"));
        }
        // an existing file is only a problem when it is not itself being renamed away
        if fs::symlink_metadata(new).is_ok() && !olds.contains(&key) {
            return Some(format!("already exists: {name}"));
        }
    }
    None
}

fn temp_name(p: &Path, n: usize) -> PathBuf {
    let mut k = 0;
    loop {
        let t = p.with_file_name(format!(".fe_tmp_{}_{n}_{k}", std::process::id()));
        if fs::symlink_metadata(&t).is_err() {
            return t;
        }
        k += 1;
    }
}

/// Rename via temporary names so swaps and chains work. On failure everything
/// already renamed is rolled back.
pub fn apply(plan: &[(PathBuf, PathBuf)]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut stage1: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::new(); // old, tmp, new
    for (i, (old, new)) in plan.iter().enumerate() {
        let tmp = temp_name(old, i);
        if let Err(e) = fs::rename(old, &tmp) {
            for (o, t, _) in stage1.iter().rev() {
                let _ = fs::rename(t, o);
            }
            return Err(format!("{}: {e}", old.display()));
        }
        stage1.push((old.clone(), tmp, new.clone()));
    }
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (k, (old, tmp, new)) in stage1.iter().enumerate() {
        if let Err(e) = fs::rename(tmp, new) {
            // roll back finished renames, then restore the still-temporary ones
            for (o, n) in done.iter().rev() {
                let _ = fs::rename(n, o);
            }
            for (o, t, _) in stage1[k..].iter() {
                let _ = fs::rename(t, o);
            }
            return Err(format!("{}: {e}", old.display()));
        }
        done.push((old.clone(), new.clone()));
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_batch_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn naming() {
        let o = Opts { find: "IMG".into(), replace: "Photo".into(), number: true, start: 7, digits: 3, ..Default::default() };
        assert_eq!(new_name("IMG_001.JPG", false, 0, &o), "Photo_001 007.JPG");
        assert_eq!(new_name("IMG_001.JPG", false, 2, &o), "Photo_001 009.JPG");
        let o = Opts { case: 3, ..Default::default() };
        assert_eq!(new_name("hello wORLD.txt", false, 0, &o), "Hello World.txt");
        let o = Opts { prefix: "a_".into(), suffix: "_b".into(), ..Default::default() };
        assert_eq!(new_name("x.tar.gz", false, 0, &o), "a_x.tar_b.gz");
        assert_eq!(new_name("dir.v1", true, 0, &o), "a_dir.v1_b");
    }

    #[test]
    fn regex_rename() {
        let o = Opts { find: r"^IMG_(\d+)$".into(), replace: "Photo-$1".into(), regex: true, ..Default::default() };
        assert_eq!(new_name("IMG_0042.jpg", false, 0, &o), "Photo-0042.jpg");
        // extension is never part of the match
        let o = Opts { find: r"jpg".into(), replace: "x".into(), regex: true, ..Default::default() };
        assert_eq!(new_name("a.jpg", false, 0, &o), "a.jpg");
        // named group, and the "swap order" classic
        let o = Opts { find: r"(?P<a>\w+) (?P<b>\w+)".into(), replace: "${b} ${a}".into(), regex: true, ..Default::default() };
        assert_eq!(new_name("hello world.txt", false, 0, &o), "world hello.txt");
        // invalid pattern: reported, names untouched
        let bad = Opts { find: "(".into(), regex: true, ..Default::default() };
        assert!(regex_error(&bad).is_some());
        assert_eq!(new_name("a.txt", false, 0, &bad), "a.txt");
        // over-long pattern is rejected
        let long = Opts { find: "a".repeat(300), regex: true, ..Default::default() };
        assert!(regex_error(&long).is_some());
        // a replacement that would create a path separator is caught by the plan check
        let o = Opts { find: "-".into(), replace: "/".into(), regex: true, ..Default::default() };
        let pl = plan(&[(PathBuf::from("/t/a-b.txt"), false)], &o);
        assert!(problem(&pl, &[]).unwrap().contains("invalid"));
        // parent-directory escape via plain (non-regex) replace is blocked too
        let esc = Opts { find: "-".into(), replace: "..\\..\\".into(), ..Default::default() };
        let pl = plan(&[(PathBuf::from("/t/a-b.txt"), false)], &esc);
        assert!(problem(&pl, &[]).is_some());
        assert!(pl.iter().all(|(_, n)| n.parent() == Some(Path::new("/t"))));
        // plain mode still treats the pattern literally
        let lit = Opts { find: "a.b".into(), replace: "X".into(), ..Default::default() };
        assert_eq!(new_name("a.b a-b.txt", false, 0, &lit), "X a-b.txt");
    }

    #[test]
    fn swap_and_conflicts() {
        let d = tmpdir("swap");
        fs::write(d.join("a.txt"), b"A").unwrap();
        fs::write(d.join("b.txt"), b"B").unwrap();
        fs::write(d.join("keep.txt"), b"K").unwrap();
        // swap a <-> b
        let plan = vec![(d.join("a.txt"), d.join("b.txt")), (d.join("b.txt"), d.join("a.txt"))];
        assert!(problem(&plan, &[]).is_none());
        apply(&plan).unwrap();
        assert_eq!(fs::read(d.join("a.txt")).unwrap(), b"B");
        assert_eq!(fs::read(d.join("b.txt")).unwrap(), b"A");
        // clashing with an unrelated existing file
        let plan = vec![(d.join("a.txt"), d.join("keep.txt"))];
        assert!(problem(&plan, &[]).unwrap().contains("exists"));
        // duplicates and illegal names
        let plan = vec![(d.join("a.txt"), d.join("z.txt")), (d.join("b.txt"), d.join("z.txt"))];
        assert!(problem(&plan, &[]).unwrap().contains("duplicate"));
        let plan = vec![(d.join("a.txt"), d.join("bad?.txt"))];
        assert!(problem(&plan, &[]).unwrap().contains("invalid"));
        let _ = fs::remove_dir_all(&d);
    }
}
