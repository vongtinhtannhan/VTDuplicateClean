//! Cosmic Observatory & Aurora Daylight color tokens, glass frames, and style helpers.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Stroke};

#[derive(Clone, Copy)]
pub struct Palette {
    pub app_bg: Color32,
    pub canvas_top: Color32,
    pub canvas_bot: Color32,
    pub nebula_a: Color32,
    pub nebula_b: Color32,
    pub content_bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub card: Color32,
    pub border: Color32,
    pub border_laser: Color32,
    pub tab: Color32,
    pub tab_selected: Color32,
    pub tab_border: Color32,
    pub text: Color32,
    pub text_light: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub removal: Color32,
    pub select: Color32,
    pub select_alt: Color32,
    pub alt_row: Color32,
    pub alt_group: Color32,
    pub heading_fg: Color32,
    pub line: Color32,
    pub glass_highlight: Color32,
    pub dark: bool,
}

impl Palette {
    pub fn card_alt_bg(&self) -> Color32 {
        if self.dark {
            Color32::from_rgba_unmultiplied(30, 41, 59, 175)
        } else {
            Color32::from_rgba_unmultiplied(226, 232, 240, 180)
        }
    }
}

/// Theme indices:
/// 0 = Cosmic Dark (Deep Space Observatory)
/// 1 = Aurora Light (Daylight Stratosphere)
/// 2 = Classic Blue (Traditional light style)
pub fn palette(theme: usize) -> Palette {
    match theme {
        // 1: Aurora Light (Daylight Stratosphere)
        1 => Palette {
            app_bg: Color32::from_rgb(0xE6, 0xEF, 0xFA),
            canvas_top: Color32::from_rgb(0xF1, 0xF6, 0xFD),
            canvas_bot: Color32::from_rgb(0xDA, 0xE7, 0xF8),
            nebula_a: Color32::from_rgba_unmultiplied(0x0E, 0xA5, 0xE9, 64),
            nebula_b: Color32::from_rgba_unmultiplied(0x8B, 0x5C, 0xF6, 54),
            content_bg: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 224),
            panel: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 240),
            panel_alt: Color32::from_rgba_unmultiplied(0xF0, 0xF6, 0xFE, 238),
            card: Color32::from_rgb(0xF0, 0xF7, 0xFF),
            border: Color32::from_rgba_unmultiplied(0x0F, 0x17, 0x2A, 38),
            border_laser: Color32::from_rgba_unmultiplied(0x02, 0x84, 0xC7, 165),
            tab: Color32::from_rgba_unmultiplied(0xF1, 0xF5, 0xF9, 210),
            tab_selected: Color32::from_rgb(0xE0, 0xF2, 0xFE),
            tab_border: Color32::from_rgb(0xBF, 0xDB, 0xFE),
            text: Color32::from_rgb(0x0F, 0x17, 0x2A),
            text_light: Color32::from_rgb(0x47, 0x55, 0x69),
            accent: Color32::from_rgb(0x02, 0x84, 0xC7),
            accent2: Color32::from_rgb(0x6D, 0x28, 0xD9),
            success: Color32::from_rgb(0x05, 0x96, 0x69),
            warning: Color32::from_rgb(0xD9, 0x77, 0x06),
            removal: Color32::from_rgb(0xDC, 0x26, 0x26),
            select: Color32::from_rgba_unmultiplied(0x0E, 0xA5, 0xE9, 44),
            select_alt: Color32::from_rgba_unmultiplied(0x02, 0x84, 0xC7, 72),
            alt_row: Color32::from_rgb(0xF8, 0xFA, 0xFD),
            alt_group: Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 30),
            heading_fg: Color32::WHITE,
            line: Color32::from_rgb(0xCB, 0xD5, 0xE1),
            glass_highlight: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 210),
            dark: false,
        },
        // 2: Classic Blue
        2 => Palette {
            app_bg: Color32::from_rgb(0x6C, 0xA0, 0xC3),
            canvas_top: Color32::from_rgb(0x5E, 0x94, 0xBA),
            canvas_bot: Color32::from_rgb(0x7B, 0xAF, 0xD2),
            nebula_a: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 16),
            nebula_b: Color32::from_rgba_unmultiplied(0x00, 0x8B, 0x8B, 18),
            content_bg: Color32::from_rgb(0xEF, 0xEF, 0xEF),
            panel: Color32::WHITE,
            panel_alt: Color32::from_rgb(0xF9, 0xF9, 0xF9),
            card: Color32::from_rgb(0xFC, 0xFC, 0xFC),
            border: Color32::from_rgb(0xD0, 0xD0, 0xD0),
            border_laser: Color32::from_rgb(0x46, 0x82, 0xB4),
            tab: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            tab_selected: Color32::from_rgb(0xFF, 0xFF, 0xBB),
            tab_border: Color32::from_rgb(0xC8, 0xD4, 0xDE),
            text: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            text_light: Color32::from_rgb(0x69, 0x69, 0x69),
            accent: Color32::from_rgb(0x46, 0x82, 0xB4),
            accent2: Color32::from_rgb(0x00, 0x8B, 0x8B),
            success: Color32::from_rgb(0x2E, 0x8B, 0x57),
            warning: Color32::from_rgb(0xD9, 0x77, 0x06),
            removal: Color32::from_rgb(0xCD, 0x5C, 0x5C),
            select: Color32::from_rgb(0xFF, 0xFF, 0xAA),
            select_alt: Color32::from_rgb(0xFF, 0xFF, 0x00),
            alt_row: Color32::from_rgb(0xF9, 0xF9, 0xF9),
            alt_group: Color32::from_rgb(0xAD, 0xD8, 0xE6),
            heading_fg: Color32::WHITE,
            line: Color32::from_rgb(0xC0, 0xC0, 0xC0),
            glass_highlight: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 180),
            dark: false,
        },
        // 0 (Default): Cosmic Dark (Deep Space Observatory)
        _ => Palette {
            app_bg: Color32::from_rgb(0x07, 0x0B, 0x18),
            canvas_top: Color32::from_rgb(0x06, 0x09, 0x13),
            canvas_bot: Color32::from_rgb(0x0D, 0x14, 0x2A),
            nebula_a: Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 28),
            nebula_b: Color32::from_rgba_unmultiplied(0xA8, 0x55, 0xF7, 26),
            content_bg: Color32::from_rgba_unmultiplied(0x0D, 0x14, 0x26, 224),
            panel: Color32::from_rgba_unmultiplied(0x11, 0x1A, 0x30, 226),
            panel_alt: Color32::from_rgba_unmultiplied(0x16, 0x21, 0x3B, 222),
            card: Color32::from_rgb(0x15, 0x1F, 0x38),
            border: Color32::from_rgba_unmultiplied(0x94, 0xA3, 0xB8, 42),
            border_laser: Color32::from_rgba_unmultiplied(0x22, 0xD3, 0xEE, 145),
            tab: Color32::from_rgba_unmultiplied(0x14, 0x1E, 0x36, 210),
            tab_selected: Color32::from_rgba_unmultiplied(0x16, 0x30, 0x4E, 240),
            tab_border: Color32::from_rgba_unmultiplied(0x38, 0xBD, 0xF8, 70),
            text: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            text_light: Color32::from_rgb(0x94, 0xA3, 0xB8),
            accent: Color32::from_rgb(0x22, 0xD3, 0xEE),
            accent2: Color32::from_rgb(0xA7, 0x8B, 0xFA),
            success: Color32::from_rgb(0x34, 0xD3, 0x99),
            warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
            removal: Color32::from_rgb(0xFB, 0x71, 0x85),
            select: Color32::from_rgba_unmultiplied(0x22, 0xD3, 0xEE, 50),
            select_alt: Color32::from_rgba_unmultiplied(0x81, 0x8C, 0xF8, 66),
            alt_row: Color32::from_rgba_unmultiplied(0x19, 0x25, 0x42, 200),
            alt_group: Color32::from_rgba_unmultiplied(0x63, 0x66, 0xF1, 32),
            heading_fg: Color32::WHITE,
            line: Color32::from_rgba_unmultiplied(0x94, 0xA3, 0xB8, 50),
            glass_highlight: Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 22),
            dark: true,
        },
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let try_load = |name: &str| std::fs::read(format!("{}\\Fonts\\{}", windir, name)).ok();
    if let Some(data) = try_load("segoeui.ttf").or_else(|| try_load("arial.ttf")) {
        fonts.font_data.insert("ui_regular".into(), egui::FontData::from_owned(data).into());
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "ui_regular".into());
    }
    let bold = try_load("seguisb.ttf").or_else(|| try_load("segoeuib.ttf")).or_else(|| try_load("arialbd.ttf"));
    let mut bold_list = vec![];
    if let Some(data) = bold {
        fonts.font_data.insert("ui_bold".into(), egui::FontData::from_owned(data).into());
        bold_list.push("ui_bold".to_string());
    }
    bold_list.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold_list);
    if let Some(data) = try_load("consola.ttf") {
        fonts.font_data.insert("consolas".into(), egui::FontData::from_owned(data).into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    ctx.set_fonts(fonts);
}

pub fn apply_style(ctx: &egui::Context, p: &Palette, zoom: f32) {
    ctx.set_zoom_factor(zoom);
    ctx.options_mut(|o| {
        o.theme_preference = if p.dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        };
    });
    let mut style = (*ctx.style_of(if p.dark { egui::Theme::Dark } else { egui::Theme::Light })).clone();
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border_laser);
    v.window_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = if p.dark { Color32::from_rgb(0x0A, 0x10, 0x20) } else { Color32::WHITE };
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.widgets.inactive.bg_fill = if p.dark { Color32::from_rgba_unmultiplied(0x1E, 0x29, 0x3B, 210) } else { Color32::from_rgb(0xF1, 0xF5, 0xF9) };
    v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);
    v.widgets.hovered.weak_bg_fill = if p.dark { Color32::from_rgba_unmultiplied(0x23, 0x37, 0x56, 235) } else { Color32::from_rgb(0xE0, 0xF2, 0xFE) };
    v.widgets.hovered.bg_fill = v.widgets.hovered.weak_bg_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);
    v.widgets.active.weak_bg_fill = if p.dark { Color32::from_rgba_unmultiplied(0x1E, 0x40, 0xAF, 170) } else { Color32::from_rgb(0xBA, 0xE6, 0xFD) };
    v.widgets.active.bg_stroke = Stroke::new(1.2, p.accent);
    v.widgets.active.corner_radius = CornerRadius::same(6);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    style.visuals = v;
    style.text_styles = [
        (egui::TextStyle::Small, FontId::proportional(11.5)),
        (egui::TextStyle::Body, FontId::proportional(13.0)),
        (egui::TextStyle::Button, FontId::proportional(13.0)),
        (egui::TextStyle::Heading, FontId::new(16.0, bold_family())),
        (egui::TextStyle::Monospace, FontId::monospace(12.0)),
    ]
    .into();
    style.spacing.item_spacing = vec2(7.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.interact_size.y = 24.0;
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style_of(egui::Theme::Dark, style);
}

