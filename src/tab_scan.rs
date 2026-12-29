//! "Start scan" tab: Cosmic Mission Control cockpit with Orbital Calibration Dial,
//! 5-stage pipeline stepper, scan summary, and Donut chart.

use crate::icons::{self, Icon};
use crate::model::*;
use crate::motion::{self, DialSpec, DialStatus, DonutSpec};
use crate::theme;
use crate::{App, MainTab};
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, RichText, Stroke};
use std::sync::atomic::Ordering;

pub const PIE_COLORS: [Color32; 8] = [
    Color32::from_rgb(0x22, 0xD3, 0xEE), // Cyan
    Color32::from_rgb(0xA7, 0x8B, 0xFA), // Violet
    Color32::from_rgb(0x34, 0xD3, 0x99), // Emerald
    Color32::from_rgb(0xF5, 0x9E, 0x0B), // Amber
    Color32::from_rgb(0xFB, 0x71, 0x85), // Rose
    Color32::from_rgb(0x38, 0xBD, 0xF8), // Sky
    Color32::from_rgb(0xF4, 0x72, 0xB6), // Pink
    Color32::from_rgb(0x94, 0xA3, 0xB8), // Slate
];

fn mode_icon(m: ScanMode) -> Icon {
    match m {
        ScanMode::Regular => Icon::Fingerprint,
        ScanMode::Image => Icon::Camera,
        ScanMode::Audio => Icon::Music,
        ScanMode::Video => Icon::Video,
    }
}

fn stage_index(stage: &str) -> usize {
    match stage {
        "discovering files" => 0,
        "calculating hashes" => 1,
        "verifying file content" => 2,
        "calculating image metrics" | "reading metadata" | "performing duplicate checks" => 3,
        "find duplicate folders" => 4,
        _ => 0,
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.pal();
    let full = ui.available_rect_before_wrap();
    let gap = 12.0;
    let scanning = app.job.is_some();
    let (left_w, right_w, between) = if scanning {
        let side = side_width(full.width());
        (side, side, (full.width() - 2.0 * side - 2.0 * ui.spacing().item_spacing.x).max(gap))
    } else {
        let left = ((full.width() - gap) * 0.48).max(360.0);
        (left, (full.width() - gap - left).max(320.0), gap)
    };

    egui::ScrollArea::vertical().id_salt("scanscroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(left_w);
                theme::panel_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    scan_summary(app, ui, &p);
                });
                ui.add_space(12.0);
                theme::panel_frame(&p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    charts(app, ui, &p);
                });
            });
            ui.add_space(between);
            ui.vertical(|ui| {
                ui.set_width(right_w);
                mission_telemetry(app, ui, &p);
            });
        });
    });
}

/// Width of each panel column while a scan runs.
pub(crate) fn side_width(total: f32) -> f32 {
    (total * 0.29).clamp(290.0, 390.0).min((total - 12.0) * 0.5)
}

/// The holographic backdrop of a running scan, over the whole window.
pub fn paint_backdrop(app: &mut App, ui: &egui::Ui, window: egui::Rect, content: egui::Rect) {
    let reduced = app.saved.settings.motion_reduced;
    let Some(j) = &app.job else { return };
    let g = j.progress.lock().unwrap().snapshot();
    let paused = j.pause.load(Ordering::Relaxed);
    let cancelling = j.cancel.load(Ordering::Relaxed);
    let el = j.elapsed().as_secs();
    let target = if g.to_process > 0 { (g.processed as f32 / g.to_process as f32).clamp(0.0, 1.0) } else { 0.0 };
    let dt = ui.input(|i| i.stable_dt).min(0.1);
    let smooth = app.motion.approach_progress(target, dt, reduced);
    if !paused && !reduced {
        app.motion.scan_time += f64::from(dt);
    }
    let stage = app.t(if cancelling { "cancelling" } else if paused { "paused" } else { g.stage });
    // Until the work is counted, the core shows how many files were found.
    let (value, caption) = if g.to_process > 0 {
        (format!("{}%", (smooth * 100.0).round() as u32), stage)
    } else {
        (g.files_found.to_string(), app.t("files"))
    };
    let speed = if g.bytes_per_sec > 0.0 {
        format_speed(g.bytes_per_sec)
    } else {
        format_rate(g.files_per_sec, &app.t("files_per_sec_unit"))
    };
    // The clear area between the two columns, or all of it when the window is too narrow.
    let inset = side_width(content.width()) + 12.0;
    let focus = if content.width() - 2.0 * inset >= 280.0 { content.shrink2(vec2(inset, 0.0)) } else { content };
    crate::hologram::scan_hologram(ui.painter(), window, focus, app.saved.settings.scan_effect, &crate::hologram::HoloSpec {
        time: app.motion.scan_time,
        progress: smooth,
        paused,
        reduced,
        value: &value,
        caption: &caption,
        readouts: [
            (app.t("total time taken"), format!("{}:{:02}:{:02}", el / 3600, (el / 60) % 60, el % 60)),
            (app.t("files"), g.files_found.to_string()),
            (app.t("scan speed"), speed),
            (app.t("data scanned"), format_size(g.bytes_found)),
        ],
        current: &g.current,
        history: if g.io_history.len() >= 2 { &g.io_history } else { &g.rate_history },
    });
}

