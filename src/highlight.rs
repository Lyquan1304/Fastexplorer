//! Small, dependency-free syntax colouring for Quick Look. It is a tokenizer (comments, strings, numbers,
//! keywords, tags), not a parser, so it is fast, linear-time and cannot fail on any input.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Plain,
    Comment,
    Str,
    Num,
    Kw,
    Tag,
}

struct Spec {
    line: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    kws: &'static [&'static str],
    quotes: &'static [char],
    /// keywords match case-insensitively (SQL, batch)
    nocase: bool,
    tags: bool,
    /// lines starting with `#` / `[` are headings or sections
    hash_heading: bool,
    section: bool,
}

const C_FAMILY: &[&str] = &[
    "if", "else", "for", "while", "do", "switch", "case", "break", "continue", "return", "fn", "let", "mut", "const", "static", "struct", "enum", "impl", "trait", "pub", "use", "mod", "match", "loop", "in", "as", "ref", "self", "Self", "super", "crate", "move", "async", "await", "dyn", "where", "type", "unsafe", "extern", "class", "interface", "extends", "implements", "new", "this", "var", "function", "import", "export", "from", "default", "try", "catch", "finally", "throw", "throws", "typeof", "void", "int", "long", "short", "char", "float", "double", "bool", "boolean", "string", "true", "false", "null", "nil", "undefined", "package", "func", "go", "defer", "chan", "range", "map", "namespace", "using", "public", "private", "protected", "virtual", "override", "abstract", "final", "sealed", "readonly", "typedef", "sizeof", "union", "unsigned", "signed", "auto", "template", "typename", "delete", "volatile", "inline", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64", "str", "Option", "Result", "Some", "None", "Ok", "Err", "Vec", "String", "Box",
];

const PY: &[&str] = &[
    "def", "class", "if", "elif", "else", "for", "while", "return", "import", "from", "as", "with", "try", "except", "finally", "raise", "pass", "break", "continue", "lambda", "yield", "in", "is", "not", "and", "or", "None", "True", "False", "self", "global", "nonlocal", "assert", "del", "async", "await", "match", "case",
];

const SH: &[&str] = &["if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac", "function", "return", "in", "export", "local", "echo", "exit", "set", "unset", "source", "alias", "readonly", "param", "foreach", "switch", "break", "continue", "try", "catch", "finally", "throw", "true", "false", "null"];

const BAT: &[&str] = &["echo", "set", "if", "else", "for", "in", "do", "goto", "call", "exit", "rem", "pause", "cd", "dir", "copy", "move", "del", "mkdir", "rmdir", "start", "setlocal", "endlocal", "errorlevel", "exist", "not", "off", "on"];

const SQL: &[&str] = &["select", "from", "where", "and", "or", "not", "insert", "into", "values", "update", "set", "delete", "create", "table", "alter", "drop", "index", "view", "join", "left", "right", "inner", "outer", "full", "on", "group", "by", "order", "having", "limit", "offset", "as", "distinct", "union", "all", "null", "is", "in", "like", "between", "exists", "case", "when", "then", "else", "end", "primary", "key", "foreign", "references", "default", "unique", "int", "integer", "text", "varchar", "boolean", "true", "false", "begin", "commit", "rollback", "with"];

const CSS: &[&str] = &["important", "inherit", "initial", "none", "auto", "solid", "block", "flex", "grid", "absolute", "relative", "fixed", "px", "em", "rem", "var", "calc", "url", "rgb", "rgba", "hsl", "media", "import", "keyframes"];

const DATA: &[&str] = &["true", "false", "null", "yes", "no", "on", "off"];

const NONE: &[&str] = &[];

