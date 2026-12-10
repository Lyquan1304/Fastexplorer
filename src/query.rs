//! Search query language: free text plus `kind:`, `ext:`, `size:`, `date:` and `content:` filters.
//!
//! Examples: `report kind:doc date:30d`, `size:>100mb`, `ext:jpg,png`, `content:"hello world"`.
use crate::fsx::{Entry, Kind};

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Query {
    /// every term must be contained in the name (wildcards * ? allowed)
    pub terms: Vec<String>,
    pub kinds: Vec<Kind>,
    pub only_files: bool,
    pub exts: Vec<String>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    /// modified within the last N seconds
    pub within_secs: Option<i64>,
    pub content: Option<String>,
    /// `inside:` - substring of a file name stored inside a zip / tar / tar.gz archive
    pub inside: Option<String>,
    /// colour tag selector, see `tags::parse`
    pub tag: Option<u8>,
    /// `-word`: names containing any of these are dropped (wildcards allowed)
    pub not: Vec<String>,
    /// `-ext:tmp,bak`
    pub not_exts: Vec<String>,
    /// `path:docs\2024`: the full path must contain each of these
    pub path: Vec<String>,
    /// `re:^img_\d+`: name must match every regex (case-insensitive)
    pub re: Vec<Re>,
    /// OneDrive state selector: `cloud:only` / `cloud:pinned` / `cloud:local`
    pub cloud: Option<CloudSel>,
    /// `artist:` `album:` `title:` `camera:` - read from the file's tags / EXIF (needs a search, not the live filter)
    pub meta: Vec<(Meta, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meta {
    Title,
    Artist,
    Album,
    Camera,
}

impl Meta {
    fn parse(key: &str) -> Option<Meta> {
        match key {
            "title" | "tieude" | "baihat" => Some(Meta::Title),
            "artist" | "nghesi" | "ca-si" => Some(Meta::Artist),
            "album" => Some(Meta::Album),
            "camera" | "may-anh" => Some(Meta::Camera),
            _ => None,
        }
    }
}

/// A compiled name regex (compared by its source text).
#[derive(Clone, Debug)]
pub struct Re(pub regex::Regex);

impl PartialEq for Re {
    fn eq(&self, o: &Re) -> bool {
        self.0.as_str() == o.0.as_str()
    }
}

impl Re {
    /// Linear-time engine (no backtracking); size limited so a hostile pattern cannot eat memory.
    fn compile(src: &str) -> Option<Re> {
        if src.is_empty() || src.len() > 256 {
            return None;
        }
        regex::RegexBuilder::new(src).case_insensitive(true).size_limit(1 << 20).dfa_size_limit(1 << 20).build().ok().map(Re)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudSel {
    /// placeholder, content not on this PC
    Only,
    /// "always keep on this device"
    Pinned,
    /// content is on this PC (pinned or not)
    Local,
}

impl CloudSel {
    fn parse(v: &str) -> Option<CloudSel> {
        match v.to_lowercase().as_str() {
            "only" | "online" | "cloud" | "dam-may" => Some(CloudSel::Only),
            "pinned" | "keep" | "ghim" => Some(CloudSel::Pinned),
            "local" | "device" | "offline" | "may" => Some(CloudSel::Local),
            _ => None,
        }
    }
    fn ok(self, e: &Entry) -> bool {
        match self {
            CloudSel::Only => e.cloud,
            CloudSel::Pinned => e.pinned,
            CloudSel::Local => !e.cloud,
        }
    }
}

/// Split on spaces, keeping "quoted text" together (quotes removed).
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim().to_lowercase();
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let n: f64 = num.parse().ok()?;
    let mul: f64 = match unit.trim() {
        "" | "b" => 1.0,
        "k" | "kb" => 1024.0,
        "m" | "mb" => 1024.0 * 1024.0,
        "g" | "gb" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" => 1024.0_f64.powi(4),
        _ => return None,
    };
    Some((n * mul) as u64)
}

fn parse_kind(s: &str) -> Option<(Vec<Kind>, bool)> {
    Some(match s {
        "folder" | "dir" | "thumuc" => (vec![Kind::Folder], false),
        "file" | "tep" => (vec![], true),
        "image" | "img" | "photo" | "anh" => (vec![Kind::Image], true),
        "video" => (vec![Kind::Video], true),
        "audio" | "music" | "nhac" => (vec![Kind::Audio], true),
        "doc" | "document" | "tailieu" => (vec![Kind::Document], true),
        "archive" | "zip" | "nen" => (vec![Kind::Archive], true),
        "code" => (vec![Kind::Code], true),
        "exe" | "app" => (vec![Kind::Exec], true),
        _ => return None,
    })
}

fn parse_date(s: &str) -> Option<i64> {
    let s = s.to_lowercase();
    if s == "today" || s == "homnay" {
        return Some(86_400);
    }
    let (num, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()));
    let n: i64 = num.parse().ok()?;
    match unit {
        "d" => Some(n * 86_400),
        "w" => Some(n * 7 * 86_400),
        "m" => Some(n * 30 * 86_400),
        "y" => Some(n * 365 * 86_400),
        _ => None,
    }
}

impl Query {
    pub fn parse(input: &str) -> Query {
        let mut q = Query::default();
        for t in tokens(input) {
            let lower = t.to_lowercase();
            // `--x` searches literally for "-x"; `-x` excludes names containing "x"
            if let Some(rest) = lower.strip_prefix("--") {
                q.terms.push(format!("-{rest}"));
                continue;
            }
            if let Some(rest) = lower.strip_prefix('-').filter(|r| !r.is_empty()) {
                match rest.strip_prefix("ext:") {
                    Some(list) => q.not_exts.extend(list.split(',').map(|e| e.trim_start_matches('.').to_string()).filter(|e| !e.is_empty())),
                    None => q.not.push(rest.to_string()),
                }
                continue;
            }
            let Some((key, val)) = lower.split_once(':') else {
                q.terms.push(lower);
                continue;
            };
            let raw_val = t.split_once(':').map(|x| x.1).unwrap_or("");
            let ok = match key {
                "kind" | "type" | "loai" => parse_kind(val).map(|(k, f)| {
                    q.kinds.extend(k);
                    q.only_files |= f;
                }),
                "ext" => {
                    q.exts.extend(val.split(',').map(|e| e.trim_start_matches('.').to_string()).filter(|e| !e.is_empty()));
                    q.only_files = true;
                    Some(())
                }
                "size" => {
                    if let Some(r) = val.strip_prefix('>') {
                        parse_size(r).map(|v| q.min_size = Some(v))
                    } else if let Some(r) = val.strip_prefix('<') {
                        parse_size(r).map(|v| q.max_size = Some(v))
                    } else if let Some((a, b)) = val.split_once("..") {
                        match (parse_size(a), parse_size(b)) {
                            (Some(a), Some(b)) => {
                                q.min_size = Some(a);
                                q.max_size = Some(b);
                                Some(())
                            }
                            _ => None,
                        }
                    } else {
                        None
                    }
                    .map(|_| q.only_files = true)
                }
                "re" | "regex" => Re::compile(raw_val).map(|r| q.re.push(r)),
                "path" | "duongdan" if !val.is_empty() => {
                    q.path.push(val.to_string());
                    Some(())
                }
                "title" | "tieude" | "baihat" | "artist" | "nghesi" | "ca-si" | "album" | "camera" | "may-anh" if !val.is_empty() => {
                    q.meta.push((Meta::parse(key).unwrap(), val.to_string()));
                    q.only_files = true;
                    Some(())
                }
                "cloud" | "onedrive" => CloudSel::parse(val).map(|v| q.cloud = Some(v)),
                "tag" | "the" => crate::tags::parse(val).map(|v| q.tag = Some(v)),
                "date" | "modified" | "ngay" => parse_date(val).map(|v| q.within_secs = Some(v)),
                "inside" | "zip" | "trongnen" if !raw_val.is_empty() => {
                    q.inside = Some(raw_val.to_lowercase());
                    q.only_files = true;
                    Some(())
                }
                "content" | "text" | "noidung" => {
                    if !raw_val.is_empty() {
                        q.content = Some(raw_val.to_lowercase());
                    }
                    q.only_files = true;
                    Some(())
                }
                _ => None,
            };
            // unknown `key:value` is just text (e.g. searching for "c:\x")
            if ok.is_none() {
                q.terms.push(lower);
            }
        }
        q
    }

    /// True when anything besides name terms is set.
    pub fn has_filters(&self) -> bool {
        !self.kinds.is_empty()
            || self.only_files
            || !self.exts.is_empty()
            || self.min_size.is_some()
            || self.max_size.is_some()
            || self.within_secs.is_some()
            || self.content.is_some()
            || self.inside.is_some()
            || !self.meta.is_empty()
            || self.tag.is_some()
            || self.cloud.is_some()
            || !self.not.is_empty()
            || !self.not_exts.is_empty()
            || !self.path.is_empty()
            || !self.re.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && !self.has_filters()
    }

    /// `artist:` / `album:` / `title:` / `camera:` filters; reads the file's tags, so call it after the cheap checks.
    pub fn meta_ok(&self, e: &Entry) -> bool {
        if self.meta.is_empty() {
            return true;
        }
        if e.is_dir || e.cloud {
            return false;
        }
        let tags = self.meta.iter().any(|m| m.0 != Meta::Camera).then(|| crate::audiotag::read(&e.path).unwrap_or_default());
        let cam = self.meta.iter().any(|m| m.0 == Meta::Camera).then(|| {
            crate::exifx::read(&e.path).into_iter().filter(|(l, _)| l == "Camera" || l == "Make").map(|x| x.1.to_lowercase()).collect::<Vec<_>>().join(" ")
        });
        self.meta.iter().all(|(k, v)| {
            let hay = match (k, &tags, &cam) {
                (Meta::Title, Some(t), _) => t.title.to_lowercase(),
                (Meta::Artist, Some(t), _) => t.artist.to_lowercase(),
                (Meta::Album, Some(t), _) => t.album.to_lowercase(),
                (Meta::Camera, _, Some(c)) => c.clone(),
                _ => String::new(),
            };
            !hay.is_empty() && crate::util::query_matches(v, &hay)
        })
    }

    /// Name + metadata filters (not `content`). `now` is unix seconds.
    pub fn matches(&self, e: &Entry, now: i64) -> bool {
        if !self.terms.iter().all(|t| crate::util::query_matches(t, &e.key)) {
            return false;
        }
        if self.only_files && e.is_dir {
            return false;
        }
        if self.not.iter().any(|t| crate::util::query_matches(t, &e.key)) || self.not_exts.contains(&e.ext) {
            return false;
        }
        if !self.re.is_empty() && !self.re.iter().all(|r| r.0.is_match(&e.name)) {
            return false;
        }
        if !self.path.is_empty() {
            let p = e.path.to_string_lossy().to_lowercase();
            if !self.path.iter().all(|t| crate::util::query_matches(t, &p)) {
                return false;
            }
        }
        if !self.kinds.is_empty() && !self.kinds.contains(&e.kind) {
            return false;
        }
        if !self.exts.is_empty() && !self.exts.contains(&e.ext) {
            return false;
        }
        if let Some(m) = self.min_size {
            if e.size < m {
                return false;
            }
        }
        if let Some(m) = self.max_size {
            if e.size > m {
                return false;
            }
        }
        if let Some(c) = self.cloud {
            if !c.ok(e) {
                return false;
            }
        }
        if let Some(w) = self.tag {
            if !crate::tags::satisfies(crate::tags::get(&e.path), w) {
                return false;
            }
        }
        if let Some(w) = self.within_secs {
            match e.modified {
                Some(t) if now - t <= w => {}
                _ => return false,
            }
        }
        true
    }
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Does the archive at `path` (zip, tar, tar.gz, tgz) hold an entry whose path contains `needle`
/// (lowercase)? Reads only the listing; bounded by entry count, archive size and, for gzip,
/// the decompressed amount, so a hostile archive cannot stall a search.
pub fn archive_contains(path: &std::path::Path, needle: &str) -> bool {
    use std::io::Read;
    const MAX_ENTRIES: usize = 200_000;
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let Ok(md) = std::fs::metadata(path) else { return false };
    if !md.is_file() {
        return false;
    }
    let Ok(f) = std::fs::File::open(path) else { return false };
    if name.ends_with(".zip") {
        let Ok(za) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return false };
        return za.file_names().take(MAX_ENTRIES).any(|n| n.is_ok_and(|n| n.to_lowercase().contains(needle)));
    }
    if md.len() > (1 << 29) {
        return false;
    }
    let scan = |r: &mut dyn Read| -> bool {
        let mut ar = tar::Archive::new(r);
        let Ok(es) = ar.entries() else { return false };
        for e in es.take(MAX_ENTRIES).flatten() {
            if let Ok(p) = e.path() {
                if p.to_string_lossy().to_lowercase().contains(needle) {
                    return true;
                }
            }
        }
        false
    };
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let mut gz = flate2::read::GzDecoder::new(std::io::BufReader::new(f)).take(2u64 << 30);
        scan(&mut gz)
    } else if name.ends_with(".tar") {
        scan(&mut std::io::BufReader::new(f))
    } else {
        false
    }
}

/// Does the file contain `needle` (lowercase)? Text only: skips binaries and files over 8 MB.
pub fn file_contains(path: &std::path::Path, needle: &str) -> bool {
    use std::io::Read;
    let Ok(md) = std::fs::metadata(path) else { return false };
    if md.len() > 8 * 1024 * 1024 || md.len() == 0 {
        return false;
    }
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut buf = Vec::with_capacity(md.len() as usize);
    if f.read_to_end(&mut buf).is_err() {
        return false;
    }
    if buf[..buf.len().min(2048)].contains(&0) {
        return false; // binary
    }
    String::from_utf8_lossy(&buf).to_lowercase().contains(needle)
}

/// Set (or with an empty value remove) `key:value` in a query string, keeping everything else.
pub fn set_token(query: &str, key: &str, value: &str) -> String {
    let prefix = format!("{key}:");
    let mut parts: Vec<String> = tokens_keep_quotes(query).into_iter().filter(|t| !t.to_lowercase().starts_with(&prefix)).collect();
    if !value.is_empty() {
        parts.push(format!("{key}:{value}"));
    }
    parts.join(" ")
}

/// Current value of `key:` in the query, if present.
pub fn get_token(query: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    tokens_keep_quotes(query).into_iter().find_map(|t| {
        // compare on the original string: lowercasing can change byte lengths for some characters
        let head = t.get(..prefix.len())?;
        head.eq_ignore_ascii_case(&prefix).then(|| t[prefix.len()..].to_string())
    })
}

/// Like `tokens` but keeps the quote characters so the query can be rebuilt.
fn tokens_keep_quotes(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_meta_filters() {
        let q = Query::parse("artist:beatles album:\"abbey road\" camera:canon x");
        assert_eq!(q.meta.len(), 3);
        assert_eq!(q.meta[1], (Meta::Album, "abbey road".to_string()));
        assert!(q.only_files && q.has_filters());
        assert_eq!(q.terms, vec!["x"]);
        assert!(Query::parse("artist:").meta.is_empty());
    }

    #[test]
    fn get_token_is_unicode_safe() {
        assert_eq!(super::get_token("a Ext:pdf b", "ext").as_deref(), Some("pdf"));
        for s in ["İİİ:x", "\u{212A}ind:foo", "e", "ext", "ßß:ß", "ÀÀÀÀ"] {
            let _ = super::get_token(s, "kind");
            let _ = super::get_token(s, "ext");
        }
        assert_eq!(super::get_token("\u{212A}ind:foo", "kind"), None);
    }

    use super::*;
    use crate::fsx::make_entry;
    use std::path::PathBuf;

    fn ent(name: &str, dir: bool, size: u64, modified: Option<i64>) -> Entry {
        let mut e = make_entry(PathBuf::from(name), name.to_string(), None, dir);
        e.size = size;
        e.modified = modified;
        e
    }

    #[test]
    fn parse_filters() {
        let q = Query::parse("report kind:doc size:>1mb date:7d");
        assert_eq!(q.terms, ["report"]);
        assert_eq!(q.kinds, [Kind::Document]);
        assert_eq!(q.min_size, Some(1024 * 1024));
        assert_eq!(q.within_secs, Some(7 * 86_400));
        let q = Query::parse(r#"content:"Hello World" ext:.JPG,png"#);
        assert_eq!(q.content.as_deref(), Some("hello world"));
        assert_eq!(q.exts, ["jpg", "png"]);
        let q = Query::parse("size:1kb..2kb");
        assert_eq!((q.min_size, q.max_size), (Some(1024), Some(2048)));
        // unknown key stays plain text
        assert_eq!(Query::parse("c:foo").terms, ["c:foo"]);
        assert!(Query::parse("").is_empty());
        let s = Query::parse("report -draft -ext:tmp,.bak path:docs re:^img_\\d+ --x");
        assert_eq!(s.terms, ["report", "-x"]);
        assert_eq!(s.not, ["draft"]);
        assert_eq!(s.not_exts, ["tmp", "bak"]);
        assert_eq!(s.path, ["docs"]);
        assert!(s.re[0].0.is_match("IMG_123.jpg") && !s.re[0].0.is_match("my_img_1"));
        assert!(Query::parse("re:(").re.is_empty()); // invalid regex falls back to text
        assert_eq!(Query::parse("re:(").terms, ["re:("]);
        assert!(Query::parse("re:a{1000}{1000}{1000}").re.is_empty()); // too big to compile
        assert!(Query::parse("-").terms == ["-"]);
        assert_eq!(Query::parse("cloud:only").cloud, Some(CloudSel::Only));
        assert_eq!(Query::parse("onedrive:pinned x").cloud, Some(CloudSel::Pinned));
        assert_eq!(Query::parse("cloud:nope").terms, ["cloud:nope"]);
        assert_eq!(Query::parse("tag:red").tag, Some(1));
        assert_eq!(Query::parse("tag:none x").tag, Some(255));
        assert_eq!(Query::parse("tag:pink").terms, ["tag:pink"]);
    }

    #[test]
    fn matching() {
        let now = 1_000_000;
        let a = ent("Report 2026.docx", false, 3 * 1024 * 1024, Some(now - 3600));
        let b = ent("old.txt", false, 10, Some(now - 90 * 86_400));
        let d = ent("reports", true, 0, Some(now));
        let q = Query::parse("report kind:doc size:>1mb date:7d");
        assert!(q.matches(&a, now));
        assert!(!q.matches(&b, now));
        assert!(!q.matches(&d, now)); // folders never match file filters
        assert!(Query::parse("report").matches(&d, now));
        assert!(Query::parse("rep* 2026").matches(&a, now));
        assert!(!Query::parse("size:<1kb").matches(&a, now));
        assert!(Query::parse("kind:folder").matches(&d, now));
    }

    #[test]
    fn tokens_edit() {
        assert_eq!(set_token("report kind:image", "kind", "doc"), "report kind:doc");
        assert_eq!(set_token("report kind:image", "kind", ""), "report");
        assert_eq!(set_token("x", "date", "7d"), "x date:7d");
        assert_eq!(get_token("a size:>1mb b", "size").as_deref(), Some(">1mb"));
        assert_eq!(set_token(r#"content:"a b" x"#, "date", "1y"), r#"content:"a b" x date:1y"#);
    }

    #[test]
    fn inside_archives() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("fe_inside_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // zip
        let mut zw = zip::ZipWriter::new(std::fs::File::create(d.join("a.zip")).unwrap());
        zw.start_file("docs/Invoice-2026.pdf", zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(b"x").unwrap();
        zw.finish().unwrap();
        // tar.gz
        let gz = flate2::write::GzEncoder::new(std::fs::File::create(d.join("b.tar.gz")).unwrap(), flate2::Compression::fast());
        let mut tb = tar::Builder::new(gz);
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_cksum();
        tb.append_data(&mut h, "src/main.RS", &b"x"[..]).unwrap();
        tb.into_inner().unwrap().finish().unwrap();
        std::fs::write(d.join("c.txt"), "invoice").unwrap();
        assert!(archive_contains(&d.join("a.zip"), "invoice"));
        assert!(!archive_contains(&d.join("a.zip"), "receipt"));
        assert!(archive_contains(&d.join("b.tar.gz"), "main.rs"));
        assert!(!archive_contains(&d.join("b.tar.gz"), "invoice"));
        assert!(!archive_contains(&d.join("c.txt"), "invoice"));
        std::fs::write(d.join("bad.zip"), b"not a zip").unwrap();
        assert!(!archive_contains(&d.join("bad.zip"), "x"));
        let q = Query::parse("inside:Invoice");
        assert_eq!(q.inside.as_deref(), Some("invoice"));
        assert!(q.only_files && q.has_filters());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn content_search() {
        let d = std::env::temp_dir().join(format!("fe_q_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "Xin chào Hello World").unwrap();
        std::fs::write(d.join("b.bin"), [0u8, 1, 2, b'h', b'e', b'l', b'l', b'o']).unwrap();
        assert!(file_contains(&d.join("a.txt"), "hello world"));
        assert!(!file_contains(&d.join("a.txt"), "goodbye"));
        assert!(!file_contains(&d.join("b.bin"), "hello"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
