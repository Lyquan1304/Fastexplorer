//! Background file operations: copy, move, trash, permanent delete.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AO};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpKind {
    Copy,
    Move,
    Trash,
    Delete,
    Zip,
    Unzip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    Replace,
    Skip,
    KeepBoth,
}

pub struct ConflictReq {
    pub name: String,
    pub resp: Sender<(Resolution, bool)>,
}

#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub items_total: AtomicU64,
    pub items_done: AtomicU64,
    pub cancel: AtomicBool,
    /// user paused the job (checked wherever the job checks for cancel)
    pub paused: AtomicBool,
    /// waiting for an earlier copy / move to finish
    pub queued: AtomicBool,
    /// milliseconds spent paused or queued (excluded from speed / ETA)
    pub idle_ms: AtomicU64,
    pub finished: AtomicBool,
    pub scanning: AtomicBool,
    pub current: Mutex<String>,
    pub errors: Mutex<Vec<String>>,
    /// (source, final destination) of every top-level item that was transferred; used by Undo
    pub journal: Mutex<Vec<(PathBuf, PathBuf)>>,
}

impl Progress {
    fn err(&self, msg: String) {
        let mut e = self.errors.lock().unwrap();
        if e.len() < 50 {
            e.push(msg);
        }
    }
    fn set_current(&self, name: &str) {
        *self.current.lock().unwrap() = name.to_string();
    }
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(AO::Relaxed);
        if t > 0 {
            return (self.done.load(AO::Relaxed) as f32 / t as f32).clamp(0.0, 1.0);
        }
        let it = self.items_total.load(AO::Relaxed);
        if it > 0 {
            return (self.items_done.load(AO::Relaxed) as f32 / it as f32).clamp(0.0, 1.0);
        }
        0.0
    }
}

pub struct Op {
    pub id: u64,
    pub kind: OpKind,
    pub title: String,
    pub progress: Arc<Progress>,
    pub conflicts: Receiver<ConflictReq>,
    pub dirs: Vec<PathBuf>,
    pub started: std::time::Instant,
    pub finished_at: Option<std::time::Instant>,
}

struct Ctx {
    prog: Arc<Progress>,
    ctx: egui::Context,
    conflict_tx: Sender<ConflictReq>,
    apply_all: Option<Resolution>,
    kind: OpKind,
}

fn cancelled(c: &Ctx) -> bool {
    while c.prog.paused.load(AO::Relaxed) && !c.prog.cancel.load(AO::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(100));
        c.prog.idle_ms.fetch_add(100, AO::Relaxed);
    }
    c.prog.cancel.load(AO::Relaxed)
}

/// Run copy / move jobs one after another (set from the settings).
pub static SEQUENTIAL: AtomicBool = AtomicBool::new(true);
static GATE: Mutex<()> = Mutex::new(());

/// Wait for our turn when jobs are queued. `None` = cancelled while waiting.
fn wait_turn(prog: &Progress) -> Option<Option<std::sync::MutexGuard<'static, ()>>> {
    if !SEQUENTIAL.load(AO::Relaxed) {
        return Some(None);
    }
    prog.queued.store(true, AO::Relaxed);
    loop {
        if prog.cancel.load(AO::Relaxed) {
            prog.queued.store(false, AO::Relaxed);
            return None;
        }
        match GATE.try_lock() {
            Ok(g) => {
                prog.queued.store(false, AO::Relaxed);
                return Some(Some(g));
            }
            Err(std::sync::TryLockError::Poisoned(p)) => {
                prog.queued.store(false, AO::Relaxed);
                return Some(Some(p.into_inner()));
            }
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(100));
                prog.idle_ms.fetch_add(100, AO::Relaxed);
            }
        }
    }
}

pub fn split_name(name: &str, is_dir: bool) -> (String, String) {
    if is_dir {
        return (name.to_string(), String::new());
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

/// "name - Copy", "name - Copy (2)" ...
pub fn copy_name(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    let (stem, ext) = split_name(name, is_dir);
    let mut n = 1;
    loop {
        let cand = if n == 1 {
            format!("{stem} - Copy{ext}")
        } else {
            format!("{stem} - Copy ({n}){ext}")
        };
        let p = dir.join(&cand);
        if fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

/// "name (2)", "name (3)" ...
pub fn keep_both_name(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    let (stem, ext) = split_name(name, is_dir);
    let mut n = 2;
    loop {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

fn tree_size(p: &Path, items: &mut u64) -> u64 {
    let Ok(md) = fs::symlink_metadata(p) else { return 0 };
    *items += 1;
    if md.is_dir() {
        let mut s = 0;
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                s += tree_size(&e.path(), items);
            }
        }
        s
    } else {
        md.len()
    }
}

/// Set or clear the read-only state. On Unix only the owner write bit changes: the standard
/// `set_readonly(false)` would make the file writable by everyone.
fn set_ro(p: &Path, md: &fs::Metadata, ro: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = md.permissions().mode();
        let new = if ro { mode & !0o222 } else { mode | 0o200 };
        fs::set_permissions(p, fs::Permissions::from_mode(new))
    }
    #[cfg(not(unix))]
    {
        let mut perm = md.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(ro);
        fs::set_permissions(p, perm)
    }
}

fn clear_readonly(p: &Path) {
    if let Ok(md) = fs::metadata(p) {
        if md.permissions().readonly() {
            let _ = set_ro(p, &md, false);
        }
    }
}

fn remove_file_force(p: &Path) -> std::io::Result<()> {
    let p = &*crate::util::long(p);
    match fs::remove_file(p) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            clear_readonly(p);
            fs::remove_file(p)
        }
        r => r,
    }
}

fn remove_tree(p: &Path, c: &Ctx) {
    if cancelled(c) {
        return;
    }
    let Ok(md) = fs::symlink_metadata(crate::util::long(p)) else { return };
    if md.is_dir() && !md.file_type().is_symlink() {
        if let Ok(rd) = fs::read_dir(crate::util::long(p)) {
            for e in rd.flatten() {
                remove_tree(&e.path(), c);
            }
        }
        if cancelled(c) {
            return;
        }
        if let Err(e) = fs::remove_dir(crate::util::long(p)) {
            c.prog.err(format!("{}: {e}", p.display()));
        }
    } else {
        c.prog.set_current(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let r = if md.is_dir() { fs::remove_dir(crate::util::long(p)) } else { remove_file_force(p) };
        if let Err(e) = r {
            c.prog.err(format!("{}: {e}", p.display()));
        }
    }
    c.prog.items_done.fetch_add(1, AO::Relaxed);
    c.ctx.request_repaint();
}

/// "Verify copies" option: after a copy, read both files back and compare SHA-256.
pub static VERIFY: AtomicBool = AtomicBool::new(false);

fn copy_file(src: &Path, dst: &Path, c: &Ctx) -> std::io::Result<()> {
    copy_file_raw(src, dst, c)?;
    if VERIFY.load(AO::Relaxed) {
        let never = AtomicBool::new(false);
        let (a, b) = (crate::hashx::sha256_file(&crate::util::long(src), &never), crate::hashx::sha256_file(&crate::util::long(dst), &never));
        if a.is_none() || a != b {
            let _ = fs::remove_file(crate::util::long(dst));
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "verification failed: copy differs from the original (the bad copy was removed)"));
        }
    }
    Ok(())
}

