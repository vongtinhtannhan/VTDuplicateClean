//! Tools tab: empty folders, hash tool, drives monitor, batch rename, folder listing, disk usage, junk cleaner.

use crate::icons::{self, Icon};
use crate::model::*;
use crate::motion;
use crate::theme;
use crate::App;
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
pub struct EmptyProgress {
    pub found: Vec<String>,
    pub scanned: usize,
    pub finished: bool,
}

pub struct EmptyJob {
    pub progress: Arc<Mutex<EmptyProgress>>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default, Clone)]
pub struct HashProgress {
    pub results: Vec<(String, u64, String)>,
    pub done: usize,
    pub total: usize,
    pub finished: bool,
}

pub struct HashJob {
    pub progress: Arc<Mutex<HashProgress>>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct ToolsState {
    pub empty_root: String,
    pub empty_found: Vec<(String, bool)>,
    pub empty_message: String,
    pub empty_job: Option<EmptyJob>,
    pub hash_files: Vec<(String, u64, String)>,
    pub hash_type: usize,
    pub hash_sub: bool,
    pub hash_job: Option<HashJob>,
    pub rename: crate::tab_rename::RenameState,
    pub listing: crate::tab_listing::ListingState,
    pub usage: crate::tab_usage::UsageState,
    pub junk: crate::tab_junk::JunkState,
    /// The sidebar lists every tool, so the page needs no selector of its own.
    pub in_sidebar: bool,
}

fn find_empty_sync(dir: &std::path::Path, out: &mut Vec<String>, count: &mut usize, cancel: &AtomicBool, p: &Arc<Mutex<EmptyProgress>>, ctx: &egui::Context) -> bool {
    if cancel.load(Ordering::Relaxed) {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    let mut empty = true;
    for e in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let path = e.path();
        let Ok(md) = std::fs::symlink_metadata(&path) else {
            empty = false;
            continue;
        };
        if md.file_type().is_symlink() {
            empty = false;
            continue;
        }
        if md.is_dir() {
            *count += 1;
            if (*count).is_multiple_of(32) {
                p.lock().unwrap().scanned = *count;
                ctx.request_repaint();
            }
            if !find_empty_sync(&path, out, count, cancel, p, ctx) {
                empty = false;
            }
        } else {
            empty = false;
        }
    }
    if empty {
        out.push(dir.to_string_lossy().to_string());
    }
    empty
}

pub(crate) type Slot<T> = Arc<Mutex<Option<T>>>;

/// Run `work` off the UI thread; the slot fills when it is done.
pub(crate) fn background<T: Send + 'static>(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Slot<T> {
    let slot: Slot<T> = Arc::new(Mutex::new(None));
    let (out, ctx) = (slot.clone(), ctx.clone());
    std::thread::spawn(move || {
        let value = work();
        *out.lock().unwrap() = Some(value);
        ctx.request_repaint();
    });
    slot
}

pub(crate) fn take<T>(slot: &Option<Slot<T>>) -> Option<T> {
    slot.as_ref().and_then(|s| s.lock().unwrap().take())
}

/// The tools in `tools_body` order, shown both in this tab and as sidebar shortcuts.
pub const TOOLS: [(Icon, &str); 7] = [
    (Icon::Folder, "remove empty folders"),
    (Icon::Hash, "hash tool"),
    (Icon::Drive, "drives"),
    (Icon::Text, "batch rename"),
    (Icon::Save, "folder listing"),
    (Icon::Filter, "disk usage"),
    (Icon::Trash, "junk cleaner"),
];

