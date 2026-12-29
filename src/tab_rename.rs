//! Batch rename screen in the Tools tab.

use crate::model::format_size;
use crate::rename::{self, CaseMode, ExtMode, Outcome, Row, Rules, Status};
use crate::tab_tools::{background, take, Slot};
use crate::theme;
use crate::App;
use eframe::egui::{self, RichText};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn file_size(path: &std::path::Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

struct Loaded {
    files: Vec<PathBuf>,
    sizes: Vec<u64>,
    unreadable: usize,
    /// Left out because of the "protect system folders" setting.
    protected: usize,
}

fn drop_protected(mut files: Vec<PathBuf>) -> (Vec<PathBuf>, usize) {
    let before = files.len();
    files.retain(|f| !f.parent().is_some_and(|d| crate::scan::is_system_folder(&d.to_string_lossy())));
    let skipped = before - files.len();
    (files, skipped)
}

struct CollectJob {
    /// `None` if the folder could not be read.
    result: Slot<Option<Loaded>>,
    cancel: Arc<AtomicBool>,
}

/// Preview for one version of the file list and one set of rules.
struct Plan {
    version: u64,
    rules: Rules,
    rows: Result<Vec<Row>, String>,
}

#[derive(Default)]
pub struct RenameState {
    root: String,
    subfolders: bool,
    pattern: String,
    files: Vec<PathBuf>,
    sizes: Vec<u64>,
    /// Bumped whenever the file list or the files behind it change.
    version: u64,
    rules: Rules,
    rows: Vec<Row>,
    planned: Option<(u64, Rules)>,
    regex_error: String,
    done: Vec<(PathBuf, PathBuf)>,
    message: String,
    errors: Vec<String>,
    job: Option<CollectJob>,
    planning: Option<Slot<Plan>>,
    /// `true` for apply, `false` for undo.
    applying: Option<Slot<(bool, Outcome)>>,
}

impl RenameState {
    fn set_files(&mut self, files: Vec<PathBuf>, sizes: Vec<u64>) {
        self.files = files;
        self.sizes = sizes;
        self.version += 1;
    }

    fn current(&self) -> bool {
        self.planned.as_ref().is_some_and(|(v, r)| *v == self.version && *r == self.rules)
    }

    fn busy(&self) -> bool {
        self.job.is_some() || self.applying.is_some()
    }

    /// Collect a finished preview and start the next one if it is out of date.
    fn replan(&mut self, ctx: &egui::Context) {
        if let Some(plan) = take(&self.planning) {
            self.planning = None;
            match plan.rows {
                Ok(rows) => {
                    self.rows = rows;
                    self.regex_error.clear();
                }
                Err(e) => {
                    self.rows.clear();
                    self.regex_error = e;
                }
            }
            self.planned = Some((plan.version, plan.rules));
        }
        if self.planning.is_none() && !self.current() {
            let (files, rules, version) = (self.files.clone(), self.rules.clone(), self.version);
            self.planning = Some(background(ctx, move || Plan { version, rows: rename::plan(&files, &rules), rules }));
        }
    }

    /// Take in the result of an apply (`true`) or undo (`false`).
    fn record(&mut self, apply: bool, outcome: &Outcome) {
        let moved: HashMap<&PathBuf, &PathBuf> = outcome.done.iter().map(|(a, b)| (a, b)).collect();
        let files = self.files.iter().map(|f| moved.get(f).map_or_else(|| f.clone(), |p| (*p).clone())).collect();
        let sizes = std::mem::take(&mut self.sizes);
        self.set_files(files, sizes);
        if !apply {
            // Keep only what could not be reverted, so it can be retried.
            let failed: HashSet<&PathBuf> = outcome.failed.iter().map(|f| &f.0).collect();
            self.done.retain(|(_, to)| failed.contains(to));
        } else if !outcome.done.is_empty() {
            self.done = outcome.done.clone();
            // Keeping the rules would offer to apply them a second time to the new names.
            self.rules = Rules::default();
        }
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    poll(app, &tr);

    theme::section_title(ui, &p, &tr("batch rename"));
    egui::ScrollArea::vertical().id_salt("rename_page").auto_shrink([false, false]).show(ui, |ui| {
        let protect = app.saved.settings.protect_system;
        let st = &mut app.tools.rename;
        ui.add_enabled_ui(st.applying.is_none(), |ui| {
            source_row(st, ui, &p, &tr, protect);
            ui.add_space(6.0);
            rule_controls(&mut st.rules, ui, &tr);
        });
        if st.applying.is_none() {
            st.replan(ui.ctx());
        }
        ui.add_space(6.0);
        action_row(st, ui, &p, &tr);
        ui.add_space(6.0);
        preview(st, ui, &p, &tr);
    });
}

fn poll(app: &mut App, tr: &dyn Fn(&str) -> String) {
    let st = &mut app.tools.rename;
    if let Some(result) = st.job.as_ref().and_then(|j| j.result.lock().unwrap().take()) {
        let cancelled = st.job.take().is_some_and(|j| j.cancel.load(Ordering::Relaxed));
        // A cancelled or failed load leaves the current list alone.
        match result {
            Some(loaded) if !cancelled => {
                st.set_files(loaded.files, loaded.sizes);
                st.errors.clear();
                let mut notes = Vec::new();
                if loaded.protected > 0 {
                    notes.push(tr("protected skipped").replace("{n}", &loaded.protected.to_string()));
                }
                if loaded.unreadable > 0 {
                    notes.push(tr("unreadable skipped").replace("{n}", &loaded.unreadable.to_string()));
                }
                st.message = notes.join(" · ");
            }
            _ if !cancelled => st.message = tr("listing failed"),
            _ => {}
        }
    }

    let Some((apply, outcome)) = take(&st.applying) else { return };
    st.applying = None;
    st.record(apply, &outcome);
    st.message = tr("rename result").replace("{n}", &outcome.done.len().to_string()).replace("{f}", &outcome.failed.len().to_string());
    st.errors = outcome.failed.iter().map(|(path, why)| format!("{}: {why}", path.display())).collect();
    let mut lines: Vec<String> = outcome.done.iter().map(|(from, to)| format!("rename: {} -> {}", from.display(), to.display())).collect();
    lines.extend(st.errors.iter().map(|e| format!("rename failed: {e}")));
    app.log_batch(&lines);
}

fn source_row(st: &mut RenameState, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String, protect: bool) {
    let busy = st.busy();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("folder"));
        ui.add_enabled(!busy, egui::TextEdit::singleline(&mut st.root).desired_width((ui.available_width() - 240.0).clamp(160.0, 420.0)));
        if ui.add_enabled(!busy, egui::Button::new(tr("browse"))).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                st.root = d.to_string_lossy().to_string();
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("file pattern"));
        ui.add_enabled(!busy, egui::TextEdit::singleline(&mut st.pattern).hint_text("*.jpg;*.png").desired_width(160.0));
        ui.checkbox(&mut st.subfolders, tr("scan subfolders"));
        if ui.add_enabled(!busy && !st.root.trim().is_empty(), egui::Button::new(tr("add folder"))).clicked() {
            let root = rename::clean_root(&st.root);
            let patterns = crate::scan::split_patterns(&st.pattern);
            let subfolders = st.subfolders;
            let cancel = Arc::new(AtomicBool::new(false));
            let c = cancel.clone();
            let result = background(ui.ctx(), move || {
                rename::collect_files(&root, subfolders, &patterns, &c).map(|found| {
                    let (files, skipped) = if protect { drop_protected(found.files) } else { (found.files, 0) };
                    let sizes = files.iter().map(|f| file_size(f)).collect();
                    Loaded { files, sizes, unreadable: found.unreadable, protected: skipped }
                })
            });
            st.job = Some(CollectJob { result, cancel });
        }
        if ui.add_enabled(!busy, egui::Button::new(tr("select files"))).clicked() {
            if let Some(picked) = rfd::FileDialog::new().set_title(tr("select files")).pick_files() {
                let mut files = std::mem::take(&mut st.files);
                let mut seen: HashSet<PathBuf> = files.iter().cloned().collect();
                files.extend(picked.into_iter().filter(|f| seen.insert(f.clone())));
                files.sort_by(|a, b| rename::natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
                let sizes = files.iter().map(|f| file_size(f)).collect();
                st.set_files(files, sizes);
            }
        }
        if ui.add_enabled(!busy, egui::Button::new(tr("clear list"))).clicked() {
            st.set_files(Vec::new(), Vec::new());
            st.message.clear();
            st.errors.clear();
        }
    });
    if let Some(job) = &st.job {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("working background")).color(p.accent));
            if ui.small_button(tr("cancel")).clicked() {
                job.cancel.store(true, Ordering::Relaxed);
            }
        });
    }
}

