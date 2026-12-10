//! One browser tab: location, history, entries, selection, sorting.

use crate::fsx::{self, compare, Entry, ListMsg, SortCol};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AO};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub struct SearchInfo {
    pub query: String,
    pub cancel: Arc<AtomicBool>,
}

pub struct Tab {
    pub id: u64,
    /// Empty path = "This PC"
    pub path: PathBuf,
    pub back: Vec<PathBuf>,
    pub fwd: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub view: Vec<u32>,
    pub loading: bool,
    pub refreshing: bool,
    pub gen: u64,
    rx: Receiver<ListMsg>,
    tx: Sender<ListMsg>,
    incoming: Vec<Entry>,
    pub error: Option<String>,
    pub selection: HashSet<PathBuf>,
    pub anchor: Option<PathBuf>,
    pub cursor: Option<PathBuf>,
    pub filter: String,
    pub sort_col: SortCol,
    pub sort_asc: bool,
    pub search: Option<SearchInfo>,
    /// 0 none, 1 by type, 2 by date modified, 3 by size
    pub group: u8,
    pub scroll_y: f32,
    pub view_h: f32,
    pub grid_cols: usize,
    pub row_h: f32,
    pub pending_scroll: Option<f32>,
    pub select_after_load: Option<PathBuf>,
    pub show_hidden: bool,
    pub dirty: bool,
    pub sel_count: usize,
    pub sel_bytes: u64,
    pub sel_dirty: bool,
    /// Some((archive file, inner path)) while browsing inside a .zip / .tar / .tar.gz
    pub arc: Option<(PathBuf, String)>,
    /// Rubber-band selection in progress: (origin in content coordinates, selection when it started)
    pub band: Option<(egui::Pos2, HashSet<PathBuf>)>,
}

impl Tab {
    pub fn new(id: u64, show_hidden: bool, sort_col: SortCol, sort_asc: bool) -> Tab {
        let (tx, rx) = channel();
        Tab {
            id,
            path: PathBuf::new(),
            back: vec![],
            fwd: vec![],
            entries: vec![],
            view: vec![],
            loading: false,
            refreshing: false,
            gen: 0,
            rx,
            tx,
            incoming: vec![],
            error: None,
            selection: HashSet::new(),
            anchor: None,
            cursor: None,
            filter: String::new(),
            sort_col,
            sort_asc,
            search: None,
            group: 0,
            scroll_y: 0.0,
            view_h: 400.0,
            grid_cols: 1,
            row_h: 28.0,
            pending_scroll: None,
            select_after_load: None,
            show_hidden,
            dirty: false,
            sel_count: 0,
            sel_bytes: 0,
            sel_dirty: false,
            arc: None,
            band: None,
        }
    }

    pub fn is_this_pc(&self) -> bool {
        self.path.as_os_str().is_empty()
    }

    pub fn title(&self, lang: crate::util::Lang) -> String {
        if let Some(s) = &self.search {
            return format!("{} {}", lang.t("Tìm:", "Search:"), s.query);
        }
        if self.is_this_pc() {
            return lang.t("Máy tính này", "This PC").to_string();
        }
        match self.path.file_name() {
            Some(n) => n.to_string_lossy().into_owned(),
            None => crate::util::display_path(&self.path).trim_end_matches(['\\', '/']).to_string(),
        }
    }

    // ------------------------------------------------------------ navigation

    pub fn cancel_search(&mut self) {
        if let Some(s) = self.search.take() {
            s.cancel.store(true, AO::Relaxed);
        }
    }

    pub fn navigate(&mut self, path: PathBuf, ctx: &egui::Context) {
        if path == self.path && self.search.is_none() {
            self.reload(true, ctx);
            return;
        }
        let old = std::mem::replace(&mut self.path, path);
        self.back.push(old);
        self.fwd.clear();
        self.after_navigate(ctx);
    }

    fn after_navigate(&mut self, ctx: &egui::Context) {
        self.cancel_search();
        self.filter.clear();
        self.selection.clear();
        self.anchor = None;
        self.cursor = None;
        self.sel_dirty = true;
        self.scroll_y = 0.0;
        self.pending_scroll = Some(0.0);
        self.reload(false, ctx);
    }

