//! Batch file renaming: name rules, preview plan, apply and undo.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::str::Chars;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

#[derive(Default, Clone, Copy, PartialEq)]
pub enum CaseMode {
    #[default]
    Keep,
    Lower,
    Upper,
    Title,
}

#[derive(Default, Clone, Copy, PartialEq)]
pub enum ExtMode {
    #[default]
    Keep,
    Lower,
    Upper,
    Replace,
}

#[derive(Clone, PartialEq)]
pub struct Numbering {
    pub enabled: bool,
    pub start: u64,
    pub step: u64,
    pub digits: usize,
    pub at_start: bool,
}

impl Default for Numbering {
    fn default() -> Self {
        Self { enabled: false, start: 1, step: 1, digits: 3, at_start: false }
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct Rules {
    pub find: String,
    pub replace: String,
    pub use_regex: bool,
    pub strip_accents: bool,
    pub case: CaseMode,
    pub prefix: String,
    pub suffix: String,
    pub numbering: Numbering,
    pub ext: ExtMode,
    pub new_ext: String,
}

/// Remove Vietnamese diacritics, composed or decomposed.
pub fn strip_accents(s: &str) -> String {
    const GROUPS: [(char, &str); 7] = [
        ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
        ('e', "èéẻẽẹêềếểễệ"),
        ('i', "ìíỉĩị"),
        ('o', "òóỏõọôồốổỗộơờớởỡợ"),
        ('u', "ùúủũụưừứửữự"),
        ('y', "ỳýỷỹỵ"),
        ('d', "đ"),
    ];
    s.chars()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .map(|c| {
            let low = c.to_lowercase().next().unwrap_or(c);
            match GROUPS.iter().find(|g| g.1.contains(low)) {
                Some(g) if c.is_uppercase() => g.0.to_ascii_uppercase(),
                Some(g) => g.0,
                None => c,
            }
        })
        .collect()
}

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = true;
    for c in s.chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        start = matches!(c, ' ' | '_' | '-' | '.' | '(');
    }
    out
}

/// Text replacement compiled once for a whole batch.
struct Finder(Option<(regex::Regex, String)>);

impl Finder {
    fn new(rules: &Rules) -> Result<Self, String> {
        if !rules.use_regex || rules.find.is_empty() {
            return Ok(Self(None));
        }
        let re = regex::Regex::new(&rules.find).map_err(|e| e.to_string())?;
        // "$1_x" would otherwise name a group called "1_x" and expand to nothing.
        let group = regex::Regex::new(r"\$\$|\$(\d+)").expect("static pattern");
        let replace = group.replace_all(&rules.replace, |c: &regex::Captures| match c.get(1) {
            Some(n) => format!("${{{}}}", n.as_str()),
            None => "$$".to_string(),
        });
        Ok(Self(Some((re, replace.into_owned()))))
    }
}

/// The new name, and whether the rules left nothing before the extension.
fn build_name(file_name: &str, rules: &Rules, finder: &Finder, index: usize) -> (String, bool) {
    let path = Path::new(file_name);
    let mut stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut ext = path.extension().map(|s| s.to_string_lossy().into_owned());

    if let Some((re, replace)) = &finder.0 {
        stem = re.replace_all(&stem, replace.as_str()).into_owned();
    } else if !rules.find.is_empty() {
        stem = stem.replace(&rules.find, &rules.replace);
    }
    if rules.strip_accents {
        stem = strip_accents(&stem);
    }
    stem = match rules.case {
        CaseMode::Keep => stem,
        CaseMode::Lower => stem.to_lowercase(),
        CaseMode::Upper => stem.to_uppercase(),
        CaseMode::Title => title_case(&stem),
    };
    stem = format!("{}{}{}", rules.prefix, stem, rules.suffix);
    let n = &rules.numbering;
    if n.enabled {
        let value = n.start.saturating_add(n.step.saturating_mul(index as u64));
        let number = format!("{:0width$}", value, width = n.digits.min(20));
        stem = if n.at_start { number + &stem } else { stem + &number };
    }
    ext = match rules.ext {
        ExtMode::Keep => ext,
        ExtMode::Lower => ext.map(|e| e.to_lowercase()),
        ExtMode::Upper => ext.map(|e| e.to_uppercase()),
        ExtMode::Replace => Some(rules.new_ext.trim().trim_start_matches('.').to_string()).filter(|e| !e.is_empty()),
    };
    let emptied = stem.is_empty();
    match ext {
        Some(e) => (format!("{stem}.{e}"), emptied),
        None => (stem, emptied),
    }
}

