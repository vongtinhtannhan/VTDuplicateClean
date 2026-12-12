//! Scan criteria tab: cosmic mode cards, duplicate options, and search filters.

use crate::icons::{self, Icon};
use crate::model::*;
use crate::theme;
use crate::App;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, RichText, Stroke};

fn unit_combo(ui: &mut egui::Ui, id: &str, v: &mut SizeUnit, with_percent: bool, tr: &impl Fn(&str) -> String) {
    let mut units = vec![SizeUnit::Bytes, SizeUnit::KB, SizeUnit::MB, SizeUnit::GB, SizeUnit::TB];
    if with_percent {
        units.push(SizeUnit::Percent);
    }
    egui::ComboBox::from_id_salt(id).width(72.0).selected_text(tr(v.name())).show_ui(ui, |ui| {
        for u in units {
            ui.selectable_value(v, u, tr(u.name()));
        }
    });
}

fn secs_edit(ui: &mut egui::Ui, v: &mut u64) {
    let mut h = *v / 3600;
    let mut m = (*v / 60) % 60;
    let mut s = *v % 60;
    ui.add(egui::DragValue::new(&mut h).range(0..=999).suffix("h"));
    ui.add(egui::DragValue::new(&mut m).range(0..=59).suffix("m"));
    ui.add(egui::DragValue::new(&mut s).range(0..=59).suffix("s"));
    *v = h * 3600 + m * 60 + s;
}

fn mode_tab(app: &mut App, ui: &mut egui::Ui, mode: ScanMode, icon: Icon, w: f32) {
    let p = app.pal();
    let sel = app.saved.criteria.mode == mode;
    let (r, resp) = ui.allocate_exact_size(vec2(w, 46.0), egui::Sense::click());
    let fill = if sel {
        p.tab_selected
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        p.panel_alt
    };
    ui.painter().rect_filled(r, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(8),
        Stroke::new(if sel { 1.4 } else { 1.0 }, if sel { p.border_laser } else { p.border }),
        egui::StrokeKind::Inside,
    );
    let cb = egui::Rect::from_min_size(pos2(r.left() + 12.0, r.center().y - 8.0), vec2(16.0, 16.0));
    ui.painter().rect_stroke(cb, 4.0, Stroke::new(1.2, if sel { p.accent } else { p.text_light }), egui::StrokeKind::Inside);
    if sel {
        icons::paint(ui.painter(), Icon::Check, cb.shrink(2.0), p.accent);
    }
    icons::paint(ui.painter(), icon, egui::Rect::from_min_size(pos2(r.left() + 36.0, r.center().y - 11.0), vec2(22.0, 22.0)), if sel { p.accent } else { p.text_light });
    ui.painter().text(
        pos2(r.left() + 66.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        app.t(mode.key()),
        egui::FontId::new(14.0, if sel { theme::bold_family() } else { egui::FontFamily::Proportional }),
        p.text,
    );
    if resp.clicked() {
        app.saved.criteria.mode = mode;
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let enabled = !app.is_busy();
    egui::ScrollArea::vertical().id_salt("crit").auto_shrink([false, false]).show(ui, |ui| {
        ui.add_enabled_ui(enabled, |ui| {
            let full_w = ui.available_width();
            // --- Scan mode ---
            theme::panel_frame(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if full_w >= 760.0 {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            mode_tab(app, ui, ScanMode::Regular, Icon::Fingerprint, 196.0);
                            mode_tab(app, ui, ScanMode::Image, Icon::Camera, 196.0);
                            mode_tab(app, ui, ScanMode::Audio, Icon::Music, 196.0);
                            mode_tab(app, ui, ScanMode::Video, Icon::Video, 196.0);
                        });
                        ui.add_space(16.0);
                        ui.vertical(|ui| {
                            ui.set_min_height(198.0);
                            match app.saved.criteria.mode {
                                ScanMode::Regular => regular_mode(app, ui),
                                ScanMode::Image => image_mode(app, ui),
                                ScanMode::Audio => audio_mode(app, ui),
                                ScanMode::Video => video_mode(app, ui),
                            }
                        });
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        let tw = ((ui.available_width() - 10.0) * 0.5).max(160.0);
                        mode_tab(app, ui, ScanMode::Regular, Icon::Fingerprint, tw);
                        mode_tab(app, ui, ScanMode::Image, Icon::Camera, tw);
                        mode_tab(app, ui, ScanMode::Audio, Icon::Music, tw);
                        mode_tab(app, ui, ScanMode::Video, Icon::Video, tw);
                    });
                    ui.add_space(8.0);
                    match app.saved.criteria.mode {
                        ScanMode::Regular => regular_mode(app, ui),
                        ScanMode::Image => image_mode(app, ui),
                        ScanMode::Audio => audio_mode(app, ui),
                        ScanMode::Video => video_mode(app, ui),
                    }
                }
            });
            ui.add_space(10.0);
            if full_w >= 860.0 {
                let w = (ui.available_width() - 12.0) * 0.5;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        theme::panel_frame(&p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            more_options(app, ui);
                        });
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        theme::panel_frame(&p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            filters(app, ui);
                        });
                    });
                });
            } else {
                theme::panel_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    more_options(app, ui);
                });
                ui.add_space(10.0);
                theme::panel_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    filters(app, ui);
                });
            }
        });
    });
}

