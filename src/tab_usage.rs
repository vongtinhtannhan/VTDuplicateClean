//! Disk usage screen in the Tools tab.

use crate::model::format_size;
use crate::tab_tools::{background, Slot};
use crate::theme;
use crate::usage::{self, Report};
use crate::App;
use eframe::egui::{self, RichText};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

const TOP_FILES: usize = 200;

struct AnalyzeJob {
    result: Slot<Option<Report>>,
    cancel: Arc<AtomicBool>,
    seen: Arc<AtomicUsize>,
}

/// An entry waiting for the user to confirm, or being recycled.
#[derive(Clone)]
struct Target {
    rel: Vec<OsString>,
    path: PathBuf,
    size: u64,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum View {
    #[default]
    Folders,
    Largest,
    Types,
}

#[derive(Default)]
pub struct UsageState {
    root: String,
    report: Option<Report>,
    /// Folder being shown, as names below the report root.
    open: Vec<OsString>,
    view: View,
    largest: Vec<(Vec<OsString>, u64)>,
    types: Vec<(String, u64, u64)>,
    message: String,
    job: Option<AnalyzeJob>,
    confirm: Option<Target>,
    trashing: Option<(Target, Slot<Result<(), String>>)>,
}

impl UsageState {
    fn refresh_summaries(&mut self) {
        let Some(report) = &self.report else { return };
        self.largest = report.largest(TOP_FILES);
        self.types = report.by_type();
    }
}

enum Action {
    Open(OsString),
    Show(PathBuf),
    Copy(PathBuf),
    Trash(Vec<OsString>, u64),
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let protect = app.saved.settings.protect_system;
    poll(app, &tr);
    let st = &mut app.tools.usage;

    theme::section_title(ui, &p, &tr("disk usage"));
    let busy = st.job.is_some() || st.trashing.is_some();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("folder"));
        ui.add_enabled(!busy, egui::TextEdit::singleline(&mut st.root).desired_width((ui.available_width() - 240.0).clamp(160.0, 420.0)));
        if ui.add_enabled(!busy, egui::Button::new(tr("browse"))).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                st.root = d.to_string_lossy().to_string();
            }
        }
        if ui.add_enabled(!busy && !st.root.trim().is_empty(), egui::Button::new(tr("analyze"))).clicked() {
            let root = crate::rename::clean_root(&st.root);
            let cancel = Arc::new(AtomicBool::new(false));
            let seen = Arc::new(AtomicUsize::new(0));
            let (c, s) = (cancel.clone(), seen.clone());
            let result = background(ui.ctx(), move || usage::analyze(&root, &c, &s));
            st.job = Some(AnalyzeJob { result, cancel, seen });
            st.message.clear();
            st.confirm = None;
        }
    });

    if let Some(job) = &st.job {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("working background")).color(p.accent));
            ui.label(RichText::new(format!("({})", job.seen.load(Ordering::Relaxed))).monospace().color(p.text_light));
            if ui.small_button(tr("cancel")).clicked() {
                job.cancel.store(true, Ordering::Relaxed);
            }
        });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }
    if st.trashing.is_some() {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("moving to recycle bin")).color(p.accent));
        });
    }
    if !st.message.is_empty() {
        ui.label(RichText::new(&st.message).color(p.accent));
    }
    confirm_bar(st, ui, &p, &tr, protect);

    let Some(report) = &st.report else { return };
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let total = tr("usage summary")
            .replace("{size}", &format_size(report.tree.size))
            .replace("{files}", &report.tree.files.to_string())
            .replace("{folders}", &report.folders.to_string());
        ui.label(theme::bold(total, 14.0));
        if report.unreadable > 0 {
            ui.label(RichText::new(tr("unreadable skipped").replace("{n}", &report.unreadable.to_string())).color(p.warning));
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (view, key) in [(View::Folders, "view folders"), (View::Largest, "view largest"), (View::Types, "view types")] {
            ui.selectable_value(&mut st.view, view, tr(key));
        }
        ui.separator();
        if ui.button(tr("save txt")).clicked() {
            if let Some(path) = rfd::FileDialog::new().set_title(tr("save txt")).set_file_name("usage.txt").add_filter("TXT", &["txt"]).save_file() {
                let text = report.text(TOP_FILES, [&tr("view folders"), &tr("view largest"), &tr("view types")]);
                st.message = match std::fs::write(&path, crate::listing::file_bytes(&text)) {
                    Ok(()) => format!("{}: {}", tr("file saved"), path.display()),
                    Err(e) => format!("{}: {e}", tr("save failed")),
                };
            }
        }
    });

    let mut action = None;
    match st.view {
        View::Folders => folder_view(report, &mut st.open, ui, &p, &tr, busy, &mut action),
        View::Largest => largest_view(report, &st.largest, ui, &p, &tr, busy, &mut action),
        View::Types => type_view(report, &st.types, ui, &p, &tr),
    }
    match action {
        Some(Action::Open(name)) => st.open.push(name),
        Some(Action::Show(path)) => crate::ops::show_in_explorer(&path.to_string_lossy()),
        Some(Action::Copy(path)) => ui.ctx().copy_text(path.to_string_lossy().into_owned()),
        Some(Action::Trash(rel, size)) => {
            let path = report.root.join(rel.iter().collect::<PathBuf>());
            match usage::can_trash(&path, protect) {
                Ok(()) => st.confirm = Some(Target { rel, path, size }),
                Err(key) => st.message = format!("{}: {}", tr(key), path.display()),
            }
        }
        None => return,
    }
    ui.ctx().request_repaint();
}

