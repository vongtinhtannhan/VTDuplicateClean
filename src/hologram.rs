//! Backdrop behind the whole window while a scan runs: drifting aurora, a particle globe,
//! comet ribbons, a data wave floor, a gradient progress ring and glass read-outs.
//! Always dark, in both themes. Light is added (premultiplied alpha 0), so overlaps glow.

use crate::theme;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The effects the user can pick in Settings, by translation key; the index is stored.
pub const STYLES: [&str; 7] = ["effect hud", "effect globe", "effect nova", "effect matrix", "effect synthwave", "effect neural", "effect minimal"];

pub struct HoloSpec<'a> {
    /// Animation time; it stands still while the scan is paused.
    pub time: f64,
    pub progress: f32,
    pub paused: bool,
    pub reduced: bool,
    /// Large text in the core and the caption under it.
    pub value: &'a str,
    pub caption: &'a str,
    /// Read-out cards: top left, top right, bottom left, bottom right.
    pub readouts: [(String, String); 4],
    pub current: &'a str,
    /// Recent read speeds; they drive the wave around the globe.
    pub history: &'a [f32],
}

pub(crate) fn hash01(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Angle and distance (0 centre, 1 edge) of a star at `time`.
pub(crate) fn warp_star(i: u32, time: f32) -> (f32, f32) {
    let angle = hash01(i, 1) * TAU;
    let speed = 0.12 + 0.35 * hash01(i, 2);
    (angle, (hash01(i, 3) + time * speed).fract())
}

/// Point `i` of `n` spread evenly over the unit sphere.
fn sphere_point(i: u32, n: u32) -> [f32; 3] {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
    let ring = (1.0 - y * y).max(0.0).sqrt();
    let a = i as f32 * 2.399_963_2; // golden angle
    [ring * a.cos(), y, ring * a.sin()]
}

/// Colour at `k` (wrapping 0..1) around a closed three-stop gradient.
pub(crate) fn gradient(stops: &[[f32; 3]; 3], k: f32) -> [f32; 3] {
    let x = k.rem_euclid(1.0) * 3.0;
    let i = (x as usize).min(2);
    let (a, b, f) = (stops[i], stops[(i + 1) % 3], x - i as f32);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// An additive colour: it brightens what is underneath.
pub(crate) fn light(rgb: [f32; 3], power: f32) -> Color32 {
    let c = |v: f32| (v * power.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb_additive(c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

/// A soft round light, batched into `mesh`.
pub(crate) fn glow(mesh: &mut Mesh, at: Pos2, radius: f32, col: Color32, sides: u32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(at, col);
    for i in 0..sides {
        let a = i as f32 / sides as f32 * TAU;
        mesh.colored_vertex(at + vec2(a.cos(), a.sin()) * radius, Color32::TRANSPARENT);
    }
    for i in 0..sides {
        mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % sides);
    }
}

/// A ribbon along `pts` with soft edges; `style(k)` gives half width and colour at 0..1.
pub(crate) fn ribbon(mesh: &mut Mesh, pts: &[Pos2], style: impl Fn(f32) -> (f32, Color32)) {
    if pts.len() < 2 {
        return;
    }
    let base = mesh.vertices.len() as u32;
    for (i, &p) in pts.iter().enumerate() {
        let along = pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)];
        let normal = if along.length_sq() > 0.0 { along.normalized().rot90() } else { Vec2::ZERO };
        let (half, col) = style(i as f32 / (pts.len() - 1) as f32);
        mesh.colored_vertex(p + normal * half, Color32::TRANSPARENT);
        mesh.colored_vertex(p, col);
        mesh.colored_vertex(p - normal * half, Color32::TRANSPARENT);
    }
    for i in 0..pts.len() as u32 - 1 {
        let a = base + i * 3;
        for k in 0..2 {
            mesh.add_triangle(a + k, a + k + 1, a + k + 4);
            mesh.add_triangle(a + k, a + k + 4, a + k + 3);
        }
    }
}

pub(crate) fn polar(c: Pos2, angle: f32, r: f32) -> Pos2 {
    c + vec2(angle.cos(), angle.sin()) * r
}

/// Turn by `yaw` then `pitch` and project; returns the screen point and depth (-1 back, 1 front).
pub(crate) fn project(v: [f32; 3], yaw: f32, pitch: f32, c: Pos2, scale: f32) -> (Pos2, f32) {
    let (sy, cy) = yaw.sin_cos();
    let (x, z) = (v[0] * cy + v[2] * sy, -v[0] * sy + v[2] * cy);
    let (sp, cp) = pitch.sin_cos();
    let (y, z) = (v[1] * cp - z * sp, v[1] * sp + z * cp);
    let k = 3.2 / (3.2 - z);
    (pos2(c.x + x * scale * k, c.y - y * scale * k), z)
}

/// What every layer draws with.
#[derive(Clone, Copy)]
pub(crate) struct Scene<'a> {
    pub painter: &'a egui::Painter,
    pub rect: Rect,
    /// The area no panel covers: the core and the read-outs stay inside it.
    pub focus: Rect,
    pub spec: &'a HoloSpec<'a>,
    pub t: f32,
    pub stops: [[f32; 3]; 3],
    pub live: bool,
    pub c: Pos2,
    pub r: f32,
    pub ink: Color32,
    pub muted: Color32,
}

/// Paint the chosen effect over `rect`, keeping its content inside `focus`.
pub fn scan_hologram(painter: &egui::Painter, rect: Rect, focus: Rect, style: usize, spec: &HoloSpec<'_>) {
    let painter = painter.with_clip_rect(rect);
    if style == 0 {
        crate::holo_hud::paint(&painter, rect, focus, spec);
        return;
    }
    let stops = if spec.paused {
        [[255.0, 176.0, 32.0], [255.0, 96.0, 64.0], [255.0, 214.0, 110.0]]
    } else {
        [[34.0, 211.0, 238.0], [129.0, 92.0, 255.0], [244.0, 63.0, 180.0]]
    };
    let scene = Scene {
        painter: &painter,
        rect,
        focus,
        spec,
        t: spec.time as f32,
        stops,
        live: !spec.reduced && !spec.paused,
        c: focus.center() - vec2(0.0, 8.0),
        r: (focus.height() * 0.23).min(focus.width() * 0.29).clamp(60.0, 200.0),
        ink: Color32::from_rgb(0xF4, 0xF8, 0xFF),
        muted: Color32::from_rgb(0x8E, 0xA3, 0xC4),
    };
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x03, 0x05, 0x11));
    match style {
        3 => crate::holo_themes::matrix(&scene),
        4 => crate::holo_themes::synthwave(&scene),
        5 => crate::holo_themes::neural(&scene),
        6 => crate::holo_themes::minimal(&scene),
        1 => {
            aurora(&scene);
            floor(&scene);
            stars(&scene, 190);
            waves(&scene);
            globe(&scene, 1300);
            comets(&scene);
            ring(&scene);
            core(&scene);
            cards(&scene);
            ticker(&scene);
        }
        _ => crate::holo_nova::paint(&scene),
    }
}

