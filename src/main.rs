#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hashing;
mod holo_hud;
mod holo_nova;
mod holo_themes;
mod hologram;
mod i18n;
mod icons;
mod junk;
mod junk_rules;
mod junk_win;
mod listing;
mod media;
mod model;
mod motion;
mod ops;
mod portable;
mod rename;
mod scan;
mod select;
mod sysmon;
mod tab_criteria;
mod tab_folders;
mod tab_home;
mod tab_junk;
mod tab_listing;
mod tab_location;
mod tab_removal;
mod tab_rename;
mod tab_results;
mod tab_scan;
mod tab_settings;
mod tab_tools;
mod tab_usage;
mod theme;
mod usage;

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, RichText, Stroke};
use icons::Icon;
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub type ThumbQueue = Arc<Mutex<Vec<(String, Option<egui::ColorImage>)>>>;

#[cfg(windows)]
mod platform {
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const MB_ICONASTERISK: u32 = 0x0000_0040;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(es_flags: u32) -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn MessageBeep(u_type: u32) -> i32;
    }

    pub fn set_prevent_sleep(prevent: bool) {
        let flags = if prevent { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        unsafe {
            SetThreadExecutionState(flags);
        }
    }

    pub fn play_notification_sound() {
        unsafe {
            MessageBeep(MB_ICONASTERISK);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn set_prevent_sleep(_prevent: bool) {}
    pub fn play_notification_sound() {}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum MainTab {
    Home,
    Criteria,
    Location,
    #[default]
    Scan,
    Duplicates,
    Uniques,
    Folders,
    Removal,
    Tools,
    Settings,
}

/// Settings saved between runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: String,
    pub show_toolbar: bool,
    pub confirm_exit: bool,
    pub suppress_prompts: bool,
    pub show_last_results: bool,
    pub sounds: bool,
    pub check_updates: bool,
    pub auto_hide_single: bool,
    pub direct_delete: bool,
    pub internal_viewers: bool,
    pub zip_space_mb: u32,
    pub hash_cache: bool,
    pub log_to_file: bool,
    pub theme: usize,
    pub zoom: f32,
    pub motion_reduced: bool,
    pub cosmic_bg: bool,
    /// Index into `hologram::STYLES`.
    pub scan_effect: usize,
    pub sidebar_collapsed: bool,
    pub find_dup_folders: bool,
    pub prevent_sleep: bool,
    pub goto_results: bool,
    pub presets: Vec<(String, String)>,
    pub ignore_list: Vec<String>,
    pub last_tab: MainTab,
    pub alt_rows: bool,
    pub alt_groups: bool,
    pub grouped_list: bool,
    pub thumbnails: bool,
    pub preview_column: bool,
    pub auto_mark_subfolders: bool,
    pub recycle: bool,
    pub via_shell: bool,
    pub skip_problems: bool,
    pub remove_empty: bool,
    pub protect_system: bool,
    pub move_dest: String,
    pub move_mode: usize,
    pub move_prefix: String,
    pub move_template: String,
    pub move_default: String,
    pub overwrite: bool,
    pub rename_prefix: String,
    pub rename_suffix: String,
    pub relative_link: bool,
    pub batch_template: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: i18n::DEFAULT_LANGUAGE.into(),
            show_toolbar: false,
            confirm_exit: true,
            suppress_prompts: false,
            show_last_results: true,
            sounds: true,
            check_updates: false,
            auto_hide_single: true,
            direct_delete: false,
            internal_viewers: true,
            zip_space_mb: 1024,
            hash_cache: true,
            log_to_file: true,
            theme: 0,
            zoom: 1.0,
            motion_reduced: false,
            cosmic_bg: true,
            scan_effect: 2,
            sidebar_collapsed: false,
            find_dup_folders: true,
            prevent_sleep: false,
            goto_results: false,
            presets: default_presets(),
            ignore_list: vec![],
            last_tab: MainTab::Scan,
            alt_rows: true,
            alt_groups: true,
            grouped_list: true,
            thumbnails: false,
            preview_column: false,
            auto_mark_subfolders: true,
            recycle: true,
            via_shell: false,
            skip_problems: true,
            remove_empty: false,
            protect_system: true,
            move_dest: String::new(),
            move_mode: 1,
            move_prefix: String::new(),
            move_template: "{Year}\\{Month}".into(),
            move_default: "Unknown".into(),
            overwrite: false,
            rename_prefix: String::new(),
            rename_suffix: "_dup{group}".into(),
            relative_link: false,
            batch_template: "echo \"{path}\"".into(),
        }
    }
}

pub fn default_presets() -> Vec<(String, String)> {
    vec![
        ("Images".into(), "*.jpg;*.jpeg;*.png;*.gif;*.bmp;*.tif;*.tiff;*.webp;*.heic".into()),
        ("Audio / Music".into(), "*.mp3;*.wav;*.wma;*.ogg;*.flac;*.m4a;*.aac".into()),
        ("Video".into(), "*.mp4;*.avi;*.mkv;*.mov;*.wmv;*.mpg;*.mpeg;*.flv;*.webm".into()),
        ("Documents".into(), "*.doc*;*.xls*;*.ppt*;*.pdf;*.txt;*.rtf;*.odt;*.ods".into()),
        ("Archive".into(), "*.zip;*.rar;*.7z;*.tar;*.gz".into()),
    ]
}

/// State saved between runs (settings + current scan setup).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Saved {
    pub settings: Settings,
    pub criteria: Criteria,
    pub folders: Vec<ScanFolder>,
    pub location: LocationOptions,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MarkFilter {
    #[default]
    None,
    Marked,
    NotMarked,
    GroupHasMark,
    GroupNoMarks,
    GroupSomeMarks,
    GroupAllMarked,
    Protected,
}

/// View state for one results list (duplicate files or remaining files).
#[derive(Default)]
pub struct ListView {
    pub selected: HashSet<usize>,
    pub last_clicked: Option<usize>,
    pub sort_col: Option<usize>,
    pub sort_asc: bool,
    pub mark_filter: MarkFilter,
    pub text_filter: Option<(usize, String)>,
    pub path_filter: Option<String>,
    pub group_filter: Option<u32>,
    pub type_filter: Option<String>,
    pub whole_group: bool,
    pub find_open: bool,
    pub find_text: String,
    pub find_col: usize,
    pub find_case: bool,
    pub find_whole: bool,
    pub find_pos: usize,
    pub sel_asst_open: bool,
    pub order: Vec<usize>,
    pub group_alt: HashMap<u32, bool>,
    pub order_dirty: bool,
    pub scroll_to: Option<usize>,
}

impl ListView {
    pub fn filters_used(&self) -> usize {
        (self.mark_filter != MarkFilter::None) as usize
            + self.text_filter.is_some() as usize
            + self.path_filter.is_some() as usize
            + self.group_filter.is_some() as usize
            + self.type_filter.is_some() as usize
    }
    pub fn clear_filters(&mut self) {
        self.mark_filter = MarkFilter::None;
        self.text_filter = None;
        self.path_filter = None;
        self.group_filter = None;
        self.type_filter = None;
        self.order_dirty = true;
    }
}

#[derive(Clone, Debug)]
pub enum Pending {
    Remove(ops::Operation),
    NewScan,
    Exit,
    Rescan,
    ClearPaths,
    ResetAll,
    DropMarked,
}

pub struct Dialog {
    pub title: String,
    pub text: String,
    pub confirm: Option<Pending>,
}

