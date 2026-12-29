//! Windows junk cleaner screen in the Tools tab. While it scans or cleans, the chosen
//! scan effect covers the window and the figures sit in two columns beside it.

use crate::junk::{self, Cleaned, Filter, Found};
use crate::junk_rules::{Item, Kind, Level, Special, ITEMS};
use crate::junk_win;
use crate::model::format_size;
use crate::tab_tools::{background, take, Slot};
use crate::theme;
use crate::App;
use eframe::egui::{self, vec2, RichText};
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Index of this tool in `tab_tools::TOOLS`.
pub const TOOL: usize = 6;
const LISTED: usize = 500;

#[derive(Default)]
struct ItemScan {
    groups: Vec<(Filter, Vec<Found>)>,
    files: u64,
    /// `None` when Windows cannot tell beforehand.
    bytes: Option<u64>,
    /// False when the program or folder is not on this PC.
    present: bool,
}

enum Outcome {
    Scanned(Vec<Option<ItemScan>>, HashSet<usize>),
    Cleaned { done: Cleaned, errors: Vec<String>, stopped: bool },
}

/// Figures the worker updates while the screen reads them.
#[derive(Default)]
struct Meter {
    cancel: AtomicBool,
    /// Files and bytes found, or deleted and freed.
    tally: junk::Tally,
    steps: AtomicUsize,
    current: Mutex<String>,
}

struct Job {
    cleaning: bool,
    /// Items to go through when scanning, files to delete when cleaning.
    total: usize,
    items: Vec<usize>,
    meter: Arc<Meter>,
    result: Slot<Outcome>,
    started: Instant,
    history: Vec<f32>,
    sampled: (Instant, usize),
    /// Set when cleaning ends; the panel then stays until the user closes it.
    finished: Option<Finished>,
}

struct Finished {
    summary: String,
    errors: Vec<String>,
    seconds: u64,
}

#[derive(Default)]
pub struct JunkState {
    chosen: Vec<bool>,
    scans: Vec<Option<ItemScan>>,
    running: HashSet<usize>,
    job: Option<Job>,
    /// Present while the confirmation is open: the advanced items agreed to.
    confirm: Option<HashSet<usize>>,
    viewing: Option<usize>,
    message: String,
    errors: Vec<String>,
}

impl JunkState {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn ensure(&mut self) {
        if self.chosen.len() != ITEMS.len() {
            self.chosen = ITEMS.iter().map(|i| i.level == Level::Basic).collect();
            self.scans = ITEMS.iter().map(|_| None).collect();
        }
    }

    /// Chosen items that have something to clean.
    fn ready(&self, admin: bool) -> Vec<usize> {
        (0..ITEMS.len())
            .filter(|&i| self.chosen[i] && (admin || !ITEMS[i].admin))
            .filter(|&i| {
                self.scans[i].as_ref().is_some_and(|s| match ITEMS[i].kind {
                    Kind::Files(_) => s.files > 0,
                    Kind::Special(_) => s.present && s.bytes != Some(0),
                })
            })
            .collect()
    }

    fn total_of(&self, items: &[usize]) -> u64 {
        items.iter().filter_map(|&i| self.scans[i].as_ref().and_then(|s| s.bytes)).sum()
    }
}

