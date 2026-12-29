//! Cosmic motion engine: easing, smooth interpolation, orbital scanner dial,
//! 5-stage pipeline stepper, donut chart, shimmer skeletons and drive bars.

use crate::icons::{self, Icon};
use crate::theme::{self, Palette};
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Default)]
pub struct MotionState {
    pub clock: f64,
    pub last_time: Option<f64>,
    pub smooth_progress: f32,
    /// Time of the scan hologram, which freezes while paused.
    pub scan_time: f64,
    pub nav_y: Option<f32>,
    pub transitioning: bool,
}

impl MotionState {
    /// Advance internal animation clock and return frame delta seconds.
    pub fn tick(&mut self, ctx: &egui::Context, reduced: bool) -> f32 {
        let now = ctx.input(|i| i.time);
        let dt = match self.last_time {
            Some(prev) if now >= prev => (now - prev).min(0.1) as f32,
            _ => 0.016,
        };
        self.last_time = Some(now);
        if !reduced {
            self.clock += dt as f64;
        }
        self.transitioning = false;
        dt
    }

    /// Smoothly interpolate `smooth_progress` toward `target` (0.0..=1.0).
    pub fn approach_progress(&mut self, target: f32, dt: f32, reduced: bool) -> f32 {
        let target = target.clamp(0.0, 1.0);
        if reduced || (self.smooth_progress - target).abs() < 0.002 {
            self.smooth_progress = target;
        } else {
            let alpha = 1.0 - (-10.0 * dt).exp();
            self.smooth_progress += (target - self.smooth_progress) * alpha;
            self.transitioning = true;
        }
        self.smooth_progress
    }

    /// Smoothly glide the active sidebar indicator vertically.
    pub fn approach_nav_y(&mut self, target_y: f32, dt: f32, reduced: bool) -> f32 {
        let cur = self.nav_y.unwrap_or(target_y);
        if reduced || (cur - target_y).abs() < 0.5 {
            self.nav_y = Some(target_y);
            target_y
        } else {
            let alpha = 1.0 - (-16.0 * dt).exp();
            let next = cur + (target_y - cur) * alpha;
            self.nav_y = Some(next);
            self.transitioning = true;
            next
        }
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Rotate a 3D point `(x, y, z)` by Y, X, Z Euler angles and project with perspective.
pub fn project_3d(v: [f32; 3], rot_y: f32, rot_x: f32, rot_z: f32, center: Pos2, scale: f32, persp: f32) -> (Pos2, f32) {
    let (sy, cy) = rot_y.sin_cos();
    let x1 = v[0] * cy + v[2] * sy;
    let z1 = -v[0] * sy + v[2] * cy;
    let y1 = v[1];

    let (sx, cx) = rot_x.sin_cos();
    let y2 = y1 * cx - z1 * sx;
    let z2 = y1 * sx + z1 * cx;
    let x2 = x1;

    let (sz, cz) = rot_z.sin_cos();
    let x3 = x2 * cz - y2 * sz;
    let y3 = x2 * sz + y2 * cz;
    let z3 = z2;

    let denom = (persp - z3).max(0.4);
    let k = persp / denom;
    (pos2(center.x + x3 * scale * k, center.y - y3 * scale * k), z3)
}

fn icosahedron_vertices() -> [[f32; 3]; 12] {
    let phi = std::f32::consts::GOLDEN_RATIO;
    let inv = 1.0 / (1.0 + phi * phi).sqrt();
    let a = inv;
    let b = phi * inv;
    [
        [-a, b, 0.0],
        [a, b, 0.0],
        [-a, -b, 0.0],
        [a, -b, 0.0],
        [0.0, -a, b],
        [0.0, a, b],
        [0.0, -a, -b],
        [0.0, a, -b],
        [b, 0.0, -a],
        [b, 0.0, a],
        [-b, 0.0, -a],
        [-b, 0.0, a],
    ]
}

const ICO_EDGES: [(usize, usize); 30] = [
    (0, 1), (0, 5), (0, 7), (0, 10), (0, 11),
    (1, 5), (1, 7), (1, 8), (1, 9),
    (2, 3), (2, 4), (2, 6), (2, 10), (2, 11),
    (3, 4), (3, 6), (3, 8), (3, 9),
    (4, 5), (4, 9), (4, 11),
    (5, 9), (5, 11),
    (6, 7), (6, 8), (6, 10),
    (7, 8), (7, 10),
    (8, 9), (10, 11),
];

/// Smooth radial volumetric bloom via GPU-interpolated triangle mesh.
pub fn radial_glow_mesh(painter: &egui::Painter, center: Pos2, radius: f32, core_col: Color32, mid_col: Color32) {
    if radius <= 1.0 {
        return;
    }
    let segs = 32usize;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, core_col);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let d = vec2(a.cos(), a.sin());
        mesh.colored_vertex(center + d * (radius * 0.46), mid_col);
    }
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let d = vec2(a.cos(), a.sin());
        mesh.colored_vertex(center + d * radius, Color32::TRANSPARENT);
    }
    let mid_base = 1u32;
    let out_base = (1 + segs) as u32;
    for i in 0..segs as u32 {
        let next = (i + 1) % segs as u32;
        mesh.add_triangle(0, mid_base + i, mid_base + next);
        mesh.add_triangle(mid_base + i, out_base + i, out_base + next);
        mesh.add_triangle(mid_base + i, out_base + next, mid_base + next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub struct RadarSweepSpec {
    pub inner_r: f32,
    pub outer_r: f32,
    pub head_angle: f32,
    pub sweep_width: f32,
    pub col: Color32,
    pub dark: bool,
}

/// Volumetric radar beam cone trailing behind `head_angle`.
pub fn radar_sweep_mesh(painter: &egui::Painter, center: Pos2, spec: RadarSweepSpec) {
    let RadarSweepSpec { inner_r, outer_r, head_angle, sweep_width, col, dark } = spec;
    let steps = 22usize;
    let mut mesh = egui::Mesh::default();
    let in_mul = if dark { 0.08 } else { 0.16 };
    let out_mul = if dark { 0.36 } else { 0.54 };
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = head_angle - sweep_width * (1.0 - t);
        let dir = vec2(a.cos(), a.sin());
        let alpha_curve = t * t;
        let c_in = col.gamma_multiply(in_mul * alpha_curve);
        let c_out = col.gamma_multiply(out_mul * alpha_curve);
        mesh.colored_vertex(center + dir * inner_r, c_in);
        mesh.colored_vertex(center + dir * outer_r, c_out);
    }
    for i in 0..steps as u32 {
        let b = i * 2;
        mesh.add_triangle(b, b + 1, b + 3);
        mesh.add_triangle(b, b + 3, b + 2);
    }
    painter.add(egui::Shape::mesh(mesh));

    // Crisp laser ray leading edge
    let hdir = vec2(head_angle.cos(), head_angle.sin());
    painter.line_segment(
        [center + hdir * inner_r, center + hdir * outer_r],
        Stroke::new(if dark { 2.0 } else { 2.5 }, col.gamma_multiply(0.95)),
    );
    painter.line_segment(
        [center + hdir * (inner_r + (outer_r - inner_r) * 0.4), center + hdir * outer_r],
        Stroke::new(1.0, Color32::WHITE.gamma_multiply(if dark { 0.85 } else { 0.90 })),
    );
}

/// Draw a circular arc using line segments.
pub fn stroke_arc(painter: &egui::Painter, center: Pos2, radius: f32, start_angle: f32, sweep: f32, stroke: Stroke) {
    if sweep.abs() < 0.001 || radius <= 0.5 {
        return;
    }
    let steps = ((sweep.abs() * radius / 3.0).ceil() as usize).clamp(4, 96);
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start_angle + sweep * (i as f32 / steps as f32);
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::line(pts, stroke));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DialStatus {
    Idle,
    Active,
    Paused,
    Complete,
    EmptyResult,
}

pub struct DialSpec<'a> {
    pub clock: f64,
    pub progress: f32,
    pub status: DialStatus,
    pub center_label: &'a str,
    pub sub_label: &'a str,
    pub mode_icon: Icon,
    pub reduced: bool,
}

