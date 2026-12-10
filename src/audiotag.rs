//! Title / artist / album of audio files, for the preview pane and the `title:` `artist:` `album:`
//! search filters. Pure Rust, bounds-checked, never panics on bad input:
//! MP3 (ID3v2.2 / 2.3 / 2.4 and ID3v1), FLAC (Vorbis comments) and M4A / MP4 (iTunes atoms).
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
}

impl Tags {
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.artist.is_empty() && self.album.is_empty()
    }
}

const MAX_TAG: usize = 1 << 20; // never read more than 1 MB of tag data

pub fn handles(ext: &str) -> bool {
    matches!(ext, "mp3" | "flac" | "m4a" | "mp4" | "m4b")
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(300).collect::<String>().trim().to_string()
}

/// Read the tags of a regular local file (cloud placeholders and symlinks are skipped).
pub fn read(path: &Path) -> Option<Tags> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    if !handles(&ext) {
        return None;
    }
    let md = std::fs::symlink_metadata(path).ok()?;
    if !md.is_file() || crate::fsx::is_cloud(&md) {
        return None;
    }
    let mut f = File::open(crate::util::long(path)).ok()?;
    let t = match ext.as_str() {
        "mp3" => mp3(&mut f, md.len()),
        "flac" => flac(&mut f),
        _ => mp4(&mut f, md.len()),
    }?;
    (!t.is_empty()).then_some(t)
}

// ---------------------------------------------------------------- ID3

fn syncsafe(b: &[u8]) -> usize {
    b.iter().take(4).fold(0usize, |a, x| (a << 7) | (*x as usize & 0x7f))
}

fn decode_text(enc: u8, b: &[u8]) -> String {
    let s = match enc {
        1 | 2 => {
            let (be, b) = match b {
                [0xff, 0xfe, r @ ..] => (false, r),
                [0xfe, 0xff, r @ ..] => (true, r),
                _ => (enc == 2, b),
            };
            let u: Vec<u16> = b.chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
            String::from_utf16_lossy(&u)
        }
        3 => String::from_utf8_lossy(b).into_owned(),
        _ => b.iter().map(|&c| c as char).collect(), // ISO-8859-1
    };
    clean(s.split('\0').next().unwrap_or(""))
}

fn id3v2(buf: &[u8]) -> Tags {
    let mut t = Tags::default();
    if buf.len() < 10 || &buf[..3] != b"ID3" {
        return t;
    }
    let ver = buf[3];
    let flags = buf[5];
    let total = (10 + syncsafe(&buf[6..10])).min(buf.len());
    let mut pos: usize = 10;
    if flags & 0x40 != 0 && ver >= 3 && buf.len() >= 14 {
        // extended header
        let n = if ver == 4 { syncsafe(&buf[10..14]) } else { 4 + u32::from_be_bytes([buf[10], buf[11], buf[12], buf[13]]) as usize };
        pos = pos.saturating_add(n);
    }
    let hdr = if ver == 2 { 6 } else { 10 };
    while pos + hdr <= total {
        let id = &buf[pos..pos + if ver == 2 { 3 } else { 4 }];
        if id[0] == 0 {
            break;
        }
        let size = match ver {
            2 => (buf[pos + 3] as usize) << 16 | (buf[pos + 4] as usize) << 8 | buf[pos + 5] as usize,
            4 => syncsafe(&buf[pos + 4..pos + 8]),
            _ => u32::from_be_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize,
        };
        let start = pos + hdr;
        let Some(end) = start.checked_add(size).filter(|e| *e <= total) else { break };
        if size >= 1 {
            let body = &buf[start..end];
            let val = decode_text(body[0], &body[1..]);
            match id {
                b"TIT2" | b"TT2" => t.title = val,
                b"TPE1" | b"TP1" => t.artist = val,
                b"TALB" | b"TAL" => t.album = val,
                _ => {}
            }
        }
        pos = end;
    }
    t
}

fn id3v1(b: &[u8]) -> Option<Tags> {
    if b.len() < 128 || &b[..3] != b"TAG" {
        return None;
    }
    let f = |r: std::ops::Range<usize>| clean(&b[r].iter().take_while(|c| **c != 0).map(|&c| c as char).collect::<String>());
    Some(Tags { title: f(3..33), artist: f(33..63), album: f(63..93) })
}