fn scan_item(item: &Item, meter: &Meter) -> ItemScan {
    let mut scan = ItemScan::default();
    match item.kind {
        Kind::Files(targets) => {
            let mut total = 0;
            for target in targets {
                let Some(base) = junk_win::base_dir(target.base) else { continue };
                for root in junk::expand(&base, target.pattern) {
                    scan.present = true;
                    *meter.current.lock().unwrap() = root.dir.display().to_string();
                    let found = junk::collect(&root, &target.filter, &meter.cancel, &meter.tally);
                    let size: u64 = found.iter().map(|f| f.size).sum();
                    total += size;
                    scan.files += found.len() as u64;
                    scan.groups.push((target.filter, found));
                }
            }
            scan.bytes = Some(total);
        }
        Kind::Special(what) => {
            scan.present = true;
            scan.bytes = junk_win::special_size(what);
            meter.tally.bytes.fetch_add(scan.bytes.unwrap_or(0), Ordering::Relaxed);
            // Only measured here; Disk Cleanup does the removing.
            if what == Special::WindowsOld && scan.bytes.is_none() {
                if let Some(drive) = junk_win::base_dir(crate::junk_rules::Base::SystemDrive) {
                    let size = junk::expand(&drive, "Windows.old").iter().flat_map(|r| junk::collect(r, &junk::ALL, &meter.cancel, &meter.tally)).map(|f| f.size).sum();
                    scan.bytes = Some(size);
                }
            }
        }
    }
    scan
}

fn open_programs() -> HashSet<usize> {
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let names: HashSet<String> = system.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect();
    (0..ITEMS.len()).filter(|&i| ITEMS[i].process.iter().any(|p| names.contains(&p.to_lowercase()))).collect()
}

fn start_scan(st: &mut JunkState, ctx: &egui::Context) {
    let admin = junk_win::is_admin();
    let items: Vec<usize> = (0..ITEMS.len()).filter(|&i| admin || !ITEMS[i].admin).collect();
    let meter = Arc::new(Meter::default());
    let (m, list) = (meter.clone(), items.clone());
    let result = background(ctx, move || {
        let running = open_programs();
        let mut scans: Vec<Option<ItemScan>> = ITEMS.iter().map(|_| None).collect();
        for i in list {
            if m.cancel.load(Ordering::Relaxed) {
                break;
            }
            scans[i] = Some(scan_item(&ITEMS[i], &m));
            m.steps.fetch_add(1, Ordering::Relaxed);
        }
        Outcome::Scanned(scans, running)
    });
    st.message.clear();
    st.errors.clear();
    st.confirm = None;
    st.viewing = None;
    st.job = Some(Job { cleaning: false, total: items.len(), items, meter, result, started: Instant::now(), history: Vec::new(), sampled: (Instant::now(), 0), finished: None });
}

fn start_clean(st: &mut JunkState, ctx: &egui::Context, items: Vec<usize>, log: PathBuf, names: Vec<String>) {
    // The work takes the file lists with it; a new scan is needed afterwards.
    let work: Vec<(usize, String, ItemScan)> = items.iter().zip(names).filter_map(|(&i, name)| st.scans[i].take().map(|s| (i, name, s))).collect();
    let total = work.iter().map(|(_, _, s)| s.files as usize).sum::<usize>().max(1);
    let meter = Arc::new(Meter::default());
    let m = meter.clone();
    let result = background(ctx, move || {
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(log).ok().map(std::io::BufWriter::new);
        let mut note = |line: String| {
            if let Some(log) = &mut log {
                let _ = writeln!(log, "{line}");
            }
        };
        note(format!("=== {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")));
        let mut done = Cleaned::default();
        let mut errors = Vec::new();
        for (i, name, scan) in work {
            if m.cancel.load(Ordering::Relaxed) {
                break;
            }
            match ITEMS[i].kind {
                Kind::Files(_) => {
                    for (filter, files) in &scan.groups {
                        let part = junk::clean(files, filter, &m.cancel, &m.tally, &mut |path| {
                            let text = path.display().to_string();
                            note(text.clone());
                            *m.current.lock().unwrap() = text;
                        });
                        done.files += part.files;
                        done.bytes += part.bytes;
                        done.skipped += part.skipped;
                    }
                }
                Kind::Special(what) => {
                    *m.current.lock().unwrap() = name.clone();
                    match junk_win::run_special(what) {
                        Ok(()) => {
                            let freed = scan.bytes.unwrap_or(0);
                            done.bytes += freed;
                            m.tally.bytes.fetch_add(freed, Ordering::Relaxed);
                            note(format!("done: {name}"));
                        }
                        Err(e) => {
                            note(format!("failed: {name}: {e}"));
                            errors.push(format!("{name}: {e}"));
                        }
                    }
                }
            }
        }
        Outcome::Cleaned { done, errors, stopped: m.cancel.load(Ordering::Relaxed) }
    });
    st.message.clear();
    st.errors.clear();
    st.confirm = None;
    st.job = Some(Job { cleaning: true, total, items, meter, result, started: Instant::now(), history: Vec::new(), sampled: (Instant::now(), 0), finished: None });
}

