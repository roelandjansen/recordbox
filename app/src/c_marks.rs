//! The small signs of the header and the players, from the C library (c/ui/marks.h).

#[cfg(test)]
use crate::c_controls::{area, Area};
use crate::c_controls::{with_mesh, Paint, Point};
#[cfg(test)]
use eframe::egui::Rect;
use eframe::egui::{Color32, Painter, Pos2, Shape};

#[repr(C)]
struct Knob {
    radius: f32,
    thick: f32,
    value: f32,
    ring: Color32,
    fill: Color32,
    pointer: Color32,
}

extern "C" {
    #[cfg(test)]
    fn mark_arrow_down(p: *const Paint, at: Point, k: f32, color: Color32);
    #[cfg(test)]
    fn mark_gear(p: *const Paint, at: Point, k: f32, color: Color32, back: Color32);
    fn mark_layout(p: *const Paint, at: Point, layout: u32, color: Color32);
    fn mark_decks(p: *const Paint, at: Point, decks: u32, color: Color32);
    #[cfg(test)]
    fn mark_knob(p: *const Paint, at: Point, k: *const Knob);
    #[cfg(test)]
    fn mark_scissors(p: *const Paint, at: Point, color: Color32);
    #[cfg(test)]
    fn mark_capture(p: *const Paint, r: Area, color: Color32);
    #[cfg(test)]
    fn mark_link(p: *const Paint, at: Point, k: f32, color: Color32);
    #[cfg(test)]
    fn mark_record(p: *const Paint, at: Point, color: Color32);
    #[cfg(test)]
    fn mark_file(p: *const Paint, r: Area, file: u32, color: Color32);
    #[cfg(test)]
    fn mark_star(p: *const Paint, at: Point, filled: bool, color: Color32);
    #[cfg(test)]
    fn icon_draw(p: *const Paint, r: Area, icon: u32, color: Color32, back: Color32);
}

// SAFETY, for all calls of C here: the mesh and the knob live until they return.

fn draw(p: &Painter, at: Pos2, f: impl FnOnce(*const Paint, Point)) {
    let mesh = with_mesh(p.ctx().pixels_per_point(), |paint| f(&paint, Point { x: at.x, y: at.y })).0;
    if !mesh.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
/// The arrow of what opens a list, 8 x 4 steps of `k` points.
pub fn arrow_down(p: &Painter, at: Pos2, k: f32, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_arrow_down(p, at, k, color) });
}

#[cfg(test)]
/// `back` shows in its middle.
pub fn gear(p: &Painter, at: Pos2, k: f32, color: Color32, back: Color32) {
    draw(p, at, |p, at| unsafe { mark_gear(p, at, k, color, back) });
}

/// Of a rating.
#[cfg(test)]
pub fn star(p: &Painter, at: Pos2, filled: bool, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_star(p, at, filled, color) });
}

/// A layout of EXPORT: 1 Player, 2 Players, Dual, Simple, Full Browser.
pub fn layout(p: &Painter, at: Pos2, layout: u8, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_layout(p, at, (layout as u32).min(4), color) });
}

/// A layout of PERFORMANCE, by its row in the list.
pub fn decks(p: &Painter, at: Pos2, row: usize, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_decks(p, at, row.min(4) as u32, color) });
}

#[cfg(test)]
/// A ring that is filled up to `value`, with a pointer there. With `fill` as `ring` only the pointer shows it.
#[allow(clippy::too_many_arguments)]
pub fn knob(p: &Painter, at: Pos2, radius: f32, thick: f32, value: f32, ring: Color32, fill: Color32, pointer: Color32) {
    draw(p, at, |p, at| unsafe { mark_knob(p, at, &Knob { radius, thick, value, ring, fill, pointer }) });
}

