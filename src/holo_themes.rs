//! Four more scan backdrops in different moods: digital rain, synthwave, neural network
//! and a calm minimal one. They share the ring, core, cards and ticker layers.

use crate::hologram::{self as base, glow, gradient, hash01, light, polar, ribbon, Scene};
use crate::theme;
use eframe::egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

/// The paused colours stay amber; otherwise a style brings its own.
fn tinted<'a>(s: &Scene<'a>, stops: [[f32; 3]; 3]) -> Scene<'a> {
    Scene { stops: if s.spec.paused { s.stops } else { stops }, ..*s }
}

fn overlay(s: &Scene) {
    base::cards(s);
    base::ticker(s);
}

/// Where a falling column's head is: it leaves the bottom, then starts again above the top.
fn rain_head(column: u32, time: f32, height: f32, tail: f32) -> f32 {
    let speed = 0.18 + 0.42 * hash01(column, 71);
    (hash01(column, 72) + time * speed).fract() * (height + tail)
}

/// Which character a cell shows: `k` cells behind a head that is in screen row `row`.
fn cell_id(column: u32, row: u32, k: u32) -> u32 {
    (column * 613).wrapping_add(row.wrapping_sub(k))
}

/// Digital rain.
pub(crate) fn matrix(s: &Scene) {
    let s = &tinted(s, [[40.0, 255.0, 130.0], [0.0, 190.0, 90.0], [170.0, 255.0, 190.0]]);
    let Scene { painter, rect, t, stops, c, r, .. } = *s;
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x00, 0x08, 0x04));
    const GLYPHS: &[u8] = b"0123456789ABCDEF#$%&*+=<>[]{}/\\";
    const STEP: f32 = 16.0;
    let columns = (rect.width() / STEP) as u32 + 1;
    let mut halos = Mesh::default();
    for col in 0..columns {
        let length = 8 + (hash01(col, 73) * 18.0) as u32;
        let head = rain_head(col, t, rect.height(), length as f32 * STEP);
        let x = rect.left() + col as f32 * STEP + 8.0;
        for k in 0..length {
            let y = rect.top() + head - k as f32 * STEP;
            if y < rect.top() - STEP || y > rect.bottom() {
                continue;
            }
            let id = cell_id(col, (head / STEP) as u32, k);
            let flicker = (t * 6.0) as u32 * u32::from(hash01(id, 74) > 0.86);
            let glyph = GLYPHS[(hash01(id.wrapping_add(flicker), 75) * GLYPHS.len() as f32) as usize % GLYPHS.len()] as char;
            let fade = 1.0 - k as f32 / length as f32;
            let colour = if k == 0 { light([220.0, 255.0, 230.0], 1.0) } else { light(gradient(&stops, hash01(col, 76) * 0.4), fade * fade * 0.85) };
            painter.text(pos2(x, y), Align2::CENTER_CENTER, glyph, FontId::monospace(13.0), colour);
            if k == 0 {
                glow(&mut halos, pos2(x, y), 13.0, light(stops[0], 0.45), 10);
            }
        }
    }
    glow(&mut halos, c, r * 2.2, light(stops[1], 0.22), 40);
    painter.add(Shape::mesh(halos));
    base::ring(s);
    base::core(s);
    overlay(s);
}

/// Screen height (0 horizon, 1 bottom) of grid row `row` of `rows` as the ground rolls in.
fn grid_depth(row: u32, rows: u32, time: f32) -> f32 {
    let k = (row as f32 + (time * 1.1).fract()) / rows as f32;
    k * k
}

