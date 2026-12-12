//! Home tab: Cosmic Launchpad, Wizard cards, Load & Save scans, and async Virtual Folders.

use crate::icons::{self, Icon};
use crate::model::*;
use crate::motion;
use crate::theme;
use crate::{App, MainTab, Pending};
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
pub struct VirtualProgress {
    pub processed: usize,
    pub current: String,
    pub finished: bool,
    pub result_name: Option<String>,
}

pub struct VirtualJob {
    pub progress: Arc<Mutex<VirtualProgress>>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct HomeState {
    pub revert_defaults: bool,
    pub wizard: usize,
    pub preset_cat: usize,
    pub profile: String,
    pub save_results: bool,
    pub virtual_sel: String,
    pub start_requested: bool,
    pub message: String,
    pub virtual_job: Option<VirtualJob>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WizardCategory {
    FilesFast,
    Folders,
    Documents,
    Images,
    Video,
}

impl WizardCategory {
    pub const ALL: [WizardCategory; 5] = [
        WizardCategory::FilesFast,
        WizardCategory::Folders,
        WizardCategory::Documents,
        WizardCategory::Images,
        WizardCategory::Video,
    ];

    pub fn index(self) -> usize {
        match self {
            WizardCategory::FilesFast => 1,
            WizardCategory::Folders => 2,
            WizardCategory::Documents => 3,
            WizardCategory::Images => 4,
            WizardCategory::Video => 5,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            WizardCategory::FilesFast => "preset cat files",
            WizardCategory::Folders => "preset cat folders",
            WizardCategory::Documents => "preset cat docs",
            WizardCategory::Images => "preset cat images",
            WizardCategory::Video => "preset cat video",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            WizardCategory::FilesFast => Icon::Fingerprint,
            WizardCategory::Folders => Icon::FolderDup,
            WizardCategory::Documents => Icon::File,
            WizardCategory::Images => Icon::Camera,
            WizardCategory::Video => Icon::Video,
        }
    }

    pub fn color(self, p: &theme::Palette) -> egui::Color32 {
        match self {
            WizardCategory::FilesFast => p.accent,
            WizardCategory::Folders => p.warning,
            WizardCategory::Documents => p.success,
            WizardCategory::Images => p.accent2,
            WizardCategory::Video => {
                if p.dark {
                    egui::Color32::from_rgb(0xF4, 0x72, 0xB6)
                } else {
                    egui::Color32::from_rgb(0xDB, 0x27, 0x77)
                }
            }
        }
    }
}

pub struct Wizard {
    pub name: &'static str,
    pub desc: &'static str,
    pub spec: &'static str,
    pub icon: Icon,
    pub cat: WizardCategory,
    pub apply: fn(&mut Criteria),
}

pub fn wizards() -> Vec<Wizard> {
    fn base(c: &mut Criteria) {
        *c = Criteria::default();
    }
    vec![
        Wizard { name: "wiz exact", desc: "wiz exact desc", spec: "wiz exact spec", icon: Icon::Fingerprint, cat: WizardCategory::FilesFast, apply: |c| base(c) },
        Wizard {
            name: "wiz exact diff",
            desc: "wiz exact diff desc",
            spec: "wiz exact diff spec",
            icon: Icon::Fingerprint,
            cat: WizardCategory::FilesFast,
            apply: |c| {
                base(c);
                c.ignore_same_folder = true;
            },
        },
        Wizard {
            name: "wiz quick",
            desc: "wiz quick desc",
            spec: "wiz quick spec",
            icon: Icon::Orbit,
            cat: WizardCategory::FilesFast,
            apply: |c| {
                base(c);
                c.reg_content = RegContent::Ignore;
                c.same_name = true;
                c.same_ext = true;
                c.same_size = true;
                c.same_modified = true;
            },
        },
        Wizard { name: "wiz missing", desc: "wiz missing desc", spec: "wiz missing spec", icon: Icon::FolderDup, cat: WizardCategory::Folders, apply: |c| base(c) },
        Wizard {
            name: "wiz master",
            desc: "wiz master desc",
            spec: "wiz master spec",
            icon: Icon::Folder,
            cat: WizardCategory::Folders,
            apply: |c| {
                base(c);
                c.same_ext = true;
            },
        },
        Wizard {
            name: "wiz office",
            desc: "wiz office desc",
            spec: "wiz office spec",
            icon: Icon::File,
            cat: WizardCategory::Documents,
            apply: |c| {
                base(c);
                c.all_files = false;
                c.include = "*.doc*;*.xls*;*.ppt*;*.mdb;*.accd*;*.odt;*.ods".into();
                c.exclude = "~*".into();
            },
        },
        Wizard {
            name: "wiz pdf",
            desc: "wiz pdf desc",
            spec: "wiz pdf spec",
            icon: Icon::File,
            cat: WizardCategory::Documents,
            apply: |c| {
                base(c);
                c.reg_content = RegContent::Similar;
                c.all_files = false;
                c.include = "*.pdf".into();
            },
        },
        Wizard {
            name: "wiz simple image",
            desc: "wiz simple image desc",
            spec: "wiz simple image spec",
            icon: Icon::Camera,
            cat: WizardCategory::Images,
            apply: |c| {
                base(c);
                c.mode = ScanMode::Image;
                c.image_sim = ImageSim::VeryClose;
                c.find_rotated = true;
                c.find_flipped = true;
                c.same_aspect = true;
            },
        },
        Wizard {
            name: "wiz exact image",
            desc: "wiz exact image desc",
            spec: "wiz exact image spec",
            icon: Icon::Camera,
            cat: WizardCategory::Images,
            apply: |c| {
                base(c);
                c.mode = ScanMode::Image;
                c.image_sim = ImageSim::Exact;
                c.same_aspect = true;
                c.same_dimensions = true;
            },
        },
        Wizard {
            name: "wiz image time",
            desc: "wiz image time desc",
            spec: "wiz image time spec",
            icon: Icon::Camera,
            cat: WizardCategory::Images,
            apply: |c| {
                base(c);
                c.mode = ScanMode::Image;
                c.image_sim = ImageSim::Ignore;
                c.group_time_taken = true;
                c.time_taken_tol = 2;
            },
        },
        Wizard {
            name: "wiz image pairs",
            desc: "wiz image pairs desc",
            spec: "wiz image pairs spec",
            icon: Icon::Camera,
            cat: WizardCategory::Images,
            apply: |c| {
                base(c);
                c.mode = ScanMode::Image;
                c.image_sim = ImageSim::Ignore;
                c.raw_support = true;
                c.same_name = true;
                c.same_folder = true;
                c.folder_match = FolderMatch::Full;
                c.exclude = "*.png;*.gif".into();
            },
        },
        Wizard {
            name: "wiz video frames",
            desc: "wiz video frames desc",
            spec: "wiz video frames spec",
            icon: Icon::Video,
            cat: WizardCategory::Video,
            apply: |c| {
                base(c);
                c.mode = ScanMode::Video;
                c.video_content = MediaContent::Similar;
                c.video_match_length = true;
                c.video_length_tol = 5;
            },
        },
        Wizard {
            name: "wiz video audio",
            desc: "wiz video audio desc",
            spec: "wiz video audio spec",
            icon: Icon::Video,
            cat: WizardCategory::Video,
            apply: |c| {
                base(c);
                c.mode = ScanMode::Video;
                c.video_content = MediaContent::Similar;
            },
        },
    ]
}

fn profiles(app: &App) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(app.data_dir.join("scans"))
        .map(|rd| rd.flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn hero_left(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::bold("VT Duplicate Clean", 20.0).color(p.accent));
        let mode = app.saved.criteria.mode;
        let mode_icon = match mode {
            ScanMode::Regular => Icon::Fingerprint,
            ScanMode::Image => Icon::Camera,
            ScanMode::Audio => Icon::Music,
            ScanMode::Video => Icon::Video,
        };
        let mode_label = app.mode_text();
        let pill = egui::Frame::new()
            .fill(p.accent2.gamma_multiply(if p.dark { 0.16 } else { 0.10 }))
            .stroke(egui::Stroke::new(1.0, p.accent2.gamma_multiply(0.45)))
            .corner_radius(egui::CornerRadius::same(16))
            .inner_margin(egui::Margin::symmetric(9, 3));
        let resp = pill
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (ir, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                    icons::paint(ui.painter(), mode_icon, ir, p.accent2);
                    ui.label(RichText::new(mode_label).size(11.5).color(p.text));
                });
            })
            .response
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(app.t("open criteria"));
        if resp.clicked() {
            app.tab = MainTab::Criteria;
        }
    });
    ui.add_space(2.0);
    ui.add(egui::Label::new(RichText::new(app.t("about blurb")).color(p.text_light)).wrap());
    ui.add_space(7.0);
    ui.horizontal_wrapped(|ui| {
        if theme::icon_button(ui, Icon::Plus, &app.t("new search"), p.accent, true).clicked() {
            app.confirm(app.t("new search info"), Pending::NewScan);
        }
        if theme::icon_button(ui, Icon::Folder, &app.t("scan location"), p.accent2, true).clicked() {
            app.tab = MainTab::Location;
        }
        if theme::icon_button(ui, Icon::Info, &app.t("detailed guide html"), p.accent, true).clicked() {
            app.open_html_guide();
        }
        let rev_label = app.t("default search settings");
        ui.checkbox(&mut app.home.revert_defaults, rev_label);
    });
}