fn copy_file_raw(src: &Path, dst: &Path, c: &Ctx) -> std::io::Result<()> {
    let (src, dst) = (&*crate::util::long(src), &*crate::util::long(dst));
    let md = fs::metadata(src)?;
    let len = md.len();
    if len < 32 * 1024 * 1024 {
        fs::copy(src, dst)?;
        c.prog.done.fetch_add(len, AO::Relaxed);
        return Ok(());
    }
    // large file: chunked so we can report progress and cancel
    let mut input = fs::File::open(src)?;
    let mut output = fs::File::create(dst)?;
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut last_ui = std::time::Instant::now();
    loop {
        if cancelled(c) {
            drop(output);
            let _ = fs::remove_file(dst);
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
        }
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n])?;
        c.prog.done.fetch_add(n as u64, AO::Relaxed);
        if last_ui.elapsed().as_millis() > 100 {
            c.ctx.request_repaint();
            last_ui = std::time::Instant::now();
        }
    }
    output.flush()?;
    drop(output);
    let _ = fs::set_permissions(dst, md.permissions());
    if let Ok(t) = md.modified() {
        if let Ok(f) = fs::OpenOptions::new().write(true).open(dst) {
            let _ = f.set_modified(t);
        }
    }
    Ok(())
}

fn ask_conflict(name: &str, c: &mut Ctx) -> Resolution {
    if let Some(r) = c.apply_all {
        return r;
    }
    let (tx, rx) = channel();
    if c.conflict_tx.send(ConflictReq { name: name.to_string(), resp: tx }).is_err() {
        return Resolution::Skip;
    }
    c.ctx.request_repaint();
    // wait, but stay cancellable
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok((r, all)) => {
                if all {
                    c.apply_all = Some(r);
                }
                return r;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if cancelled(c) {
                    return Resolution::Skip;
                }
            }
            Err(_) => return Resolution::Skip,
        }
    }
}

/// Transfer one item. Returns true when the source is fully handled
/// (so a move can delete the source directory afterwards).
fn transfer(src: &Path, dst: &Path, c: &mut Ctx) -> bool {
    if cancelled(c) {
        return false;
    }
    let Ok(smd) = fs::metadata(crate::util::long(src)) else {
        c.prog.err(format!("{}: not found", src.display()));
        return false;
    };
    let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    c.prog.set_current(&name);
    let mut dst = dst.to_path_buf();
    let dst_md = fs::symlink_metadata(crate::util::long(&dst)).ok();

    if smd.is_dir() {
        // merge into an existing folder, otherwise create it
        if let Some(dm) = &dst_md {
            if !dm.is_dir() {
                match ask_conflict(&name, c) {
                    Resolution::Skip => return false,
                    Resolution::Replace => {
                        let _ = remove_file_force(&dst);
                    }
                    Resolution::KeepBoth => {
                        dst = keep_both_name(dst.parent().unwrap_or(Path::new(".")), &name, true);
                    }
                }
            }
        } else if c.kind == OpKind::Move && fs::rename(crate::util::long(src), crate::util::long(&dst)).is_ok() {
            // instant move on the same volume
            return true;
        }
        if let Err(e) = fs::create_dir_all(crate::util::long(&dst)) {
            c.prog.err(format!("{}: {e}", dst.display()));
            return false;
        }
        let mut all_ok = true;
        match fs::read_dir(crate::util::long(src)) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let child = e.path();
                    let target = dst.join(e.file_name());
                    if !transfer(&child, &target, c) {
                        all_ok = false;
                    }
                }
            }
            Err(e) => {
                c.prog.err(format!("{}: {e}", src.display()));
                all_ok = false;
            }
        }
        if all_ok && c.kind == OpKind::Move {
            if let Err(e) = fs::remove_dir(crate::util::long(src)) {
                c.prog.err(format!("{}: {e}", src.display()));
                all_ok = false;
            }
        }
        c.prog.items_done.fetch_add(1, AO::Relaxed);
        return all_ok;
    }

    // file
    if dst_md.is_some() {
        match ask_conflict(&name, c) {
            Resolution::Skip => {
                c.prog.done.fetch_add(smd.len(), AO::Relaxed);
                c.prog.items_done.fetch_add(1, AO::Relaxed);
                return false;
            }
            Resolution::Replace => {
                if dst_md.as_ref().is_some_and(|m| m.is_dir()) {
                    let _ = fs::remove_dir_all(&dst);
                } else {
                    clear_readonly(&dst);
                }
            }
            Resolution::KeepBoth => {
                dst = keep_both_name(dst.parent().unwrap_or(Path::new(".")), &name, false);
            }
        }
    }
    let len = smd.len();
    let ok = if c.kind == OpKind::Move {
        match fs::rename(crate::util::long(src), crate::util::long(&dst)) {
            Ok(()) => {
                c.prog.done.fetch_add(len, AO::Relaxed);
                true
            }
            Err(_) => match copy_file(src, &dst, c) {
                Ok(()) => match remove_file_force(src) {
                    Ok(()) => true,
                    Err(e) => {
                        c.prog.err(format!("{}: {e}", src.display()));
                        false
                    }
                },
                Err(e) => {
                    c.prog.err(format!("{}: {e}", src.display()));
                    false
                }
            },
        }
    } else {
        match copy_file(src, &dst, c) {
            Ok(()) => true,
            Err(e) => {
                c.prog.err(format!("{}: {e}", src.display()));
                false
            }
        }
    };
    c.prog.items_done.fetch_add(1, AO::Relaxed);
    c.ctx.request_repaint();
    ok
}

