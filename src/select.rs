//! Selection Assistant: rules that mark files in the duplicate list.

use crate::model::FileItem;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GroupMode {
    #[default]
    AllButOneFile,
    AllButOneFolder,
    OnlyOneFile,
    OnlyOneFolder,
    AllButOneSameFolder,
    AllButOneSet,
}

impl GroupMode {
    pub const ALL: [GroupMode; 6] = [
        GroupMode::AllButOneFile,
        GroupMode::AllButOneFolder,
        GroupMode::OnlyOneFile,
        GroupMode::OnlyOneFolder,
        GroupMode::AllButOneSameFolder,
        GroupMode::AllButOneSet,
    ];
    pub fn key(self) -> &'static str {
        match self {
            GroupMode::AllButOneFile => "all but one file in each group",
            GroupMode::AllButOneFolder => "all but one folder in each group",
            GroupMode::OnlyOneFile => "only one file in each group",
            GroupMode::OnlyOneFolder => "only one folder in each group",
            GroupMode::AllButOneSameFolder => "all but one in the same group and folder",
            GroupMode::AllButOneSet => "all but one matching set",
        }
    }
}

/// A preference: which files we'd rather mark (remove).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrefKind {
    LargestSize,
    SmallestSize,
    NewestCreated,
    OldestCreated,
    NewestModified,
    OldestModified,
    LongestName,
    ShortestName,
    LongestFolder,
    ShortestFolder,
    DeepestFolder,
    ShallowestFolder,
    LargestDims,
    SmallestDims,
    LongestDuration,
    ShortestDuration,
    HighestBitrate,
    LowestBitrate,
    ColumnContains,
    ColumnNotContains,
    ColumnStartsWith,
    ColumnHighest,
    ColumnLowest,
}

impl PrefKind {
    pub fn key(self) -> &'static str {
        match self {
            PrefKind::LargestSize => "largest files in each group",
            PrefKind::SmallestSize => "smallest files in each group",
            PrefKind::NewestCreated => "newest date created",
            PrefKind::OldestCreated => "oldest date created",
            PrefKind::NewestModified => "newest date modified",
            PrefKind::OldestModified => "oldest date modified",
            PrefKind::LongestName => "longest file names in each group",
            PrefKind::ShortestName => "shortest file names in each group",
            PrefKind::LongestFolder => "longest folder names in each group",
            PrefKind::ShortestFolder => "shortest folder names in each group",
            PrefKind::DeepestFolder => "deepest folder depth in each group",
            PrefKind::ShallowestFolder => "shallowest folder depth in each group",
            PrefKind::LargestDims => "highest image resolution",
            PrefKind::SmallestDims => "lowest image resolution",
            PrefKind::LongestDuration => "longest duration",
            PrefKind::ShortestDuration => "shortest duration",
            PrefKind::HighestBitrate => "highest bitrate",
            PrefKind::LowestBitrate => "lowest bitrate",
            PrefKind::ColumnContains => "contains",
            PrefKind::ColumnNotContains => "does not contain",
            PrefKind::ColumnStartsWith => "starts with",
            PrefKind::ColumnHighest => "highest or nonblank",
            PrefKind::ColumnLowest => "lowest or blank",
        }
    }
    pub fn uses_text(self) -> bool {
        matches!(self, PrefKind::ColumnContains | PrefKind::ColumnNotContains | PrefKind::ColumnStartsWith | PrefKind::ColumnHighest | PrefKind::ColumnLowest)
    }
}

#[derive(Clone, Debug)]
pub struct Pref {
    pub on: bool,
    pub kind: PrefKind,
    pub column: usize,
    pub text: String,
}

/// Columns the user can pick for text rules.
pub const COLUMNS: [&str; 9] = ["file name", "folder", "drive", "group", "size", "created", "modified", "file type", "hash"];

pub fn column_text(f: &FileItem, col: usize) -> String {
    match col {
        0 => f.name.clone(),
        1 => f.folder.clone(),
        2 => f.drive.clone(),
        3 => f.group.to_string(),
        4 => f.size.to_string(),
        5 => crate::model::format_time(f.created),
        6 => crate::model::format_time(f.modified),
        7 => f.file_type(),
        8 => f.hash.clone(),
        9 => f.title.clone(),
        10 => f.artist.clone(),
        11 => f.album.clone(),
        _ => String::new(),
    }
}

