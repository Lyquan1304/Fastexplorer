//! Asynchronous thumbnails and icons. Decoding happens on worker threads; the UI
//! thread only uploads finished images as textures.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    /// decode with the `image` crate, fall back to the Windows shell thumbnail
    Thumb,
    /// Windows shell icon of a file (generic per extension or per file)
    ShellIcon,
}

struct Job {
    key: String,
    path: PathBuf,
    px: u32,
    kind: JobKind,
}

struct Done {
    key: String,
    img: Option<ColorImage>,
}

enum Slot {
    Loading,
    Ready(TextureHandle),
    Failed,
}

struct Queue {
    jobs: Mutex<VecDeque<Job>>,
    cv: Condvar,
    stop: AtomicBool,
}

pub struct Thumbs {
    q: Arc<Queue>,
    rx: Receiver<Done>,
    map: HashMap<String, Slot>,
    order: VecDeque<String>,
    ctx: Context,
}

const MAX_TEXTURES: usize = 700;
const MAX_QUEUE: usize = 300;

fn decode_image(path: &Path, px: u32) -> Option<ColorImage> {
    let md = std::fs::metadata(path).ok()?;
    if md.len() > 80 * 1024 * 1024 {
        return None;
    }
    let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let img = img.thumbnail(px, px).to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    Some(ColorImage::from_rgba_unmultiplied([w, h], img.as_raw()))
}

/// Render on a helper thread and give up after a few seconds: a hostile PDF must not be able to
/// stall every other thumbnail. (A runaway helper keeps its own CPU core until it finishes.)
fn decode_pdf_timeout(path: &Path, px: u32) -> Option<ColorImage> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let p = path.to_path_buf();
    std::thread::Builder::new().name("pdf-thumb".into()).spawn(move || {
        let _ = tx.send(decode_pdf(&p, px));
    }).ok()?;
    rx.recv_timeout(std::time::Duration::from_secs(6)).ok().flatten()
}

/// First page of a PDF, rendered by the pure-Rust `hayro` rasteriser.
fn decode_pdf(path: &Path, px: u32) -> Option<ColorImage> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return None;
    }
    if std::fs::metadata(path).ok()?.len() > 60 * 1024 * 1024 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    // a malformed PDF must never take the worker thread down
    std::panic::catch_unwind(move || {
        let pdf = hayro::hayro_syntax::Pdf::new(data).ok()?;
        let page = pdf.pages().first()?;
        let (w, h) = page.render_dimensions();
        if w < 1.0 || h < 1.0 {
            return None;
        }
        let scale = (px as f32 / w.max(h)).clamp(0.05, 4.0);
        let pm = hayro::render(
            page,
            &hayro::RenderCache::new(),
            &hayro::hayro_interpret::InterpreterSettings::default(),
            &hayro::RenderSettings::default(),
            &hayro::PixmapSettings { x_scale: scale, y_scale: scale, bg_color: hayro::vello_cpu::color::palette::css::WHITE },
        );
        let (pw, ph) = (pm.width() as usize, pm.height() as usize);
        if pw == 0 || ph == 0 {
            return None;
        }
        // opaque white background: premultiplied == straight alpha
        Some(ColorImage::from_rgba_premultiplied([pw, ph], pm.data_as_u8_slice()))
    })
    .ok()
    .flatten()
}