pub(crate) fn aurora(s: &Scene) {
    let Scene { painter, rect, t, stops, c, r, .. } = *s;
    // 1. Aurora: a few very large lights drifting slowly.
    let mut aurora = Mesh::default();
    let span = rect.width().max(rect.height());
    for (i, (fx, fy, size, power)) in [(0.24, 0.20, 0.46, 0.22), (0.80, 0.28, 0.40, 0.20), (0.62, 0.90, 0.52, 0.18), (0.10, 0.82, 0.34, 0.16)].into_iter().enumerate() {
        let drift = vec2((t * 0.17 + i as f32 * 1.9).sin(), (t * 0.13 + i as f32 * 2.7).cos()) * span * 0.06;
        let at = pos2(rect.left() + rect.width() * fx, rect.top() + rect.height() * fy) + drift;
        glow(&mut aurora, at, span * size, light(gradient(&stops, i as f32 / 3.0), power), 40);
    }
    glow(&mut aurora, c, r * 2.7, light(gradient(&stops, t * 0.05), 0.30), 48);
    painter.add(Shape::mesh(aurora));
}

pub(crate) fn floor(s: &Scene) {
    let Scene { painter, rect, t, stops, c, r, .. } = *s;
    // 2. Data wave floor in perspective.
    let mut floor = Mesh::default();
    let horizon = c.y + r * 0.9;
    for row in 0..16 {
        let depth = (row as f32 + (t * 0.9).fract()) / 16.0;
        let near = depth * depth;
        for col in -26i32..=26 {
            let x = c.x + col as f32 * (10.0 + 62.0 * near);
            if x < rect.left() || x > rect.right() {
                continue;
            }
            let wave = (col as f32 * 0.42 + t * 1.8).sin() * (row as f32 * 0.55 - t * 1.2).cos();
            let y = horizon + (rect.bottom() - horizon) * near - wave * 20.0 * near;
            let tone = gradient(&stops, col as f32 / 52.0 + t * 0.04);
            glow(&mut floor, pos2(x, y), 1.4 + 4.2 * near, light(tone, (0.10 + 0.85 * near) * (0.55 + 0.45 * wave.abs())), 6);
        }
    }
    painter.add(Shape::mesh(floor));
}