pub struct Assistant {
    pub group_mode: GroupMode,
    pub prefs: Vec<Pref>,
    pub leave_existing: bool,
    pub text_column: usize,
    pub text_pattern: String,
    pub text_whole: bool,
    pub text_case: bool,
    pub text_regex: bool,
    pub text_leave: bool,
    pub loc_folder: String,
    pub loc_subfolders: bool,
    pub loc_mode: usize,
    pub loc_preserve: bool,
    pub open_group: bool,
    pub open_text: bool,
    pub open_location: bool,
    pub last_message: String,
}

impl Default for Assistant {
    fn default() -> Self {
        let kinds = [
            PrefKind::NewestModified,
            PrefKind::OldestModified,
            PrefKind::NewestCreated,
            PrefKind::OldestCreated,
            PrefKind::LongestFolder,
            PrefKind::ShortestFolder,
            PrefKind::LongestName,
            PrefKind::ShortestName,
            PrefKind::DeepestFolder,
            PrefKind::ShallowestFolder,
            PrefKind::SmallestSize,
            PrefKind::LargestSize,
            PrefKind::SmallestDims,
            PrefKind::LargestDims,
            PrefKind::ShortestDuration,
            PrefKind::LongestDuration,
            PrefKind::LowestBitrate,
            PrefKind::HighestBitrate,
            PrefKind::ColumnContains,
            PrefKind::ColumnNotContains,
            PrefKind::ColumnStartsWith,
            PrefKind::ColumnLowest,
            PrefKind::ColumnHighest,
        ];
        Self {
            group_mode: GroupMode::AllButOneFile,
            prefs: kinds.iter().map(|k| Pref { on: false, kind: *k, column: 0, text: String::new() }).collect(),
            leave_existing: false,
            text_column: 0,
            text_pattern: String::new(),
            text_whole: false,
            text_case: false,
            text_regex: false,
            text_leave: true,
            loc_folder: String::new(),
            loc_subfolders: true,
            loc_mode: 0,
            loc_preserve: false,
            open_group: true,
            open_text: false,
            open_location: false,
            last_message: String::new(),
        }
    }
}

/// Score of a file under one preference: higher means "rather mark this one".
fn pref_score(p: &Pref, f: &FileItem) -> f64 {
    let t = |s: &str| s.to_lowercase();
    match p.kind {
        PrefKind::LargestSize => f.size as f64,
        PrefKind::SmallestSize => -(f.size as f64),
        PrefKind::NewestCreated => f.created as f64,
        PrefKind::OldestCreated => -(f.created as f64),
        PrefKind::NewestModified => f.modified as f64,
        PrefKind::OldestModified => -(f.modified as f64),
        PrefKind::LongestName => f.name.chars().count() as f64,
        PrefKind::ShortestName => -(f.name.chars().count() as f64),
        PrefKind::LongestFolder => f.folder.chars().count() as f64,
        PrefKind::ShortestFolder => -(f.folder.chars().count() as f64),
        PrefKind::DeepestFolder => f.depth() as f64,
        PrefKind::ShallowestFolder => -(f.depth() as f64),
        PrefKind::LargestDims => (f.width as f64) * (f.height as f64),
        PrefKind::SmallestDims => -((f.width as f64) * (f.height as f64)),
        PrefKind::LongestDuration => f.duration,
        PrefKind::ShortestDuration => -f.duration,
        PrefKind::HighestBitrate => f.bitrate as f64,
        PrefKind::LowestBitrate => -(f.bitrate as f64),
        PrefKind::ColumnContains => t(&column_text(f, p.column)).contains(&t(&p.text)) as i32 as f64,
        PrefKind::ColumnNotContains => (!t(&column_text(f, p.column)).contains(&t(&p.text))) as i32 as f64,
        PrefKind::ColumnStartsWith => t(&column_text(f, p.column)).starts_with(&t(&p.text)) as i32 as f64,
        // Text ordering handled in compare(); score unused.
        PrefKind::ColumnHighest | PrefKind::ColumnLowest => 0.0,
    }
}

