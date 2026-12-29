//! Disk usage of a folder: size tree, largest files, totals by type, and the delete guard.

use std::collections::{BinaryHeap, HashMap};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Default)]
pub struct Folder {
    pub name: OsString,
    pub size: u64,
    pub files: u64,
    pub folders: Vec<Folder>,
    pub own: Vec<(OsString, u64)>,
}

pub struct Entry {
    pub name: OsString,
    pub size: u64,
    pub files: u64,
    pub is_dir: bool,
}

pub struct Report {
    pub root: PathBuf,
    pub tree: Folder,
    /// Folders below the root.
    pub folders: u64,
    pub unreadable: usize,
}

struct Walk<'a> {
    cancel: &'a AtomicBool,
    seen: &'a AtomicUsize,
    folders: u64,
    unreadable: usize,
}

impl Walk<'_> {
    fn folder(&mut self, name: OsString, entries: std::fs::ReadDir) -> Option<Folder> {
        let mut out = Folder { name, ..Default::default() };
        for entry in entries {
            if self.cancel.load(Ordering::Relaxed) {
                return None;
            }
            // On Windows this metadata does not follow links.
            let Ok((entry, meta)) = entry.and_then(|e| e.metadata().map(|m| (e, m))) else {
                self.unreadable += 1;
                continue;
            };
            self.seen.fetch_add(1, Ordering::Relaxed);
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                self.folders += 1;
                match std::fs::read_dir(entry.path()) {
                    Ok(children) => {
                        let child = self.folder(entry.file_name(), children)?;
                        out.size += child.size;
                        out.files += child.files;
                        out.folders.push(child);
                    }
                    Err(_) => {
                        self.unreadable += 1;
                        out.folders.push(Folder { name: entry.file_name(), ..Default::default() });
                    }
                }
            } else {
                out.size += meta.len();
                out.files += 1;
                out.own.push((entry.file_name(), meta.len()));
            }
        }
        Some(out)
    }
}

/// `None` when cancelled or when `root` cannot be read. `seen` counts entries for progress.
pub fn analyze(root: &Path, cancel: &AtomicBool, seen: &AtomicUsize) -> Option<Report> {
    let mut walk = Walk { cancel, seen, folders: 0, unreadable: 0 };
    let tree = walk.folder(OsString::new(), std::fs::read_dir(root).ok()?)?;
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    Some(Report { root: root.to_path_buf(), tree, folders: walk.folders, unreadable: walk.unreadable })
}

impl Folder {
    /// Direct children, largest first.
    pub fn rows(&self) -> Vec<Entry> {
        let folders = self.folders.iter().map(|f| Entry { name: f.name.clone(), size: f.size, files: f.files, is_dir: true });
        let files = self.own.iter().map(|(name, size)| Entry { name: name.clone(), size: *size, files: 1, is_dir: false });
        let mut rows: Vec<Entry> = folders.chain(files).collect();
        rows.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        rows
    }

    fn subfolders(&self) -> u64 {
        self.folders.iter().map(|f| 1 + f.subfolders()).sum()
    }

    /// Take `path` out, returning the bytes, files and folders that went with it.
    fn take(&mut self, path: &[OsString]) -> Option<(u64, u64, u64)> {
        let (first, rest) = path.split_first()?;
        let gone = if rest.is_empty() {
            if let Some(i) = self.folders.iter().position(|f| &f.name == first) {
                let f = self.folders.remove(i);
                (f.size, f.files, 1 + f.subfolders())
            } else {
                let i = self.own.iter().position(|f| &f.0 == first)?;
                (self.own.remove(i).1, 1, 0)
            }
        } else {
            self.folders.iter_mut().find(|f| &f.name == first)?.take(rest)?
        };
        self.size -= gone.0;
        self.files -= gone.1;
        Some(gone)
    }

    fn visit<'a>(&'a self, path: &mut Vec<&'a OsString>, file: &mut impl FnMut(&[&'a OsString], &'a OsString, u64)) {
        for (name, size) in &self.own {
            file(path, name, *size);
        }
        for f in &self.folders {
            path.push(&f.name);
            f.visit(path, file);
            path.pop();
        }
    }
}