/// Eighties neon sunset.
pub(crate) fn synthwave(s: &Scene) {
    let s = &tinted(s, [[255.0, 60.0, 172.0], [120.0, 60.0, 255.0], [40.0, 220.0, 255.0]]);
    let Scene { painter, rect, t, stops, c, r, spec, ink, .. } = *s;
    let horizon = c.y + r * 0.78;

    let mut sky = Mesh::default();
    let top = Color32::from_rgb(0x0B, 0x02, 0x24);
    let low = Color32::from_rgb(0x52, 0x0E, 0x5C);
    for (at, col) in [(rect.left_top(), top), (rect.right_top(), top), (pos2(rect.right(), horizon), low), (pos2(rect.left(), horizon), low)] {
        sky.colored_vertex(at, col);
    }
    sky.add_triangle(0, 1, 2);
    sky.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(sky));
    painter.rect_filled(Rect::from_min_max(pos2(rect.left(), horizon), rect.right_bottom()), CornerRadius::ZERO, Color32::from_rgb(0x08, 0x01, 0x18));

    let mut stars = Mesh::default();
    for i in 0..170u32 {
        let at = pos2(rect.left() + hash01(i, 81) * rect.width(), rect.top() + hash01(i, 82) * (horizon - rect.top()));
        let twinkle = 0.55 + 0.45 * (t * (1.0 + 3.0 * hash01(i, 83)) + i as f32).sin();
        glow(&mut stars, at, 1.2 + 2.0 * hash01(i, 84), light([220.0, 210.0, 255.0], twinkle), 6);
    }
    painter.add(Shape::mesh(stars));

    // The sun: horizontal slices, with widening gaps towards the horizon.
    let sun = r * 1.34;
    let mut halo = Mesh::default();
    glow(&mut halo, pos2(c.x, c.y), sun * 1.9, light([255.0, 70.0, 150.0], 0.34), 48);
    painter.add(Shape::mesh(halo));
    let mut y = c.y - sun;
    while y < horizon {
        let k = (y - (c.y - sun)) / (sun * 2.0);
        let gap = if k > 0.45 { (k - 0.45) * 14.0 + ((t * 1.5 + k * 30.0).sin() * 0.8) } else { 0.0 };
        let height = (8.0 - gap).max(2.0);
        let col = Color32::from_rgb(255, (222.0 - 190.0 * k).max(30.0) as u8, (70.0 + 130.0 * k) as u8);
        // A trapezoid per slice follows the circle without steps.
        let half = |at: f32| (sun * sun - (at - c.y) * (at - c.y)).max(0.0).sqrt();
        let end = (y + height).min(horizon);
        let corners = vec![pos2(c.x - half(y), y), pos2(c.x + half(y), y), pos2(c.x + half(end), end), pos2(c.x - half(end), end)];
        painter.add(Shape::convex_polygon(corners, col, Stroke::NONE));
        y += 8.0;
    }

    // Two ranges of mountains on the horizon.
    for (layer, tall, col) in [(1u32, 0.62, stops[1]), (2, 0.36, stops[0])] {
        let steps = 42u32;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let x = rect.left() + rect.width() * i as f32 / steps as f32;
                let away = ((x - c.x) / (r * 2.0)).abs().min(1.0);
                pos2(x, horizon - r * tall * hash01(i, 85 + layer) * away)
            })
            .collect();
        let mut fill = Mesh::default();
        for (i, &p) in pts.iter().enumerate() {
            fill.colored_vertex(p, Color32::from_rgb(0x12, 0x03, 0x2A));
            fill.colored_vertex(pos2(p.x, horizon), Color32::from_rgb(0x08, 0x01, 0x18));
            if i + 1 < pts.len() {
                let a = i as u32 * 2;
                fill.add_triangle(a, a + 1, a + 3);
                fill.add_triangle(a, a + 3, a + 2);
            }
        }
        painter.add(Shape::mesh(fill));
        let mut edge = Mesh::default();
        ribbon(&mut edge, &pts, |_| (3.5, light(col, 0.9)));
        painter.add(Shape::mesh(edge));
    }

    let mut grid = Mesh::default();
    let below = rect.bottom() - horizon;
    for row in 0..14 {
        let d = grid_depth(row, 14, t);
        let y = horizon + below * d;
        ribbon(&mut grid, &[pos2(rect.left(), y), pos2(rect.right(), y)], |_| (1.5 + 3.0 * d, light(stops[0], 0.25 + 0.75 * d)));
    }
    for i in -16i32..=16 {
        let from = pos2(c.x + i as f32 * 26.0, horizon);
        let to = pos2(c.x + i as f32 * 190.0, rect.bottom());
        ribbon(&mut grid, &[from, to], |k| (1.0 + 2.5 * k, light(stops[0], 0.2 + 0.7 * k)));
    }
    ribbon(&mut grid, &[pos2(rect.left(), horizon), pos2(rect.right(), horizon)], |_| (9.0, light(stops[2], 0.9)));
    painter.add(Shape::mesh(grid));

    base::ring(s);
    let size = (r * if spec.value.len() > 5 { 0.38 } else { 0.52 }).clamp(22.0, 66.0);
    let pill = Rect::from_center_size(c, vec2(r * 1.5, size * 2.1));
    painter.rect_filled(pill, CornerRadius::same(18), Color32::from_rgba_unmultiplied(18, 2, 34, 222));
    painter.rect_stroke(pill, CornerRadius::same(18), Stroke::new(1.5, light(stops[2], 1.0)), eframe::egui::StrokeKind::Inside);
    painter.text(c - vec2(0.0, size * 0.22), Align2::CENTER_CENTER, spec.value, FontId::new(size, theme::bold_family()), ink);
    painter.text(c + vec2(0.0, size * 0.62), Align2::CENTER_CENTER, spec.caption.to_uppercase(), FontId::proportional(11.5), ink);
    overlay(s);
}

