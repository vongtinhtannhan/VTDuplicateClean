//! File removal and export operations on marked files.

use crate::model::*;
use crate::{App, Settings};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Delete,
    Move,
    Copy,
    Rename,
    Shortcut,
    Symlink,
    HardLink,
}

impl Operation {
    pub fn label_key(self) -> &'static str {
        match self {
            Operation::Delete => "delete files",
            Operation::Move => "move files",
            Operation::Copy => "copy files",
            Operation::Rename => "rename files",
            Operation::Shortcut => "create shortcuts",
            Operation::Symlink => "create symbolic-links",
            Operation::HardLink => "create hard-links",
        }
    }

    pub fn stage_key(self) -> &'static str {
        match self {
            Operation::Delete => "stage deleting",
            Operation::Move => "stage moving",
            Operation::Copy => "stage copying",
            Operation::Rename => "stage renaming",
            Operation::Shortcut | Operation::Symlink | Operation::HardLink => "stage linking",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RemovalProgress {
    pub op: Operation,
    pub stage: &'static str,
    pub total: usize,
    pub done: usize,
    pub ok: usize,
    pub errors: usize,
    pub protected: usize,
    pub total_bytes: u64,
    pub processed_bytes: u64,
    pub ok_bytes: u64,
    pub current_path: String,
    pub files_per_sec: f64,
    pub bytes_per_sec: f64,
    pub eta_secs: Option<f64>,
    pub recent_errors: Vec<String>,
    pub finished: bool,
    pub cancelled: bool,
    pub outcome: Option<RemovalOutcome>,
}

#[derive(Clone, Debug)]
pub struct RemovalOutcome {
    pub op: Operation,
    pub removed: Vec<usize>,
    pub copied_ok: Vec<usize>,
    pub renamed: Vec<(usize, String, String, Option<FileStamp>)>,
    pub logs: Vec<String>,
    pub ok: usize,
    pub errors: usize,
    pub protected: usize,
    pub ok_bytes: u64,
    pub elapsed_secs: f64,
    pub cancelled: bool,
    pub recent_errors: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct RemovalSummary {
    pub op: Operation,
    pub ok: usize,
    pub errors: usize,
    pub protected: usize,
    pub ok_bytes: u64,
    pub elapsed_secs: f64,
    pub cancelled: bool,
    pub message: String,
    pub recent_errors: Vec<String>,
}

pub struct RemovalJob {
    pub progress: Arc<Mutex<RemovalProgress>>,
    pub cancel: Arc<AtomicBool>,
    pub started: Instant,
}

impl RemovalJob {
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }
}

pub fn open_path(p: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(p).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

pub fn show_in_explorer(p: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p)).spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = Path::new(p).parent() {
            open_path(parent);
        }
    }
}

pub fn open_recycle_bin() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg("shell:RecycleBinFolder").spawn();
    }
}