/// Ordering of two files by the active preferences: Greater = rather mark `a`.
fn compare(prefs: &[Pref], a: &FileItem, b: &FileItem) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    for p in prefs.iter().filter(|p| p.on) {
        let o = match p.kind {
            PrefKind::ColumnHighest => column_text(a, p.column).to_lowercase().cmp(&column_text(b, p.column).to_lowercase()),
            PrefKind::ColumnLowest => column_text(b, p.column).to_lowercase().cmp(&column_text(a, p.column).to_lowercase()),
            _ => pref_score(p, a).partial_cmp(&pref_score(p, b)).unwrap_or(Ordering::Equal),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

fn set_key(prefs: &[Pref], f: &FileItem) -> Vec<String> {
    prefs
        .iter()
        .filter(|p| p.on)
        .map(|p| match p.kind {
            PrefKind::ColumnHighest | PrefKind::ColumnLowest => column_text(f, p.column).to_lowercase(),
            _ => format!("{:.3}", pref_score(p, f)),
        })
        .collect()
}

/// Apply "Mark by group" to the files at `scope` (indices into `files`).
pub fn mark_by_group(files: &mut [FileItem], scope: &[usize], a: &Assistant) -> usize {
    let mut groups: HashMap<u32, Vec<usize>> = HashMap::new();
    for &i in scope {
        groups.entry(files[i].group).or_default().push(i);
    }
    let mut count = 0;
    for (_, mut idx) in groups {
        // Sort so the file we'd most like to keep is first (least preferred to mark).
        idx.sort_by(|&x, &y| compare(&a.prefs, &files[x], &files[y]).then(x.cmp(&y)));
        let mut to_mark: Vec<usize> = Vec::new();
        match a.group_mode {
            GroupMode::AllButOneFile => {
                let keep = idx.iter().copied().find(|&i| !files[i].marked || !a.leave_existing).unwrap_or(idx[0]);
                to_mark = idx.iter().copied().filter(|&i| i != keep).collect();
            }
            GroupMode::OnlyOneFile => {
                if let Some(&last) = idx.last() {
                    to_mark.push(last);
                }
            }
            GroupMode::AllButOneSameFolder => {
                let mut seen: HashMap<String, bool> = HashMap::new();
                for &i in &idx {
                    let k = files[i].folder.to_lowercase();
                    if seen.insert(k, true).is_some() {
                        to_mark.push(i);
                    }
                }
            }
            GroupMode::AllButOneFolder | GroupMode::OnlyOneFolder => {
                let mut folders: Vec<String> = Vec::new();
                for &i in &idx {
                    let k = files[i].folder.to_lowercase();
                    if !folders.contains(&k) {
                        folders.push(k);
                    }
                }
                if folders.len() > 1 {
                    let chosen: Vec<String> = if a.group_mode == GroupMode::AllButOneFolder { folders[1..].to_vec() } else { vec![folders.last().unwrap().clone()] };
                    to_mark = idx.iter().copied().filter(|&i| chosen.contains(&files[i].folder.to_lowercase())).collect();
                }
            }
            GroupMode::AllButOneSet => {
                let mut sets: Vec<Vec<String>> = Vec::new();
                for &i in &idx {
                    let k = set_key(&a.prefs, &files[i]);
                    if !sets.contains(&k) {
                        sets.push(k);
                    }
                }
                if sets.len() > 1 {
                    let keep = sets[0].clone();
                    to_mark = idx.iter().copied().filter(|&i| set_key(&a.prefs, &files[i]) != keep).collect();
                }
            }
        }
        for &i in &idx {
            let want = to_mark.contains(&i);
            if files[i].protected || files[i].is_virtual {
                continue;
            }
            if want && !files[i].marked {
                files[i].marked = true;
                count += 1;
            } else if !want && files[i].marked && !a.leave_existing {
                files[i].marked = false;
            }
        }
    }
    count
}

pub fn mark_by_text(files: &mut [FileItem], scope: &[usize], a: &Assistant, mark: bool) -> Result<usize, String> {
    let re = if a.text_regex {
        let pat = if a.text_whole { format!("^(?:{})$", a.text_pattern) } else { a.text_pattern.clone() };
        Some(regex::RegexBuilder::new(&pat).case_insensitive(!a.text_case).build().map_err(|e| e.to_string())?)
    } else {
        None
    };
    let needle = if a.text_case { a.text_pattern.clone() } else { a.text_pattern.to_lowercase() };
    let mut count = 0;
    for &i in scope {
        let txt = column_text(&files[i], a.text_column);
        let hit = match &re {
            Some(r) => r.is_match(&txt),
            None => {
                let t = if a.text_case { txt } else { txt.to_lowercase() };
                if a.text_whole { t == needle } else { t.contains(&needle) }
            }
        };
        if files[i].protected || files[i].is_virtual {
            continue;
        }
        if hit {
            if files[i].marked != mark {
                files[i].marked = mark;
                count += 1;
            }
        } else if !a.text_leave {
            files[i].marked = !mark;
        }
    }
    Ok(count)
}

fn in_folder(f: &FileItem, folder: &str, sub: bool) -> bool {
    let a = f.folder.to_lowercase().trim_end_matches(['\\', '/']).to_string();
    let b = folder.to_lowercase().trim_end_matches(['\\', '/']).to_string();
    a == b || (sub && a.starts_with(&format!("{}\\", b)))
}

/// Mark by location. mode 0: mark files outside the folder that duplicate files inside it;
/// mode 1: mark files inside the folder that have duplicates elsewhere.
pub fn mark_by_location(files: &mut [FileItem], scope: &[usize], a: &Assistant) -> usize {
    let mut groups: HashMap<u32, Vec<usize>> = HashMap::new();
    for &i in scope {
        groups.entry(files[i].group).or_default().push(i);
    }
    let mut count = 0;
    for (_, idx) in groups {
        let inside: Vec<usize> = idx.iter().copied().filter(|&i| in_folder(&files[i], &a.loc_folder, a.loc_subfolders)).collect();
        let outside: Vec<usize> = idx.iter().copied().filter(|&i| !in_folder(&files[i], &a.loc_folder, a.loc_subfolders)).collect();
        if inside.is_empty() || outside.is_empty() {
            continue;
        }
        let (mark, keep) = if a.loc_mode == 0 { (outside, inside) } else { (inside, outside) };
        for i in mark {
            if !files[i].protected && !files[i].is_virtual && !files[i].marked {
                files[i].marked = true;
                count += 1;
            }
        }
        if a.loc_preserve {
            for i in keep {
                files[i].marked = false;
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(group: u32, folder: &str, name: &str, size: u64, modified: i64) -> FileItem {
        FileItem { group, folder: folder.into(), name: name.into(), path: format!(r"{}\{}", folder, name), size, modified, ..Default::default() }
    }

    fn sample() -> Vec<FileItem> {
        vec![
            f(1, r"C:\a", "x.jpg", 10, 100),
            f(1, r"C:\b", "x.jpg", 10, 300),
            f(1, r"C:\c\deep", "x - Copy.jpg", 10, 200),
            f(2, r"C:\a", "y.txt", 5, 50),
            f(2, r"C:\a", "y2.txt", 5, 60),
        ]
    }

    #[test]
    fn all_but_one_newest_marked() {
        let mut files = sample();
        let mut a = Assistant::default();
        a.prefs.iter_mut().find(|p| p.kind == PrefKind::NewestModified).unwrap().on = true;
        let scope: Vec<usize> = (0..files.len()).collect();
        mark_by_group(&mut files, &scope, &a);
        // Group 1 keeps the oldest (modified 100), marks the other two.
        assert!(!files[0].marked && files[1].marked && files[2].marked);
        assert_eq!(files.iter().filter(|f| f.group == 2 && !f.marked).count(), 1);
    }

    #[test]
    fn only_one_and_same_folder() {
        let mut files = sample();
        let mut a = Assistant { group_mode: GroupMode::AllButOneSameFolder, ..Default::default() };
        let scope: Vec<usize> = (0..files.len()).collect();
        mark_by_group(&mut files, &scope, &a);
        // Group 1 has three folders: nothing marked. Group 2 shares a folder: one marked.
        assert_eq!(files.iter().filter(|f| f.marked).count(), 1);
        a.group_mode = GroupMode::OnlyOneFile;
        let mut files = sample();
        mark_by_group(&mut files, &scope, &a);
        assert_eq!(files.iter().filter(|f| f.marked).count(), 2);
    }

    #[test]
    fn text_and_location() {
        let mut files = sample();
        let a = Assistant { text_pattern: "copy".into(), ..Default::default() };
        let scope: Vec<usize> = (0..files.len()).collect();
        assert_eq!(mark_by_text(&mut files, &scope, &a, true).unwrap(), 1);
        assert!(files[2].marked);
        let mut files = sample();
        let a = Assistant { loc_folder: r"C:\a".into(), loc_mode: 0, ..Default::default() };
        mark_by_location(&mut files, &scope, &a);
        assert!(files[1].marked && files[2].marked && !files[0].marked);
    }

    #[test]
    fn protected_never_marked() {
        let mut files = sample();
        for x in files.iter_mut() {
            x.protected = true;
        }
        let a = Assistant::default();
        let scope: Vec<usize> = (0..files.len()).collect();
        mark_by_group(&mut files, &scope, &a);
        assert!(files.iter().all(|f| !f.marked));
    }
}