fn scan_summary(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let c = app.saved.criteria.clone();
    theme::heading_bar(ui, p, p.accent2, &app.t(c.mode.key()), Some(mode_icon(c.mode)));
    ui.add_space(8.0);

    let included: Vec<ScanFolder> = app.saved.folders.iter().filter(|f| f.included).cloned().collect();
    let line = |ui: &mut egui::Ui, icon: Icon, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
            icons::paint(ui.painter(), icon, r.shrink(2.0), p.accent);
            ui.add_space(4.0);
            add(ui);
        });
    };
    if included.is_empty() {
        line(ui, Icon::Folder, &mut |ui| {
            ui.label(RichText::new(app.t("folders missing")).color(p.removal));
        });
    } else {
        let drives: Vec<String> = included
            .iter()
            .map(|f| f.virtual_name.clone().unwrap_or_else(|| crate::scan::drive_of(&f.path)))
            .collect();
        let label = app.t("n starting folders").replace("{n}", &included.len().to_string());
        line(ui, Icon::Folder, &mut |ui| {
            ui.label(&label);
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_space(28.0);
            let mut seen = vec![];
            for d in &drives {
                if seen.contains(d) {
                    continue;
                }
                seen.push(d.clone());
                let fallback = app.t("local disk");
                let name = if included.iter().any(|f| f.virtual_name.as_deref() == Some(d.as_str())) {
                    format!("[{}]", d)
                } else {
                    app.loc.drive_label(d, &fallback)
                };
                let tip: Vec<String> = included
                    .iter()
                    .filter(|f| crate::scan::drive_of(&f.path) == *d || f.virtual_name.as_deref() == Some(d.as_str()))
                    .map(|f| f.path.clone())
                    .collect();
                let resp = ui.add(egui::Label::new(RichText::new(name).monospace().size(12.0).color(p.accent)).sense(egui::Sense::hover()));
                resp.on_hover_text(tip.join("\n"));
                ui.add_space(6.0);
            }
        });
    }
    let mode_text = app.mode_text();
    line(ui, mode_icon(c.mode), &mut |ui| {
        ui.label(&mode_text);
    });
    let filt = if c.all_files { app.t("all files") } else { c.include.clone() };
    line(ui, Icon::FileFilter, &mut |ui| {
        ui.label(&filt);
    });
    ui.add_space(4.0);
    theme::laser_divider(ui, p);

    let scanning = app.is_scanning();
    let busy = app.is_busy();
    ui.add_enabled_ui(!busy, |ui| {
        { let l = app.t("find duplicate folders"); ui.checkbox(&mut app.saved.settings.find_dup_folders, l); }
        { let l = app.t("prevent sleeping while scanning"); ui.checkbox(&mut app.saved.settings.prevent_sleep, l); }
        { let l = app.t("show results tab when finished"); ui.checkbox(&mut app.saved.settings.goto_results, l); }
    });
    ui.add_space(10.0);

    let paused = app.job.as_ref().map(|j| j.pause.load(Ordering::Relaxed)).unwrap_or(false);
    let cancelling = app.job.as_ref().map(|j| j.cancel.load(Ordering::Relaxed)).unwrap_or(false);
    ui.horizontal_wrapped(|ui| {
        let start = ui.add_enabled(
            !busy,
            egui::Button::new(RichText::new(format!("      {}", app.t("start scan"))).size(14.5).family(theme::bold_family())).min_size(vec2(146.0, 38.0)),
        );
        let r = egui::Rect::from_center_size(pos2(start.rect.left() + 20.0, start.rect.center().y), vec2(18.0, 18.0));
        icons::paint(ui.painter(), Icon::Play, r, if busy { p.success.gamma_multiply(0.35) } else { p.success });
        if start.clicked() {
            let ctx = ui.ctx().clone();
            if app.result.is_some() && app.result.as_ref().map(|r| r.dupes.iter().any(|f| f.marked)).unwrap_or(false) && !app.saved.settings.suppress_prompts {
                app.dialog = Some(crate::Dialog { title: app.t("start scan"), text: app.t("scanning again will lose any selections made"), confirm: Some(crate::Pending::Rescan) });
            } else {
                app.start_scan(&ctx);
            }
        }

        let pb_enabled = scanning && !cancelling;
        let pb = ui.add_enabled(pb_enabled, egui::Button::new("     ").min_size(vec2(46.0, 38.0)));
        let pr = egui::Rect::from_center_size(pb.rect.center(), vec2(18.0, 18.0));
        let p_icon = if paused { Icon::Play } else { Icon::Pause };
        let p_col = if !pb_enabled { p.text_light.gamma_multiply(0.35) } else if paused { p.success } else { p.warning };
        icons::paint(ui.painter(), p_icon, pr, p_col);
        if pb.on_hover_text(if paused { app.t("start scan") } else { app.t("pause") }).clicked() {
            if let Some(j) = &mut app.job {
                let now = !j.pause.load(Ordering::Relaxed);
                j.pause.store(now, Ordering::Relaxed);
                if now {
                    j.paused_at = Some(std::time::Instant::now());
                } else if let Some(t) = j.paused_at.take() {
                    j.paused_total += t.elapsed();
                }
                ui.ctx().request_repaint();
            }
        }

        let cb_enabled = scanning && !cancelling;
        let cancel_label = if cancelling { app.t("cancelling") } else { app.t("cancel") };
        let cb = ui.add_enabled(
            cb_enabled,
            egui::Button::new(RichText::new(format!("      {cancel_label}")).size(14.0)).min_size(vec2(106.0, 38.0)),
        );
        let cr = egui::Rect::from_center_size(pos2(cb.rect.left() + 20.0, cb.rect.center().y), vec2(17.0, 17.0));
        icons::paint(ui.painter(), Icon::Cancel, cr, if cb_enabled { p.removal } else { p.removal.gamma_multiply(0.35) });
        if cb.clicked() {
            if let Some(j) = &mut app.job {
                if let Some(t) = j.paused_at.take() {
                    j.paused_total += t.elapsed();
                }
                j.pause.store(false, Ordering::Relaxed);
                j.cancel.store(true, Ordering::Relaxed);
                ui.ctx().request_repaint();
            }
        }

        let hb = ui.add(egui::Button::new("  ").min_size(vec2(38.0, 38.0)));
        icons::paint(ui.painter(), Icon::Help, egui::Rect::from_center_size(hb.rect.center(), vec2(18.0, 18.0)), p.text_light);
        if hb.on_hover_text(app.t("help")).clicked() {
            app.info(&app.t("help"), app.t("scanning tab help"));
        }
    });
}