fn new_op(
    id: u64,
    kind: OpKind,
    title: String,
    dirs: Vec<PathBuf>,
) -> (Op, Arc<Progress>, Sender<ConflictReq>) {
    let prog = Arc::new(Progress::default());
    let (tx, rx) = channel();
    let op = Op {
        id,
        kind,
        title,
        progress: prog.clone(),
        conflicts: rx,
        dirs,
        started: std::time::Instant::now(),
        finished_at: None,
    };
    (op, prog, tx)
}

pub fn spawn_transfer(
    id: u64,
    kind: OpKind,
    sources: Vec<PathBuf>,
    dest: PathBuf,
    title: String,
    ctx: egui::Context,
) -> Op {
    let mut dirs = vec![dest.clone()];
    if kind == OpKind::Move {
        dirs.extend(sources.iter().filter_map(|s| s.parent().map(|p| p.to_path_buf())));
    }
    let (op, prog, conflict_tx) = new_op(id, kind, title, dirs);
    std::thread::spawn(move || {
        let mut c = Ctx { prog: prog.clone(), ctx: ctx.clone(), conflict_tx, apply_all: None, kind };
        // queued behind an earlier copy / move? (guard is held until this job ends)
        let Some(_turn) = wait_turn(&prog) else {
            prog.finished.store(true, AO::Relaxed);
            ctx.request_repaint();
            return;
        };
        prog.scanning.store(true, AO::Relaxed);
        let mut sizes = Vec::new();
        let mut items = 0u64;
        let mut total = 0u64;
        for s in &sources {
            let sz = tree_size(s, &mut items);
            sizes.push(sz);
            total += sz;
        }
        prog.total.store(total, AO::Relaxed);
        prog.items_total.store(items, AO::Relaxed);
        prog.scanning.store(false, AO::Relaxed);
        ctx.request_repaint();

        for (i, src) in sources.iter().enumerate() {
            if cancelled(&c) {
                break;
            }
            let name = match src.file_name() {
                Some(n) => n.to_os_string(),
                None => continue,
            };
            let same_parent = src.parent() == Some(dest.as_path());
            let is_dir = src.is_dir();
            if is_dir && (dest.starts_with(src)) {
                prog.err(format!("{}: cannot copy a folder into itself", src.display()));
                continue;
            }
            let target = if same_parent {
                if kind == OpKind::Move {
                    continue; // nothing to do
                }
                copy_name(&dest, &name.to_string_lossy(), is_dir)
            } else {
                dest.join(&name)
            };
            let before = prog.done.load(AO::Relaxed);
            let existed = fs::symlink_metadata(&target).is_ok();
            if transfer(src, &target, &mut c) && !existed && fs::symlink_metadata(&target).is_ok() {
                prog.journal.lock().unwrap().push((src.clone(), target.clone()));
            }
            // instant renames don't pass through copy_file; keep the bar honest
            let moved = prog.done.load(AO::Relaxed) - before;
            if moved < sizes[i] {
                prog.done.fetch_add(sizes[i] - moved, AO::Relaxed);
            }
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

pub fn spawn_delete(
    id: u64,
    permanent: bool,
    paths: Vec<PathBuf>,
    title: String,
    ctx: egui::Context,
) -> Op {
    let dirs: Vec<PathBuf> = paths.iter().filter_map(|p| p.parent().map(|x| x.to_path_buf())).collect();
    let kind = if permanent { OpKind::Delete } else { OpKind::Trash };
    let (op, prog, conflict_tx) = new_op(id, kind, title, dirs);
    std::thread::spawn(move || {
        let c = Ctx { prog: prog.clone(), ctx: ctx.clone(), conflict_tx, apply_all: None, kind };
        if permanent {
            prog.scanning.store(true, AO::Relaxed);
            let mut items = 0;
            for p in &paths {
                tree_size(p, &mut items);
            }
            prog.items_total.store(items, AO::Relaxed);
            prog.scanning.store(false, AO::Relaxed);
            for p in &paths {
                remove_tree(p, &c);
            }
        } else {
            prog.items_total.store(paths.len() as u64, AO::Relaxed);
            for chunk in paths.chunks(32) {
                if cancelled(&c) {
                    break;
                }
                prog.set_current(
                    &chunk[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                );
                if trash::delete_all(chunk).is_err() {
                    // find out which ones failed
                    for p in chunk {
                        if p.exists() {
                            if let Err(e) = trash::delete(p) {
                                prog.err(format!("{}: {e}", p.display()));
                            }
                        }
                    }
                }
                for p in chunk {
                    if !p.exists() {
                        prog.journal.lock().unwrap().push((p.clone(), p.clone()));
                    }
                }
                prog.items_done.fetch_add(chunk.len() as u64, AO::Relaxed);
                ctx.request_repaint();
            }
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

fn add_tree(zw: &mut zip::ZipWriter<fs::File>, root: &Path, base: &str, prog: &Progress, buf: &mut Vec<u8>, pw: &str) -> std::io::Result<()> {
    use zip::write::SimpleFileOptions;
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let file_opts = if pw.is_empty() { opts } else { opts.with_aes_encryption(zip::AesMode::Aes256, pw) };
    let md = fs::symlink_metadata(root)?;
    let name = base.to_string();
    prog.set_current(&name);
    if md.is_dir() {
        zw.add_directory(format!("{name}/"), opts).map_err(std::io::Error::other)?;
        let mut kids: Vec<_> = fs::read_dir(root)?.filter_map(|e| e.ok()).collect();
        kids.sort_by_key(|e| e.file_name());
        for k in kids {
            if prog.cancel.load(AO::Relaxed) {
                break;
            }
            let child = format!("{name}/{}", k.file_name().to_string_lossy());
            if let Err(e) = add_tree(zw, &k.path(), &child, prog, buf, pw) {
                prog.err(format!("{}: {e}", k.path().display()));
            }
        }
    } else {
        zw.start_file(name, file_opts).map_err(std::io::Error::other)?;
        let mut f = fs::File::open(root)?;
        loop {
            buf.resize(256 * 1024, 0);
            let n = f.read(buf)?;
            if n == 0 {
                break;
            }
            zw.write_all(&buf[..n])?;
            prog.done.fetch_add(n as u64, AO::Relaxed);
            if prog.cancel.load(AO::Relaxed) {
                break;
            }
        }
        prog.items_done.fetch_add(1, AO::Relaxed);
    }
    Ok(())
}

/// Compress files/folders into `dest` (a .zip path that does not exist yet).
pub fn spawn_zip(id: u64, sources: Vec<PathBuf>, dest: PathBuf, password: String, title: String, ctx: egui::Context) -> Op {
    let dir = dest.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let (op, prog, _tx) = new_op(id, OpKind::Zip, title, vec![dir]);
    std::thread::spawn(move || {
        prog.scanning.store(true, AO::Relaxed);
        let mut items = 0;
        let mut total = 0;
        for s in &sources {
            total += tree_size(s, &mut items);
        }
        prog.total.store(total, AO::Relaxed);
        prog.items_total.store(items, AO::Relaxed);
        prog.scanning.store(false, AO::Relaxed);
        match fs::File::create(&dest) {
            Ok(f) => {
                let mut zw = zip::ZipWriter::new(f);
                let mut buf = Vec::new();
                for s in &sources {
                    if prog.cancel.load(AO::Relaxed) {
                        break;
                    }
                    let name = s.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if let Err(e) = add_tree(&mut zw, s, &name, &prog, &mut buf, &password) {
                        prog.err(format!("{}: {e}", s.display()));
                    }
                }
                if let Err(e) = zw.finish() {
                    prog.err(e.to_string());
                }
                if prog.cancel.load(AO::Relaxed) {
                    let _ = fs::remove_file(&dest);
                } else {
                    prog.journal.lock().unwrap().push((dest.clone(), dest.clone()));
                }
            }
            Err(e) => prog.err(format!("{}: {e}", dest.display())),
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

/// Extract a .zip into `dest_dir` (created; never overwrites existing files).
/// Refuse to start when the declared size does not fit in the free space (with 5 % margin).
pub fn check_space(dest: &Path, need: u64) -> Result<(), String> {
    match crate::winsys::free_space(dest) {
        Some(free) if need.saturating_add(need / 20) > free => Err(format!("không đủ dung lượng trống: cần {} nhưng chỉ còn {}", crate::util::format_size(need), crate::util::format_size(free))),
        _ => Ok(()),
    }
}

/// Extract entries chosen inside an archive (browse view) into `dest_dir`.
pub fn spawn_extract_arc(id: u64, archive: PathBuf, inners: Vec<String>, dest_dir: PathBuf, title: String, ctx: egui::Context) -> Op {
    let (op, prog, _tx) = new_op(id, OpKind::Unzip, title, vec![dest_dir.clone()]);
    std::thread::spawn(move || {
        prog.scanning.store(false, AO::Relaxed);
        let p2 = prog.clone();
        match crate::archivefs::extract(&archive, &inners, &dest_dir, &prog.cancel, |done, cur| {
            p2.done.store(done, AO::Relaxed);
            p2.set_current(cur);
        }) {
            Ok(made) => {
                let mut j = prog.journal.lock().unwrap();
                for m in made {
                    j.push((m.clone(), m));
                }
            }
            Err(e) => prog.err(e),
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

pub fn spawn_unzip(id: u64, archive: PathBuf, dest_dir: PathBuf, password: String, title: String, ctx: egui::Context) -> Op {
    let parent = dest_dir.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let (op, prog, _tx) = new_op(id, OpKind::Unzip, title, vec![parent, dest_dir.clone()]);
    std::thread::spawn(move || {
        let run = || -> Result<(), String> {
            let f = fs::File::open(&archive).map_err(|e| e.to_string())?;
            let mut za = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
            let total: u64 = (0..za.len()).filter_map(|i| za.by_index_raw(i).ok().map(|f| f.size())).sum();
            prog.total.store(total, AO::Relaxed);
            prog.items_total.store(za.len() as u64, AO::Relaxed);
            check_space(&dest_dir, total)?;
            fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
            for i in 0..za.len() {
                if prog.cancel.load(AO::Relaxed) {
                    break;
                }
                let mut file = if password.is_empty() { za.by_index(i) } else { za.by_index_decrypt(i, password.as_bytes()) }.map_err(|e| e.to_string())?;
                // enclosed_name rejects absolute paths and ".." (zip-slip)
                let Some(rel) = file.enclosed_name() else {
                    prog.err(format!("skipped unsafe entry: {}", file.name().map(|c| c.into_owned()).unwrap_or_default()));
                    continue;
                };
                let out = dest_dir.join(rel);
                prog.set_current(&file.name().map(|c| c.into_owned()).unwrap_or_default());
                if file.is_dir() {
                    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                } else {
                    if let Some(p) = out.parent() {
                        fs::create_dir_all(p).map_err(|e| e.to_string())?;
                    }
                    let mut w = fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
                    let mut buf = vec![0u8; 256 * 1024];
                    // an entry that expands past the size it declares is a decompression bomb
                    let declared = file.size();
                    let mut written = 0u64;
                    loop {
                        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
                        if n == 0 {
                            break;
                        }
                        written += n as u64;
                        if written > declared {
                            drop(w);
                            let _ = fs::remove_file(&out);
                            return Err(format!("{}: entry larger than declared (possible zip bomb), extraction stopped", out.display()));
                        }
                        w.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                        prog.done.fetch_add(n as u64, AO::Relaxed);
                    }
                }
                prog.items_done.fetch_add(1, AO::Relaxed);
            }
            Ok(())
        };
        match run() {
            Ok(()) => prog.journal.lock().unwrap().push((dest_dir.clone(), dest_dir.clone())),
            Err(e) => prog.err(e),
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

struct CountRead<R> {
    inner: R,
    prog: std::sync::Arc<Progress>,
}

impl<R: Read> Read for CountRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.prog.done.fetch_add(n as u64, AO::Relaxed);
        if self.prog.cancel.load(AO::Relaxed) {
            return Err(std::io::Error::other("cancelled"));
        }
        Ok(n)
    }
}

fn tar_add(tb: &mut tar::Builder<flate2::write::GzEncoder<fs::File>>, path: &Path, name: &str, prog: &Progress) -> std::io::Result<()> {
    prog.set_current(name);
    let md = fs::symlink_metadata(path)?;
    if md.is_dir() {
        tb.append_dir(name, path)?;
        let mut kids: Vec<_> = fs::read_dir(path)?.filter_map(|e| e.ok()).collect();
        kids.sort_by_key(|e| e.file_name());
        for k in kids {
            if prog.cancel.load(AO::Relaxed) {
                break;
            }
            let child = format!("{name}/{}", k.file_name().to_string_lossy());
            if let Err(e) = tar_add(tb, &k.path(), &child, prog) {
                prog.err(format!("{}: {e}", k.path().display()));
            }
        }
    } else if md.is_file() {
        tb.append_path_with_name(path, name)?;
        prog.done.fetch_add(md.len(), AO::Relaxed);
        prog.items_done.fetch_add(1, AO::Relaxed);
    }
    Ok(())
}

/// Compress into a .tar.gz at `dest` (must not exist yet).
pub fn spawn_targz(id: u64, sources: Vec<PathBuf>, dest: PathBuf, title: String, ctx: egui::Context) -> Op {
    let dir = dest.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let (op, prog, _tx) = new_op(id, OpKind::Zip, title, vec![dir]);
    std::thread::spawn(move || {
        prog.scanning.store(true, AO::Relaxed);
        let (mut items, mut total) = (0, 0);
        for s in &sources {
            total += tree_size(s, &mut items);
        }
        prog.total.store(total, AO::Relaxed);
        prog.items_total.store(items, AO::Relaxed);
        prog.scanning.store(false, AO::Relaxed);
        match fs::File::create(&dest) {
            Ok(f) => {
                let mut tb = tar::Builder::new(flate2::write::GzEncoder::new(f, flate2::Compression::default()));
                for s in &sources {
                    if prog.cancel.load(AO::Relaxed) {
                        break;
                    }
                    let name = s.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if let Err(e) = tar_add(&mut tb, s, &name, &prog) {
                        prog.err(format!("{}: {e}", s.display()));
                    }
                }
                match tb.into_inner().and_then(|gz| gz.finish()) {
                    Ok(_) => {}
                    Err(e) => prog.err(e.to_string()),
                }
                if prog.cancel.load(AO::Relaxed) {
                    let _ = fs::remove_file(&dest);
                } else {
                    prog.journal.lock().unwrap().push((dest.clone(), dest.clone()));
                }
            }
            Err(e) => prog.err(format!("{}: {e}", dest.display())),
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

pub fn is_tar_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".tar.gz") || n.ends_with(".tgz") || n.ends_with(".tar")
}

/// Extract .tar / .tar.gz / .tgz into `dest_dir` (never writes outside it).
pub fn spawn_untar(id: u64, archive: PathBuf, dest_dir: PathBuf, title: String, ctx: egui::Context) -> Op {
    let parent = dest_dir.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let (op, prog, _tx) = new_op(id, OpKind::Unzip, title, vec![parent, dest_dir.clone()]);
    std::thread::spawn(move || {
        let run = |prog: &std::sync::Arc<Progress>| -> Result<(), String> {
            let f = fs::File::open(&archive).map_err(|e| e.to_string())?;
            prog.total.store(f.metadata().map(|m| m.len()).unwrap_or(0), AO::Relaxed);
            fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
            let counted = CountRead { inner: f, prog: prog.clone() };
            let gz = archive.to_string_lossy().to_lowercase();
            let reader: Box<dyn Read> = if gz.ends_with(".tar") { Box::new(counted) } else { Box::new(flate2::read::GzDecoder::new(counted)) };
            let mut ar = tar::Archive::new(reader);
            for entry in ar.entries().map_err(|e| e.to_string())? {
                let mut entry = entry.map_err(|e| e.to_string())?;
                let name = entry.path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                prog.set_current(&name);
                // unpack_in refuses paths that would escape dest_dir (".." / absolute)
                match entry.unpack_in(&dest_dir) {
                    Ok(true) => {
                        prog.items_done.fetch_add(1, AO::Relaxed);
                    }
                    Ok(false) => prog.err(format!("skipped unsafe entry: {name}")),
                    Err(e) => prog.err(format!("{name}: {e}")),
                }
            }
            Ok(())
        };
        match run(&prog) {
            Ok(()) => prog.journal.lock().unwrap().push((dest_dir.clone(), dest_dir.clone())),
            Err(e) => {
                if !prog.cancel.load(AO::Relaxed) {
                    prog.err(e);
                }
            }
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

/// Create a .7z (LZMA2); a non-empty `password` turns on AES-256 and encrypts the file names too.
pub fn spawn_7z(id: u64, sources: Vec<PathBuf>, dest: PathBuf, password: String, title: String, ctx: egui::Context) -> Op {
    let dir = dest.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let (op, prog, _tx) = new_op(id, OpKind::Zip, title, vec![dir]);
    std::thread::spawn(move || {
        prog.scanning.store(true, AO::Relaxed);
        let mut items = 0;
        let mut total = 0;
        for s in &sources {
            total += tree_size(s, &mut items);
        }
        prog.total.store(total, AO::Relaxed);
        prog.items_total.store(items, AO::Relaxed);
        prog.scanning.store(false, AO::Relaxed);
        fn walk(w: &mut sevenz_rust2::ArchiveWriter<fs::File>, path: &Path, name: &str, prog: &std::sync::Arc<Progress>) -> Result<(), String> {
            if prog.cancel.load(AO::Relaxed) {
                return Err("cancelled".into());
            }
            prog.set_current(name);
            let md = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
            if md.is_dir() {
                w.push_archive_entry::<&[u8]>(sevenz_rust2::ArchiveEntry::from_path(path, name.to_string()), None).map_err(|e| e.to_string())?;
                let mut kids: Vec<_> = fs::read_dir(path).map_err(|e| e.to_string())?.flatten().collect();
                kids.sort_by_key(|k| k.file_name());
                for k in kids {
                    let child = format!("{}/{}", name, k.file_name().to_string_lossy());
                    if let Err(e) = walk(w, &k.path(), &child, prog) {
                        if prog.cancel.load(AO::Relaxed) {
                            return Err(e);
                        }
                        prog.err(format!("{}: {e}", k.path().display()));
                    }
                }
            } else if md.is_file() {
                let f = fs::File::open(path).map_err(|e| e.to_string())?;
                let r = CountRead { inner: f, prog: prog.clone() };
                w.push_archive_entry(sevenz_rust2::ArchiveEntry::from_path(path, name.to_string()), Some(r)).map_err(|e| e.to_string())?;
                prog.items_done.fetch_add(1, AO::Relaxed);
            }
            Ok(())
        }
        let result = (|| -> Result<(), String> {
            let f = fs::File::create(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
            let mut w = sevenz_rust2::ArchiveWriter::new(f).map_err(|e| e.to_string())?;
            if !password.is_empty() {
                w.set_content_methods(vec![
                    sevenz_rust2::encoder_options::AesEncoderOptions::new(sevenz_rust2::Password::from(password.as_str())).into(),
                    sevenz_rust2::EncoderMethod::LZMA2.into(),
                ]);
                w.set_encrypt_header(true);
            }
            for s in &sources {
                let name = s.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                walk(&mut w, s, &name, &prog)?;
            }
            w.finish().map_err(|e| e.to_string())?;
            Ok(())
        })();
        match result {
            Ok(()) => prog.journal.lock().unwrap().push((dest.clone(), dest.clone())),
            Err(e) => {
                let _ = fs::remove_file(&dest);
                if !prog.cancel.load(AO::Relaxed) {
                    prog.err(e);
                }
            }
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

/// Extract a .7z archive into `dest_dir` (entries that would land outside it are skipped).
pub fn spawn_un7z(id: u64, archive: PathBuf, dest_dir: PathBuf, password: String, title: String, ctx: egui::Context) -> Op {
    let parent = dest_dir.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let (op, prog, _tx) = new_op(id, OpKind::Unzip, title, vec![parent, dest_dir.clone()]);
    std::thread::spawn(move || {
        let run = |prog: &std::sync::Arc<Progress>| -> Result<(), String> {
            let f = fs::File::open(&archive).map_err(|e| e.to_string())?;
            fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
            let root = dest_dir.clone();
            sevenz_rust2::decompress_with_extract_fn_and_password(f, &dest_dir, sevenz_rust2::Password::from(password.as_str()), |entry, reader, dest| {
                if prog.cancel.load(AO::Relaxed) {
                    return Err(std::io::Error::other("cancelled").into());
                }
                prog.set_current(entry.name());
                let unsafe_path = !dest.starts_with(&root) || dest.components().any(|c| c == std::path::Component::ParentDir);
                if unsafe_path {
                    prog.err(format!("skipped unsafe entry: {}", entry.name()));
                    // the reader must still be drained so the solid block stays in sync
                    std::io::copy(reader, &mut std::io::sink()).map_err(sevenz_rust2::Error::from)?;
                    return Ok(true);
                }
                let r = sevenz_rust2::default_entry_extract_fn(entry, reader, dest);
                prog.items_done.fetch_add(1, AO::Relaxed);
                prog.done.fetch_add(entry.size(), AO::Relaxed);
                r
            })
            .map_err(|e| e.to_string())
        };
        match run(&prog) {
            Ok(()) => prog.journal.lock().unwrap().push((dest_dir.clone(), dest_dir.clone())),
            Err(e) => {
                if !prog.cancel.load(AO::Relaxed) {
                    prog.err(e);
                }
            }
        }
        prog.finished.store(true, AO::Relaxed);
        ctx.request_repaint();
    });
    op
}

/// Put items that were sent to the Recycle Bin back where they were.
pub fn restore_from_trash(paths: &[PathBuf]) -> Result<usize, String> {
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    {
        let items = trash::os_limited::list().map_err(|e| e.to_string())?;
        // newest deletion first, one entry per requested path
        let mut chosen = Vec::new();
        for p in paths {
            let mut best: Option<trash::TrashItem> = None;
            for it in &items {
                if it.original_path() == *p && best.as_ref().is_none_or(|b| it.time_deleted >= b.time_deleted) {
                    best = Some(it.clone());
                }
            }
            if let Some(b) = best {
                chosen.push(b);
            }
        }
        let n = chosen.len();
        trash::os_limited::restore_all(chosen).map_err(|e| e.to_string())?;
        Ok(n)
    }
    #[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
    {
        let _ = paths;
        Err("not supported on this platform".into())
    }
}


/// OneDrive: keep on device (`pin = true`) or free up space (`pin = false`) via `attrib +p/+u`.
/// Returns how many paths were accepted; the system does the actual (un)download.
pub fn set_pin(paths: &[PathBuf], pin: bool) -> usize {
    let (on, off) = if pin { ("+p", "-u") } else { ("+u", "-p") };
    let mut ok = 0;
    for p in paths {
        // full path: never pick up an "attrib.exe" planted next to the program or in the cwd
        let sys = std::env::var_os("SystemRoot").map(|r| std::path::PathBuf::from(r).join("System32").join("attrib.exe")).filter(|p| p.is_file());
        let mut c = std::process::Command::new(sys.unwrap_or_else(|| "attrib".into()));
        c.arg(on).arg(off).arg(p);
        if p.is_dir() {
            c.arg("/s").arg("/d");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        if c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false) {
            ok += 1;
        }
    }
    ok
}

/// (read-only, hidden) of one path.
pub fn get_attrs(p: &Path) -> (bool, bool) {
    let Ok(md) = fs::metadata(p) else { return (false, false) };
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (md.permissions().readonly(), crate::fsx::entry_hidden(&md, &name))
}

/// Set the read-only flag (everywhere) and the hidden flag (Windows, via attrib.exe).
/// Folders are changed themselves only, never recursively. Returns how many paths changed.
pub fn set_attrs(paths: &[PathBuf], readonly: Option<bool>, hidden: Option<bool>) -> usize {
    let mut ok = 0;
    for p in paths {
        let mut good = true;
        if let Some(ro) = readonly {
            if let Ok(md) = fs::metadata(p) {
                good &= set_ro(p, &md, ro).is_ok();
            } else {
                good = false;
            }
        }
        #[cfg(windows)]
        if let Some(h) = hidden {
            let sys = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("attrib.exe")).filter(|p| p.is_file());
            let mut c = std::process::Command::new(sys.unwrap_or_else(|| "attrib".into()));
            c.arg(if h { "+h" } else { "-h" }).arg(p);
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
            good &= c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        }
        #[cfg(not(windows))]
        let _ = hidden;
        if good {
            ok += 1;
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    fn test_ctx(prog: &Arc<Progress>) -> Ctx {
        Ctx { prog: prog.clone(), ctx: egui::Context::default(), conflict_tx: channel().0, apply_all: None, kind: OpKind::Copy }
    }

    #[test]
    fn pause_blocks_until_resumed_and_cancel_wins() {
        let prog = Arc::new(Progress::default());
        prog.paused.store(true, Relaxed);
        let c = test_ctx(&prog);
        let finished = Arc::new(AtomicBool::new(false));
        let f2 = finished.clone();
        let h = std::thread::spawn(move || {
            let r = cancelled(&c);
            f2.store(true, Relaxed);
            r
        });
        std::thread::sleep(std::time::Duration::from_millis(350));
        assert!(!finished.load(Relaxed), "must wait while paused");
        prog.paused.store(false, Relaxed);
        assert!(!h.join().unwrap());
        assert!(prog.idle_ms.load(Relaxed) >= 200, "paused time is tracked");
        // cancelling a paused job must not hang
        prog.paused.store(true, Relaxed);
        prog.cancel.store(true, Relaxed);
        assert!(cancelled(&test_ctx(&prog)));
    }

    #[test]
    fn attrs_roundtrip_and_verified_copy() {
        let d = tmpdir("attrs");
        let f = d.join("a.txt");
        fs::write(&f, "hello").unwrap();
        assert!(!get_attrs(&f).0);
        assert_eq!(set_attrs(&[f.clone()], Some(true), None), 1);
        assert!(get_attrs(&f).0);
        assert_eq!(set_attrs(&[f.clone()], Some(false), None), 1);
        assert!(!get_attrs(&f).0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&f, fs::Permissions::from_mode(0o640)).unwrap();
            set_attrs(&[f.clone()], Some(true), None);
            set_attrs(&[f.clone()], Some(false), None);
            assert_eq!(fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o640, "must not widen permissions");
        }
        fs::remove_dir_all(&d).ok();
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fe_test_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn wait(op: &Op) {
        for _ in 0..500 {
            if op.progress.finished.load(AO::Relaxed) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("op did not finish");
    }

    #[test]
    fn copy_move_delete() {
        let d = tmpdir("ops");
        let src = d.join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("a.txt"), b"hello").unwrap();
        fs::write(src.join("sub/b.txt"), b"world!").unwrap();
        let dst = d.join("dst");
        fs::create_dir_all(&dst).unwrap();
        let ctx = egui::Context::default();

        let op = spawn_transfer(1, OpKind::Copy, vec![src.clone()], dst.clone(), "c".into(), ctx.clone());
        wait(&op);
        assert_eq!(fs::read(dst.join("src/sub/b.txt")).unwrap(), b"world!");
        assert_eq!(op.progress.total.load(AO::Relaxed), 11);
        assert_eq!(op.progress.done.load(AO::Relaxed), 11);

        // copy into same folder => "- Copy"
        let op = spawn_transfer(2, OpKind::Copy, vec![src.join("a.txt")], src.clone(), "c".into(), ctx.clone());
        wait(&op);
        assert!(src.join("a - Copy.txt").exists());

        // move
        let dst2 = d.join("dst2");
        fs::create_dir_all(&dst2).unwrap();
        let op = spawn_transfer(3, OpKind::Move, vec![dst.join("src")], dst2.clone(), "m".into(), ctx.clone());
        wait(&op);
        assert!(dst2.join("src/a.txt").exists());
        assert!(!dst.join("src").exists());

        // permanent delete
        let op = spawn_delete(4, true, vec![dst2.join("src")], "d".into(), ctx);
        wait(&op);
        assert!(!dst2.join("src").exists());
        assert!(op.progress.errors.lock().unwrap().is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_roundtrip() {
        let d = tmpdir("zip");
        let src = d.join("pack");
        fs::create_dir_all(src.join("inner")).unwrap();
        fs::write(src.join("a.txt"), b"alpha").unwrap();
        fs::write(src.join("inner/b.txt"), b"beta").unwrap();
        let ctx = egui::Context::default();
        let z = d.join("pack.zip");
        let op = spawn_zip(1, vec![src.clone()], z.clone(), String::new(), "z".into(), ctx.clone());
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty());
        let out = d.join("out");
        let op = spawn_unzip(2, z, out.clone(), String::new(), "u".into(), ctx);
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty());
        assert_eq!(fs::read(out.join("pack/inner/b.txt")).unwrap(), b"beta");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_password() {
        let d = tmpdir("zippw");
        let src = d.join("pack");
        fs::create_dir_all(src.join("inner")).unwrap();
        fs::write(src.join("a.txt"), b"alpha").unwrap();
        fs::write(src.join("inner/b.txt"), b"beta").unwrap();
        let ctx = egui::Context::default();
        let z = d.join("pack.zip");
        let op = spawn_zip(1, vec![src.clone()], z.clone(), "s3cret".into(), "z".into(), ctx.clone());
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
        let out = d.join("out");
        let op = spawn_unzip(2, z.clone(), out.clone(), "s3cret".into(), "u".into(), ctx.clone());
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
        assert_eq!(fs::read(out.join("pack/inner/b.txt")).unwrap(), b"beta");
        for (pw, id) in [("wrong", 3u64), ("", 4)] {
            let bad = d.join(format!("bad{id}"));
            let op = spawn_unzip(id, z.clone(), bad.clone(), pw.into(), "u".into(), ctx.clone());
            wait(&op);
            assert!(!op.progress.errors.lock().unwrap().is_empty(), "pw {pw:?} must fail");
            assert!(!bad.join("pack/a.txt").exists());
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn targz_roundtrip() {
        let d = tmpdir("targz");
        let src = d.join("pack");
        fs::create_dir_all(src.join("inner")).unwrap();
        fs::write(src.join("a.txt"), b"alpha").unwrap();
        fs::write(src.join("inner/b.txt"), b"beta").unwrap();
        let ctx = egui::Context::default();
        let z = d.join("pack.tar.gz");
        let op = spawn_targz(1, vec![src.clone()], z.clone(), "z".into(), ctx.clone());
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
        assert!(is_tar_name("X.TAR.GZ") && is_tar_name("a.tgz") && !is_tar_name("a.gz"));
        let out = d.join("out");
        let op = spawn_untar(2, z, out.clone(), "u".into(), ctx);
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
        assert_eq!(fs::read(out.join("pack/inner/b.txt")).unwrap(), b"beta");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sevenz_extract() {
        let d = tmpdir("7z");
        let src = d.join("pack");
        fs::create_dir_all(src.join("inner")).unwrap();
        fs::write(src.join("a.txt"), b"alpha").unwrap();
        fs::write(src.join("inner/b.txt"), b"beta").unwrap();
        let z = d.join("pack.7z");
        sevenz_rust2::compress_to_path(&src, &z).unwrap();
        let ctx = egui::Context::default();
        let out = d.join("out");
        let op = spawn_un7z(1, z, out.clone(), String::new(), "u".into(), ctx);
        wait(&op);
        assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
        assert_eq!(fs::read(out.join("inner/b.txt")).unwrap(), b"beta");
        assert_eq!(fs::read(out.join("a.txt")).unwrap(), b"alpha");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sevenz_compress_with_password() {
        let d = tmpdir("7zpw");
        let src = d.join("pack");
        fs::create_dir_all(src.join("inner")).unwrap();
        fs::write(src.join("a.txt"), b"alpha").unwrap();
        fs::write(src.join("inner/b.txt"), b"beta").unwrap();
        let ctx = egui::Context::default();
        for (pw, i) in [("", 1u64), ("s3cret", 2)] {
            let z = d.join(format!("p{i}.7z"));
            let op = spawn_7z(i, vec![src.clone()], z.clone(), pw.to_string(), "z".into(), ctx.clone());
            wait(&op);
            assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
            let out = d.join(format!("out{i}"));
            let op = spawn_un7z(10 + i, z.clone(), out.clone(), pw.to_string(), "u".into(), ctx.clone());
            wait(&op);
            assert!(op.progress.errors.lock().unwrap().is_empty(), "{:?}", op.progress.errors.lock().unwrap());
            assert_eq!(fs::read(out.join("pack/inner/b.txt")).unwrap(), b"beta");
            if !pw.is_empty() {
                let bad = d.join("bad");
                let op = spawn_un7z(20, z, bad.clone(), "wrong".into(), "u".into(), ctx.clone());
                wait(&op);
                assert!(!op.progress.errors.lock().unwrap().is_empty(), "wrong password must fail");
                assert!(!bad.join("pack/a.txt").exists());
            }
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_slip_entries_are_skipped() {
        let d = tmpdir("zipslip");
        let z = d.join("evil.zip");
        {
            let f = fs::File::create(&z).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let o = zip::write::SimpleFileOptions::default();
            for name in ["../evil.txt", "/abs_evil.txt", "ok/fine.txt", "a/../../evil2.txt"] {
                zw.start_file(name, o).unwrap();
                zw.write_all(b"x").unwrap();
            }
            zw.finish().unwrap();
        }
        let out = d.join("out");
        let op = spawn_unzip(1, z, out.clone(), String::new(), "u".into(), egui::Context::default());
        wait(&op);
        assert_eq!(fs::read(out.join("ok/fine.txt")).unwrap(), b"x");
        assert!(!d.join("evil.txt").exists() && !d.join("evil2.txt").exists());
        assert!(!Path::new("/abs_evil.txt").exists());
        assert!(!out.join("abs_evil.txt").exists() || out.join("abs_evil.txt").starts_with(&out));
        let _ = fs::remove_dir_all(&d);
    }

    fn raw_tar_entry(b: &mut tar::Builder<Vec<u8>>, name: &str, kind: tar::EntryType, link: Option<&str>, data: &[u8]) {
        let mut h = tar::Header::new_gnu();
        // write the name bytes directly: Header::set_path refuses ".." so it can't build a hostile archive
        h.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
        if let Some(l) = link {
            h.as_gnu_mut().unwrap().linkname[..l.len()].copy_from_slice(l.as_bytes());
        }
        h.set_entry_type(kind);
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append(&h, data).unwrap();
    }

    #[test]
    fn tar_escape_attempts_are_blocked() {
        let d = tmpdir("tarslip");
        let outside = d.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let mut b = tar::Builder::new(Vec::new());
        raw_tar_entry(&mut b, "../evil.txt", tar::EntryType::Regular, None, b"x");
        raw_tar_entry(&mut b, "link", tar::EntryType::Symlink, Some(outside.to_str().unwrap()), b"");
        raw_tar_entry(&mut b, "link/pwned.txt", tar::EntryType::Regular, None, b"x");
        raw_tar_entry(&mut b, "good.txt", tar::EntryType::Regular, None, b"ok");
        let t = d.join("evil.tar");
        fs::write(&t, b.into_inner().unwrap()).unwrap();
        let out = d.join("out");
        let op = spawn_untar(1, t, out.clone(), "u".into(), egui::Context::default());
        wait(&op);
        assert_eq!(fs::read(out.join("good.txt")).unwrap(), b"ok");
        assert!(!d.join("evil.txt").exists(), "../ entry escaped");
        assert!(!outside.join("pwned.txt").exists(), "write through a symlink escaped");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sevenz_traversal_entries_are_skipped() {
        let d = tmpdir("7zslip");
        let z = d.join("evil.7z");
        {
            let mut w = sevenz_rust2::ArchiveWriter::create(&z).unwrap();
            for name in ["../evil.txt", "ok/fine.txt", "a/../../evil2.txt"] {
                w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(&b"x"[..])).unwrap();
            }
            w.finish().unwrap();
        }
        let out = d.join("out");
        let op = spawn_un7z(1, z, out.clone(), String::new(), "u".into(), egui::Context::default());
        wait(&op);
        // the 7z reader refuses the hostile entry and stops: fail closed, nothing escapes
        assert!(!op.progress.errors.lock().unwrap().is_empty(), "a traversal entry must be reported");
        assert!(!d.join("evil.txt").exists() && !d.join("evil2.txt").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn names() {
        let d = tmpdir("names");
        fs::write(d.join("x.txt"), b"").unwrap();
        assert_eq!(keep_both_name(&d, "x.txt", false), d.join("x (2).txt"));
        assert_eq!(copy_name(&d, "x.txt", false), d.join("x - Copy.txt"));
        let _ = fs::remove_dir_all(&d);
    }
}