fn rule_controls(r: &mut Rules, ui: &mut egui::Ui, tr: &dyn Fn(&str) -> String) {
    let field = |ui: &mut egui::Ui, label: String, value: &mut String| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(140.0));
    };
    ui.horizontal_wrapped(|ui| {
        field(ui, tr("find text"), &mut r.find);
        field(ui, tr("replace with"), &mut r.replace);
        ui.checkbox(&mut r.use_regex, tr("use regex"));
    });
    ui.horizontal_wrapped(|ui| {
        field(ui, tr("prefix"), &mut r.prefix);
        field(ui, tr("suffix"), &mut r.suffix);
        ui.checkbox(&mut r.strip_accents, tr("remove accents"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("letter case"));
        let cases = [(CaseMode::Keep, "keep"), (CaseMode::Lower, "lowercase"), (CaseMode::Upper, "uppercase"), (CaseMode::Title, "title case")];
        let current = cases.iter().find(|c| c.0 == r.case).map_or("keep", |c| c.1);
        egui::ComboBox::from_id_salt("rename_case").selected_text(tr(current)).show_ui(ui, |ui| {
            for (value, key) in cases {
                ui.selectable_value(&mut r.case, value, tr(key));
            }
        });
        ui.label(tr("extension"));
        let exts = [(ExtMode::Keep, "keep"), (ExtMode::Lower, "lowercase"), (ExtMode::Upper, "uppercase"), (ExtMode::Replace, "new extension")];
        let current = exts.iter().find(|c| c.0 == r.ext).map_or("keep", |c| c.1);
        egui::ComboBox::from_id_salt("rename_ext").selected_text(tr(current)).show_ui(ui, |ui| {
            for (value, key) in exts {
                ui.selectable_value(&mut r.ext, value, tr(key));
            }
        });
        if r.ext == ExtMode::Replace {
            ui.add(egui::TextEdit::singleline(&mut r.new_ext).hint_text("jpg").desired_width(60.0));
        }
    });
    ui.horizontal_wrapped(|ui| {
        let n = &mut r.numbering;
        ui.checkbox(&mut n.enabled, tr("numbering"));
        if n.enabled {
            ui.label(tr("start number"));
            ui.add(egui::DragValue::new(&mut n.start).range(0..=1_000_000_000u64));
            ui.label(tr("step"));
            ui.add(egui::DragValue::new(&mut n.step).range(1..=1_000_000u64));
            ui.label(tr("digits"));
            ui.add(egui::DragValue::new(&mut n.digits).range(1..=10usize));
            ui.checkbox(&mut n.at_start, tr("number first"));
        }
    });
}