fn mp3<R: Read + Seek>(f: &mut R, len: u64) -> Option<Tags> {
    let mut head = [0u8; 10];
    f.read_exact(&mut head).ok()?;
    let mut t = Tags::default();
    if &head[..3] == b"ID3" {
        let n = (10 + syncsafe(&head[6..10])).min(MAX_TAG);
        let mut buf = head.to_vec();
        buf.resize(n, 0);
        f.read_exact(&mut buf[10..]).ok();
        t = id3v2(&buf);
    }
    if t.is_empty() && len >= 128 {
        f.seek(SeekFrom::Start(len - 128)).ok()?;
        let mut b = [0u8; 128];
        f.read_exact(&mut b).ok()?;
        t = id3v1(&b).unwrap_or_default();
    }
    Some(t)
}

// ---------------------------------------------------------------- FLAC

fn vorbis(b: &[u8]) -> Tags {
    let mut t = Tags::default();
    let rd = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let Some(vl) = rd(0) else { return t };
    let mut p = 4usize.saturating_add(vl);
    let Some(n) = rd(p) else { return t };
    p += 4;
    for _ in 0..n.min(512) {
        let Some(l) = rd(p) else { break };
        p += 4;
        let Some(end) = p.checked_add(l).filter(|e| *e <= b.len()) else { break };
        let s = String::from_utf8_lossy(&b[p..end]);
        p = end;
        if let Some((k, v)) = s.split_once('=') {
            match k.to_ascii_uppercase().as_str() {
                "TITLE" => t.title = clean(v),
                "ARTIST" => t.artist = clean(v),
                "ALBUM" => t.album = clean(v),
                _ => {}
            }
        }
    }
    t
}

fn flac<R: Read + Seek>(f: &mut R) -> Option<Tags> {
    let mut m = [0u8; 4];
    f.read_exact(&mut m).ok()?;
    if &m != b"fLaC" {
        return None;
    }
    for _ in 0..64 {
        let mut h = [0u8; 4];
        f.read_exact(&mut h).ok()?;
        let last = h[0] & 0x80 != 0;
        let len = (h[1] as usize) << 16 | (h[2] as usize) << 8 | h[3] as usize;
        if h[0] & 0x7f == 4 {
            if len > MAX_TAG {
                return None;
            }
            let mut b = vec![0u8; len];
            f.read_exact(&mut b).ok()?;
            return Some(vorbis(&b));
        }
        if last {
            break;
        }
        f.seek(SeekFrom::Current(len as i64)).ok()?;
    }
    None
}

// ---------------------------------------------------------------- MP4 / M4A

/// Iterate the boxes of `b`: (type, body).
fn boxes(b: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut p = 0usize;
    while p + 8 <= b.len() && out.len() < 4096 {
        let mut size = u32::from_be_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]) as usize;
        let ty = [b[p + 4], b[p + 5], b[p + 6], b[p + 7]];
        let mut hdr = 8;
        if size == 1 && p + 16 <= b.len() {
            size = u64::from_be_bytes(b[p + 8..p + 16].try_into().unwrap()).min(usize::MAX as u64) as usize;
            hdr = 16;
        } else if size == 0 {
            size = b.len() - p;
        }
        if size < hdr || p.saturating_add(size) > b.len() {
            break;
        }
        out.push((ty, &b[p + hdr..p + size]));
        p += size;
    }
    out
}

fn find<'a>(b: &'a [u8], ty: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(b).into_iter().find(|(t, _)| t == ty).map(|x| x.1)
}

fn mp4_tags(moov: &[u8]) -> Tags {
    let mut t = Tags::default();
    let Some(meta) = find(moov, b"udta").and_then(|u| find(u, b"meta")) else { return t };
    let Some(ilst) = meta.get(4..).and_then(|m| find(m, b"ilst")) else { return t };
    for (ty, body) in boxes(ilst) {
        let Some(d) = find(body, b"data") else { continue };
        let Some(text) = d.get(8..) else { continue };
        let v = clean(&String::from_utf8_lossy(text));
        match &ty {
            b"\xa9nam" => t.title = v,
            b"\xa9ART" => t.artist = v,
            b"\xa9alb" => t.album = v,
            _ => {}
        }
    }
    t
}