fn backup_card(app: &App, ui: &mut egui::Ui, p: &theme::Palette) {
    theme::info_frame(p).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), Icon::Warning, r, p.warning);
                ui.add(egui::Label::new(RichText::new(app.t("should i backup")).strong().color(p.text)).wrap());
            });
            ui.add_space(3.0);
            ui.add(
                egui::Label::new(
                    RichText::new(app.t("always remember that data should be backed up regularly"))
                        .small()
                        .color(p.text_light),
                )
                .wrap(),
            );
        });
    });
}

fn category_chip(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    label: &str,
    count: usize,
    icon: Option<Icon>,
    color: egui::Color32,
    selected: bool,
) -> egui::Response {
    let text = format!("{} ({})", label, count);
    let mut font = egui::FontId::proportional(12.5);
    if selected {
        font = egui::FontId::new(12.5, theme::bold_family());
    }
    let text_col = if selected { p.text } else { p.text_light };
    let galley = ui.painter().layout_no_wrap(text, font, text_col);
    let icon_space = if icon.is_some() { 20.0 } else { 0.0 };
    let chip_w = galley.size().x + icon_space + 20.0;
    let chip_h = 28.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(chip_w, chip_h), egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if selected {
        color.gamma_multiply(if p.dark { 0.22 } else { 0.14 })
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        p.panel_alt
    };
    let border = if selected {
        egui::Stroke::new(1.3, color)
    } else if resp.hovered() {
        egui::Stroke::new(1.0, color.gamma_multiply(0.75))
    } else {
        egui::Stroke::new(1.0, p.border)
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(14), bg);
    ui.painter().rect_stroke(rect, egui::CornerRadius::same(14), border, egui::StrokeKind::Inside);

    let mut tx = rect.left() + 10.0;
    if let Some(ic) = icon {
        let ir = egui::Rect::from_center_size(egui::pos2(tx + 7.0, rect.center().y), egui::vec2(14.0, 14.0));
        icons::paint(ui.painter(), ic, ir, if selected || resp.hovered() { color } else { p.text_light });
        tx += 20.0;
    }
    ui.painter().galley(egui::pos2(tx, rect.center().y - galley.size().y * 0.5), galley, text_col);
    resp
}