pub(crate) fn stars(s: &Scene, count: u32) {
    let Scene { painter, rect, t, stops, live, c, r, .. } = *s;
    // 3. Fine particles streaming outwards.
    let mut stars = Mesh::default();
    let reach = rect.size().length() * 0.55;
    for i in 0..count {
        let (angle, d) = warp_star(i, t * 0.55);
        let far = r * 1.2 + d * d * reach;
        let tail = if live { 4.0 + 90.0 * d * d } else { 3.0 };
        let tone = gradient(&stops, hash01(i, 7));
        ribbon(&mut stars, &[polar(c, angle, far - tail), polar(c, angle, far)], |k| (0.8 + 1.6 * d, light(tone, k * (0.15 + 0.75 * d))));
    }
    painter.add(Shape::mesh(stars));
}

pub(crate) fn waves(s: &Scene) {
    let Scene { painter, spec, t, stops, c, r, .. } = *s;
    // 4. Smooth wave around the globe, shaped by the recent read speeds.
    let peak = spec.history.iter().copied().fold(0.0f32, f32::max).max(0.001);
    let level = spec.history.last().map_or(0.5, |v| v / peak);
    let mut waves = Mesh::default();
    for layer in 0..3 {
        let phase = layer as f32 * 2.1;
        let pts: Vec<Pos2> = (0..=180)
            .map(|i| {
                let a = i as f32 / 180.0 * TAU;
                let swell = (a * 5.0 + t * 2.1 + phase).sin() * 0.55 + (a * 9.0 - t * 1.4 + phase).sin() * 0.30 + (a * 3.0 + t * 0.9).sin() * 0.45;
                polar(c, a, r * (1.46 + 0.07 * layer as f32 + swell * (0.035 + 0.075 * level)))
            })
            .collect();
        ribbon(&mut waves, &pts, |k| (5.0, light(gradient(&stops, k + layer as f32 * 0.21 + t * 0.08), 0.62 - 0.15 * layer as f32)));
    }
    painter.add(Shape::mesh(waves));
}

pub(crate) fn globe(s: &Scene, count: u32) {
    let Scene { painter, t, stops, live, c, r, .. } = *s;
    // 5. Particle globe: points on a sphere, rippling.
    let mut globe = Mesh::default();
    let breathe = if live { 1.0 + 0.025 * (t * 2.4).sin() } else { 1.0 };
    for i in 0..count {
        let v = sphere_point(i, count);
        let ripple = (v[1] * 7.0 - t * 2.6).sin() * 0.5 + (v[0] * 5.0 + t * 1.7).sin() * 0.5;
        let swell = breathe * (1.0 + 0.085 * ripple.max(0.0));
        let (at, z) = project([v[0] * swell, v[1] * swell, v[2] * swell], t * 0.45, 0.42, c, r);
        let near = (z + 1.0) * 0.5;
        let tone = gradient(&stops, v[1] * 0.35 + 0.35 + t * 0.06);
        let spark = if hash01(i, 21) > 0.975 { 1.8 } else { 1.0 };
        glow(&mut globe, at, (1.3 + 2.6 * near) * spark, light(tone, (0.14 + 0.86 * near * near) * (0.75 + 0.25 * ripple.abs())), 6);
    }
    painter.add(Shape::mesh(globe));
}