fn poll(st: &mut JunkState, tr: &dyn Fn(&str) -> String) {
    let Some(job) = &mut st.job else { return };
    let Some(outcome) = take(&Some(job.result.clone())) else { return };
    let stopped_scan = job.meter.cancel.load(Ordering::Relaxed);
    let seconds = job.started.elapsed().as_secs();
    if !job.cleaning {
        st.job = None;
    }
    match outcome {
        Outcome::Scanned(scans, running) => {
            if stopped_scan {
                st.message = tr("junk stopped");
            } else {
                st.scans = scans;
                st.running = running;
            }
        }
        Outcome::Cleaned { done, errors, stopped } => {
            // Sizes are stale now.
            st.scans.iter_mut().for_each(|s| *s = None);
            st.message = tr(if stopped { "junk cleaned stopped" } else { "junk cleaned" })
                .replace("{size}", &format_size(done.bytes))
                .replace("{files}", &done.files.to_string())
                .replace("{skipped}", &done.skipped.to_string());
            st.errors = errors.clone();
            if let Some(job) = &mut st.job {
                job.finished = Some(Finished { summary: st.message.clone(), errors, seconds });
            }
        }
    }
}

/// Behind the whole window while a job runs.
pub fn paint_backdrop(app: &mut App, ui: &egui::Ui, window: egui::Rect, content: egui::Rect) {
    let reduced = app.saved.settings.motion_reduced;
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let Some(job) = &mut app.tools.junk.job else { return };
    let files = job.meter.tally.files.load(Ordering::Relaxed);
    let bytes = job.meter.tally.bytes.load(Ordering::Relaxed);
    let done = if job.cleaning { files } else { job.meter.steps.load(Ordering::Relaxed) };
    let finished = job.finished.as_ref().map(|f| f.seconds);
    let target = if finished.is_some() { 1.0 } else { (done as f32 / job.total.max(1) as f32).clamp(0.0, 1.0) };
    let since = job.sampled.0.elapsed().as_secs_f32();
    if since >= 0.25 && finished.is_none() {
        job.history.push(files.saturating_sub(job.sampled.1) as f32 / since);
        if job.history.len() > 60 {
            job.history.remove(0);
        }
        job.sampled = (Instant::now(), files);
    }
    let el = finished.unwrap_or_else(|| job.started.elapsed().as_secs());
    let rate = job.history.last().copied().unwrap_or(0.0);
    let current = job.meter.current.lock().unwrap().clone();
    let caption = tr(match (job.cleaning, finished) {
        (_, Some(_)) => "junk done",
        (true, None) => "junk cleaning",
        (false, None) => "junk scanning",
    });
    let history = job.history.clone();
    let cleaning = job.cleaning;

    let dt = ui.input(|i| i.stable_dt).min(0.1);
    let smooth = app.motion.approach_progress(target, dt, reduced);
    if !reduced {
        app.motion.scan_time += f64::from(dt);
    }
    let inset = crate::tab_scan::side_width(content.width()) + 12.0;
    let focus = if content.width() - 2.0 * inset >= 280.0 { content.shrink2(vec2(inset, 0.0)) } else { content };
    crate::hologram::scan_hologram(ui.painter(), window, focus, app.saved.settings.scan_effect, &crate::hologram::HoloSpec {
        time: app.motion.scan_time,
        progress: smooth,
        paused: false,
        reduced,
        value: &format!("{}%", (smooth * 100.0).round() as u32),
        caption: &caption,
        readouts: [
            (tr("total time taken"), format!("{}:{:02}:{:02}", el / 3600, (el / 60) % 60, el % 60)),
            (tr("files"), files.to_string()),
            (tr(if cleaning { "junk clean speed" } else { "scan speed" }), format!("{} {}", rate.round() as u64, tr("files_per_sec_unit"))),
            (tr(if cleaning { "junk freed" } else { "junk found" }), format_size(bytes)),
        ],
        current: &current,
        history: &history,
    });
}