fn charts(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    // Clean non-overlapping tab pills
    let tabs = [app.t("file type"), app.t("duplicate files")];
    ui.horizontal(|ui| {
        for (i, t) in tabs.iter().enumerate() {
            let sel = app.scan_info_tab == i;
            let text_w = ui.fonts_mut(|f| f.layout_no_wrap(t.clone(), egui::FontId::proportional(13.0), p.text).size().x);
            let w = 14.0 + 16.0 + 8.0 + text_w + 14.0;
            let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), egui::Sense::click());
            let fill = if sel { p.tab_selected } else if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { p.panel_alt };
            ui.painter().rect_filled(r, CornerRadius::same(15), fill);
            ui.painter().rect_stroke(r, CornerRadius::same(15), Stroke::new(1.0, if sel { p.border_laser } else { p.border }), egui::StrokeKind::Inside);
            // Crisp mini orbit dot instead of overlapping pie
            let dot_c = pos2(r.left() + 16.0, r.center().y);
            ui.painter().circle_stroke(dot_c, 6.0, Stroke::new(2.0, PIE_COLORS[i]));
            ui.painter().circle_filled(dot_c, 2.2, PIE_COLORS[i + 2]);
            ui.painter().text(pos2(r.left() + 30.0, r.center().y), egui::Align2::LEFT_CENTER, t, egui::FontId::proportional(13.0), if sel { p.text } else { p.text_light });
            if resp.clicked() {
                app.scan_info_tab = i;
            }
        }
    });
    ui.add_space(10.0);

    let live: Vec<(String, usize)> = if let Some(j) = &app.job {
        let g = j.progress.lock().unwrap();
        let mut v: Vec<(String, usize)> = g.type_counts.iter().map(|(k, v)| (k.clone(), *v)).collect();
        v.sort_by_key(|a| std::cmp::Reverse(a.1));
        v
    } else {
        app.result.as_ref().map(|r| r.type_counts.clone()).unwrap_or_default()
    };

    let (slices, total_str, sub_str) = if app.scan_info_tab == 0 {
        let mut s: Vec<(String, f32)> = live
            .iter()
            .take(6)
            .map(|(k, v)| {
                let label = if k == "(none)" { app.t("no extension") } else { format!(".{k}") };
                (format!("{label} ({v})"), *v as f32)
            })
            .collect();
        let rest: usize = live.iter().skip(6).map(|x| x.1).sum();
        if rest > 0 {
            s.push((format!("{} ({})", app.t("other filters"), rest), rest as f32));
        }
        let sum: usize = live.iter().map(|x| x.1).sum();
        (s, sum.to_string(), app.t("files"))
    } else if let Some(r) = &app.result {
        let d = r.dupes.len();
        let u = r.files_scanned.saturating_sub(d);
        let s = vec![
            (format!("{} ({})", app.t("duplicate files"), d), d as f32),
            (format!("{} ({})", app.t("unique files"), u), u as f32),
        ];
        (s, r.files_scanned.to_string(), app.t("files"))
    } else {
        (vec![], String::new(), String::new())
    };

    if slices.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(28.0);
            ui.label(RichText::new(app.t("nothing scanned yet")).color(p.text_light));
            ui.add_space(28.0);
        });
        return;
    }

    ui.horizontal_top(|ui| {
        let (cr, _) = ui.allocate_exact_size(vec2(150.0, 150.0), egui::Sense::hover());
        let data: Vec<(f32, Color32)> = slices.iter().enumerate().map(|(i, s)| (s.1, PIE_COLORS[i % 8])).collect();
        motion::donut_chart(ui.painter(), p, DonutSpec { center: cr.center(), outer_r: 64.0, inner_r: 42.0, slices: &data, center_text: &total_str, center_sub: &sub_str });
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.add_space(6.0);
            for (i, s) in slices.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (b, _) = ui.allocate_exact_size(vec2(11.0, 11.0), egui::Sense::hover());
                    ui.painter().rect_filled(b, 3.0, PIE_COLORS[i % 8]);
                    ui.label(RichText::new(&s.0).size(12.5));
                });
            }
            ui.add_space(8.0);
            if ui.small_button(app.t("copy data")).clicked() {
                let txt: String = slices.iter().map(|s| format!("{}\t{}\n", s.0, s.1 as u64)).collect();
                ui.ctx().copy_text(txt);
            }
        });
    });
}

