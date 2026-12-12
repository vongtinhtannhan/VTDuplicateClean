//! File removal tab: cosmic action cards for delete, move/copy, rename, link and export.

use crate::icons::{self, Icon};
use crate::model::{format_duration, format_rate, format_size, format_speed};
use crate::motion;
use crate::ops::{self, Operation};
use crate::theme;
use crate::{App, Pending};
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use std::sync::atomic::Ordering;

fn side_tab(app: &mut App, ui: &mut egui::Ui, idx: usize, icon: Icon, key: &str, w: f32) {
    let p = app.pal();
    let sel = app.removal_tab == idx;
    let enabled = !app.is_removing();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), egui::Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(8), if sel { p.tab_selected } else if resp.hovered() && enabled { ui.visuals().widgets.hovered.weak_bg_fill } else { p.panel_alt });
    ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(if sel { 1.3 } else { 1.0 }, if sel { p.border_laser } else { p.border }), egui::StrokeKind::Inside);
    let ic_col = if idx == 0 { p.removal } else if sel { p.accent } else { p.accent2 };
    let ic_col = if enabled { ic_col } else { ic_col.gamma_multiply(0.45) };
    icons::paint(ui.painter(), icon, egui::Rect::from_min_size(egui::pos2(r.left() + 10.0, r.center().y - 10.0), egui::vec2(20.0, 20.0)), ic_col);
    let text_col = if enabled { p.text } else { p.text_light };
    ui.painter().text(egui::pos2(r.left() + 38.0, r.center().y), egui::Align2::LEFT_CENTER, app.t(key), egui::FontId::new(13.5, if sel { theme::bold_family() } else { egui::FontFamily::Proportional }), text_col);
    if resp.clicked() && enabled {
        app.removal_tab = idx;
        app.removal_result = None;
        app.removal_summary = None;
    }
}

