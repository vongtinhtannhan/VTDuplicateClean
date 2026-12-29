//! Junk cleaning engine: expand declared folder patterns, list their files, delete them.
//! Nothing outside a declared folder is ever touched, and reparse points are never followed.

use std::collections::BTreeSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Running totals, read by the screen while a folder is listed.
#[derive(Default)]
pub struct Tally {
    pub files: AtomicUsize,
    pub bytes: AtomicU64,
}

/// Which files of a folder count as junk.
#[derive(Clone, Copy)]
pub struct Filter {
    /// Only files untouched for this long.
    pub min_age: Duration,
    /// Only these names, `*` wildcards allowed; empty means every file.
    pub names: &'static [&'static str],
    pub recurse: bool,
}

pub const ALL: Filter = Filter { min_age: Duration::ZERO, names: &[], recurse: true };

/// A folder approved for cleaning, together with the fixed folder it was found under.
#[derive(Clone, Debug, PartialEq)]
pub struct Root {
    pub base: PathBuf,
    pub dir: PathBuf,
}

#[derive(Clone)]
pub struct Found {
    pub root: Arc<Root>,
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Cleaned {
    pub files: u64,
    pub bytes: u64,
    pub skipped: u64,
}

/// Case-insensitive match where `*` stands for any run of characters.
pub fn matches_name(name: &str, pattern: &str) -> bool {
    let name = name.to_lowercase();
    let pattern = pattern.to_lowercase();
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else { return false };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else { return rest.is_empty() };
    for part in parts {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

/// A junction, symbolic link or any other reparse point.
fn is_link(meta: &std::fs::Metadata) -> bool {
    meta.file_attributes() & 0x400 != 0
}

fn real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

/// Folders under `base` matching a `/`-separated pattern. Climbing out, naming the base
/// itself or passing through a link gives nothing.
pub fn expand(base: &Path, pattern: &str) -> Vec<Root> {
    let parts: Vec<&str> = pattern.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains([':', '\\'])) {
        return Vec::new();
    }
    let mut dirs = vec![base.to_path_buf()];
    for part in parts {
        let mut next = Vec::new();
        for dir in dirs {
            if part.contains('*') {
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                next.extend(entries.flatten().filter(|e| matches_name(&e.file_name().to_string_lossy(), part)).map(|e| e.path()).filter(|p| real_dir(p)));
            } else if real_dir(&dir.join(part)) {
                next.push(dir.join(part));
            }
        }
        dirs = next;
    }
    dirs.into_iter().map(|dir| Root { base: base.to_path_buf(), dir }).collect()
}

/// Old and named enough to go. Creation counts too: freshly unpacked files keep old dates.
fn wanted(path: &Path, meta: &std::fs::Metadata, filter: &Filter) -> bool {
    let named = filter.names.is_empty()
        || path.file_name().is_some_and(|n| filter.names.iter().any(|p| matches_name(&n.to_string_lossy(), p)));
    if !named || filter.min_age.is_zero() {
        return named;
    }
    let touched = [meta.modified(), meta.created()].into_iter().flatten().max();
    touched.is_some_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age >= filter.min_age))
}

pub fn collect(root: &Root, filter: &Filter, cancel: &AtomicBool, seen: &Tally) -> Vec<Found> {
    let shared = Arc::new(root.clone());
    let mut found = Vec::new();
    let mut pending = vec![root.dir.clone()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return found;
            }
            // On Windows this comes with the listing and describes the link itself.
            let Ok(meta) = entry.metadata() else { continue };
            if is_link(&meta) {
                continue;
            }
            let path = entry.path();
            if meta.is_dir() {
                if filter.recurse {
                    pending.push(path);
                }
            } else if wanted(&path, &meta, filter) {
                seen.files.fetch_add(1, Ordering::Relaxed);
                seen.bytes.fetch_add(meta.len(), Ordering::Relaxed);
                found.push(Found { root: shared.clone(), path, size: meta.len() });
            }
        }
    }
    found
}

/// Still inside its folder, with no link anywhere between the fixed base and the file.
fn still_inside(file: &Found) -> bool {
    file.path.starts_with(&file.root.dir) && file.path.ancestors().skip(1).take_while(|a| *a != file.root.base).all(real_dir)
}