pub struct App {
    pub saved: Saved,
    pub tab: MainTab,
    pub job: Option<scan::ScanJob>,
    pub result: Option<DisplayResult>,
    pub dup_view: ListView,
    pub uni_view: ListView,
    pub undo: Vec<Vec<bool>>,
    pub sel: select::Assistant,
    pub dialog: Option<Dialog>,
    pub status: String,
    pub data_dir: PathBuf,
    pub virtuals: HashMap<String, VirtualFolder>,
    pub home: tab_home::HomeState,
    pub logo: egui::TextureHandle,
    pub loc: tab_location::LocationState,
    pub tools: tab_tools::ToolsState,
    pub removal_tab: usize,
    pub removal_result: Option<String>,
    pub removal_job: Option<ops::RemovalJob>,
    pub removal_summary: Option<ops::RemovalSummary>,
    pub ctx: egui::Context,
    pub thumbs: HashMap<String, Option<egui::TextureHandle>>,
    pub thumb_order: VecDeque<String>,
    pub thumb_queue: ThumbQueue,
    pub thumb_pending: VecDeque<String>,
    pub thumb_inflight: Arc<AtomicUsize>,
    pub thumb_requested: HashSet<String>,
    pub motion: motion::MotionState,
    pub sysmon: sysmon::SysMon,
    pub screenshot: Option<PathBuf>,
    pub frame_no: u64,
    pub shot_requested: bool,
    pub shot_done: Arc<Mutex<bool>>,
    pub allow_close: bool,
    pub applied_theme: Option<(usize, u32)>,
    pub settings_tab: usize,
    pub tools_tab: usize,
    pub scan_info_tab: usize,
    pub sleep_inhibited: bool,
    pub preview_open: bool,
    pub preview_unique: bool,
    pub preview_indices: Vec<usize>,
    pub preview_textures: HashMap<String, Option<egui::TextureHandle>>,
    pub preview_texts: HashMap<String, Option<String>>,
    pub dry_run_open: bool,
    pub dry_run_title: String,
    pub dry_run_rows: Vec<(String, String, String)>,
}

