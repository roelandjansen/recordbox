//! How switches, radio buttons, check boxes, sliders and buttons look: triangles from the C library (c/ui/controls.h),
//! drawn with the rest. Amounts go from 0 to 1.

use crate::gui::{Vertex, Pos2, Rect};

#[repr(C)]
pub(crate) struct RawMesh {
    vertices: *mut Vertex,
    indices: *mut u32,
    vertex_count: usize,
    index_count: usize,
    vertex_room: usize,
    index_room: usize,
    failed: bool,
}

impl Default for RawMesh {
    fn default() -> RawMesh {
        RawMesh { vertices: std::ptr::null_mut(), indices: std::ptr::null_mut(), vertex_count: 0, index_count: 0, vertex_room: 0, index_room: 0, failed: false }
    }
}

impl RawMesh {
    /// What C put in it; nothing if there was no memory for all of it.
    ///
    /// # Safety
    /// Only C may have changed it.
    pub unsafe fn lists(&self) -> (&[Vertex], &[u32]) {
        if self.failed || self.vertex_count == 0 || self.index_count == 0 {
            return (&[], &[]);
        }
        // SAFETY: the lists have these lengths.
        unsafe { (std::slice::from_raw_parts(self.vertices, self.vertex_count), std::slice::from_raw_parts(self.indices, self.index_count)) }
    }

    /// # Safety
    /// As above.
    pub unsafe fn free(&mut self) {
        unsafe { mesh_free(self) }
    }
}

// struct vertex is egui's, which is marked repr(C).
const _: () = assert!(size_of::<Vertex>() == 20 && std::mem::offset_of!(Vertex, uv) == 8 && std::mem::offset_of!(Vertex, color) == 16);

#[repr(C)]
pub(crate) struct Paint {
    mesh: *mut RawMesh,
    scale: f32,
}