fn mode_header(app: &App, ui: &mut egui::Ui, mode: ScanMode, icon: Icon) {
    let p = app.pal();
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::hover());
        icons::paint(ui.painter(), icon, r, p.accent2);
        ui.label(theme::bold(app.t(mode.key()), 17.5).color(p.accent2));
    });
    ui.add_space(4.0);
}

fn choice(ui: &mut egui::Ui, p: &theme::Palette, selected: bool, title: &str, desc: &str) -> bool {
    let fill = if selected { p.select } else { Color32::TRANSPARENT };
    let mut clicked = false;
    egui::Frame::new()
        .fill(fill)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .stroke(Stroke::new(if selected { 1.1 } else { 0.0 }, p.border_laser))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(600.0));
            clicked = ui.radio(selected, theme::bold(title, 14.0)).clicked();
            ui.label(RichText::new(desc).small().color(p.text_light));
        });
    clicked
}

fn regular_mode(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    mode_header(app, ui, ScanMode::Regular, Icon::Fingerprint);
    let c = &mut app.saved.criteria;
    let (t_same, d_same, t_sim, d_sim, t_ign, d_ign) = (
        crate::i18n::tr(&app.saved.settings.lang, "same content"),
        crate::i18n::tr(&app.saved.settings.lang, "same content desc"),
        crate::i18n::tr(&app.saved.settings.lang, "similar content"),
        crate::i18n::tr(&app.saved.settings.lang, "similar content desc"),
        crate::i18n::tr(&app.saved.settings.lang, "ignore content"),
        crate::i18n::tr(&app.saved.settings.lang, "ignore content desc"),
    );
    let tr = |k: &str| crate::i18n::tr(&app.saved.settings.lang, k);
    if choice(ui, &p, c.reg_content == RegContent::Same, &t_same, &d_same) {
        c.reg_content = RegContent::Same;
    }
    if c.reg_content == RegContent::Same {
        egui::CollapsingHeader::new(tr("advanced settings")).id_salt("regadv").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("content comparison type"));
                egui::ComboBox::from_id_salt("hashtype").selected_text(tr(c.hash_type.name())).show_ui(ui, |ui| {
                    for h in HashType::ALL {
                        if h != HashType::Crc32 {
                            ui.selectable_value(&mut c.hash_type, h, tr(h.name()));
                        }
                    }
                });
            });
        });
    }
    if choice(ui, &p, c.reg_content == RegContent::Similar, &t_sim, &d_sim) {
        c.reg_content = RegContent::Similar;
    }
    if c.reg_content == RegContent::Similar {
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            ui.label(tr("similar"));
            ui.add(egui::Slider::new(&mut c.similar_percent, 50..=100).suffix("%"));
        });
    }
    if choice(ui, &p, c.reg_content == RegContent::Ignore, &t_ign, &d_ign) {
        c.reg_content = RegContent::Ignore;
    }
}