fn preset_card(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    witem: &Wizard,
    title: &str,
    desc: &str,
    spec: &str,
    cat_label: &str,
    active_label: &str,
    apply_label: &str,
    active: bool,
    card_w: f32,
    card_h: f32,
) -> egui::Response {
    let cat_col = witem.cat.color(p);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();

    let fill = if active {
        p.tab_selected
    } else if hovered {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        p.panel_alt
    };
    let stroke = if active {
        egui::Stroke::new(1.5, cat_col)
    } else if hovered {
        egui::Stroke::new(1.2, cat_col.gamma_multiply(0.9))
    } else {
        egui::Stroke::new(1.0, p.border)
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(10), fill);

    // Subtle volumetric corner glow + top accent beam clipped to card bounds
    let card_clip = ui.clip_rect().intersect(rect.shrink(1.0));
    let glow_painter = ui.painter().with_clip_rect(card_clip);
    let glow_alpha = if p.dark {
        if active { 0.22 } else if hovered { 0.16 } else { 0.08 }
    } else if active {
        0.14
    } else if hovered {
        0.10
    } else {
        0.05
    };
    motion::radial_glow_mesh(
        &glow_painter,
        egui::pos2(rect.left() + 34.0, rect.top() + 26.0),
        if active || hovered { 98.0 } else { 70.0 },
        cat_col.gamma_multiply(glow_alpha),
        cat_col.gamma_multiply(glow_alpha * 0.35),
    );
    if active || hovered {
        let beam_w = if active { rect.width() * 0.52 } else { rect.width() * 0.34 };
        glow_painter.line_segment(
            [egui::pos2(rect.left() + 12.0, rect.top() + 1.5), egui::pos2(rect.left() + 12.0 + beam_w, rect.top() + 1.5)],
            egui::Stroke::new(2.0, cat_col.gamma_multiply(if active { 0.95 } else { 0.7 })),
        );
    }

    ui.painter().rect_stroke(rect, egui::CornerRadius::same(10), stroke, egui::StrokeKind::Inside);

    let inner = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, rect.top() + 10.0),
        egui::pos2(rect.right() - 12.0, rect.bottom() - 8.0),
    );
    let footer_h = 25.0;
    let body_rect = egui::Rect::from_min_max(inner.min, egui::pos2(inner.right(), (inner.bottom() - footer_h - 3.0).max(inner.top())));

    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    {
        let ui = &mut body_ui;
        ui.set_clip_rect(ui.clip_rect().intersect(body_rect));
        // Top row: glowing icon badge + clean category label on left, active pill on right
        ui.horizontal(|ui| {
            let (badge_rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter().rect_filled(
                badge_rect,
                egui::CornerRadius::same(8),
                cat_col.gamma_multiply(if p.dark { 0.22 } else { 0.14 }),
            );
            ui.painter().rect_stroke(
                badge_rect,
                egui::CornerRadius::same(8),
                egui::Stroke::new(1.0, cat_col.gamma_multiply(if active || hovered { 0.75 } else { 0.42 })),
                egui::StrokeKind::Inside,
            );
            icons::paint(ui.painter(), witem.icon, badge_rect.shrink(5.0), cat_col);

            ui.add_space(2.0);
            ui.label(
                RichText::new(cat_label)
                    .size(11.0)
                    .color(if active || hovered { cat_col } else { p.text_light })
                    .strong(),
            );

            if active {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(cat_col.gamma_multiply(if p.dark { 0.22 } else { 0.14 }))
                        .stroke(egui::Stroke::new(1.0, cat_col.gamma_multiply(0.75)))
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(7, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let (cr, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                                icons::paint(ui.painter(), Icon::Check, cr, cat_col);
                                ui.label(RichText::new(active_label).size(10.5).color(cat_col).strong());
                            });
                        });
                });
            }
        });

        ui.add_space(4.0);
        ui.add(egui::Label::new(theme::bold(title, 13.5).color(p.text)).selectable(false).wrap());
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(desc).size(11.5).color(p.text_light)).selectable(false).wrap());
    }

    // Bottom footer pinned cleanly to card bottom: spec tag (left) + CTA pill (right)
    let sep_y = inner.bottom() - footer_h;
    let footer_clip = ui.clip_rect().intersect(rect);
    let fp = ui.painter().with_clip_rect(footer_clip);
    fp.line_segment(
        [egui::pos2(inner.left(), sep_y), egui::pos2(inner.right(), sep_y)],
        egui::Stroke::new(1.0, p.border.gamma_multiply(0.38)),
    );

    let btn_font = egui::FontId::new(11.5, theme::bold_family());
    let solid_cta = hovered || active;
    let btn_fg = if solid_cta {
        if p.dark {
            egui::Color32::from_rgb(0x07, 0x0B, 0x18)
        } else {
            egui::Color32::WHITE
        }
    } else {
        cat_col
    };
    let btn_galley = fp.layout_no_wrap(apply_label.to_string(), btn_font, btn_fg);
    let pill_w = btn_galley.size().x + 30.0;
    let pill_h = 21.0;
    let pill_rect = egui::Rect::from_min_size(
        egui::pos2(inner.right() - pill_w, inner.bottom() - pill_h),
        egui::vec2(pill_w, pill_h),
    );
    let pill_bg = if solid_cta {
        cat_col
    } else {
        cat_col.gamma_multiply(if p.dark { 0.14 } else { 0.10 })
    };
    let pill_stroke = if solid_cta {
        egui::Stroke::NONE
    } else {
        egui::Stroke::new(1.0, cat_col.gamma_multiply(0.45))
    };
    fp.rect_filled(pill_rect, egui::CornerRadius::same(11), pill_bg);
    if pill_stroke != egui::Stroke::NONE {
        fp.rect_stroke(pill_rect, egui::CornerRadius::same(11), pill_stroke, egui::StrokeKind::Inside);
    }
    fp.galley(
        egui::pos2(pill_rect.left() + 10.0, pill_rect.center().y - btn_galley.size().y * 0.5),
        btn_galley,
        btn_fg,
    );
    let arr_rect = egui::Rect::from_center_size(
        egui::pos2(pill_rect.right() - 11.0, pill_rect.center().y),
        egui::vec2(10.0, 10.0),
    );
    icons::paint(&fp, Icon::ArrowRight, arr_rect, btn_fg);

    // Left technical spec hint
    let footer_cy = pill_rect.center().y;
    fp.circle_filled(egui::pos2(inner.left() + 4.0, footer_cy), 2.5, cat_col.gamma_multiply(0.85));
    let spec_clip = footer_clip.intersect(egui::Rect::from_min_max(
        egui::pos2(inner.left() + 11.0, sep_y),
        egui::pos2((pill_rect.left() - 8.0).max(inner.left() + 12.0), rect.bottom()),
    ));
    fp.with_clip_rect(spec_clip).text(
        egui::pos2(inner.left() + 11.0, footer_cy),
        egui::Align2::LEFT_CENTER,
        spec,
        egui::FontId::proportional(11.0),
        p.text_light,
    );

    resp
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    poll_virtual(app);
    let p = app.pal();
    let w = ui.available_width();

    egui::ScrollArea::vertical().id_salt("homescroll").auto_shrink([false, false]).show(ui, |ui| {
        // 1. Hero Launchpad + Backup card
        theme::panel_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            if avail >= 800.0 {
                let gap = 14.0;
                let right_w = (avail * 0.35).clamp(260.0, 410.0);
                let left_w = (avail - gap - right_w).max(300.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        hero_left(app, ui, &p);
                    });
                    ui.add_space(gap);
                    ui.vertical(|ui| {
                        ui.set_width(right_w);
                        backup_card(app, ui, &p);
                    });
                });
            } else {
                hero_left(app, ui, &p);
                ui.add_space(10.0);
                backup_card(app, ui, &p);
            }
        });

        ui.add_space(10.0);

        // 2. Quick Launch Wizard Cards Grid with Category Filters
        theme::panel_frame(&p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let wiz = wizards();

            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    theme::section_title(ui, &p, &app.t("quick presets"));
                    ui.label(RichText::new(app.t("quick presets hint")).small().color(p.text_light));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(ui, Icon::Search, &app.t("customize criteria"), p.accent2, true).clicked() {
                        app.tab = MainTab::Criteria;
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                if category_chip(
                    ui,
                    &p,
                    &app.t("preset cat all"),
                    wiz.len(),
                    None,
                    p.accent,
                    app.home.preset_cat == 0,
                )
                .clicked()
                {
                    app.home.preset_cat = 0;
                }
                for cat in WizardCategory::ALL {
                    let count = wiz.iter().filter(|item| item.cat == cat).count();
                    let label = app.t(cat.key());
                    if category_chip(
                        ui,
                        &p,
                        &label,
                        count,
                        Some(cat.icon()),
                        cat.color(&p),
                        app.home.preset_cat == cat.index(),
                    )
                    .clicked()
                    {
                        app.home.preset_cat = cat.index();
                    }
                }
            });

            ui.add_space(8.0);

            let filtered: Vec<(usize, &Wizard)> = wiz
                .iter()
                .enumerate()
                .filter(|(_, item)| app.home.preset_cat == 0 || item.cat.index() == app.home.preset_cat)
                .collect();

            let avail = ui.available_width();
            let cols = if avail >= 1020.0 {
                3
            } else if avail >= 620.0 {
                2
            } else {
                1
            };
            let gap = 10.0;
            let card_w = ((avail - (cols - 1) as f32 * gap) / cols as f32).floor().max(220.0);
            let card_h = if cols == 1 { 138.0 } else { 148.0 };

            let active_label = app.t("preset active");
            let apply_label = app.t("apply preset");
            let mut apply_idx = None;

            for chunk in filtered.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (ci, &(orig_idx, witem)) in chunk.iter().enumerate() {
                        let active = app.home.wizard == orig_idx;
                        let title = app.t(witem.name);
                        let desc = app.t(witem.desc);
                        let spec = app.t(witem.spec);
                        let cat_label = app.t(witem.cat.key());
                        if preset_card(
                            ui,
                            &p,
                            witem,
                            &title,
                            &desc,
                            &spec,
                            &cat_label,
                            &active_label,
                            &apply_label,
                            active,
                            card_w,
                            card_h,
                        )
                        .clicked()
                        {
                            apply_idx = Some(orig_idx);
                        }
                        if ci + 1 < chunk.len() {
                            ui.add_space(gap);
                        }
                    }
                });
                ui.add_space(gap);
            }

            if let Some(idx) = apply_idx {
                app.home.wizard = idx;
                (wiz[idx].apply)(&mut app.saved.criteria);
                app.tab = MainTab::Location;
                app.status = app.t(wiz[idx].name);
            }
        });

        ui.add_space(12.0);

        // 3. Profiles & Virtual Folders
        let two_cols = w >= 860.0;
        let box_w = if two_cols { (ui.available_width() - 12.0) * 0.5 } else { ui.available_width() };
        if two_cols {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(box_w);
                    profiles_panel(app, ui, &p);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(box_w);
                    virtuals_panel(app, ui, &p);
                });
            });
        } else {
            profiles_panel(app, ui, &p);
            ui.add_space(12.0);
            virtuals_panel(app, ui, &p);
        }
    });
}