pub fn show_progress(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let Some(job) = &app.removal_job else { return };
    let g = job.progress.lock().unwrap().clone();
    let elapsed = job.elapsed().as_secs_f64();
    let frac = if g.total > 0 {
        (g.done as f32 / g.total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cancelling = job.cancel.load(Ordering::Relaxed);
    let reduced = app.saved.settings.motion_reduced;
    let accent_col = if g.op == Operation::Delete { p.removal } else { p.accent };

    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let (rr, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
            icons::paint(ui.painter(), if g.op == Operation::Delete { Icon::Trash } else { Icon::Orbit }, rr, accent_col);
            ui.label(theme::bold(app.t(g.op.label_key()), 16.0).color(accent_col));
            ui.add_space(6.0);
            let stage_txt = if cancelling { app.t("cancelling") } else { app.t(g.stage) };
            theme::badge_pill(ui, &stage_txt, if cancelling { p.warning } else { accent_col }, p.panel_alt, p.border_laser);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pct = (frac * 100.0).round() as u32;
                ui.label(RichText::new(format!("{pct}%")).size(18.0).monospace().strong().color(accent_col));
            });
        });

        ui.add_space(8.0);
        motion::laser_progress_bar(
            ui,
            p,
            motion::LaserBarSpec {
                fraction: frac,
                height: 10.0,
                col: accent_col,
                clock: app.motion.clock,
                active: !cancelling,
                reduced,
            },
        );
        ui.add_space(10.0);

        let eta_str = g
            .eta_secs
            .filter(|s| s.is_finite() && *s >= 0.5)
            .map(format_duration)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "--".into());
        let el_str = {
            let s = elapsed.round() as u64;
            format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
        };
        let speed_str = if g.bytes_per_sec > 0.0 {
            format!("{}  ({})", format_rate(g.files_per_sec, &app.t("files_per_sec_unit")), format_speed(g.bytes_per_sec))
        } else {
            format_rate(g.files_per_sec, &app.t("files_per_sec_unit"))
        };

        egui::Grid::new("rem_prog_grid").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
            ui.label(RichText::new(app.t("progress items")).color(p.text_light));
            ui.label(RichText::new(format!("{} / {}  ({} / {})", g.done, g.total, format_size(g.processed_bytes), format_size(g.total_bytes))).monospace().strong());
            ui.end_row();

            ui.label(RichText::new(app.t("removal speed")).color(p.text_light));
            ui.label(RichText::new(speed_str).monospace().strong().color(p.accent));
            ui.end_row();

            ui.label(RichText::new(app.t("elapsed and eta")).color(p.text_light));
            ui.label(RichText::new(format!("{el_str}  |  {}: {eta_str}", app.t("eta"))).monospace());
            ui.end_row();

            ui.label(RichText::new(app.t("succeeded failed protected")).color(p.text_light));
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}: {}", app.t("succeeded"), g.ok)).monospace().color(p.success).strong());
                ui.label(RichText::new("  |  ").color(p.text_light));
                ui.label(RichText::new(format!("{}: {}", app.t("failed"), g.errors)).monospace().color(if g.errors > 0 { p.removal } else { p.text_light }));
                if g.protected > 0 {
                    ui.label(RichText::new("  |  ").color(p.text_light));
                    ui.label(RichText::new(format!("{}: {}", app.t("protected"), g.protected)).monospace().color(p.warning));
                }
            });
            ui.end_row();
        });

        if !g.current_path.is_empty() {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&g.current_path).size(11.5).monospace().color(p.text_light)).truncate());
        }

        if !g.recent_errors.is_empty() {
            ui.add_space(8.0);
            theme::info_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(app.t("recent errors")).small().color(p.removal).strong());
                for err in &g.recent_errors {
                    ui.add(egui::Label::new(RichText::new(err).small().monospace().color(p.text_light)).truncate());
                }
            });
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let cancel_btn = theme::icon_button(ui, Icon::Cancel, &app.t("cancel"), p.removal, !cancelling);
            if cancel_btn.clicked() {
                job.cancel.store(true, Ordering::Relaxed);
            }
        });
    });
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let Some(r) = &app.result else { return };
    let marked = r.summary().marked;
    let all_marked = r.summary().all_marked_groups;

    theme::panel_frame(&p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let (rr, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            icons::paint(ui.painter(), Icon::Trash, rr, p.removal);
            ui.label(theme::bold(app.t("file removal"), 17.5).color(p.removal));
            ui.add_space(12.0);
            let txt = if marked == 0 { app.t("no files marked") } else { app.t("files marked").replace("{n}", &marked.to_string()) };
            theme::badge_pill(ui, &txt, if marked > 0 { p.removal } else { p.text_light }, p.panel_alt, p.border);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(app.t("view log file")).clicked() {
                    let path = app.data_dir.join("log.txt");
                    if !path.exists() {
                        let _ = std::fs::write(&path, "");
                    }
                    ops::open_path(&path);
                }
                if ui.button(app.t("view recycle bin")).clicked() {
                    ops::open_recycle_bin();
                }
            });
        });
        if all_marked > 0 {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (rr, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), Icon::Warning, rr, p.removal);
                ui.label(RichText::new(app.t("warning all marked").replace("{n}", &all_marked.to_string())).color(p.removal).strong());
            });
        }
        ui.label(RichText::new(app.t("files changed since scan info")).small().color(p.text_light));
    });

    if app.is_removing() {
        ui.add_space(10.0);
        show_progress(app, ui, &p);
    }

    ui.add_space(10.0);
    let full_w = ui.available_width();
    let side_w = 216.0;
    egui::ScrollArea::vertical().id_salt("remscroll").auto_shrink([false, false]).show(ui, |ui| {
        if full_w >= 760.0 {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    side_tab(app, ui, 0, Icon::Trash, "delete files", side_w);
                    side_tab(app, ui, 1, Icon::Folder, "move or copy files", side_w);
                    side_tab(app, ui, 2, Icon::Text, "rename files", side_w);
                    side_tab(app, ui, 3, Icon::Duplicate, "link files", side_w);
                    side_tab(app, ui, 4, Icon::Save, "export", side_w);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width((full_w - side_w - 12.0).max(300.0));
                    removal_body(app, ui, marked, &p);
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                let tw = ((full_w - 10.0) * 0.5).max(160.0);
                side_tab(app, ui, 0, Icon::Trash, "delete files", tw);
                side_tab(app, ui, 1, Icon::Folder, "move or copy files", tw);
                side_tab(app, ui, 2, Icon::Text, "rename files", tw);
                side_tab(app, ui, 3, Icon::Duplicate, "link files", tw);
                side_tab(app, ui, 4, Icon::Save, "export", tw);
            });
            ui.add_space(8.0);
            removal_body(app, ui, marked, &p);
        }
    });
}

