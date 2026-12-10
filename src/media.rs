//! Tiny, bounds-checked readers for media facts shown in the preview pane:
//! MP4/MOV/M4A (duration, size, codec), Matroska/WebM (duration, size, codec) and FLAC
//! (duration, rate, bit depth, channels). Pure Rust, no decoding, never panics on bad input.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub duration: Option<f64>,
    pub video: Option<(u32, u32)>,
    /// codec four-cc / id, e.g. "avc1", "V_VP9", "FLAC"
    pub codec: Option<String>,
    /// e.g. "44.1 kHz · 16-bit · 2 ch"
    pub audio: Option<String>,
}

pub fn handles(ext: &str) -> bool {
    matches!(ext, "mp4" | "m4v" | "mov" | "m4a" | "mkv" | "webm" | "flac")
}

pub fn probe(path: &Path, ext: &str) -> Option<Info> {
    let mut f = File::open(path).ok()?;
    let info = match ext {
        "mp4" | "m4v" | "mov" | "m4a" => mp4(&mut f),
        "mkv" | "webm" => {
            let mut buf = Vec::new();
            f.by_ref().take(512 * 1024).read_to_end(&mut buf).ok()?;
            mkv(&buf)
        }
        "flac" => {
            let mut buf = Vec::new();
            f.by_ref().take(64).read_to_end(&mut buf).ok()?;
            flac(&buf)
        }
        _ => None,
    }?;
    (info != Info::default()).then_some(info)
}

pub fn format_duration(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return String::new();
    }
    let s = secs.round() as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

// ------------------------------------------------------------------ MP4

fn be32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn be64(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// Iterate boxes in `b`: (type, payload range).
fn boxes(b: &[u8]) -> Vec<([u8; 4], std::ops::Range<usize>)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= b.len() {
        let size = be32(b, pos).unwrap_or(0) as u64;
        let ty: [u8; 4] = b[pos + 4..pos + 8].try_into().unwrap();
        let (hdr, total) = match size {
            0 => (8, (b.len() - pos) as u64),
            1 => match be64(b, pos + 8) {
                Some(s) => (16, s),
                None => break,
            },
            s => (8, s),
        };
        if total < hdr as u64 || pos as u64 + total > b.len() as u64 {
            break;
        }
        out.push((ty, pos + hdr..pos + total as usize));
        pos += total as usize;
    }
    out
}

fn child<'a>(b: &'a [u8], ty: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(b).into_iter().find(|(t, _)| t == ty).map(|(_, r)| &b[r])
}

fn mp4(f: &mut File) -> Option<Info> {
    const MAX_MOOV: u64 = 8 * 1024 * 1024;
    let len = f.metadata().ok()?.len();
    let mut pos = 0u64;
    let mut hops = 0;
    while pos + 8 <= len && hops < 256 {
        hops += 1;
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut h = [0u8; 16];
        let n = f.read(&mut h).ok()?;
        if n < 8 {
            return None;
        }
        let size = be32(&h, 0)? as u64;
        let (hdr, total) = match size {
            0 => (8, len - pos),
            1 => (16, be64(&h, 8)?),
            s => (8, s),
        };
        if total < hdr {
            return None;
        }
        if &h[4..8] == b"moov" {
            let body = total - hdr;
            if body > MAX_MOOV || pos + total > len {
                return None;
            }
            f.seek(SeekFrom::Start(pos + hdr)).ok()?;
            let mut buf = vec![0u8; body as usize];
            f.read_exact(&mut buf).ok()?;
            return moov(&buf);
        }
        pos = pos.checked_add(total)?;
    }
    None
}