fn poll(app: &mut App, tr: &dyn Fn(&str) -> String) {
    let st = &mut app.tools.usage;
    if let Some(result) = st.job.as_ref().and_then(|j| j.result.lock().unwrap().take()) {
        let cancelled = st.job.take().is_some_and(|j| j.cancel.load(Ordering::Relaxed));
        // A cancelled or failed run leaves the previous report on screen.
        match result {
            Some(report) if !cancelled => {
                st.report = Some(report);
                st.open.clear();
                st.refresh_summaries();
            }
            _ if !cancelled => st.message = tr("listing failed"),
            _ => {}
        }
    }

    let Some(result) = st.trashing.as_ref().and_then(|(_, slot)| slot.lock().unwrap().take()) else { return };
    let Some((target, _)) = st.trashing.take() else { return };
    let line = match result {
        Ok(()) => {
            if let Some(report) = &mut st.report {
                report.remove(&target.rel);
            }
            st.refresh_summaries();
            st.message = format!("{}: {}", tr("moved to recycle bin"), target.path.display());
            format!("recycled: {}", target.path.display())
        }
        Err(e) => {
            st.message = format!("{}: {e}", tr("recycle failed"));
            format!("recycle failed: {}: {e}", target.path.display())
        }
    };
    app.log(&line);
}

/// Always asks, whatever the "suppress prompts" setting says: this can take a whole folder tree.
fn confirm_bar(st: &mut UsageState, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String, protect: bool) {
    let Some(target) = st.confirm.clone() else { return };
    let (mut yes, mut no) = (false, false);
    theme::info_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::bold(tr("confirm recycle").replace("{size}", &format_size(target.size)), 13.5).color(p.removal));
        ui.label(RichText::new(target.path.to_string_lossy()).monospace());
        ui.horizontal(|ui| {
            yes = ui.button(tr("to recycle bin")).clicked();
            no = ui.button(tr("cancel")).clicked();
        });
    });
    if yes {
        st.confirm = None;
        // Checked again: the setting or the disk may have changed since the question.
        match usage::can_trash(&target.path, protect) {
            Ok(()) => {
                let path = target.path.clone();
                let slot = background(ui.ctx(), move || trash::delete(path).map_err(|e| e.to_string()));
                st.trashing = Some((target, slot));
            }
            Err(key) => st.message = tr(key),
        }
    } else if no {
        st.confirm = None;
    }
    if yes || no {
        ui.ctx().request_repaint();
    }
}

fn cell(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        add(ui);
    });
}

fn share_bar(ui: &mut egui::Ui, p: &theme::Palette, part: u64, whole: u64) {
    let share = if whole == 0 { 0.0 } else { part as f32 / whole as f32 };
    cell(ui, 160.0, |ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(100.0, 10.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 3.0, p.panel_alt);
        let filled = egui::Rect::from_min_size(r.min, egui::vec2(r.width() * share, r.height()));
        ui.painter().rect_filled(filled, 3.0, p.accent);
        ui.label(RichText::new(format!("{:.0}%", share * 100.0)).monospace());
    });
}