fn image_mode(app: &mut App, ui: &mut egui::Ui) {
    mode_header(app, ui, ScanMode::Image, Icon::Camera);
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let c = &mut app.saved.criteria;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::bold(tr("photo similarity"), 14.0));
        egui::ComboBox::from_id_salt("imsim").width(180.0).selected_text(tr(c.image_sim.key())).show_ui(ui, |ui| {
            for s in ImageSim::ALL {
                ui.selectable_value(&mut c.image_sim, s, tr(s.key()));
            }
        });
        if c.image_sim == ImageSim::Custom {
            ui.add(egui::Slider::new(&mut c.image_custom, 50..=100).suffix("%"));
        }
    });
    ui.add_space(6.0);
    egui::Grid::new("imgrid").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
        ui.checkbox(&mut c.find_rotated, tr("find rotated"));
        ui.checkbox(&mut c.find_flipped, tr("find flipped"));
        ui.end_row();
        ui.horizontal(|ui| {
            ui.checkbox(&mut c.same_dimensions, tr("same resolution"));
            if c.same_dimensions {
                ui.add(egui::DragValue::new(&mut c.dim_tolerance).range(0..=1000).suffix(" px"));
            }
        });
        ui.checkbox(&mut c.same_aspect, tr("same aspect ratio"));
        ui.end_row();
        ui.checkbox(&mut c.match_histogram, tr("match histogram"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut c.group_time_taken, tr("group by time taken")).on_hover_text(tr("photo exif scope"));
            if c.group_time_taken {
                ui.add(egui::DragValue::new(&mut c.time_taken_tol).range(0..=86400).suffix(" s"));
            }
        });
        ui.end_row();
        ui.checkbox(&mut c.raw_support, tr("camera raw image support"));
        ui.end_row();
    });
}

fn tag_row(ui: &mut egui::Ui, lang: &str, label: &str, v: &mut TagMatch, id: &str) {
    let tr = |k: &str| crate::i18n::tr(lang, k);
    ui.label(tr(label));
    egui::ComboBox::from_id_salt(id).width(200.0).selected_text(tr(v.key())).show_ui(ui, |ui| {
        for t in TagMatch::ALL {
            ui.selectable_value(v, t, tr(t.key()));
        }
    });
    ui.end_row();
}

fn audio_mode(app: &mut App, ui: &mut egui::Ui) {
    mode_header(app, ui, ScanMode::Audio, Icon::Music);
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let text_light = app.pal().text_light;
    let c = &mut app.saved.criteria;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::bold(tr("audio match settings"), 14.0));
        let name = |m: MediaContent| match m {
            MediaContent::Exact => tr("match exact audio data"),
            MediaContent::Similar => tr("similar audio"),
            MediaContent::Ignore => tr("ignore content"),
        };
        egui::ComboBox::from_id_salt("audmode").width(280.0).selected_text(name(c.audio_content)).show_ui(ui, |ui| {
            for m in [MediaContent::Exact, MediaContent::Similar, MediaContent::Ignore] {
                ui.selectable_value(&mut c.audio_content, m, name(m));
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.audio_match_length, tr("match by length"));
        ui.label(tr("permitted length difference in secs"));
        ui.add(egui::DragValue::new(&mut c.audio_length_tol).range(0..=600).suffix(" s"));
    });
    ui.add_space(4.0);
    ui.label(RichText::new(tr("media comparison scope")).small().color(text_light));
    ui.label(theme::bold(tr("audio tags"), 14.0));
    egui::Grid::new("atags").num_columns(2).spacing([20.0, 4.0]).show(ui, |ui| {
        tag_row(ui, &lang, "title", &mut c.tag_title, "tt");
        tag_row(ui, &lang, "artist", &mut c.tag_artist, "ta");
        tag_row(ui, &lang, "album", &mut c.tag_album, "tal");
    });
}

