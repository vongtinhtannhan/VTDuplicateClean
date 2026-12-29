//! Settings tab: general options, file type presets, Cosmic Light/Dark theme preview, motion & about.

use crate::icons::{self, Icon};
use crate::theme;
use crate::{App, Pending};
use eframe::egui::{self, CornerRadius, RichText, Stroke};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
        icons::paint(ui.painter(), Icon::Gear, r, p.warning);
        ui.label(theme::bold(tr("settings"), 17.5).color(p.accent));
    });
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (i, k) in ["general", "presets", "theme", "about"].iter().enumerate() {
            if ui.add(egui::Button::new(theme::bold(tr(k), 13.5)).selected(app.settings_tab == i).min_size(egui::vec2(120.0, 30.0))).clicked() {
                app.settings_tab = i;
            }
        }
    });
    ui.add_space(8.0);
    theme::panel_frame(&p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height((ui.available_height() - 24.0).max(240.0));
        egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]).show(ui, |ui| match app.settings_tab {
            0 => general(app, ui),
            1 => presets(app, ui),
            2 => themes(app, ui),
            _ => about(app, ui),
        });
    });
}

fn general(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let s = &mut app.saved.settings;
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        ui.checkbox(&mut s.show_toolbar, tr("show toolbar"));
        ui.checkbox(&mut s.confirm_exit, tr("confirm on exit"));
        ui.checkbox(&mut s.suppress_prompts, tr("suppress all confirmation prompts"));
        ui.checkbox(&mut s.show_last_results, tr("show results of last scan on start"));
        ui.checkbox(&mut s.sounds, tr("notification sounds"));
        ui.checkbox(&mut s.auto_hide_single, tr("automatically hide single file duplicate groups"));
        ui.checkbox(&mut s.direct_delete, tr("direct delete"));
        let unimpl_tip = if lang == "vi" { "Chưa hỗ trợ trong phiên bản này." } else { "Not yet supported in this version." };
        ui.checkbox(&mut s.internal_viewers, tr("use internal viewers on double click"));
        let ui = &mut cols[1];
        ui.add_enabled_ui(false, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("zip file temporary space threshold"));
                ui.add(egui::DragValue::new(&mut s.zip_space_mb).range(0..=100000));
            });
        })
        .response
        .on_disabled_hover_text(unimpl_tip);
        ui.checkbox(&mut s.hash_cache, tr("use file hash caching"));
        ui.checkbox(&mut s.log_to_file, tr("log events to file"));
    });
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("clear cache")).clicked() {
            let _ = std::fs::remove_file(app.data_dir.join("hashcache.json"));
            app.info(&tr("clear cache"), tr("cache cleared"));
        }
        if ui.button(tr("view log file")).clicked() {
            let path = app.data_dir.join("log.txt");
            if !path.exists() {
                let _ = std::fs::write(&path, "");
            }
            crate::ops::open_path(&path);
        }
        if ui.button(tr("show folder in windows explorer")).clicked() {
            crate::ops::open_path(&app.data_dir);
        }
        if ui.button(tr("reset all settings and data")).clicked() {
            app.confirm(tr("reset all settings and data"), Pending::ResetAll);
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new(format!("{}: {}", tr("data folder"), app.data_dir.display())).small().color(app.pal().text_light));
}

fn presets(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    ui.label(theme::bold(tr("presets"), 15.0));
    ui.label(RichText::new(tr("presets info")).color(app.pal().text_light));
    ui.add_space(6.0);
    let mut remove = None;
    egui::Grid::new("presets").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
        for (i, (n, pat)) in app.saved.settings.presets.iter_mut().enumerate() {
            let mut display_name = crate::i18n::preset_name(&lang, n);
            if ui.add(egui::TextEdit::singleline(&mut display_name).desired_width(160.0)).changed() {
                *n = display_name;
            }
            ui.add(egui::TextEdit::singleline(pat).desired_width(ui.available_width().clamp(220.0, 500.0)));
            if ui.small_button("✕").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        app.saved.settings.presets.remove(i);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(tr("add")).clicked() {
            app.saved.settings.presets.push((tr("custom"), "*.*".into()));
        }
        if ui.button(tr("reset")).clicked() {
            app.saved.settings.presets = crate::default_presets();
        }
    });
}