pub(crate) fn comets(s: &Scene) {
    let Scene { painter, t, stops, c, r, .. } = *s;
    // 6. Comets on tilted orbits.
    let mut comets = Mesh::default();
    for (k, (pitch, turn, speed, radius)) in [(1.15, 0.3, 1.5, 1.30), (-0.75, 2.2, -1.15, 1.42), (0.35, 4.1, 0.9, 1.22)].into_iter().enumerate() {
        let head = t * speed + turn;
        let dir = f32::signum(speed);
        let pts: Vec<Pos2> = (0..=48)
            .map(|i| {
                let a = head - dir * (48 - i) as f32 * 0.055;
                project([a.cos(), 0.0, a.sin()], turn + t * 0.12, pitch, c, r * radius).0
            })
            .collect();
        let tone = gradient(&stops, k as f32 / 3.0);
        ribbon(&mut comets, &pts, |p| (1.0 + 5.0 * p, light(tone, p * p)));
        if let Some(&tip) = pts.last() {
            glow(&mut comets, tip, 16.0, light(tone, 0.85), 16);
            glow(&mut comets, tip, 4.0, light([255.0; 3], 1.0), 8);
        }
    }
    painter.add(Shape::mesh(comets));
}

pub(crate) fn ring(s: &Scene) {
    let Scene { painter, spec, t, stops, c, r, .. } = *s;
    // 7. Progress ring with a colour gradient.
    let ring = r * 1.20;
    let mut arc = Mesh::default();
    let circle: Vec<Pos2> = (0..=160).map(|i| polar(c, i as f32 / 160.0 * TAU, ring)).collect();
    ribbon(&mut arc, &circle, |_| (3.0, light([120.0, 140.0, 190.0], 0.28)));
    let done = spec.progress.clamp(0.0, 1.0);
    // Before the total is known a short arc circles instead.
    let (from, part) = if done > 0.0 { (-FRAC_PI_2, done) } else { (t * 2.2, 0.16) };
    let pts: Vec<Pos2> = (0..=140).map(|i| polar(c, from + i as f32 / 140.0 * part * TAU, ring)).collect();
    ribbon(&mut arc, &pts, |k| (14.0, light(gradient(&stops, k * part), 0.45)));
    ribbon(&mut arc, &pts, |k| (4.5, light(gradient(&stops, k * part), 1.0)));
    if let Some(&tip) = pts.last() {
        glow(&mut arc, tip, 24.0, light(gradient(&stops, part), 0.9), 20);
        glow(&mut arc, tip, 6.0, light([255.0; 3], 1.0), 12);
    }
    painter.add(Shape::mesh(arc));
}

pub(crate) fn core(s: &Scene) {
    let Scene { painter, spec, c, r, ink, muted, .. } = *s;
    // 8. Core value on a soft dark disc.
    let mut disc = Mesh::default();
    glow(&mut disc, c, r * 1.05, Color32::from_rgba_unmultiplied(3, 5, 17, 245), 40);
    painter.add(Shape::mesh(disc));
    let size = (r * if spec.value.len() > 5 { 0.38 } else { 0.52 }).clamp(22.0, 66.0);
    let big = FontId::new(size, theme::bold_family());
    painter.text(c - vec2(0.0, 6.0), Align2::CENTER_CENTER, spec.value, big, ink);
    painter.text(c + vec2(0.0, size * 0.62), Align2::CENTER_CENTER, spec.caption.to_uppercase(), FontId::proportional(11.5), muted);
}