fn video_mode(app: &mut App, ui: &mut egui::Ui) {
    mode_header(app, ui, ScanMode::Video, Icon::Video);
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let text_light = app.pal().text_light;
    let c = &mut app.saved.criteria;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::bold(tr("video match settings"), 14.0));
        let name = |m: MediaContent| match m {
            MediaContent::Exact => tr("hash video"),
            MediaContent::Similar => tr("similar video length"),
            MediaContent::Ignore => tr("ignore content"),
        };
        egui::ComboBox::from_id_salt("vidmode").width(280.0).selected_text(name(c.video_content)).show_ui(ui, |ui| {
            for m in [MediaContent::Exact, MediaContent::Similar, MediaContent::Ignore] {
                ui.selectable_value(&mut c.video_content, m, name(m));
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.video_match_length, tr("match by length"));
        ui.label(tr("permitted length difference in secs"));
        ui.add(egui::DragValue::new(&mut c.video_length_tol).range(0..=600).suffix(" s"));
    });
    ui.add_space(4.0);
    ui.label(RichText::new(tr("media comparison scope")).small().color(text_light));
    ui.label(theme::bold(tr("video tags"), 14.0));
    egui::Grid::new("vtags").num_columns(2).spacing([20.0, 4.0]).show(ui, |ui| {
        tag_row(ui, &lang, "title", &mut c.vtag_title, "vt");
    });
}

fn more_options(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("more duplicate options"));
    ui.add_space(4.0);
    let c = &mut app.saved.criteria;
    let same_content = c.mode == ScanMode::Regular && c.reg_content == RegContent::Same;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.same_name, tr("same file name"));
        ui.checkbox(&mut c.same_ext, tr("same file extension"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.similar_names, tr("similar file names"));
        ui.checkbox(&mut c.ignore_copy_suffix, tr("ignore copy suffix"));
    });
    theme::laser_divider(ui, &p);
    ui.add_enabled_ui(!same_content, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut c.same_size, tr("same size"));
            if c.same_size {
                ui.label(tr("tolerance"));
                let max_tol = if c.size_tol_unit == SizeUnit::Percent { 100 } else { u32::MAX as u64 };
                ui.add(egui::DragValue::new(&mut c.size_tol).range(0..=max_tol));
                unit_combo(ui, "sztol", &mut c.size_tol_unit, true, &tr);
                if c.size_tol_unit == SizeUnit::Percent && c.size_tol > 100 {
                    c.size_tol = 100;
                }
            }
        });
    });
    theme::laser_divider(ui, &p);
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.same_created, tr("same created date"));
        if c.same_created {
            ui.checkbox(&mut c.created_date_only, tr("match date only"));
            if !c.created_date_only {
                ui.label(tr("tolerance"));
                secs_edit(ui, &mut c.created_tol_secs);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.same_modified, tr("same modified date"));
        if c.same_modified {
            ui.checkbox(&mut c.modified_date_only, tr("match date only"));
            if !c.modified_date_only {
                ui.label(tr("tolerance"));
                secs_edit(ui, &mut c.modified_tol_secs);
            }
        }
    });
    theme::laser_divider(ui, &p);
    ui.checkbox(&mut c.same_drive, tr("same drive"));
    ui.checkbox(&mut c.same_folder, tr("same folder name"));
    if c.same_folder {
        ui.indent("fm", |ui| {
            ui.radio_value(&mut c.folder_match, FolderMatch::Full, tr("match full folder name"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut c.folder_match, FolderMatch::Depth, tr("depth from top"));
                ui.add(egui::DragValue::new(&mut c.folder_depth).range(1..=50));
            });
            ui.radio_value(&mut c.folder_match, FolderMatch::FromRoot, tr("match from search root"));
        });
    }
    ui.checkbox(&mut c.ignore_same_folder, tr("ignore duplicate groups within the same folder"));
    theme::laser_divider(ui, &p);
    ui.label(theme::bold(tr("text matching"), 14.0));
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut c.case_sensitive, tr("case sensitive"));
        ui.label(format!("{} - {}", tr("similar text"), tr("tolerance")));
        ui.add(egui::Slider::new(&mut c.text_tolerance, 0..=10));
    });
}

