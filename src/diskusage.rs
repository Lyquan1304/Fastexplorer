//! Disk usage analysis of one folder: size of every immediate child, the biggest files below it, and a treemap layout.
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const TOP_FILES: usize = 30;

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub files: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Usage {
    pub total: u64,
    pub files: u64,
    /// immediate children, biggest first
    pub nodes: Vec<Node>,
    /// biggest files anywhere below, biggest first
    pub top: Vec<(PathBuf, u64)>,
    pub cancelled: bool,
}

fn is_reparse(md: &fs::Metadata) -> bool {
    if md.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if md.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

/// Walk `root` (never following links). `seen` counts visited entries for a progress display.
pub fn analyze(root: &Path, include_hidden: bool, cancel: &AtomicBool, seen: &AtomicU64) -> Usage {
    let mut u = Usage::default();
    let mut heap: BinaryHeap<Reverse<(u64, PathBuf)>> = BinaryHeap::new();
    let Ok(rd) = fs::read_dir(crate::util::long(root)) else { return u };
    let note = |p: &Path, size: u64, heap: &mut BinaryHeap<Reverse<(u64, PathBuf)>>| {
        if heap.len() < TOP_FILES {
            heap.push(Reverse((size, p.to_path_buf())));
        } else if heap.peek().is_some_and(|Reverse((s, _))| size > *s) {
            heap.pop();
            heap.push(Reverse((size, p.to_path_buf())));
        }
    };
    for e in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            u.cancelled = true;
            break;
        }
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(md) = fs::symlink_metadata(&path) else { continue };
        if is_reparse(&md) {
            continue;
        }
        if !include_hidden && name.starts_with('.') {
            continue;
        }
        seen.fetch_add(1, Ordering::Relaxed);
        if md.is_file() {
            note(&path, md.len(), &mut heap);
            u.nodes.push(Node { name, path, size: md.len(), is_dir: false, files: 1 });
            continue;
        }
        let (mut size, mut files) = (0u64, 0u64);
        let mut stack = vec![path.clone()];
        'walk: while let Some(d) = stack.pop() {
            let Ok(rd) = fs::read_dir(crate::util::long(&d)) else { continue };
            for c in rd.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    u.cancelled = true;
                    break 'walk;
                }
                let Ok(m) = fs::symlink_metadata(c.path()) else { continue };
                if is_reparse(&m) {
                    continue;
                }
                seen.fetch_add(1, Ordering::Relaxed);
                if m.is_dir() {
                    stack.push(c.path());
                } else {
                    size = size.saturating_add(m.len());
                    files += 1;
                    note(&c.path(), m.len(), &mut heap);
                }
            }
        }
        u.nodes.push(Node { name, path, size, is_dir: true, files });
    }
    u.total = u.nodes.iter().fold(0u64, |a, n| a.saturating_add(n.size));
    u.files = u.nodes.iter().map(|n| n.files).sum();
    u.nodes.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let mut top: Vec<(PathBuf, u64)> = heap.into_iter().map(|Reverse((s, p))| (p, s)).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    u.top = top;
    u
}