/// The two columns beside the effect.
pub fn show_busy(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    poll(&mut app.tools.junk, &tr);
    let mut close = false;
    let mon = &mut app.sysmon;
    let Some(job) = &app.tools.junk.job else {
        ui.ctx().request_repaint();
        return;
    };
    if app.saved.settings.motion_reduced {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }
    let width = crate::tab_scan::side_width(ui.available_width());
    let height = ui.available_height();
    let steps = job.meter.steps.load(Ordering::Relaxed);
    let bytes = job.meter.tally.bytes.load(Ordering::Relaxed);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            theme::panel_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::section_title(ui, &p, &tr("junk cleaner"));
                egui::ScrollArea::vertical().id_salt("junk busy").max_height((height - 80.0).max(120.0)).show(ui, |ui| {
                    for (at, &i) in job.items.iter().enumerate() {
                        let (mark, colour) = if job.finished.is_some() {
                            ("✔", p.success)
                        } else if job.cleaning {
                            ("•", p.text)
                        } else if at < steps {
                            ("✔", p.success)
                        } else if at == steps {
                            ("▶", p.accent)
                        } else {
                            ("•", p.text_light)
                        };
                        ui.label(RichText::new(format!("{mark} {}", label(&tr, ITEMS[i].name))).color(colour));
                    }
                });
            });
        });
        ui.add_space((ui.available_width() - width).max(0.0));
        ui.allocate_ui_with_layout(vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            theme::panel_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::bold(tr(if job.finished.is_some() { "junk done" } else if job.cleaning { "junk cleaning" } else { "junk scanning" }), 15.0).color(p.accent));
                ui.add_space(6.0);
                ui.label(tr(if job.cleaning { "junk freed" } else { "junk found" }));
                ui.label(theme::bold(format_size(bytes), 24.0));
                ui.label(RichText::new(format!("{} {}", job.meter.tally.files.load(Ordering::Relaxed), tr("files"))).color(p.text_light));
                ui.add_space(8.0);
                crate::tab_scan::system_load(mon, ui, &p);
                ui.add_space(10.0);
                if let Some(done) = &job.finished {
                    ui.label(&done.summary);
                    for error in &done.errors {
                        ui.label(RichText::new(error).color(p.warning));
                    }
                    ui.add_space(8.0);
                    if ui.add(egui::Button::new(theme::bold(tr("junk close"), 13.5)).min_size(vec2(120.0, 30.0))).clicked() {
                        close = true;
                    }
                } else {
                    let stopping = job.meter.cancel.load(Ordering::Relaxed);
                    if ui.add_enabled(!stopping, egui::Button::new(tr(if stopping { "cancelling" } else { "cancel" }))).clicked() {
                        job.meter.cancel.store(true, Ordering::Relaxed);
                    }
                }
            });
        });
    });
    if close {
        app.tools.junk.job = None;
        ui.ctx().request_repaint();
    }
}

/// A list row with a thin rule under it, which lights up while the pointer is on the row.
struct Row {
    top: f32,
    /// Reserved before the contents so the highlight sits behind them.
    behind: egui::layers::ShapeIdx,
}

impl Row {
    fn start(ui: &egui::Ui) -> Self {
        Row { top: ui.cursor().top(), behind: ui.painter().add(egui::Shape::Noop) }
    }