struct OrbitRingSpec {
    scale: f32,
    tilt_x: f32,
    tilt_z: f32,
    spin: f32,
    col: Color32,
    draw_front: bool,
    draw_photon: bool,
    accent_col: Color32,
    dark: bool,
}

fn paint_3d_orbit_ring(painter: &egui::Painter, center: Pos2, spec: OrbitRingSpec) {
    let OrbitRingSpec { scale, tilt_x, tilt_z, spin, col, draw_front, draw_photon, accent_col, dark } = spec;
    let steps = 48usize;
    let mut prev: Option<(Pos2, f32)> = None;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * TAU;
        let v = [a.cos(), 0.0, a.sin()];
        let (pt, z) = project_3d(v, spin, tilt_x, tilt_z, center, scale, 3.2);
        if let Some((p0, z0)) = prev {
            let z_mid = (z + z0) * 0.5;
            let is_front = z_mid >= 0.0;
            if is_front == draw_front {
                let depth_w = if is_front { if dark { 1.8 } else { 2.2 } } else if dark { 1.0 } else { 1.3 };
                let depth_alpha = if is_front { if dark { 0.85 } else { 0.96 } } else if dark { 0.24 } else { 0.42 };
                painter.line_segment([p0, pt], Stroke::new(depth_w, col.gamma_multiply(depth_alpha)));
            }
        }
        prev = Some((pt, z));
    }

    if draw_photon {
        for trail in (0..=5).rev() {
            let a = spin * 1.4 - trail as f32 * 0.14;
            let v = [a.cos(), 0.0, a.sin()];
            let (pt, z) = project_3d(v, spin, tilt_x, tilt_z, center, scale, 3.2);
            if (z >= 0.0) == draw_front {
                let fade = 1.0 - (trail as f32 / 6.0);
                let depth_mul = if z >= 0.0 { 1.15 } else { 0.50 };
                if trail == 0 {
                    if dark {
                        painter.circle_filled(pt, 5.8 * depth_mul, accent_col.gamma_multiply(0.32 * depth_mul));
                        painter.circle_filled(pt, 2.8 * depth_mul, Color32::WHITE.gamma_multiply(0.9 * depth_mul));
                    } else {
                        painter.circle_filled(pt, 6.6 * depth_mul, col.gamma_multiply(0.40 * depth_mul));
                        painter.circle_filled(pt, 3.4 * depth_mul, col.gamma_multiply(0.95));
                        painter.circle_filled(pt, 1.4 * depth_mul, Color32::WHITE.gamma_multiply(0.95));
                    }
                } else {
                    let tail_col = if dark { accent_col } else { col };
                    let tail_alpha = if dark { 0.55 } else { 0.78 };
                    painter.circle_filled(pt, if dark { 2.2 } else { 2.7 } * fade * depth_mul, tail_col.gamma_multiply(tail_alpha * fade * depth_mul));
                }
            }
        }
    }
}

struct PolyhedronSpec {
    scale: f32,
    yaw: f32,
    pitch: f32,
    roll: f32,
    edge_col: Color32,
    node_col: Color32,
    front_pass: bool,
    dark: bool,
}