fn action_row(st: &mut RenameState, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String) {
    // A preview that is still being built must not be applied.
    let idle = !st.busy() && st.current();
    let ready = st.rows.iter().filter(|r| r.status == Status::Ok).count();
    let (mut apply, mut undo) = (false, false);
    ui.horizontal_wrapped(|ui| {
        apply = ui.add_enabled(idle && ready > 0, egui::Button::new(format!("{} ({ready})", tr("apply rename")))).clicked();
        undo = ui.add_enabled(!st.busy() && !st.done.is_empty(), egui::Button::new(tr("undo rename"))).clicked();
        if st.applying.is_some() || st.planning.is_some() {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("working background")).color(p.accent));
        }
        ui.label(RichText::new(tr("file count").replace("{n}", &st.files.len().to_string())).color(p.text_light));
        ui.label(RichText::new(&st.message).color(p.accent));
    });
    if !st.regex_error.is_empty() {
        ui.label(RichText::new(format!("{}: {}", tr("bad regex"), st.regex_error)).color(p.removal));
    }
    if !st.errors.is_empty() {
        // Every failure stays reachable: a stranded temporary name is only reported here and in the log.
        egui::ScrollArea::vertical().id_salt("rename_errors").max_height(90.0).show(ui, |ui| {
            for e in &st.errors {
                ui.label(RichText::new(e).color(p.removal));
            }
        });
    }
    if apply {
        let rows = st.rows.clone();
        st.applying = Some(background(ui.ctx(), move || (true, rename::apply(&rows))));
    } else if undo {
        let done = st.done.clone();
        st.applying = Some(background(ui.ctx(), move || (false, rename::undo(&done))));
    }
    if apply || undo {
        ui.ctx().request_repaint();
    }
}