fn themes(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("appearance"));
    ui.add_space(6.0);

    // Theme preview cards: 0 = Cosmic Dark, 1 = Aurora Light, 2 = Classic Blue
    let names = [tr("theme cosmic dark"), tr("theme aurora light"), tr("theme classic")];
    ui.horizontal_wrapped(|ui| {
        for (i, name) in names.iter().enumerate() {
            let pal = theme::palette(i);
            let sel = app.saved.settings.theme == i;
            let (card_r, resp) = ui.allocate_exact_size(egui::vec2(210.0, 96.0), egui::Sense::click());
            ui.painter().rect_filled(card_r, CornerRadius::same(10), pal.canvas_bot);
            ui.painter().rect_stroke(card_r, CornerRadius::same(10), Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { p.accent } else { pal.border }), egui::StrokeKind::Inside);
            // Mini glass card inside preview
            let inner = card_r.shrink(10.0);
            let mini_panel = egui::Rect::from_min_max(inner.min, egui::pos2(inner.right(), inner.bottom() - 26.0));
            ui.painter().rect_filled(mini_panel, CornerRadius::same(6), pal.panel);
            ui.painter().rect_stroke(mini_panel, CornerRadius::same(6), Stroke::new(1.0, pal.border_laser), egui::StrokeKind::Inside);
            ui.painter().circle_filled(egui::pos2(mini_panel.left() + 14.0, mini_panel.center().y), 5.0, pal.accent);
            ui.painter().circle_filled(egui::pos2(mini_panel.left() + 28.0, mini_panel.center().y), 5.0, pal.accent2);
            ui.painter().circle_filled(egui::pos2(mini_panel.left() + 42.0, mini_panel.center().y), 5.0, pal.success);
            ui.painter().text(egui::pos2(card_r.left() + 12.0, card_r.bottom() - 16.0), egui::Align2::LEFT_CENTER, name, egui::FontId::new(13.0, theme::bold_family()), pal.text);
            if sel {
                icons::paint(ui.painter(), Icon::Check, egui::Rect::from_min_size(egui::pos2(card_r.right() - 24.0, card_r.bottom() - 24.0), egui::vec2(14.0, 14.0)), p.accent);
            }
            if resp.clicked() {
                app.saved.settings.theme = i;
                app.applied_theme = None;
            }
        }
    });

    ui.add_space(12.0);
    theme::laser_divider(ui, &p);
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("scan effect"));
        for (i, key) in crate::hologram::STYLES.into_iter().enumerate() {
            ui.selectable_value(&mut app.saved.settings.scan_effect, i, tr(key));
        }
    });
    ui.checkbox(&mut app.saved.settings.cosmic_bg, tr("cosmic effects"));
    ui.checkbox(&mut app.saved.settings.motion_reduced, tr("reduced motion"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(tr("zoom"));
        ui.add(egui::Slider::new(&mut app.saved.settings.zoom, 0.8..=1.6).step_by(0.05));
    });
}

fn about(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(72.0, 72.0), egui::Sense::hover());
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        ui.painter().image(app.logo.id(), r, uv, egui::Color32::WHITE);
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(theme::bold(concat!("VT Duplicate Clean ", env!("CARGO_PKG_VERSION")), 18.0).color(p.accent));
            ui.label(tr("about blurb"));
            ui.add_space(4.0);
            ui.label(RichText::new(tr("author label")).strong());
            ui.hyperlink_to(tr("partner label"), "http://vppdangngoan.shop");
        });
    });
    ui.add_space(10.0);
    if theme::icon_button(ui, Icon::Info, &tr("detailed guide html"), p.accent, true).clicked() {
        app.open_html_guide();
    }
    ui.add_space(8.0);
    ui.label(RichText::new(tr("always remember that data should be backed up regularly")).color(p.text_light));
    ui.add_space(8.0);
    ui.label(theme::bold(tr("attribution and credits"), 14.0));
    ui.label(RichText::new("egui / eframe, image, lofty, trash, rfd, RustCrypto hashes, blake2, xxhash-rust, crc32fast, sysinfo, regex, serde, chrono, strsim, mslnk").small().color(p.text_light));
}
