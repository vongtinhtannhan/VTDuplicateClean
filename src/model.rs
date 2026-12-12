//! Data shared by the scanner and the user interface.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ScanMode {
    #[default]
    Regular,
    Image,
    Audio,
    Video,
}

impl ScanMode {
    pub fn key(self) -> &'static str {
        match self {
            ScanMode::Regular => "regular mode",
            ScanMode::Image => "image mode",
            ScanMode::Audio => "audio mode",
            ScanMode::Video => "video mode",
        }
    }
}

/// Content comparison types in the same order as the original program's enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HashType {
    ByteToByte,
    #[default]
    Md5,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
    Blake2b256,
    Blake2b512,
    XxHash,
    Crc32,
}

impl HashType {
    pub const ALL: [HashType; 10] = [
        HashType::ByteToByte,
        HashType::Md5,
        HashType::Sha1,
        HashType::Sha256,
        HashType::Sha384,
        HashType::Sha512,
        HashType::Blake2b256,
        HashType::Blake2b512,
        HashType::XxHash,
        HashType::Crc32,
    ];
    pub fn name(self) -> &'static str {
        match self {
            HashType::ByteToByte => "Byte-to-byte",
            HashType::Md5 => "MD5",
            HashType::Sha1 => "SHA-1",
            HashType::Sha256 => "SHA-256",
            HashType::Sha384 => "SHA-384",
            HashType::Sha512 => "SHA-512",
            HashType::Blake2b256 => "Blake2b 256",
            HashType::Blake2b512 => "Blake2b 512",
            HashType::XxHash => "xxHash",
            HashType::Crc32 => "CRC32",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RegContent {
    #[default]
    Same,
    Similar,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizeUnit {
    #[default]
    Bytes,
    KB,
    MB,
    GB,
    TB,
    Percent,
}

impl SizeUnit {
    pub fn name(self) -> &'static str {
        match self {
            SizeUnit::Bytes => "Bytes",
            SizeUnit::KB => "KB",
            SizeUnit::MB => "MB",
            SizeUnit::GB => "GB",
            SizeUnit::TB => "TB",
            SizeUnit::Percent => "%",
        }
    }
    pub fn factor(self) -> u64 {
        match self {
            SizeUnit::Bytes | SizeUnit::Percent => 1,
            SizeUnit::KB => 1024,
            SizeUnit::MB => 1024 * 1024,
            SizeUnit::GB => 1024 * 1024 * 1024,
            SizeUnit::TB => 1024u64 * 1024 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FolderMatch {
    #[default]
    Full,
    Depth,
    FromRoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ImageSim {
    Exact,
    #[default]
    VeryClose,
    Close,
    Good,
    Loose,
    Custom,
    Ignore,
}

impl ImageSim {
    pub const ALL: [ImageSim; 7] = [
        ImageSim::Exact,
        ImageSim::VeryClose,
        ImageSim::Close,
        ImageSim::Good,
        ImageSim::Loose,
        ImageSim::Custom,
        ImageSim::Ignore,
    ];
    pub fn key(self) -> &'static str {
        match self {
            ImageSim::Exact => "exact match",
            ImageSim::VeryClose => "very close match",
            ImageSim::Close => "close match",
            ImageSim::Good => "good match",
            ImageSim::Loose => "loose match",
            ImageSim::Custom => "custom",
            ImageSim::Ignore => "ignore",
        }
    }
    /// Largest Hamming distance (of 64 bits) that still counts as a match. Estimated values.
    pub fn max_distance(self, custom_percent: u32) -> u32 {
        match self {
            ImageSim::Exact => 0,
            ImageSim::VeryClose => 3,
            ImageSim::Close => 6,
            ImageSim::Good => 10,
            ImageSim::Loose => 14,
            ImageSim::Custom => ((100 - custom_percent.min(100)) as f32 / 100.0 * 64.0).round() as u32,
            ImageSim::Ignore => 64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MediaContent {
    /// Exact data (hash of the whole file).
    Exact,
    /// Similar: duration within tolerance and the same media properties.
    #[default]
    Similar,
    /// Ignore content, match by tags and attributes only.
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TagMatch {
    #[default]
    Off,
    DisplayOnly,
    Exact,
    Similar,
    ExactWithBlanks,
}

impl TagMatch {
    pub const ALL: [TagMatch; 5] = [
        TagMatch::Off,
        TagMatch::DisplayOnly,
        TagMatch::Exact,
        TagMatch::Similar,
        TagMatch::ExactWithBlanks,
    ];
    pub fn key(self) -> &'static str {
        match self {
            TagMatch::Off => "none",
            TagMatch::DisplayOnly => "display only",
            TagMatch::Exact => "exact match",
            TagMatch::Similar => "similar text",
            TagMatch::ExactWithBlanks => "exact match including blanks",
        }
    }
}

/// Everything on the Scan criteria tab.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Criteria {
    pub mode: ScanMode,
    // Regular mode
    pub reg_content: RegContent,
    pub hash_type: HashType,
    pub similar_percent: u32,
    // More duplicate options
    pub same_name: bool,
    pub same_ext: bool,
    pub similar_names: bool,
    pub ignore_copy_suffix: bool,
    pub same_size: bool,
    pub size_tol: u64,
    pub size_tol_unit: SizeUnit,
    pub same_created: bool,
    pub created_date_only: bool,
    pub created_tol_secs: u64,
    pub same_modified: bool,
    pub modified_date_only: bool,
    pub modified_tol_secs: u64,
    pub same_drive: bool,
    pub same_folder: bool,
    pub folder_match: FolderMatch,
    pub folder_depth: u32,
    pub ignore_same_folder: bool,
    pub case_sensitive: bool,
    pub text_tolerance: u32,
    // Search filters
    pub all_files: bool,
    pub raw_support: bool,
    pub include: String,
    pub exclude: String,
    pub exclude_folders: bool,
    pub any_size: bool,
    pub min_size: u64,
    pub min_unit: SizeUnit,
    pub max_size: u64,
    pub max_unit: SizeUnit,
    pub ignore_zero: bool,
    pub any_date: bool,
    pub date_created: bool,
    pub date_min: String,
    pub date_max: String,
    pub any_dimensions: bool,
    pub dim_min_w: u32,
    pub dim_min_h: u32,
    pub dim_max_w: u32,
    pub dim_max_h: u32,
    pub count_hardlinks: bool,
    pub exclude_hardlinked: bool,
    // Image mode
    pub image_sim: ImageSim,
    pub image_custom: u32,
    pub find_rotated: bool,
    pub find_flipped: bool,
    pub same_dimensions: bool,
    pub dim_tolerance: u32,
    pub same_aspect: bool,
    pub match_histogram: bool,
    pub group_time_taken: bool,
    pub time_taken_tol: u64,
    // Audio mode
    pub audio_content: MediaContent,
    pub audio_match_length: bool,
    pub audio_length_tol: u64,
    pub tag_title: TagMatch,
    pub tag_artist: TagMatch,
    pub tag_album: TagMatch,
    // Video mode
    pub video_content: MediaContent,
    pub video_match_length: bool,
    pub video_length_tol: u64,
    pub vtag_title: TagMatch,
}

impl Default for Criteria {
    fn default() -> Self {
        Self {
            mode: ScanMode::Regular,
            reg_content: RegContent::Same,
            hash_type: HashType::Md5,
            similar_percent: 90,
            same_name: false,
            same_ext: false,
            similar_names: false,
            ignore_copy_suffix: false,
            same_size: false,
            size_tol: 0,
            size_tol_unit: SizeUnit::Bytes,
            same_created: false,
            created_date_only: false,
            created_tol_secs: 0,
            same_modified: false,
            modified_date_only: false,
            modified_tol_secs: 0,
            same_drive: false,
            same_folder: false,
            folder_match: FolderMatch::Full,
            folder_depth: 1,
            ignore_same_folder: false,
            case_sensitive: false,
            text_tolerance: 2,
            all_files: true,
            raw_support: false,
            include: "*.*".into(),
            exclude: String::new(),
            exclude_folders: false,
            any_size: true,
            min_size: 0,
            min_unit: SizeUnit::KB,
            max_size: 0,
            max_unit: SizeUnit::MB,
            ignore_zero: false,
            any_date: true,
            date_created: false,
            date_min: String::new(),
            date_max: String::new(),
            any_dimensions: true,
            dim_min_w: 0,
            dim_min_h: 0,
            dim_max_w: 10000,
            dim_max_h: 10000,
            count_hardlinks: false,
            exclude_hardlinked: false,
            image_sim: ImageSim::VeryClose,
            image_custom: 90,
            find_rotated: true,
            find_flipped: true,
            same_dimensions: false,
            dim_tolerance: 0,
            same_aspect: true,
            match_histogram: false,
            group_time_taken: false,
            time_taken_tol: 2,
            audio_content: MediaContent::Similar,
            audio_match_length: true,
            audio_length_tol: 2,
            tag_title: TagMatch::DisplayOnly,
            tag_artist: TagMatch::DisplayOnly,
            tag_album: TagMatch::DisplayOnly,
            video_content: MediaContent::Similar,
            video_match_length: true,
            video_length_tol: 5,
            vtag_title: TagMatch::DisplayOnly,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FindDupes {
    No,
    #[default]
    Yes,
    Master,
    External,
    ExternalMaster,
    Internal,
}

impl FindDupes {
    pub const ALL: [FindDupes; 6] = [
        FindDupes::No,
        FindDupes::Yes,
        FindDupes::Master,
        FindDupes::External,
        FindDupes::ExternalMaster,
        FindDupes::Internal,
    ];
    pub fn key(self) -> &'static str {
        match self {
            FindDupes::No => "no",
            FindDupes::Yes => "yes",
            FindDupes::Master => "master",
            FindDupes::External => "external only",
            FindDupes::ExternalMaster => "external master",
            FindDupes::Internal => "internal only",
        }
    }
    pub fn is_master(self) -> bool {
        matches!(self, FindDupes::Master | FindDupes::ExternalMaster)
    }
    pub fn is_external(self) -> bool {
        matches!(self, FindDupes::External | FindDupes::ExternalMaster)
    }
}

/// One row of the "Folders to search" list.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanFolder {
    pub path: String,
    pub included: bool,
    pub protected: bool,
    pub subfolders: bool,
    pub find: FindDupes,
    pub show_remaining: bool,
    /// Name of a virtual folder (offline listing) instead of a real path.
    pub virtual_name: Option<String>,
}

impl Default for ScanFolder {
    fn default() -> Self {
        Self {
            path: String::new(),
            included: true,
            protected: false,
            subfolders: true,
            find: FindDupes::Yes,
            show_remaining: false,
            virtual_name: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LocationOptions {
    pub skip_system: bool,
    pub skip_hidden: bool,
    pub use_ignore_list: bool,
    pub dont_follow_links: bool,
    pub scan_zips: bool,
    pub group_drives: bool,
    pub show_hidden: bool,
}

impl Default for LocationOptions {
    fn default() -> Self {
        Self {
            skip_system: true,
            skip_hidden: false,
            use_ignore_list: true,
            dont_follow_links: true,
            scan_zips: false,
            group_drives: true,
            show_hidden: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileStamp {
    pub size: u64,
    pub created: Option<std::time::SystemTime>,
    pub modified: std::time::SystemTime,
}

impl FileStamp {
    pub fn from_metadata(md: &std::fs::Metadata) -> Option<Self> {
        md.is_file().then_some(())?;
        Some(Self { size: md.len(), created: md.created().ok(), modified: md.modified().ok()? })
    }

    pub fn read(path: &std::path::Path) -> Option<Self> {
        Self::from_metadata(&std::fs::symlink_metadata(path).ok()?)
    }
}

/// One file found by the scan.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FileItem {
    pub path: String,
    pub stamp: Option<FileStamp>,
    pub verification_hash: Option<String>,
    pub name: String,
    pub folder: String,
    pub ext: String,
    pub size: u64,
    pub created: i64,
    pub modified: i64,
    pub drive: String,
    pub root: usize,
    pub group: u32,
    pub marked: bool,
    pub protected: bool,
    pub is_virtual: bool,
    pub hash: String,
    pub width: u32,
    pub height: u32,
    pub duration: f64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub hardlinks: u32,
    pub taken: i64,
    pub bitrate: u32,
    pub similarity: u8,
}

impl FileItem {
    pub fn file_type(&self) -> String {
        if self.ext.is_empty() {
            "File".into()
        } else {
            format!("{} file", self.ext.to_uppercase())
        }
    }
    pub fn depth(&self) -> usize {
        self.folder.matches(['\\', '/']).count()
    }
}

/// A group of duplicate folders.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct FolderGroup {
    pub group: u32,
    pub folders: Vec<DupFolder>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct DupFolder {
    pub path: String,
    pub files: usize,
    pub size: u64,
    pub marked: bool,
}

/// The finished result of a scan.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ScanResult {
    pub dupes: Vec<FileItem>,
    pub uniques: Vec<FileItem>,
    pub folders: Vec<FolderGroup>,
    pub files_scanned: usize,
    pub folders_scanned: usize,
    pub group_count: u32,
    pub date: String,
    pub seconds: f64,
    pub mode_text: String,
    pub type_counts: Vec<(String, usize)>,
    pub skipped: usize,
    pub total_bytes_scanned: u64,
    pub bytes_processed: u64,
}

/// Runtime-only view of a scan. Any mutable access invalidates the derived UI data.
pub struct DisplayResult {
    data: ScanResult,
    summary: std::cell::OnceCell<ResultSummary>,
}

impl From<ScanResult> for DisplayResult {
    fn from(data: ScanResult) -> Self {
        Self { data, summary: Default::default() }
    }
}

impl std::ops::Deref for DisplayResult {
    type Target = ScanResult;
    fn deref(&self) -> &ScanResult { &self.data }
}

impl std::ops::DerefMut for DisplayResult {
    fn deref_mut(&mut self) -> &mut ScanResult {
        self.summary.take();
        &mut self.data
    }
}

#[derive(Default)]
pub struct ResultSummary {
    pub marked: usize,
    pub all_marked_groups: usize,
    pub duplicate_bytes: u64,
    pub unique_bytes: u64,
    pub folder_count: usize,
    pub marked_folder_count: usize,
    pub marked_folders: std::collections::HashSet<String>,
    pub reclaimable: u64,
    pub top_extensions: Vec<(String, usize, u64)>,
}

impl DisplayResult {
    pub fn summary(&self) -> &ResultSummary {
        self.summary.get_or_init(|| ResultSummary::new(&self.data))
    }
}

impl ResultSummary {
    fn new(data: &ScanResult) -> Self {
        use std::collections::HashMap;
        let mut summary = Self::default();
        let mut groups = HashMap::<u32, (usize, usize)>::new();
        let mut folders = HashMap::<String, bool>::new();
        let mut extensions = HashMap::<&str, (usize, u64)>::new();
        for f in &data.dupes {
            summary.duplicate_bytes += f.size;
            summary.marked += usize::from(f.marked);
            *folders.entry(f.folder.to_lowercase()).or_insert(true) &= f.marked;
            let (count, marked) = groups.entry(f.group).or_default();
            if *count > 0 {
                summary.reclaimable = summary.reclaimable.saturating_add(f.size);
                let (n, bytes) = extensions.entry(&f.ext).or_default();
                *n += 1;
                *bytes = bytes.saturating_add(f.size);
            }
            *count += 1;
            *marked += usize::from(f.marked);
        }
        summary.unique_bytes = data.uniques.iter().map(|f| f.size).sum();
        summary.all_marked_groups = groups.values().filter(|(n, m)| *n > 1 && n == m).count();
        summary.marked_folders = folders.into_iter().filter_map(|(k, v)| v.then_some(k)).collect();
        for folder in data.folders.iter().flat_map(|g| &g.folders) {
            summary.folder_count += 1;
            summary.marked_folder_count += usize::from(summary.marked_folders.contains(&folder.path.to_lowercase()));
        }
        let mut labels = HashMap::<String, (usize, u64)>::new();
        for (ext, (count, bytes)) in extensions {
            let label = if ext.is_empty() { "(none)".into() } else { ext.to_uppercase() };
            let total = labels.entry(label).or_default();
            total.0 += count;
            total.1 = total.1.saturating_add(bytes);
        }
        summary.top_extensions = labels.into_iter().map(|(k, (n, bytes))| (k, n, bytes)).collect();
        summary.top_extensions.sort_by(|a,b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        summary.top_extensions.truncate(6);
        summary
    }
}

/// Saved scan (Load & save).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    pub criteria: Criteria,
    pub folders: Vec<ScanFolder>,
    pub location: LocationOptions,
    pub result: Option<ScanResult>,
}

/// An offline listing of a folder that can be scanned later.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct VirtualFolder {
    pub name: String,
    pub source: String,
    pub created: String,
    pub files: Vec<FileItem>,
}

pub fn format_size(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if size < 1024 {
        return format!("{} B", size);
    }
    let mut v = size as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{:.2} {}", v, UNITS[u])
}

pub fn format_time(ts: i64) -> String {
    if ts == 0 {
        return String::new();
    }
    match chrono::DateTime::from_timestamp(ts, 0) {
        Some(d) => d
            .with_timezone(&chrono::Local)
            .format("%d/%m/%Y %H:%M:%S")
            .to_string(),
        None => String::new(),
    }
}

pub fn format_duration(secs: f64) -> String {
    if secs <= 0.0 {
        return String::new();
    }
    let s = secs.round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    const UNITS: [&str; 4] = ["B/s", "KB/s", "MB/s", "GB/s"];
    if !bytes_per_sec.is_finite() || bytes_per_sec <= 0.0 {
        return "0 B/s".into();
    }
    let mut v = bytes_per_sec;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 || v >= 100.0 {
        format!("{:.0} {}", v, UNITS[u])
    } else {
        format!("{:.1} {}", v, UNITS[u])
    }
}

pub fn format_rate(per_sec: f64, unit: &str) -> String {
    if !per_sec.is_finite() || per_sec <= 0.0 {
        return format!("0 {unit}");
    }
    if per_sec >= 100.0 {
        format!("{:.0} {unit}", per_sec)
    } else {
        format!("{:.1} {unit}", per_sec)
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn summary_tracks_edits_and_list_changes() {
        let first = FileItem { size: 12, marked: true, folder: "Folder".into(), ..Default::default() };
        let mut result = DisplayResult::from(ScanResult {
            dupes: vec![first.clone(), FileItem { marked: false, ..first.clone() }],
            uniques: vec![first], ..Default::default()
        });
        let summary = result.summary();
        assert_eq!((summary.marked, summary.duplicate_bytes, summary.unique_bytes), (1, 24, 12));
        assert_eq!(summary.reclaimable, 12);
        assert!(summary.marked_folders.is_empty());
        result.dupes[1].marked = true;
        assert!(result.summary().marked_folders.contains("folder"));
        assert_eq!(result.summary().all_marked_groups, 1);
        result.dupes.pop();
        assert_eq!((result.summary().duplicate_bytes, result.summary().all_marked_groups), (12, 0));
    }
}