/// Processor and memory gauges.
pub(crate) fn system_load(mon: &mut crate::sysmon::SysMon, ui: &mut egui::Ui, p: &theme::Palette) {
    mon.sample();
    let memory = if mon.total > 0 { mon.used as f32 / mon.total as f32 } else { 0.0 };
    let gauges = [
        ("CPU", mon.cpu.map_or(0.0, |c| c / 100.0), mon.cpu.map_or_else(|| "—".into(), |c| format!("{c:.0}%"))),
        ("RAM", memory, format!("{} / {}  ({:.0}%)", format_size(mon.used), format_size(mon.total), memory * 100.0)),
    ];
    for (name, part, text) in gauges {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).size(12.0).strong().color(p.text_light));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(text).monospace().size(12.0));
            });
        });
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), egui::Sense::hover());
        let colour = if part >= 0.9 { p.removal } else if part >= 0.7 { p.warning } else { p.accent };
        ui.painter().rect_filled(bar, 2.5, p.panel_alt);
        ui.painter().rect_filled(egui::Rect::from_min_size(bar.min, vec2(bar.width() * part.clamp(0.0, 1.0), bar.height())), 2.5, colour);
    }
}

fn mission_telemetry(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let reduced = app.saved.settings.motion_reduced;
    let clock = app.motion.clock;
    let mode_ic = mode_icon(app.saved.criteria.mode);

    if let Some(j) = &app.job {
        let g = j.progress.lock().unwrap().snapshot();
        let paused = j.pause.load(Ordering::Relaxed);
        let cancelling = j.cancel.load(Ordering::Relaxed);
        let smooth = app.motion.smooth_progress;
        let stage = if cancelling {
            app.t("cancelling")
        } else if paused {
            app.t("paused")
        } else {
            app.t(g.stage)
        };
        let rate_unit = app.t("files_per_sec_unit");
        let live_rate_str = format_rate(g.files_per_sec, &rate_unit);
        let live_io_str = if g.bytes_per_sec > 0.0 {
            Some(format_speed(g.bytes_per_sec))
        } else {
            None
        };
        let eta_str = g
            .eta_secs
            .filter(|s| s.is_finite() && *s >= 0.5)
            .map(format_duration)
            .filter(|s| !s.is_empty());

        theme::panel_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                theme::badge_pill(ui, &stage, if paused { p.warning } else { p.accent }, p.panel_alt, if paused { p.warning } else { p.border_laser });
                if let Some(ref eta) = eta_str {
                    theme::badge_pill(ui, &format!("{}: ~{eta}", app.t("eta")), p.text, p.panel_alt, p.border);
                }
                theme::badge_pill(ui, &live_rate_str, p.accent2, p.panel_alt, p.accent2.gamma_multiply(0.50));
            });
            ui.add_space(8.0);
            let now = stage_index(g.stage);
            for (i, key) in ["stage discover", "stage quick", "stage verify", "stage analyze", "stage folders"].into_iter().enumerate() {
                let (mark, col) = match i.cmp(&now) {
                    std::cmp::Ordering::Less => (Icon::Check, p.success),
                    std::cmp::Ordering::Equal => (Icon::Play, if paused { p.warning } else { p.accent }),
                    std::cmp::Ordering::Greater => (Icon::Orbit, p.text_light),
                };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                    icons::paint(ui.painter(), mark, r.shrink(2.0), col);
                    ui.label(RichText::new(app.t(key)).size(12.5).color(if i == now { p.text } else { col }));
                });
            }
            ui.add_space(8.0);
            system_load(&mut app.sysmon, ui, p);
        });

        ui.add_space(12.0);
        theme::panel_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let speed_summary = if let Some(ref io) = live_io_str {
                format!("{io}  ({live_rate_str})")
            } else {
                live_rate_str.clone()
            };
            let peak_summary = if g.peak_bytes_per_sec > 0.0 {
                format!("{}  ({})", format_speed(g.peak_bytes_per_sec), format_rate(g.peak_files_per_sec, &rate_unit))
            } else {
                format_rate(g.peak_files_per_sec, &rate_unit)
            };
            let data_summary = if g.bytes_processed > 0 {
                format!("{} / {}", format_size(g.bytes_processed), format_size(g.bytes_found))
            } else {
                format_size(g.bytes_found)
            };
            let rows = [
                (Icon::Folder, app.t("searching folders"), g.folders_found.to_string()),
                (Icon::File, app.t("discovering files"), g.files_found.to_string()),
                (Icon::Hash, app.t("calculating hashes"), format!("{} / {}", g.hashes, g.quick_hashes)),
                (Icon::Camera, app.t("calculating image metrics"), g.metrics.to_string()),
                (Icon::Check, app.t("performing duplicate checks"), format!("{} / {}", g.processed, g.to_process)),
                (Icon::Drive, app.t("data scanned"), data_summary),
                (Icon::Orbit, app.t("scan speed"), speed_summary),
                (Icon::Play, app.t("peak speed"), peak_summary),
            ];
            for (ic, label, val) in rows {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                    icons::paint(ui.painter(), ic, r.shrink(2.0), p.accent);
                    ui.label(RichText::new(label).size(13.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(val).size(13.5).monospace().strong().color(p.text));
                    });
                });
            }
            let (spark_samples, spark_col, spark_label) = if g.io_history.len() >= 2 {
                (&g.io_history[..], p.success, format!("{}: {}", app.t("speed graph"), format_speed(g.bytes_per_sec)))
            } else {
                (&g.rate_history[..], p.accent2, format!("{}: {}", app.t("speed graph"), live_rate_str))
            };
            if spark_samples.len() >= 2 {
                ui.add_space(6.0);
                ui.label(RichText::new(spark_label).size(11.5).color(p.text_light));
                motion::speed_sparkline(ui, p, spark_samples, 38.0, spark_col);
            }
            ui.add_space(8.0);
            motion::laser_progress_bar(ui, p, motion::LaserBarSpec { fraction: smooth, height: 8.0, col: if paused { p.warning } else { p.accent }, clock, active: !paused, reduced });
        });
        return;
    }

    if let Some(r) = &app.result {
        let mut open_duplicates = false;
        let s = r.seconds.round() as u64;
        let dup_size: u64 = r.summary().duplicate_bytes;
        let status = if r.dupes.is_empty() { DialStatus::EmptyResult } else { DialStatus::Complete };
        let center = if r.dupes.is_empty() { "0".into() } else { r.group_count.to_string() };
        let sub = if r.dupes.is_empty() { app.t("nothing found") } else { app.t("group") };
        let rate_unit = app.t("files_per_sec_unit");
        let elapsed_f = r.seconds.max(0.001);
        let avg_files_rate = r.files_scanned as f64 / elapsed_f;
        let avg_bytes_rate = r.bytes_processed as f64 / elapsed_f;
        let avg_speed_str = if r.bytes_processed > 0 {
            format!("{} • {}", format_rate(avg_files_rate, &rate_unit), format_speed(avg_bytes_rate))
        } else {
            format_rate(avg_files_rate, &rate_unit)
        };

        theme::panel_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let stage_rect = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 224.0));
            let stage_col = if r.dupes.is_empty() { p.accent2 } else { p.success };
            motion::paint_3d_scan_stage(ui.painter(), stage_rect, p, clock, false, stage_col, reduced);
            ui.horizontal(|ui| {
                motion::orbital_dial(ui, p, DialSpec { clock, progress: 1.0, status, center_label: &center, sub_label: &sub, mode_icon: mode_ic, reduced });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(app.t("total time taken")).size(12.5).color(p.text_light));
                    ui.label(RichText::new(format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)).size(28.0).monospace().color(p.success).strong());
                    ui.label(RichText::new(&r.date).size(12.0).color(p.text_light));
                    ui.add_space(4.0);
                    let msg = if r.dupes.is_empty() {
                        app.t("no duplicate files found with the current search criteria")
                    } else {
                        app.t("scan complete")
                    };
                    theme::badge_pill(ui, &msg, if r.dupes.is_empty() { p.accent2 } else { p.success }, p.panel_alt, p.border_laser);
                    if r.files_scanned > 0 && r.seconds > 0.0 {
                        ui.add_space(4.0);
                        theme::badge_pill(ui, &format!("{}: {}", app.t("average speed"), avg_speed_str), p.accent, p.panel_alt, p.border);
                    }
                });
            });
            ui.add_space(10.0);
            let s1 = app.t("stage discover");
            let s2 = app.t("stage quick");
            let s3 = app.t("stage verify");
            let s4 = app.t("stage analyze");
            let s5 = app.t("stage folders");
            let names = [s1.as_str(), s2.as_str(), s3.as_str(), s4.as_str(), s5.as_str()];
            motion::pipeline_stepper(ui, p, &names, 5, true, clock, reduced);
        });

        ui.add_space(12.0);
        theme::panel_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, p, &app.t("scan details"));
            ui.add_space(6.0);
            let mut rows = vec![
                (app.t("n files scanned in x folders").replace("{n}", &r.files_scanned.to_string()).replace("{f}", &r.folders_scanned.to_string()), Icon::Folder),
                (app.t("files have duplicates").replace("{n}", &r.dupes.len().to_string()), Icon::Duplicate),
                (app.t("n groups of duplicates").replace("{n}", &r.group_count.to_string()), Icon::Check),
                (format!("{}: {}", app.t("size"), format_size(dup_size)), Icon::Drive),
            ];
            if r.total_bytes_scanned > 0 {
                rows.push((format!("{}: {}", app.t("data scanned"), format_size(r.total_bytes_scanned)), Icon::Drive));
            }
            if r.bytes_processed > 0 {
                rows.push((format!("{}: {}", app.t("data processed"), format_size(r.bytes_processed)), Icon::Hash));
            }
            if r.files_scanned > 0 && r.seconds > 0.0 {
                rows.push((format!("{}: {}", app.t("average speed"), avg_speed_str), Icon::Orbit));
            }
            rows.extend([
                (format!("{}: {}", app.t("unique files"), r.uniques.len()), Icon::Unique),
                (format!("{}: {}", app.t("duplicate folders"), r.summary().folder_count), Icon::FolderDup),
                (crate::i18n::scan_mode_summary(&app.saved.settings.lang, &r.mode_text), Icon::Fingerprint),
            ]);
            for (t, ic) in rows {
                ui.horizontal(|ui| {
                    let (rr, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                    icons::paint(ui.painter(), ic, rr.shrink(2.0), p.accent);
                    ui.label(RichText::new(t).size(13.5));
                });
            }
            if r.skipped > 0 {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let (rr, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                    icons::paint(ui.painter(), Icon::Warning, rr.shrink(2.0), p.removal);
                    ui.label(RichText::new(app.t("files or folders were skipped")).color(p.removal));
                });
            }
            if !r.dupes.is_empty() {
                ui.add_space(10.0);
                theme::laser_divider(ui, p);
                ui.add_space(6.0);
                let wasted_total = r.summary().reclaimable;
                let top_ext = &r.summary().top_extensions;
                let vi = app.saved.settings.lang == "vi";
                let title = if vi {
                    format!("Dung lượng có thể giải phóng: {}", format_size(wasted_total))
                } else {
                    format!("Reclaimable Space Breakdown: {}", format_size(wasted_total))
                };
                theme::section_title(ui, p, &title);
                ui.add_space(4.0);
                let max_b = top_ext.first().map(|x| x.2).unwrap_or(1).max(1) as f32;
                for (ext, cnt, bytes) in top_ext.iter().take(6) {
                    ui.horizontal(|ui| {
                        ui.add_sized(vec2(56.0, 18.0), egui::Label::new(RichText::new(ext).monospace().strong().color(p.accent)));
                        let frac = (*bytes as f32 / max_b).clamp(0.03, 1.0);
                        let bar_w = (ui.available_width() - 170.0).max(80.0);
                        let (br, _) = ui.allocate_exact_size(vec2(bar_w, 12.0), egui::Sense::hover());
                        ui.painter().rect_filled(br, 4.0, p.panel_alt);
                        let fill = egui::Rect::from_min_size(br.min, vec2(br.width() * frac, br.height()));
                        ui.painter().rect_filled(fill, 4.0, p.accent2);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(format!("{} ({})", format_size(*bytes), cnt)).small().monospace().color(p.text));
                        });
                    });
                }

                ui.add_space(12.0);
                if theme::icon_button(ui, Icon::ArrowRight, &app.t("duplicate files"), p.accent, true).clicked() {
                    open_duplicates = true;
                }
            }
        });
        if open_duplicates { app.tab = MainTab::Duplicates; }
        return;
    }

    // Idle cosmic ready state (replaces empty white boxes)
    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let stage_rect = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 224.0));
        motion::paint_3d_scan_stage(ui.painter(), stage_rect, p, clock, false, p.accent, reduced);
        ui.horizontal(|ui| {
            let ready_lbl = app.t("ready to scan");
            motion::orbital_dial(ui, p, DialSpec { clock, progress: 0.0, status: DialStatus::Idle, center_label: &ready_lbl, sub_label: "", mode_icon: mode_ic, reduced });
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(theme::bold(app.t("ready to scan"), 17.0).color(p.accent));
                ui.add_space(4.0);
                ui.label(RichText::new(app.t("ready hint")).color(p.text_light));
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if theme::icon_button(ui, Icon::Search, &app.t("search criteria"), p.accent2, true).clicked() {
                        app.tab = MainTab::Criteria;
                    }
                    if theme::icon_button(ui, Icon::Folder, &app.t("scan location"), p.accent, true).clicked() {
                        app.tab = MainTab::Location;
                    }
                });
            });
        });
        ui.add_space(10.0);
        let s1 = app.t("stage discover");
        let s2 = app.t("stage quick");
        let s3 = app.t("stage verify");
        let s4 = app.t("stage analyze");
        let s5 = app.t("stage folders");
        let names = [s1.as_str(), s2.as_str(), s3.as_str(), s4.as_str(), s5.as_str()];
        motion::pipeline_stepper(ui, p, &names, 0, false, clock, reduced);
    });
}