fn profiles_panel(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let profs = profiles(app);
    let mut action = 0;
    let mut prof = app.home.profile.clone();
    let mut save_res = app.home.save_results;
    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        theme::section_title(ui, p, &app.t("load and save"));
        ui.label(RichText::new(app.t("load and save scan info")).small().color(p.text_light));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("profiles")
                .width(180.0)
                .selected_text(if prof.is_empty() { "…".to_string() } else { prof.clone() })
                .show_ui(ui, |ui| {
                    for n in &profs {
                        ui.selectable_value(&mut prof, n.clone(), n);
                    }
                });
            ui.add(egui::TextEdit::singleline(&mut prof).desired_width(160.0).hint_text(app.t("enter a new name")));
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(app.t("load profile")).clicked() {
                action = 1;
            }
            if ui.button(app.t("save profile")).clicked() {
                action = 2;
            }
            if ui.button(app.t("delete")).clicked() {
                action = 3;
            }
            ui.checkbox(&mut save_res, app.t("save scan data"));
            if ui.button(format!("{} ({})", app.t("import"), app.t("csv"))).clicked() {
                action = 4;
            }
        });
    });
    app.home.profile = prof.clone();
    app.home.save_results = save_res;
    let safe_name = sanitize(prof.trim());
    let path = app.data_dir.join("scans").join(format!("{}.json", safe_name));
    match action {
        1 if !prof.trim().is_empty() => match std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Profile>(&s).ok()) {
            Some(pr) => {
                app.saved.criteria = pr.criteria;
                app.saved.folders = pr.folders;
                app.saved.location = pr.location;
                if let Some(r) = pr.result {
                    app.set_result(r);
                }
                app.info(&app.t("load profile"), app.t("import complete"));
            }
            None => app.info(&app.t("load profile"), app.t("error importing file")),
        },
        2 if !prof.trim().is_empty() => {
            let pr = Profile {
                criteria: app.saved.criteria.clone(),
                folders: app.saved.folders.clone(),
                location: app.saved.location.clone(),
                result: if save_res { app.result.as_deref().cloned() } else { None },
            };
            if serde_json::to_string(&pr).ok().and_then(|j| std::fs::write(&path, j).ok()).is_some() {
                app.info(&app.t("save profile"), app.t("profile saved"));
            } else {
                app.info(&app.t("save profile"), app.t("error importing file"));
            }
        }
        3 if !prof.trim().is_empty() => {
            let _ = std::fs::remove_file(&path);
            app.home.profile.clear();
        }
        4 => {
            if let Some(f) = rfd::FileDialog::new().set_title(app.t("import")).add_filter("CSV", &["csv"]).pick_file() {
                match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| crate::ops::import_csv(&t)) {
                    Ok(r) => {
                        app.set_result(r);
                        app.tab = MainTab::Duplicates;
                    }
                    Err(_) => app.info(&app.t("import"), app.t("incorrect csv file type/version")),
                }
            }
        }
        _ => {}
    }
}