fn removal_body(app: &mut App, ui: &mut egui::Ui, marked: usize, p: &theme::Palette) {
    let busy = app.is_busy();
    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(340.0);
        ui.add_enabled_ui(!busy, |ui| match app.removal_tab {
            0 => delete_tab(app, ui, marked),
            1 => move_tab(app, ui, marked),
            2 => rename_tab(app, ui, marked),
            3 => link_tab(app, ui, marked),
            _ => export_tab(app, ui),
        });
        if let Some(summary) = app.removal_summary.clone() {
            ui.add_space(10.0);
            theme::laser_divider(ui, p);
            theme::info_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let (rr, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                    let col = if summary.errors > 0 || summary.cancelled { p.warning } else { p.success };
                    icons::paint(ui.painter(), Icon::Check, rr, col);
                    ui.label(RichText::new(&summary.message).strong());
                });
                ui.add_space(6.0);
                let rate = if summary.elapsed_secs > 0.001 {
                    summary.ok as f64 / summary.elapsed_secs
                } else {
                    summary.ok as f64
                };
                ui.horizontal_wrapped(|ui| {
                    theme::badge_pill(
                        ui,
                        &format!("{}: {}", app.t("size"), format_size(summary.ok_bytes)),
                        p.accent,
                        p.panel,
                        p.border,
                    );
                    theme::badge_pill(
                        ui,
                        &format!("{:.2}s", summary.elapsed_secs),
                        p.accent2,
                        p.panel,
                        p.border,
                    );
                    theme::badge_pill(
                        ui,
                        &format_rate(rate, &app.t("files_per_sec_unit")),
                        p.success,
                        p.panel,
                        p.border,
                    );
                });
                if !summary.recent_errors.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(app.t("recent errors")).small().color(p.removal).strong());
                    for err in &summary.recent_errors {
                        ui.add(egui::Label::new(RichText::new(err).small().monospace().color(p.text_light)).truncate());
                    }
                }
            });
        } else if let Some(msg) = app.removal_result.clone() {
            ui.add_space(10.0);
            theme::laser_divider(ui, p);
            ui.horizontal(|ui| {
                let (rr, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                icons::paint(ui.painter(), Icon::Info, rr, p.accent);
                ui.label(RichText::new(msg).strong());
            });
        }
    });
}

fn common_options(app: &mut App, ui: &mut egui::Ui, show_shell: bool) {
    let s = &mut app.saved.settings;
    let lang = s.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    if show_shell {
        s.via_shell = false;
        let tip = if lang == "vi" { "Chưa hỗ trợ trong phiên bản này." } else { "Not yet supported in this version." };
        ui.add_enabled(false, egui::Checkbox::new(&mut s.via_shell, tr("via windows shell")))
            .on_disabled_hover_text(tip);
    }
    ui.checkbox(&mut s.skip_problems, tr("skip problem files"));
    ui.checkbox(&mut s.remove_empty, tr("remove empty folders"));
    ui.checkbox(&mut s.protect_system, tr("protect important system folders"));
}

fn go_button(app: &mut App, ui: &mut egui::Ui, key: &str, icon: Icon, marked: usize, op: Operation, ask: &str) {
    let p = app.pal();
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let resp = theme::icon_button(ui, icon, &app.t(key), if op == Operation::Delete { p.removal } else { p.accent }, marked > 0);
        let dry_lbl = if app.saved.settings.lang == "vi" { "Xem trước (Dry Run)" } else { "Dry Run Preview" };
        if theme::icon_button(ui, Icon::Eye, dry_lbl, p.accent2, marked > 0).clicked() {
            app.dry_run_title = format!("{} — {}", dry_lbl, app.t(key));
            app.dry_run_rows = crate::ops::preview_plan(app, op);
            app.dry_run_open = true;
        }
        ui.label(RichText::new(app.t("files marked").replace("{n}", &marked.to_string())).color(p.text_light));
        if resp.clicked() {
            app.confirm(app.t(ask).replace("{n}", &marked.to_string()), Pending::Remove(op));
        }
    });
}