fn is_protected_system(path: &str) -> bool {
    crate::scan::is_system_folder(Path::new(path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default().as_str())
}

fn remove_empty_parents(path: &Path, protected_roots: &[PathBuf], protect_system: bool) {
    let mut cur = path.parent().map(|p| p.to_path_buf());
    while let Some(dir) = cur {
        if inside_protected_root(&dir, protected_roots) || (protect_system && is_protected_system(&dir.to_string_lossy())) {
            break;
        }
        match std::fs::read_dir(&dir) {
            Ok(mut rd) => {
                if rd.next().is_some() || std::fs::remove_dir(&dir).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
        cur = dir.parent().map(|p| p.to_path_buf());
    }
}

fn safe_segment(s: &str, fallback: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() { fallback.to_string() } else { trimmed.to_string() }
}

fn dest_for(s: &Settings, f: &FileItem) -> PathBuf {
    let base = PathBuf::from(&s.move_dest);
    match s.move_mode {
        0 => base.join(&f.name),
        2 => {
            let pre_norm = s.move_prefix.trim_end_matches(['\\', '/']).replace('/', "\\");
            let folder_norm = f.folder.replace('/', "\\");
            let p_parts: Vec<&str> = pre_norm.split('\\').filter(|x| !x.is_empty()).collect();
            let f_parts: Vec<&str> = folder_norm.split('\\').filter(|x| !x.is_empty()).collect();
            let rel = if !p_parts.is_empty()
                && f_parts.len() >= p_parts.len()
                && f_parts[..p_parts.len()].iter().zip(&p_parts).all(|(a, b)| a.to_lowercase() == b.to_lowercase())
            {
                f_parts[p_parts.len()..].join("\\")
            } else {
                strip_drive(&f.folder)
            };
            base.join(rel.trim_start_matches(['\\', '/'])).join(&f.name)
        }
        3 => {
            let dt = chrono::DateTime::from_timestamp(f.modified, 0).map(|d| d.with_timezone(&chrono::Local));
            let year = dt.map(|d| d.format("%Y").to_string()).unwrap_or_else(|| s.move_default.clone());
            let month = dt.map(|d| d.format("%m").to_string()).unwrap_or_else(|| s.move_default.clone());
            let day = dt.map(|d| d.format("%d").to_string()).unwrap_or_else(|| s.move_default.clone());
            let ext = safe_segment(&f.ext, &s.move_default);
            let artist = safe_segment(&f.artist, &s.move_default);
            let album = safe_segment(&f.album, &s.move_default);
            let grp = f.group.to_string();
            let mut out = String::new();
            let mut rest = s.move_template.as_str();
            while !rest.is_empty() {
                let mut matched = false;
                for (tok, val) in [
                    ("{Year}", year.as_str()),
                    ("{Month}", month.as_str()),
                    ("{Day}", day.as_str()),
                    ("{Ext}", ext.as_str()),
                    ("{Artist}", artist.as_str()),
                    ("{Album}", album.as_str()),
                    ("{Group}", grp.as_str()),
                ] {
                    if let Some(after) = rest.strip_prefix(tok) {
                        out.push_str(val);
                        rest = after;
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    let ch = rest.chars().next().unwrap();
                    out.push(ch);
                    rest = &rest[ch.len_utf8()..];
                }
            }
            base.join(out).join(&f.name)
        }
        _ => base.join(strip_drive(&f.folder).trim_start_matches(['\\', '/'])).join(&f.name),
    }
}

fn strip_drive(folder: &str) -> String {
    let d = crate::scan::drive_of(folder);
    let rest = &folder[d.len().min(folder.len())..];
    let letter = d.trim_end_matches(':').trim_start_matches('\\').replace('\\', "_");
    format!("{}\\{}", letter, rest.trim_start_matches('\\'))
}

/// Check a move/copy for name clashes before running it.
pub fn check_clashes(app: &App) -> (usize, usize) {
    let Some(r) = &app.result else { return (0, 0) };
    let mut seen: HashMap<PathBuf, usize> = HashMap::new();
    let mut existing = 0;
    for f in r.dupes.iter().filter(|f| f.marked) {
        let d = dest_for(&app.saved.settings, f);
        if d.exists() {
            existing += 1;
        }
        *seen.entry(d).or_insert(0) += 1;
    }
    let new = seen.values().filter(|n| **n > 1).map(|n| n - 1).sum();
    (existing, new)
}

fn stamp_valid(file: &FileItem) -> bool {
    let Some(stamp) = &file.stamp else {
        return false;
    };
    if file.verification_hash.is_none() {
        return false;
    }
    FileStamp::read(Path::new(&file.path)).as_ref() == Some(stamp)
}

fn current_file(file: &FileItem) -> bool {
    let (Some(stamp), Some(expected)) = (&file.stamp, &file.verification_hash) else {
        return false;
    };
    let path = Path::new(&file.path);
    if FileStamp::read(path).as_ref() != Some(stamp) {
        return false;
    }
    let cancel = AtomicBool::new(false);
    crate::hashing::hash_file(path, HashType::Sha256, None, &cancel).as_ref() == Some(expected)
        && FileStamp::read(path).as_ref() == Some(stamp)
}

fn inside_protected_root(path: &Path, roots: &[PathBuf]) -> bool {
    if roots.is_empty() {
        return false;
    }
    std::fs::canonicalize(path).is_ok_and(|path| {
        let path = path.to_string_lossy().to_lowercase();
        roots.iter().any(|root| {
            let root = root.to_string_lossy().to_lowercase();
            let root = root.trim_end_matches(['\\', '/']);
            path == root || path.strip_prefix(root).is_some_and(|suffix| suffix.starts_with(['\\', '/']))
        })
    })
}

fn same_drive(a: &Path, b: &Path) -> bool {
    let da = crate::scan::drive_of(&a.to_string_lossy()).to_lowercase();
    let db = crate::scan::drive_of(&b.to_string_lossy()).to_lowercase();
    !da.is_empty() && da == db
}

/// Publish a complete copy before removing the source of a move.
/// Uses an instant same-drive `fs::rename` fast path when moving to a non-existing target
/// on the same volume, falling back to staged copy + fsync + SHA-256 verification otherwise.
fn copy_to_destination(file: &FileItem, destination: &Path, overwrite: bool, remove_source: bool) -> std::io::Result<()> {
    let source = Path::new(&file.path);
    if std::fs::canonicalize(destination).ok().is_some_and(|path| {
        std::fs::canonicalize(source).is_ok_and(|source| source == path)
    }) {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    let parent = destination.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(parent)?;
    if remove_source && !destination.exists() && same_drive(source, destination) {
        if FileStamp::read(source) != file.stamp {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        if std::fs::rename(source, destination).is_ok() {
            return Ok(());
        }
    }
    let staged = tempfile::NamedTempFile::new_in(parent)?;
    std::fs::copy(source, staged.path())?;
    staged.as_file().sync_all()?;
    let cancel = AtomicBool::new(false);
    let copied_hash = crate::hashing::hash_file(staged.path(), HashType::Sha256, None, &cancel);
    if copied_hash.is_none() || copied_hash != file.verification_hash
        || FileStamp::read(source) != file.stamp
    {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    if overwrite {
        staged.persist(destination)?;
    } else {
        staged.persist_noclobber(destination)?;
    }
    if remove_source {
        if FileStamp::read(source) != file.stamp {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        std::fs::remove_file(source)?;
    }
    Ok(())
}

fn link_target<'a>(group_targets: &'a HashMap<u32, Vec<FileItem>>, f: &FileItem, cancel: &AtomicBool) -> Option<&'a FileItem> {
    let candidates = group_targets.get(&f.group)?;
    candidates.iter().find(|other| {
        !cancel.load(Ordering::Relaxed)
            && other.path != f.path
            && current_file(other)
            && crate::hashing::files_equal(Path::new(&f.path), Path::new(&other.path), cancel)
    })
}

/// Windows denies other writers and renames/deletes for the lifetime of this handle.
#[cfg(windows)]
fn lock_verified_keeper(keeper: &FileItem, cancel: &AtomicBool) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let expected = keeper.verification_hash.as_ref()?;
    let stamp = keeper.stamp.as_ref()?;
    let mut handle = std::fs::OpenOptions::new()
        .read(true).share_mode(FILE_SHARE_READ).open(&keeper.path).ok()?;
    if FileStamp::from_metadata(&handle.metadata().ok()?).as_ref() != Some(stamp) || !stamp_valid(keeper) {
        return None;
    }
    let digest = crate::hashing::hash_open_file(&mut handle, HashType::Sha256, None,
        crate::hashing::CancelPause::cancel_only(cancel))?;
    (digest == *expected).then_some(handle)
}

#[derive(Default)]
struct KeeperBatch {
    #[cfg(windows)]
    handles: HashMap<u32, (String, std::fs::File)>,
}

impl KeeperBatch {
    fn has_keeper(&mut self, marked: &FileItem, candidates: &[FileItem], cancel: &AtomicBool) -> bool {
        #[cfg(windows)]
        {
            if let Some((path, _handle)) = self.handles.get(&marked.group) {
                return *path != marked.path;
            }
            for keeper in candidates.iter().filter(|f| f.path != marked.path) {
                if let Some(handle) = lock_verified_keeper(keeper, cancel) {
                    self.handles.insert(marked.group, (keeper.path.clone(), handle));
                    return true;
                }
            }
            false
        }
        #[cfg(not(windows))]
        {
            !cancel.load(Ordering::Relaxed) && candidates.iter().any(|k| k.path != marked.path && current_file(k))
        }
    }
}

struct WorkerCtx {
    op: Operation,
    settings: Settings,
    marked: Vec<(usize, FileItem)>,
    group_targets: HashMap<u32, Vec<FileItem>>,
    protected_roots: Vec<PathBuf>,
    progress: Arc<Mutex<RemovalProgress>>,
    cancel: Arc<AtomicBool>,
    ctx: eframe::egui::Context,
    started: Instant,
    last_repaint: Instant,
    ok: usize,
    errors: usize,
    protected: usize,
    done: usize,
    processed_bytes: u64,
    ok_bytes: u64,
    removed: Vec<usize>,
    copied_ok: Vec<usize>,
    renamed: Vec<(usize, String, String, Option<FileStamp>)>,
    logs: Vec<String>,
    recent_errors: Vec<String>,
    empty_dirs: HashSet<PathBuf>,
    operation_label: String,
    cancelled: bool,
}

impl WorkerCtx {
    fn tr(&self, key: &str) -> String {
        crate::i18n::tr(&self.settings.lang, key)
    }

    fn push_error(&mut self, msg: String) {
        self.logs.push(msg.clone());
        if self.recent_errors.len() >= 6 {
            self.recent_errors.remove(0);
        }
        self.recent_errors.push(msg);
    }

    fn is_protected(&self, f: &FileItem) -> bool {
        let p = Path::new(&f.path);
        f.protected
            || inside_protected_root(p, &self.protected_roots)
            || (self.settings.protect_system && is_protected_system(&f.path))
    }

    fn destination_protected(&self, destination: &Path) -> bool {
        // A new destination can have several missing components. Its existing
        // ancestors still identify the protected root, including through junctions.
        destination.ancestors().any(|path| {
            inside_protected_root(path, &self.protected_roots)
                || (self.settings.protect_system && crate::scan::is_system_folder(&path.to_string_lossy()))
        })
    }

    fn queue_empty_parent(&mut self, path: &Path) {
        if self.settings.remove_empty && matches!(self.op, Operation::Delete | Operation::Move) {
            if let Some(parent) = path.parent() {
                self.empty_dirs.insert(parent.to_path_buf());
            }
        }
    }

    fn sync_progress(&mut self, stage: &'static str, current_path: String, force: bool) {
        if !force && self.last_repaint.elapsed() < Duration::from_millis(33) {
            return;
        }
        let elapsed = self.started.elapsed().as_secs_f64().max(0.001);
        let files_per_sec = self.done as f64 / elapsed;
        let bytes_per_sec = self.processed_bytes as f64 / elapsed;
        let mut g = self.progress.lock().unwrap();
        let remaining = g.total.saturating_sub(self.done);
        let eta_secs = if self.done > 0 && remaining > 0 && files_per_sec > 0.01 {
            Some(remaining as f64 / files_per_sec)
        } else {
            None
        };
        g.stage = stage;
        g.done = self.done;
        g.ok = self.ok;
        g.errors = self.errors;
        g.protected = self.protected;
        g.processed_bytes = self.processed_bytes;
        g.ok_bytes = self.ok_bytes;
        g.current_path = current_path;
        g.files_per_sec = files_per_sec;
        g.bytes_per_sec = bytes_per_sec;
        g.eta_secs = eta_secs;
        g.recent_errors = self.recent_errors.clone();
        drop(g);
        self.last_repaint = Instant::now();
        self.ctx.request_repaint();
    }

    fn validate_item(&mut self, f: &FileItem, keepers: &mut KeeperBatch) -> Option<bool> {
        if f.is_virtual {
            self.errors += 1;
            self.done += 1;
            self.processed_bytes += f.size;
            let msg = self.tr("virtual file skipped").replace("{path}", &f.path);
            self.push_error(msg);
            return Some(false);
        }
        if self.is_protected(f) {
            self.protected += 1;
            self.done += 1;
            self.processed_bytes += f.size;
            return Some(false);
        }
        if matches!(self.op, Operation::Move | Operation::Copy)
            && self.destination_protected(&dest_for(&self.settings, f))
        {
            self.protected += 1;
            self.done += 1;
            self.processed_bytes += f.size;
            return Some(false);
        }
        if self.op == Operation::Delete && !keepers.has_keeper(
            f, self.group_targets.get(&f.group).map(Vec::as_slice).unwrap_or_default(), &self.cancel,
        ) {
            self.errors += 1;
            self.done += 1;
            self.processed_bytes += f.size;
            self.push_error(self.tr("no unchanged keeper").replace("{path}", &f.path));
            return if self.settings.skip_problems { Some(false) } else { None };
        }
        let valid = match self.op {
            Operation::Delete | Operation::Rename | Operation::Move | Operation::Copy => stamp_valid(f),
            Operation::Shortcut | Operation::Symlink | Operation::HardLink => current_file(f),
        };
        if !valid {
            self.errors += 1;
            self.done += 1;
            self.processed_bytes += f.size;
            let msg = self.tr("file changed since scan").replace("{path}", &f.path);
            self.push_error(msg);
            return if self.settings.skip_problems { Some(false) } else { None };
        }
        Some(true)
    }

    fn record_single_result(&mut self, i: usize, f: &FileItem, res: Result<bool, String>) -> bool {
        self.done += 1;
        self.processed_bytes += f.size;
        match res {
            Ok(gone) => {
                self.ok += 1;
                self.ok_bytes += f.size;
                self.logs.push(self.tr("operation completed").replace("{operation}", &self.operation_label).replace("{path}", &f.path));
                if self.op == Operation::Copy {
                    self.copied_ok.push(i);
                }
                if gone {
                    self.removed.push(i);
                    self.queue_empty_parent(Path::new(&f.path));
                }
                true
            }
            Err(e) => {
                self.errors += 1;
                let msg = self.tr("operation failed").replace("{operation}", &self.operation_label).replace("{error}", &e).replace("{path}", &f.path);
                self.push_error(msg);
                self.settings.skip_problems
            }
        }
    }

    fn run_single(&mut self, i: usize, f: &FileItem) -> Result<bool, String> {
        let p = Path::new(&f.path);
        match self.op {
            Operation::Delete => {
                let r = if self.settings.recycle {
                    trash::delete(p).map_err(|e| e.to_string())
                } else {
                    std::fs::remove_file(p).map_err(|e| e.to_string())
                };
                r.map(|_| true)
            }
            Operation::Move | Operation::Copy => {
                let d = dest_for(&self.settings, f);
                if d.exists() && !self.settings.overwrite {
                    Err(self.tr("target exists").replace("{path}", &d.to_string_lossy()))
                } else {
                    copy_to_destination(f, &d, self.settings.overwrite, self.op == Operation::Move)
                        .map(|_| self.op == Operation::Move)
                        .map_err(|e| e.to_string())
                }
            }
            Operation::Rename => {
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let ext = p.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
                let fill = |t: &str| t.replace("{group}", &f.group.to_string()).replace("{hash}", &f.hash.chars().take(8).collect::<String>());
                let new_name = format!("{}{}{}{}", fill(&self.settings.rename_prefix), stem, fill(&self.settings.rename_suffix), ext);
                let d = p.with_file_name(&new_name);
                if d.exists() {
                    Err(self.tr("target exists").replace("{path}", &d.to_string_lossy()))
                } else {
                    std::fs::rename(p, &d)
                        .map(|_| {
                            self.renamed.push((i, d.to_string_lossy().to_string(), new_name, FileStamp::read(&d)));
                            false
                        })
                        .map_err(|e| e.to_string())
                }
            }
            Operation::Shortcut | Operation::Symlink | Operation::HardLink => match link_target(&self.group_targets, f, &self.cancel) {
                None => Err(self.tr("no link target")),
                Some(target) => {
                    let target = target.path.clone();
                    let made: Result<(), String> = (|| {
                        let parent = p.parent().ok_or_else(|| self.tr("error"))?;
                        let backup = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
                        let tmp = backup.path().join("original");
                        std::fs::rename(p, &tmp).map_err(|e| e.to_string())?;
                        let r = match self.op {
                            Operation::HardLink => std::fs::hard_link(&target, p).map_err(|e| e.to_string()),
                            Operation::Symlink => {
                                let t = if self.settings.relative_link { relative(&target, p) } else { PathBuf::from(&target) };
                                #[cfg(windows)]
                                {
                                    std::os::windows::fs::symlink_file(&t, p).map_err(|e| e.to_string())
                                }
                                #[cfg(not(windows))]
                                {
                                    std::os::unix::fs::symlink(&t, p).map_err(|e| e.to_string())
                                }
                            }
                            _ => {
                                let lnk = PathBuf::from(format!("{}.lnk", f.path));
                                (|| {
                                    let staged = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
                                    mslnk::ShellLink::new(&target)
                                        .and_then(|l| l.create_lnk(staged.path()))
                                        .map_err(|e| e.to_string())?;
                                    staged.persist_noclobber(lnk).map_err(|e| e.to_string())?;
                                    Ok(())
                                })()
                            }
                        };
                        match r {
                            Ok(_) => {
                                let _ = std::fs::remove_file(&tmp);
                                Ok(())
                            }
                            Err(e) => {
                                if std::fs::symlink_metadata(p).is_ok() || std::fs::rename(&tmp, p).is_err() {
                                    let recovery = backup.keep().join("original");
                                    return Err(self.tr("link recovery path")
                                        .replace("{path}", &recovery.to_string_lossy())
                                        .replace("{error}", &e));
                                }
                                Err(e)
                            }
                        }
                    })();
                    made.map(|_| true)
                }
            },
        }
    }

    fn run_batch_recycle(&mut self) {
        let marked = std::mem::take(&mut self.marked);
        let total = marked.len();
        let chunk_size = if total <= 64 { 8 } else if total <= 512 { 32 } else { 64 };
        let stage = self.op.stage_key();

        for chunk in marked.chunks(chunk_size) {
            if self.cancel.load(Ordering::Relaxed) {
                self.cancelled = true;
                break;
            }
            let mut keepers = KeeperBatch::default();
            let mut valid: Vec<(usize, FileItem)> = Vec::with_capacity(chunk.len());
            let mut stop = false;
            for (i, f) in chunk {
                if self.cancel.load(Ordering::Relaxed) {
                    self.cancelled = true;
                    stop = true;
                    break;
                }
                match self.validate_item(f, &mut keepers) {
                    Some(true) => valid.push((*i, f.clone())),
                    Some(false) => {}
                    None => {
                        stop = true;
                        break;
                    }
                }
            }
            if self.cancel.load(Ordering::Relaxed) {
                self.cancelled = true;
                break;
            }
            if !valid.is_empty() {
                self.sync_progress(stage, valid[0].1.path.clone(), false);
                let paths: Vec<&Path> = valid.iter().map(|(_, f)| Path::new(&f.path)).collect();
                match trash::delete_all(paths) {
                    Ok(()) => {
                        for (i, f) in &valid {
                            self.done += 1;
                            self.ok += 1;
                            self.processed_bytes += f.size;
                            self.ok_bytes += f.size;
                            self.removed.push(*i);
                            self.queue_empty_parent(Path::new(&f.path));
                            self.logs.push(self.tr("operation completed").replace("{operation}", &self.operation_label).replace("{path}", &f.path));
                        }
                    }
                    Err(_) => {
                        for (i, f) in &valid {
                            if self.cancel.load(Ordering::Relaxed) {
                                self.cancelled = true;
                                stop = true;
                                break;
                            }
                            self.sync_progress(stage, f.path.clone(), false);
                            match self.validate_item(f, &mut keepers) {
                                Some(true) => {}
                                Some(false) => continue,
                                None => {
                                    stop = true;
                                    break;
                                }
                            }
                            let r = trash::delete(Path::new(&f.path)).map(|_| true).map_err(|e| e.to_string());
                            if !self.record_single_result(*i, f, r) {
                                stop = true;
                                break;
                            }
                        }
                    }
                }
            }
            let last_path = valid.last().map(|(_, f)| f.path.clone()).unwrap_or_default();
            self.sync_progress(stage, last_path, true);
            if stop || self.cancelled {
                break;
            }
        }
    }

    fn run_sequential(&mut self) {
        let marked = std::mem::take(&mut self.marked);
        let stage = self.op.stage_key();
        let mut keepers = KeeperBatch::default();
        for (offset, (i, f)) in marked.into_iter().enumerate() {
            // Bound both the number of handles and how long other apps wait to edit keepers.
            if offset > 0 && offset % 64 == 0 {
                keepers = KeeperBatch::default();
            }
            if self.cancel.load(Ordering::Relaxed) {
                self.cancelled = true;
                break;
            }
            match self.validate_item(&f, &mut keepers) {
                Some(true) => {
                    self.sync_progress(stage, f.path.clone(), false);
                    let res = self.run_single(i, &f);
                    let cont = self.record_single_result(i, &f, res);
                    self.sync_progress(stage, f.path.clone(), false);
                    if !cont {
                        break;
                    }
                }
                Some(false) => {
                    self.sync_progress(stage, f.path.clone(), false);
                }
                None => break,
            }
        }
    }

    fn finish(mut self) {
        if !self.empty_dirs.is_empty() {
            self.sync_progress("removing empty folders", String::new(), true);
            let mut dirs: Vec<PathBuf> = self.empty_dirs.drain().collect();
            dirs.sort_by_key(|d| std::cmp::Reverse(d.as_os_str().len()));
            for dir in dirs {
                if self.cancel.load(Ordering::Relaxed) {
                    self.cancelled = true;
                    break;
                }
                // `remove_empty_parents` expects a file path whose parent is cleaned upward.
                let sentinel = dir.join("_");
                remove_empty_parents(&sentinel, &self.protected_roots, self.settings.protect_system);
            }
        }
        let elapsed_secs = self.started.elapsed().as_secs_f64();
        self.sync_progress(self.op.stage_key(), String::new(), true);
        let outcome = RemovalOutcome {
            op: self.op,
            removed: self.removed,
            copied_ok: self.copied_ok,
            renamed: self.renamed,
            logs: self.logs,
            ok: self.ok,
            errors: self.errors,
            protected: self.protected,
            ok_bytes: self.ok_bytes,
            elapsed_secs,
            cancelled: self.cancelled,
            recent_errors: self.recent_errors,
        };
        let mut g = self.progress.lock().unwrap();
        g.cancelled = self.cancelled;
        g.outcome = Some(outcome);
        g.finished = true;
        drop(g);
        self.ctx.request_repaint();
    }
}

pub fn start_job(app: &App, op: Operation, ctx: eframe::egui::Context) -> Option<RemovalJob> {
    let result = app.result.as_ref()?;
    let settings = app.saved.settings.clone();
    let marked: Vec<(usize, FileItem)> = result
        .dupes
        .iter()
        .enumerate()
        .filter(|(_, f)| f.marked)
        .map(|(i, f)| (i, f.clone()))
        .collect();
    let total = marked.len();
    let total_bytes: u64 = marked.iter().map(|(_, f)| f.size).sum();

    let mut group_targets: HashMap<u32, Vec<FileItem>> = HashMap::new();
    if matches!(op, Operation::Delete | Operation::Shortcut | Operation::Symlink | Operation::HardLink) {
        let marked_groups: HashSet<u32> = marked.iter().map(|(_, f)| f.group).collect();
        for f in &result.dupes {
            if !f.marked && !f.is_virtual && marked_groups.contains(&f.group) {
                group_targets.entry(f.group).or_default().push(f.clone());
            }
        }
    }

    let protected_roots: Vec<PathBuf> = app
        .saved
        .folders
        .iter()
        .filter(|folder| folder.protected)
        .filter_map(|folder| std::fs::canonicalize(&folder.path).ok())
        .collect();

    let progress = Arc::new(Mutex::new(RemovalProgress {
        op,
        stage: op.stage_key(),
        total,
        done: 0,
        ok: 0,
        errors: 0,
        protected: 0,
        total_bytes,
        processed_bytes: 0,
        ok_bytes: 0,
        current_path: String::new(),
        files_per_sec: 0.0,
        bytes_per_sec: 0.0,
        eta_secs: None,
        recent_errors: Vec::new(),
        finished: false,
        cancelled: false,
        outcome: None,
    }));
    let cancel = Arc::new(AtomicBool::new(false));
    let started = Instant::now();
    let operation_label = crate::i18n::tr(&settings.lang, op.label_key());

    let p_c = progress.clone();
    let c_c = cancel.clone();
    std::thread::spawn(move || {
        let mut worker = WorkerCtx {
            op,
            settings,
            marked,
            group_targets,
            protected_roots,
            progress: p_c,
            cancel: c_c,
            ctx,
            started,
            last_repaint: started,
            ok: 0,
            errors: 0,
            protected: 0,
            done: 0,
            processed_bytes: 0,
            ok_bytes: 0,
            removed: Vec::new(),
            copied_ok: Vec::new(),
            renamed: Vec::new(),
            logs: Vec::new(),
            recent_errors: Vec::new(),
            empty_dirs: HashSet::new(),
            operation_label,
            cancelled: false,
        };
        if worker.op == Operation::Delete && worker.settings.recycle {
            worker.run_batch_recycle();
        } else {
            worker.run_sequential();
        }
        worker.finish();
    });

    Some(RemovalJob { progress, cancel, started })
}

pub fn apply_outcome(app: &mut App, outcome: RemovalOutcome) -> RemovalSummary {
    if let Some(mut result) = app.result.take() {
        for (i, new_path, new_name, stamp) in outcome.renamed {
            if let Some(f) = result.dupes.get_mut(i) {
                f.path = new_path;
                f.name = new_name;
                f.marked = false;
                f.stamp = stamp;
            }
        }
        if outcome.op == Operation::Copy {
            for i in outcome.copied_ok {
                if let Some(f) = result.dupes.get_mut(i) {
                    f.marked = false;
                }
            }
        }
        let removed_set: HashSet<usize> = outcome.removed.into_iter().collect();
        if !removed_set.is_empty() {
            let mut idx = 0;
            result.dupes.retain(|_| {
                let keep = !removed_set.contains(&idx);
                idx += 1;
                keep
            });
        }
        if app.saved.settings.auto_hide_single {
            let mut counts: HashMap<u32, usize> = HashMap::new();
            for f in &result.dupes {
                *counts.entry(f.group).or_insert(0) += 1;
            }
            result.dupes.retain(|f| counts.get(&f.group).copied().unwrap_or(0) > 1);
        }
        let remaining_folders: HashSet<String> = result.dupes.iter().map(|f| f.folder.to_lowercase()).collect();
        for fg in &mut result.folders {
            fg.folders.retain(|df| remaining_folders.contains(&df.path.to_lowercase()));
        }
        result.folders.retain(|fg| fg.folders.len() > 1);
        let remaining_groups: HashSet<u32> = result.dupes.iter().map(|f| f.group).collect();
        result.group_count = remaining_groups.len() as u32;
        app.result = Some(result);
    }
    app.undo.clear();
    app.dup_view.order_dirty = true;
    app.dup_view.selected.clear();
    app.log_batch(&outcome.logs);

    let key = match outcome.op {
        Operation::Delete => "n files have been deleted",
        Operation::Move => "n files moved",
        Operation::Copy => "n files copied",
        Operation::Rename => "n files renamed",
        _ => "n files linked",
    };
    let mut msg = app.t(key).replace("{n}", &outcome.ok.to_string());
    if outcome.cancelled {
        msg += &format!(" ({})", app.t("operation cancelled"));
    }
    if outcome.errors > 0 {
        msg += "\n";
        msg += &app.t("n files could not be processed").replace("{n}", &outcome.errors.to_string());
    }
    if outcome.protected > 0 {
        msg += "\n";
        msg += &app.t("n files not processed protected").replace("{n}", &outcome.protected.to_string());
    }
    RemovalSummary {
        op: outcome.op,
        ok: outcome.ok,
        errors: outcome.errors,
        protected: outcome.protected,
        ok_bytes: outcome.ok_bytes,
        elapsed_secs: outcome.elapsed_secs,
        cancelled: outcome.cancelled,
        message: msg,
        recent_errors: outcome.recent_errors,
    }
}

fn relative(target: &str, link: &Path) -> PathBuf {
    let t = PathBuf::from(target);
    let base = link.parent().unwrap_or(Path::new(""));
    let tc: Vec<_> = t.components().collect();
    let bc: Vec<_> = base.components().collect();
    let mut i = 0;
    while i < tc.len() && i < bc.len() && tc[i] == bc[i] {
        i += 1;
    }
    if i == 0 {
        return t;
    }
    let mut out = PathBuf::new();
    for _ in i..bc.len() {
        out.push("..");
    }
    for c in &tc[i..] {
        out.push(c.as_os_str());
    }
    out
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub const CSV_HEADER: &str = "Group,File Name,Folder,Size,Created,Modified,Marked,Hash,Width,Height,Duration,Title,Artist,Album";

pub fn files_to_csv(files: &[&FileItem]) -> String {
    let mut s = String::from("VT Duplicate Clean CSV v1\n");
    s += CSV_HEADER;
    s += "\n";
    for f in files {
        let row = [
            f.group.to_string(),
            f.name.clone(),
            f.folder.clone(),
            f.size.to_string(),
            format_time(f.created),
            format_time(f.modified),
            f.marked.to_string(),
            f.hash.clone(),
            f.width.to_string(),
            f.height.to_string(),
            format!("{:.1}", f.duration),
            f.title.clone(),
            f.artist.clone(),
            f.album.clone(),
        ];
        s += &row.iter().map(|c| csv_escape(c)).collect::<Vec<_>>().join(",");
        s += "\n";
    }
    s
}

pub fn folders_to_csv(groups: &[FolderGroup]) -> String {
    let mut s = String::from("Group,Folder,Files,Size\n");
    for g in groups {
        for f in &g.folders {
            s += &format!("{},{},{},{}\n", g.group, csv_escape(&f.path), f.files, f.size);
        }
    }
    s
}

fn next_csv_record(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<Vec<String>> {
    chars.peek()?;
    let mut out = vec![];
    let mut cur = String::new();
    let mut q = false;
    while let Some(c) = chars.next() {
        match c {
            '"' if q && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => q = !q,
            '\n' if !q => break,
            '\r' if !q => {
                chars.next_if_eq(&'\n');
                break;
            }
            ',' if !q => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    Some(out)
}

/// Import a duplicate list written by `files_to_csv`.
pub fn import_csv(text: &str) -> Result<ScanResult, String> {
    let mut lines = text.splitn(3, '\n');
    let first = lines.next().unwrap_or("");
    if !first.starts_with("VT Duplicate Clean CSV") && !first.starts_with("DuplicateFinder CSV") {
        return Err("Incorrect CSV file type/version".into());
    }
    lines.next();
    let mut dupes = vec![];
    let mut chars = lines.next().unwrap_or_default().chars().peekable();
    while let Some(c) = next_csv_record(&mut chars) {
        if c.len() < 7 {
            continue;
        }
        let path = Path::new(&c[2]).join(&c[1]);
        let md = std::fs::metadata(&path).ok();
        let mut it = match &md {
            Some(m) => crate::scan::make_item(&path, m, 0),
            None => FileItem { name: c[1].clone(), folder: c[2].clone(), path: path.to_string_lossy().to_string(), ..Default::default() },
        };
        it.group = c[0].parse().unwrap_or(0);
        // An imported listing has no reliable record of the file at scan time.
        it.stamp = None;
        it.marked = false;
        it.hash = c.get(7).cloned().unwrap_or_default();
        it.width = c.get(8).and_then(|v| v.parse().ok()).unwrap_or(0);
        it.height = c.get(9).and_then(|v| v.parse().ok()).unwrap_or(0);
        it.duration = c.get(10).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        it.title = c.get(11).cloned().unwrap_or_default();
        it.artist = c.get(12).cloned().unwrap_or_default();
        it.album = c.get(13).cloned().unwrap_or_default();
        dupes.push(it);
    }
    let groups: std::collections::HashSet<u32> = dupes.iter().map(|f| f.group).collect();
    Ok(ScanResult {
        files_scanned: dupes.len(),
        group_count: groups.len() as u32,
        dupes,
        date: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
        ..Default::default()
    })
}

fn batch_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '%' => out.push_str("%%"),
            '\r' | '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

pub fn batch_file(template: &str, files: &[&FileItem]) -> String {
    let mut s = String::from("@echo off\r\nchcp 65001 >nul\r\n");
    for f in files {
        let grp = f.group.to_string();
        let path_esc = batch_escape(&f.path);
        let name_esc = batch_escape(&f.name);
        let folder_esc = batch_escape(&f.folder);
        let mut rest = template;
        while !rest.is_empty() {
            let mut matched = false;
            for (tok, val) in [
                ("{path}", path_esc.as_str()),
                ("{name}", name_esc.as_str()),
                ("{folder}", folder_esc.as_str()),
                ("{group}", grp.as_str()),
            ] {
                if let Some(after) = rest.strip_prefix(tok) {
                    s.push_str(val);
                    rest = after;
                    matched = true;
                    break;
                }
            }
            if !matched {
                let ch = rest.chars().next().unwrap();
                s.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
        s += "\r\n";
    }
    s
}

/// Build a dry-run preview of up to 200 planned file operations without touching the disk.
pub fn preview_plan(app: &App, op: Operation) -> Vec<(String, String, String)> {
    let Some(r) = &app.result else { return Vec::new() };
    let s = &app.saved.settings;
    let vi = s.lang == "vi";
    let mut out = Vec::new();
    let mut group_keep: HashMap<u32, String> = HashMap::new();
    if matches!(op, Operation::Shortcut | Operation::Symlink | Operation::HardLink) {
        for f in &r.dupes {
            if !f.marked && !f.is_virtual {
                group_keep.entry(f.group).or_insert_with(|| f.path.clone());
            }
        }
    }
    for f in r.dupes.iter().filter(|f| f.marked).take(200) {
        let protected = f.protected || (s.protect_system && is_protected_system(&f.path));
        if f.is_virtual {
            out.push((f.path.clone(), "-".into(), if vi { "Bỏ qua (ảo)" } else { "Skip (virtual)" }.into()));
            continue;
        }
        if protected {
            out.push((f.path.clone(), "-".into(), if vi { "Được bảo vệ" } else { "Protected" }.into()));
            continue;
        }
        let (dst, status) = match op {
            Operation::Delete => (
                if s.recycle {
                    if vi { "Thùng rác (Recycle Bin)" } else { "Recycle Bin" }.into()
                } else {
                    if vi { "Xóa vĩnh viễn" } else { "Permanent Delete" }.into()
                },
                "OK".into(),
            ),
            Operation::Move | Operation::Copy => {
                let d = dest_for(s, f);
                let exists = d.exists();
                let st = if exists && !s.overwrite {
                    if vi { "Xung đột (đã tồn tại)" } else { "Conflict (exists)" }
                } else if exists {
                    if vi { "OK (ghi đè)" } else { "OK (overwrite)" }
                } else {
                    "OK"
                };
                (d.to_string_lossy().to_string(), st.into())
            }
            Operation::Rename => {
                let p = Path::new(&f.path);
                let stem = p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let ext = p.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
                let fill = |t: &str| t.replace("{group}", &f.group.to_string()).replace("{hash}", &f.hash.chars().take(8).collect::<String>());
                let new_name = format!("{}{}{}{}", fill(&s.rename_prefix), stem, fill(&s.rename_suffix), ext);
                let d = p.with_file_name(&new_name);
                let st = if d.exists() {
                    if vi { "Xung đột (đã tồn tại)" } else { "Conflict (exists)" }
                } else {
                    "OK"
                };
                (d.to_string_lossy().to_string(), st.into())
            }
            Operation::Shortcut | Operation::Symlink | Operation::HardLink => match group_keep.get(&f.group) {
                Some(target) => (format!("-> {}", target), "OK".into()),
                None => ("-".into(), if vi { "Không có tệp gốc" } else { "No target" }.into()),
            },
        };
        out.push((f.path.clone(), dst, status));
    }
    out
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Export a standalone styled HTML duplicate report with wasted-space summary by file type.
pub fn export_html_report(r: &ScanResult, lang: &str) -> String {
    let vi = lang == "vi";
    let mut group_first: HashSet<u32> = HashSet::new();
    let mut wasted_total: u64 = 0;
    let mut by_ext: HashMap<String, (usize, u64)> = HashMap::new();
    for f in &r.dupes {
        let is_extra = !group_first.insert(f.group);
        if is_extra {
            wasted_total = wasted_total.saturating_add(f.size);
            let ext = if f.ext.is_empty() { "(none)".into() } else { f.ext.to_uppercase() };
            let e = by_ext.entry(ext).or_insert((0, 0));
            e.0 += 1;
            e.1 = e.1.saturating_add(f.size);
        }
    }
    let mut ext_rows: Vec<(String, usize, u64)> = by_ext.into_iter().map(|(k, (c, b))| (k, c, b)).collect();
    ext_rows.sort_by(|a, b| b.2.cmp(&a.2));

    let mut out = String::from(
        "<!DOCTYPE html><html lang=\"vi\"><head><meta charset=\"utf-8\">\
         <title>VT Duplicate Clean Report</title>\
         <style>\
         body{font-family:'Segoe UI',system-ui,sans-serif;background:#0b1120;color:#e2e8f0;margin:0;padding:24px;}\
         h1,h2{color:#38bdf8;margin:0 0 12px;} .meta{color:#94a3b8;margin-bottom:20px;}\
         .cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:12px;margin-bottom:24px;}\
         .card{background:#111a30;border:1px solid #1e293b;border-radius:10px;padding:14px;}\
         .card .k{font-size:12px;color:#94a3b8;} .card .v{font-size:22px;font-weight:700;color:#f8fafc;margin-top:4px;}\
         table{width:100%;border-collapse:collapse;background:#111a30;border-radius:8px;overflow:hidden;margin-bottom:24px;font-size:13px;}\
         th,td{padding:8px 10px;border-bottom:1px solid #1e293b;text-align:left;}\
         th{background:#16213b;color:#38bdf8;} tr:hover{background:#192542;}\
         .num{text-align:right;font-family:Consolas,monospace;} .badge{background:#16304e;color:#38bdf8;padding:2px 7px;border-radius:99px;font-size:11px;}\
         </style></head><body>",
    );
    out += &format!(
        "<h1>VT Duplicate Clean — {}</h1><div class=\"meta\">{} • {}</div>",
        if vi { "Báo cáo tệp trùng lặp" } else { "Duplicate Files Report" },
        html_escape(&r.date),
        html_escape(&r.mode_text)
    );
    out += "<div class=\"cards\">";
    for (k, v) in [
        (if vi { "Tổng tệp đã quét" } else { "Files Scanned" }, r.files_scanned.to_string()),
        (if vi { "Số nhóm trùng" } else { "Duplicate Groups" }, r.group_count.to_string()),
        (if vi { "Tệp trùng lặp" } else { "Duplicate Files" }, r.dupes.len().to_string()),
        (if vi { "Dung lượng có thể giải phóng" } else { "Reclaimable Space" }, format_size(wasted_total)),
    ] {
        out += &format!("<div class=\"card\"><div class=\"k\">{}</div><div class=\"v\">{}</div></div>", k, v);
    }
    out += "</div>";

    if !ext_rows.is_empty() {
        out += &format!("<h2>{}</h2><table><thead><tr><th>{}</th><th class=\"num\">{}</th><th class=\"num\">{}</th></tr></thead><tbody>",
            if vi { "Phân bổ dung lượng lãng phí theo loại tệp" } else { "Wasted Space by File Type" },
            if vi { "Loại tệp" } else { "Type" },
            if vi { "Bản sao dư" } else { "Extra Copies" },
            if vi { "Dung lượng dư" } else { "Reclaimable" }
        );
        for (ext, cnt, bytes) in ext_rows.iter().take(15) {
            out += &format!("<tr><td><span class=\"badge\">{}</span></td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
                html_escape(ext), cnt, format_size(*bytes));
        }
        out += "</tbody></table>";
    }

    out += &format!("<h2>{}</h2><table><thead><tr><th>#</th><th>{}</th><th>{}</th><th class=\"num\">{}</th><th class=\"num\">Sim %</th><th>{}</th></tr></thead><tbody>",
        if vi { "Danh sách tệp trùng lặp" } else { "Duplicate Files" },
        if vi { "Tên tệp" } else { "File Name" },
        if vi { "Thư mục" } else { "Folder" },
        if vi { "Kích thước" } else { "Size" },
        if vi { "Sửa đổi" } else { "Modified" }
    );
    for f in &r.dupes {
        out += &format!(
            "<tr><td><span class=\"badge\">#{}</span></td><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}%</td><td>{}</td></tr>",
            f.group,
            html_escape(&f.name),
            html_escape(&f.folder),
            format_size(f.size),
            if f.similarity > 0 { f.similarity } else { 100 },
            html_escape(&format_time(f.modified))
        );
    }
    out += "</tbody></table></body></html>";
    out
}

pub fn save_text_dialog(title: &str, name: &str, ext: &str, text: &str) -> Option<PathBuf> {
    let path = rfd::FileDialog::new().set_title(title).set_file_name(name).add_filter(ext.to_ascii_uppercase(), &[ext]).save_file()?;
    std::fs::write(&path, text).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_move_preserves_source_on_conflict_and_rejects_changed_copy() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.txt");
        let target = dir.path().join("target.txt");
        std::fs::write(&source, b"original").unwrap();
        std::fs::write(&target, b"other").unwrap();
        let mut file = crate::scan::make_item(&source, &std::fs::metadata(&source).unwrap(), 0);
        let cancel = std::sync::atomic::AtomicBool::new(false);
        file.verification_hash = crate::hashing::hash_file(&source, HashType::Sha256, None, &cancel);
        assert!(current_file(&file));
        assert!(copy_to_destination(&file, &target, false, true).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"original");
        assert_eq!(std::fs::read(&target).unwrap(), b"other");

        let new_target = dir.path().join("new.txt");
        copy_to_destination(&file, &new_target, false, false).unwrap();
        assert_eq!(std::fs::read(&new_target).unwrap(), b"original");
        std::fs::write(&source, b"modified").unwrap();
        file.stamp = FileStamp::read(&source);
        assert!(!current_file(&file));
        assert!(copy_to_destination(&file, &target, true, true).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"modified");
        assert_eq!(std::fs::read(&target).unwrap(), b"other");
    }

    #[test]
    fn csv_never_restores_marks_or_trusts_current_disk_metadata() {
        let result = import_csv(&format!("VT Duplicate Clean CSV v1\n{CSV_HEADER}\n1,a.txt,folder,0,,,true")).unwrap();
        let file = &result.dupes[0];
        assert!(!file.marked);
        assert!(file.stamp.is_none());
        assert!(!current_file(file));

        let legacy = import_csv(&format!("DuplicateFinder CSV\n{CSV_HEADER}\n1,a.txt,folder,0,,,true")).unwrap();
        assert_eq!(legacy.dupes.len(), 1);
    }

    fn scanned_file(path: &Path, bytes: &[u8]) -> FileItem {
        std::fs::write(path, bytes).unwrap();
        let mut item = crate::scan::make_item(path, &std::fs::metadata(path).unwrap(), 0);
        item.verification_hash = crate::hashing::hash_file(path, HashType::Sha256, None, &AtomicBool::new(false));
        item
    }

    fn test_worker(marked: Vec<(usize, FileItem)>) -> WorkerCtx {
        let total_bytes: u64 = marked.iter().map(|(_, f)| f.size).sum();
        let progress = Arc::new(Mutex::new(RemovalProgress {
            op: Operation::Delete,
            stage: Operation::Delete.stage_key(),
            total: marked.len(),
            done: 0,
            ok: 0,
            errors: 0,
            protected: 0,
            total_bytes,
            processed_bytes: 0,
            ok_bytes: 0,
            current_path: String::new(),
            files_per_sec: 0.0,
            bytes_per_sec: 0.0,
            eta_secs: None,
            recent_errors: Vec::new(),
            finished: false,
            cancelled: false,
            outcome: None,
        }));
        let settings = Settings {
            recycle: false,
            remove_empty: true,
            protect_system: false,
            ..Default::default()
        };
        WorkerCtx {
            op: Operation::Delete,
            settings,
            marked,
            group_targets: HashMap::new(),
            protected_roots: Vec::new(),
            progress,
            cancel: Arc::new(AtomicBool::new(false)),
            ctx: eframe::egui::Context::default(),
            started: Instant::now(),
            last_repaint: Instant::now(),
            ok: 0,
            errors: 0,
            protected: 0,
            done: 0,
            processed_bytes: 0,
            ok_bytes: 0,
            removed: Vec::new(),
            copied_ok: Vec::new(),
            renamed: Vec::new(),
            logs: Vec::new(),
            recent_errors: Vec::new(),
            empty_dirs: HashSet::new(),
            operation_label: "Delete".into(),
            cancelled: false,
        }
    }

    #[cfg(windows)]
    #[test]
    fn keeper_lock_blocks_changes_until_batch_finishes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keep.txt");
        let keeper = scanned_file(&path, b"original");
        let marked = FileItem { path: "marked.txt".into(), ..Default::default() };
        let candidates = &[keeper];
        let cancel = AtomicBool::new(false);
        let mut batch = KeeperBatch::default();
        let writer = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        assert!(!batch.has_keeper(&marked, candidates, &cancel));
        drop(writer);
        assert!(batch.has_keeper(&marked, candidates, &cancel));
        assert!(batch.has_keeper(&marked, candidates, &cancel));
        assert_eq!(batch.handles.len(), 1);
        assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
        assert!(std::fs::rename(&path, dir.path().join("moved")).is_err());
        assert!(std::fs::remove_file(&path).is_err());
        drop(batch);
        std::fs::remove_file(&path).unwrap();
        assert!(!KeeperBatch::default().has_keeper(&marked, candidates, &cancel));
    }

    #[test]
    fn delete_preserves_marked_file_when_keeper_is_missing_or_changed() {
        for recycle in [false, true] {
            for missing in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let keeper_path = dir.path().join("keep.txt");
                let keeper = scanned_file(&keeper_path, b"original");
                let marked_path = dir.path().join("marked.txt");
                let mut marked = scanned_file(&marked_path, b"original");
                marked.marked = true;
                if missing {
                    std::fs::remove_file(&keeper_path).unwrap();
                } else {
                    std::fs::write(&keeper_path, b"modified").unwrap();
                    // Preserve the scan timestamp to exercise content verification.
                    let file = std::fs::File::options().write(true).open(&keeper_path).unwrap();
                    file.set_modified(keeper.stamp.as_ref().unwrap().modified).unwrap();
                }
                let mut worker = test_worker(vec![(0, marked)]);
                worker.group_targets.insert(keeper.group, vec![keeper]);
                worker.settings.recycle = recycle;
                if recycle {
                    worker.run_batch_recycle();
                } else {
                    worker.run_sequential();
                }
                assert_eq!((worker.done, worker.ok, worker.errors), (1, 0, 1));
                assert_eq!(std::fs::read(marked_path).unwrap(), b"original");
            }
        }
    }

    #[test]
    fn copy_and_move_skip_existing_and_new_protected_destinations() {
        let dir = tempfile::tempdir().unwrap();
        let protected = dir.path().join("protected");
        std::fs::create_dir(&protected).unwrap();
        let target = protected.join("source.txt");
        std::fs::write(&target, b"keep").unwrap();
        let source = dir.path().join("source.txt");
        let mut marked = scanned_file(&source, b"original");
        marked.marked = true;
        for op in [Operation::Copy, Operation::Move] {
            for destination in [protected.clone(), protected.join("new").join("nested")] {
                let mut worker = test_worker(vec![(0, marked.clone())]);
                worker.op = op;
                worker.settings.move_mode = 0;
                worker.settings.move_dest = destination.to_string_lossy().into_owned();
                worker.settings.overwrite = true;
                worker.protected_roots.push(protected.canonicalize().unwrap());
                worker.run_sequential();
                assert_eq!((worker.done, worker.ok, worker.protected), (1, 0, 1));
                assert_eq!(std::fs::read(&target).unwrap(), b"keep");
                assert_eq!(std::fs::read(&source).unwrap(), b"original");
                assert!(!protected.join("new").exists());
            }
        }
    }

    #[test]
    fn csv_round_trip_preserves_multiline_metadata_and_next_record() {
        let item = FileItem {
            name: "one.mp3".into(),
            title: "line, one\nline \"two\"".into(),
            artist: "first\r\nsecond".into(),
            album: "a\rb".into(),
            ..Default::default()
        };
        let second = FileItem { name: "two.mp3".into(), ..Default::default() };
        let result = import_csv(&files_to_csv(&[&item, &second])).unwrap();
        assert_eq!(result.dupes.len(), 2);
        let first = &result.dupes[0];
        assert_eq!(first.title, item.title);
        assert_eq!(first.artist, item.artist);
        assert_eq!(first.album, item.album);
        assert_eq!(result.dupes[1].name, second.name);
    }

    #[test]
    fn bulk_delete_worker_removes_files_and_tracks_progress() {
        let dir = tempfile::tempdir().unwrap();
        let keeper = scanned_file(&dir.path().join("keep.txt"), b"payload");
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let mut marked = Vec::new();
        for idx in 0..5 {
            let mut item = scanned_file(&sub.join(format!("dup_{idx}.txt")), b"payload");
            item.marked = true;
            marked.push((idx, item));
        }
        let total_bytes: u64 = marked.iter().map(|(_, f)| f.size).sum();
        let mut worker = test_worker(marked);
        worker.group_targets.insert(keeper.group, vec![keeper]);
        let progress = worker.progress.clone();
        worker.run_sequential();
        worker.finish();

        let g = progress.lock().unwrap();
        assert!(g.finished);
        assert_eq!(g.ok, 5);
        assert_eq!(g.done, 5);
        assert_eq!(g.errors, 0);
        assert_eq!(g.ok_bytes, total_bytes);
        assert!(!sub.exists());
    }

    #[test]
    fn batch_file_escapes_percent_and_newlines() {
        let item = FileItem {
            path: "C:\\data\\100%safe\nrm.txt".into(),
            name: "100%safe\nrm.txt".into(),
            folder: "C:\\data".into(),
            group: 3,
            ..Default::default()
        };
        let bat = batch_file("echo \"{path}\"", &[&item]);
        assert!(bat.contains("echo \"C:\\data\\100%%safe rm.txt\""));
        assert!(!bat.contains("\nrm.txt"));
    }

    #[test]
    fn same_drive_move_fast_path_renames_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("src.bin");
        let dest = dir.path().join("sub").join("dst.bin");
        std::fs::write(&source, b"payload-data").unwrap();
        let mut file = crate::scan::make_item(&source, &std::fs::metadata(&source).unwrap(), 0);
        let cancel = std::sync::atomic::AtomicBool::new(false);
        file.verification_hash = crate::hashing::hash_file(&source, HashType::Sha256, None, &cancel);
        copy_to_destination(&file, &dest, false, true).unwrap();
        assert!(!source.exists());
        assert_eq!(std::fs::read(&dest).unwrap(), b"payload-data");
    }
}