fn virtuals_panel(app: &mut App, ui: &mut egui::Ui, p: &theme::Palette) {
    let mut names: Vec<String> = app.virtuals.keys().cloned().collect();
    names.sort();
    let mut vsel = app.home.virtual_sel.clone();
    let mut vact = 0;
    let busy = app.home.virtual_job.is_some();

    theme::panel_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        theme::section_title(ui, p, &app.t("virtual folders"));
        ui.label(RichText::new(app.t("virtual folder info")).small().color(p.text_light));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("virtuals")
                .width(200.0)
                .selected_text(if vsel.is_empty() { "…".to_string() } else { vsel.clone() })
                .show_ui(ui, |ui| {
                    for n in &names {
                        ui.selectable_value(&mut vsel, n.clone(), n);
                    }
                });
            if ui.add_enabled(!vsel.is_empty(), egui::Button::new(app.t("add folder"))).clicked() {
                vact = 1;
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!busy, egui::Button::new(app.t("create virtual folder"))).clicked() {
                vact = 2;
            }
            if ui.add_enabled(!busy, egui::Button::new(app.t("import"))).clicked() {
                vact = 3;
            }
            if ui.add_enabled(!vsel.is_empty(), egui::Button::new(app.t("export"))).clicked() {
                vact = 4;
            }
            if ui.add_enabled(!vsel.is_empty(), egui::Button::new(app.t("remove folder"))).clicked() {
                vact = 5;
            }
        });
        if let Some(vj) = &app.home.virtual_job {
            let g = vj.progress.lock().unwrap().clone();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new());
                ui.label(RichText::new(app.t("processed items").replace("{n}", &g.processed.to_string())).color(p.accent));
                if ui.small_button(app.t("cancel")).clicked() {
                    vj.cancel.store(true, Ordering::Relaxed);
                }
            });
            ui.add(egui::Label::new(RichText::new(g.current).small().monospace().color(p.text_light)).truncate());
        }
    });

    app.home.virtual_sel = vsel.clone();
    match vact {
        1 if !vsel.is_empty() => {
            if !app.saved.folders.iter().any(|f| f.virtual_name.as_deref() == Some(vsel.as_str())) {
                app.saved.folders.push(ScanFolder { path: format!("[{}]", vsel), virtual_name: Some(vsel.clone()), ..Default::default() });
            }
            app.tab = MainTab::Location;
        }
        2 => {
            if let Some(dir) = rfd::FileDialog::new().set_title(app.t("select folder")).pick_folder() {
                start_create_virtual(app, dir, ui.ctx().clone());
            }
        }
        3 => {
            if let Some(f) = rfd::FileDialog::new().set_title(app.t("import")).add_filter("JSON", &["json"]).pick_file() {
                if let Ok(s) = std::fs::read_to_string(&f) {
                    if let Ok(v) = serde_json::from_str::<VirtualFolder>(&s) {
                        let dest = app.data_dir.join("virtual").join(format!("{}.json", sanitize(&v.name)));
                        let _ = std::fs::write(dest, s);
                        app.load_virtuals();
                        app.home.virtual_sel = v.name;
                    } else {
                        app.info(&app.t("import"), app.t("error importing file"));
                    }
                }
            }
        }
        4 if !vsel.is_empty() => {
            if let Some(v) = app.virtuals.get(&vsel) {
                if let Ok(j) = serde_json::to_string(v) {
                    crate::ops::save_text_dialog(&app.t("export"), &format!("{}.json", sanitize(&vsel)), "json", &j);
                }
            }
        }
        5 if !vsel.is_empty() => {
            let _ = std::fs::remove_file(app.data_dir.join("virtual").join(format!("{}.json", sanitize(&vsel))));
            app.load_virtuals();
            app.home.virtual_sel.clear();
        }
        _ => {}
    }
}

