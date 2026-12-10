//! Optional "Info" column of the details list: "Artist - Title" for audio, camera for photos.
//! Only rows that are on screen are requested; a single background thread reads the tags
//! (see `audiotag` and `exifx`), results are cached by path + modified time.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

const MAX_CACHE: usize = 20_000;
const MAX_PENDING: usize = 300;

struct Shared {
    /// (modified, None while being read / Some(text, possibly empty) when done)
    map: HashMap<PathBuf, (Option<i64>, Option<String>)>,
    pending: usize,
    tx: Option<Sender<(PathBuf, Option<i64>, egui::Context)>>,
}

fn shared() -> &'static Mutex<Shared> {
    static S: OnceLock<Mutex<Shared>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Shared { map: HashMap::new(), pending: 0, tx: None }))
}

/// Text for one file; pure and blocking (the worker calls it).
pub fn describe(p: &Path) -> String {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if crate::audiotag::handles(&ext) {
        if let Some(t) = crate::audiotag::read(p) {
            return match (t.artist.is_empty(), t.title.is_empty()) {
                (false, false) => format!("{} - {}", t.artist, t.title),
                (false, true) => t.artist,
                (true, false) => t.title,
                _ => t.album,
            };
        }
    } else if crate::exifx::handles(&ext) {
        let rows = crate::exifx::read(p);
        let get = |k: &str| rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
        return get("Camera").or_else(|| get("Make")).unwrap_or_default();
    }
    String::new()
}

/// Cached info; `None` while it is still being read (a repaint is requested when it arrives).
pub fn get(p: &Path, modified: Option<i64>, ctx: &egui::Context) -> Option<String> {
    let mut s = shared().lock().ok()?;
    if let Some((m, v)) = s.map.get(p) {
        if *m == modified {
            return v.clone();
        }
    }
    if s.pending >= MAX_PENDING {
        return None;
    }
    if s.map.len() > MAX_CACHE {
        s.map.clear();
    }
    s.map.insert(p.to_path_buf(), (modified, None));
    s.pending += 1;
    if s.tx.is_none() {
        let (tx, rx) = channel::<(PathBuf, Option<i64>, egui::Context)>();
        std::thread::spawn(move || {
            while let Ok((path, m, ctx)) = rx.recv() {
                let text = describe(&path);
                if let Ok(mut s) = shared().lock() {
                    s.pending = s.pending.saturating_sub(1);
                    if let Some(e) = s.map.get_mut(&path) {
                        if e.0 == m {
                            e.1 = Some(text);
                        }
                    }
                }
                ctx.request_repaint();
            }
        });
        s.tx = Some(tx);
    }
    if let Some(tx) = &s.tx {
        let _ = tx.send((p.to_path_buf(), modified, ctx.clone()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describe_is_empty_for_unknown_or_missing() {
        assert_eq!(describe(Path::new("/nonexistent/x.mp3")), "");
        assert_eq!(describe(Path::new("/nonexistent/x.jpg")), "");
        assert_eq!(describe(Path::new("/nonexistent/x.txt")), "");
    }

    #[test]
    fn describe_reads_id3_title() {
        let d = std::env::temp_dir().join(format!("fe-rowinfo-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut fr = Vec::new();
        for (id, t) in [("TIT2", "Song"), ("TPE1", "Band")] {
            let mut body = vec![3u8];
            body.extend(t.as_bytes());
            fr.extend(id.as_bytes());
            fr.extend((body.len() as u32).to_be_bytes());
            fr.extend([0, 0]);
            fr.extend(body);
        }
        let n = fr.len();
        let mut f = vec![b'I', b'D', b'3', 3, 0, 0, ((n >> 21) & 0x7f) as u8, ((n >> 14) & 0x7f) as u8, ((n >> 7) & 0x7f) as u8, (n & 0x7f) as u8];
        f.extend(fr);
        std::fs::write(d.join("a.mp3"), f).unwrap();
        assert_eq!(describe(&d.join("a.mp3")), "Band - Song");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