fn cell(ui: &mut egui::Ui, width: f32, text: RichText) -> egui::Response {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

fn preview(st: &RenameState, ui: &mut egui::Ui, p: &theme::Palette, tr: &dyn Fn(&str) -> String) {
    let col = ((ui.available_width() - 240.0) * 0.5).max(120.0);
    ui.horizontal(|ui| {
        cell(ui, col, theme::bold(tr("old name"), 13.0));
        cell(ui, col, theme::bold(tr("new name"), 13.0));
        cell(ui, 70.0, theme::bold(tr("size"), 13.0));
        cell(ui, 140.0, theme::bold(tr("status"), 13.0));
    });
    let height = ui.available_height().max(220.0);
    egui::ScrollArea::vertical().id_salt("rename_rows").max_height(height).auto_shrink([false, false]).show_rows(ui, ui.spacing().interact_size.y, st.rows.len(), |ui, range| {
        for i in range {
            let row = &st.rows[i];
            let name = |path: &std::path::Path| path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let (status, bad) = match row.status {
                Status::Ok => (String::new(), false),
                Status::Unchanged => ("—".to_string(), false),
                Status::Invalid => (tr("status invalid"), true),
                Status::Duplicate => (tr("status duplicate"), true),
                Status::Exists => (tr("status exists"), true),
                Status::Missing => (tr("status missing"), true),
            };
            let color = if bad { p.removal } else if row.status == Status::Unchanged { p.text_light } else { p.text };
            ui.horizontal(|ui| {
                cell(ui, col, RichText::new(name(&row.from))).on_hover_text(row.from.to_string_lossy());
                cell(ui, col, RichText::new(&row.new_name).color(color));
                cell(ui, 70.0, RichText::new(format_size(st.sizes.get(i).copied().unwrap_or(0))).monospace());
                cell(ui, 140.0, RichText::new(status).color(color));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_where_nothing_succeeds_keeps_the_previous_undo_and_rules() {
        let mut st = RenameState {
            done: vec![("a".into(), "b".into())],
            rules: Rules { prefix: "x".into(), ..Default::default() },
            ..Default::default()
        };
        st.record(true, &Outcome { done: vec![], failed: vec![("c".into(), "locked".into())] });
        assert_eq!(st.done.len(), 1);
        assert_eq!(st.rules.prefix, "x");
        st.record(true, &Outcome { done: vec![("c".into(), "xc".into())], failed: vec![] });
        assert_eq!(st.done, [(PathBuf::from("c"), PathBuf::from("xc"))]);
        assert!(st.rules == Rules::default());
    }

    #[test]
    fn system_folder_files_are_dropped_and_counted() {
        let windows = PathBuf::from(std::env::var("WINDIR").unwrap()).join("x.txt");
        let (kept, skipped) = drop_protected(vec![windows, "D:\\data\\y.txt".into()]);
        assert_eq!((kept, skipped), (vec![PathBuf::from("D:\\data\\y.txt")], 1));
    }
}