fn paint_3d_polyhedron(painter: &egui::Painter, center: Pos2, spec: PolyhedronSpec) {
    let PolyhedronSpec { scale, yaw, pitch, roll, edge_col, node_col, front_pass, dark } = spec;
    let verts = icosahedron_vertices();
    let proj: [(Pos2, f32); 12] = std::array::from_fn(|i| project_3d(verts[i], yaw, pitch, roll, center, scale, 3.0));
    for &(u, v) in &ICO_EDGES {
        let (p0, z0) = proj[u];
        let (p1, z1) = proj[v];
        let z_mid = (z0 + z1) * 0.5;
        if (z_mid >= 0.0) == front_pass {
            let t = ((z_mid + 1.0) * 0.5).clamp(0.0, 1.0);
            let alpha = if front_pass {
                if dark { 0.40 + 0.52 * t } else { 0.58 + 0.42 * t }
            } else if dark {
                0.10 + 0.14 * t
            } else {
                0.24 + 0.22 * t
            };
            let width = if front_pass {
                if dark { 1.1 + 0.9 * t } else { 1.4 + 1.0 * t }
            } else if dark {
                0.8
            } else {
                1.05
            };
            painter.line_segment([p0, p1], Stroke::new(width, edge_col.gamma_multiply(alpha)));
        }
    }
    if front_pass {
        for &(pt, z) in &proj {
            if z >= 0.05 {
                let glow_r = 2.8 + z * 1.9;
                if dark {
                    painter.circle_filled(pt, glow_r, node_col.gamma_multiply(0.32));
                    painter.circle_filled(pt, 1.4 + z * 0.7, Color32::WHITE.gamma_multiply(0.88));
                } else {
                    painter.circle_filled(pt, glow_r * 1.15, node_col.gamma_multiply(0.42));
                    painter.circle_filled(pt, 2.0 + z * 0.8, edge_col.gamma_multiply(0.95));
                    painter.circle_filled(pt, 0.9 + z * 0.3, Color32::WHITE.gamma_multiply(0.92));
                }
            }
        }
    }
}