impl App {
    fn new(cc: &eframe::CreationContext, screenshot: Option<PathBuf>, screenshot_theme: Option<usize>, screenshot_tab: Option<MainTab>, open_folder: Option<PathBuf>, icon: &egui::IconData) -> Self {
        let logo = cc.egui_ctx.load_texture(
            "duplicate-finder-logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        theme::install_fonts(&cc.egui_ctx);
        let base_dir = dirs::data_dir().unwrap_or_else(std::env::temp_dir);
        let beside = std::env::current_exe().ok().and_then(|exe| portable::data_dir(exe.parent()?));
        let installed = beside.is_none();
        let data_dir = beside.unwrap_or_else(|| base_dir.join("VTDuplicateClean"));
        let old_dir = base_dir.join("DuplicateFinder");
        if installed && !data_dir.exists() && old_dir.exists() {
            let _ = std::fs::rename(&old_dir, &data_dir);
        }
        let _ = std::fs::create_dir_all(data_dir.join("scans"));
        let _ = std::fs::create_dir_all(data_dir.join("virtual"));
        let mut saved: Saved = if screenshot.is_some() {
            Saved::default()
        } else {
            std::fs::read_to_string(data_dir.join("settings.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        };
        if let Some(th) = screenshot_theme {
            saved.settings.theme = th;
        }
        let mut app = App {
            tab: screenshot_tab.unwrap_or(if screenshot.is_some() { MainTab::Scan } else { saved.settings.last_tab }),
            saved,
            job: None,
            result: None,
            dup_view: ListView { sel_asst_open: true, sort_asc: true, ..Default::default() },
            uni_view: ListView { sort_asc: true, ..Default::default() },
            undo: vec![],
            sel: select::Assistant::default(),
            dialog: None,
            status: String::new(),
            data_dir,
            virtuals: HashMap::new(),
            home: Default::default(),
            logo,
            loc: Default::default(),
            tools: Default::default(),
            removal_tab: 0,
            removal_result: None,
            removal_job: None,
            removal_summary: None,
            ctx: cc.egui_ctx.clone(),
            thumbs: HashMap::new(),
            thumb_order: VecDeque::new(),
            thumb_queue: Arc::new(Mutex::new(vec![])),
            thumb_pending: VecDeque::new(),
            thumb_inflight: Arc::new(AtomicUsize::new(0)),
            thumb_requested: HashSet::new(),
            motion: motion::MotionState::default(),
            sysmon: Default::default(),
            screenshot,
            frame_no: 0,
            shot_requested: false,
            shot_done: Arc::new(Mutex::new(false)),
            allow_close: false,
            applied_theme: None,
            settings_tab: 0,
            tools_tab: 0,
            scan_info_tab: 0,
            sleep_inhibited: false,
            preview_open: false,
            preview_unique: false,
            preview_indices: Vec::new(),
            preview_textures: HashMap::new(),
            preview_texts: HashMap::new(),
            dry_run_open: false,
            dry_run_title: String::new(),
            dry_run_rows: Vec::new(),
        };
        if matches!(app.tab, MainTab::Duplicates | MainTab::Uniques | MainTab::Folders | MainTab::Removal) {
            app.tab = MainTab::Scan;
        }
        app.load_virtuals();
        if app.screenshot.is_none() && app.saved.settings.show_last_results {
            if let Ok(s) = std::fs::read_to_string(app.data_dir.join("last_scan.json")) {
                if let Ok(r) = serde_json::from_str::<ScanResult>(&s) {
                    app.set_result(r);
                }
            }
        }
        if let Some(dir) = open_folder {
            let s = dir.to_string_lossy().to_string();
            let norm = s.trim_end_matches(['\\', '/']).to_lowercase();
            if !app.saved.folders.iter().any(|f| f.path.trim_end_matches(['\\', '/']).to_lowercase() == norm) {
                app.saved.folders.push(ScanFolder { path: s, ..Default::default() });
            }
            app.tab = MainTab::Scan;
        }
        app
    }

    pub fn t(&self, key: &str) -> String {
        i18n::tr(&self.saved.settings.lang, key)
    }

    /// A running scan or junk job is on screen, with its hologram behind the whole window.
    pub fn immersive(&self) -> bool {
        match self.tab {
            MainTab::Scan => self.job.is_some(),
            MainTab::Tools => self.tools_tab == tab_junk::TOOL && self.tools.junk.busy(),
            _ => false,
        }
    }

    pub fn pal(&self) -> theme::Palette {
        let p = theme::palette(self.saved.settings.theme);
        if !self.immersive() {
            return p;
        }
        // Dark, see-through panels so the backdrop shows.
        let mut p = if p.dark { p } else { theme::palette(0) };
        let glass = |c: Color32, alpha: u8| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha);
        p.panel = glass(p.panel, 178);
        p.panel_alt = glass(p.panel_alt, 170);
        p.card = glass(p.card, 190);
        p
    }

    pub fn save_settings(&self) {
        if self.screenshot.is_some() {
            return;
        }
        let mut s = self.saved.clone();
        s.settings.last_tab = self.tab;
        if let Ok(j) = serde_json::to_string_pretty(&s) {
            let _ = std::fs::write(self.data_dir.join("settings.json"), j);
        }
        if let Some(r) = self.result.as_deref() {
            if let Ok(j) = serde_json::to_string(r) {
                let _ = std::fs::write(self.data_dir.join("last_scan.json"), j);
            }
        } else {
            let _ = std::fs::remove_file(self.data_dir.join("last_scan.json"));
        }
    }

    pub fn load_virtuals(&mut self) {
        self.virtuals.clear();
        if let Ok(rd) = std::fs::read_dir(self.data_dir.join("virtual")) {
            for e in rd.flatten() {
                if let Ok(s) = std::fs::read_to_string(e.path()) {
                    if let Ok(v) = serde_json::from_str::<VirtualFolder>(&s) {
                        self.virtuals.insert(v.name.clone(), v);
                    }
                }
            }
        }
    }

    pub fn log(&self, text: &str) {
        if !self.saved.settings.log_to_file || self.screenshot.is_some() {
            return;
        }
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.data_dir.join("log.txt")) {
            let _ = writeln!(f, "{}  {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), text);
        }
    }

    pub fn log_batch(&self, lines: &[String]) {
        if lines.is_empty() || !self.saved.settings.log_to_file || self.screenshot.is_some() {
            return;
        }
        use std::io::Write;
        if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(self.data_dir.join("log.txt")) {
            let mut w = std::io::BufWriter::new(f);
            let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            for text in lines {
                let _ = writeln!(w, "{}  {}", ts, text);
            }
            let _ = w.flush();
        }
    }

    pub fn open_html_guide(&self) {
        const GUIDE_HTML: &str = include_str!("../docs/huong-dan.html");
        let path = self.data_dir.join("huong-dan.html");
        if std::fs::write(&path, GUIDE_HTML).is_ok() {
            ops::open_path(&path);
        }
    }

    pub fn info(&mut self, title: &str, text: impl Into<String>) {
        self.dialog = Some(Dialog { title: title.into(), text: text.into(), confirm: None });
    }

    pub fn confirm(&mut self, text: impl Into<String>, action: Pending) {
        if self.saved.settings.suppress_prompts {
            self.run_pending(action);
        } else {
            self.dialog = Some(Dialog { title: self.t("are you sure"), text: text.into(), confirm: Some(action) });
        }
    }

    pub fn set_result(&mut self, mut r: ScanResult) {
        if r.mode_text.is_empty() {
            r.mode_text = Self::format_mode(&self.saved.criteria, "en");
        }
        self.result = Some(r.into());
        self.dup_view.selected.clear();
        self.uni_view.selected.clear();
        self.dup_view.order_dirty = true;
        self.uni_view.order_dirty = true;
        self.dup_view.clear_filters();
        self.uni_view.clear_filters();
        self.undo.clear();
        self.removal_result = None;
        self.removal_summary = None;
        self.thumbs.clear();
        self.thumb_order.clear();
        self.thumb_requested.clear();
        self.thumb_pending.clear();
        self.preview_open = false;
        self.preview_indices.clear();
        self.preview_textures.clear();
        self.preview_texts.clear();
    }

    pub fn mode_text(&self) -> String {
        Self::format_mode(&self.saved.criteria, &self.saved.settings.lang)
    }

    fn format_mode(c: &Criteria, lang: &str) -> String {
        let tr = |key| i18n::tr(lang, key);
        let m = tr(c.mode.key());
        let detail = match c.mode {
            ScanMode::Regular => match c.reg_content {
                RegContent::Same => format!("{} ({})", tr("same content"), tr(c.hash_type.name())),
                RegContent::Similar => format!("{} ({}%)", tr("similar content"), c.similar_percent),
                RegContent::Ignore => tr("ignore content"),
            },
            ScanMode::Image => tr(c.image_sim.key()),
            ScanMode::Audio | ScanMode::Video => {
                let mc = if c.mode == ScanMode::Audio { c.audio_content } else { c.video_content };
                match mc {
                    MediaContent::Exact if c.mode == ScanMode::Video => tr("match exact video data"),
                    MediaContent::Exact => tr("match exact audio data"),
                    MediaContent::Similar => tr("similar"),
                    MediaContent::Ignore => tr("ignore content"),
                }
            }
        };
        format!("{}: {}", m, detail)
    }

    pub fn is_scanning(&self) -> bool {
        self.job.is_some()
    }

    pub fn is_removing(&self) -> bool {
        self.removal_job.is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.is_scanning() || self.is_removing()
    }

    pub fn start_scan(&mut self, ctx: &egui::Context) {
        let any = self.saved.folders.iter().any(|f| f.included);
        if !any {
            self.info(&self.t("scan location"), self.t("folders missing"));
            return;
        }
        let input = scan::ScanInput {
            lang: self.saved.settings.lang.clone(),
            criteria: self.saved.criteria.clone(),
            folders: self.saved.folders.clone(),
            location: self.saved.location.clone(),
            ignore_list: self.saved.settings.ignore_list.clone(),
            virtuals: self.virtuals.clone(),
            find_dup_folders: self.saved.settings.find_dup_folders,
            hash_cache: if self.saved.settings.hash_cache { Some(self.data_dir.join("hashcache.json")) } else { None },
        };
        self.result = None;
        self.thumbs.clear();
        self.thumb_order.clear();
        self.thumb_requested.clear();
        self.thumb_pending.clear();
        self.motion.smooth_progress = 0.0;
        self.log(&self.t("scan started log").replace("{mode}", &self.mode_text()));
        self.job = Some(scan::start(input, ctx.clone()));
        self.tab = MainTab::Scan;
    }

    fn poll_scan(&mut self) {
        let finished = self.job.as_ref().map(|j| j.progress.lock().unwrap().finished).unwrap_or(false);
        if !finished {
            return;
        }
        let job = self.job.take().unwrap();
        let mut g = job.progress.lock().unwrap();
        let log = std::mem::take(&mut g.log);
        let res = g.result.take();
        drop(g);
        self.log_batch(&log);
        match res {
            Some(r) => {
                self.log(&self.t("scan summary log").replace("{files}", &r.files_scanned.to_string()).replace("{groups}", &r.group_count.to_string()));
                let n = r.dupes.len();
                self.set_result(r);
                if self.saved.settings.goto_results && n > 0 {
                    self.tab = MainTab::Duplicates;
                }
                if n == 0 {
                    self.status = self.t("no duplicate files found with the current search criteria");
                } else {
                    self.status = self.t("scan complete");
                }
                if self.saved.settings.sounds && self.screenshot.is_none() {
                    platform::play_notification_sound();
                }
            }
            None => {
                self.status = self.t("scan cancelled");
                self.log(&self.t("scan cancelled log"));
            }
        }
    }

    fn poll_removal(&mut self) {
        let finished = self.removal_job.as_ref().map(|j| j.progress.lock().unwrap().finished).unwrap_or(false);
        if !finished {
            return;
        }
        let job = self.removal_job.take().unwrap();
        let mut g = job.progress.lock().unwrap();
        let outcome = g.outcome.take();
        drop(g);
        if let Some(outcome) = outcome {
            let summary = ops::apply_outcome(self, outcome);
            self.status = summary.message.lines().next().unwrap_or("").to_string();
            self.removal_result = Some(summary.message.clone());
            self.removal_summary = Some(summary);
            if self.saved.settings.sounds && self.screenshot.is_none() {
                platform::play_notification_sound();
            }
        }
    }

    pub fn run_pending(&mut self, p: Pending) {
        match p {
            Pending::Remove(op) => {
                if self.is_busy() {
                    return;
                }
                self.removal_result = None;
                self.removal_summary = None;
                let ctx = self.ctx.clone();
                self.removal_job = ops::start_job(self, op, ctx);
            }
            Pending::NewScan => {
                self.result = None;
                self.saved.folders.clear();
                if self.home.revert_defaults {
                    self.saved.criteria = Criteria::default();
                }
                self.tab = MainTab::Criteria;
            }
            Pending::Exit => {
                self.allow_close = true;
            }
            Pending::Rescan => self.home.start_requested = true,
            Pending::ClearPaths => self.saved.folders.clear(),
            Pending::ResetAll => {
                self.saved = Saved::default();
                let _ = std::fs::remove_file(self.data_dir.join("hashcache.json"));
                self.applied_theme = None;
            }
            Pending::DropMarked => {
                if let Some(r) = &mut self.result {
                    r.dupes.retain(|f| !f.marked);
                }
                self.undo.clear();
                self.dup_view.order_dirty = true;
                self.dup_view.selected.clear();
            }
        }
    }

    fn top_command_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal();
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, p.panel);
        ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, p.border_laser.gamma_multiply(0.45)));
        if self.is_scanning() && !self.saved.settings.motion_reduced {
            let t = self.motion.clock as f32;
            let phase = (t * 0.45) % 1.0;
            let beam_w = (rect.width() * 0.22).clamp(90.0, 240.0);
            let cx = rect.left() + (rect.width() + beam_w) * phase - beam_w * 0.5;
            let x0 = cx.max(rect.left());
            let x1 = (cx + beam_w).min(rect.right());
            if x1 > x0 {
                ui.painter().line_segment([pos2(x0, rect.bottom()), pos2(x1, rect.bottom())], Stroke::new(2.2, p.accent));
                motion::radial_glow_mesh(ui.painter(), pos2((x0 + x1) * 0.5, rect.bottom()), 28.0, p.accent.gamma_multiply(0.30), Color32::TRANSPARENT);
            }
        }