/// New name for one file; `Err` means the regular expression is invalid.
#[cfg(test)]
pub fn new_name(file_name: &str, rules: &Rules, index: usize) -> Result<String, String> {
    Ok(build_name(file_name, rules, &Finder::new(rules)?, index).0)
}

/// Whether Windows accepts `name` as a file name.
pub fn valid_name(name: &str) -> bool {
    if name.is_empty() || name.encode_utf16().count() > 255 || name.ends_with(['.', ' ']) {
        return false;
    }
    if name.chars().any(|c| c < ' ' || "<>:\"/\\|?*".contains(c)) {
        return false;
    }
    let base = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && matches!(base.as_bytes()[3], b'1'..=b'9');
    !(numbered || matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL"))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Ok,
    Unchanged,
    Invalid,
    Duplicate,
    Exists,
    Missing,
}

#[derive(Clone)]
pub struct Row {
    pub from: PathBuf,
    pub to: PathBuf,
    /// The name as the rules produced it, even when it cannot form a path.
    pub new_name: String,
    pub status: Status,
}

#[derive(Default)]
pub struct Outcome {
    pub done: Vec<(PathBuf, PathBuf)>,
    pub failed: Vec<(PathBuf, String)>,
}

/// Case-insensitive ordering that compares runs of digits by value.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn number(it: &mut Peekable<Chars>) -> String {
        let mut s = String::new();
        while let Some(c) = it.next_if(char::is_ascii_digit) {
            s.push(c);
        }
        s.trim_start_matches('0').to_string()
    }
    let (la, lb) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (la.chars().peekable(), lb.chars().peekable());
    loop {
        let order = match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let (m, n) = (number(&mut x), number(&mut y));
                m.len().cmp(&n.len()).then_with(|| m.cmp(&n))
            }
            (Some(c), Some(d)) => {
                x.next();
                y.next();
                c.cmp(&d)
            }
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

pub struct Collected {
    pub files: Vec<PathBuf>,
    /// Folders and entries that could not be read.
    pub unreadable: usize,
}

/// A folder path as typed or pasted ("Copy as path" adds quotes; a bare "D:" means its root).
pub fn clean_root(typed: &str) -> PathBuf {
    let mut s = typed.trim().trim_matches('"').trim().to_string();
    if s.len() == 2 && s.ends_with(':') {
        s.push('\\');
    }
    PathBuf::from(s)
}

fn hidden_or_system(entry: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    entry.metadata().is_ok_and(|m| m.file_attributes() & 0x6 != 0)
}

/// Files under `root` matching any pattern (all when empty), in natural order. Links, hidden and
/// system entries are skipped. `None` when cancelled or when `root` cannot be read.
pub fn collect_files(root: &Path, subfolders: bool, patterns: &[String], cancel: &AtomicBool) -> Option<Collected> {
    let mut files = Vec::new();
    let mut unreadable = 0;
    let mut stack = Vec::new();
    let mut next = Some(std::fs::read_dir(root).ok()?);
    while let Some(entries) = next.take() {
        for entry in entries {
            if cancel.load(AtomicOrdering::Relaxed) {
                return None;
            }
            let Ok((entry, kind)) = entry.and_then(|e| e.file_type().map(|k| (e, k))) else {
                unreadable += 1;
                continue;
            };
            if kind.is_symlink() || hidden_or_system(&entry) {
                continue;
            }
            if kind.is_dir() {
                if subfolders {
                    stack.push(entry.path());
                }
            } else {
                let name = entry.file_name().to_string_lossy().into_owned();
                if patterns.is_empty() || patterns.iter().any(|p| crate::scan::wildcard(p, &name)) {
                    files.push(entry.path());
                }
            }
        }
        while let Some(dir) = stack.pop() {
            match std::fs::read_dir(dir) {
                Ok(entries) => {
                    next = Some(entries);
                    break;
                }
                Err(_) => unreadable += 1,
            }
        }
    }
    if cancel.load(AtomicOrdering::Relaxed) {
        return None;
    }
    files.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    Some(Collected { files, unreadable })
}

fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Only a definite "not found" counts as free.
fn exists(path: &Path) -> bool {
    !matches!(std::fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// Preview of what `apply` would do, one row per file.
pub fn plan(files: &[PathBuf], rules: &Rules) -> Result<Vec<Row>, String> {
    let finder = Finder::new(rules)?;
    let mut rows: Vec<Row> = files
        .iter()
        .enumerate()
        .map(|(i, from)| {
            let old = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let (new, emptied) = build_name(&old, rules, &finder, i);
            let status = if !exists(from) {
                Status::Missing
            } else if new == old {
                Status::Unchanged
            } else if emptied || !valid_name(&new) {
                Status::Invalid
            } else {
                Status::Ok
            };
            Row { from: from.clone(), to: from.with_file_name(&new), new_name: new, status }
        })
        .collect();

    let mut targets: HashMap<String, usize> = HashMap::new();
    for r in rows.iter().filter(|r| r.status == Status::Ok) {
        *targets.entry(key(&r.to)).or_default() += 1;
    }
    for r in rows.iter_mut().filter(|r| r.status == Status::Ok) {
        if targets[&key(&r.to)] > 1 {
            r.status = Status::Duplicate;
        }
    }
    // An occupied target is fine only if its occupant is itself moving away. A row that turns
    // out to be stuck also blocks the one row waiting for its name.
    let ok = |r: &&(usize, &Row)| r.1.status == Status::Ok;
    let moving: HashSet<String> = rows.iter().enumerate().collect::<Vec<_>>().iter().filter(ok).map(|r| key(&r.1.from)).collect();
    let claimant: HashMap<String, usize> = rows.iter().enumerate().collect::<Vec<_>>().iter().filter(ok).map(|r| (key(&r.1.to), r.0)).collect();
    let mut stuck: Vec<usize> = claimant.values().copied().filter(|&i| !moving.contains(&key(&rows[i].to)) && exists(&rows[i].to)).collect();
    while let Some(i) = stuck.pop() {
        if rows[i].status != Status::Ok {
            continue;
        }
        rows[i].status = Status::Exists;
        if let Some(&waiting) = claimant.get(&key(&rows[i].from)) {
            stuck.push(waiting);
        }
    }
    Ok(rows)
}

/// Rename that fails instead of replacing an existing file.
fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    fn wide(path: &Path) -> std::io::Result<Vec<u16>> {
        let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
        // Long paths need the verbatim prefix.
        if units.len() >= 240 && !path.as_os_str().to_string_lossy().starts_with(r"\\?\") {
            let full = std::path::absolute(path)?;
            let text: Vec<u16> = full.as_os_str().encode_wide().collect();
            let unc = full.to_string_lossy().starts_with(r"\\");
            let prefix = if unc { r"\\?\UNC\" } else { r"\\?\" };
            units = prefix.encode_utf16().chain(text.into_iter().skip(if unc { 2 } else { 0 })).collect();
        }
        units.push(0);
        Ok(units)
    }
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: both buffers are NUL-terminated and outlive the call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Temporary name that still shows which file it was, within the 255-unit name limit.
fn temp_name(from: &Path, index: usize) -> PathBuf {
    let suffix = format!(".vtren-{}-{index}.tmp", std::process::id());
    let mut name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    while name.encode_utf16().count() + suffix.len() > 255 {
        name.pop();
    }
    from.with_file_name(name + &suffix)
}

/// Rename every `Ok` row without ever replacing an existing file. Chains run from their free
/// end; only true cycles (swaps) go through a temporary name, and each is all or nothing.
pub fn apply(rows: &[Row]) -> Outcome {
    let mut out = Outcome::default();
    let mut claimed = HashSet::new();
    let mut todo: Vec<&Row> = Vec::new();
    for row in rows.iter().filter(|r| r.status == Status::Ok) {
        if claimed.insert(key(&row.to)) {
            todo.push(row);
        } else {
            out.failed.push((row.from.clone(), "target already exists".into()));
        }
    }
    let by_source: HashMap<String, usize> = todo.iter().enumerate().map(|(i, r)| (key(&r.from), i)).collect();
    // The row that has to move out of the way before row `i` can run.
    let next: Vec<Option<usize>> = todo.iter().enumerate().map(|(i, r)| by_source.get(&key(&r.to)).copied().filter(|&j| j != i)).collect();
    let mut previous = vec![None; todo.len()];
    for (i, n) in next.iter().enumerate() {
        if let Some(j) = *n {
            previous[j] = Some(i);
        }
    }

    let mut visited = vec![false; todo.len()];
    for tail in (0..todo.len()).filter(|&i| next[i].is_none()) {
        let mut at = Some(tail);
        while let Some(i) = at {
            visited[i] = true;
            let row = todo[i];
            match rename_new(&row.from, &row.to) {
                Ok(()) => out.done.push((row.from.clone(), row.to.clone())),
                Err(e) => out.failed.push((row.from.clone(), e.to_string())),
            }
            at = previous[i];
        }
    }

    for start in 0..todo.len() {
        if visited[start] {
            continue;
        }
        let mut cycle = Vec::new();
        let mut i = start;
        while !visited[i] {
            visited[i] = true;
            cycle.push(todo[i]);
            i = next[i].expect("rows left over always form cycles");
        }
        swap_around(&mut out, &cycle, temp_name(&cycle[0].from, start));
    }
    out
}

/// `cycle[k]` moves onto the name `cycle[k + 1]` holds, and the last one onto the first.
fn swap_around(out: &mut Outcome, cycle: &[&Row], temp: PathBuf) {
    let first = cycle[0];
    let mut steps = vec![(first.from.as_path(), temp.as_path())];
    steps.extend(cycle[1..].iter().rev().map(|r| (r.from.as_path(), r.to.as_path())));
    steps.push((temp.as_path(), first.to.as_path()));

    let mut failure = None;
    let mut taken = 0;
    for (from, to) in &steps {
        if let Err(e) = rename_new(from, to) {
            failure = Some(e.to_string());
            break;
        }
        taken += 1;
    }
    let Some(mut why) = failure else {
        out.done.extend(cycle.iter().map(|r| (r.from.clone(), r.to.clone())));
        return;
    };
    for (from, to) in steps[..taken].iter().rev() {
        if rename_new(to, from).is_err() {
            why = format!("{why}; file kept as {}", to.display());
        }
    }
    out.failed.extend(cycle.iter().map(|r| (r.from.clone(), why.clone())));
}

/// Reverse a finished batch.
pub fn undo(done: &[(PathBuf, PathBuf)]) -> Outcome {
    let rows: Vec<Row> = done.iter().map(|(from, to)| Row { from: to.clone(), to: from.clone(), new_name: String::new(), status: Status::Ok }).collect();
    apply(&rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn name(n: &str, r: &Rules) -> String { new_name(n, r, 0).unwrap() }

    #[test]
    fn default_rules_change_nothing() {
        for n in ["a.txt", ".gitignore", "no_ext", "a.tar.gz"] {
            assert_eq!(name(n, &Rules::default()), n);
        }
    }

    #[test]
    fn strips_composed_and_decomposed_vietnamese() {
        assert_eq!(strip_accents("Đường đi Huế"), "Duong di Hue");
        assert_eq!(strip_accents("e\u{0302}\u{0301}"), "e");
    }

    #[test]
    fn rules_apply_in_order_to_stem_only() {
        let r = Rules {
            find: "ảnh".into(),
            replace: "hình đẹp".into(),
            strip_accents: true,
            case: CaseMode::Title,
            prefix: "x_".into(),
            suffix: "_y".into(),
            numbering: Numbering { enabled: true, start: 5, step: 2, digits: 3, at_start: false },
            ..Default::default()
        };
        assert_eq!(new_name("ảnh.JPG", &r, 1).unwrap(), "x_Hinh Dep_y007.JPG");
    }

    #[test]
    fn regex_groups_and_bad_regex() {
        let r = Rules { find: r"(\d+)-(\d+)".into(), replace: "$2-$1".into(), use_regex: true, ..Default::default() };
        assert_eq!(name("12-34.txt", &r), "34-12.txt");
        let bad = Rules { find: "(".into(), use_regex: true, ..Default::default() };
        assert!(new_name("a.txt", &bad, 0).is_err());
    }

    #[test]
    fn numbered_group_followed_by_underscore_still_means_the_group() {
        let r = Rules { find: r"(a)(b)".into(), replace: "$2_$1x$$".into(), use_regex: true, ..Default::default() };
        assert_eq!(name("ab.txt", &r), "b_ax$.txt");
    }

    #[test]
    fn extension_modes() {
        let r = |ext, e: &str| Rules { ext, new_ext: e.into(), ..Default::default() };
        assert_eq!(name("a.JPG", &r(ExtMode::Lower, "")), "a.jpg");
        assert_eq!(name("a.jpg", &r(ExtMode::Replace, ".png")), "a.png");
        assert_eq!(name("a.jpg", &r(ExtMode::Replace, "")), "a");
    }

    #[test]
    fn windows_name_validity() {
        for bad in ["", "a<b", "a:b", "a/b", "end.", "end ", "CON", "con.txt", "LPT1.log"] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(!valid_name(&"a".repeat(256)));
        assert!(valid_name("Tệp 1.txt"));
    }

    fn touch(d: &Path, n: &str) -> PathBuf {
        let p = d.join(n);
        std::fs::write(&p, n).unwrap();
        p
    }
    fn read(p: PathBuf) -> String { std::fs::read_to_string(p).unwrap() }
    fn row(d: &Path, a: &str, b: &str) -> Row { Row { from: d.join(a), to: d.join(b), new_name: b.into(), status: Status::Ok } }
    fn names(d: &Path) -> Vec<String> {
        let mut n: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        n.sort();
        n
    }

    #[test]
    fn natural_order() {
        use std::cmp::Ordering::*;
        assert_eq!(natural_cmp("img2", "IMG10"), Less);
        assert_eq!(natural_cmp("a010", "a9"), Greater);
        assert_eq!(natural_cmp("x", "x"), Equal);
    }

    #[test]
    fn collect_filters_and_recurses() {
        let t = tempfile::tempdir().unwrap();
        touch(t.path(), "img10.jpg");
        touch(t.path(), "img2.jpg");
        touch(t.path(), "a.txt");
        std::fs::create_dir(t.path().join("sub")).unwrap();
        touch(&t.path().join("sub"), "c.jpg");
        let c = AtomicBool::new(false);
        let p = vec!["*.jpg".to_string()];
        let flat = collect_files(t.path(), false, &p, &c).unwrap().files;
        assert_eq!(flat, vec![t.path().join("img2.jpg"), t.path().join("img10.jpg")]);
        assert_eq!(collect_files(t.path(), true, &p, &c).unwrap().files.len(), 3);
        assert_eq!(collect_files(t.path(), false, &[], &c).unwrap().files.len(), 3);
    }

    #[test]
    fn plan_flags_duplicates_existing_and_missing() {
        let t = tempfile::tempdir().unwrap();
        let a = touch(t.path(), "a1.txt");
        let b = touch(t.path(), "a2.txt");
        touch(t.path(), "keep.txt");
        let r = Rules { find: r"a\d".into(), replace: "same".into(), use_regex: true, ..Default::default() };
        assert!(plan(&[a.clone(), b], &r).unwrap().iter().all(|x| x.status == Status::Duplicate));
        let r = Rules { find: "a1".into(), replace: "keep".into(), ..Default::default() };
        assert_eq!(plan(&[a], &r).unwrap()[0].status, Status::Exists);
        assert_eq!(plan(&[t.path().join("gone.txt")], &r).unwrap()[0].status, Status::Missing);
    }

    #[test]
    fn plan_allows_chains_only_while_the_blocker_moves() {
        let t = tempfile::tempdir().unwrap();
        let one = touch(t.path(), "1.txt");
        let two = touch(t.path(), "2.txt");
        let r = Rules { numbering: Numbering { enabled: true, start: 2, step: 1, digits: 1, at_start: false }, find: r"\d".into(), use_regex: true, ..Default::default() };
        // 1 -> 2 and 2 -> 3
        assert!(plan(&[one.clone(), two.clone()], &r).unwrap().iter().all(|x| x.status == Status::Ok));
        touch(t.path(), "3.txt");
        assert!(plan(&[one, two], &r).unwrap().iter().all(|x| x.status == Status::Exists));
    }

    #[test]
    fn swap_case_only_and_undo() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        touch(d, "a");
        touch(d, "b");
        touch(d, "c");
        let out = apply(&[row(d, "a", "b"), row(d, "b", "a"), row(d, "c", "C")]);
        assert_eq!((out.done.len(), out.failed.len()), (3, 0));
        assert_eq!((read(d.join("a")), read(d.join("b"))), ("b".into(), "a".into()));
        assert_eq!(names(d), ["C", "a", "b"]);
        assert_eq!(undo(&out.done).failed.len(), 0);
        assert_eq!(read(d.join("a")), "a");
    }

    #[test]
    fn never_overwrites_late_target_and_reports_missing_source() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        touch(d, "a");
        touch(d, "late");
        touch(d, "ok");
        let out = apply(&[row(d, "a", "late"), row(d, "gone", "x"), row(d, "ok", "ok2")]);
        assert_eq!((out.done.len(), out.failed.len()), (1, 2));
        assert_eq!((read(d.join("a")), read(d.join("late"))), ("a".into(), "late".into()));
    }

    #[test]
    fn blocked_chain_leaves_every_file_under_its_old_name() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        touch(d, "1");
        touch(d, "2");
        touch(d, "3");
        let out = apply(&[row(d, "1", "2"), row(d, "2", "3")]);
        assert_eq!((out.done.len(), out.failed.len()), (0, 2));
        assert_eq!((read(d.join("1")), read(d.join("2")), read(d.join("3"))), ("1".into(), "2".into(), "3".into()));
        assert_eq!(std::fs::read_dir(d).unwrap().count(), 3);
    }

    #[test]
    fn late_failure_in_a_chain_strands_nothing() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        touch(d, "1");
        touch(d, "2");
        let out = apply(&[row(d, "1", "2"), row(d, "2", "bad<name")]);
        assert_eq!((out.done.len(), out.failed.len()), (0, 2));
        assert_eq!(names(d), ["1", "2"]);
    }

    #[test]
    fn locked_file_in_a_swap_rolls_the_swap_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        touch(d, "a");
        touch(d, "b");
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.join("b")).unwrap();
        let out = apply(&[row(d, "a", "b"), row(d, "b", "a")]);
        drop(lock);
        assert_eq!((out.done.len(), out.failed.len()), (0, 2));
        assert_eq!(names(d), ["a", "b"]);
        assert_eq!(read(d.join("a")), "a");
    }

    #[test]
    fn os_rename_refuses_to_replace_and_changes_case() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        touch(d, "a");
        touch(d, "b");
        assert!(rename_new(&d.join("a"), &d.join("b")).is_err());
        assert_eq!(read(d.join("b")), "b");
        rename_new(&d.join("a"), &d.join("A")).unwrap();
        assert_eq!(names(d), ["A", "b"]);
        let long = d.join("x".repeat(200));
        std::fs::create_dir(&long).unwrap();
        let deep = touch(&long, &"y".repeat(100));
        rename_new(&deep, &long.join("z".repeat(100))).unwrap();
    }

    #[test]
    fn temporary_name_keeps_the_original() {
        let n = temp_name(Path::new("C:/x/Ảnh.jpg"), 3);
        assert!(n.file_name().unwrap().to_str().unwrap().starts_with("Ảnh.jpg.vtren-"));
        let long = temp_name(&Path::new("C:/x").join("é".repeat(255)), 0);
        assert!(long.file_name().unwrap().to_str().unwrap().encode_utf16().count() <= 255);
    }

    #[test]
    fn collect_skips_hidden_and_reports_failure() {
        let t = tempfile::tempdir().unwrap();
        touch(t.path(), "seen");
        let hidden = touch(t.path(), "desktop.ini");
        assert!(std::process::Command::new("attrib").arg("+h").arg(&hidden).status().unwrap().success());
        let go = AtomicBool::new(false);
        assert_eq!(collect_files(t.path(), false, &[], &go).unwrap().files, vec![t.path().join("seen")]);
        assert!(collect_files(&t.path().join("missing"), false, &[], &go).is_none());
        assert!(collect_files(t.path(), false, &[], &AtomicBool::new(true)).is_none());
    }

    #[test]
    fn empty_stem_is_invalid_and_shown_as_typed() {
        let t = tempfile::tempdir().unwrap();
        let f = touch(t.path(), "abc.txt");
        let r = Rules { find: "abc".into(), ..Default::default() };
        let row = &plan(&[f], &r).unwrap()[0];
        assert_eq!((row.status, row.new_name.as_str()), (Status::Invalid, ".txt"));
    }

    #[test]
    fn long_blocked_chain_plans_quickly() {
        let t = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = (1..=4000).map(|i| touch(t.path(), &format!("{i}.j"))).collect();
        touch(t.path(), "4001.j");
        let r = Rules { find: r"\d+".into(), use_regex: true, numbering: Numbering { enabled: true, start: 2, step: 1, digits: 1, at_start: false }, ..Default::default() };
        let started = std::time::Instant::now();
        assert!(plan(&files, &r).unwrap().iter().all(|x| x.status == Status::Exists));
        assert!(started.elapsed().as_secs_f32() < 3.0, "{:?}", started.elapsed());
    }

    #[test]
    fn typed_folder_paths_are_cleaned() {
        assert_eq!(clean_root(" \"C:\\a b\" "), PathBuf::from("C:\\a b"));
        assert_eq!(clean_root("D:"), PathBuf::from("D:\\"));
    }
}
