//! Folder listing screen in the Tools tab.

use crate::listing::{self, Include, Listing, Options, Style};
use crate::theme;
use crate::App;
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const PREVIEW_LINES: usize = 2000;

struct ListJob {
    result: Arc<Mutex<Option<Option<Listing>>>>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct ListingState {
    root: String,
    pattern: String,
    opts: Options,
    listing: Option<Listing>,
    preview: Vec<String>,
    total_lines: usize,
    /// Folder and options the current list was built from.
    built_for: Option<(String, Options)>,
    message: String,
    job: Option<ListJob>,
}

impl ListingState {
    fn wanted(&self) -> (String, Options) {
        let mut opts = self.opts.clone();
        opts.patterns = crate::scan::split_patterns(&self.pattern);
        (crate::rename::clean_root(&self.root).to_string_lossy().into_owned(), opts)
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let st = &mut app.tools.listing;

    let finished = st.job.as_ref().and_then(|j| j.result.lock().unwrap().take());
    if let Some(result) = finished {
        let cancelled = st.job.take().is_some_and(|j| j.cancel.load(Ordering::Relaxed));
        match result {
            Some(l) => {
                st.total_lines = l.text.lines().count();
                st.preview = l.text.lines().take(PREVIEW_LINES).map(str::to_string).collect();
                st.listing = Some(l);
            }
            None => {
                st.built_for = None;
                if !cancelled {
                    st.message = tr("listing failed");
                }
            }
        }
    }
    // Never copy or save a list that no longer matches what is on screen.
    if st.listing.is_some() && st.built_for.as_ref() != Some(&st.wanted()) {
        st.listing = None;
        st.preview.clear();
        st.message.clear();
    }

    theme::section_title(ui, &p, &tr("folder listing"));
    let busy = st.job.is_some();

    ui.horizontal_wrapped(|ui| {
        ui.label(tr("folder"));
        ui.add_enabled(!busy, egui::TextEdit::singleline(&mut st.root).desired_width((ui.available_width() - 240.0).clamp(160.0, 420.0)));
        if ui.add_enabled(!busy, egui::Button::new(tr("browse"))).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                st.root = d.to_string_lossy().to_string();
            }
        }
    });
    ui.add_enabled_ui(!busy, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("include items"));
            let items = [(Include::Both, "files and folders"), (Include::Files, "files only"), (Include::Folders, "folders only")];
            let current = items.iter().find(|i| i.0 == st.opts.include).map_or("files and folders", |i| i.1);
            egui::ComboBox::from_id_salt("list_include").selected_text(tr(current)).show_ui(ui, |ui| {
                for (value, key) in items {
                    ui.selectable_value(&mut st.opts.include, value, tr(key));
                }
            });
            ui.label(tr("output style"));
            let styles = [(Style::Tree, "style tree"), (Style::Name, "style name"), (Style::Relative, "style relative"), (Style::FullPath, "style full path")];
            let current = styles.iter().find(|i| i.0 == st.opts.style).map_or("style tree", |i| i.1);
            egui::ComboBox::from_id_salt("list_style").selected_text(tr(current)).show_ui(ui, |ui| {
                for (value, key) in styles {
                    ui.selectable_value(&mut st.opts.style, value, tr(key));
                }
            });
            ui.label(tr("max depth"));
            let unlimited = tr("unlimited");
            ui.add(egui::DragValue::new(&mut st.opts.depth).range(0..=99usize).custom_formatter(move |v, _| {
                if v < 1.0 { unlimited.clone() } else { format!("{v:.0}") }
            }));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("file pattern"));
            ui.add(egui::TextEdit::singleline(&mut st.pattern).hint_text("*.jpg;*.png").desired_width(160.0));
            ui.checkbox(&mut st.opts.skip_hidden, tr("skip hidden items"));
            ui.checkbox(&mut st.opts.with_size, tr("with size"));
            ui.checkbox(&mut st.opts.with_modified, tr("with date"));
        });
    });

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!busy && !st.root.trim().is_empty(), egui::Button::new(tr("create list"))).clicked() {
            let (root, opts) = st.wanted();
            st.built_for = Some((root.clone(), opts.clone()));
            st.listing = None;
            st.preview.clear();
            st.message.clear();
            let result = Arc::new(Mutex::new(None));
            let cancel = Arc::new(AtomicBool::new(false));
            let (r, c, ctx) = (result.clone(), cancel.clone(), ui.ctx().clone());
            std::thread::spawn(move || {
                let built = listing::build(&PathBuf::from(root), &opts, &c);
                *r.lock().unwrap() = Some(built);
                ctx.request_repaint();
            });
            st.job = Some(ListJob { result, cancel });
        }
        let ready = st.listing.is_some();
        if ui.add_enabled(ready, egui::Button::new(tr("copy all"))).clicked() {
            if let Some(l) = &st.listing {
                ui.ctx().copy_text(l.text.clone());
            }
        }
        if ui.add_enabled(ready, egui::Button::new(tr("save txt"))).clicked() {
            if let Some(l) = &st.listing {
                if let Some(path) = rfd::FileDialog::new().set_title(tr("save txt")).set_file_name("list.txt").add_filter("TXT", &["txt"]).save_file() {
                    st.message = match std::fs::write(&path, listing::file_bytes(&l.text)) {
                        Ok(()) => format!("{}: {}", tr("file saved"), path.display()),
                        Err(e) => format!("{}: {e}", tr("save failed")),
                    };
                }
            }
        }
        if let Some(job) = &st.job {
            ui.add(egui::Spinner::new());
            ui.label(RichText::new(tr("working background")).color(p.accent));
            if ui.small_button(tr("cancel")).clicked() {
                job.cancel.store(true, Ordering::Relaxed);
            }
        }
        ui.label(RichText::new(&st.message).color(p.accent));
    });

    if let Some(l) = &st.listing {
        let summary = tr("listing summary")
            .replace("{files}", &l.files.to_string())
            .replace("{folders}", &l.folders.to_string())
            .replace("{errors}", &l.errors.to_string());
        ui.label(RichText::new(summary).color(p.text_light));
        if st.total_lines > st.preview.len() {
            ui.label(RichText::new(tr("preview truncated").replace("{n}", &st.preview.len().to_string())).color(p.warning));
        }
    }
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
    let height = ui.available_height().max(160.0);
    egui::ScrollArea::both().id_salt("listing_preview").max_height(height).auto_shrink([false, false]).show_rows(ui, row_height, st.preview.len(), |ui, range| {
        for line in &st.preview[range] {
            ui.add(egui::Label::new(RichText::new(line).monospace()).extend());
        }
    });
}