    fn finish(self, ui: &mut egui::Ui, p: &theme::Palette) {
        let across = ui.max_rect().x_range();
        let bottom = ui.cursor().top() - ui.spacing().item_spacing.y * 0.5;
        let rect = egui::Rect::from_x_y_ranges(across, self.top..=bottom);
        let painter = ui.painter();
        if ui.rect_contains_pointer(rect) {
            painter.set(self.behind, egui::Shape::rect_filled(rect, egui::CornerRadius::same(5), p.accent.gamma_multiply(0.10)));
            // Wide and faint under narrow and bright reads as a glow.
            for (width, strength) in [(7.0, 0.10), (3.5, 0.28), (1.2, 1.0)] {
                painter.hline(across, bottom, egui::Stroke::new(width, p.accent.gamma_multiply(strength)));
            }
        } else {
            painter.hline(across, bottom, egui::Stroke::new(1.0, p.border.gamma_multiply(0.7)));
        }
    }
}

/// Generic items are translated; product names are shown as written.
fn label(tr: &dyn Fn(&str) -> String, name: &str) -> String {
    if name.starts_with("junk ") { tr(name) } else { name.to_string() }
}

fn size_text(scan: &ItemScan) -> String {
    scan.bytes.map_or_else(|| "—".into(), format_size)
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let log = app.data_dir.join("junk_log.txt");
    let st = &mut app.tools.junk;
    st.ensure();
    let admin = junk_win::is_admin();

    theme::section_title(ui, &p, &tr("junk cleaner"));
    if let Some(i) = st.viewing {
        file_list(st, ui, &p, &tr, i);
        return;
    }
    if st.confirm.is_some() {
        confirm(st, ui, &p, &tr, admin, log);
        return;
    }

    let ready = st.ready(admin);
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("junk scan")).clicked() {
            start_scan(st, ui.ctx());
        }
        let clean = tr("junk clean n").replace("{size}", &format_size(st.total_of(&ready)));
        if ui.add_enabled(!ready.is_empty(), egui::Button::new(theme::bold(clean, 13.5))).clicked() {
            st.confirm = Some(HashSet::new());
        }
        ui.separator();
        for (key, upto) in [("junk basic", Some(Level::Basic)), ("junk deep", Some(Level::Deep)), ("junk none", None)] {
            if ui.button(tr(key)).clicked() {
                // Advanced items are only ever ticked one by one.
                for (i, item) in ITEMS.iter().enumerate() {
                    st.chosen[i] = match upto {
                        Some(Level::Basic) => item.level == Level::Basic,
                        Some(_) => item.level != Level::Advanced,
                        None => false,
                    };
                }
            }
        }
        if !admin && ui.button(tr("junk as admin")).on_hover_text(tr("junk as admin tip")).clicked() && junk_win::relaunch_elevated() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
    if !st.message.is_empty() {
        ui.label(RichText::new(&st.message).color(p.accent));
    }
    for error in &st.errors {
        ui.label(RichText::new(error).color(p.warning));
    }
    if st.scans.iter().all(Option::is_none) {
        ui.label(RichText::new(tr("junk scan first")).color(p.text_light));
    }
    ui.add_space(4.0);

    egui::ScrollArea::vertical().id_salt("junk items").auto_shrink([false, false]).show(ui, |ui| {
        for (level, title, info) in [(Level::Basic, "junk basic", "junk basic info"), (Level::Deep, "junk deep", "junk deep info"), (Level::Advanced, "junk advanced", "junk advanced info")] {
            ui.add_space(6.0);
            ui.label(theme::bold(tr(title), 15.0).color(p.accent));
            ui.label(RichText::new(tr(info)).size(11.5).color(p.text_light));
            for (i, item) in ITEMS.iter().enumerate().filter(|(_, item)| item.level == level) {
                // After a scan, programs that are not installed drop out of the list.
                if st.scans[i].as_ref().is_some_and(|s| !s.present) {
                    continue;
                }
                let locked = item.admin && !admin;
                let row = Row::start(ui);
                ui.horizontal(|ui| {
                    ui.add_enabled(!locked, egui::Checkbox::new(&mut st.chosen[i], ""));
                    ui.label(label(&tr, item.name));
                    if item.admin {
                        let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                        crate::icons::paint(ui.painter(), crate::icons::Icon::Lock, r, p.warning);
                        resp.on_hover_text(tr("junk needs admin"));
                    }
                    if st.running.contains(&i) {
                        ui.label(RichText::new(tr("junk app open")).size(11.5).color(p.warning));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(scan) = &st.scans[i] {
                            if scan.files > 0 && matches!(item.kind, Kind::Files(_)) && ui.small_button(tr("junk view")).clicked() {
                                st.viewing = Some(i);
                            }
                            ui.label(RichText::new(size_text(scan)).monospace());
                        }
                    });
                });
                if !item.note.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(28.0);
                        ui.label(RichText::new(tr(item.note)).size(11.0).color(p.text_light));
                    });
                }
                row.finish(ui, &p);
            }
        }
    });
}