/// Draw the cosmic 3D Holographic Orbital Scanner Dial with volumetric lighting.
pub fn orbital_dial(ui: &mut egui::Ui, p: &Palette, spec: DialSpec<'_>) {
    let DialSpec { clock, progress, status, center_label, sub_label, mode_icon, reduced } = spec;
    let size = 168.0;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let c = rect.center();
    let painter = ui.painter();
    let t = clock as f32;
    let dark = p.dark;

    let (ring_col, sec_col) = match status {
        DialStatus::Idle => (p.accent, p.accent2),
        DialStatus::Active => (p.accent, p.accent2),
        DialStatus::Paused => (p.warning, p.accent2),
        DialStatus::Complete => (p.success, p.accent),
        DialStatus::EmptyResult => (p.accent2, p.accent),
    };

    // 1. Volumetric atmospheric bloom backdrop + recessed radar dish
    let breathe = if reduced { 1.0 } else { 0.94 + 0.06 * (t * 2.2).sin() };
    let core_alpha = match status {
        DialStatus::Active => if dark { 0.34 } else { 0.50 },
        DialStatus::Complete => if dark { 0.30 } else { 0.44 },
        DialStatus::Paused => if dark { 0.24 } else { 0.38 },
        DialStatus::Idle | DialStatus::EmptyResult => if dark { 0.20 } else { 0.36 },
    };
    radial_glow_mesh(
        painter,
        c,
        if dark { 82.0 } else { 86.0 } * breathe,
        ring_col.gamma_multiply(core_alpha),
        sec_col.gamma_multiply(core_alpha * if dark { 0.45 } else { 0.62 }),
    );
    if dark {
        painter.circle_filled(c, 58.0, p.card.gamma_multiply(0.88));
    } else {
        // Frosted sky-sapphire instrument cavity for crisp light-mode depth
        painter.circle_filled(c + vec2(0.0, 2.0), 60.0, Color32::from_rgba_unmultiplied(15, 23, 42, 22));
        let dish_col = Color32::from_rgb(0xE6, 0xF1, 0xFE);
        painter.circle_filled(c, 58.5, dish_col);
        radial_glow_mesh(painter, c, 57.0, ring_col.gamma_multiply(0.24), sec_col.gamma_multiply(0.14));
        painter.circle_stroke(c, 58.5, Stroke::new(1.4, ring_col.gamma_multiply(0.45)));
    }

    // Expanding sonar shockwaves during active scanning (and subtle pulse when idle)
    if !reduced {
        if status == DialStatus::Active {
            for phase_off in [0.0f32, 0.5] {
                let wave = (t * 0.62 + phase_off) % 1.0;
                let wr = 42.0 + 40.0 * ease_out_cubic(wave);
                let wa = (1.0 - wave).powi(2) * if dark { 0.55 } else { 0.78 };
                let wc = if phase_off == 0.0 { ring_col } else { sec_col };
                painter.circle_stroke(c, wr, Stroke::new(if dark { 1.6 } else { 2.0 }, wc.gamma_multiply(wa)));
            }
        } else if status == DialStatus::Idle {
            let wave = (t * 0.28) % 1.0;
            let wr = 54.0 + 24.0 * ease_out_cubic(wave);
            let wa = (1.0 - wave).powi(2) * if dark { 0.22 } else { 0.36 };
            painter.circle_stroke(c, wr, Stroke::new(1.4, ring_col.gamma_multiply(wa)));
        }
    }

    // 2. Back half of 3D gyroscope orbital rings & back 3D geodesic core
    let speed = match status {
        DialStatus::Active => 1.0,
        DialStatus::Complete => 0.42,
        DialStatus::Paused => 0.0,
        DialStatus::Idle | DialStatus::EmptyResult => 0.28,
    };
    let anim = if reduced { 0.35 } else { t * speed };
    let yaw = anim * 0.85;
    let pitch = 0.42 + (anim * 0.45).sin() * 0.28;
    let roll = (anim * 0.3).cos() * 0.18;

    paint_3d_orbit_ring(painter, c, OrbitRingSpec { scale: 67.0, tilt_x: 1.02, tilt_z: 0.36, spin: anim * 0.9, col: ring_col, draw_front: false, draw_photon: status == DialStatus::Active, accent_col: Color32::WHITE, dark });
    paint_3d_orbit_ring(painter, c, OrbitRingSpec { scale: 62.0, tilt_x: -0.94, tilt_z: -0.44, spin: -anim * 0.72, col: sec_col, draw_front: false, draw_photon: status != DialStatus::Paused, accent_col: ring_col, dark });
    paint_3d_polyhedron(painter, c, PolyhedronSpec { scale: 44.0, yaw, pitch, roll, edge_col: ring_col, node_col: sec_col, front_pass: false, dark });

    // 3. Volumetric rotating radar light cone when scanning (or gentle idle sweep)
    let sweep_head = if status == DialStatus::Active && !reduced {
        -FRAC_PI_2 + t * 2.15
    } else if status == DialStatus::Idle && !reduced {
        -FRAC_PI_2 + t * 0.52
    } else {
        -FRAC_PI_2 + progress * TAU
    };
    if matches!(status, DialStatus::Active | DialStatus::Idle) {
        let intensity = if status == DialStatus::Active {
            ring_col
        } else {
            ring_col.gamma_multiply(if dark { 0.45 } else { 0.70 })
        };
        radar_sweep_mesh(painter, c, RadarSweepSpec { inner_r: 24.0, outer_r: 62.0, head_angle: sweep_head, sweep_width: 0.98, col: intensity, dark });
    }

    // 4. Outer calibration ticks (48 precision ticks with dynamic sweep illumination)
    let outer_r = 74.0;
    let base_tick_col = if dark { p.border } else { p.text_light.gamma_multiply(0.42) };
    for i in 0..48 {
        let a = -FRAC_PI_2 + (i as f32 / 48.0) * TAU;
        let major = i % 4 == 0;
        let ang_dist = ((a - sweep_head).rem_euclid(TAU)).min(TAU - (a - sweep_head).rem_euclid(TAU));
        let sweep_lit = if matches!(status, DialStatus::Active | DialStatus::Idle) && !reduced {
            let max_w = if status == DialStatus::Active { 0.90 } else { 0.65 };
            let boost = if status == DialStatus::Active { 1.0 } else { 0.65 };
            ((1.0 - (ang_dist / max_w)).clamp(0.0, 1.0)) * boost
        } else {
            0.0
        };
        let r0 = outer_r - if major { 6.5 } else { 3.2 };
        let r1 = outer_r + sweep_lit * 1.8;
        let tick_col = if (i as f32 / 48.0) <= progress && status != DialStatus::Idle {
            ring_col.gamma_multiply(0.95)
        } else if sweep_lit > 0.05 {
            ring_col.gamma_multiply(0.40 + 0.60 * sweep_lit)
        } else {
            base_tick_col
        };
        let d = vec2(a.cos(), a.sin());
        painter.line_segment([c + d * r0, c + d * r1], Stroke::new(if major { 1.8 } else { 1.05 }, tick_col));
    }

    // 5. Track ring + glowing progress arc + comet tip flare
    let track_r = 60.0;
    let track_col = if dark { p.border } else { ring_col.gamma_multiply(0.20) };
    painter.circle_stroke(c, track_r, Stroke::new(4.8, track_col));

    let sweep = match status {
        DialStatus::Idle => TAU * 0.28,
        DialStatus::Complete | DialStatus::EmptyResult => TAU,
        DialStatus::Active | DialStatus::Paused => (progress.clamp(0.02, 1.0)) * TAU,
    };
    let start_a = if status == DialStatus::Idle && !reduced {
        -FRAC_PI_2 + (t * 0.42)
    } else {
        -FRAC_PI_2
    };
    // Outer soft bloom under active arc
    stroke_arc(painter, c, track_r, start_a, sweep, Stroke::new(10.5, ring_col.gamma_multiply(if dark { 0.22 } else { 0.30 })));
    stroke_arc(painter, c, track_r, start_a, sweep, Stroke::new(4.8, ring_col));

    if matches!(status, DialStatus::Active | DialStatus::Paused | DialStatus::Idle) {
        let tip_a = start_a + sweep;
        let tip = c + vec2(tip_a.cos(), tip_a.sin()) * track_r;
        if dark {
            radial_glow_mesh(painter, tip, 12.0, Color32::WHITE.gamma_multiply(0.75), ring_col.gamma_multiply(0.35));
            painter.circle_filled(tip, 3.2, Color32::WHITE);
        } else {
            radial_glow_mesh(painter, tip, 14.0, ring_col.gamma_multiply(0.65), sec_col.gamma_multiply(0.25));
            painter.circle_filled(tip, 4.0, ring_col);
            painter.circle_filled(tip, 1.8, Color32::WHITE);
        }
    }

    // 6. Front half of 3D geodesic polyhedron & front 3D gyroscopic rings
    paint_3d_polyhedron(painter, c, PolyhedronSpec { scale: 44.0, yaw, pitch, roll, edge_col: ring_col, node_col: sec_col, front_pass: true, dark });
    paint_3d_orbit_ring(painter, c, OrbitRingSpec { scale: 67.0, tilt_x: 1.02, tilt_z: 0.36, spin: anim * 0.9, col: ring_col, draw_front: true, draw_photon: status == DialStatus::Active, accent_col: Color32::WHITE, dark });
    paint_3d_orbit_ring(painter, c, OrbitRingSpec { scale: 62.0, tilt_x: -0.94, tilt_z: -0.44, spin: -anim * 0.72, col: sec_col, draw_front: true, draw_photon: status != DialStatus::Paused, accent_col: ring_col, dark });

    // 7. Frosted center lens for sharp text legibility over 3D geometry
    let pulse = if status == DialStatus::Active && !reduced {
        0.95 + 0.05 * (t * 3.2).sin()
    } else {
        1.0
    };
    let lens_r = 36.0 * pulse;
    painter.circle_filled(c + vec2(0.0, 2.0), lens_r + 1.0, Color32::BLACK.gamma_multiply(if dark { 0.25 } else { 0.12 }));
    let lens_fill = if dark { p.card.gamma_multiply(0.84) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 240) };
    painter.circle_filled(c, lens_r, lens_fill);
    painter.circle_stroke(c, lens_r, Stroke::new(if dark { 1.1 } else { 1.4 }, ring_col.gamma_multiply(if dark { 0.55 } else { 0.75 })));

    if status == DialStatus::Idle {
        let ic_rect = Rect::from_center_size(c - vec2(0.0, 9.0), vec2(21.0, 21.0));
        icons::paint(painter, mode_icon, ic_rect, ring_col);
        painter.text(c + vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, center_label, FontId::new(9.8, theme::bold_family()), p.text);
    } else {
        painter.text(c - vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, center_label, FontId::new(19.0, theme::bold_family()), p.text);
        painter.text(c + vec2(0.0, 15.0), egui::Align2::CENTER_CENTER, sub_label, FontId::proportional(11.0), p.text_light);
    }
}