fn filters(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("search filters"));
    ui.add_space(4.0);
    let presets = app.saved.settings.presets.clone();
    let c = &mut app.saved.criteria;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
        icons::paint(ui.painter(), Icon::FileFilter, r, p.accent);
        ui.checkbox(&mut c.all_files, tr("all files"));
    });
    if !c.all_files {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("included"));
            ui.add(egui::TextEdit::singleline(&mut c.include).desired_width(220.0));
            ui.menu_button(format!("{} ▾", tr("presets")), |ui| {
                for (n, pat) in &presets {
                    if ui.button(crate::i18n::preset_name(&lang, n)).clicked() {
                        c.include = pat.clone();
                        ui.close();
                    }
                }
            });
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("excluded"));
        ui.add(egui::TextEdit::singleline(&mut c.exclude).desired_width(240.0).hint_text("*.tmp;*.ini"));
    });
    ui.checkbox(&mut c.exclude_folders, tr("apply exclusions to folder names too"));
    theme::laser_divider(ui, &p);
    ui.label(theme::bold(tr("file sizes"), 14.0));
    ui.checkbox(&mut c.any_size, tr("any size"));
    if !c.any_size {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("minimum file size"));
            ui.add(egui::DragValue::new(&mut c.min_size).range(0..=1_000_000));
            unit_combo(ui, "minu", &mut c.min_unit, false, &tr);
            ui.label(tr("maximum file size"));
            ui.add(egui::DragValue::new(&mut c.max_size).range(0..=1_000_000));
            unit_combo(ui, "maxu", &mut c.max_unit, false, &tr);
        });
    }
    ui.checkbox(&mut c.ignore_zero, tr("ignore zero size files"));
    theme::laser_divider(ui, &p);
    ui.label(theme::bold(tr("file dates"), 14.0));
    ui.checkbox(&mut c.any_date, tr("any date"));
    if !c.any_date {
        ui.horizontal(|ui| {
            ui.radio_value(&mut c.date_created, true, tr("created"));
            ui.radio_value(&mut c.date_created, false, tr("modified"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("between"));
            ui.add(egui::TextEdit::singleline(&mut c.date_min).desired_width(100.0).hint_text("YYYY-MM-DD"));
            ui.label(tr("and"));
            ui.add(egui::TextEdit::singleline(&mut c.date_max).desired_width(100.0).hint_text("YYYY-MM-DD"));
        });
    }
    if matches!(c.mode, ScanMode::Image | ScanMode::Video) {
        theme::laser_divider(ui, &p);
        ui.label(theme::bold(tr("media size"), 14.0));
        ui.checkbox(&mut c.any_dimensions, tr("any resolution"));
        if !c.any_dimensions {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("between"));
                ui.add(egui::DragValue::new(&mut c.dim_min_w));
                ui.label("x");
                ui.add(egui::DragValue::new(&mut c.dim_min_h));
                ui.label(tr("and"));
                ui.add(egui::DragValue::new(&mut c.dim_max_w));
                ui.label("x");
                ui.add(egui::DragValue::new(&mut c.dim_max_h));
            });
        }
    }
    theme::laser_divider(ui, &p);
    ui.label(theme::bold(tr("hard-links"), 14.0));
    ui.checkbox(&mut c.count_hardlinks, tr("count hardlinks in file"));
    ui.add_enabled(c.count_hardlinks, egui::Checkbox::new(&mut c.exclude_hardlinked, tr("exclude hardlinked files from duplicate list")));
}