fn spec(ext: &str) -> Option<Spec> {
    let s = |line, block, kws, quotes: &'static [char]| Spec { line, block, kws, quotes, nocase: false, tags: false, hash_heading: false, section: false };
    Some(match ext {
        "rs" => s(&["//"], Some(("/*", "*/")), C_FAMILY, &['"']),
        "c" | "cpp" | "h" | "java" | "cs" | "go" => s(&["//"], Some(("/*", "*/")), C_FAMILY, &['"', '\'']),
        "js" | "ts" => s(&["//"], Some(("/*", "*/")), C_FAMILY, &['"', '\'', '`']),
        "css" => s(&[], Some(("/*", "*/")), CSS, &['"', '\'']),
        "py" => s(&["#"], None, PY, &['"', '\'']),
        "sh" => s(&["#"], None, SH, &['"', '\'']),
        "ps1" => Spec { nocase: true, ..s(&["#"], Some(("<#", "#>")), SH, &['"', '\'']) },
        "bat" => Spec { nocase: true, ..s(&["::", "rem "], None, BAT, &['"']) },
        "sql" => Spec { nocase: true, ..s(&["--"], Some(("/*", "*/")), SQL, &['"', '\'']) },
        "json" => s(&[], None, DATA, &['"']),
        "yaml" | "yml" => s(&["#"], None, DATA, &['"', '\'']),
        "toml" | "ini" | "cfg" => Spec { section: true, ..s(&["#", ";"], None, DATA, &['"', '\'']) },
        "html" | "xml" => Spec { tags: true, ..s(&[], Some(("<!--", "-->")), NONE, &[]) },
        "md" => Spec { hash_heading: true, ..s(&[], Some(("<!--", "-->")), NONE, &[]) },
        _ => return None,
    })
}

