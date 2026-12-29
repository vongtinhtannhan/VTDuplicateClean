//! "Radar HUD" scan backdrop: behind the whole window while a scan runs: warp starfield, 3D core,
//! HUD rings, data falling into the core and live read-outs. Always dark, in both themes.

use crate::hologram::{hash01, polar, warp_star, HoloSpec};
use crate::motion::{project_3d, radial_glow_mesh, stroke_arc};
use crate::theme;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Distance of a data packet from the core after `t` (0..=1) of its fall.
fn packet_radius(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - t * t
}

/// A jagged path running outwards along `angle`, from radius `from` to `to`.
fn bolt(seed: u32, c: Pos2, angle: f32, from: f32, to: f32) -> Vec<Pos2> {
    const STEPS: u32 = 7;
    (0..=STEPS)
        .map(|i| {
            let k = i as f32 / STEPS as f32;
            let wobble = if i == 0 || i == STEPS { 0.0 } else { (hash01(seed, i) - 0.5) * 0.30 };
            polar(c, angle + wobble, from + (to - from) * k)
        })
        .collect()
}

/// Paint over `rect`; the core, read-outs and file ticker stay inside `focus`, the area no panel covers.
pub fn paint(painter: &egui::Painter, rect: Rect, focus: Rect, spec: &HoloSpec<'_>) {
    let painter = painter.with_clip_rect(rect);
    let t = spec.time as f32;
    let main = if spec.paused { Color32::from_rgb(0xF5, 0x9E, 0x0B) } else { Color32::from_rgb(0x22, 0xD3, 0xEE) };
    let second = Color32::from_rgb(0xA7, 0x8B, 0xFA);
    let text = Color32::from_rgb(0xE2, 0xF3, 0xFF);
    let c = focus.center() - vec2(0.0, 6.0);
    // Leaves room for the corner read-outs on narrow panels.
    let r = (focus.height() * 0.25).min(focus.width() * 0.27).clamp(56.0, 190.0);
    let live = !spec.reduced && !spec.paused;

    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x04, 0x09, 0x18));
    radial_glow_mesh(&painter, c, r * 2.6, main.gamma_multiply(0.22), second.gamma_multiply(0.10));

    // 1. Warp starfield: streaks grow as they leave the centre.
    let reach = rect.size().length() * 0.5;
    for i in 0..320 {
        let (angle, d) = warp_star(i, t * 0.8);
        let far = r * 0.7 + d * d * reach;
        let tail = if live { 2.0 + 60.0 * d * d } else { 1.5 };
        let col = if i % 4 == 0 { second } else if i % 3 == 0 { Color32::WHITE } else { main };
        painter.line_segment([polar(c, angle, far - tail), polar(c, angle, far)], Stroke::new(0.6 + 1.4 * d, col.gamma_multiply(0.15 + 0.75 * d)));
    }

    // Hexagon tunnel rushing at the viewer.
    for k in 0..10 {
        let z = (k as f32 / 10.0 + t * 0.22).fract();
        let size = r * 0.55 + z.powf(2.4) * reach;
        let turn = z * 0.9 + t * 0.08;
        let mut pts: Vec<Pos2> = (0..6).map(|s| polar(c, turn + s as f32 / 6.0 * TAU, size)).collect();
        pts.push(pts[0]);
        let col = if k % 2 == 0 { main } else { second };
        painter.add(egui::Shape::line(pts, Stroke::new(0.8 + 2.2 * z, col.gamma_multiply(0.34 * z))));
    }

    // Spectrum fed by the recent read speeds.
    let peak = spec.history.iter().copied().fold(0.0f32, f32::max).max(0.001);
    for i in 0..96u32 {
        let a = i as f32 / 96.0 * TAU - FRAC_PI_2;
        let sample = if spec.history.is_empty() { 0.5 } else { spec.history[i as usize % spec.history.len()] / peak };
        let beat = if live { 0.5 + 0.5 * (t * (3.0 + 5.0 * hash01(i, 8)) + hash01(i, 9) * TAU).sin() } else { 0.4 };
        let len = r * (0.04 + 0.30 * sample * beat);
        let col = if i % 6 == 0 { second } else { main };
        painter.line_segment([polar(c, a, r * 1.55), polar(c, a, r * 1.55 + len)], Stroke::new(2.4, col.gamma_multiply(0.30 + 0.55 * beat)));
    }

    // 2. Radar beam.
    let head = -FRAC_PI_2 + t * 1.7;
    let mut beam = egui::Mesh::default();
    for i in 0..=30u32 {
        let k = i as f32 / 30.0;
        let a = head - 1.35 * (1.0 - k);
        beam.colored_vertex(polar(c, a, r * 0.55), main.gamma_multiply(0.02 * k));
        beam.colored_vertex(polar(c, a, r * 1.32), main.gamma_multiply(0.30 * k * k));
        if i < 30 {
            let b = i * 2;
            beam.add_triangle(b, b + 1, b + 3);
            beam.add_triangle(b, b + 3, b + 2);
        }
    }
    painter.add(egui::Shape::mesh(beam));
    painter.line_segment([polar(c, head, r * 0.55), polar(c, head, r * 1.32)], Stroke::new(1.6, Color32::WHITE.gamma_multiply(0.8)));

    // 3. HUD rings turning against each other.
    for (radius, segments, fill, speed, width, col) in [
        (1.32, 3, 0.72, 0.35, 1.6, main),
        (1.17, 24, 0.45, -0.22, 3.0, second),
        (1.02, 2, 0.30, -0.95, 2.4, main),
        (0.62, 6, 0.60, 0.70, 1.2, second),
    ] {
        let step = TAU / segments as f32;
        for s in 0..segments {
            let start = t * speed + s as f32 * step;
            stroke_arc(&painter, c, r * radius, start, step * fill, Stroke::new(width, col.gamma_multiply(0.75)));
        }
    }
    for i in 0..90 {
        let a = i as f32 / 90.0 * TAU;
        let long = i % 9 == 0;
        painter.line_segment([polar(c, a, r * 1.40), polar(c, a, r * if long { 1.50 } else { 1.44 })], Stroke::new(1.0, main.gamma_multiply(if long { 0.7 } else { 0.28 })));
    }

    // 4. Progress arc with its glowing tip.
    let sweep = spec.progress.clamp(0.0, 1.0) * TAU;
    stroke_arc(&painter, c, r * 0.90, 0.0, TAU, Stroke::new(5.0, main.gamma_multiply(0.14)));
    stroke_arc(&painter, c, r * 0.90, -FRAC_PI_2, sweep, Stroke::new(13.0, main.gamma_multiply(0.20)));
    stroke_arc(&painter, c, r * 0.90, -FRAC_PI_2, sweep, Stroke::new(5.0, main));
    if sweep > 0.01 {
        let tip = polar(c, -FRAC_PI_2 + sweep, r * 0.90);
        radial_glow_mesh(&painter, tip, 15.0, Color32::WHITE.gamma_multiply(0.85), main.gamma_multiply(0.4));
    }

    // 5. Data packets spiralling into the core.
    for i in 0..36 {
        let fall = (hash01(i, 4) + t * (0.22 + 0.22 * hash01(i, 5))).fract();
        let start = hash01(i, 6) * TAU;
        let at = |f: f32| polar(c, start + f * 1.6, r * 0.55 + packet_radius(f) * r * 1.6);
        let col = if i % 3 == 0 { second } else { main };
        let glow = (fall * 4.0).min(1.0);
        painter.line_segment([at((fall - 0.06).max(0.0)), at(fall)], Stroke::new(1.6, col.gamma_multiply(0.6 * glow)));
        painter.rect_filled(Rect::from_center_size(at(fall), vec2(3.2, 3.2)), CornerRadius::ZERO, Color32::WHITE.gamma_multiply(0.85 * glow));
    }

    // 6. Rotating wireframe globe around the core.
    let (yaw, tilt) = (t * 0.6, 0.45);
    let point = |lat: f32, lon: f32| {
        let v = [lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin()];
        project_3d(v, yaw, tilt, 0.18, c, r * 0.58, 3.2)
    };
    let wire = |from: (Pos2, f32), to: (Pos2, f32)| {
        let front = (from.1 + to.1) >= 0.0;
        painter.line_segment([from.0, to.0], Stroke::new(if front { 1.1 } else { 0.7 }, main.gamma_multiply(if front { 0.55 } else { 0.14 })));
    };
    for ring in -2i32..=2 {
        let lat = ring as f32 * 0.5;
        for s in 0..36 {
            wire(point(lat, s as f32 / 36.0 * TAU), point(lat, (s + 1) as f32 / 36.0 * TAU));
        }
    }
    for meridian in 0..8 {
        let lon = meridian as f32 / 8.0 * TAU;
        for s in 0..18 {
            wire(point(-FRAC_PI_2 + s as f32 / 18.0 * FRAC_PI_2 * 2.0, lon), point(-FRAC_PI_2 + (s + 1) as f32 / 18.0 * FRAC_PI_2 * 2.0, lon));
        }
    }

    // 7. Pulses leaving the core.
    if !spec.reduced && !spec.paused {
        for k in 0..3 {
            let wave = (t * 0.55 + k as f32 / 3.0).fract();
            painter.circle_stroke(c, r * (0.55 + wave * 1.1), Stroke::new(1.5, main.gamma_multiply(0.45 * (1.0 - wave) * (1.0 - wave))));
        }
    }

    // Lightning jumping from the core, redrawn about ten times a second.
    if live {
        let frame = (t * 10.0) as u32;
        for k in 0..5u32 {
            let seed = frame.wrapping_mul(31).wrapping_add(k);
            if hash01(seed, 11) < 0.55 {
                let pts = bolt(seed, c, hash01(seed, 12) * TAU, r * 0.50, r * 1.32);
                painter.add(egui::Shape::line(pts.clone(), Stroke::new(6.0, main.gamma_multiply(0.22))));
                painter.add(egui::Shape::line(pts, Stroke::new(1.4, Color32::WHITE.gamma_multiply(0.85))));
            }
        }
    }

    // Columns of code streaming down both sides, decoration only.
    if focus.width() >= 720.0 {
        let (top, bottom) = (focus.top() + 62.0, focus.bottom() - 98.0);
        let rows = ((bottom - top) / 13.0).max(0.0) as u32;
        let scroll = (t * 9.0) as u32;
        for (side, x, align) in [(0u32, focus.left() + 18.0, Align2::LEFT_TOP), (1, focus.right() - 18.0, Align2::RIGHT_TOP)] {
            for row in 0..rows {
                let id = scroll.wrapping_add(row).wrapping_add(side * 977);
                let word = |salt: u32| (hash01(id, salt) * 65535.0) as u32;
                let line = format!("{:04X} {:04X} {:04X}", word(13), word(14), word(15));
                let fade = 1.0 - (row as f32 / rows.max(1) as f32 * 2.0 - 1.0).abs();
                painter.text(pos2(x, top + row as f32 * 13.0), align, line, FontId::monospace(10.0), main.gamma_multiply(0.08 + 0.38 * fade));
            }
        }
    }

    // 8. Core value.
    painter.circle_filled(c, r * 0.50, Color32::from_rgb(0x04, 0x09, 0x18).gamma_multiply(0.86));
    painter.circle_stroke(c, r * 0.50, Stroke::new(1.2, main.gamma_multiply(0.8)));
    let big = FontId::new((r * 0.38).clamp(18.0, 40.0), theme::bold_family());
    let at = c - vec2(0.0, 4.0);
    // Holographic colour fringes, with a jolt now and then.
    let jolt = if live && hash01((t * 8.0) as u32, 16) > 0.88 { 5.0 } else { 1.8 };
    painter.text(at - vec2(jolt, 0.0), Align2::CENTER_CENTER, spec.value, big.clone(), Color32::from_rgb(0xFF, 0x2E, 0x9A).gamma_multiply(0.55));
    painter.text(at + vec2(jolt, 0.0), Align2::CENTER_CENTER, spec.value, big.clone(), main.gamma_multiply(0.65));
    painter.text(at, Align2::CENTER_CENTER, spec.value, big, text);
    painter.text(c + vec2(0.0, r * 0.27), Align2::CENTER_CENTER, spec.caption, FontId::proportional(10.5), main);

    // 9. Corner read-outs and brackets.
    let pad = vec2(16.0, 14.0);
    let corners = [
        (focus.left_top() + pad, Align2::LEFT_TOP, 1.0, 1.0),
        (focus.right_top() + vec2(-pad.x, pad.y), Align2::RIGHT_TOP, -1.0, 1.0),
        (focus.left_bottom() + vec2(pad.x, -pad.y - 20.0), Align2::LEFT_BOTTOM, 1.0, -1.0),
        (focus.right_bottom() + vec2(-pad.x, -pad.y - 20.0), Align2::RIGHT_BOTTOM, -1.0, -1.0),
    ];
    for ((at, align, _, dy), (label, value)) in corners.into_iter().zip(&spec.readouts) {
        let (label_at, value_at) = if dy > 0.0 { (at, at + vec2(0.0, 15.0)) } else { (at - vec2(0.0, 21.0), at) };
        painter.text(label_at, align, label.trim_end_matches(':').to_uppercase(), FontId::proportional(10.0), main.gamma_multiply(0.85));
        painter.text(value_at, align, value, FontId::monospace(19.0), text);
    }
    for (corner, sx, sy) in [(focus.left_top(), 1.0, 1.0), (focus.right_top(), -1.0, 1.0), (focus.left_bottom(), 1.0, -1.0), (focus.right_bottom(), -1.0, -1.0)] {
        let at = corner + vec2(5.0 * sx, 5.0 * sy);
        painter.line_segment([at, at + vec2(20.0 * sx, 0.0)], Stroke::new(2.0, main));
        painter.line_segment([at, at + vec2(0.0, 20.0 * sy)], Stroke::new(2.0, main));
    }

    // 10. Scanline, CRT lines and the file being read.
    let mut y = rect.top() + 2.0;
    while y < rect.bottom() {
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, Color32::BLACK.gamma_multiply(0.16)));
        y += 4.0;
    }
    if !spec.reduced && !spec.paused {
        let ly = rect.top() + (t * 0.35).fract() * rect.height();
        for (offset, alpha) in [(0.0, 0.55), (-3.0, 0.22), (-7.0, 0.10), (-12.0, 0.05)] {
            painter.line_segment([pos2(rect.left(), ly + offset), pos2(rect.right(), ly + offset)], Stroke::new(2.0, main.gamma_multiply(alpha)));
        }
    }
    let ticker = Rect::from_min_max(pos2(focus.left() + 10.0, focus.bottom() - 24.0), pos2(focus.right() - 10.0, focus.bottom() - 6.0));
    painter.rect_filled(ticker, CornerRadius::same(4), main.gamma_multiply(0.10));
    let blink = if spec.reduced || (t * 2.4).fract() < 0.5 { "\u{25B6} " } else { "  " };
    painter.with_clip_rect(ticker.shrink2(vec2(6.0, 0.0))).text(ticker.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, format!("{blink}{}", spec.current), FontId::monospace(11.0), main);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bolts_join_the_core_to_the_ring() {
        let c = pos2(50.0, 50.0);
        let pts = bolt(7, c, 0.0, 10.0, 40.0);
        assert_eq!((pts[0], *pts.last().unwrap()), (pos2(60.0, 50.0), pos2(90.0, 50.0)));
        assert!(pts.windows(2).all(|w| w[1].distance(c) > w[0].distance(c)));
    }

    #[test]
    fn packets_fall_into_the_core() {
        assert!((packet_radius(0.0) - 1.0).abs() < 1e-5);
        assert!(packet_radius(1.0).abs() < 1e-5);
        assert!(packet_radius(0.5) > packet_radius(0.8));
    }
}