/// Draw a subtle 3D perspective coordinate floor + volumetric laser beam sweep inside a card/panel rect.
pub fn paint_3d_scan_stage(painter: &egui::Painter, rect: Rect, p: &Palette, clock: f64, active: bool, col: Color32, reduced: bool) {
    let clip_painter = painter.with_clip_rect(rect);
    let h = rect.height().min(130.0);
    let top_y = rect.bottom() - h * 0.44;
    let bot_y = rect.bottom();
    let cx = rect.center().x;
    let t = clock as f32;
    let dark = p.dark;

    // Luminous backdrop wash so light-mode stage feels atmospheric rather than flat white
    if !dark {
        let mut wash = egui::Mesh::default();
        let tl = Color32::from_rgba_unmultiplied(224, 242, 254, if active { 145 } else { 115 });
        let tr = Color32::from_rgba_unmultiplied(237, 233, 254, if active { 125 } else { 95 });
        let br = Color32::from_rgba_unmultiplied(219, 234, 254, if active { 165 } else { 130 });
        let bl = Color32::from_rgba_unmultiplied(240, 249, 255, if active { 140 } else { 105 });
        wash.colored_vertex(rect.left_top(), tl);
        wash.colored_vertex(rect.right_top(), tr);
        wash.colored_vertex(rect.right_bottom(), br);
        wash.colored_vertex(rect.left_bottom(), bl);
        wash.add_triangle(0, 1, 2);
        wash.add_triangle(0, 2, 3);
        clip_painter.add(egui::Shape::mesh(wash));
    }

    // Horizon glow strip
    let horizon_alpha = if dark {
        if active { 0.16 } else { 0.08 }
    } else if active {
        0.30
    } else {
        0.18
    };
    clip_painter.line_segment(
        [pos2(rect.left() + 12.0, top_y), pos2(rect.right() - 12.0, top_y)],
        Stroke::new(1.0, col.gamma_multiply(horizon_alpha)),
    );

    // 3D perspective radial grid lines fanning from horizon center
    let cols = 10i32;
    let rad_alpha_base = if dark {
        if active { 0.22 } else { 0.10 }
    } else if active {
        0.36
    } else {
        0.22
    };
    for i in -cols..=cols {
        let u = i as f32 / cols as f32;
        let x0 = cx + u * rect.width() * 0.22;
        let x1 = cx + u * rect.width() * 0.85;
        let alpha = (1.0 - u.abs() * 0.65) * rad_alpha_base;
        clip_painter.line_segment([pos2(x0, top_y), pos2(x1, bot_y)], Stroke::new(if dark { 1.0 } else { 1.15 }, col.gamma_multiply(alpha)));
    }

    // Moving horizontal depth scanlines (slow gentle drift even when idle)
    let scroll = if reduced {
        0.0
    } else if active {
        (t * 0.75) % 1.0
    } else {
        (t * 0.12) % 1.0
    };
    let h_alpha_base = if dark {
        if active { 0.26 } else { 0.12 }
    } else if active {
        0.42
    } else {
        0.24
    };
    for row in 0..5 {
        let linear = ((row as f32 + scroll) / 5.0).clamp(0.0, 1.0);
        let depth = linear * linear; // perspective compression near horizon
        let y = top_y + (bot_y - top_y) * depth;
        let half_w = rect.width() * (0.24 + 0.38 * depth);
        let alpha = (0.12 + 0.88 * linear) * h_alpha_base;
        clip_painter.line_segment([pos2(cx - half_w, y), pos2(cx + half_w, y)], Stroke::new(if dark { 1.0 } else { 1.15 }, col.gamma_multiply(alpha)));
    }

    // Floating aurora data motes inside stage
    if !reduced {
        for i in 0..12u32 {
            let hx = ((i.wrapping_mul(2654435761) ^ 0x517cc1b7) % 1000) as f32 / 1000.0;
            let hy_base = ((i.wrapping_mul(1597334677) ^ 0x9e3779b9) % 1000) as f32 / 1000.0;
            let drift = if active { (t * 0.18 + hy_base) % 1.0 } else { hy_base };
            let px = rect.left() + 18.0 + hx * (rect.width() - 36.0).max(1.0);
            let py = rect.bottom() - 12.0 - drift * (rect.height() - 24.0).max(1.0);
            let twinkle = 0.45 + 0.55 * ((t * (1.2 + (i % 4) as f32 * 0.3) + i as f32).sin() * 0.5 + 0.5);
            let mc = if i % 2 == 0 { col } else { p.accent2 };
            let ma = if dark { 0.32 } else { 0.46 } * twinkle * if active { 1.0 } else { 0.65 };
            clip_painter.circle_filled(pos2(px, py), if i % 3 == 0 { 2.2 } else { 1.5 }, mc.gamma_multiply(ma));
        }
    }

    // Sweeping horizontal laser scan ribbon when scanning
    if active {
        let sweep_t = if reduced { 0.5 } else { (t * 0.55).sin() * 0.5 + 0.5 };
        let ly = rect.top() + 8.0 + (rect.height() - 16.0).max(1.0) * sweep_t;
        let mut mesh = egui::Mesh::default();
        let band = 16.0;
        let a_edge = Color32::TRANSPARENT;
        let a_core = col.gamma_multiply(if dark { 0.18 } else { 0.30 });
        mesh.colored_vertex(pos2(rect.left(), ly - band), a_edge);
        mesh.colored_vertex(pos2(rect.right(), ly - band), a_edge);
        mesh.colored_vertex(pos2(rect.left(), ly), a_core);
        mesh.colored_vertex(pos2(rect.right(), ly), a_core);
        mesh.colored_vertex(pos2(rect.left(), ly + band), a_edge);
        mesh.colored_vertex(pos2(rect.right(), ly + band), a_edge);
        mesh.add_triangle(0, 1, 3);
        mesh.add_triangle(0, 3, 2);
        mesh.add_triangle(2, 3, 5);
        mesh.add_triangle(2, 5, 4);
        clip_painter.add(egui::Shape::mesh(mesh));
        clip_painter.line_segment(
            [pos2(rect.left() + 6.0, ly), pos2(rect.right() - 6.0, ly)],
            Stroke::new(if dark { 1.2 } else { 1.8 }, col.gamma_multiply(if dark { 0.65 } else { 0.85 })),
        );
    }

    // All 4 Corner HUD calibration ticks
    let c_len = 11.0;
    let hud_col = if dark {
        p.border_laser.gamma_multiply(if active { 0.85 } else { 0.45 })
    } else {
        col.gamma_multiply(if active { 0.85 } else { 0.58 })
    };
    let hud_w = if dark { 1.4 } else { 1.6 };
    clip_painter.line_segment([rect.left_top() + vec2(4.0, 4.0), rect.left_top() + vec2(4.0 + c_len, 4.0)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.left_top() + vec2(4.0, 4.0), rect.left_top() + vec2(4.0, 4.0 + c_len)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.right_top() + vec2(-4.0, 4.0), rect.right_top() + vec2(-4.0 - c_len, 4.0)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.right_top() + vec2(-4.0, 4.0), rect.right_top() + vec2(-4.0, 4.0 + c_len)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.left_bottom() + vec2(4.0, -4.0), rect.left_bottom() + vec2(4.0 + c_len, -4.0)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.left_bottom() + vec2(4.0, -4.0), rect.left_bottom() + vec2(4.0, -4.0 - c_len)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.right_bottom() + vec2(-4.0, -4.0), rect.right_bottom() + vec2(-4.0 - c_len, -4.0)], Stroke::new(hud_w, hud_col));
    clip_painter.line_segment([rect.right_bottom() + vec2(-4.0, -4.0), rect.right_bottom() + vec2(-4.0, -4.0 - c_len)], Stroke::new(hud_w, hud_col));
}