/// True when [`spans`] knows this extension.
pub fn supports(ext: &str) -> bool {
    spec(ext).is_some()
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Split `text` into consecutive `(start, end, token)` byte ranges covering all of it.
/// Only the first 64 KB are scanned; the rest is plain.
pub fn spans(text: &str, ext: &str) -> Vec<(usize, usize, Tok)> {
    let Some(sp) = spec(ext) else { return vec![(0, text.len(), Tok::Plain)] };
    let limit = {
        let mut l = text.len().min(64 * 1024);
        while !text.is_char_boundary(l) {
            l -= 1;
        }
        l
    };
    let mut out: Vec<(usize, usize, Tok)> = Vec::new();
    let mut push = |a: usize, b: usize, t: Tok| {
        if b <= a {
            return;
        }
        match out.last_mut() {
            Some(l) if l.2 == t && l.1 == a => l.1 = b,
            _ => out.push((a, b, t)),
        }
    };
    let mut i = 0usize;
    let mut line_start = true;
    while i < limit {
        let rest = &text[i..limit];
        let c = rest.chars().next().unwrap();
        // whole-line forms
        if line_start {
            if sp.hash_heading && rest.starts_with('#') {
                let e = rest.find('\n').map(|n| i + n).unwrap_or(limit);
                push(i, e, Tok::Kw);
                i = e;
                line_start = false;
                continue;
            }
            if sp.section && rest.starts_with('[') {
                let e = rest.find('\n').map(|n| i + n).unwrap_or(limit);
                push(i, e, Tok::Kw);
                i = e;
                line_start = false;
                continue;
            }
        }
        line_start = c == '\n';
        if let Some((o, cl)) = sp.block {
            if rest.starts_with(o) {
                let e = rest[o.len()..].find(cl).map(|n| i + o.len() + n + cl.len()).unwrap_or(limit);
                push(i, e, Tok::Comment);
                i = e;
                continue;
            }
        }
        if sp.line.iter().any(|l| rest.get(..l.len()).is_some_and(|x| if sp.nocase { x.eq_ignore_ascii_case(l) } else { x == *l })) {
            let e = rest.find('\n').map(|n| i + n).unwrap_or(limit);
            push(i, e, Tok::Comment);
            i = e;
            continue;
        }
        if sp.tags && c == '<' && rest[1..].chars().next().is_some_and(|n| n.is_alphabetic() || n == '/' || n == '!' || n == '?') {
            let e = rest.find('>').map(|n| i + n + 1).unwrap_or(limit);
            push(i, e, Tok::Tag);
            i = e;
            continue;
        }
        if sp.quotes.contains(&c) {
            // string: to the closing quote (backslash escapes), at most to the end of the line; backticks may span lines
            let mut j = i + c.len_utf8();
            let mut esc = false;
            let mut closed = false;
            for (k, ch) in text[j..limit].char_indices() {
                if esc {
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == c {
                    j += k + ch.len_utf8();
                    closed = true;
                    break;
                } else if ch == '\n' && c != '`' {
                    j += k;
                    closed = true;
                    break;
                }
            }
            if !closed {
                j = limit;
            }
            // a lone apostrophe in C-like code is rarely a string: keep it plain when nothing closed on the line
            push(i, j, Tok::Str);
            i = j;
            continue;
        }
        if c.is_ascii_digit() {
            let e = rest.find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')).map(|n| i + n).unwrap_or(limit);
            push(i, e, Tok::Num);
            i = e;
            continue;
        }
        if is_ident(c) {
            let e = rest.find(|ch: char| !is_ident(ch)).map(|n| i + n).unwrap_or(limit);
            let w = &text[i..e];
            let kw = if sp.nocase { sp.kws.iter().any(|k| k.eq_ignore_ascii_case(w)) } else { sp.kws.contains(&w) };
            push(i, e, if kw { Tok::Kw } else { Tok::Plain });
            i = e;
            continue;
        }
        push(i, i + c.len_utf8(), Tok::Plain);
        i += c.len_utf8();
    }
    push(limit, text.len(), Tok::Plain);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(t: &str, ext: &str) -> Vec<(String, Tok)> {
        spans(t, ext).into_iter().map(|(a, b, k)| (t[a..b].to_string(), k)).filter(|x| x.1 != Tok::Plain).collect()
    }

    #[test]
    fn rust_tokens() {
        let k = kinds("fn main() { let x = 42; // hi\n let s = \"a\\\"b\"; /* c */ }", "rs");
        assert!(k.contains(&("fn".into(), Tok::Kw)));
        assert!(k.contains(&("42".into(), Tok::Num)));
        assert!(k.contains(&("// hi".into(), Tok::Comment)));
        assert!(k.contains(&("\"a\\\"b\"".into(), Tok::Str)));
        assert!(k.contains(&("/* c */".into(), Tok::Comment)));
    }

    #[test]
    fn covers_all_text_and_is_contiguous() {
        for (t, e) in [("héllo \"wörld\" 日本 // ünï\n#x", "py"), ("<a href=\"x\">tạ</a><!-- c -->", "html"), ("\"unterminated", "json"), ("/* open", "c"), ("", "rs")] {
            let s = spans(t, e);
            let mut pos = 0;
            for (a, b, _) in &s {
                assert_eq!(*a, pos);
                assert!(t.is_char_boundary(*a) && t.is_char_boundary(*b));
                pos = *b;
            }
            assert_eq!(pos, t.len());
        }
    }

    #[test]
    fn sql_is_case_insensitive_and_toml_sections() {
        assert!(kinds("SeLeCt 1 -- x", "sql").contains(&("SeLeCt".into(), Tok::Kw)));
        let k = kinds("[package]\nname = \"a\"\n# c", "toml");
        assert!(k.contains(&("[package]".into(), Tok::Kw)) && k.contains(&("# c".into(), Tok::Comment)));
    }

    #[test]
    fn markdown_and_html() {
        assert!(kinds("# Title\ntext", "md").contains(&("# Title".into(), Tok::Kw)));
        assert!(kinds("<div class=\"a\">x</div>", "html").iter().any(|x| x.1 == Tok::Tag));
    }

    #[test]
    fn unknown_ext_and_big_input() {
        assert_eq!(spans("abc", "zzz"), vec![(0, 3, Tok::Plain)]);
        let big = "let x = 1;\n".repeat(20_000);
        let s = spans(&big, "rs");
        assert_eq!(s.last().unwrap().1, big.len());
    }
}