fn delete_tab(app: &mut App, ui: &mut egui::Ui, marked: usize) {
    let p = app.pal();
    theme::section_title(ui, &p, &app.t("delete files"));
    let l = app.t("delete to the recycle bin");
    ui.checkbox(&mut app.saved.settings.recycle, l);
    common_options(app, ui, true);
    go_button(app, ui, "delete files", Icon::Trash, marked, Operation::Delete, "about to delete n files");
}

fn move_tab(app: &mut App, ui: &mut egui::Ui, marked: usize) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("move or copy files"));
    ui.label(tr("move or copy to a folder"));
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.saved.settings.move_dest).desired_width((ui.available_width() - 130.0).clamp(200.0, 440.0)));
        if ui.button(tr("select folder")).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_title(tr("select folder")).pick_folder() {
                app.saved.settings.move_dest = d.to_string_lossy().to_string();
            }
        }
    });
    let modes = ["dont create subfolders", "create subfolders", "create subfolders ignoring prefix", "create subfolders based on file metadata"];
    let s = &mut app.saved.settings;
    egui::ComboBox::from_id_salt("movemode").width(ui.available_width().min(540.0)).selected_text(tr(modes[s.move_mode.min(3)])).show_ui(ui, |ui| {
        for (i, m) in modes.iter().enumerate() {
            ui.selectable_value(&mut s.move_mode, i, tr(m));
        }
    });
    if s.move_mode == 2 {
        ui.horizontal(|ui| {
            ui.label(tr("prefix to ignore"));
            ui.add(egui::TextEdit::singleline(&mut s.move_prefix).desired_width(280.0));
        });
    }
    if s.move_mode == 3 {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("template"));
            ui.add(egui::TextEdit::singleline(&mut s.move_template).desired_width(240.0));
            ui.label(RichText::new("{Year} {Month} {Day} {Ext} {Artist} {Album} {Group}").small().color(p.text_light));
        });
        ui.horizontal(|ui| {
            ui.label(tr("default value for missing metadata"));
            ui.add(egui::TextEdit::singleline(&mut s.move_default).desired_width(160.0));
        });
    }
    ui.checkbox(&mut s.overwrite, tr("overwrite existing files"));
    common_options(app, ui, true);
    ui.add_space(8.0);
    let ok_dest = !app.saved.settings.move_dest.trim().is_empty();
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(marked > 0 && ok_dest, egui::Button::new(tr("check for issues"))).clicked() {
            let (e, n) = ops::check_clashes(app);
            let mut msg = String::new();
            if !std::path::Path::new(&app.saved.settings.move_dest).exists() {
                msg += &tr("destination folder does not exist");
                msg += "\n";
            }
            msg += &tr("n existing clashes").replace("{n}", &e.to_string());
            msg += "\n";
            msg += &tr("n new clashes").replace("{n}", &n.to_string());
            app.removal_summary = None;
            app.removal_result = Some(msg);
        }
        let p = app.pal();
        if theme::icon_button(ui, Icon::ArrowRight, &tr("move files"), p.accent, marked > 0 && ok_dest).clicked() {
            app.confirm(tr("about to move n files").replace("{n}", &marked.to_string()), Pending::Remove(Operation::Move));
        }
        if theme::icon_button(ui, Icon::Duplicate, &tr("copy files"), p.accent2, marked > 0 && ok_dest).clicked() {
            app.confirm(tr("about to copy n files").replace("{n}", &marked.to_string()), Pending::Remove(Operation::Copy));
        }
    });
}

fn rename_tab(app: &mut App, ui: &mut egui::Ui, marked: usize) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("rename files"));
    let s = &mut app.saved.settings;
    egui::Grid::new("ren").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
        ui.label(tr("prefix"));
        ui.add(egui::TextEdit::singleline(&mut s.rename_prefix).desired_width(240.0));
        ui.end_row();
        ui.label(tr("suffix"));
        ui.add(egui::TextEdit::singleline(&mut s.rename_suffix).desired_width(240.0));
        ui.end_row();
    });
    ui.label(RichText::new(format!("{{group}} = {}   {{hash}} = {}", tr("group"), tr("hash"))).small().color(p.text_light));
    let example = format!("{}photo{}.jpg", s.rename_prefix.replace("{group}", "12").replace("{hash}", "a1b2c3d4"), s.rename_suffix.replace("{group}", "12").replace("{hash}", "a1b2c3d4"));
    ui.label(RichText::new(format!("photo.jpg → {}", example)).color(p.accent));
    ui.checkbox(&mut s.protect_system, tr("protect important system folders"));
    go_button(app, ui, "rename files", Icon::Text, marked, Operation::Rename, "about to rename n files");
}