/// Draw a 5-stage horizontal pipeline stepper for scan phases with animated energy pulses.
pub fn pipeline_stepper(ui: &mut egui::Ui, p: &Palette, stages: &[&str], active_idx: usize, finished: bool, clock: f64, reduced: bool) {
    let n = stages.len().max(1);
    let w = ui.available_width();
    let h = 46.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), egui::Sense::hover());
    let painter = ui.painter();
    let step_w = rect.width() / n as f32;
    let cy = rect.top() + 15.0;
    let t = clock as f32;
    let dark = p.dark;
    let idle_line_col = if dark { p.border } else { p.text_light.gamma_multiply(0.35) };

    for (i, stage_name) in stages.iter().enumerate().take(n) {
        let cx = rect.left() + step_w * (i as f32 + 0.5);
        if i + 1 < n {
            let nx = rect.left() + step_w * (i as f32 + 1.5);
            let done_link = finished || i < active_idx;
            let active_link = !finished && i + 1 == active_idx;
            let lcol = if done_link { p.success } else { idle_line_col };
            painter.line_segment([pos2(cx + 10.0, cy), pos2(nx - 10.0, cy)], Stroke::new(if dark { 2.0 } else { 2.3 }, lcol));
            if (done_link || active_link) && !finished && !reduced {
                let pkt = (t * 1.35 + i as f32 * 0.25) % 1.0;
                let px = (cx + 10.0) + ((nx - 10.0) - (cx + 10.0)) * pkt;
                painter.circle_filled(pos2(px, cy), 4.8, p.accent.gamma_multiply(if dark { 0.35 } else { 0.50 }));
                painter.circle_filled(pos2(px, cy), 2.4, p.accent2);
                painter.circle_filled(pos2(px, cy), 1.2, Color32::WHITE);
            }
        }

        let is_done = finished || i < active_idx;
        let is_cur = !finished && i == active_idx;
        let node = pos2(cx, cy);
        if is_done {
            painter.circle_filled(node, 11.5, p.success.gamma_multiply(if dark { 0.18 } else { 0.26 }));
            painter.circle_filled(node, 9.0, p.success);
            icons::paint(painter, Icon::Check, Rect::from_center_size(node, vec2(11.0, 11.0)), Color32::WHITE);
        } else if is_cur {
            let pulse = if reduced { 1.0 } else { 1.0 + 0.28 * ((t * 4.2).sin() * 0.5 + 0.5) };
            radial_glow_mesh(painter, node, 17.5 * pulse, p.accent.gamma_multiply(if dark { 0.45 } else { 0.62 }), p.accent2.gamma_multiply(if dark { 0.18 } else { 0.28 }));
            painter.circle_filled(node, 8.5, p.accent);
            painter.circle_filled(node, 3.2, Color32::WHITE);
        } else {
            painter.circle_filled(node, 8.0, p.card);
            painter.circle_stroke(node, 8.0, Stroke::new(1.5, idle_line_col));
        }

        let tcol = if is_cur { p.text } else if is_done { p.success } else { p.text_light };
        let galley = painter.layout_no_wrap((*stage_name).to_string(), FontId::proportional(11.0), tcol);
        let tx = (cx - galley.size().x * 0.5).clamp(rect.left(), rect.right() - galley.size().x);
        painter.galley(pos2(tx, cy + 13.0), galley, tcol);
    }
}