#[cfg(test)]
/// The icon of Related Tracks (c/ui/icons.h), as large as fits in `r`. `back` is behind it.
pub fn related(p: &Painter, r: Rect, color: Color32, back: Color32) {
    const RELATED: u32 = 2;
    draw(p, r.min, |p, _| unsafe { icon_draw(p, area(r), RELATED, color, back) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::shapes;
    use eframe::egui::{self, pos2, vec2, Context, Stroke, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    // As they were drawn before.

    fn ring(p: &Painter, c: Pos2, r: f32, w: f32, col: Color32) {
        p.circle_stroke(c, r - w / 2.0, Stroke::new(w, col));
    }

    fn fill(p: &Painter, pts: Vec<Pos2>, c: Color32) {
        p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
    }

    fn chevron_down(p: &Painter, c: Pos2, k: f32, col: Color32) {
        p.add(Shape::line(vec![c + vec2(-4.0, -2.0) * k, c + vec2(0.0, 2.0) * k, c + vec2(4.0, -2.0) * k], Stroke::new(k * 0.9, col)));
    }

    fn gear(p: &Painter, c: Pos2, k: f32, col: Color32, bg: Color32) {
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let (out, side) = (vec2(a.sin(), -a.cos()), vec2(a.cos(), a.sin()));
            let (r0, r1, w) = (4.6 * k, 7.0 * k, 1.615 * k);
            fill(p, vec![c + out * r0 - side * w, c + out * r1 - side * w, c + out * r1 + side * w, c + out * r0 + side * w], col);
        }
        p.circle_filled(c, 5.75 * k, col);
        p.circle_filled(c, 3.95 * k, bg);
    }

    fn layout(p: &Painter, c: Pos2, col: Color32) {
        let r = Rect::from_center_size(c, vec2(18.0, 9.0));
        p.rect_stroke(r, 0.0, Stroke::new(1.5_f32, col), egui::StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(3.0, 3.0)), 0.0, col);
    }

    fn layout_mark(p: &Painter, c: Pos2, kind: u8, col: Color32) {
        let frame = |r: Rect| {
            p.rect_stroke(r, 0.0, Stroke::new(1.5_f32, col), egui::StrokeKind::Inside);
        };
        match kind {
            1 => {
                // Two decks one above the other, each with its block.
                for dy in [-4.25f32, 4.25] {
                    let r = Rect::from_center_size(c + vec2(0.0, dy), vec2(18.0, 7.0));
                    p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Inside);
                    p.rect_filled(Rect::from_min_size(r.min + vec2(2.5, 2.5), vec2(2.0, 2.0)), 0.0, col);
                }
            }
            2 => {
                // Two frames overlapping.
                frame(Rect::from_min_size(c + vec2(-9.0, -7.0), vec2(14.0, 10.0)));
                frame(Rect::from_min_size(c + vec2(-5.0, -3.0), vec2(14.0, 10.0)));
            }
            3 => frame(Rect::from_center_size(c, vec2(18.0, 9.0))),
            4 => {
                let r = Rect::from_center_size(c, vec2(18.0, 13.0));
                frame(r);
                p.rect_filled(Rect::from_min_size(r.min + vec2(1.5, 2.5), vec2(15.0, 1.0)), 0.0, col);
            }
            _ => layout(p, c, col),
        }
    }

    fn ring_knob(p: &Painter, c: Pos2, r: f32, t: f32, v: f32, track: Color32, fill: Color32, pointer: Color32) {
        let ang = |x: f32| (140.0 + 260.0 * x).to_radians();
        let arc = |a: f32, b: f32, col: Color32| {
            let n = (((b - a) * 40.0).ceil() as usize).max(2);
            let pts: Vec<Pos2> = (0..=n).map(|i| { let g = ang(a + (b - a) * i as f32 / n as f32); c + vec2(g.cos(), g.sin()) * r }).collect();
            p.add(egui::Shape::line(pts, Stroke::new(t, col)));
        };
        arc(0.0, 1.0, track);
        if fill != track && v > 0.001 {
            arc(0.0, v.clamp(0.0, 1.0), fill);
        }
        let a = ang(v.clamp(0.0, 1.0));
        let (dir, nrm) = (vec2(a.cos(), a.sin()), vec2(-a.sin(), a.cos()));
        let (o, i) = (r + t / 2.0, r + t / 2.0 - 5.0);
        p.add(egui::Shape::convex_polygon(vec![c + dir * o + nrm, c + dir * i + nrm, c + dir * i - nrm, c + dir * o - nrm], pointer, Stroke::NONE));
    }

    fn decks_mark(p: &Painter, c: Pos2, row: usize, col: Color32) {
        let bar = |x: f32, y: f32, w: f32, h: f32| p.rect_filled(Rect::from_min_size(c + vec2(x - 9.0, y - 9.0), vec2(w, h)), 0.0, col);
        match row {
            0 => { bar(0.0, 5.0, 18.0, 2.0); bar(0.0, 11.0, 18.0, 2.0); }
            1 => { bar(4.0, 0.0, 2.0, 18.0); bar(12.0, 0.0, 2.0, 18.0); }
            2 => { for y in [3.0, 6.6, 10.3, 14.0] { bar(0.0, y, 18.0, 1.5); } }
            3 => { for x in [2.0, 6.2, 10.4, 14.5] { bar(x, 0.0, 1.5, 18.0); } }
            _ => { p.rect_stroke(Rect::from_center_size(c, vec2(18.0, 11.0)), 0.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Inside); bar(0.0, 3.5, 18.0, 3.0); }
        }
    }

    /// The same triangles, at random places.
    #[test]
    fn same_as_before() {
        let mut count = 0;
        for seed in 0..4000 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let (what, at, scale) = (rng.gen_range(0..5), pos2(rng.gen_range(20.0..80.0), rng.gen_range(20.0..80.0)), [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)]);
            let color = || Color32::from_rgb(200, 100, 50);
            let (n, k, value) = (rng.gen_range(0..5), rng.gen_range(0.8..1.4), [0.0, 1.0, rng.gen_range(-0.2..1.2), rng.gen_range(0.0..1.0)][rng.gen_range(0..4)]);
            let (ring_color, r, t) = ([color(), Color32::GRAY][rng.gen_range(0..2)], rng.gen_range(8.0..9.0), [2.5, 3.0][rng.gen_range(0..2)]);
            let [a, b] = [true, false].map(|old| {
                let ctx = Context::default();
                ctx.tessellation_options_mut(|o| o.prerasterized_discs = false);
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0))),
                    viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| {
                    let p = &ctx.debug_painter();
                    match (what, old) {
                        (0, true) => chevron_down(p, at, k, color()),
                        (0, false) => arrow_down(p, at, k, color()),
                        (1, true) => gear(p, at, k, color(), Color32::BLUE),
                        (1, false) => super::gear(p, at, k, color(), Color32::BLUE),
                        (2, true) => layout_mark(p, at, n as u8, color()),
                        (2, false) => super::layout(p, at, n as u8, color()),
                        (3, true) => decks_mark(p, at, n, color()),
                        (3, false) => decks(p, at, n, color()),
                        (_, true) => ring_knob(p, at, r, t, value, ring_color, color(), Color32::WHITE),
                        (_, false) => knob(p, at, r, t, value, ring_color, color(), Color32::WHITE),
                    }
                });
                shapes(&ctx, out.shapes, scale).0
            });
            assert!(!a.is_empty() && a.len() == b.len(), "seed {seed}: {what} {n} {} {}", a.len(), b.len());
            for (x, y) in a.iter().zip(&b) {
                assert!((x.pos - y.pos).length() < 0.03 && x.color == y.color, "seed {seed}: {what} {n} scale {scale} {x:?} {y:?}");
            }
            count += a.len() / 3;
        }
        println!("{count} triangles");
    }
}

#[cfg(test)]
pub fn link(p: &Painter, at: Pos2, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_link(p, at, 1.0, color) });
}

#[cfg(test)]
pub fn record(p: &Painter, at: Pos2, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_record(p, at, color) });
}

#[cfg(test)]
pub fn scissors(p: &Painter, at: Pos2, color: Color32) {
    draw(p, at, |p, at| unsafe { mark_scissors(p, at, color) });
}

#[cfg(test)]
pub fn capture(p: &Painter, r: Rect, color: Color32) {
    draw(p, r.min, |p, _| unsafe { mark_capture(p, crate::c_controls::area(r), color) });
}

/// Of the project in EDIT: new, save, render.
#[cfg(test)]
pub fn file(p: &Painter, r: Rect, file: u32, color: Color32) {
    draw(p, r.min, |p, _| unsafe { mark_file(p, area(r), file, color) });
}