fn tool_tab(app: &mut App, ui: &mut egui::Ui, idx: usize, icon: Icon, key: &str, w: f32) {
    let p = app.pal();
    let sel = app.tools_tab == idx;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), egui::Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(8), if sel { p.tab_selected } else if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { p.panel_alt });
    ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(if sel { 1.3 } else { 1.0 }, if sel { p.border_laser } else { p.border }), egui::StrokeKind::Inside);
    icons::paint(ui.painter(), icon, egui::Rect::from_min_size(egui::pos2(r.left() + 10.0, r.center().y - 10.0), egui::vec2(20.0, 20.0)), if sel { p.accent } else { p.accent2 });
    ui.painter().text(egui::pos2(r.left() + 38.0, r.center().y), egui::Align2::LEFT_CENTER, app.t(key), egui::FontId::new(13.5, if sel { theme::bold_family() } else { egui::FontFamily::Proportional }), p.text);
    if resp.clicked() {
        app.tools_tab = idx;
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    poll_jobs(app);
    // The cleaner's job view leaves the middle of the page to the effect.
    if app.immersive() {
        crate::tab_junk::show_busy(app, ui);
        return;
    }
    let p = app.pal();
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
        icons::paint(ui.painter(), Icon::Toolbox, r, p.accent);
        ui.label(theme::bold(app.t("tools"), 17.5).color(p.accent));
        ui.label(RichText::new(app.t("tools info")).color(p.text_light));
    });
    ui.add_space(8.0);
    let full_w = ui.available_width();
    let side_w = 216.0;
    if app.tools.in_sidebar {
        tools_body(app, ui, &p);
    } else if full_w >= 760.0 {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (i, (icon, key)) in TOOLS.into_iter().enumerate() {
                    tool_tab(app, ui, i, icon, key, side_w);
                }
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width((full_w - side_w - 12.0).max(300.0));
                tools_body(app, ui, &p);
            });
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            let tw = ((full_w - 10.0) * 0.5).max(160.0);
            for (i, (icon, key)) in TOOLS.into_iter().enumerate() {
                tool_tab(app, ui, i, icon, key, tw);
            }
        });
        ui.add_space(8.0);
        tools_body(app, ui, &p);
    }
}

fn tools_body(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height((ui.available_height() - 24.0).max(240.0));
        match app.tools_tab {
            0 => empty_folders(app, ui),
            1 => hash_tool(app, ui),
            3 => crate::tab_rename::show(app, ui),
            4 => crate::tab_listing::show(app, ui),
            5 => crate::tab_usage::show(app, ui),
            crate::tab_junk::TOOL => crate::tab_junk::show(app, ui),
            _ => drives(app, ui),
        }
    });
}

fn poll_jobs(app: &mut App) {
    if app.tools.empty_job.as_ref().map(|j| j.progress.lock().unwrap().finished).unwrap_or(false) {
        let job = app.tools.empty_job.take().unwrap();
        let found = job.progress.lock().unwrap().found.clone();
        app.tools.empty_found = found.into_iter().map(|d| (d, true)).collect();
        app.tools.empty_message = app.t("n found").replace("{n}", &app.tools.empty_found.len().to_string());
    }
    if app.tools.hash_job.as_ref().map(|j| j.progress.lock().unwrap().finished).unwrap_or(false) {
        let job = app.tools.hash_job.take().unwrap();
        let results = job.progress.lock().unwrap().results.clone();
        app.tools.hash_files = results;
    }
}

fn empty_folders(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("remove empty folders"));
    let busy = app.tools.empty_job.is_some();

    ui.horizontal_wrapped(|ui| {
        ui.label(tr("folder"));
        ui.add_enabled(!busy, egui::TextEdit::singleline(&mut app.tools.empty_root).desired_width((ui.available_width() - 240.0).clamp(180.0, 400.0)));
        if ui.add_enabled(!busy, egui::Button::new(tr("browse"))).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                app.tools.empty_root = d.to_string_lossy().to_string();
            }
        }
        if ui.add_enabled(!busy && !app.tools.empty_root.trim().is_empty(), egui::Button::new(tr("start scan"))).clicked() {
            let root = PathBuf::from(&app.tools.empty_root);
            let root_norm = app.tools.empty_root.trim_end_matches(['\\', '/']).to_string();
            let progress = Arc::new(Mutex::new(EmptyProgress::default()));
            let cancel = Arc::new(AtomicBool::new(false));
            let p_c = progress.clone();
            let c_c = cancel.clone();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let mut v = vec![];
                let mut count = 0usize;
                find_empty_sync(&root, &mut v, &mut count, &c_c, &p_c, &ctx);
                v.retain(|d| !d.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(&root_norm));
                let mut g = p_c.lock().unwrap();
                g.found = if c_c.load(Ordering::Relaxed) { vec![] } else { v };
                g.scanned = count;
                g.finished = true;
                ctx.request_repaint();
            });
            app.tools.empty_job = Some(EmptyJob { progress, cancel });
        }
    });

    if let Some(ej) = &app.tools.empty_job {
        let g = ej.progress.lock().unwrap().clone();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("working background")).color(p.accent));
            ui.label(RichText::new(format!("({})", g.scanned)).monospace().color(p.text_light));
            if ui.small_button(tr("cancel")).clicked() {
                ej.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    ui.add_space(6.0);
    egui::ScrollArea::vertical().id_salt("empties").max_height((ui.available_height() - 60.0).max(120.0)).auto_shrink([false, false]).show(ui, |ui| {
        for (d, on) in app.tools.empty_found.iter_mut() {
            ui.horizontal(|ui| {
                ui.checkbox(on, "");
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), Icon::Folder, r, egui::Color32::from_rgb(0xF5, 0x9E, 0x0B));
                ui.label(d.as_str());
            });
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("clear list")).clicked() {
            app.tools.empty_found.clear();
            app.tools.empty_message.clear();
        }
        let n = app.tools.empty_found.iter().filter(|x| x.1).count();
        if ui.add_enabled(!busy && n > 0, egui::Button::new(tr("remove empty folders"))).clicked() {
            let mut list: Vec<String> = app.tools.empty_found.iter().filter(|x| x.1).map(|x| x.0.clone()).collect();
            list.sort_by_key(|b| std::cmp::Reverse(b.len()));
            let mut removed_set = std::collections::HashSet::new();
            for d in &list {
                if std::fs::remove_dir(d).is_ok() {
                    removed_set.insert(d.clone());
                    app.log(&tr("empty folder removed").replace("{path}", d));
                }
            }
            let removed = removed_set.len();
            app.tools.empty_found.retain(|x| !removed_set.contains(&x.0));
            app.tools.empty_message = crate::i18n::tr(&lang, "n folders have been removed").replace("{n}", &removed.to_string());
        }
        ui.label(RichText::new(&app.tools.empty_message).color(p.accent));
    });
}