pub struct LaserBarSpec {
    pub fraction: f32,
    pub height: f32,
    pub col: Color32,
    pub clock: f64,
    pub active: bool,
    pub reduced: bool,
}

/// Sleek glowing laser scan progress bar with traveling photon pulse.
pub fn laser_progress_bar(ui: &mut egui::Ui, p: &Palette, spec: LaserBarSpec) {
    let LaserBarSpec { fraction, height, col, clock, active, reduced } = spec;
    let frac = fraction.clamp(0.0, 1.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), egui::Sense::hover());
    let cr = CornerRadius::same((height * 0.5) as u8);
    let painter = ui.painter();
    let track_bg = if p.dark { p.border.gamma_multiply(0.45) } else { col.gamma_multiply(0.14) };
    painter.rect_filled(rect, cr, track_bg);

    let fill_frac = if active && frac < 0.02 { 0.14 } else { frac };
    if fill_frac > 0.005 {
        let fill_w = (rect.width() * fill_frac).max(height);
        let fill_rect = Rect::from_min_size(rect.min, vec2(fill_w, rect.height()));
        let mut mesh = egui::Mesh::default();
        let c_start = p.accent2.gamma_multiply(0.90);
        mesh.colored_vertex(fill_rect.left_top(), c_start);
        mesh.colored_vertex(fill_rect.right_top(), col);
        mesh.colored_vertex(fill_rect.right_bottom(), col);
        mesh.colored_vertex(fill_rect.left_bottom(), c_start);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.with_clip_rect(fill_rect).add(egui::Shape::mesh(mesh));

        if active && !reduced {
            let phase = ((clock as f32 * 0.95) % 1.0) * fill_rect.width();
            let px = fill_rect.left() + phase;
            let pulse_w = (fill_rect.width() * 0.25).clamp(18.0, 48.0);
            let pr = Rect::from_center_size(pos2(px, fill_rect.center().y), vec2(pulse_w, height));
            painter.with_clip_rect(fill_rect).rect_filled(pr, cr, Color32::WHITE.gamma_multiply(0.42));
        }

        let tip = pos2(fill_rect.right(), fill_rect.center().y);
        if p.dark {
            radial_glow_mesh(painter, tip, height * 1.9, Color32::WHITE.gamma_multiply(0.8), col.gamma_multiply(0.35));
        } else {
            radial_glow_mesh(painter, tip, height * 2.1, col.gamma_multiply(0.75), p.accent2.gamma_multiply(0.28));
            painter.circle_filled(tip, height * 0.45, col);
            painter.circle_filled(tip, height * 0.2, Color32::WHITE);
        }
    }
    painter.rect_stroke(rect, cr, Stroke::new(0.9, p.border_laser.gamma_multiply(0.55)), egui::StrokeKind::Inside);
}

/// Real-time speed telemetry area sparkline.
pub fn speed_sparkline(ui: &mut egui::Ui, p: &Palette, samples: &[f32], height: f32, col: Color32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), egui::Sense::hover());
    let painter = ui.painter();
    let bg = if p.dark { Color32::from_rgba_unmultiplied(15, 23, 42, 160) } else { col.gamma_multiply(0.08) };
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, col.gamma_multiply(if p.dark { 0.25 } else { 0.32 })), egui::StrokeKind::Inside);

    if samples.len() < 2 {
        return;
    }
    let inner = rect.shrink2(vec2(6.0, 5.0));
    let max_v = samples.iter().copied().fold(0.0f32, f32::max).max(0.01);
    let n = samples.len();
    let mut pts = Vec::with_capacity(n);
    for (i, &val) in samples.iter().enumerate() {
        let x = inner.left() + (i as f32 / (n - 1) as f32) * inner.width();
        let y = inner.bottom() - (val.max(0.0) / max_v).clamp(0.0, 1.0) * inner.height();
        pts.push(pos2(x, y));
    }

    let mut mesh = egui::Mesh::default();
    let top_fill = col.gamma_multiply(if p.dark { 0.28 } else { 0.30 });
    let bot_fill = col.gamma_multiply(0.03);
    for (i, &pt) in pts.iter().enumerate() {
        mesh.colored_vertex(pt, top_fill);
        mesh.colored_vertex(pos2(pt.x, inner.bottom()), bot_fill);
        if i + 1 < n {
            let b = (i * 2) as u32;
            mesh.add_triangle(b, b + 2, b + 3);
            mesh.add_triangle(b, b + 3, b + 1);
        }
    }
    painter.with_clip_rect(inner).add(egui::Shape::mesh(mesh));
    painter.with_clip_rect(inner).add(egui::Shape::line(pts.clone(), Stroke::new(1.8, col)));
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 4.0, col.gamma_multiply(0.35));
        painter.circle_filled(last, 2.2, col);
    }
}

