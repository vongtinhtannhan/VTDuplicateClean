//! "Supernova" scan backdrop: the particle globe inside a spiral of 2,600 orbiting sparks,
//! with god rays, shockwaves, plasma arcs, meteors and a lens flare.

use crate::hologram::{self as base, glow, gradient, hash01, light, polar, project, ribbon, Scene};
use eframe::egui::{pos2, vec2, Color32, Mesh, Pos2, Shape};
use std::f32::consts::{PI, TAU};

/// Distance (0 inner edge, 1 outer) and angle of spark `i` of the spiral at `time`.
fn spiral(i: u32, time: f32) -> (f32, f32) {
    let u = hash01(i, 31).powf(1.6);
    let arm = (i % 4) as f32 * TAU / 4.0;
    let scatter = (hash01(i, 32) - 0.5) * (0.25 + 0.55 * u);
    // Inner sparks orbit faster, so the arms keep winding.
    (u, arm + u * 4.2 + scatter - time * (0.55 / (0.35 + u)))
}

pub(crate) fn paint(s: &Scene) {
    base::aurora(s);
    rays(s);
    base::floor(s);
    base::stars(s, 420);
    meteors(s);
    disk(s, false);
    shockwaves(s);
    base::waves(s);
    base::globe(s, 1900);
    disk(s, true);
    arcs(s);
    base::comets(s);
    base::ring(s);
    flare(s);
    base::core(s);
    base::cards(s);
    base::ticker(s);
}