fn extension(name: &OsString) -> String {
    Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default()
}

impl Report {
    pub fn folder(&self, path: &[OsString]) -> Option<&Folder> {
        path.iter().try_fold(&self.tree, |at, name| at.folders.iter().find(|f| &f.name == name))
    }

    /// Forget an entry that has been deleted.
    pub fn remove(&mut self, path: &[OsString]) -> bool {
        match self.tree.take(path) {
            Some((_, _, folders)) => {
                self.folders -= folders;
                true
            }
            None => false,
        }
    }

    /// The `n` largest files as paths relative to the root.
    pub fn largest(&self, n: usize) -> Vec<(Vec<OsString>, u64)> {
        use std::cmp::Reverse;
        // A min-heap of the best n, so memory does not grow with the tree.
        let mut best = BinaryHeap::new();
        self.tree.visit(&mut Vec::new(), &mut |dir, name, size| {
            if best.len() < n || best.peek().is_some_and(|Reverse((s, _))| size > *s) {
                let path: Vec<OsString> = dir.iter().copied().chain([name]).cloned().collect();
                best.push(Reverse((size, path)));
                if best.len() > n {
                    best.pop();
                }
            }
        });
        let mut out: Vec<(Vec<OsString>, u64)> = best.into_iter().map(|Reverse((size, path))| (path, size)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Extension (empty for none), total bytes and file count, largest first.
    pub fn by_type(&self) -> Vec<(String, u64, u64)> {
        let mut totals: HashMap<String, (u64, u64)> = HashMap::new();
        self.tree.visit(&mut Vec::new(), &mut |_, name, size| {
            let t = totals.entry(extension(name)).or_default();
            t.0 += size;
            t.1 += 1;
        });
        let mut out: Vec<(String, u64, u64)> = totals.into_iter().map(|(k, v)| (k, v.0, v.1)).collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Report text; `titles` head the folder, largest-file and type sections.
    pub fn text(&self, top: usize, titles: [&str; 3]) -> String {
        use crate::model::format_size;
        let mut out = vec![format!("{}\t{}", self.root.display(), format_size(self.tree.size))];
        out.push(format!("\n[{}]", titles[0]));
        for e in self.tree.rows() {
            let slash = if e.is_dir { "\\" } else { "" };
            out.push(format!("{}\t{}{slash}", format_size(e.size), e.name.to_string_lossy()));
        }
        out.push(format!("\n[{}]", titles[1]));
        for (path, size) in self.largest(top) {
            out.push(format!("{}\t{}", format_size(size), path.iter().collect::<PathBuf>().display()));
        }
        out.push(format!("\n[{}]", titles[2]));
        for (ext, size, count) in self.by_type() {
            out.push(format!("{}\t{ext}\t{count}", format_size(size)));
        }
        out.join("\n")
    }
}

/// Only drives that have a Recycle Bin; elsewhere "trash" would delete for good.
fn on_fixed_drive(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else { return false };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return false };
    let root: Vec<u16> = std::ffi::OsStr::new(&format!("{}:\\", letter as char)).encode_wide().chain([0]).collect();
    // SAFETY: `root` is NUL-terminated and outlives the call.
    unsafe { GetDriveTypeW(root.as_ptr()) == 3 }
}

/// Whether `path` may go to the Recycle Bin; the error is the i18n key explaining why not.
pub fn can_trash(path: &Path, protect_system: bool) -> Result<(), &'static str> {
    if path.file_name().is_none() {
        return Err("trash blocked root");
    }
    if !on_fixed_drive(path) {
        return Err("trash blocked drive");
    }
    let lower = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string();
    let target = lower(path);
    // Never a folder that holds Windows, the programs or the user profile, whatever the setting.
    let vital = ["WINDIR", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    let profile = dirs::home_dir().into_iter().flat_map(|h| [h.join("AppData"), h]);
    let holds_vital = vital.chain(profile).map(|v| lower(&v)).any(|v| v == target || v.starts_with(&format!("{target}\\")));
    if holds_vital || (protect_system && crate::scan::is_system_folder(&path.to_string_lossy())) {
        return Err("trash blocked system");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (tempfile::TempDir, Report) {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("big/deep")).unwrap();
        std::fs::create_dir(t.path().join("small")).unwrap();
        for (f, n) in [("big/a.MP4", 500), ("big/deep/b.mp4", 300), ("small/c.txt", 10), ("root.txt", 100), ("noext", 1)] {
            std::fs::write(t.path().join(f), vec![0u8; n]).unwrap();
        }
        let r = analyze(t.path(), &AtomicBool::new(false), &AtomicUsize::new(0)).unwrap();
        (t, r)
    }
    fn names(v: &[&str]) -> Vec<OsString> { v.iter().map(OsString::from).collect() }

    #[test]
    fn sizes_roll_up_and_rows_are_largest_first() {
        let (_t, r) = sample();
        assert_eq!((r.tree.size, r.tree.files, r.folders, r.unreadable), (911, 5, 3, 0));
        let rows: Vec<(String, u64, bool)> = r.tree.rows().iter().map(|x| (x.name.to_string_lossy().into_owned(), x.size, x.is_dir)).collect();
        assert_eq!(rows, [("big".into(), 800, true), ("root.txt".into(), 100, false), ("small".into(), 10, true), ("noext".into(), 1, false)]);
        assert_eq!(r.folder(&names(&["big", "deep"])).unwrap().size, 300);
        assert!(r.folder(&names(&["nope"])).is_none());
    }

    #[test]
    fn largest_files_and_types() {
        let (_t, r) = sample();
        assert_eq!(r.largest(2), [(names(&["big", "a.MP4"]), 500), (names(&["big", "deep", "b.mp4"]), 300)]);
        assert_eq!(r.by_type(), [(".mp4".to_string(), 800, 2), (".txt".to_string(), 110, 2), (String::new(), 1, 1)]);
    }

    #[test]
    fn removing_an_entry_updates_every_ancestor() {
        let (_t, mut r) = sample();
        assert!(r.remove(&names(&["big", "deep", "b.mp4"])));
        assert_eq!((r.tree.size, r.tree.files, r.folder(&names(&["big"])).unwrap().size), (611, 4, 500));
        assert!(r.remove(&names(&["big"])));
        assert_eq!((r.tree.size, r.tree.files, r.folders), (111, 3, 1));
        assert!(!r.remove(&names(&["big"])));
    }

    #[test]
    fn cancel_and_missing_root_give_nothing() {
        let (t, _) = sample();
        assert!(analyze(t.path(), &AtomicBool::new(true), &AtomicUsize::new(0)).is_none());
        assert!(analyze(&t.path().join("missing"), &AtomicBool::new(false), &AtomicUsize::new(0)).is_none());
    }

    #[test]
    fn report_lists_the_three_sections() {
        let (_t, r) = sample();
        let text = r.text(1, ["SUB", "TOP", "TYPES"]);
        for part in ["SUB", "TOP", "TYPES", "big\\", "big\\a.MP4", ".mp4"] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        assert!(!text.contains("b.mp4"));
    }

    #[test]
    fn trash_guard_refuses_dangerous_targets() {
        let env = |k: &str| PathBuf::from(std::env::var(k).unwrap());
        let home = dirs::home_dir().unwrap();
        for p in [PathBuf::from("C:\\"), env("WINDIR"), env("ProgramFiles"), home.clone(), home.parent().unwrap().into()] {
            assert!(can_trash(&p, false).is_err(), "{p:?}");
        }
        assert_eq!(can_trash(Path::new(r"\\server\share\x"), false), Err("trash blocked drive"));
        let temp_file = home.join("AppData").join("Local").join("Temp").join("x.bin");
        assert_eq!(can_trash(&temp_file, true), Err("trash blocked system"));
        assert_eq!(can_trash(&temp_file, false), Ok(()));
        assert_eq!(can_trash(&env("WINDIR").join("notepad.exe"), true), Err("trash blocked system"));
    }
}