/// `tally` counts files gone through and bytes freed as it goes.
pub fn clean(files: &[Found], filter: &Filter, cancel: &AtomicBool, tally: &Tally, deleted: &mut dyn FnMut(&Path)) -> Cleaned {
    let mut out = Cleaned::default();
    let mut emptied = BTreeSet::new();
    for file in files {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        tally.files.fetch_add(1, Ordering::Relaxed);
        let fresh = std::fs::symlink_metadata(&file.path);
        // Already gone needs no report.
        if fresh.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            continue;
        }
        let ok = fresh.is_ok_and(|m| m.is_file() && !is_link(&m) && wanted(&file.path, &m, filter)) && still_inside(file);
        if ok && std::fs::remove_file(&file.path).is_ok() {
            out.files += 1;
            out.bytes += file.size;
            tally.bytes.fetch_add(file.size, Ordering::Relaxed);
            deleted(&file.path);
            emptied.extend(file.path.ancestors().skip(1).take_while(|a| *a != file.root.dir).map(Path::to_path_buf));
        } else {
            out.skipped += 1;
        }
    }
    // Children sort after their parents; a folder that still holds something stays.
    for dir in emptied.iter().rev() {
        let _ = std::fs::remove_dir(dir);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn put(base: &Path, rel: &str, bytes: usize) -> PathBuf {
        let path = base.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![0u8; bytes]).unwrap();
        path
    }

    fn junction(link: &Path, target: &Path) {
        // mklink reads a forward slash as the start of a switch.
        let native = |p: &Path| p.to_string_lossy().replace('/', "\\");
        let done = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(native(link)).arg(native(target)).output().unwrap();
        assert!(done.status.success());
    }

    fn files(root: &Root, filter: &Filter) -> Vec<Found> {
        collect(root, filter, &AtomicBool::new(false), &Tally::default())
    }

    #[test]
    fn wildcard_names() {
        assert!(matches_name("thumbcache_96.db", "thumbcache_*.db"));
        assert!(matches_name("Default", "*"));
        assert!(matches_name("MEMORY.DMP", "memory.dmp"));
        assert!(!matches_name("thumbcache_96.dat", "thumbcache_*.db"));
        assert!(!matches_name("ab", "ab*ab"));
    }

    #[test]
    fn expand_finds_only_folders_inside_the_base() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "App/User Data/Default/Cache/a", 1);
        put(t.path(), "App/User Data/Profile 1/Cache/b", 1);
        put(t.path(), "App/User Data/Profile 1/Cookies", 1);
        let mut found: Vec<PathBuf> = expand(t.path(), "App/User Data/*/Cache").into_iter().map(|r| r.dir).collect();
        found.sort();
        assert_eq!(found, [t.path().join("App/User Data/Default/Cache"), t.path().join("App/User Data/Profile 1/Cache")]);
    }

    #[test]
    fn expand_refuses_the_base_itself_and_climbing_out() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("a")).unwrap();
        for bad in ["", ".", "..", "a/..", "a/../..", "C:/Windows"] {
            assert!(expand(t.path(), bad).is_empty(), "{bad}");
        }
    }

    #[test]
    fn expand_does_not_go_through_a_junction() {
        let t = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        put(outside.path(), "Cache/precious", 1);
        junction(&t.path().join("App"), outside.path());
        assert!(expand(t.path(), "App/Cache").is_empty());
        assert!(expand(t.path(), "App").is_empty());
    }

    #[test]
    fn collect_applies_names_age_and_depth() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "d/thumbcache_1.db", 3);
        put(t.path(), "d/keep.txt", 3);
        put(t.path(), "d/sub/thumbcache_2.db", 3);
        let root = expand(t.path(), "d").remove(0);
        let seen = Tally::default();
        assert_eq!(collect(&root, &ALL, &AtomicBool::new(false), &seen).len(), 3);
        assert_eq!((seen.files.load(Ordering::Relaxed), seen.bytes.load(Ordering::Relaxed)), (3, 9));
        let named = Filter { names: &["thumbcache_*.db"], recurse: false, ..ALL };
        assert_eq!(files(&root, &named).len(), 1);
        let old = Filter { min_age: Duration::from_secs(3600), ..ALL };
        assert!(files(&root, &old).is_empty());
    }

    #[test]
    fn clean_keeps_the_folder_and_everything_behind_a_junction() {
        let t = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let precious = put(outside.path(), "precious", 9);
        put(t.path(), "d/a", 4);
        put(t.path(), "d/sub/deeper/b", 6);
        junction(&t.path().join("d/link"), outside.path());
        let root = expand(t.path(), "d").remove(0);
        let found = files(&root, &ALL);
        assert_eq!(found.len(), 2);
        let done = clean(&found, &ALL, &AtomicBool::new(false), &Tally::default(), &mut |_| {});
        assert_eq!(done, Cleaned { files: 2, bytes: 10, skipped: 0 });
        assert!(precious.exists());
        assert!(t.path().join("d").is_dir());
        assert!(!t.path().join("d/sub").exists());
    }

    #[test]
    fn freed_space_grows_while_cleaning_not_only_at_the_end() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "d/a", 4);
        put(t.path(), "d/b", 6);
        let root = expand(t.path(), "d").remove(0);
        let found = files(&root, &ALL);
        let tally = Tally::default();
        let mut seen = Vec::new();
        clean(&found, &ALL, &AtomicBool::new(false), &tally, &mut |_| seen.push(tally.bytes.load(Ordering::Relaxed)));
        assert_eq!(seen.len(), 2);
        assert!(seen[0] > 0 && seen[1] == 10, "{seen:?}");
    }

    #[test]
    fn clean_skips_a_folder_swapped_for_a_junction_after_the_scan() {
        let t = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let precious = put(outside.path(), "a", 4);
        put(t.path(), "d/sub/a", 4);
        let root = expand(t.path(), "d").remove(0);
        let found = files(&root, &ALL);
        fs::remove_dir_all(t.path().join("d/sub")).unwrap();
        junction(&t.path().join("d/sub"), outside.path());
        let done = clean(&found, &ALL, &AtomicBool::new(false), &Tally::default(), &mut |_| {});
        assert_eq!(done.files, 0);
        assert!(precious.exists());
    }

    #[test]
    fn clean_stops_when_cancelled_and_counts_locked_files() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = tempfile::tempdir().unwrap();
        let locked = put(t.path(), "d/locked", 2);
        let root = expand(t.path(), "d").remove(0);
        let found = files(&root, &ALL);
        let none = clean(&found, &ALL, &AtomicBool::new(true), &Tally::default(), &mut |_| {});
        assert_eq!(none, Cleaned::default());
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&locked).unwrap();
        let done = clean(&found, &ALL, &AtomicBool::new(false), &Tally::default(), &mut |_| {});
        drop(held);
        assert_eq!(done, Cleaned { files: 0, bytes: 0, skipped: 1 });
    }
}