fn file_list(st: &mut JunkState, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String, i: usize) {
    let Some(scan) = &st.scans[i] else {
        st.viewing = None;
        return;
    };
    let mut files: Vec<&Found> = scan.groups.iter().flat_map(|(_, f)| f).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.size));
    let back = ui
        .horizontal(|ui| {
            let back = ui.button(tr("junk back")).clicked();
            ui.label(theme::bold(format!("{}: {} {} — {}", label(tr, ITEMS[i].name), scan.files, tr("files"), size_text(scan)), 14.0));
            back
        })
        .inner;
    if files.len() > LISTED {
        ui.label(RichText::new(tr("junk largest shown").replace("{n}", &LISTED.to_string())).color(p.text_light));
    }
    let shown = files.len().min(LISTED);
    egui::ScrollArea::vertical().id_salt("junk files").auto_shrink([false, false]).show_rows(ui, 21.0, shown, |ui, rows| {
        for f in &files[rows] {
            let row = Row::start(ui);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:>10}", format_size(f.size))).monospace().color(p.text_light));
                ui.add(egui::Label::new(f.path.display().to_string()).truncate());
            });
            row.finish(ui, p);
        }
    });
    if back {
        st.viewing = None;
    }
}

fn confirm(st: &mut JunkState, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String, admin: bool, log: PathBuf) {
    let items = st.ready(admin);
    let Some(mut agreed) = st.confirm.take() else { return };
    ui.label(theme::bold(tr("junk confirm").replace("{size}", &format_size(st.total_of(&items))), 15.0).color(p.warning));
    ui.label(RichText::new(tr("junk permanent")).color(p.warning));
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("junk confirm").max_height((ui.available_height() - 60.0).max(120.0)).show(ui, |ui| {
        for &i in &items {
            let Some(scan) = &st.scans[i] else { continue };
            ui.label(format!("• {} — {}", label(tr, ITEMS[i].name), size_text(scan)));
            // Each advanced item is agreed to on its own.
            if ITEMS[i].level == Level::Advanced {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    let mut yes = agreed.contains(&i);
                    if ui.checkbox(&mut yes, format!("{} {}", tr("junk understand"), tr(ITEMS[i].note))).changed() {
                        if yes {
                            agreed.insert(i);
                        } else {
                            agreed.remove(&i);
                        }
                    }
                });
            }
        }
    });
    ui.add_space(8.0);
    let all_agreed = items.iter().all(|i| ITEMS[*i].level != Level::Advanced || agreed.contains(i));
    let mut keep = true;
    ui.horizontal(|ui| {
        if ui.add_enabled(all_agreed && !items.is_empty(), egui::Button::new(theme::bold(tr("junk clean now"), 13.5))).clicked() {
            let names = items.iter().map(|&i| label(tr, ITEMS[i].name)).collect();
            start_clean(st, ui.ctx(), items.clone(), log.clone(), names);
            keep = false;
        }
        if ui.button(tr("cancel")).clicked() {
            keep = false;
        }
    });
    if keep {
        st.confirm = Some(agreed);
    }
}