#[repr(C)]
struct Look {
    paint: Paint,
    light: bool,
    enabled: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Point {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Area {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

extern "C" {
    fn mesh_free(m: *mut RawMesh);
    fn control_switch(l: *const Look, at: Point, h: f32, on: f32, hovered: f32);
    fn control_radio(l: *const Look, at: Point, h: f32, on: f32);
    fn control_check(l: *const Look, at: Point, size: f32, on: f32);
    fn control_slider(l: *const Look, track: Area, x: f32, hovered: f32);
    fn control_button(l: *const Look, r: Area, hovered: f32, pressed: f32);
    fn control_arrow(l: *const Look, r: Area, padding: f32, dimmed: bool);
    fn control_hint(l: *const Look, r: Area);
    fn control_face(p: *const Paint, r: Area, f: *const Faces);
    fn control_triangle(p: *const Paint, r: Area, above: bool, color: crate::gui::Color32);
}

fn light() -> bool {
    // (The real one is for all tests at once.)
    #[cfg(test)]
    if crate::old_controls::LIGHT.get() {
        return true;
    }
    crate::theme::is_light()
}

fn point(p: Pos2) -> Point {
    Point { x: p.x, y: p.y }
}

pub(crate) fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

/// What `draw` makes, for a screen of `scale` pixels per point.
pub(crate) fn with_mesh<R>(scale: f32, draw: impl FnOnce(Paint) -> R) -> (crate::gui::Mesh, R) {
    let mut raw = RawMesh::default();
    let r = draw(Paint { mesh: &mut raw, scale });
    let mut m = crate::gui::Mesh::default();
    // SAFETY: only C changed it.
    unsafe {
        let (vertices, indices) = raw.lists();
        (m.vertices, m.indices) = (vertices.to_vec(), indices.to_vec());
        raw.free();
    }
    (m, r)
}

fn add(p: &crate::painter::Painter, enabled: bool, draw: impl FnOnce(*const Look)) {
    p.mesh(with_mesh(p.ctx().pixels_per_point(), |paint| draw(&Look { paint, light: light(), enabled })).0);
}

// SAFETY, for all of these: the look and its mesh live until the function returns, and any numbers will do.

/// `min` is the left top of a row `h` pt tall, as in `radio`.
pub fn switch(p: &crate::painter::Painter, min: Pos2, h: f32, on: f32, enabled: bool, hovered: f32) {
    add(p, enabled, |l| unsafe { control_switch(l, point(min), h, on, hovered) });
}

pub fn radio(p: &crate::painter::Painter, min: Pos2, h: f32, on: f32, enabled: bool) {
    add(p, enabled, |l| unsafe { control_radio(l, point(min), h, on) });
}

pub fn check(p: &crate::painter::Painter, min: Pos2, size: f32, on: f32, enabled: bool) {
    add(p, enabled, |l| unsafe { control_check(l, point(min), size, on) });
}

/// `x` is the left of the handle.
pub fn slider(p: &crate::painter::Painter, track: Rect, x: f32, enabled: bool, hovered: f32) {
    add(p, enabled, |l| unsafe { control_slider(l, area(track), x, hovered) });
}

pub fn button(p: &crate::painter::Painter, r: Rect, hovered: f32, pressed: f32) {
    add(p, true, |l| unsafe { control_button(l, area(r), hovered, pressed) });
}

/// `padding` is what the field goes on to the right of `r`.
pub fn arrow(p: &crate::painter::Painter, r: Rect, padding: f32, enabled: bool, dimmed: bool) {
    add(p, enabled, |l| unsafe { control_arrow(l, area(r), padding, dimmed) });
}

pub fn hint(p: &crate::painter::Painter, r: Rect) {
    add(p, true, |l| unsafe { control_hint(l, area(r)) });
}

/// How something behind a text looks, see struct face in c/ui/controls.h.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Face {
    pub there: bool,
    pub fill: crate::gui::Color32,
    pub edge: crate::gui::Color32,
    pub edge_width: f32,
    pub radius: f32,
    pub grow: f32,
}

#[repr(C)]
pub struct Faces {
    pub rest: Face,
    pub over: Face,
    pub down: Face,
    pub hovered: f32,
    pub pressed: f32,
}

pub(crate) fn face_mesh(scale: f32, r: Rect, f: &Faces) -> crate::gui::Mesh {
    with_mesh(scale, |paint| unsafe { control_face(&paint, area(r), f) }).0
}

pub fn face(p: &crate::painter::Painter, r: Rect, f: &Faces) {
    let mesh = face_mesh(p.ctx().pixels_per_point(), r, f);
    if !mesh.is_empty() {
        p.mesh(mesh);
    }
}

pub fn triangle(p: &crate::painter::Painter, r: Rect, above: bool, color: crate::gui::Color32) {
    p.mesh(with_mesh(p.ctx().pixels_per_point(), |paint| unsafe { control_triangle(&paint, area(r), above, color) }).0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::old_controls as old;
    use crate::gui::{pos2, vec2};

    /// The triangles of what `draw` paints. Without egui's ready pictures of small discs, which C does not have.
    fn triangles(ctx: &crate::context::Context, scale: f32, draw: &dyn Fn(&crate::painter::Painter)) -> (Vec<Vertex>, Vec<u32>) {
        let input = crate::gui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1000.0))),
            window: crate::gui::ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() },
            ..Default::default()
        };
        let out = ctx.run(input, |c| draw(&crate::painter::Painter::of(&c.debug_painter())));
        assert_eq!(out.pixels_per_point, scale);
        let mut all = crate::gui::Mesh::default();
        for p in ctx.tessellate(out.shapes, scale) {
            let egui::epaint::Primitive::Mesh(m) = p.primitive else { panic!() };
            let n = all.vertices.len() as u32;
            let m = crate::gui::Mesh::from(m);
            all.indices.extend(m.indices.iter().map(|i| i + n));
            all.vertices.extend(m.vertices);
        }
        (all.vertices, all.indices)
    }

    #[test]
    fn same_triangles_as_egui() {
        let ctx = crate::context::Context::default();
        ctx.tessellation_options_mut(|o| o.prerasterized_discs = false);
        let mut count = 0;
        let mut same = |what: &str, scale: f32, new: &dyn Fn(&crate::painter::Painter), before: &dyn Fn(&crate::painter::Painter)| {
            let (a, b) = (triangles(&ctx, scale, new), triangles(&ctx, scale, before));
            assert!(!b.0.is_empty(), "{what}");
            assert_eq!(a.0.len(), b.0.len(), "{what}, {scale}");
            for (i, (x, y)) in a.0.iter().zip(&b.0).enumerate() {
                // (epaint has the points of circles in tables of six decimals.)
                let near = (x.pos - y.pos).length() < 1e-4 && x.uv == y.uv && x.color == y.color;
                assert!(near, "{what}, {scale}, vertex {i}: {x:?} was {y:?}");
            }
            assert!(a.1 == b.1, "{what}, {scale}: other triangles");
            count += 1;
        };
        let amounts = [0.0, 0.004, 0.3, 0.5, 0.77, 1.0];
        for light in [false, true] {
            old::LIGHT.set(light);
            for scale in [1.0, 1.25, 1.5, 1.7, 2.0, 3.0] {
                for (n, at) in [pos2(10.0, 20.0), pos2(33.37, 71.81), pos2(100.5, 300.25)].into_iter().enumerate() {
                    for on in amounts {
                        for enabled in [true, false] {
                            let what = format!("light {light}, place {n}, on {on}, enabled {enabled}");
                            for h in [19.0, 12.0, 9.5, 40.0] {
                                same(&format!("radio {h} {what}"), scale, &|p| radio(p, at, h, on, enabled), &|p| old::paint_radio_t(p, at, h, on, enabled));
                                same(&format!("check {h} {what}"), scale, &|p| check(p, at, h, on, enabled), &|p| old::paint_check_t(p, at, h, on, enabled));
                                for hover in [0.0, 0.4, 1.0] {
                                    same(&format!("switch {h} {hover} {what}"), scale, &|p| switch(p, at, h, on, enabled, hover), &|p| old::paint_pill_t(p, at, h, on, enabled, hover));
                                }
                            }
                            for size in [vec2(516.0, 20.0), vec2(80.5, 11.0), vec2(40.0, 7.0)] {
                                let r = Rect::from_min_size(at, size);
                                let x = at.x + on * size.x;
                                same(&format!("slider {size:?} {what}"), scale, &|p| slider(p, r, x, enabled, on), &|p| old::paint_slider_t(p, r, x, enabled, on));
                                same(&format!("arrow {size:?} {what}"), scale, &|p| arrow(p, r, 6.5, enabled, n == 1), &|p| old::chevron(p, r, 6.5, old::arrow_color(enabled, n == 1)));
                                for down in [0.0, 0.6, 1.0] {
                                    same(&format!("button {size:?} {down} {what}"), scale, &|p| button(p, r, on, down), &|p| old::paint_button_t(p, r, on, down));
                                }
                            }
                            same(&format!("hint {what}"), scale, &|p| hint(p, Rect::from_min_size(at, vec2(14.0, 11.6))), &|p| old::hint(p, Rect::from_min_size(at, vec2(14.0, 11.6))));
                        }
                    }
                }
            }
        }
        println!("{count} drawings, all the same");
    }

    /// The faces and arrows of lists, against egui's own rectangles and arrow.
    #[test]
    fn same_faces_as_egui() {
        use egui::StrokeKind;
        use crate::gui::{Color32, CornerRadius, Stroke};
        use rand::{rngs::StdRng, Rng, SeedableRng};
        let ctx = crate::context::Context::default();
        let rng = &mut StdRng::seed_from_u64(7);
        for n in 0..6000 {
            let scale = [1.0, 1.25, 1.5, 1.7, 2.0, 3.0][rng.gen_range(0..6)];
            let r = Rect::from_min_size(pos2(rng.gen_range(10.0..300.0), rng.gen_range(10.0..300.0)), vec2(rng.gen_range(0.5..200.0), rng.gen_range(0.5..40.0)));
            let (fill, edge) = ([Color32::TRANSPARENT, Color32::from_gray(58), Color32::from_rgba_unmultiplied(20, 115, 235, 90)][rng.gen_range(0..3)], [Color32::TRANSPARENT, Color32::from_gray(150)][rng.gen_range(0..2)]);
            let (width, radius, grow) = ([0.0, 0.3, 1.0, 1.0, 1.5, 3.0][rng.gen_range(0..6)], rng.gen_range(0..7) as f32, [0.0, 1.0][rng.gen_range(0..2)]);
            let what = format!("{n}: {scale} {r:?} {fill:?} {edge:?} {width} {radius} {grow}");
            let same = |(a, b): ((Vec<Vertex>, Vec<u32>), (Vec<Vertex>, Vec<u32>))| {
                assert_eq!((a.0.len(), &a.1), (b.0.len(), &b.1), "{what}");
                for (x, y) in a.0.iter().zip(&b.0) {
                    assert!((x.pos - y.pos).length() < 2e-4 && x.color == y.color, "{what}: {x:?} was {y:?}");
                }
            };
            let f = Face { there: true, fill, edge, edge_width: width, radius, grow };
            // Under the mouse, or at rest, where it has none.
            for (hovered, rest) in [(1.0, Face { there: false, ..f }), (0.0, f)] {
                let faces = Faces { rest, over: f, down: f, hovered, pressed: 0.0 };
                same((
                    triangles(&ctx, scale, &|p| face(p, r, &faces)),
                    triangles(&ctx, scale, &|p| {
                        p.rect(r.expand(grow), CornerRadius::same(radius as u8), fill, Stroke::new(width, edge), StrokeKind::Inside);
                    }),
                ));
            }
            let above = rng.gen();
            same((
                triangles(&ctx, scale, &|p| triangle(p, r, above, edge)),
                triangles(&ctx, scale, &|p| {
                    let r = Rect::from_center_size(r.center(), vec2(r.width() * 0.7, r.height() * 0.45));
                    let points = if above { vec![r.left_bottom(), r.right_bottom(), r.center_top()] } else { vec![r.left_top(), r.right_top(), r.center_bottom()] };
                    p.add(crate::gui::old::Shape::convex_polygon(points, edge, Stroke::NONE));
                }),
            ));
        }
    }
}