fn mp4<R: Read + Seek>(f: &mut R, len: u64) -> Option<Tags> {
    let mut pos = 0u64;
    for _ in 0..64 {
        if pos + 8 > len {
            break;
        }
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h).ok()?;
        let mut size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let mut hdr = 8u64;
        if size == 1 {
            let mut x = [0u8; 8];
            f.read_exact(&mut x).ok()?;
            size = u64::from_be_bytes(x);
            hdr = 16;
        } else if size == 0 {
            size = len - pos;
        }
        if size < hdr {
            break;
        }
        if &h[4..8] == b"moov" {
            let n = size - hdr;
            if n > 16 << 20 {
                return None;
            }
            let mut b = vec![0u8; n as usize];
            f.read_exact(&mut b).ok()?;
            return Some(mp4_tags(&b));
        }
        pos = pos.checked_add(size)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(id: &str, text: &str) -> Vec<u8> {
        let mut body = vec![3u8];
        body.extend(text.as_bytes());
        let mut f = id.as_bytes().to_vec();
        f.extend((body.len() as u32).to_be_bytes());
        f.extend([0, 0]);
        f.extend(body);
        f
    }

    fn id3(ver: u8, frames: &[u8]) -> Vec<u8> {
        let n = frames.len();
        let mut v = vec![b'I', b'D', b'3', ver, 0, 0, ((n >> 21) & 0x7f) as u8, ((n >> 14) & 0x7f) as u8, ((n >> 7) & 0x7f) as u8, (n & 0x7f) as u8];
        v.extend(frames);
        v
    }

    #[test]
    fn reads_id3v23() {
        let mut fr = frame("TIT2", "Hello");
        fr.extend(frame("TPE1", "Ca sĩ"));
        fr.extend(frame("TALB", "Album X"));
        let t = id3v2(&id3(3, &fr));
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.album.as_str()), ("Hello", "Ca sĩ", "Album X"));
    }

    #[test]
    fn reads_utf16_and_latin1() {
        assert_eq!(decode_text(1, &[0xff, 0xfe, b'A', 0, b'B', 0]), "AB");
        assert_eq!(decode_text(2, &[0, b'A', 0, b'B']), "AB");
        assert_eq!(decode_text(0, &[0xe9, b'x', 0, b'z']), "éx");
    }

    #[test]
    fn id3v1_fallback() {
        let mut b = vec![0u8; 128];
        b[..3].copy_from_slice(b"TAG");
        b[3..8].copy_from_slice(b"Title");
        b[33..39].copy_from_slice(b"Artist");
        let t = id3v1(&b).unwrap();
        assert_eq!((t.title.as_str(), t.artist.as_str()), ("Title", "Artist"));
    }

    #[test]
    fn hostile_id3_sizes_do_not_panic() {
        let mut fr = b"TIT2".to_vec();
        fr.extend(0xffff_ffffu32.to_be_bytes());
        fr.extend([0, 0, 3, b'x']);
        assert!(id3v2(&id3(3, &fr)).is_empty());
        assert!(id3v2(&id3(4, &[0u8; 3])).is_empty());
        assert!(id3v2(b"ID3").is_empty());
    }

    #[test]
    fn reads_flac_vorbis() {
        let mut vc = Vec::new();
        vc.extend(4u32.to_le_bytes());
        vc.extend(b"vend");
        let items = ["title=Song", "ARTIST=Me", "Album=Rec"];
        vc.extend((items.len() as u32).to_le_bytes());
        for i in items {
            vc.extend((i.len() as u32).to_le_bytes());
            vc.extend(i.as_bytes());
        }
        let mut file = b"fLaC".to_vec();
        file.extend([0x84, 0, (vc.len() >> 8) as u8, vc.len() as u8]);
        file.extend(&vc);
        let t = flac(&mut std::io::Cursor::new(file)).unwrap();
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.album.as_str()), ("Song", "Me", "Rec"));
    }

    fn mk(ty: &[u8], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend(ty);
        v.extend(body);
        v
    }

    #[test]
    fn reads_m4a() {
        let item = |ty: &[u8], s: &str| {
            let mut d = vec![0, 0, 0, 1, 0, 0, 0, 0];
            d.extend(s.as_bytes());
            mk(ty, &mk(b"data", &d))
        };
        let mut ilst = item(b"\xa9nam", "Tune");
        ilst.extend(item(b"\xa9ART", "Band"));
        let mut meta = vec![0, 0, 0, 0];
        meta.extend(mk(b"ilst", &ilst));
        let moov = mk(b"moov", &mk(b"udta", &mk(b"meta", &meta)));
        let mut file = mk(b"ftyp", b"M4A \0\0\0\0");
        file.extend(moov);
        let len = file.len() as u64;
        let t = mp4(&mut std::io::Cursor::new(file), len).unwrap();
        assert_eq!((t.title.as_str(), t.artist.as_str()), ("Tune", "Band"));
    }

    #[test]
    fn garbage_mp4_is_none_or_empty() {
        let g = vec![0xffu8; 64];
        let l = g.len() as u64;
        assert!(mp4(&mut std::io::Cursor::new(g), l).is_none());
    }
}