/// Where node `i` of the network drifts at `time`; it stays inside `rect`.
fn node(i: u32, time: f32, rect: Rect) -> Pos2 {
    let sway = vec2(
        (time * (0.2 + 0.5 * hash01(i, 91)) + hash01(i, 92) * TAU).sin(),
        (time * (0.2 + 0.5 * hash01(i, 93)) + hash01(i, 94) * TAU).cos(),
    );
    let inner = rect.shrink(30.0);
    let home = pos2(inner.left() + hash01(i, 95) * inner.width(), inner.top() + hash01(i, 96) * inner.height());
    rect.clamp(home + sway * 26.0)
}

/// A living network with signals running along its links.
pub(crate) fn neural(s: &Scene) {
    let s = &tinted(s, [[0.0, 240.0, 200.0], [60.0, 130.0, 255.0], [180.0, 110.0, 255.0]]);
    let Scene { painter, rect, t, stops, live, c, r, .. } = *s;
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x02, 0x08, 0x12));
    let mut haze = Mesh::default();
    glow(&mut haze, c, r * 3.0, light(stops[1], 0.26), 48);
    painter.add(Shape::mesh(haze));

    const NODES: u32 = 150;
    let reach = (rect.width() * rect.height() / NODES as f32).sqrt() * 1.55;
    let pts: Vec<Pos2> = (0..NODES).map(|i| node(i, t, rect)).collect();
    let mut mesh = Mesh::default();
    for a in 0..pts.len() {
        for b in a + 1..pts.len() {
            let apart = pts[a].distance(pts[b]);
            if apart >= reach {
                continue;
            }
            let near = 1.0 - apart / reach;
            let tone = gradient(&stops, a as f32 / NODES as f32 + t * 0.03);
            ribbon(&mut mesh, &[pts[a], pts[b]], |_| (1.6, light(tone, 0.15 + 0.65 * near)));
            let seed = (a * 977 + b) as u32;
            if live && hash01(seed, 97) > 0.78 {
                let k = (hash01(seed, 98) + t * (0.35 + 0.7 * hash01(seed, 99))).fract();
                let at = pts[a] + (pts[b] - pts[a]) * k;
                glow(&mut mesh, at, 8.0, light(tone, 0.95), 8);
                glow(&mut mesh, at, 2.4, light([255.0; 3], 1.0), 6);
            }
        }
    }
    for (i, &p) in pts.iter().enumerate() {
        let tone = gradient(&stops, i as f32 / NODES as f32 + t * 0.03);
        let fire = (t * 1.7 + hash01(i as u32, 100) * TAU).sin().max(0.0).powi(8);
        glow(&mut mesh, p, 6.0 + 12.0 * fire, light(tone, 0.55 + 0.45 * fire), 10);
        glow(&mut mesh, p, 2.0, light([230.0, 255.0, 255.0], 0.9), 6);
    }
    // Spokes feeding the core.
    for i in 0..24u32 {
        let a = i as f32 / 24.0 * TAU + t * 0.15;
        let pts: Vec<Pos2> = (0..=12).map(|k| polar(c, a + (k as f32 / 12.0) * 0.35, r * (1.3 + 0.9 * (1.0 - k as f32 / 12.0)))).collect();
        ribbon(&mut mesh, &pts, |k| (2.5, light(gradient(&stops, i as f32 / 24.0), k * 0.8)));
    }
    painter.add(Shape::mesh(mesh));
    base::ring(s);
    base::core(s);
    overlay(s);
}

