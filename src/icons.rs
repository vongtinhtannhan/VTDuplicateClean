//! Crisp vector icons drawn with egui::Painter (cosmic observatory style).

use eframe::egui::{self, pos2, vec2, Color32, Painter, Pos2, Rect, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    Search,
    Folder,
    Play,
    Pause,
    Gear,
    Toolbox,
    Duplicate,
    Unique,
    FolderDup,
    Trash,
    Fingerprint,
    Camera,
    Music,
    Video,
    File,
    FileFilter,
    Help,
    Cancel,
    Check,
    Plus,
    Minus,
    Refresh,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Drive,
    Info,
    Warning,
    Save,
    Wand,
    Filter,
    Eye,
    Log,
    Lock,
    Hash,
    Text,
    Sun,
    Moon,
    Orbit,
    Sidebar,
    Network,
}

fn p(r: Rect, x: f32, y: f32) -> Pos2 {
    pos2(r.left() + r.width() * x, r.top() + r.height() * y)
}

fn poly(painter: &Painter, r: Rect, pts: &[(f32, f32)], s: Stroke, closed: bool) {
    let v: Vec<Pos2> = pts.iter().map(|(x, y)| p(r, *x, *y)).collect();
    if closed {
        painter.add(egui::Shape::closed_line(v, s));
    } else {
        painter.add(egui::Shape::line(v, s));
    }
}

