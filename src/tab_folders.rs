//! Duplicate folders tab: aligned cosmic table linked to duplicate files list.

use crate::icons::{self, Icon};
use crate::model::format_size;
use crate::theme;
use crate::App;
use eframe::egui::{self, RichText, Stroke};

fn set_folder_marks(app: &mut App, folder: &str, on: bool) {
    let sub = app.saved.settings.auto_mark_subfolders;
    let fl = folder.to_lowercase();
    if let Some(r) = &mut app.result {
        for f in r.dupes.iter_mut() {
            let a = f.folder.to_lowercase();
            if (a == fl || (sub && a.starts_with(&format!("{}\\", fl.trim_end_matches('\\'))))) && !f.protected && !f.is_virtual {
                f.marked = on;
            }
        }
    }
    app.dup_view.order_dirty = true;
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let Some(r) = &app.result else { return };

    theme::panel_frame(&p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let (rr, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            icons::paint(ui.painter(), Icon::FolderDup, rr, p.accent);
            ui.label(theme::bold(tr("duplicate folders"), 17.0));
            ui.add_space(12.0);
            ui.checkbox(&mut app.saved.settings.auto_mark_subfolders, tr("automatically mark subfolders on click"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n: usize = r.summary().marked_folder_count;
                let txt = if n == 0 { tr("no folders marked for removal") } else { tr("folders marked for removal").replace("{n}", &n.to_string()) };
                theme::badge_pill(ui, &txt, if n > 0 { p.removal } else { p.text_light }, p.panel_alt, p.border);
            });
        });
        ui.label(RichText::new(tr("duplicate folders description")).color(p.text_light));
        ui.label(RichText::new(tr("duplicate folders info")).small().color(p.text_light));
    });

    ui.add_space(10.0);

    let mut toggles: Vec<(String, bool)> = vec![];
    let mut filter: Option<String> = None;
    theme::panel_frame(&p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height((ui.available_height() - 24.0).max(160.0));
        if r.folders.is_empty() {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(tr("nothing found")).size(16.0).color(p.text_light)));
            return;
        }
        let full_w = ui.available_width();
        let files_w = 84.0;
        let size_w = 104.0;
        let path_w = (full_w - files_w - size_w - 64.0).max(180.0);

        ui.horizontal(|ui| {
            ui.add_space(40.0);
            ui.add_sized(egui::vec2(path_w, 22.0), egui::Label::new(theme::bold(tr("folder"), 13.0)));
            ui.add_sized(egui::vec2(files_w, 22.0), egui::Label::new(theme::bold(tr("files"), 13.0)));
            ui.add_sized(egui::vec2(size_w, 22.0), egui::Label::new(theme::bold(tr("size"), 13.0)));
        });
        theme::laser_divider(ui, &p);

        egui::ScrollArea::vertical().id_salt("dfolders").auto_shrink([false, false]).show(ui, |ui| {
            for (gi, g) in r.folders.iter().enumerate() {
                let (gr, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
                ui.painter().rect_filled(gr, 4.0, if !gi.is_multiple_of(2) { p.alt_group } else { p.panel_alt });
                ui.painter().line_segment([gr.left_top(), gr.right_top()], Stroke::new(1.0, p.border_laser.gamma_multiply(0.5)));
                ui.painter().text(egui::pos2(gr.left() + 8.0, gr.center().y), egui::Align2::LEFT_CENTER, format!("{} {}", tr("folder group"), g.group), egui::FontId::new(13.0, theme::bold_family()), p.text);

                for f in &g.folders {
                    let marked = r.summary().marked_folders.contains(&f.path.to_lowercase());
                    let resp = ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        let mut m = marked;
                        if ui.checkbox(&mut m, "").changed() {
                            toggles.push((f.path.clone(), m));
                        }
                        let (ir, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        icons::paint(ui.painter(), Icon::Folder, ir, egui::Color32::from_rgb(0xF5, 0x9E, 0x0B));
                        let txt = if marked { RichText::new(&f.path).strikethrough() } else { RichText::new(&f.path) };
                        let lab = ui.add_sized(egui::vec2(path_w, 22.0), egui::Label::new(txt).truncate().sense(egui::Sense::click()));
                        ui.add_sized(egui::vec2(files_w, 22.0), egui::Label::new(RichText::new(f.files.to_string()).monospace()));
                        ui.add_sized(egui::vec2(size_w, 22.0), egui::Label::new(RichText::new(format_size(f.size)).monospace()));
                        lab
                    });
                    let lab = resp.inner;
                    let fp = f.path.clone();
                    lab.context_menu(|ui| {
                        if ui.button(tr("mark all selected")).clicked() {
                            toggles.push((fp.clone(), true));
                            ui.close();
                        }
                        if ui.button(tr("unmark all selected")).clicked() {
                            toggles.push((fp.clone(), false));
                            ui.close();
                        }
                        if ui.button(tr("filter in duplicate files tab")).clicked() {
                            filter = Some(fp.clone());
                            ui.close();
                        }
                        if ui.button(tr("copy to clipboard")).clicked() {
                            ui.ctx().copy_text(fp.clone());
                            ui.close();
                        }
                        if ui.button(tr("show folder in windows explorer")).clicked() {
                            crate::ops::open_path(std::path::Path::new(&fp));
                            ui.close();
                        }
                    });
                }
            }
        });
    });
    for (f, on) in toggles {
        set_folder_marks(app, &f, on);
    }
    if let Some(f) = filter {
        app.dup_view.path_filter = Some(f);
        app.dup_view.order_dirty = true;
        app.tab = crate::MainTab::Duplicates;
    }
}