pub struct DonutSpec<'a> {
    pub center: Pos2,
    pub outer_r: f32,
    pub inner_r: f32,
    pub slices: &'a [(f32, Color32)],
    pub center_text: &'a str,
    pub center_sub: &'a str,
}

/// Clean 3D-beveled Donut (Ring) chart with hollow center, depth rim and luminous slices.
pub fn donut_chart(painter: &egui::Painter, p: &Palette, spec: DonutSpec<'_>) {
    let DonutSpec { center, outer_r, inner_r, slices, center_text, center_sub } = spec;
    let total: f32 = slices.iter().map(|s| s.0).sum();
    if total <= 0.0 {
        painter.circle_stroke(center, (outer_r + inner_r) * 0.5, Stroke::new(outer_r - inner_r, p.border));
        painter.circle_filled(center, inner_r, p.panel);
        return;
    }
    // Subtle 3D drop shadow under tilted ring
    painter.circle_filled(center + vec2(0.0, 4.0), outer_r + 2.0, Color32::BLACK.gamma_multiply(if p.dark { 0.35 } else { 0.12 }));

    let thickness = (outer_r - inner_r).max(6.0);
    let mid_r = (outer_r + inner_r) * 0.5;
    let mut a0 = -FRAC_PI_2;
    for (v, c) in slices {
        let sweep = (v / total) * TAU;
        if sweep > 0.01 {
            let gap = if slices.len() > 1 { 0.025f32.min(sweep * 0.25) } else { 0.0 };
            stroke_arc(painter, center + vec2(0.0, 2.0), mid_r, a0 + gap * 0.5, (sweep - gap).max(0.01), Stroke::new(thickness, c.gamma_multiply(0.35)));
            stroke_arc(painter, center, mid_r, a0 + gap * 0.5, (sweep - gap).max(0.01), Stroke::new(thickness, *c));
        }
        a0 += sweep;
    }
    painter.circle_filled(center, inner_r - 1.0, p.panel);
    painter.circle_stroke(center, inner_r - 1.0, Stroke::new(1.0, p.border_laser.gamma_multiply(0.45)));
    if !center_text.is_empty() {
        painter.text(center - vec2(0.0, if center_sub.is_empty() { 0.0 } else { 7.0 }), egui::Align2::CENTER_CENTER, center_text, FontId::new(15.0, theme::bold_family()), p.text);
    }
    if !center_sub.is_empty() {
        painter.text(center + vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, center_sub, FontId::proportional(11.0), p.text_light);
    }
}

/// Diagonal shimmer loading placeholder while background assets decode.
pub fn shimmer_rect(painter: &egui::Painter, rect: Rect, cr: CornerRadius, p: &Palette, clock: f64, reduced: bool) {
    painter.rect_filled(rect, cr, p.card_alt_bg());
    if !reduced {
        let phase = ((clock * 1.1) % 1.0) as f32;
        let band_w = (rect.width() * 0.35).max(20.0);
        let x = rect.left() - band_w + (rect.width() + band_w * 2.0) * ease_out_cubic(phase);
        let band = Rect::from_min_max(pos2(x.max(rect.left()), rect.top()), pos2((x + band_w).min(rect.right()), rect.bottom()));
        if band.width() > 1.0 {
            let glow = if p.dark {
                Color32::from_rgba_unmultiplied(148, 163, 184, 24)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 130)
            };
            painter.rect_filled(band, cr, glow);
        }
    }
    painter.rect_stroke(rect, cr, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
}

/// Sleek orbital storage/progress bar.
pub fn orbital_bar(ui: &mut egui::Ui, p: &Palette, fraction: f32, width: f32, height: f32, fill_col: Color32) {
    let frac = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let cr = CornerRadius::same((height * 0.5) as u8);
    ui.painter().rect_filled(rect, cr, p.border.gamma_multiply(0.55));
    if frac > 0.005 {
        let w = (rect.width() * frac).max(height);
        let fill_rect = Rect::from_min_size(rect.min, vec2(w, rect.height()));
        ui.painter().rect_filled(fill_rect, cr, fill_col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_respects_reduced_mode() {
        let mut m = MotionState { smooth_progress: 0.0, ..Default::default() };
        let next = m.approach_progress(0.75, 0.016, true);
        assert!((next - 0.75).abs() < f32::EPSILON);
        assert!(!m.transitioning);

        let mut m2 = MotionState::default();
        let next2 = m2.approach_progress(1.0, 0.016, false);
        assert!(next2 > 0.0 && next2 < 1.0);
        assert!(m2.transitioning);
    }

    #[test]
    fn ease_out_cubic_bounds() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!(ease_out_cubic(0.5) > 0.5);
    }

    #[test]
    fn project_3d_applies_perspective_depth() {
        let c = pos2(100.0, 100.0);
        let (front_pt, front_z) = project_3d([1.0, 0.0, 1.0], 0.0, 0.0, 0.0, c, 40.0, 3.0);
        let (back_pt, back_z) = project_3d([1.0, 0.0, -1.0], 0.0, 0.0, 0.0, c, 40.0, 3.0);
        assert!(front_z > 0.0 && back_z < 0.0);
        assert!(front_pt.x - c.x > back_pt.x - c.x);
    }

    #[test]
    fn icosahedron_mesh_is_unit_and_valid() {
        let verts = icosahedron_vertices();
        for v in verts {
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4);
        }
        assert_eq!(ICO_EDGES.len(), 30);
    }
}