/// Squarified treemap (Bruls et al.). `sizes` must be sorted biggest first. Returns [x, y, w, h] per size,
/// all inside `[0, w] x [0, h]`; a zero size gets a zero-area rectangle.
pub fn treemap(sizes: &[u64], w: f32, h: f32) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0f32; 4]; sizes.len()];
    let total: f64 = sizes.iter().map(|&s| s as f64).sum();
    if total <= 0.0 || w <= 0.0 || h <= 0.0 {
        return out;
    }
    let scale = (w as f64 * h as f64) / total;
    let areas: Vec<f64> = sizes.iter().map(|&s| s as f64 * scale).collect();
    let (mut x, mut y, mut rw, mut rh) = (0.0f64, 0.0f64, w as f64, h as f64);
    let mut i = 0;
    while i < areas.len() {
        if areas[i] <= 0.0 {
            out[i] = [x as f32, y as f32, 0.0, 0.0];
            i += 1;
            continue;
        }
        let short = rw.min(rh);
        // grow the row while the worst aspect ratio keeps improving
        let worst = |row: &[f64]| -> f64 {
            let s: f64 = row.iter().sum();
            let (mx, mn) = (row.iter().cloned().fold(f64::MIN, f64::max), row.iter().cloned().fold(f64::MAX, f64::min));
            ((short * short * mx) / (s * s)).max((s * s) / (short * short * mn))
        };
        let mut end = i + 1;
        while end < areas.len() && areas[end] > 0.0 && worst(&areas[i..=end]) <= worst(&areas[i..end]) {
            end += 1;
        }
        let row = &areas[i..end];
        let s: f64 = row.iter().sum();
        if rw >= rh {
            // column on the left
            let cw = s / rh;
            let mut cy = y;
            for (k, a) in row.iter().enumerate() {
                let ch = a / cw;
                out[i + k] = [x as f32, cy as f32, cw as f32, ch as f32];
                cy += ch;
            }
            x += cw;
            rw -= cw;
        } else {
            let rh2 = s / rw;
            let mut cx = x;
            for (k, a) in row.iter().enumerate() {
                let cw = a / rh2;
                out[i + k] = [cx as f32, y as f32, cw as f32, rh2 as f32];
                cx += cw;
            }
            y += rh2;
            rh -= rh2;
        }
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treemap_is_proportional_and_inside() {
        let sizes = [600u64, 300, 200, 100, 50, 30, 10, 5, 0];
        let (w, h) = (400.0f32, 250.0f32);
        let r = treemap(&sizes, w, h);
        let total: u64 = sizes.iter().sum();
        let mut sum = 0.0f32;
        for (i, rc) in r.iter().enumerate() {
            let area = rc[2] * rc[3];
            sum += area;
            let want = sizes[i] as f32 / total as f32 * w * h;
            assert!((area - want).abs() < want * 0.01 + 0.01, "rect {i}: {area} vs {want}");
            assert!(rc[0] >= -0.01 && rc[1] >= -0.01 && rc[0] + rc[2] <= w + 0.05 && rc[1] + rc[3] <= h + 0.05, "{rc:?} outside");
        }
        assert!((sum - w * h).abs() < 1.0);
        // no two rectangles overlap noticeably
        for a in 0..r.len() {
            for b in a + 1..r.len() {
                let (p, q) = (r[a], r[b]);
                let ox = (p[0] + p[2]).min(q[0] + q[2]) - p[0].max(q[0]);
                let oy = (p[1] + p[3]).min(q[1] + q[3]) - p[1].max(q[1]);
                assert!(ox <= 0.05 || oy <= 0.05, "{a} and {b} overlap: {p:?} {q:?}");
            }
        }
    }

    #[test]
    fn treemap_degenerate_inputs() {
        assert_eq!(treemap(&[], 100.0, 100.0).len(), 0);
        assert_eq!(treemap(&[0, 0], 100.0, 100.0), vec![[0.0; 4]; 2]);
        assert_eq!(treemap(&[5], 0.0, 100.0), vec![[0.0; 4]]);
        let one = treemap(&[7], 50.0, 20.0);
        assert!((one[0][2] * one[0][3] - 1000.0).abs() < 0.5);
    }

    #[test]
    fn analyze_sums_children_and_top_files() {
        let d = std::env::temp_dir().join(format!("fe_du_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("big/inner")).unwrap();
        fs::create_dir_all(d.join("small")).unwrap();
        fs::write(d.join("big/a.bin"), vec![0u8; 5000]).unwrap();
        fs::write(d.join("big/inner/b.bin"), vec![0u8; 3000]).unwrap();
        fs::write(d.join("small/c.bin"), vec![0u8; 100]).unwrap();
        fs::write(d.join("loose.txt"), vec![0u8; 700]).unwrap();
        fs::write(d.join(".hidden"), vec![0u8; 9999]).unwrap();
        let seen = AtomicU64::new(0);
        let u = analyze(&d, false, &AtomicBool::new(false), &seen);
        assert_eq!(u.total, 5000 + 3000 + 100 + 700);
        assert_eq!(u.files, 4);
        assert_eq!(u.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), vec!["big", "loose.txt", "small"]);
        assert_eq!(u.nodes[0].size, 8000);
        assert!(u.nodes[0].is_dir && !u.nodes[1].is_dir);
        assert_eq!(u.top[0].1, 5000);
        assert_eq!(u.top.len(), 4);
        assert!(seen.load(Ordering::Relaxed) >= 7);
        let with_hidden = analyze(&d, true, &AtomicBool::new(false), &AtomicU64::new(0));
        assert_eq!(with_hidden.total, u.total + 9999);
        let cancelled = analyze(&d, false, &AtomicBool::new(true), &AtomicU64::new(0));
        assert!(cancelled.cancelled);
        fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let d = std::env::temp_dir().join(format!("fe_du_l_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("real")).unwrap();
        fs::write(d.join("real/f"), vec![0u8; 50]).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("link")).unwrap();
        let u = analyze(&d, false, &AtomicBool::new(false), &AtomicU64::new(0));
        assert_eq!(u.total, 50);
        assert_eq!(u.nodes.len(), 1);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn top_files_keep_only_the_biggest() {
        let d = std::env::temp_dir().join(format!("fe_du_t_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        for i in 0..(TOP_FILES + 10) {
            fs::write(d.join(format!("f{i:02}")), vec![0u8; i + 1]).unwrap();
        }
        let u = analyze(&d, false, &AtomicBool::new(false), &AtomicU64::new(0));
        assert_eq!(u.top.len(), TOP_FILES);
        assert_eq!(u.top[0].1, (TOP_FILES + 10) as u64);
        assert_eq!(u.top.last().unwrap().1, 11);
        fs::remove_dir_all(&d).unwrap();
    }
}