/// Beams of light turning slowly out of the core.
fn rays(s: &Scene) {
    let Scene { painter, rect, t, stops, c, .. } = *s;
    let reach = rect.size().length() * 0.62;
    let mut mesh = Mesh::default();
    for i in 0..28u32 {
        let a = i as f32 / 28.0 * TAU + t * 0.12 * if i % 2 == 0 { 1.0 } else { -0.6 };
        let half = 0.012 + 0.045 * hash01(i, 41) * (0.6 + 0.4 * (t * 1.3 + i as f32).sin());
        let power = 0.10 + 0.20 * hash01(i, 42);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(c, light(gradient(&stops, i as f32 / 28.0 + t * 0.05), power));
        mesh.colored_vertex(polar(c, a - half, reach), Color32::TRANSPARENT);
        mesh.colored_vertex(polar(c, a + half, reach), Color32::TRANSPARENT);
        mesh.add_triangle(base, base + 1, base + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// The back or front half of the tilted spiral around the globe.
fn disk(s: &Scene, front: bool) {
    let Scene { painter, t, stops, c, r, .. } = *s;
    let mut mesh = Mesh::default();
    for i in 0..2600u32 {
        let (u, a) = spiral(i, t);
        let radius = 1.18 + u * 1.75;
        let lift = (hash01(i, 33) - 0.5) * 0.09 * (1.0 + u);
        let (at, z) = project([a.cos() * radius, lift, a.sin() * radius], 0.0, 0.34, c, r);
        if (z >= 0.0) != front {
            continue;
        }
        let tone = gradient(&stops, u * 0.9 + t * 0.07);
        let spark = if hash01(i, 34) > 0.985 { 2.6 } else { 1.0 };
        let depth = if front { 1.0 } else { 0.55 };
        glow(&mut mesh, at, (1.2 + 1.8 * (1.0 - u)) * spark, light(tone, (0.95 - 0.6 * u) * depth), 4);
    }
    painter.add(Shape::mesh(mesh));
}

/// Rings of light bursting out of the core.
fn shockwaves(s: &Scene) {
    let Scene { painter, rect, t, stops, live, c, r, .. } = *s;
    if !live {
        return;
    }
    let reach = rect.size().length() * 0.5;
    let mut mesh = Mesh::default();
    for k in 0..3 {
        let wave = (t * 0.42 + k as f32 / 3.0).fract();
        let radius = r * 1.1 + (reach - r) * wave * wave;
        let fade = (1.0 - wave) * (1.0 - wave);
        let tone = gradient(&stops, k as f32 / 3.0 + t * 0.03);
        let pts: Vec<Pos2> = (0..=120).map(|i| polar(c, i as f32 / 120.0 * TAU, radius)).collect();
        ribbon(&mut mesh, &pts, |_| (8.0 + 30.0 * wave, light(tone, 0.55 * fade)));
        ribbon(&mut mesh, &pts, |_| (2.0, light([255.0; 3], 0.5 * fade)));
    }
    painter.add(Shape::mesh(mesh));
}

/// Flickering plasma arcs from the globe out to the progress ring.
fn arcs(s: &Scene) {
    let Scene { painter, t, stops, live, c, r, .. } = *s;
    if !live {
        return;
    }
    let mut mesh = Mesh::default();
    let frame = (t * 7.0) as u32;
    for k in 0..6u32 {
        let seed = frame.wrapping_mul(131).wrapping_add(k);
        if hash01(seed, 51) > 0.6 {
            continue;
        }
        let from = hash01(seed, 52) * TAU;
        let turn = (hash01(seed, 53) - 0.5) * 1.3;
        let pts: Vec<Pos2> = (0..=30)
            .map(|i| {
                let p = i as f32 / 30.0;
                let wiggle = ((p * 17.0 + hash01(seed, 54) * TAU).sin() * 0.05 + (p * 41.0 + t * 9.0).sin() * 0.025) * (p * PI).sin();
                polar(c, from + turn * p + wiggle * 2.0, r * (0.95 + 0.62 * p + wiggle))
            })
            .collect();
        let tone = gradient(&stops, hash01(seed, 55));
        ribbon(&mut mesh, &pts, |p| (9.0, light(tone, 0.6 * (p * PI).sin())));
        ribbon(&mut mesh, &pts, |p| (1.8, light([255.0; 3], 0.9 * (p * PI).sin())));
    }
    painter.add(Shape::mesh(mesh));
}

/// Bright streaks crossing the whole window.
fn meteors(s: &Scene) {
    let Scene { painter, rect, t, stops, live, .. } = *s;
    if !live {
        return;
    }
    let dir = vec2(-0.86, 0.51);
    let mut mesh = Mesh::default();
    for i in 0..9u32 {
        let pace = 0.16 + 0.22 * hash01(i, 61);
        let life = (hash01(i, 62) + t * pace).fract();
        let start = pos2(rect.left() + rect.width() * (0.25 + 1.05 * hash01(i, 63)), rect.top() - 60.0);
        let head = start + dir * life * (rect.height() + 260.0) * 1.5;
        let tail = 90.0 + 130.0 * hash01(i, 64);
        let tone = gradient(&stops, hash01(i, 65));
        ribbon(&mut mesh, &[head - dir * tail, head - dir * tail * 0.5, head], |p| (1.0 + 3.0 * p, light(tone, p)));
        glow(&mut mesh, head, 9.0, light(tone, 0.8), 12);
        glow(&mut mesh, head, 3.0, light([255.0; 3], 1.0), 8);
    }
    painter.add(Shape::mesh(mesh));
}

/// A wide streak of glare through the core, swelling like a heartbeat.
fn flare(s: &Scene) {
    let Scene { painter, rect, t, stops, live, c, r, .. } = *s;
    let beat = if live { (t * 2.1).sin().max(0.0).powi(4) } else { 0.0 };
    let mut mesh = Mesh::default();
    let half = rect.width() * (0.36 + 0.14 * beat);
    let line: Vec<Pos2> = (0..=40).map(|i| c + vec2((i as f32 / 40.0 * 2.0 - 1.0) * half, 0.0)).collect();
    let tone = gradient(&stops, t * 0.1);
    ribbon(&mut mesh, &line, |p| (16.0 + 10.0 * beat, light(tone, (p * PI).sin().powi(3) * (0.30 + 0.35 * beat))));
    ribbon(&mut mesh, &line, |p| (2.2, light([255.0; 3], (p * PI).sin().powi(5) * (0.45 + 0.4 * beat))));
    glow(&mut mesh, c, r * (1.3 + 0.35 * beat), light(tone, 0.22 + 0.25 * beat), 40);
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_stays_in_the_disk_and_turns() {
        for i in 0..400 {
            let (u, a0) = spiral(i, 0.0);
            let (u1, a1) = spiral(i, 0.1);
            assert!((0.0..=1.0).contains(&u));
            assert_eq!(u, u1);
            assert!(a1 < a0);
        }
    }
}