fn start_hash_job(app: &mut App, recompute_all: bool, ctx: egui::Context) {
    let t = HashType::ALL[app.tools.hash_type.clamp(1, 9)];
    let mut items = app.tools.hash_files.clone();
    if recompute_all {
        for it in &mut items {
            it.2.clear();
        }
    }
    let total = items.iter().filter(|it| it.2.is_empty()).count();
    let progress = Arc::new(Mutex::new(HashProgress { results: items.clone(), done: 0, total, finished: false }));
    let cancel = Arc::new(AtomicBool::new(false));
    let p_c = progress.clone();
    let c_c = cancel.clone();

    std::thread::spawn(move || {
        let mut done = 0usize;
        for it in &mut items {
            if c_c.load(Ordering::Relaxed) {
                break;
            }
            if it.2.is_empty() {
                it.2 = crate::hashing::hash_file(std::path::Path::new(&it.0), t, None, &c_c).unwrap_or_else(|| "-".into());
                done += 1;
                let mut g = p_c.lock().unwrap();
                g.done = done;
                ctx.request_repaint();
            }
        }
        let mut g = p_c.lock().unwrap();
        g.results = items;
        g.finished = true;
        ctx.request_repaint();
    });

    app.tools.hash_job = Some(HashJob { progress, cancel });
}

fn hash_tool(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("hash tool"));
    let busy = app.tools.hash_job.is_some();
    let mut trigger_new = false;
    let mut trigger_all = false;

    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!busy, egui::Button::new(tr("select files"))).clicked() {
            if let Some(files) = rfd::FileDialog::new().set_title(tr("select files")).pick_files() {
                for f in files {
                    let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                    app.tools.hash_files.push((f.to_string_lossy().to_string(), size, String::new()));
                }
                trigger_new = true;
            }
        }
        if ui.add_enabled(!busy, egui::Button::new(tr("add folder"))).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                let mut stack = vec![d];
                while let Some(dir) = stack.pop() {
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for e in rd.flatten() {
                            let pth = e.path();
                            let Ok(md) = std::fs::symlink_metadata(&pth) else { continue };
                            if md.file_type().is_symlink() {
                                continue;
                            }
                            if md.is_dir() {
                                if app.tools.hash_sub {
                                    stack.push(pth);
                                }
                            } else if md.is_file() {
                                app.tools.hash_files.push((pth.to_string_lossy().to_string(), md.len(), String::new()));
                            }
                        }
                    }
                }
                trigger_new = true;
            }
        }
        ui.checkbox(&mut app.tools.hash_sub, tr("scan subfolders"));
        ui.label(tr("hash"));
        let mut ht = app.tools.hash_type.clamp(1, 9);
        ui.add_enabled_ui(!busy, |ui| {
            egui::ComboBox::from_id_salt("htool").selected_text(HashType::ALL[ht].name()).show_ui(ui, |ui| {
                for (i, h) in HashType::ALL.iter().enumerate().skip(1) {
                    ui.selectable_value(&mut ht, i, h.name());
                }
            });
        });
        if ht != app.tools.hash_type {
            app.tools.hash_type = ht;
            trigger_all = true;
        }
        if ui.add_enabled(!busy, egui::Button::new(tr("clear list"))).clicked() {
            app.tools.hash_files.clear();
        }
    });
    if app.tools.hash_type == 0 {
        app.tools.hash_type = 1;
    }
    if trigger_all {
        start_hash_job(app, true, ui.ctx().clone());
    } else if trigger_new {
        start_hash_job(app, false, ui.ctx().clone());
    }

    if let Some(hj) = &app.tools.hash_job {
        let g = hj.progress.lock().unwrap().clone();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("calculating hashes")).color(p.accent));
            ui.label(RichText::new(format!("{} / {}", g.done, g.total)).monospace());
            if ui.small_button(tr("cancel")).clicked() {
                hj.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    ui.add_space(6.0);
    egui::ScrollArea::vertical().id_salt("hashes").auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("hgrid").striped(true).num_columns(4).spacing([16.0, 4.0]).show(ui, |ui| {
            ui.label(theme::bold(tr("file name"), 13.0));
            ui.label(theme::bold(tr("size"), 13.0));
            ui.label(theme::bold(tr("hash"), 13.0));
            ui.label("");
            ui.end_row();
            let mut counts = std::collections::HashMap::new();
            for f in &app.tools.hash_files {
                if !f.2.is_empty() && f.2 != "-" {
                    *counts.entry(f.2.clone()).or_insert(0) += 1;
                }
            }
            for f in &app.tools.hash_files {
                ui.label(&f.0);
                ui.label(RichText::new(format_size(f.1)).monospace());
                let dup = counts.get(&f.2).copied().unwrap_or(0) > 1;
                ui.label(RichText::new(&f.2).monospace().color(if dup { p.removal } else { p.text }));
                if ui.small_button(tr("copy")).clicked() {
                    ui.ctx().copy_text(f.2.clone());
                }
                ui.end_row();
            }
        });
    });
}