pub fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let w = (rect.width() / 13.0).clamp(1.2, 2.4);
    let s = Stroke::new(w, color);
    let r = rect;
    match icon {
        Icon::Home => {
            poly(painter, r, &[(0.08, 0.5), (0.5, 0.1), (0.92, 0.5)], s, false);
            poly(painter, r, &[(0.2, 0.4), (0.2, 0.92), (0.8, 0.92), (0.8, 0.4)], s, false);
            poly(painter, r, &[(0.4, 0.92), (0.4, 0.64), (0.6, 0.64), (0.6, 0.92)], s, false);
        }
        Icon::Search => {
            painter.circle_stroke(p(r, 0.42, 0.4), r.width() * 0.3, s);
            painter.line_segment([p(r, 0.63, 0.62), p(r, 0.92, 0.92)], Stroke::new(w * 1.35, color));
        }
        Icon::Folder => {
            poly(painter, r, &[(0.05, 0.22), (0.38, 0.22), (0.46, 0.32), (0.95, 0.32), (0.95, 0.85), (0.05, 0.85)], s, true);
            painter.line_segment([p(r, 0.05, 0.42), p(r, 0.95, 0.42)], s);
        }
        Icon::FolderDup => {
            poly(painter, r, &[(0.2, 0.12), (0.45, 0.12), (0.52, 0.2), (0.95, 0.2), (0.95, 0.65)], s, false);
            poly(painter, r, &[(0.05, 0.32), (0.3, 0.32), (0.37, 0.4), (0.8, 0.4), (0.8, 0.88), (0.05, 0.88)], s, true);
        }
        Icon::Play => {
            poly(painter, r, &[(0.22, 0.12), (0.88, 0.5), (0.22, 0.88)], s, true);
        }
        Icon::Pause => {
            painter.line_segment([p(r, 0.35, 0.16), p(r, 0.35, 0.84)], Stroke::new(w * 1.5, color));
            painter.line_segment([p(r, 0.65, 0.16), p(r, 0.65, 0.84)], Stroke::new(w * 1.5, color));
        }
        Icon::Gear => {
            let c = r.center();
            let rad = r.width() * 0.29;
            painter.circle_stroke(c, rad, s);
            painter.circle_stroke(c, rad * 0.4, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * rad, c + d * (rad + r.width() * 0.15)], Stroke::new(w * 1.5, color));
            }
        }
        Icon::Toolbox => {
            poly(painter, r, &[(0.06, 0.32), (0.94, 0.32), (0.94, 0.88), (0.06, 0.88)], s, true);
            poly(painter, r, &[(0.36, 0.32), (0.36, 0.14), (0.64, 0.14), (0.64, 0.32)], s, false);
            painter.line_segment([p(r, 0.06, 0.55), p(r, 0.94, 0.55)], s);
            poly(painter, r, &[(0.42, 0.5), (0.58, 0.5), (0.58, 0.62), (0.42, 0.62)], s, true);
        }
        Icon::Duplicate => {
            poly(painter, r, &[(0.3, 0.08), (0.75, 0.08), (0.9, 0.22), (0.9, 0.72), (0.3, 0.72)], s, true);
            poly(painter, r, &[(0.1, 0.28), (0.1, 0.92), (0.66, 0.92)], s, false);
        }
        Icon::Unique | Icon::File => {
            poly(painter, r, &[(0.18, 0.06), (0.62, 0.06), (0.84, 0.28), (0.84, 0.94), (0.18, 0.94)], s, true);
            poly(painter, r, &[(0.62, 0.06), (0.62, 0.28), (0.84, 0.28)], s, false);
            if icon == Icon::Unique {
                painter.circle_filled(p(r, 0.5, 0.6), r.width() * 0.1, color);
            }
        }
        Icon::FileFilter => {
            poly(painter, r, &[(0.18, 0.06), (0.62, 0.06), (0.84, 0.28), (0.84, 0.94), (0.18, 0.94)], s, true);
            poly(painter, r, &[(0.32, 0.45), (0.7, 0.45), (0.55, 0.62), (0.55, 0.8), (0.47, 0.75), (0.47, 0.62)], s, true);
        }
        Icon::Trash => {
            poly(painter, r, &[(0.2, 0.25), (0.28, 0.92), (0.72, 0.92), (0.8, 0.25)], s, false);
            painter.line_segment([p(r, 0.1, 0.25), p(r, 0.9, 0.25)], s);
            poly(painter, r, &[(0.38, 0.25), (0.38, 0.1), (0.62, 0.1), (0.62, 0.25)], s, false);
            painter.line_segment([p(r, 0.42, 0.4), p(r, 0.42, 0.8)], s);
            painter.line_segment([p(r, 0.58, 0.4), p(r, 0.58, 0.8)], s);
        }
        Icon::Fingerprint => {
            let c = p(r, 0.5, 0.58);
            for k in 1..5 {
                let rad = r.width() * 0.1 * k as f32;
                let pts: Vec<Pos2> = (0..=16)
                    .map(|i| {
                        let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                        c + vec2(a.cos(), a.sin()) * rad
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, s));
                painter.line_segment([c + vec2(rad, 0.0), c + vec2(rad, r.height() * 0.3)], s);
            }
        }
        Icon::Camera => {
            poly(painter, r, &[(0.06, 0.3), (0.3, 0.3), (0.38, 0.18), (0.62, 0.18), (0.7, 0.3), (0.94, 0.3), (0.94, 0.85), (0.06, 0.85)], s, true);
            painter.circle_stroke(p(r, 0.5, 0.57), r.width() * 0.17, s);
        }
        Icon::Music => {
            poly(painter, r, &[(0.38, 0.75), (0.38, 0.15), (0.85, 0.08), (0.85, 0.68)], s, false);
            painter.circle_filled(p(r, 0.28, 0.78), r.width() * 0.11, color);
            painter.circle_filled(p(r, 0.75, 0.71), r.width() * 0.11, color);
        }
        Icon::Video => {
            poly(painter, r, &[(0.06, 0.25), (0.66, 0.25), (0.66, 0.78), (0.06, 0.78)], s, true);
            poly(painter, r, &[(0.66, 0.42), (0.94, 0.26), (0.94, 0.77), (0.66, 0.61)], s, true);
        }
        Icon::Help => {
            painter.circle_stroke(r.center(), r.width() * 0.42, s);
            painter.text(r.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(r.height() * 0.68), color);
        }
        Icon::Info => {
            painter.circle_stroke(r.center(), r.width() * 0.42, s);
            painter.text(r.center(), egui::Align2::CENTER_CENTER, "i", egui::FontId::proportional(r.height() * 0.64), color);
        }
        Icon::Warning => {
            poly(painter, r, &[(0.5, 0.08), (0.95, 0.9), (0.05, 0.9)], s, true);
            painter.text(p(r, 0.5, 0.6), egui::Align2::CENTER_CENTER, "!", egui::FontId::proportional(r.height() * 0.54), color);
        }
        Icon::Cancel => {
            painter.line_segment([p(r, 0.16, 0.16), p(r, 0.84, 0.84)], s);
            painter.line_segment([p(r, 0.84, 0.16), p(r, 0.16, 0.84)], s);
        }
        Icon::Check => {
            poly(painter, r, &[(0.12, 0.52), (0.4, 0.8), (0.9, 0.2)], Stroke::new(w * 1.3, color), false);
        }
        Icon::Plus => {
            painter.line_segment([p(r, 0.5, 0.12), p(r, 0.5, 0.88)], s);
            painter.line_segment([p(r, 0.12, 0.5), p(r, 0.88, 0.5)], s);
        }
        Icon::Minus => {
            painter.line_segment([p(r, 0.12, 0.5), p(r, 0.88, 0.5)], s);
        }
        Icon::Refresh => {
            let c = r.center();
            let rad = r.width() * 0.35;
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = -0.3 + i as f32 / 20.0 * 5.0;
                    c + vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            let end = *pts.last().unwrap();
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([end, end + vec2(r.width() * 0.2, -r.width() * 0.02)], s);
            painter.line_segment([end, end + vec2(0.0, -r.width() * 0.2)], s);
        }
        Icon::ArrowRight => {
            painter.line_segment([p(r, 0.1, 0.5), p(r, 0.88, 0.5)], s);
            poly(painter, r, &[(0.58, 0.2), (0.88, 0.5), (0.58, 0.8)], s, false);
        }
        Icon::ArrowUp => poly(painter, r, &[(0.15, 0.68), (0.5, 0.3), (0.85, 0.68)], s, false),
        Icon::ArrowDown => poly(painter, r, &[(0.15, 0.32), (0.5, 0.7), (0.85, 0.32)], s, false),
        Icon::Drive => {
            poly(painter, r, &[(0.06, 0.3), (0.94, 0.3), (0.94, 0.75), (0.06, 0.75)], s, true);
            painter.circle_filled(p(r, 0.8, 0.53), r.width() * 0.05, color);
            painter.line_segment([p(r, 0.15, 0.53), p(r, 0.55, 0.53)], s);
        }
        Icon::Save => {
            poly(painter, r, &[(0.1, 0.1), (0.75, 0.1), (0.9, 0.25), (0.9, 0.9), (0.1, 0.9)], s, true);
            poly(painter, r, &[(0.28, 0.1), (0.28, 0.35), (0.65, 0.35), (0.65, 0.1)], s, false);
            poly(painter, r, &[(0.25, 0.9), (0.25, 0.58), (0.75, 0.58), (0.75, 0.9)], s, false);
        }
        Icon::Wand => {
            painter.line_segment([p(r, 0.12, 0.88), p(r, 0.66, 0.34)], Stroke::new(w * 1.4, color));
            for (a, b) in [((0.72, 0.08), (0.72, 0.22)), ((0.86, 0.28), (0.98, 0.28)), ((0.82, 0.12), (0.92, 0.04)), ((0.62, 0.16), (0.56, 0.08))] {
                painter.line_segment([p(r, a.0, a.1), p(r, b.0, b.1)], s);
            }
        }
        Icon::Filter => {
            poly(painter, r, &[(0.08, 0.12), (0.92, 0.12), (0.58, 0.52), (0.58, 0.9), (0.42, 0.8), (0.42, 0.52)], s, true);
        }
        Icon::Eye => {
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let x = 0.06 + 0.88 * t;
                    let y = 0.5 - 0.28 * (t * std::f32::consts::PI).sin();
                    p(r, x, y)
                })
                .chain((0..=24).map(|i| {
                    let t = 1.0 - i as f32 / 24.0;
                    p(r, 0.06 + 0.88 * t, 0.5 + 0.28 * (t * std::f32::consts::PI).sin())
                }))
                .collect();
            painter.add(egui::Shape::closed_line(pts, s));
            painter.circle_filled(r.center(), r.width() * 0.12, color);
        }
        Icon::Log | Icon::Text => {
            poly(painter, r, &[(0.18, 0.06), (0.82, 0.06), (0.82, 0.94), (0.18, 0.94)], s, true);
            for y in [0.3, 0.5, 0.7] {
                painter.line_segment([p(r, 0.3, y), p(r, 0.7, y)], s);
            }
        }
        Icon::Lock => {
            poly(painter, r, &[(0.18, 0.45), (0.82, 0.45), (0.82, 0.92), (0.18, 0.92)], s, true);
            poly(painter, r, &[(0.32, 0.45), (0.32, 0.25), (0.42, 0.12), (0.58, 0.12), (0.68, 0.25), (0.68, 0.45)], s, false);
        }
        Icon::Hash => {
            painter.line_segment([p(r, 0.38, 0.1), p(r, 0.3, 0.9)], s);
            painter.line_segment([p(r, 0.7, 0.1), p(r, 0.62, 0.9)], s);
            painter.line_segment([p(r, 0.12, 0.35), p(r, 0.9, 0.35)], s);
            painter.line_segment([p(r, 0.1, 0.65), p(r, 0.88, 0.65)], s);
        }
        Icon::Sun => {
            let c = r.center();
            let rad = r.width() * 0.22;
            painter.circle_stroke(c, rad, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([c + d * (rad + r.width() * 0.08), c + d * (r.width() * 0.44)], s);
            }
        }
        Icon::Moon => {
            let pts: Vec<(f32, f32)> = vec![
                (0.62, 0.14), (0.44, 0.18), (0.28, 0.29), (0.20, 0.46),
                (0.22, 0.65), (0.33, 0.80), (0.51, 0.87), (0.70, 0.85),
                (0.84, 0.74), (0.66, 0.75), (0.50, 0.66), (0.43, 0.50),
                (0.46, 0.32), (0.56, 0.20),
            ];
            poly(painter, r, &pts, s, true);
        }
        Icon::Orbit => {
            let c = r.center();
            painter.circle_filled(c, r.width() * 0.13, color);
            painter.circle_stroke(c, r.width() * 0.38, s);
            painter.circle_filled(p(r, 0.82, 0.28), r.width() * 0.07, color);
        }
        Icon::Sidebar => {
            poly(painter, r, &[(0.1, 0.16), (0.9, 0.16), (0.9, 0.84), (0.1, 0.84)], s, true);
            painter.line_segment([p(r, 0.36, 0.16), p(r, 0.36, 0.84)], s);
        }
        Icon::Network => {
            poly(painter, r, &[(0.18, 0.14), (0.82, 0.14), (0.82, 0.44), (0.18, 0.44)], s, true);
            painter.circle_filled(p(r, 0.70, 0.29), r.width() * 0.045, color);
            painter.line_segment([p(r, 0.5, 0.44), p(r, 0.5, 0.72)], s);
            painter.line_segment([p(r, 0.14, 0.72), p(r, 0.86, 0.72)], s);
            painter.circle_filled(p(r, 0.5, 0.72), r.width() * 0.07, color);
        }
    }
}