    pub fn go_back(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.back.pop() {
            let cur = std::mem::replace(&mut self.path, p);
            self.fwd.push(cur);
            self.after_navigate(ctx);
        }
    }

    pub fn go_forward(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.fwd.pop() {
            let cur = std::mem::replace(&mut self.path, p);
            self.back.push(cur);
            self.after_navigate(ctx);
        }
    }

    pub fn parent_path(&self) -> Option<PathBuf> {
        if self.is_this_pc() {
            return None;
        }
        match self.path.parent() {
            Some(p) if !p.as_os_str().is_empty() => Some(p.to_path_buf()),
            _ => Some(PathBuf::new()), // drive root -> This PC
        }
    }

    pub fn go_up(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.parent_path() {
            let from = self.path.clone();
            self.navigate(p, ctx);
            if !from.as_os_str().is_empty() {
                self.select_after_load = Some(from);
            }
        }
    }

    // ------------------------------------------------------------ loading

    /// `refresh` = keep the current view until the new listing is complete.
    pub fn reload(&mut self, refresh: bool, ctx: &egui::Context) {
        self.dirty = false;
        self.gen += 1;
        self.error = None;
        self.incoming.clear();
        if self.is_this_pc() {
            self.entries.clear();
            self.view.clear();
            self.loading = false;
            self.refreshing = false;
            return;
        }
        self.loading = true;
        self.refreshing = refresh;
        if !refresh {
            self.entries.clear();
            self.view.clear();
        }
        self.arc = crate::archivefs::split(&self.path);
        if let Some((archive, inner)) = self.arc.clone() {
            let (gen, tx, ctx) = (self.gen, self.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let err = match crate::archivefs::list(&archive, &inner) {
                    Ok(entries) => {
                        let _ = tx.send(ListMsg::Batch { gen, entries });
                        None
                    }
                    Err(e) => Some(e),
                };
                let _ = tx.send(ListMsg::Done { gen, err });
                ctx.request_repaint();
            });
            return;
        }
        fsx::spawn_list(self.path.clone(), self.gen, self.tx.clone(), ctx.clone());
    }

    pub fn start_search(&mut self, query: String, ctx: &egui::Context) {
        self.cancel_search();
        if self.is_this_pc() || query.trim().is_empty() {
            return;
        }
        self.gen += 1;
        self.entries.clear();
        self.view.clear();
        self.selection.clear();
        self.sel_dirty = true;
        self.error = None;
        self.loading = true;
        self.refreshing = false;
        let cancel = Arc::new(AtomicBool::new(false));
        self.search = Some(SearchInfo { query: query.clone(), cancel: cancel.clone() });
        fsx::spawn_search(
            self.path.clone(),
            query,
            self.show_hidden,
            self.gen,
            cancel,
            self.tx.clone(),
            ctx.clone(),
        );
    }

    pub fn end_search(&mut self, ctx: &egui::Context) {
        if self.search.is_some() {
            self.cancel_search();
            self.reload(false, ctx);
        }
    }

    /// Drain worker messages. Returns true if anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                ListMsg::Batch { gen, entries } => {
                    if gen != self.gen {
                        continue;
                    }
                    changed = true;
                    if self.refreshing {
                        self.incoming.extend(entries);
                    } else {
                        self.entries.extend(entries);
                        // streaming: unsorted for speed, sorted when finished
                        let sorted = self.search.is_none() && false;
                        self.rebuild_view(sorted);
                    }
                }
                ListMsg::Done { gen, err } => {
                    if gen != self.gen {
                        continue;
                    }
                    changed = true;
                    self.loading = false;
                    if self.refreshing {
                        self.entries = std::mem::take(&mut self.incoming);
                        self.refreshing = false;
                        // drop selection of vanished items
                        let present: HashSet<&PathBuf> = self.entries.iter().map(|e| &e.path).collect();
                        self.selection.retain(|p| present.contains(p));
                        self.sel_dirty = true;
                    }
                    self.error = err;
                    self.rebuild_view(true);
                    if let Some(p) = self.select_after_load.take() {
                        if self.view.iter().any(|&i| self.entries[i as usize].path == p) {
                            self.select_only(p.clone());
                            self.cursor = Some(p);
                            self.scroll_to_cursor();
                        }
                    }
                }
            }
        }
        changed
    }

    // ------------------------------------------------------------ view

    pub fn rebuild_view(&mut self, sort: bool) {
        let mut q = crate::query::Query::parse(&self.filter);
        // content search needs a recursive search (Enter); the live filter ignores it
        q.content = None;
        q.meta.clear();
        let now = crate::query::now_secs();
        let show_hidden = self.show_hidden;
        self.view = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| (show_hidden || !e.hidden) && (q.is_empty() || q.matches(e, now)))
            .map(|(i, _)| i as u32)
            .collect();
        if sort {
            let (col, asc) = (self.sort_col, self.sort_asc);
            let ents = &self.entries;
            self.view.sort_by(|&a, &b| compare(&ents[a as usize], &ents[b as usize], col, asc));
            if self.group != 0 {
                // stable: keeps the chosen sort inside each group
                let (g, ents) = (self.group, &self.entries);
                self.view.sort_by_key(|&i| group_rank(g, &ents[i as usize], now));
            }
        }
        self.sel_dirty = true;
    }

    /// Row index in the grouped list (group headers take a row each).
    pub fn display_row(&self, view_idx: usize) -> usize {
        if self.group == 0 {
            return view_idx;
        }
        let now = crate::query::now_secs();
        let mut rows = 0;
        let mut prev = None;
        for p in 0..=view_idx.min(self.view.len().saturating_sub(1)) {
            let r = group_rank(self.group, &self.entries[self.view[p] as usize], now);
            if prev != Some(r) {
                rows += 1;
                prev = Some(r);
            }
            if p == view_idx {
                break;
            }
            rows += 1;
        }
        rows
    }

    pub fn set_sort(&mut self, col: SortCol) {
        if self.sort_col == col {
            self.sort_asc = !self.sort_asc;
        } else {
            self.sort_col = col;
            self.sort_asc = !matches!(col, SortCol::Modified | SortCol::Size);
        }
        self.rebuild_view(true);
    }

    pub fn entry_at(&self, view_idx: usize) -> Option<&Entry> {
        self.view.get(view_idx).map(|&i| &self.entries[i as usize])
    }

    pub fn index_of(&self, path: &Path) -> Option<usize> {
        self.view.iter().position(|&i| self.entries[i as usize].path == path)
    }

    // ------------------------------------------------------------ selection

    pub fn select_only(&mut self, p: PathBuf) {
        self.selection.clear();
        self.selection.insert(p.clone());
        self.anchor = Some(p);
        self.sel_dirty = true;
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.sel_dirty = true;
    }

    pub fn select_all(&mut self) {
        self.selection = self.view.iter().map(|&i| self.entries[i as usize].path.clone()).collect();
        self.sel_dirty = true;
    }

    /// mode 0 = replace selection, 1 = add, 2 = remove. Returns how many items match.
    pub fn select_pattern(&mut self, pats: &str, mode: u8) -> usize {
        let hits: Vec<PathBuf> = self.view.iter().map(|&i| &self.entries[i as usize]).filter(|e| crate::util::pattern_match(pats, &e.name)).map(|e| e.path.clone()).collect();
        let n = hits.len();
        match mode {
            0 => self.selection = hits.into_iter().collect(),
            1 => self.selection.extend(hits),
            _ => {
                for h in &hits {
                    self.selection.remove(h);
                }
            }
        }
        self.sel_dirty = true;
        n
    }

    /// Items whose cell touches the band. `x` is in screen space, `y` counts from the top of the
    /// scroll content. `left`/`right` bound the list rows, `x0`/`cell_w` place grid cells.
    pub fn band_hits(&self, x: (f32, f32), y: (f32, f32), left: f32, right: f32, x0: f32, cell_w: f32) -> Vec<PathBuf> {
        let n = self.view.len();
        let rh = self.row_h.max(1.0);
        let mut out = Vec::new();
        let mut push = |i: usize| {
            if i < n {
                out.push(self.entries[self.view[i] as usize].path.clone());
            }
        };
        if self.grid_cols <= 1 {
            if x.1 < left || x.0 > right {
                return out;
            }
            if self.group == 0 {
                let lo = (y.0 / rh).floor().max(0.0) as usize;
                let hi = (y.1 / rh).floor().max(0.0) as usize;
                for i in lo..=hi.min(n.saturating_sub(1)) {
                    push(i);
                }
            } else {
                let now = crate::query::now_secs();
                let (mut rows, mut prev) = (0usize, None);
                for p in 0..n {
                    let r = group_rank(self.group, &self.entries[self.view[p] as usize], now);
                    if prev != Some(r) {
                        rows += 1;
                        prev = Some(r);
                    }
                    let top = rows as f32 * rh;
                    if top + rh >= y.0 && top <= y.1 {
                        push(p);
                    }
                    rows += 1;
                }
            }
        } else {
            let per = self.grid_cols.max(1);
            let r0 = (y.0 / rh).floor().max(0.0) as usize;
            let r1 = (y.1 / rh).floor().max(0.0) as usize;
            for r in r0..=r1 {
                for c in 0..per {
                    let cl = x0 + c as f32 * cell_w;
                    if cl + cell_w >= x.0 && cl <= x.1 {
                        push(r * per + c);
                    }
                }
            }
        }
        out
    }

    /// Select every item with the same extension (or every folder) as the cursor / first selected item.
    pub fn select_same_ext(&mut self) -> usize {
        let key = self.cursor.clone().filter(|c| self.selection.contains(c)).or_else(|| self.selection.iter().next().cloned()).or_else(|| self.cursor.clone());
        let Some(k) = key else { return 0 };
        let Some(i) = self.index_of(&k) else { return 0 };
        let (dir, ext) = {
            let e = &self.entries[self.view[i] as usize];
            (e.is_dir, e.ext.clone())
        };
        self.selection = self.view.iter().map(|&j| &self.entries[j as usize]).filter(|e| e.is_dir == dir && (dir || e.ext.eq_ignore_ascii_case(&ext))).map(|e| e.path.clone()).collect();
        self.sel_dirty = true;
        self.selection.len()
    }

    pub fn invert_selection(&mut self) {
        let all: HashSet<PathBuf> = self.view.iter().map(|&i| self.entries[i as usize].path.clone()).collect();
        self.selection = all.difference(&self.selection).cloned().collect();
        self.sel_dirty = true;
    }

    pub fn click(&mut self, idx: usize, ctrl: bool, shift: bool) {
        let Some(p) = self.entry_at(idx).map(|e| e.path.clone()) else { return };
        if shift {
            let a = self.anchor.as_ref().and_then(|a| self.index_of(a)).unwrap_or(idx);
            let (lo, hi) = (a.min(idx), a.max(idx));
            if !ctrl {
                self.selection.clear();
            }
            for i in lo..=hi {
                let path = self.entries[self.view[i] as usize].path.clone();
                self.selection.insert(path);
            }
        } else if ctrl {
            if !self.selection.remove(&p) {
                self.selection.insert(p.clone());
            }
            self.anchor = Some(p.clone());
        } else {
            self.select_only(p.clone());
        }
        self.cursor = Some(p);
        self.sel_dirty = true;
    }

    /// Keyboard: move the cursor by `delta` rows.
    pub fn move_cursor(&mut self, delta: isize, extend: bool, ctrl: bool) {
        if self.view.is_empty() {
            return;
        }
        let cur = self.cursor.as_ref().and_then(|c| self.index_of(c));
        let next = match cur {
            None => {
                if delta >= 0 {
                    0
                } else {
                    self.view.len() - 1
                }
            }
            Some(i) => (i as isize + delta).clamp(0, self.view.len() as isize - 1) as usize,
        };
        if ctrl && !extend {
            // move focus only
            self.cursor = self.entry_at(next).map(|e| e.path.clone());
        } else {
            self.click(next, false, extend);
        }
        self.scroll_to_cursor();
    }

    pub fn scroll_to_cursor(&mut self) {
        let row_h = self.row_h;
        if let Some(i) = self.cursor.as_ref().and_then(|c| self.index_of(c)) {
            let top = if self.group != 0 && self.grid_cols <= 1 { self.display_row(i) as f32 * row_h } else { (i / self.grid_cols.max(1)) as f32 * row_h };
            if top < self.scroll_y {
                self.pending_scroll = Some(top);
            } else if top + row_h > self.scroll_y + self.view_h {
                self.pending_scroll = Some(top + row_h - self.view_h);
            }
        }
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.view
            .iter()
            .map(|&i| &self.entries[i as usize])
            .filter(|e| self.selection.contains(&e.path))
            .map(|e| e.path.clone())
            .collect()
    }

    pub fn refresh_summary(&mut self) {
        if !self.sel_dirty {
            return;
        }
        self.sel_dirty = false;
        let mut n = 0;
        let mut bytes = 0;
        if !self.selection.is_empty() {
            for &i in &self.view {
                let e = &self.entries[i as usize];
                if self.selection.contains(&e.path) {
                    n += 1;
                    bytes += e.size;
                }
            }
        }
        self.sel_count = n;
        self.sel_bytes = bytes;
    }

    /// Type-to-select: jump to the first entry starting with `prefix`.
    pub fn select_prefix(&mut self, prefix: &str) -> bool {
        let p = prefix.to_lowercase();
        let hit = self.view.iter().position(|&i| self.entries[i as usize].key.starts_with(&p));
        if let Some(i) = hit {
            self.click(i, false, false);
            self.scroll_to_cursor();
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab_with(names: &[&str]) -> Tab {
        let mut t = Tab::new(1, true, SortCol::Name, true);
        for n in names {
            t.entries.push(fsx::make_entry(PathBuf::from(format!("/x/{n}")), n.to_string(), None, false));
        }
        t.rebuild_view(true);
        t
    }

    #[test]
    fn selection_range_and_filter() {
        let mut t = tab_with(&["a.txt", "b.txt", "c.png", "d.txt"]);
        t.click(0, false, false);
        t.click(2, false, true);
        assert_eq!(t.selection.len(), 3);
        t.click(3, true, false);
        assert_eq!(t.selection.len(), 4);
        t.filter = "*.txt".into();
        t.rebuild_view(true);
        assert_eq!(t.view.len(), 3);
        t.refresh_summary();
        assert_eq!(t.sel_count, 3);
    }

    #[test]
    fn band_list_and_grid() {
        let mut t = tab_with(&["a", "b", "c", "d", "e", "f"]);
        t.row_h = 20.0;
        t.grid_cols = 1;
        // rows 1..=2 (y 25..45)
        let h = t.band_hits((0.0, 50.0), (25.0, 45.0), 0.0, 400.0, 0.0, 0.0);
        assert_eq!(h.len(), 2);
        // band right of the list does not hit
        assert!(t.band_hits((500.0, 600.0), (0.0, 100.0), 0.0, 400.0, 0.0, 0.0).is_empty());
        // beyond the last row is clamped
        assert_eq!(t.band_hits((0.0, 10.0), (110.0, 5000.0), 0.0, 400.0, 0.0, 0.0).len(), 1);
        // grid: 3 per row, cell 100x20, second row, last two columns
        t.grid_cols = 3;
        let h = t.band_hits((150.0, 290.0), (21.0, 30.0), 0.0, 400.0, 0.0, 100.0);
        assert_eq!(h.len(), 2);
        // invert
        t.select_all();
        t.selection.remove(Path::new("/x/a"));
        t.invert_selection();
        assert_eq!(t.selection.len(), 1);
    }

    #[test]
    fn same_extension() {
        let mut t = tab_with(&["a.txt", "b.TXT", "c.png", "d.txt"]);
        t.click(0, false, false);
        assert_eq!(t.select_same_ext(), 3);
        assert!(!t.selection.contains(Path::new("/x/c.png")));
        t.clear_selection();
        t.cursor = None;
        assert_eq!(t.select_same_ext(), 0);
    }

    #[test]
    fn cursor_and_prefix() {
        let mut t = tab_with(&["alpha", "beta", "gamma"]);
        t.move_cursor(1, false, false);
        assert_eq!(t.cursor.as_deref(), Some(Path::new("/x/alpha")));
        t.move_cursor(5, false, false);
        assert_eq!(t.cursor.as_deref(), Some(Path::new("/x/gamma")));
        assert!(t.select_prefix("be"));
        assert_eq!(t.cursor.as_deref(), Some(Path::new("/x/beta")));
    }

    #[test]
    fn parent() {
        let mut t = Tab::new(1, true, SortCol::Name, true);
        t.path = PathBuf::from("/a/b");
        assert_eq!(t.parent_path(), Some(PathBuf::from("/a")));
        t.path = PathBuf::from("/a");
        assert_eq!(t.parent_path(), Some(PathBuf::from("/")));
    }
}

/// Group bucket of an entry; lower ranks come first. Folders always form rank 0.
pub fn group_rank(group: u8, e: &Entry, now: i64) -> u8 {
    use crate::fsx::Kind::*;
    if e.is_dir {
        return 0;
    }
    match group {
        1 => match e.kind {
            Image => 1,
            Video => 2,
            Audio => 3,
            Document => 4,
            Code => 5,
            Archive => 6,
            Exec => 7,
            _ => 8,
        },
        2 => match e.modified {
            None => 7,
            Some(t) => {
                let age = now - t;
                match age {
                    a if a <= 86_400 => 1,
                    a if a <= 7 * 86_400 => 2,
                    a if a <= 30 * 86_400 => 3,
                    a if a <= 365 * 86_400 => 4,
                    _ => 5,
                }
            }
        },
        3 => match e.size {
            0 => 1,
            s if s < 1 << 20 => 2,
            s if s < 100 << 20 => 3,
            s if s < 1 << 30 => 4,
            _ => 5,
        },
        _ => 0,
    }
}

pub fn group_label(group: u8, rank: u8, lang: crate::util::Lang) -> &'static str {
    if rank == 0 {
        return lang.t("Thư mục", "Folders");
    }
    match (group, rank) {
        (1, 1) => lang.t("Hình ảnh", "Images"),
        (1, 2) => lang.t("Video", "Videos"),
        (1, 3) => lang.t("Âm nhạc", "Music"),
        (1, 4) => lang.t("Tài liệu", "Documents"),
        (1, 5) => lang.t("Mã nguồn", "Code"),
        (1, 6) => lang.t("Tệp nén", "Archives"),
        (1, 7) => lang.t("Ứng dụng", "Applications"),
        (1, _) => lang.t("Khác", "Other"),
        (2, 1) => lang.t("Trong 24 giờ qua", "Last 24 hours"),
        (2, 2) => lang.t("7 ngày qua", "Last 7 days"),
        (2, 3) => lang.t("30 ngày qua", "Last 30 days"),
        (2, 4) => lang.t("Trong năm qua", "Last year"),
        (2, 5) => lang.t("Cũ hơn", "Older"),
        (2, _) => lang.t("Không rõ ngày", "Unknown date"),
        (3, 1) => lang.t("Trống (0 B)", "Empty (0 B)"),
        (3, 2) => lang.t("Nhỏ (dưới 1 MB)", "Small (under 1 MB)"),
        (3, 3) => lang.t("Vừa (1 - 100 MB)", "Medium (1 - 100 MB)"),
        (3, 4) => lang.t("Lớn (100 MB - 1 GB)", "Large (100 MB - 1 GB)"),
        _ => lang.t("Rất lớn (trên 1 GB)", "Huge (over 1 GB)"),
    }
}