fn moov(b: &[u8]) -> Option<Info> {
    let mut info = Info::default();
    if let Some(m) = child(b, b"mvhd") {
        let (scale, dur) = if *m.first()? == 1 { (be32(m, 20)?, be64(m, 24)?) } else { (be32(m, 12)?, be32(m, 16)? as u64) };
        if scale > 0 {
            info.duration = Some(dur as f64 / scale as f64);
        }
    }
    for (ty, r) in boxes(b) {
        if &ty != b"trak" {
            continue;
        }
        let trak = &b[r];
        let Some(mdia) = child(trak, b"mdia") else { continue };
        let handler = child(mdia, b"hdlr").and_then(|h| h.get(8..12)).map(|h| h.to_vec()).unwrap_or_default();
        let stsd = child(mdia, b"minf").and_then(|m| child(m, b"stbl")).and_then(|s| child(s, b"stsd"));
        let fourcc = stsd.and_then(|s| s.get(12..16)).map(|c| String::from_utf8_lossy(c).trim().to_string());
        match handler.as_slice() {
            b"vide" if info.video.is_none() => {
                if let Some(t) = child(trak, b"tkhd") {
                    // width and height are the last two 16.16 fixed-point numbers
                    if t.len() >= 8 {
                        let (w, h) = (be32(t, t.len() - 8)? >> 16, be32(t, t.len() - 4)? >> 16);
                        if w > 0 && h > 0 {
                            info.video = Some((w, h));
                        }
                    }
                }
                info.codec = fourcc;
            }
            b"soun" if info.audio.is_none() => {
                if info.codec.is_none() {
                    info.codec = fourcc;
                }
                // AudioSampleEntry body: 6 reserved + 2 index + 8 reserved = 16, then channels u16 @16,
                // sample size u16 @18, 4 bytes, sample rate 16.16 @24
                if let Some(e) = stsd.and_then(|s| s.get(16..)) {
                    let ch = e.get(16..18).map(|c| u16::from_be_bytes([c[0], c[1]]));
                    let rate = be32(e, 24).map(|r| r >> 16);
                    if let (Some(ch), Some(rate)) = (ch, rate) {
                        if rate > 0 {
                            info.audio = Some(format!("{} kHz · {} ch", trim_khz(rate), ch));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Some(info)
}

fn trim_khz(rate: u32) -> String {
    let k = rate as f64 / 1000.0;
    if (k - k.round()).abs() < 0.05 { format!("{}", k.round() as u32) } else { format!("{k:.1}") }
}

// ------------------------------------------------------------------ Matroska / WebM

/// EBML variable-length id (marker bits kept) -> (id, len)
fn ebml_id(b: &[u8]) -> Option<(u32, usize)> {
    let first = *b.first()?;
    let n = first.leading_zeros() as usize + 1;
    if n > 4 {
        return None;
    }
    let mut v = 0u32;
    for i in 0..n {
        v = (v << 8) | *b.get(i)? as u32;
    }
    Some((v, n))
}

/// EBML size (marker removed); `None` value = unknown size
fn ebml_size(b: &[u8]) -> Option<(Option<u64>, usize)> {
    let first = *b.first()?;
    let n = first.leading_zeros() as usize + 1;
    if n > 8 {
        return None;
    }
    let mut v = (first as u64) & ((1u64 << (8 - n)) - 1);
    let mut all_ones = v == (1u64 << (8 - n)) - 1;
    for i in 1..n {
        let x = *b.get(i)?;
        all_ones &= x == 0xFF;
        v = (v << 8) | x as u64;
    }
    Some((if all_ones { None } else { Some(v) }, n))
}

fn elements(b: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < b.len() {
        let Some((id, il)) = ebml_id(&b[pos..]) else { break };
        let Some((size, sl)) = ebml_size(&b[pos + il..]) else { break };
        let start = pos + il + sl;
        let end = match size {
            Some(s) => start.saturating_add(s.min(usize::MAX as u64 / 2) as usize),
            None => b.len(), // unknown size: runs to the end of what we have
        };
        let end_c = end.min(b.len());
        if start > b.len() {
            break;
        }
        out.push((id, &b[start..end_c]));
        if end > b.len() {
            break;
        }
        pos = end;
    }
    out
}

fn uint(b: &[u8]) -> u64 {
    b.iter().take(8).fold(0u64, |a, &x| (a << 8) | x as u64)
}

fn mkv(b: &[u8]) -> Option<Info> {
    let top = elements(b);
    top.iter().find(|(id, _)| *id == 0x1A45DFA3)?; // EBML header
    let seg = top.iter().find(|(id, _)| *id == 0x1853_8067)?.1;
    let mut info = Info::default();
    let mut scale = 1_000_000u64;
    let mut dur: Option<f64> = None;
    for (id, body) in elements(seg) {
        match id {
            0x1549_A966 => {
                for (id, v) in elements(body) {
                    match id {
                        0x2A_D7B1 => scale = uint(v).max(1),
                        0x4489 => {
                            dur = match v.len() {
                                4 => Some(f32::from_be_bytes(v.try_into().ok()?) as f64),
                                8 => Some(f64::from_be_bytes(v.try_into().ok()?)),
                                _ => None,
                            }
                        }
                        _ => {}
                    }
                }
            }
            0x1654_AE6B => {
                for (id, te) in elements(body) {
                    if id != 0xAE {
                        continue;
                    }
                    let fields = elements(te);
                    let ttype = fields.iter().find(|(i, _)| *i == 0x83).map(|(_, v)| uint(v));
                    let codec = fields.iter().find(|(i, _)| *i == 0x86).map(|(_, v)| String::from_utf8_lossy(v).into_owned());
                    if ttype == Some(1) && info.video.is_none() {
                        if let Some((_, vb)) = fields.iter().find(|(i, _)| *i == 0xE0) {
                            let vf = elements(vb);
                            let get = |k| vf.iter().find(|(i, _)| *i == k).map(|(_, v)| uint(v) as u32);
                            if let (Some(w), Some(h)) = (get(0xB0), get(0xBA)) {
                                info.video = Some((w, h));
                            }
                        }
                        info.codec = codec;
                    } else if ttype == Some(2) && info.audio.is_none() {
                        if let Some((_, ab)) = fields.iter().find(|(i, _)| *i == 0xE1) {
                            let af = elements(ab);
                            let rate = af.iter().find(|(i, _)| *i == 0xB5).and_then(|(_, v)| match v.len() {
                                4 => Some(f32::from_be_bytes((*v).try_into().ok()?) as f64),
                                8 => Some(f64::from_be_bytes((*v).try_into().ok()?)),
                                _ => None,
                            });
                            let ch = af.iter().find(|(i, _)| *i == 0x9F).map(|(_, v)| uint(v));
                            if let (Some(r), Some(c)) = (rate, ch) {
                                info.audio = Some(format!("{} kHz · {} ch", trim_khz(r as u32), c));
                            }
                        }
                        if info.codec.is_none() {
                            info.codec = codec;
                        }
                    }
                }
            }
            0x1F43_B675 => break, // clusters: all headers are before this
            _ => {}
        }
    }
    info.duration = dur.map(|d| d * scale as f64 / 1e9).filter(|d| d.is_finite() && *d >= 0.0);
    Some(info)
}

// ------------------------------------------------------------------ FLAC

fn flac(b: &[u8]) -> Option<Info> {
    if b.get(0..4)? != b"fLaC" || b.get(4)? & 0x7F != 0 {
        return None;
    }
    let s = b.get(8..8 + 18)?; // STREAMINFO: skip 2+2 block sizes, 3+3 frame sizes
    let d = &s[10..18];
    let rate = ((d[0] as u32) << 12) | ((d[1] as u32) << 4) | ((d[2] as u32) >> 4);
    let ch = ((d[2] >> 1) & 7) as u32 + 1;
    let bps = (((d[2] & 1) as u32) << 4 | (d[3] >> 4) as u32) + 1;
    let total = (((d[3] & 0xF) as u64) << 32) | u32::from_be_bytes([d[4], d[5], d[6], d[7]]) as u64;
    if rate == 0 {
        return None;
    }
    Some(Info {
        duration: (total > 0).then(|| total as f64 / rate as f64),
        video: None,
        codec: Some("FLAC".into()),
        audio: Some(format!("{} kHz · {}-bit · {} ch", trim_khz(rate), bps, ch)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(ty: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(ty);
        v.extend_from_slice(body);
        v
    }

    fn sample_mp4() -> Vec<u8> {
        let mut mvhd = vec![0u8; 4]; // v0
        mvhd.extend([0u8; 8]); // ctime, mtime
        mvhd.extend(1000u32.to_be_bytes());
        mvhd.extend(90_000u32.to_be_bytes()); // 90 s
        mvhd.extend([0u8; 80]);
        let mut tkhd = vec![0u8; 76];
        tkhd.extend((1920u32 << 16).to_be_bytes());
        tkhd.extend((1080u32 << 16).to_be_bytes());
        let mut hdlr = vec![0u8; 8];
        hdlr.extend(b"vide");
        hdlr.extend([0u8; 12]);
        let mut stsd = vec![0u8; 4];
        stsd.extend(1u32.to_be_bytes());
        stsd.extend(86u32.to_be_bytes());
        stsd.extend(b"avc1");
        stsd.extend([0u8; 40]);
        let stbl = bx(b"stbl", &bx(b"stsd", &stsd));
        let minf = bx(b"minf", &stbl);
        let mut mdia_body = bx(b"hdlr", &hdlr);
        mdia_body.extend(minf);
        let mut trak_body = bx(b"tkhd", &tkhd);
        trak_body.extend(bx(b"mdia", &mdia_body));
        let mut moov_body = bx(b"mvhd", &mvhd);
        moov_body.extend(bx(b"trak", &trak_body));
        let mut file = bx(b"ftyp", b"isom\0\0\0\0isom");
        file.extend(bx(b"mdat", &[0u8; 100]));
        file.extend(bx(b"moov", &moov_body));
        file
    }

    #[test]
    fn m4a_audio_entry() {
        let mut entry = vec![0u8; 16];
        entry.extend(2u16.to_be_bytes()); // channels
        entry.extend(16u16.to_be_bytes()); // sample size
        entry.extend([0u8; 4]);
        entry.extend((44_100u32 << 16).to_be_bytes());
        let mut stsd = vec![0u8; 4];
        stsd.extend(1u32.to_be_bytes());
        stsd.extend(((entry.len() + 8) as u32).to_be_bytes());
        stsd.extend(b"mp4a");
        stsd.extend(entry);
        let mut hdlr = vec![0u8; 8];
        hdlr.extend(b"soun");
        hdlr.extend([0u8; 12]);
        let mut mdia = bx(b"hdlr", &hdlr);
        mdia.extend(bx(b"minf", &bx(b"stbl", &bx(b"stsd", &stsd))));
        let trak = bx(b"trak", &bx(b"mdia", &mdia));
        let i = moov(&trak).unwrap();
        assert_eq!(i.audio.as_deref(), Some("44.1 kHz · 2 ch"));
        assert_eq!(i.codec.as_deref(), Some("mp4a"));
    }

    #[test]
    fn mp4_info() {
        let dir = std::env::temp_dir().join(format!("fe_media_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.mp4");
        std::fs::write(&p, sample_mp4()).unwrap();
        let i = probe(&p, "mp4").unwrap();
        assert_eq!(i.duration, Some(90.0));
        assert_eq!(i.video, Some((1920, 1080)));
        assert_eq!(i.codec.as_deref(), Some("avc1"));
        // truncated and garbage files must not panic
        let bytes = sample_mp4();
        for cut in [0, 5, 20, bytes.len() - 10, bytes.len() - 1] {
            std::fs::write(&p, &bytes[..cut]).unwrap();
            let _ = probe(&p, "mp4");
        }
        std::fs::write(&p, [0xFFu8; 64]).unwrap();
        assert!(probe(&p, "mp4").is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    fn el(id: &[u8], body: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        assert!(body.len() < 127);
        v.push(0x80 | body.len() as u8);
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn mkv_info() {
        let mut info = el(&[0x2A, 0xD7, 0xB1], &1_000_000u32.to_be_bytes());
        info.extend(el(&[0x44, 0x89], &(61_500.0f64).to_be_bytes())); // 61.5 s in ms
        let mut video = el(&[0xB0], &1280u16.to_be_bytes());
        video.extend(el(&[0xBA], &720u16.to_be_bytes()));
        let mut te = el(&[0x83], &[1]);
        te.extend(el(&[0x86], b"V_VP9"));
        te.extend(el(&[0xE0], &video));
        let tracks = el(&[0x16, 0x54, 0xAE, 0x6B], &el(&[0xAE], &te));
        let mut seg = el(&[0x15, 0x49, 0xA9, 0x66], &info);
        seg.extend(tracks);
        let mut file = el(&[0x1A, 0x45, 0xDF, 0xA3], &[]);
        // segment with unknown size
        file.extend([0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        file.extend(seg);
        let i = mkv(&file).unwrap();
        assert_eq!(i.duration, Some(61.5));
        assert_eq!(i.video, Some((1280, 720)));
        assert_eq!(i.codec.as_deref(), Some("V_VP9"));
        for cut in 0..file.len() {
            let _ = mkv(&file[..cut]);
        }
    }

    #[test]
    fn flac_info() {
        // 44100 Hz, 2 ch, 16 bit, 441000 samples = 10 s
        let rate = 44_100u32;
        let total = 441_000u64;
        let mut d = [0u8; 8];
        d[0] = (rate >> 12) as u8;
        d[1] = (rate >> 4) as u8;
        d[2] = (((rate & 0xF) as u8) << 4) | (1 << 1); // ch-1 = 1, bps-1 high bit 0
        d[3] = (15 << 4) | ((total >> 32) as u8 & 0xF);
        d[4..8].copy_from_slice(&(total as u32).to_be_bytes());
        let mut b = b"fLaC".to_vec();
        b.extend([0, 0, 0, 34, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        b.extend(d);
        b.extend([0u8; 16]);
        let i = flac(&b).unwrap();
        assert_eq!(i.duration, Some(10.0));
        assert_eq!(i.audio.as_deref(), Some("44.1 kHz · 16-bit · 2 ch"));
        assert!(flac(b"nope").is_none());
    }

    #[test]
    fn mutated_input_never_panics() {
        // deterministic xorshift so a failure is reproducible
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mp4 = sample_mp4();
        for _ in 0..3000 {
            let mut b = mp4.clone();
            for _ in 0..4 {
                let i = (next() as usize) % b.len();
                b[i] = next() as u8;
            }
            let moov_at = b.windows(4).position(|w| w == b"moov").map(|p| p + 4).unwrap_or(0);
            let _ = moov(&b[moov_at.min(b.len())..]);
            let _ = mkv(&b);
            let _ = flac(&b);
        }
        for _ in 0..3000 {
            let n = (next() % 200) as usize;
            let b: Vec<u8> = (0..n).map(|_| next() as u8).collect();
            let _ = moov(&b);
            let _ = mkv(&b);
            let _ = flac(&b);
        }
    }

    #[test]
    fn duration_text() {
        assert_eq!(format_duration(65.0), "1:05");
        assert_eq!(format_duration(3725.0), "1:02:05");
    }
}