pub fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(bold_family()).size(size)
}

/// Paint deep-space or aurora-daylight atmospheric background onto `rect`.
pub fn cosmic_background(painter: &egui::Painter, rect: Rect, p: &Palette, clock: f64, enabled: bool, reduced: bool) {
    // Vertical gradient mesh
    let mut mesh = egui::Mesh::default();
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), p.canvas_top);
    mesh.colored_vertex(rect.right_top(), p.canvas_top);
    mesh.colored_vertex(rect.right_bottom(), p.canvas_bot);
    mesh.colored_vertex(rect.left_bottom(), p.canvas_bot);
    mesh.add_triangle(idx, idx + 1, idx + 2);
    mesh.add_triangle(idx, idx + 2, idx + 3);
    painter.add(egui::Shape::mesh(mesh));

    if !enabled {
        return;
    }

    // Soft radial nebula blooms (two corners)
    let r_a = (rect.width().max(rect.height()) * 0.42).max(180.0);
    let c_a = pos2(rect.right() - rect.width() * 0.14, rect.top() + rect.height() * 0.12);
    let c_b = pos2(rect.left() + rect.width() * 0.16, rect.bottom() - rect.height() * 0.12);
    for step in [1.0f32, 0.65, 0.35] {
        let mul = (1.15 - step) * 0.45;
        painter.circle_filled(c_a, r_a * step, p.nebula_a.gamma_multiply(mul));
        painter.circle_filled(c_b, r_a * 0.9 * step, p.nebula_b.gamma_multiply(mul));
    }

    // Subtle astronomical coordinate grid
    let grid_step = 48.0;
    let grid_col = if p.dark {
        Color32::from_rgba_unmultiplied(148, 163, 184, 10)
    } else {
        Color32::from_rgba_unmultiplied(2, 132, 199, 20)
    };
    let mut x = rect.left() + grid_step;
    while x < rect.right() {
        painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, grid_col));
        x += grid_step;
    }
    let mut y = rect.top() + grid_step;
    while y < rect.bottom() {
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, grid_col));
        y += grid_step;
    }

    // Deterministic starfield (dark) or aurora prism motes (light)
    let count = if p.dark { 46u32 } else { 28u32 };
    for i in 0..count {
        let hx = ((i.wrapping_mul(73856093) ^ 0x9E3779B9) % 1000) as f32 / 1000.0;
        let hy = ((i.wrapping_mul(19349663) ^ 0x85EBCA6B) % 1000) as f32 / 1000.0;
        let pos = pos2(rect.left() + hx * rect.width(), rect.top() + hy * rect.height());
        let twinkle = if reduced {
            0.75
        } else {
            0.45 + 0.55 * ((clock as f32 * (0.7 + (i % 5) as f32 * 0.25) + i as f32).sin() * 0.5 + 0.5)
        };
        if p.dark {
            let base_col = if i % 4 == 0 {
                p.accent
            } else if i % 7 == 0 {
                p.accent2
            } else {
                Color32::WHITE
            };
            let rad = if i % 9 == 0 { 1.7 } else { 1.0 };
            painter.circle_filled(pos, rad, base_col.gamma_multiply(0.35 * twinkle));
        } else {
            let base_col = if i % 3 == 0 {
                p.accent
            } else if i % 5 == 0 {
                p.accent2
            } else {
                p.success
            };
            let rad = if i % 6 == 0 { 2.3 } else { 1.4 };
            painter.circle_filled(pos, rad, base_col.gamma_multiply(0.24 * twinkle));
        }
    }
}