pub(crate) fn cards(s: &Scene) {
    let Scene { painter, focus, spec, stops, ink, muted, .. } = *s;
    // 9. Glass read-out cards.
    let card = vec2((focus.width() * 0.5 - 10.0).min(196.0), 58.0);
    let corners = [
        focus.left_top() + vec2(4.0, 4.0),
        focus.right_top() + vec2(-4.0 - card.x, 4.0),
        focus.left_bottom() + vec2(4.0, -40.0 - card.y),
        focus.right_bottom() + vec2(-4.0 - card.x, -40.0 - card.y),
    ];
    for (i, (at, (label, value))) in corners.into_iter().zip(&spec.readouts).enumerate() {
        let body = Rect::from_min_size(at, card);
        painter.rect_filled(body, CornerRadius::same(12), Color32::from_rgba_unmultiplied(12, 18, 40, 190));
        painter.rect_stroke(body, CornerRadius::same(12), Stroke::new(1.0, Color32::from_rgba_unmultiplied(170, 190, 255, 38)), egui::StrokeKind::Inside);
        let mut edge = Mesh::default();
        let tone = gradient(&stops, i as f32 / 4.0);
        ribbon(&mut edge, &[at + vec2(14.0, 1.0), at + vec2(card.x - 14.0, 1.0)], |k| (3.0, light(tone, (k * std::f32::consts::PI).sin())));
        painter.add(Shape::mesh(edge));
        let inner = painter.with_clip_rect(body.shrink(6.0));
        inner.text(at + vec2(14.0, 10.0), Align2::LEFT_TOP, label.trim_end_matches(':').to_uppercase(), FontId::proportional(10.0), muted);
        inner.text(at + vec2(14.0, 26.0), Align2::LEFT_TOP, value, FontId::new(19.0, theme::bold_family()), ink);
    }
}

pub(crate) fn ticker(s: &Scene) {
    let Scene { painter, focus, spec, t, stops, live, ink, muted, .. } = *s;
    // 10. The file being read, with a pulsing dot.
    let ticker = Rect::from_min_max(pos2(focus.left() + 4.0, focus.bottom() - 30.0), pos2(focus.right() - 4.0, focus.bottom() - 4.0));
    painter.rect_filled(ticker, CornerRadius::same(13), Color32::from_rgba_unmultiplied(12, 18, 40, 200));
    let pulse = if live { 0.6 + 0.4 * (t * 5.0).sin() } else { 1.0 };
    let mut dot = Mesh::default();
    let at = ticker.left_center() + vec2(15.0, 0.0);
    glow(&mut dot, at, 10.0, light(stops[0], 0.7 * pulse), 16);
    painter.add(Shape::mesh(dot));
    painter.circle_filled(at, 3.0, ink);
    painter.with_clip_rect(ticker.shrink2(vec2(14.0, 0.0))).text(ticker.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, spec.current, FontId::monospace(11.0), muted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_has_a_translated_name() {
        for key in STYLES {
            assert_ne!(crate::i18n::tr("vi", key), key);
            assert_ne!(crate::i18n::tr("en", key), key);
        }
    }

    #[test]
    fn hash_is_stable_and_in_range() {
        for i in 0..500 {
            let v = hash01(i, 3);
            assert!((0.0..1.0).contains(&v), "{v}");
            assert_eq!(v, hash01(i, 3));
        }
        assert_ne!(hash01(1, 3), hash01(2, 3));
    }

    #[test]
    fn stars_fly_outwards_and_wrap() {
        for i in 0..64 {
            let (a0, d0) = warp_star(i, 0.0);
            let (a1, d1) = warp_star(i, 0.001);
            assert_eq!(a0, a1);
            assert!((0.0..1.0).contains(&d0));
            assert!(d1 > d0 || d0 > 0.99, "{i}: {d0} -> {d1}");
        }
    }

    #[test]
    fn globe_points_cover_the_unit_sphere() {
        let pts: Vec<[f32; 3]> = (0..400).map(|i| sphere_point(i, 400)).collect();
        for v in &pts {
            assert!((v.iter().map(|x| x * x).sum::<f32>().sqrt() - 1.0).abs() < 1e-4);
        }
        for axis in 0..3 {
            assert!((pts.iter().map(|v| v[axis]).sum::<f32>() / 400.0).abs() < 0.05);
        }
    }

    #[test]
    fn gradient_closes_on_itself_and_light_only_adds() {
        let stops = [[0.0, 0.0, 0.0], [90.0, 90.0, 90.0], [30.0, 30.0, 30.0]];
        assert_eq!(gradient(&stops, 0.0), stops[0]);
        assert_eq!(gradient(&stops, 1.0), stops[0]);
        assert!((gradient(&stops, 0.5)[0] - 60.0).abs() < 1e-3);
        assert_eq!(light([200.0, 100.0, 50.0], 0.5), Color32::from_rgb_additive(100, 50, 25));
    }
}