fn shell_img(path: &Path, px: u32, thumb: bool) -> Option<ColorImage> {
    let (w, h, rgba) = crate::winshell::shell_image(path, px as i32, thumb)?;
    Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

fn worker(q: Arc<Queue>, tx: Sender<Done>, ctx: Context) {
    crate::winshell::com_init();
    loop {
        let job = {
            let mut g = q.jobs.lock().unwrap();
            loop {
                if q.stop.load(Ordering::Relaxed) {
                    return;
                }
                // newest first: what is on screen now matters most
                if let Some(j) = g.pop_back() {
                    break j;
                }
                g = q.cv.wait(g).unwrap();
            }
        };
        let img = match job.kind {
            JobKind::Thumb => decode_image(&job.path, job.px).or_else(|| decode_pdf_timeout(&job.path, job.px)).or_else(|| shell_img(&job.path, job.px, true)),
            JobKind::ShellIcon => shell_img(&job.path, job.px, false),
        };
        if tx.send(Done { key: job.key, img }).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

impl Thumbs {
    pub fn new(ctx: &Context) -> Thumbs {
        let q = Arc::new(Queue { jobs: Mutex::new(VecDeque::new()), cv: Condvar::new(), stop: AtomicBool::new(false) });
        let (tx, rx) = channel();
        let n = std::thread::available_parallelism().map(|n| n.get().clamp(2, 4)).unwrap_or(2);
        for _ in 0..n {
            let (q, tx, ctx) = (q.clone(), tx.clone(), ctx.clone());
            std::thread::spawn(move || worker(q, tx, ctx));
        }
        Thumbs { q, rx, map: HashMap::new(), order: VecDeque::new(), ctx: ctx.clone() }
    }

    /// Upload finished images. Call once per frame.
    pub fn poll(&mut self) {
        for _ in 0..12 {
            let Ok(d) = self.rx.try_recv() else { break };
            let slot = match d.img {
                Some(img) => Slot::Ready(self.ctx.load_texture(&d.key, img, TextureOptions::LINEAR)),
                None => Slot::Failed,
            };
            self.map.insert(d.key.clone(), slot);
            self.order.push_back(d.key);
        }
        while self.order.len() > MAX_TEXTURES {
            if let Some(k) = self.order.pop_front() {
                self.map.remove(&k);
            }
        }
    }

    /// Texture for `key`, queueing a job the first time it is asked for.
    pub fn get(&mut self, key: &str, path: &Path, px: u32, kind: JobKind) -> Option<&TextureHandle> {
        if !self.map.contains_key(key) {
            self.map.insert(key.to_string(), Slot::Loading);
            let mut g = self.q.jobs.lock().unwrap();
            g.push_back(Job { key: key.to_string(), path: path.to_path_buf(), px, kind });
            while g.len() > MAX_QUEUE {
                if let Some(old) = g.pop_front() {
                    // let it be requested again when it scrolls back into view
                    self.map.remove(&old.key);
                }
            }
            drop(g);
            self.q.cv.notify_one();
        }
        match self.map.get(key) {
            Some(Slot::Ready(t)) => Some(t),
            _ => None,
        }
    }

    pub fn is_failed(&self, key: &str) -> bool {
        matches!(self.map.get(key), Some(Slot::Failed))
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.q.stop.store(true, Ordering::Relaxed);
        self.q.cv.notify_all();
    }
}

pub fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "ico" | "tif" | "tiff")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINI_PDF: &str = r#"%PDF-1.4
1 0 obj
<< /Type /Catalog /Pages 2 0 R >>
endobj
2 0 obj
<< /Type /Pages /Kids [3 0 R] /Count 1 >>
endobj
3 0 obj
<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>
endobj
4 0 obj
<< /Length 75 >>
stream
0.9 0.1 0.1 rg 50 600 300 120 re f BT /F1 48 Tf 60 400 Td (Hello PDF) Tj ET
endstream
endobj
5 0 obj
<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>
endobj
xref
0 6
0000000000 65535 f 
0000000009 00000 n 
0000000058 00000 n 
0000000115 00000 n 
0000000241 00000 n 
0000000366 00000 n 
trailer
<< /Size 6 /Root 1 0 R >>
startxref
436
%%EOF
"#;

    #[test]
    fn pdf_first_page_renders() {
        let dir = std::env::temp_dir().join(format!("fe_pdf_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("mini.pdf");
        std::fs::write(&f, MINI_PDF).unwrap();
        let img = decode_pdf(&f, 400).expect("pdf should render");
        // Letter page: 612x792 -> height is the long side
        assert!((398..=400).contains(&img.size()[1]), "{:?}", img.size());
        assert!(img.size()[0] > 280 && img.size()[0] < 330, "{:?}", img.size());
        let non_white = img.pixels().iter().filter(|p| p.r() < 240 || p.g() < 240).count();
        assert!(non_white > 1000, "page looks blank: {non_white}");
        // garbage and non-pdf names must not panic
        let g = dir.join("bad.pdf");
        std::fs::write(&g, b"%PDF-1.4 garbage").unwrap();
        assert!(decode_pdf(&g, 200).is_none());
        assert!(decode_pdf(&dir.join("x.txt"), 200).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