pub fn sanitize(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    if cleaned.trim().is_empty() { "unnamed".into() } else { cleaned }
}

fn start_create_virtual(app: &mut App, dir: PathBuf, ctx: egui::Context) {
    let progress = Arc::new(Mutex::new(VirtualProgress::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let p_clone = progress.clone();
    let c_clone = cancel.clone();
    let out_dir = app.data_dir.join("virtual");

    std::thread::spawn(move || {
        let name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| dir.to_string_lossy().replace([':', '\\'], ""));
        let name = if name.is_empty() { "Drive".to_string() } else { name };
        let mut files = vec![];
        let mut stack = vec![dir.clone()];
        while let Some(d) = stack.pop() {
            if c_clone.load(Ordering::Relaxed) {
                break;
            }
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.flatten() {
                    if c_clone.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(md) = std::fs::symlink_metadata(e.path()) else { continue };
                    if md.file_type().is_symlink() {
                        continue;
                    }
                    if md.is_dir() {
                        stack.push(e.path());
                    } else if md.is_file() {
                        let pth = e.path();
                        {
                            let mut g = p_clone.lock().unwrap();
                            g.processed += 1;
                            g.current = pth.to_string_lossy().to_string();
                        }
                        let mut it = crate::scan::make_item(&pth, &md, 0);
                        it.hash = crate::hashing::hash_file(&pth, HashType::Md5, None, &c_clone).unwrap_or_default();
                        files.push(it);
                        ctx.request_repaint();
                    }
                }
            }
        }
        let res_name = if !c_clone.load(Ordering::Relaxed) {
            let v = VirtualFolder {
                name: name.clone(),
                source: dir.to_string_lossy().to_string(),
                created: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
                files,
            };
            if let Ok(j) = serde_json::to_string(&v) {
                let _ = std::fs::write(out_dir.join(format!("{}.json", sanitize(&name))), j);
            }
            Some(name)
        } else {
            None
        };
        let mut g = p_clone.lock().unwrap();
        g.result_name = res_name;
        g.finished = true;
        ctx.request_repaint();
    });

    app.home.virtual_job = Some(VirtualJob { progress, cancel });
}

fn poll_virtual(app: &mut App) {
    let finished = app.home.virtual_job.as_ref().map(|j| j.progress.lock().unwrap().finished).unwrap_or(false);
    if !finished {
        return;
    }
    let job = app.home.virtual_job.take().unwrap();
    let res_name = job.progress.lock().unwrap().result_name.take();
    if let Some(name) = res_name {
        app.load_virtuals();
        app.home.virtual_sel = name;
    }
}