        ui.horizontal(|ui| {
            ui.add_space(6.0);
            // Cosmic Logo + Brand
            let (lr, _) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::hover());
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0));
            ui.painter().image(self.logo.id(), lr, uv, Color32::WHITE);
            ui.label(theme::bold("VT Duplicate Clean", 15.0).color(p.text));

            ui.add_space(10.0);
            // Mode pill -> opens Scan criteria
            let mode = self.saved.criteria.mode;
            let mode_icon = match mode {
                ScanMode::Regular => Icon::Fingerprint,
                ScanMode::Image => Icon::Camera,
                ScanMode::Audio => Icon::Music,
                ScanMode::Video => Icon::Video,
            };
            let mode_btn = theme::icon_button(ui, mode_icon, &self.t(mode.key()), p.accent2, !self.is_busy());
            if mode_btn.on_hover_text(self.t("open criteria")).clicked() {
                self.tab = MainTab::Criteria;
            }

            if self.saved.settings.show_toolbar {
                ui.separator();
                if theme::icon_button(ui, Icon::File, &self.t("new search"), p.accent, !self.is_busy()).clicked() {
                    self.confirm(self.t("new search info"), Pending::NewScan);
                }
                if theme::icon_button(ui, Icon::Play, &self.t("start scan"), p.success, !self.is_busy()).clicked() {
                    self.start_scan(ctx);
                }
            }

            // Right utility controls
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                if theme::small_icon_button(ui, Icon::Gear, p.text_light, &self.t("settings")).clicked() && !self.is_busy() {
                    self.tab = MainTab::Settings;
                }
                if theme::small_icon_button(ui, Icon::Info, p.accent, &self.t("detailed guide html")).clicked() {
                    self.open_html_guide();
                }
                if theme::small_icon_button(ui, Icon::Log, p.text_light, &self.t("view log file")).clicked() {
                    let path = self.data_dir.join("log.txt");
                    if !path.exists() {
                        let _ = std::fs::write(&path, "");
                    }
                    ops::open_path(&path);
                }

                // Quick Language toggle pill
                let lang_label = if self.saved.settings.lang == "vi" { "VI" } else { "EN" };
                if ui.add(egui::Button::new(RichText::new(lang_label).size(11.5).strong()).min_size(vec2(32.0, 26.0))).on_hover_text(self.t("select language")).clicked() {
                    self.saved.settings.lang = if self.saved.settings.lang == "vi" { "en".into() } else { "vi".into() };
                }

                // Quick Light / Dark theme toggle
                let theme_icon = if p.dark { Icon::Sun } else { Icon::Moon };
                let theme_col = if p.dark { p.warning } else { p.accent2 };
                if theme::small_icon_button(ui, theme_icon, theme_col, &self.t("toggle theme")).clicked() {
                    self.saved.settings.theme = if self.saved.settings.theme == 0 { 1 } else { 0 };
                    self.applied_theme = None;
                }
            });
        });
    }

    fn nav_rail(&mut self, ui: &mut egui::Ui, dt: f32) {
        let p = self.pal();
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, p.panel);
        ui.painter().line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, p.border));

        let inner = rect.shrink2(vec2(6.0, 8.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut ui;

        let collapsed = self.saved.settings.sidebar_collapsed;
        let scanning = self.is_scanning();
        let removing = self.is_removing();
        let busy = scanning || removing;
        let has = self.result.is_some();
        let reduced = self.saved.settings.motion_reduced;
        let prepare_lbl = self.t("section prepare");
        let collapse_tip = self.t("collapse sidebar");

        ui.horizontal(|ui| {
            if !collapsed {
                ui.add_space(6.0);
                ui.label(RichText::new(prepare_lbl).size(11.0).color(p.text_light).strong());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::small_icon_button(ui, Icon::Sidebar, p.text_light, &collapse_tip).clicked() {
                    self.saved.settings.sidebar_collapsed = !collapsed;
                }
            });
        });
        ui.add_space(2.0);

        let mut target_y: Option<f32> = None;
        let mut next_tab: Option<MainTab> = None;
        let current_tab = self.tab;
        let folder_count = self.saved.folders.iter().filter(|f| f.included).count();
        let scan_badge = if scanning {
            Some("●".to_string())
        } else if folder_count > 0 {
            Some(folder_count.to_string())
        } else {
            None
        };

        let current_tool = self.tools_tab;
        let mut next_tool: Option<usize> = None;

        // `tool` marks a shortcut to one entry of the Tools tab; returns true when clicked.
        let draw_row = |ui: &mut egui::Ui, tab: MainTab, tool: Option<usize>, height: f32, icon: Icon, icon_col: Color32, label: String, badge: Option<String>, enabled: bool, target_y: &mut Option<f32>| -> bool {
            let selected = current_tab == tab && tool.is_none_or(|i| i == current_tool);
            let row_w = ui.available_width();
            let (r, resp) = ui.allocate_exact_size(vec2(row_w, height), egui::Sense::click());
            if selected {
                *target_y = Some(r.center().y);
            }
            let bg = if selected {
                p.tab_selected
            } else if resp.hovered() && enabled {
                ui.visuals().widgets.hovered.weak_bg_fill
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(r, CornerRadius::same(7), bg);
            if selected {
                ui.painter().rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, p.border_laser.gamma_multiply(0.65)), egui::StrokeKind::Inside);
            }
            let ic_x = if collapsed { r.center().x } else { r.left() + 20.0 };
            let ic = egui::Rect::from_center_size(pos2(ic_x, r.center().y), vec2(18.0, 18.0));
            let col = if enabled { icon_col } else { icon_col.gamma_multiply(0.35) };
            icons::paint(ui.painter(), icon, ic, col);

            if !collapsed {
                let tc = if enabled { p.text } else { p.text_light.gamma_multiply(0.55) };
                let font = if selected {
                    egui::FontId::new(13.5, theme::bold_family())
                } else {
                    egui::FontId::proportional(13.0)
                };
                ui.painter().with_clip_rect(r.shrink2(vec2(4.0, 0.0))).text(
                    pos2(r.left() + 38.0, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    &label,
                    font,
                    tc,
                );
                if let Some(b) = badge {
                    let b_col = if selected { p.accent } else { p.text_light };
                    let g = ui.painter().layout_no_wrap(b, egui::FontId::proportional(11.0), b_col);
                    let bw = (g.size().x + 12.0).max(20.0);
                    let br = egui::Rect::from_center_size(pos2(r.right() - bw * 0.5 - 6.0, r.center().y), vec2(bw, 18.0));
                    ui.painter().rect_filled(br, CornerRadius::same(9), p.panel_alt);
                    ui.painter().rect_stroke(br, CornerRadius::same(9), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
                    ui.painter().galley(pos2(br.center().x - g.size().x * 0.5, br.center().y - g.size().y * 0.5), g, b_col);
                }
            } else {
                resp.clone().on_hover_text(label);
            }
            resp.clicked() && enabled
        };
        let draw_item = |ui: &mut egui::Ui, tab: MainTab, icon: Icon, icon_col: Color32, label: String, badge: Option<String>, enabled: bool, target_y: &mut Option<f32>, next_tab: &mut Option<MainTab>| {
            if draw_row(ui, tab, None, 34.0, icon, icon_col, label, badge, enabled, target_y) {
                *next_tab = Some(tab);
            }
        };

        draw_item(ui, MainTab::Home, Icon::Home, Color32::from_rgb(0xF5, 0x9E, 0x0B), self.t("home"), None, !busy, &mut target_y, &mut next_tab);
        draw_item(ui, MainTab::Criteria, Icon::Search, p.accent, self.t("search criteria"), None, !busy, &mut target_y, &mut next_tab);
        draw_item(ui, MainTab::Location, Icon::Folder, p.accent, self.t("scan location"), None, !busy, &mut target_y, &mut next_tab);
        let scan_title = if scanning {
            let paused = self.job.as_ref().map(|j| j.pause.load(Ordering::Relaxed)).unwrap_or(false);
            if paused { self.t("paused") } else { self.t("scanning") }
        } else {
            self.t("start scan")
        };
        let scan_icon = if scanning { Icon::Orbit } else { Icon::Play };
        draw_item(ui, MainTab::Scan, scan_icon, p.success, scan_title, scan_badge, !removing, &mut target_y, &mut next_tab);

        if has {
            ui.add_space(6.0);
            theme::laser_divider(ui, &p);
            if !collapsed {
                ui.add_space(2.0);
                let sec_res = self.t("section results");
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(sec_res).size(11.0).color(p.text_light).strong());
                });
            }
            let r = self.result.as_ref().unwrap();
            let nd = r.dupes.len();
            let nu = r.uniques.len();
            let nf: usize = r.folders.iter().map(|g| g.folders.len()).sum();
            let show_u = !r.uniques.is_empty() || self.saved.folders.iter().any(|f| f.show_remaining);
            draw_item(ui, MainTab::Duplicates, Icon::Duplicate, p.accent, self.t("duplicate files"), Some(nd.to_string()), !busy, &mut target_y, &mut next_tab);
            if show_u {
                draw_item(ui, MainTab::Uniques, Icon::Unique, p.accent2, self.t("unique files"), Some(nu.to_string()), !busy, &mut target_y, &mut next_tab);
            }
            if self.saved.settings.find_dup_folders {
                draw_item(ui, MainTab::Folders, Icon::FolderDup, p.accent, self.t("duplicate folders"), Some(nf.to_string()), !busy, &mut target_y, &mut next_tab);
            }
            let rem_badge = self.removal_job.as_ref().map(|j| {
                let g = j.progress.lock().unwrap();
                format!("{}/{}", g.done, g.total)
            });
            draw_item(ui, MainTab::Removal, Icon::Trash, p.removal, self.t("file removal"), rem_badge, !scanning, &mut target_y, &mut next_tab);
        }

        // One shortcut per tool above Settings; a short window keeps the single Tools entry.
        const TOOL_ROW: f32 = 26.0;
        let gap = ui.spacing().item_spacing.y;
        let needed = (TOOL_ROW + gap) * tab_tools::TOOLS.len() as f32 + 74.0;
        let shortcuts = ui.available_height() >= needed;
        self.tools.in_sidebar = shortcuts;
        let sec_sys = self.t(if shortcuts { "tools" } else { "section system" });
        let lbl_tools = self.t("tools");
        let lbl_settings = self.t("settings");
        let tools: Vec<(Icon, String)> = tab_tools::TOOLS.iter().map(|(icon, key)| (*icon, self.t(key))).collect();
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(4.0);
            draw_item(ui, MainTab::Settings, Icon::Gear, Color32::from_rgb(0xF5, 0x9E, 0x0B), lbl_settings, None, !busy, &mut target_y, &mut next_tab);
            if shortcuts {
                // Bottom-up layout, so the last tool is drawn first.
                for (i, (icon, label)) in tools.into_iter().enumerate().rev() {
                    if draw_row(ui, MainTab::Tools, Some(i), TOOL_ROW, icon, p.accent2, label, None, !busy, &mut target_y) {
                        next_tool = Some(i);
                    }
                }
            } else {
                draw_item(ui, MainTab::Tools, Icon::Toolbox, p.accent2, lbl_tools, None, !busy, &mut target_y, &mut next_tab);
            }
            if !collapsed {
                theme::laser_divider(ui, &p);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(sec_sys).size(11.0).color(p.text_light).strong());
                });
            }
        });

        if let Some(i) = next_tool {
            self.tools_tab = i;
            self.tab = MainTab::Tools;
        }
        if let Some(tab) = next_tab {
            self.tab = tab;
        }
        if let Some(ty) = target_y {
            let cy = self.motion.approach_nav_y(ty, dt, reduced);
            let pill = egui::Rect::from_center_size(pos2(rect.left() + 4.0, cy), vec2(3.5, 22.0));
            ui.painter().rect_filled(pill, CornerRadius::same(2), p.accent);
        }
    }

    fn bottom_telemetry_bar(&self, ui: &mut egui::Ui) {
        let p = self.pal();
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, p.panel);
        ui.painter().line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, p.border));

        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let dot_col = if self.is_removing() {
                p.removal
            } else if self.is_scanning() {
                p.accent
            } else if self.result.is_some() {
                p.success
            } else {
                p.text_light
            };
            let (dr, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
            if (self.is_scanning() || self.is_removing()) && !self.saved.settings.motion_reduced {
                let pulse = (self.motion.clock as f32 * 1.4) % 1.0;
                let halo_r = 4.0 + 5.0 * motion::ease_out_cubic(pulse);
                ui.painter().circle_stroke(dr.center(), halo_r, Stroke::new(1.2, dot_col.gamma_multiply((1.0 - pulse) * 0.75)));
            }
            ui.painter().circle_filled(dr.center(), 4.0, dot_col);
            let st = if let Some(rj) = &self.removal_job {
                let g = rj.progress.lock().unwrap();
                format!("{} ({}/{})", self.t(g.stage), g.done, g.total)
            } else if self.is_scanning() {
                self.t("scanning")
            } else if !self.status.is_empty() {
                self.status.clone()
            } else {
                self.t("ready to scan")
            };
            ui.label(RichText::new(st).size(11.5).color(p.text));
            ui.separator();
            let nf = self.saved.folders.iter().filter(|f| f.included).count();
            ui.label(RichText::new(format!("{}: {}", self.t("folders"), nf)).size(11.5).color(p.text_light));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).size(11.0).monospace().color(p.text_light));
                ui.separator();
                ui.label(RichText::new(self.t("nav shortcut hint")).size(11.0).color(p.text_light));
            });
        });
    }

    pub fn open_preview(&mut self, unique: bool, mut indices: Vec<usize>) {
        if indices.is_empty() {
            return;
        }
        indices.sort_unstable();
        indices.dedup();
        // If only 1 duplicate item is selected, automatically pair it with another file in the same group for side-by-side comparison.
        if !unique && indices.len() == 1 {
            if let Some(r) = &self.result {
                if let Some(first) = r.dupes.get(indices[0]) {
                    let g = first.group;
                    if let Some((other_idx, _)) = r.dupes.iter().enumerate().find(|(idx, f)| *idx != indices[0] && f.group == g) {
                        indices.push(other_idx);
                    }
                }
            }
        }
        indices.truncate(2);
        self.preview_unique = unique;
        self.preview_indices = indices;
        self.preview_open = true;
    }

    fn load_preview_texture(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if let Some(existing) = self.preview_textures.get(path) {
            return existing.clone();
        }
        let img = image::ImageReader::open(path)
            .ok()
            .and_then(|r| r.with_guessed_format().ok())
            .and_then(|r| r.decode().ok())
            .map(|i| {
                let t = i.thumbnail(900, 720).to_rgba8();
                egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw())
            });
        let tex = img.map(|ci| ctx.load_texture(format!("prev:{}", path), ci, egui::TextureOptions::LINEAR));
        if self.preview_textures.len() > 32 {
            self.preview_textures.clear();
        }
        self.preview_textures.insert(path.to_string(), tex.clone());
        tex
    }

    fn load_preview_text(&mut self, path: &str, size: u64) -> Option<String> {
        if let Some(existing) = self.preview_texts.get(path) {
            return existing.clone();
        }
        let content = if size <= 2 * 1024 * 1024 {
            use std::io::Read;
            std::fs::File::open(path).ok().and_then(|mut f| {
                let mut buf = Vec::new();
                f.by_ref().take(16 * 1024).read_to_end(&mut buf).ok()?;
                if buf.contains(&0) {
                    return None;
                }
                String::from_utf8(buf).ok()
            })
        } else {
            None
        };
        if self.preview_texts.len() > 32 {
            self.preview_texts.clear();
        }
        self.preview_texts.insert(path.to_string(), content.clone());
        content
    }

    fn show_preview_window(&mut self, ctx: &egui::Context) {
        if !self.preview_open {
            return;
        }
        let p = self.pal();
        let lang = self.saved.settings.lang.clone();
        let vi = lang == "vi";
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.preview_open = false;
            return;
        }
        let items: Vec<(usize, FileItem)> = match &self.result {
            Some(r) => {
                let list = if self.preview_unique { &r.uniques } else { &r.dupes };
                self.preview_indices.iter().filter_map(|&idx| list.get(idx).map(|f| (idx, f.clone()))).collect()
            }
            None => Vec::new(),
        };
        if items.is_empty() {
            self.preview_open = false;
            return;
        }
        let title = if items.len() > 1 {
            if vi { "So sánh song song (Side-by-Side)" } else { "Side-by-Side Comparison" }
        } else if vi {
            "Xem trước tệp"
        } else {
            "File Preview"
        };
        let mut open = self.preview_open;
        let mut toggle_mark: Option<usize> = None;
        let win_w = if items.len() > 1 { 920.0 } else { 560.0 };
        egui::Window::new(title)
            .open(&mut open)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .default_size(vec2(win_w, 600.0))
            .show(ctx, |ui| {
                let col_count = items.len();
                ui.columns(col_count, |cols| {
                    for (ci, (idx, f)) in items.iter().enumerate() {
                        let ui = &mut cols[ci];
                        theme::panel_frame(&p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(theme::bold(&f.name, 14.0).color(p.accent));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if !self.preview_unique && f.similarity > 0 {
                                        theme::badge_pill(ui, &format!("{}%", f.similarity), p.success, p.panel_alt, p.border);
                                    }
                                    if !self.preview_unique {
                                        theme::badge_pill(ui, &format!("#{}", f.group), p.accent, p.panel_alt, p.border);
                                    }
                                });
                            });
                            ui.label(RichText::new(&f.folder).small().color(p.text_light));
                            ui.add_space(6.0);

                            let preview_h = 340.0;
                            if let Some(tex) = self.load_preview_texture(ctx, &f.path) {
                                let avail = vec2(ui.available_width().max(120.0), preview_h);
                                let (rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
                                ui.painter().rect_filled(rect, CornerRadius::same(6), p.app_bg);
                                let sz = tex.size_vec2();
                                let scale = (rect.width() / sz.x.max(1.0)).min(rect.height() / sz.y.max(1.0)).min(1.0);
                                let ir = egui::Rect::from_center_size(rect.center(), sz * scale);
                                ui.painter().image(tex.id(), ir, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                            } else if let Some(txt) = self.load_preview_text(&f.path, f.size) {
                                egui::ScrollArea::vertical().id_salt(("prev_txt", ci)).max_height(preview_h).show(ui, |ui| {
                                    ui.add(egui::Label::new(RichText::new(txt).monospace().size(11.5)).wrap());
                                });
                            } else {
                                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 140.0), egui::Sense::hover());
                                ui.painter().rect_filled(rect, CornerRadius::same(6), p.panel_alt);
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if vi { "Không có bản xem trước trực tiếp cho định dạng này" } else { "No inline preview available for this format" },
                                    egui::FontId::proportional(13.0),
                                    p.text_light,
                                );
                            }

                            ui.add_space(8.0);
                            theme::laser_divider(ui, &p);
                            ui.add_space(4.0);
                            let mut meta = vec![
                                format!("{}: {}", if vi { "Kích thước" } else { "Size" }, format_size(f.size)),
                                format!("{}: {}", if vi { "Sửa đổi" } else { "Modified" }, format_time(f.modified)),
                            ];
                            if f.width > 0 {
                                meta.push(format!("{}: {} × {}", if vi { "Độ phân giải" } else { "Resolution" }, f.width, f.height));
                            }
                            if f.duration > 0.0 {
                                meta.push(format!("{}: {}", if vi { "Thời lượng" } else { "Duration" }, format_duration(f.duration)));
                            }
                            if f.bitrate > 0 {
                                meta.push(format!("Bitrate: {} kbps", f.bitrate));
                            }
                            for line in meta {
                                ui.label(RichText::new(line).size(12.5).color(p.text));
                            }
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if !f.protected && !f.is_virtual {
                                    let lbl = if f.marked {
                                        if vi { "Bỏ đánh dấu" } else { "Unmark" }
                                    } else if vi {
                                        "Đánh dấu xóa"
                                    } else {
                                        "Mark for removal"
                                    };
                                    let col = if f.marked { p.success } else { p.removal };
                                    if theme::icon_button(ui, Icon::Check, lbl, col, true).clicked() {
                                        toggle_mark = Some(*idx);
                                    }
                                }
                                if ui.button(if vi { "Mở ngoài" } else { "Open external" }).clicked() {
                                    ops::open_path(std::path::Path::new(&f.path));
                                }
                                if ui.button(if vi { "Mở thư mục" } else { "Show in Explorer" }).clicked() {
                                    ops::show_in_explorer(&f.path);
                                }
                            });
                        });
                    }
                });
            });
        self.preview_open = open;
        if let Some(idx) = toggle_mark {
            if let Some(r) = &mut self.result {
                let list = if self.preview_unique { &mut r.uniques } else { &mut r.dupes };
                if !self.preview_unique {
                    let snap: Vec<bool> = list.iter().map(|f| f.marked).collect();
                    self.undo.push(snap);
                }
                if let Some(f) = list.get_mut(idx) {
                    f.marked = !f.marked;
                }
            }
        }
    }

    fn show_dry_run_window(&mut self, ctx: &egui::Context) {
        if !self.dry_run_open {
            return;
        }
        let p = self.pal();
        let vi = self.saved.settings.lang == "vi";
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.dry_run_open = false;
            return;
        }
        let mut open = self.dry_run_open;
        let title = self.dry_run_title.clone();
        egui::Window::new(title)
            .open(&mut open)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .default_size(vec2(860.0, 520.0))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(if vi {
                        format!("Xem trước {} mục đầu tiên (không có tệp nào bị thay đổi trên đĩa):", self.dry_run_rows.len())
                    } else {
                        format!("Previewing first {} planned operations (no files modified on disk):", self.dry_run_rows.len())
                    })
                    .color(p.text_light),
                );
                ui.add_space(6.0);
                theme::laser_divider(ui, &p);
                egui::ScrollArea::vertical().id_salt("dry_run_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("dry_run_grid").striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                        ui.label(theme::bold(if vi { "Nguồn" } else { "Source" }, 12.5));
                        ui.label(theme::bold(if vi { "Đích / Hành động" } else { "Target / Action" }, 12.5));
                        ui.label(theme::bold(if vi { "Trạng thái" } else { "Status" }, 12.5));
                        ui.end_row();
                        for (src, dst, st) in &self.dry_run_rows {
                            ui.label(RichText::new(src).small().monospace());
                            ui.label(RichText::new(dst).small().monospace().color(p.accent));
                            let col = if st.contains("OK") { p.success } else { p.warning };
                            ui.label(RichText::new(st).small().color(col));
                            ui.end_row();
                        }
                    });
                });
            });
        self.dry_run_open = open;
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        if self.is_busy() {
            return;
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let p = self.pal();
            let screen = ctx.content_rect();
            egui::Area::new(egui::Id::unique("drop_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let painter = ui.painter();
                    painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(6, 12, 26, 170));
                    let box_r = screen.shrink(48.0);
                    painter.rect_stroke(box_r, CornerRadius::same(16), Stroke::new(2.5, p.accent), egui::StrokeKind::Inside);
                    let msg = if self.saved.settings.lang == "vi" {
                        "Thả thư mục vào đây để thêm vào danh sách quét"
                    } else {
                        "Drop folders here to add them to Scan Locations"
                    };
                    painter.text(box_r.center(), egui::Align2::CENTER_CENTER, msg, egui::FontId::new(20.0, theme::bold_family()), p.accent);
                });
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            let mut added = 0usize;
            for raw in dropped {
                let dir = if raw.is_dir() { raw } else { match raw.parent() { Some(p) => p.to_path_buf(), None => continue } };
                let s = dir.to_string_lossy().to_string();
                let norm = s.trim_end_matches(['\\', '/']).to_lowercase();
                if !self.saved.folders.iter().any(|f| f.path.trim_end_matches(['\\', '/']).to_lowercase() == norm) {
                    self.saved.folders.push(ScanFolder { path: s, ..Default::default() });
                    added += 1;
                }
            }
            if added > 0 {
                self.tab = MainTab::Location;
                self.status = if self.saved.settings.lang == "vi" {
                    format!("Đã thêm {} thư mục bằng kéo thả.", added)
                } else {
                    format!("Added {} folder(s) via drag & drop.", added)
                };
            }
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() || self.preview_open || self.dry_run_open {
            return;
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        if typing {
            return;
        }
        let (ctrl_z, nav_key) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let cz = cmd && i.key_pressed(egui::Key::Z);
            let k = if cmd {
                if i.key_pressed(egui::Key::Num1) { Some(1) }
                else if i.key_pressed(egui::Key::Num2) { Some(2) }
                else if i.key_pressed(egui::Key::Num3) { Some(3) }
                else if i.key_pressed(egui::Key::Num4) { Some(4) }
                else if i.key_pressed(egui::Key::Num5) { Some(5) }
                else if i.key_pressed(egui::Key::Num6) { Some(6) }
                else if i.key_pressed(egui::Key::Num7) { Some(7) }
                else if i.key_pressed(egui::Key::Num8) { Some(8) }
                else if i.key_pressed(egui::Key::Num9) { Some(9) }
                else if i.key_pressed(egui::Key::Num0) { Some(0) }
                else { None }
            } else {
                None
            };
            (cz, k)
        });
        if ctrl_z && self.tab == MainTab::Duplicates {
            if let Some(prev) = self.undo.pop() {
                if let Some(r) = &mut self.result {
                    for (f, m) in r.dupes.iter_mut().zip(prev) {
                        f.marked = m;
                    }
                    self.dup_view.order_dirty = true;
                }
            }
        }
        if let Some(n) = nav_key {
            if !self.is_busy() {
                let has = self.result.is_some();
                let target = match n {
                    1 => Some(MainTab::Home),
                    2 => Some(MainTab::Criteria),
                    3 => Some(MainTab::Location),
                    4 => Some(MainTab::Scan),
                    5 if has => Some(MainTab::Duplicates),
                    6 if has => Some(MainTab::Uniques),
                    7 if has => Some(MainTab::Folders),
                    8 if has => Some(MainTab::Removal),
                    9 => Some(MainTab::Tools),
                    0 => Some(MainTab::Settings),
                    _ => None,
                };
                if let Some(t) = target {
                    self.tab = t;
                }
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.dialog else { return };
        let p = self.pal();
        let title = d.title.clone();
        let text = d.text.clone();
        let has_confirm = d.confirm.is_some();
        let is_destructive = matches!(
            d.confirm,
            Some(Pending::Remove(ops::Operation::Delete) | Pending::ResetAll)
        );
        let mut close = false;
        let mut accept = false;

        // Subtle modal backdrop scrim so popups stand out cleanly from the background.
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("dialog_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                let scrim = if p.dark {
                    Color32::from_rgba_unmultiplied(4, 8, 18, 145)
                } else {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 75)
                };
                ui.painter().rect_filled(screen, 0.0, scrim);
            });

        let (enter, esc) = ctx.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        if esc {
            close = true;
        } else if enter {
            if has_confirm {
                accept = true;
            } else {
                close = true;
            }
        }

        let primary_bg = if is_destructive { p.removal } else { p.accent };
        let primary_fg = if p.dark { Color32::from_rgb(0x06, 0x10, 0x1E) } else { Color32::WHITE };
        let secondary_bg = if p.dark { Color32::from_rgb(0x16, 0x20, 0x35) } else { p.panel_alt };

        egui::Window::new(title)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .auto_sized()
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let dlg_w = 400.0;
                ui.set_min_width(dlg_w);
                ui.set_max_width(dlg_w);
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(14.5).color(p.text)).wrap());
                });
                ui.add_space(16.0);
                theme::laser_divider(ui, &p);
                ui.add_space(12.0);
                let btn_w = 112.0;
                let btn_h = 34.0;
                let gap = 12.0;
                if has_confirm {
                    let row_w = btn_w * 2.0 + gap;
                    let pad = ((dlg_w - row_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let yes_btn = egui::Button::new(RichText::new(self.t("yes")).size(14.0).strong().color(primary_fg))
                            .fill(primary_bg)
                            .stroke(Stroke::new(1.2, primary_bg))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(vec2(btn_w, btn_h));
                        if ui.add(yes_btn).clicked() {
                            accept = true;
                        }
                        ui.add_space(gap);
                        let no_btn = egui::Button::new(RichText::new(self.t("no")).size(14.0).color(p.text_light))
                            .fill(secondary_bg)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(vec2(btn_w, btn_h));
                        if ui.add(no_btn).clicked() {
                            close = true;
                        }
                    });
                } else {
                    let pad = ((dlg_w - btn_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let ok_btn = egui::Button::new(RichText::new(self.t("ok")).size(14.0).strong().color(primary_fg))
                            .fill(primary_bg)
                            .stroke(Stroke::new(1.2, primary_bg))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(vec2(btn_w, btn_h));
                        if ui.add(ok_btn).clicked() {
                            close = true;
                        }
                    });
                }
                ui.add_space(8.0);
            });
        if accept {
            let d = self.dialog.take().unwrap();
            if let Some(a) = d.confirm {
                self.run_pending(a);
            }
        } else if close {
            self.dialog = None;
        }
    }

    fn screenshot_logic(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        if *self.shot_done.lock().unwrap() {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.frame_no >= 12 && !self.shot_requested {
            self.shot_requested = true;
            let done = self.shot_done.clone();
            let c2 = ctx.clone();
            ctx.request_screenshot(move |img: Arc<egui::ColorImage>| {
                let [w, h] = img.size;
                let mut buf = Vec::with_capacity(w * h * 4);
                for px in &img.pixels {
                    buf.extend_from_slice(&[px.r(), px.g(), px.b(), 255]);
                }
                if let Some(im) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = im.save(&path);
                }
                *done.lock().unwrap() = true;
                c2.request_repaint();
            });
        }
    }

    fn receive_thumbs(&mut self, ctx: &egui::Context) {
        const MAX_THUMBS: usize = 400;
        let items: Vec<(String, Option<egui::ColorImage>)> = std::mem::take(&mut *self.thumb_queue.lock().unwrap());
        for (path, img) in items {
            let tex = img.map(|i| ctx.load_texture(path.clone(), i, egui::TextureOptions::LINEAR));
            if self.thumbs.insert(path.clone(), tex).is_none() {
                self.thumb_order.push_back(path);
            }
            while self.thumbs.len() > MAX_THUMBS {
                if let Some(evicted) = self.thumb_order.pop_front() {
                    self.thumbs.remove(&evicted);
                    self.thumb_requested.remove(&evicted);
                } else {
                    break;
                }
            }
        }
        const MAX_THUMB_WORKERS: usize = 4;
        while self.thumb_inflight.load(Ordering::Relaxed) < MAX_THUMB_WORKERS {
            let Some(p) = self.thumb_pending.pop_front() else { break };
            self.thumb_inflight.fetch_add(1, Ordering::Relaxed);
            let q = self.thumb_queue.clone();
            let inflight = self.thumb_inflight.clone();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let img = image::ImageReader::open(&p)
                    .ok()
                    .and_then(|r| r.with_guessed_format().ok())
                    .and_then(|r| r.decode().ok())
                    .map(|i| {
                        let t = i.thumbnail(160, 160).to_rgba8();
                        egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw())
                    });
                q.lock().unwrap().push((p, img));
                inflight.fetch_sub(1, Ordering::Relaxed);
                c.request_repaint();
            });
        }
    }

    /// Queue a thumbnail path for background loading without needing a full `&mut App` borrow during row rendering.
    pub fn request_thumb(&mut self, path: String) {
        if !self.thumbs.contains_key(&path) && self.thumb_requested.insert(path.clone()) {
            self.thumb_pending.push_back(path);
        }
    }

    /// Thumbnail texture for a file, loaded via a bounded worker pool.
    #[allow(dead_code)]
    pub fn thumb(&mut self, _ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.thumbs.get(path) {
            return t.clone();
        }
        if self.thumb_requested.insert(path.to_string()) {
            self.thumb_pending.push_back(path.to_string());
        }
        None
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_no += 1;
        let key = (self.saved.settings.theme, (self.saved.settings.zoom * 100.0) as u32);
        if self.applied_theme != Some(key) {
            let p = self.pal();
            theme::apply_style(&ctx, &p, self.saved.settings.zoom);
            self.applied_theme = Some(key);
        }
        let dt = self.motion.tick(&ctx, self.saved.settings.motion_reduced || self.screenshot.is_some());
        self.poll_scan();
        self.poll_removal();
        let want_inhibit = self.saved.settings.prevent_sleep && self.is_busy() && self.screenshot.is_none();
        if want_inhibit != self.sleep_inhibited {
            platform::set_prevent_sleep(want_inhibit);
            self.sleep_inhibited = want_inhibit;
        }
        self.receive_thumbs(&ctx);

        // Closing: confirm and save.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.screenshot.is_none() {
            if self.is_scanning() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.info(&self.t("exit"), self.t("are you sure you want to cancel the scan"));
            } else if self.is_removing() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.info(&self.t("exit"), self.t("operation in progress cancel before exit"));
            } else if self.saved.settings.confirm_exit && !self.saved.settings.suppress_prompts {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.dialog = Some(Dialog { title: self.t("exit"), text: self.t("are you sure you want to exit"), confirm: Some(Pending::Exit) });
            } else {
                self.allow_close = true;
            }
        }
        if self.allow_close && self.screenshot.is_none() {
            if self.sleep_inhibited {
                platform::set_prevent_sleep(false);
                self.sleep_inhibited = false;
            }
            self.save_settings();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let p = self.pal();
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let full = ui.max_rect();
            theme::cosmic_background(
                ui.painter(),
                full,
                &p,
                self.motion.clock,
                self.saved.settings.cosmic_bg,
                self.saved.settings.motion_reduced,
            );
            let top_h = 46.0;
            let bot_h = 26.0;
            let rail_w = if self.saved.settings.sidebar_collapsed { 60.0 } else { 206.0 };

            let top_rect = egui::Rect::from_min_size(full.min, vec2(full.width(), top_h));
            let bot_rect = egui::Rect::from_min_size(pos2(full.left(), (full.bottom() - bot_h).max(top_rect.bottom())), vec2(full.width(), bot_h));
            let rail_rect = egui::Rect::from_min_max(pos2(full.left(), top_rect.bottom()), pos2(full.left() + rail_w, bot_rect.top()));
            let body_rect = egui::Rect::from_min_max(pos2(rail_rect.right(), top_rect.bottom()), pos2(full.right(), bot_rect.top()));

            if self.immersive() {
                // Widgets need their dark colours on the backdrop, whatever the theme.
                if !theme::palette(self.saved.settings.theme).dark {
                    *ui.visuals_mut() = egui::Visuals::dark();
                }
                let content = body_rect.shrink(12.0);
                if self.tab == MainTab::Tools {
                    tab_junk::paint_backdrop(self, ui, full, content);
                } else {
                    tab_scan::paint_backdrop(self, ui, full, content);
                }
            }

            let mut top_ui = ui.new_child(egui::UiBuilder::new().max_rect(top_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            top_ui.set_clip_rect(top_rect);
            self.top_command_bar(&mut top_ui, &ctx);

            let mut bot_ui = ui.new_child(egui::UiBuilder::new().max_rect(bot_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
            bot_ui.set_clip_rect(bot_rect);
            self.bottom_telemetry_bar(&mut bot_ui);

            let mut rail_ui = ui.new_child(egui::UiBuilder::new().max_rect(rail_rect).layout(egui::Layout::top_down(egui::Align::Min)));
            rail_ui.set_clip_rect(rail_rect);
            self.nav_rail(&mut rail_ui, dt);

            let inner = body_rect.shrink(12.0);
            let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
            content_ui.set_clip_rect(inner);
            match self.tab {
                MainTab::Home => tab_home::show(self, &mut content_ui),
                MainTab::Criteria => tab_criteria::show(self, &mut content_ui),
                MainTab::Location => tab_location::show(self, &mut content_ui),
                MainTab::Scan => tab_scan::show(self, &mut content_ui),
                MainTab::Duplicates => tab_results::show(self, &mut content_ui, false),
                MainTab::Uniques => tab_results::show(self, &mut content_ui, true),
                MainTab::Folders => tab_folders::show(self, &mut content_ui),
                MainTab::Removal => tab_removal::show(self, &mut content_ui),
                MainTab::Tools => tab_tools::show(self, &mut content_ui),
                MainTab::Settings => tab_settings::show(self, &mut content_ui),
            }
        });

        if self.is_removing() && self.tab != MainTab::Removal {
            let screen = ctx.content_rect();
            egui::Area::new(egui::Id::unique("removal_scrim"))
                .order(egui::Order::Middle)
                .fixed_pos(screen.min)
                .show(&ctx, |ui| {
                    let (_, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    let scrim = if p.dark {
                        Color32::from_rgba_unmultiplied(4, 8, 18, 145)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 75)
                    };
                    ui.painter().rect_filled(screen, 0.0, scrim);
                });
            let modal_title = self.removal_job.as_ref().map(|j| self.t(j.progress.lock().unwrap().op.label_key())).unwrap_or_default();
            egui::Window::new(modal_title)
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .min_width(520.0)
                .max_width(520.0)
                .show(&ctx, |ui| {
                    ui.add_space(6.0);
                    tab_removal::show_progress(self, ui, &p);
                    ui.add_space(4.0);
                });
        }

        self.show_preview_window(&ctx);
        self.show_dry_run_window(&ctx);
        self.dialogs(&ctx);
        self.handle_drag_and_drop(&ctx);
        self.handle_global_shortcuts(&ctx);
        if self.home.start_requested {
            self.home.start_requested = false;
            self.start_scan(&ctx);
        }
        self.screenshot_logic(&ctx);

        self.loc.poll();
        let bg_active = self.is_scanning()
            || self.is_removing()
            || self.loc.probing()
            || self.home.virtual_job.is_some()
            || self.tools.empty_job.is_some()
            || self.tools.hash_job.is_some()
            || self.thumb_inflight.load(Ordering::Relaxed) > 0
            || !self.thumb_pending.is_empty();
        if self.immersive() && !self.saved.settings.motion_reduced {
            // The scan backdrop animates at full frame rate.
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else if bg_active || self.motion.transitioning {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        } else if !self.saved.settings.motion_reduced && self.screenshot.is_none() {
            if self.tab == MainTab::Scan {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            } else if p.dark && self.saved.settings.cosmic_bg {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot = None;
    let mut screenshot_theme = None;
    let mut screenshot_tab = None;
    let mut open_folder: Option<PathBuf> = None;
    let mut headless_scan: Vec<String> = Vec::new();
    let mut headless_out: Option<PathBuf> = None;
    let mut open_junk = false;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot = Some(PathBuf::from(&args[i + 1]));
            i += 1;
        } else if args[i] == "--theme" && i + 1 < args.len() {
            screenshot_theme = args[i + 1].parse::<usize>().ok();
            i += 1;
        } else if args[i] == "--tab" && i + 1 < args.len() {
            screenshot_tab = match args[i + 1].as_str() {
                "home" => Some(MainTab::Home),
                "criteria" => Some(MainTab::Criteria),
                "location" => Some(MainTab::Location),
                "scan" => Some(MainTab::Scan),
                "tools" => Some(MainTab::Tools),
                "settings" => Some(MainTab::Settings),
                _ => None,
            };
            i += 1;
        } else if args[i] == "--junk" {
            open_junk = true;
        } else if args[i] == "--scan" && i + 1 < args.len() {
            headless_scan.push(args[i + 1].clone());
            i += 1;
        } else if args[i] == "--out" && i + 1 < args.len() {
            headless_out = Some(PathBuf::from(&args[i + 1]));
            i += 1;
        } else if args[i] == "--open-folder" && i + 1 < args.len() {
            open_folder = Some(PathBuf::from(&args[i + 1]));
            i += 1;
        } else if !args[i].starts_with('-') {
            let p = PathBuf::from(&args[i]);
            if p.is_dir() {
                open_folder = Some(p);
            }
        }
        i += 1;
    }

    // Headless CLI mode: `--scan <folder> [--scan <folder2>] [--out <report.html|csv>]`
    if !headless_scan.is_empty() {
        let input = scan::ScanInput {
            lang: i18n::DEFAULT_LANGUAGE.into(),
            criteria: Criteria::default(),
            folders: headless_scan.into_iter().map(|path| ScanFolder { path, ..Default::default() }).collect(),
            location: LocationOptions::default(),
            ignore_list: vec![],
            virtuals: HashMap::new(),
            find_dup_folders: true,
            hash_cache: None,
        };
        if let Some(res) = scan::run_headless(input) {
            if let Some(out_path) = headless_out {
                let is_html = out_path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
                let content = if is_html {
                    ops::export_html_report(&res, i18n::DEFAULT_LANGUAGE)
                } else {
                    let refs: Vec<&FileItem> = res.dupes.iter().collect();
                    ops::files_to_csv(&refs)
                };
                let _ = std::fs::write(&out_path, content);
            }
        }
        return Ok(());
    }

    let icon = Arc::new(eframe::icon_data::from_png_bytes(include_bytes!(
        "../assets/duplicate-finder.png"
    )).expect("embedded VT Duplicate Clean icon must be a valid PNG"));
    let mut vp = egui::ViewportBuilder::default()
        .with_icon(icon.clone())
        .with_title("VT Duplicate Clean")
        .with_inner_size([1366.0, 768.0])
        .with_min_inner_size([900.0, 560.0]);
    if screenshot.is_some() {
        vp = vp.with_active(false);
        #[cfg(windows)]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    } else {
        vp = vp.with_maximized(true);
    }
    let options = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Glow, ..Default::default() };
    eframe::run_native("VT Duplicate Clean", options, Box::new(move |cc| {
        let mut app = App::new(cc, screenshot, screenshot_theme, screenshot_tab, open_folder, &icon);
        if open_junk {
            app.tab = MainTab::Tools;
            app.tools_tab = tab_junk::TOOL;
        }
        Ok(Box::new(app))
    }))
}