/// Frosted cosmic glass panel.
pub fn panel_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

pub fn info_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel_alt)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
}

#[allow(dead_code)]
pub fn card_frame(p: &Palette, active: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(if active { p.tab_selected } else { p.panel_alt })
        .stroke(Stroke::new(if active { 1.3 } else { 1.0 }, if active { p.border_laser } else { p.border }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
}

/// Draw a subtle 1px glowing laser divider across available width.
pub fn laser_divider(ui: &mut egui::Ui, p: &Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 6.0), egui::Sense::hover());
    let y = r.center().y;
    let mid = r.center().x;
    ui.painter().line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, p.border));
    let glow_w = (w * 0.38).min(240.0);
    ui.painter().line_segment(
        [pos2(mid - glow_w * 0.5, y), pos2(mid + glow_w * 0.5, y)],
        Stroke::new(1.2, p.border_laser.gamma_multiply(0.65)),
    );
}

/// A compact pill badge (e.g. item counts, mode tag).
pub fn badge_pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32, border: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(fg).strong());
        });
}

/// Section header bar used inside mode/summary cards.
pub fn heading_bar(ui: &mut egui::Ui, p: &Palette, color: Color32, text: &str, icon: Option<crate::icons::Icon>) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 38.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(8), color.gamma_multiply(if p.dark { 0.30 } else { 0.92 }));
    ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, color.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    let mut x = rect.left() + 12.0;
    let fg = if p.dark { p.text } else { p.heading_fg };
    if let Some(ic) = icon {
        let r = egui::Rect::from_center_size(pos2(x + 10.0, rect.center().y), vec2(20.0, 20.0));
        crate::icons::paint(ui.painter(), ic, r, fg);
        x += 28.0;
    }
    ui.painter().text(
        pos2(x + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::new(16.0, bold_family()),
        fg,
    );
    resp
}

pub fn section_title(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(bold(text, 15.5).color(p.accent));
}

/// A button with an icon drawn cleanly in front of the label.
pub fn icon_button(ui: &mut egui::Ui, icon: crate::icons::Icon, text: &str, color: Color32, enabled: bool) -> egui::Response {
    let galley_text = format!("      {}", text);
    let btn = egui::Button::new(RichText::new(galley_text).size(13.5)).min_size(vec2(0.0, 32.0));
    let resp = ui.add_enabled(enabled, btn);
    let r = egui::Rect::from_center_size(pos2(resp.rect.left() + 18.0, resp.rect.center().y), vec2(17.0, 17.0));
    let c = if enabled { color } else { color.gamma_multiply(0.35) };
    crate::icons::paint(ui.painter(), icon, r, c);
    resp
}

pub fn small_icon_button(ui: &mut egui::Ui, icon: crate::icons::Icon, color: Color32, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), ui.visuals().widgets.hovered.weak_bg_fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, ui.visuals().widgets.hovered.bg_stroke.color), egui::StrokeKind::Inside);
    }
    crate::icons::paint(ui.painter(), icon, rect.shrink(5.0), color);
    resp.on_hover_text(tip)
}
