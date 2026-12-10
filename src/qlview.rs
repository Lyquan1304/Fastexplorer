//! Helpers for the Quick Look text view: bigger read, find with highlighting, line numbers.
use crate::highlight::Tok;
use std::io::Read;
use std::path::Path;

/// Most bytes Quick Look reads from a text file.
pub const MAX_READ: usize = 96 * 1024;

/// First `MAX_READ` bytes of a regular local file as text, plus "was cut". Invalid UTF-8 at the cut is trimmed;
/// binary-looking data (NUL bytes) gives `None`.
pub fn read_text(p: &Path) -> Option<(String, bool)> {
    let md = std::fs::symlink_metadata(p).ok()?;
    if !md.is_file() || crate::fsx::is_cloud(&md) {
        return None;
    }
    let f = std::fs::File::open(crate::util::long(p)).ok()?;
    let mut buf = Vec::new();
    f.take(MAX_READ as u64).read_to_end(&mut buf).ok()?;
    if buf.contains(&0) {
        return None;
    }
    let cut = md.len() > buf.len() as u64;
    let s = match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => {
            let v = e.utf8_error().valid_up_to();
            // an error in the middle of the data means it is not UTF-8 text at all
            if e.utf8_error().error_len().is_some() || v == 0 {
                return None;
            }
            String::from_utf8(e.into_bytes()[..v].to_vec()).ok()?
        }
    };
    Some((s, cut))
}

/// Byte ranges of the case-insensitive (ASCII) matches of `needle`, at most `cap`.
pub fn find_matches(text: &str, needle: &str, cap: usize) -> Vec<(usize, usize)> {
    if needle.is_empty() || !needle.is_ascii() && needle.len() > 200 {
        return Vec::new();
    }
    let (h, n) = (text.to_ascii_lowercase(), needle.to_ascii_lowercase());
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = h[from..].find(&n) {
        let a = from + i;
        let b = a + n.len();
        if text.is_char_boundary(a) && text.is_char_boundary(b) {
            out.push((a, b));
            if out.len() >= cap {
                break;
            }
        }
        from = a + n.len().max(1);
        while from < h.len() && !h.is_char_boundary(from) {
            from += 1;
        }
    }
    out
}

/// Split token spans so that match ranges get their own piece: `(start, end, token, is_match)`.
pub fn overlay(spans: &[(usize, usize, Tok)], matches: &[(usize, usize)]) -> Vec<(usize, usize, Tok, bool)> {
    let mut out = Vec::new();
    let mut mi = 0;
    for &(a, b, k) in spans {
        let mut pos = a;
        while mi < matches.len() && matches[mi].1 <= pos {
            mi += 1;
        }
        let mut j = mi;
        while pos < b {
            match matches.get(j) {
                Some(&(ma, mb)) if ma < b => {
                    if ma > pos {
                        out.push((pos, ma, k, false));
                        pos = ma;
                    }
                    let end = mb.min(b);
                    out.push((pos, end, k, true));
                    pos = end;
                    if mb <= b {
                        j += 1;
                    }
                }
                _ => {
                    out.push((pos, b, k, false));
                    pos = b;
                }
            }
        }
    }
    out
}

/// 0-based line index of byte offset `at`.
pub fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|b| **b == b'\n').count()
}

pub fn line_count(text: &str) -> usize {
    text.bytes().filter(|b| *b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_case_insensitive_and_caps() {
        assert_eq!(find_matches("Foo foo FOO", "foo", 10), vec![(0, 3), (4, 7), (8, 11)]);
        assert_eq!(find_matches("aaaa", "aa", 10), vec![(0, 2), (2, 4)]);
        assert_eq!(find_matches("abc", "", 10), vec![]);
        assert_eq!(find_matches("x x x x", "x", 2).len(), 2);
        // non-ASCII text around ASCII needle never splits a character
        assert_eq!(find_matches("tạ ta ạ", "ta", 10), vec![(5, 7)]);
    }

    #[test]
    fn overlay_covers_text_exactly() {
        let t = "let foo = 1; // foo";
        let spans = crate::highlight::spans(t, "rs");
        let m = find_matches(t, "foo", 100);
        let o = overlay(&spans, &m);
        let mut pos = 0;
        for (a, b, _, _) in &o {
            assert_eq!(*a, pos);
            pos = *b;
        }
        assert_eq!(pos, t.len());
        assert_eq!(o.iter().filter(|x| x.3).count(), 2);
        assert!(o.iter().filter(|x| x.3).all(|x| &t[x.0..x.1] == "foo"));
    }

    #[test]
    fn overlay_match_spanning_two_tokens() {
        let t = "ab\"cd\"";
        let spans = vec![(0, 2, Tok::Plain), (2, 6, Tok::Str)];
        let o = overlay(&spans, &[(1, 4)]);
        assert_eq!(o.iter().filter(|x| x.3).map(|x| (x.0, x.1)).collect::<Vec<_>>(), vec![(1, 2), (2, 4)]);
        assert_eq!(o.last().unwrap().1, 6);
    }

    #[test]
    fn lines() {
        assert_eq!(line_of("a\nb\nc", 4), 2);
        assert_eq!(line_count("a\nb\n"), 3);
        assert_eq!(line_count(""), 1);
    }

    #[test]
    fn read_text_rules() {
        let d = std::env::temp_dir().join(format!("fe-ql-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "xin chào").unwrap();
        std::fs::write(d.join("b.bin"), [1u8, 0, 2]).unwrap();
        std::fs::write(d.join("big.txt"), "a".repeat(MAX_READ + 10)).unwrap();
        assert_eq!(read_text(&d.join("a.txt")), Some(("xin chào".to_string(), false)));
        assert!(read_text(&d.join("b.bin")).is_none());
        let (s, cut) = read_text(&d.join("big.txt")).unwrap();
        assert!(cut && s.len() == MAX_READ);
        assert!(read_text(&d.join("none")).is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
