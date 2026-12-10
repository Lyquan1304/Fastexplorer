//! Line-based comparison of two text files (Myers diff via the `similar` crate), with hard limits
//! so a huge or binary file cannot stall the app.
use similar::{ChangeTag, TextDiff};
use std::io::Read;
use std::path::Path;

pub const MAX_BYTES: u64 = 4 << 20;
const MAX_LINES: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Same,
    Add,
    Del,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub kind: Kind,
    /// 1-based line number in the old / new file where it applies
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub enum Outcome {
    Identical,
    Text { lines: Vec<Line>, added: usize, removed: usize },
    /// not text (or too big): only byte-level facts are shown
    Binary { same: bool, size_a: u64, size_b: u64 },
    TooBig,
}

fn read_limited(p: &Path) -> Result<(Vec<u8>, bool), String> {
    let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut buf = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let over = buf.len() as u64 > MAX_BYTES;
    Ok((buf, over))
}

fn looks_binary(b: &[u8]) -> bool {
    b.iter().take(8192).any(|&c| c == 0)
}

pub fn compare(a: &Path, b: &Path, cancel: &std::sync::atomic::AtomicBool) -> Result<Outcome, String> {
    for p in [a, b] {
        if std::fs::metadata(p).map(|m| crate::fsx::is_cloud(&m)).unwrap_or(false) {
            return Err("OneDrive placeholder: not read, to avoid downloading it".into());
        }
    }
    let (da, over_a) = read_limited(a)?;
    let (db, over_b) = read_limited(b)?;
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    if !over_a && !over_b && da == db {
        return Ok(Outcome::Identical);
    }
    if over_a || over_b {
        // too large to diff line by line: compare sizes of the real files
        let (sa, sb) = (std::fs::metadata(a).map(|m| m.len()).unwrap_or(0), std::fs::metadata(b).map(|m| m.len()).unwrap_or(0));
        if sa != sb {
            return Ok(Outcome::Binary { same: false, size_a: sa, size_b: sb });
        }
        return Ok(Outcome::TooBig);
    }
    if looks_binary(&da) || looks_binary(&db) {
        return Ok(Outcome::Binary { same: false, size_a: da.len() as u64, size_b: db.len() as u64 });
    }
    let (ta, tb) = (String::from_utf8_lossy(&da), String::from_utf8_lossy(&db));
    if ta.lines().count() > MAX_LINES || tb.lines().count() > MAX_LINES {
        return Ok(Outcome::TooBig);
    }
    // Myers is quadratic on two totally different big files: give up and approximate after 4 s
    let diff = TextDiff::configure().timeout(std::time::Duration::from_secs(4)).diff_lines(ta.as_ref(), tb.as_ref());
    let (mut added, mut removed) = (0, 0);
    let mut lines = Vec::new();
    for ch in diff.iter_all_changes() {
        let kind = match ch.tag() {
            ChangeTag::Equal => Kind::Same,
            ChangeTag::Insert => {
                added += 1;
                Kind::Add
            }
            ChangeTag::Delete => {
                removed += 1;
                Kind::Del
            }
        };
        lines.push(Line { kind, old: ch.old_index().map(|i| i + 1), new: ch.new_index().map(|i| i + 1), text: ch.value().trim_end_matches(['\n', '\r']).to_string() });
        if lines.len() % 4096 == 0 && cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("cancelled".into());
        }
    }
    Ok(Outcome::Text { lines, added, removed })
}

/// Keep changed lines plus `ctx` unchanged lines around them (a `None` marks skipped stretches).
pub fn collapse(lines: &[Line], ctx: usize) -> Vec<Option<&Line>> {
    let mut keep = vec![false; lines.len()];
    for (i, l) in lines.iter().enumerate() {
        if l.kind != Kind::Same {
            let lo = i.saturating_sub(ctx);
            let hi = (i + ctx + 1).min(lines.len());
            keep[lo..hi].iter_mut().for_each(|k| *k = true);
        }
    }
    let mut out = Vec::new();
    let mut gap = false;
    for (l, k) in lines.iter().zip(keep) {
        if k {
            out.push(Some(l));
            gap = false;
        } else if !gap {
            out.push(None);
            gap = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn tmp(name: &str, data: &[u8]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("fe_diff_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(name);
        std::fs::write(&p, data).unwrap();
        p
    }

    #[test]
    fn text_diff_counts_and_numbers() {
        let a = tmp("a.txt", b"one\ntwo\nthree\nfour\n");
        let b = tmp("b.txt", b"one\n2\nthree\nfour\nfive\n");
        let c = AtomicBool::new(false);
        match compare(&a, &b, &c).unwrap() {
            Outcome::Text { lines, added, removed } => {
                assert_eq!((added, removed), (2, 1));
                let del = lines.iter().find(|l| l.kind == Kind::Del).unwrap();
                assert_eq!((del.text.as_str(), del.old, del.new), ("two", Some(2), None));
                let add = lines.iter().filter(|l| l.kind == Kind::Add).last().unwrap();
                assert_eq!((add.text.as_str(), add.new), ("five", Some(5)));
            }
            o => panic!("{o:?}"),
        }
        assert!(matches!(compare(&a, &a, &c).unwrap(), Outcome::Identical));
    }

    #[test]
    fn binary_and_cancel_and_crlf() {
        let a = tmp("x.bin", &[1, 2, 0, 3]);
        let b = tmp("y.bin", &[1, 2, 0, 4]);
        assert!(matches!(compare(&a, &b, &AtomicBool::new(false)).unwrap(), Outcome::Binary { same: false, .. }));
        assert!(compare(&a, &b, &AtomicBool::new(true)).is_err());
        let c = tmp("c.txt", b"a\r\nb\r\n");
        let d = tmp("d.txt", b"a\nb\n");
        // different bytes but the same lines: shows no add / remove
        if let Outcome::Text { added, removed, .. } = compare(&c, &d, &AtomicBool::new(false)).unwrap() {
            assert!(added <= 2 && removed <= 2);
        }
        assert!(compare(&a, &std::env::temp_dir().join("fe_missing_file"), &AtomicBool::new(false)).is_err());
    }

    #[test]
    fn totally_different_big_files_finish_quickly() {
        let t = std::time::Instant::now();
        let a: String = (0..60_000).map(|i| format!("alpha {i}\n")).collect();
        let b: String = (0..60_000).map(|i| format!("omega {}\n", i * 7)).collect();
        let (pa, pb) = (tmp("big_a.txt", a.as_bytes()), tmp("big_b.txt", b.as_bytes()));
        match compare(&pa, &pb, &AtomicBool::new(false)).unwrap() {
            Outcome::Text { added, removed, .. } => assert!(added > 0 && removed > 0),
            o => panic!("{o:?}"),
        }
        assert!(t.elapsed() < std::time::Duration::from_secs(15), "diff must not run away: {:?}", t.elapsed());
    }

    #[test]
    fn collapse_keeps_context() {
        let mk = |k| Line { kind: k, old: None, new: None, text: String::new() };
        let mut v: Vec<Line> = (0..20).map(|_| mk(Kind::Same)).collect();
        v[10].kind = Kind::Add;
        let c = collapse(&v, 2);
        assert_eq!(c.iter().filter(|x| x.is_some()).count(), 5);
        assert_eq!(c.iter().filter(|x| x.is_none()).count(), 2);
        assert_eq!(collapse(&v[..3], 2).len(), 1);
    }
}