fn link_tab(app: &mut App, ui: &mut egui::Ui, marked: usize) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    theme::section_title(ui, &p, &tr("link files"));
    ui.label(RichText::new(tr("linking-info")).color(p.text_light));
    ui.checkbox(&mut app.saved.settings.protect_system, tr("protect important system folders"));
    ui.add_space(8.0);
    let rows = [
        (Operation::Shortcut, "create shortcuts", "shortcuts info"),
        (Operation::Symlink, "create symbolic-links", "symlinks-info"),
        (Operation::HardLink, "create hard-links", "ntfs file systems only"),
    ];
    for (op, key, info) in rows {
        theme::info_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if theme::icon_button(ui, Icon::Duplicate, &tr(key), p.accent, marked > 0).clicked() {
                    app.confirm(tr("about to link n files").replace("{n}", &marked.to_string()), Pending::Remove(op));
                }
                ui.label(RichText::new(tr(info)).color(p.text_light));
            });
            if op == Operation::Symlink {
                ui.checkbox(&mut app.saved.settings.relative_link, tr("relative link"));
            }
        });
        ui.add_space(6.0);
    }
}

fn export_tab(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let lang = app.saved.settings.lang.clone();
    let tr = |k: &str| crate::i18n::tr(&lang, k);
    let Some(r) = &app.result else { return };
    theme::section_title(ui, &p, &tr("export"));
    let marked = r.summary().marked;
    let mut done: Option<usize> = None;
    let rows: Vec<(String, usize, u8)> = vec![
        (tr("export marked files to csv"), marked, 0),
        (tr("export duplicate files list to csv"), r.dupes.len(), 1),
        (tr("export duplicate folders list to csv file"), r.summary().folder_count, 2),
        (tr("export unique files list to csv"), r.uniques.len(), 3),
    ];
    egui::Grid::new("exp").num_columns(3).spacing([12.0, 10.0]).show(ui, |ui| {
        for (label, n, k) in rows {
            ui.label(&label);
            ui.label(RichText::new(n.to_string()).monospace().color(p.text_light));
            if ui.add_enabled(n > 0, egui::Button::new(tr("export"))).clicked() {
                let text = match k {
                    0 => ops::files_to_csv(&r.dupes.iter().filter(|f| f.marked).collect::<Vec<_>>()),
                    1 => ops::files_to_csv(&r.dupes.iter().collect::<Vec<_>>()),
                    2 => ops::folders_to_csv(&r.folders),
                    _ => ops::files_to_csv(&r.uniques.iter().collect::<Vec<_>>()),
                };
                if ops::save_text_dialog(&tr("export"), "duplicates.csv", "csv", &text).is_some() {
                    done = Some(if k == 2 { text.lines().count() - 1 } else { n });
                }
            }
            ui.end_row();
        }
    });
    ui.add_space(10.0);
    theme::laser_divider(ui, &p);
    ui.label(theme::bold(tr("create batch file using marked files"), 14.0));
    ui.add(egui::TextEdit::singleline(&mut app.saved.settings.batch_template).desired_width(ui.available_width().min(480.0)));
    ui.label(RichText::new("{path} {name} {folder} {group}").small().color(p.text_light));
    if ui.add_enabled(marked > 0, egui::Button::new(tr("create batch file using marked files"))).clicked() {
        let text = ops::batch_file(&app.saved.settings.batch_template, &r.dupes.iter().filter(|f| f.marked).collect::<Vec<_>>());
        if ops::save_text_dialog(&tr("export"), "marked.bat", "bat", &text).is_some() {
            done = Some(marked);
        }
    }
    if let Some(n) = done {
        app.removal_summary = None;
        app.removal_result = Some(tr("rows exported to file").replace("{n}", &n.to_string()));
    }
}