fn row_buttons(ui: &mut egui::Ui, tr: &dyn Fn(&str) -> String, busy: bool, path: PathBuf, rel: Vec<OsString>, size: u64, action: &mut Option<Action>) {
    if ui.small_button(tr("open in explorer")).clicked() {
        *action = Some(Action::Show(path.clone()));
    }
    if ui.small_button(tr("copy path")).clicked() {
        *action = Some(Action::Copy(path));
    }
    if ui.add_enabled(!busy, egui::Button::new(tr("to recycle bin")).small()).clicked() {
        *action = Some(Action::Trash(rel, size));
    }
}

fn name_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() - 640.0).clamp(160.0, 520.0)
}

fn folder_view(report: &Report, open: &mut Vec<OsString>, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String, busy: bool, action: &mut Option<Action>) {
    // A recycled or re-analysed folder may no longer exist.
    while report.folder(open).is_none() {
        open.pop();
    }
    let Some(folder) = report.folder(open) else { return };
    let here = report.root.join(open.iter().collect::<PathBuf>());
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!open.is_empty(), egui::Button::new(tr("up one level"))).clicked() {
            open.pop();
            ui.ctx().request_repaint();
        }
        ui.label(RichText::new(here.to_string_lossy()).monospace().color(p.text_light));
    });
    let rows = folder.rows();
    let height = ui.available_height().max(200.0);
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::both().id_salt("usage_folders").max_height(height).auto_shrink([false, false]).show_rows(ui, row_height, rows.len(), |ui, range| {
        let width = name_width(ui);
        for row in &rows[range] {
            let mut rel = open.clone();
            rel.push(row.name.clone());
            ui.horizontal(|ui| {
                cell(ui, width, |ui| {
                    if row.is_dir {
                        let label = RichText::new(format!("{}\\", row.name.to_string_lossy())).color(p.accent);
                        if ui.add(egui::Label::new(label).truncate().sense(egui::Sense::click())).clicked() {
                            *action = Some(Action::Open(row.name.clone()));
                        }
                    } else {
                        ui.add(egui::Label::new(row.name.to_string_lossy()).truncate());
                    }
                });
                cell(ui, 80.0, |ui| {
                    ui.label(RichText::new(format_size(row.size)).monospace());
                });
                share_bar(ui, p, row.size, folder.size);
                cell(ui, 70.0, |ui| {
                    ui.label(RichText::new(row.files.to_string()).monospace().color(p.text_light));
                });
                row_buttons(ui, tr, busy, here.join(&row.name), rel, row.size, action);
            });
        }
    });
}

fn largest_view(report: &Report, largest: &[(Vec<OsString>, u64)], ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String, busy: bool, action: &mut Option<Action>) {
    let height = ui.available_height().max(200.0);
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::both().id_salt("usage_largest").max_height(height).auto_shrink([false, false]).show_rows(ui, row_height, largest.len(), |ui, range| {
        let width = name_width(ui) + 160.0;
        for (rel, size) in &largest[range] {
            let shown = rel.iter().collect::<PathBuf>();
            let path = report.root.join(&shown);
            ui.horizontal(|ui| {
                cell(ui, width, |ui| {
                    ui.add(egui::Label::new(shown.to_string_lossy()).truncate()).on_hover_text(path.to_string_lossy());
                });
                cell(ui, 80.0, |ui| {
                    ui.label(RichText::new(format_size(*size)).monospace().color(p.text));
                });
                row_buttons(ui, tr, busy, path.clone(), rel.clone(), *size, action);
            });
        }
    });
}

fn type_view(report: &Report, types: &[(String, u64, u64)], ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String) {
    let height = ui.available_height().max(200.0);
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical().id_salt("usage_types").max_height(height).auto_shrink([false, false]).show_rows(ui, row_height, types.len(), |ui, range| {
        for (ext, size, count) in &types[range] {
            ui.horizontal(|ui| {
                cell(ui, 160.0, |ui| {
                    ui.label(if ext.is_empty() { tr("no extension") } else { ext.clone() });
                });
                cell(ui, 80.0, |ui| {
                    ui.label(RichText::new(format_size(*size)).monospace());
                });
                share_bar(ui, p, *size, report.tree.size);
                ui.label(RichText::new(tr("file count").replace("{n}", &count.to_string())).color(p.text_light));
            });
        }
    });
}