/// Quiet and light on the machine: two soft lights, a ring of dots and big numbers.
pub(crate) fn minimal(s: &Scene) {
    let s = &tinted(s, [[96.0, 165.0, 250.0], [52.0, 211.0, 153.0], [129.0, 140.0, 248.0]]);
    let Scene { painter, rect, t, stops, spec, c, r, ink, muted, .. } = *s;
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x08, 0x0B, 0x12));
    let mut soft = Mesh::default();
    let sway = Vec2::new((t * 0.25).sin(), (t * 0.2).cos()) * r * 0.45;
    glow(&mut soft, c + sway, r * 2.8, light(stops[0], 0.20), 48);
    glow(&mut soft, c - sway, r * 2.3, light(stops[1], 0.15), 48);
    painter.add(Shape::mesh(soft));

    let mut dots = Mesh::default();
    let done = spec.progress.clamp(0.0, 1.0);
    for i in 0..72u32 {
        let k = i as f32 / 72.0;
        let at = polar(c, k * TAU - PI / 2.0, r * 1.42);
        let wave = (((k - t * 0.35).rem_euclid(1.0)) * TAU).cos().max(0.0).powi(6);
        let power = if k <= done && done > 0.0 { 0.9 } else { 0.16 + 0.6 * wave };
        glow(&mut dots, at, 3.6 + 2.2 * wave, light(gradient(&stops, k), power), 10);
    }
    painter.add(Shape::mesh(dots));
    base::ring(s);
    let size = (r * if spec.value.len() > 5 { 0.42 } else { 0.62 }).clamp(24.0, 78.0);
    painter.text(c - vec2(0.0, 8.0), Align2::CENTER_CENTER, spec.value, FontId::proportional(size), ink);
    painter.text(c + vec2(0.0, size * 0.62), Align2::CENTER_CENTER, spec.caption, FontId::proportional(13.0), muted);
    overlay(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_above_the_top_still_get_a_character() {
        for column in 0..100 {
            assert_ne!(cell_id(column, 0, 5), cell_id(column, 0, 6));
        }
    }

    #[test]
    fn rain_falls_and_restarts() {
        for col in 0..100 {
            let a = rain_head(col, 0.0, 800.0, 200.0);
            let b = rain_head(col, 0.01, 800.0, 200.0);
            assert!((0.0..1000.0).contains(&a));
            assert!(b > a || a > 980.0, "{col}: {a} -> {b}");
        }
    }

    #[test]
    fn ground_rows_run_from_horizon_to_viewer() {
        let rows: Vec<f32> = (0..14).map(|i| grid_depth(i, 14, 0.4)).collect();
        assert!(rows.iter().all(|d| (0.0..=1.0).contains(d)));
        assert!(rows.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn network_nodes_stay_on_screen() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(900.0, 560.0));
        for i in 0..150 {
            for t in [0.0, 3.7, 91.0] {
                assert!(rect.contains(node(i, t, rect)));
            }
        }
    }
}