fn drives(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("drives"));
    ui.horizontal(|ui| {
        if ui.button(tr("refresh list")).clicked() {
            app.loc.refresh();
        }
        if app.loc.probing() {
            ui.spinner();
        }
    });
    app.loc.ensure();
    app.loc.poll();
    ui.add_space(8.0);
    for d in app.loc.drives.clone() {
        let kind_label = tr(d.kind.i18n_key());
        let icon_col = d.kind.color(d.online, &p);
        let badge_bg = if d.kind == crate::tab_location::DriveKind::Optical {
            p.panel_alt
        } else {
            icon_col.linear_multiply(0.16)
        };
        theme::info_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                icons::paint(ui.painter(), d.kind.icon(), r, icon_col);
                let title_name = if d.label.is_empty() { kind_label.as_str() } else { d.label.as_str() };
                ui.label(theme::bold(format!("{} ({})", title_name, d.mount.trim_end_matches('\\')), 14.0));
                theme::badge_pill(ui, &kind_label, icon_col, badge_bg, icon_col);
                if !d.online {
                    theme::badge_pill(ui, &tr("drive offline"), p.removal, p.removal.linear_multiply(0.16), p.removal);
                }
                if let Some(target) = &d.target {
                    ui.label(RichText::new(format!("-> {}", target)).small().monospace().color(p.text_light));
                }
                if d.total > 0 {
                    let used = d.total.saturating_sub(d.free);
                    let frac = used as f32 / d.total as f32;
                    let col = if frac > 0.9 { p.removal } else if frac > 0.75 { p.warning } else { icon_col };
                    motion::orbital_bar(ui, &p, frac, 220.0, 10.0, col);
                    ui.label(RichText::new(format!("{} {} / {}", tr("free space"), format_size(d.free), format_size(d.total))).monospace());
                } else {
                    ui.label(RichText::new("-").monospace().color(p.text_light));
                }
            });
        });
        ui.add_space(4.0);
    }

    if !app.virtuals.is_empty() {
        ui.add_space(10.0);
        theme::section_title(ui, &p, &tr("virtual folders"));
        let mut names: Vec<String> = app.virtuals.keys().cloned().collect();
        names.sort_by_key(|s| s.to_lowercase());
        for name in names {
            if let Some(vf) = app.virtuals.get(&name) {
                let total_sz: u64 = vf.files.iter().map(|f| f.size).sum();
                theme::info_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                        icons::paint(ui.painter(), Icon::Orbit, r, p.accent2);
                        ui.label(theme::bold(&vf.name, 14.0));
                        theme::badge_pill(ui, &tr("virtual folder badge"), p.accent2, p.accent2.linear_multiply(0.16), p.accent2);
                        ui.label(RichText::new(format!("{} {} · {}", vf.files.len(), tr("files"), format_size(total_sz))).monospace().color(p.text_light));
                    });
                });
                ui.add_space(4.0);
            }
        }
    }
}
