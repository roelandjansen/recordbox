//! Loose shapes and the small signs of the browser, drawn by the C library (c/ui/paint.h, c/ui/signs.h).

use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use egui::{Color32, Grid, Painter, Pos2, Rect, Shape, TextureId, Ui, Vec2};

extern "C" {
    fn paint_rect(p: *const Paint, r: Area, radius: f32, fill: Color32);
    fn paint_outline_inside(p: *const Paint, r: Area, radius: f32, width: f32, color: Color32);
    fn paint_straight(p: *const Paint, a: Point, b: Point, width: f32, color: Color32);
    fn paint_picture(p: *const Paint, r: Area, tint: Color32);
    fn sign_fold(p: *const Paint, r: Area, color: Color32);
    fn sign_two_windows(p: *const Paint, r: Area, color: Color32, back: Color32);
    fn sign_search_list(p: *const Paint, r: Area, color: Color32, back: Color32);
    fn sign_plus(p: *const Paint, center: Point, color: Color32, back: Color32);
    fn sign_plus_small(p: *const Paint, center: Point, color: Color32, back: Color32);
    fn sign_again(p: *const Paint, r: Area, color: Color32);
    fn sign_cross(p: *const Paint, r: Area, width: f32, color: Color32);
    fn sign_eject(p: *const Paint, center: Point, color: Color32);
    fn sign_tag_list(p: *const Paint, center: Point, color: Color32, lines: Color32);
    fn sign_tag_box(p: *const Paint, at: Point, tagged: Tagged, light: bool);
    fn sign_color(p: *const Paint, r: Area, color: Color32, none: Color32);
    fn sign_played(p: *const Paint, r: Area, x: f32, line: Color32);
}

/// See enum sign_tagged.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tagged {
    None,
    Some,
    All,
}

fn point(p: Pos2) -> Point {
    Point { x: p.x, y: p.y }
}

fn add(p: &Painter, draw: impl FnOnce(&Paint)) {
    let mesh = with_mesh(p.ctx().pixels_per_point(), |paint| draw(&paint)).0;
    if !mesh.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}

// SAFETY, for all of these: the mesh lives until C returns, and any numbers will do.

pub trait Draw {
    /// Filled.
    fn fill(&self, r: Rect, radius: f32, color: impl Into<Color32>);
    /// Its edge, inside of it.
    fn edge(&self, r: Rect, radius: f32, width: f32, color: impl Into<Color32>);
    fn straight(&self, a: Pos2, b: Pos2, width: f32, color: impl Into<Color32>);
    /// All of it.
    fn picture(&self, id: TextureId, r: Rect, tint: Color32);
}

impl Draw for Painter {
    fn fill(&self, r: Rect, radius: f32, color: impl Into<Color32>) {
        add(self, |p| unsafe { paint_rect(p, area(r), radius, color.into()) });
    }

    fn edge(&self, r: Rect, radius: f32, width: f32, color: impl Into<Color32>) {
        add(self, |p| unsafe { paint_outline_inside(p, area(r), radius, width, color.into()) });
    }

    fn straight(&self, a: Pos2, b: Pos2, width: f32, color: impl Into<Color32>) {
        add(self, |p| unsafe { paint_straight(p, point(a), point(b), width, color.into()) });
    }

    fn picture(&self, id: TextureId, r: Rect, tint: Color32) {
        let mut mesh = with_mesh(self.ctx().pixels_per_point(), |p| unsafe { paint_picture(&p, area(r), tint) }).0;
        mesh.texture_id = id;
        self.add(Shape::mesh(mesh));
    }
}

/// The ground of a whole panel.
pub fn ground(ui: &Ui, color: Color32) {
    ui.painter().fill(ui.max_rect(), 0.0, color);
}

/// A ground as large as what `show` puts on it.
pub fn on_ground(ui: &mut Ui, color: Color32, show: impl FnOnce(&mut Ui)) {
    let ground = ui.painter().add(Shape::Noop);
    let r = ui.scope(show).response.rect;
    let mesh = with_mesh(ui.ctx().pixels_per_point(), |p| unsafe { paint_rect(&p, area(r), 0.0, color) }).0;
    ui.painter().set(ground, Shape::mesh(mesh));
}

/// Where the rows of a grid end.
pub struct Rows(Vec<f32>);

impl Rows {
    /// Instead of `end_row` of the grid.
    pub fn end(&mut self, ui: &mut Ui) {
        ui.end_row();
        self.0.push(ui.cursor().min.y);
    }
}

/// Shows a grid with every other row on a ground of its own.
pub fn striped(ui: &mut Ui, grid: Grid, spacing: Vec2, show: impl FnOnce(&mut Ui, &mut Rows)) {
    let ground = ui.painter().add(Shape::Noop);
    let mut rows = Rows(Vec::new());
    let r = grid.spacing(spacing).show(ui, |ui| {
        rows.0.push(ui.cursor().min.y);
        show(ui, &mut rows);
    });
    let (r, color) = (r.response.rect, ui.visuals().faint_bg_color);
    let mesh = with_mesh(ui.ctx().pixels_per_point(), |p| {
        for y in rows.0.windows(2).skip(1).step_by(2) {
            let row = Rect::from_x_y_ranges(r.min.x - 2.0..=r.max.x + 2.0, y[0] - spacing.y / 2.0..=y[1] - spacing.y / 2.0);
            unsafe { paint_rect(&p, area(row), 2.0, color) };
        }
    });
    ui.painter().set(ground, Shape::mesh(mesh.0));
}

pub fn fold(p: &Painter, r: Rect, color: Color32) {
    add(p, |p| unsafe { sign_fold(p, area(r), color) });
}

pub fn two_windows(p: &Painter, r: Rect, color: Color32, back: Color32) {
    add(p, |p| unsafe { sign_two_windows(p, area(r), color, back) });
}

pub fn search_list(p: &Painter, r: Rect, color: Color32, back: Color32) {
    add(p, |p| unsafe { sign_search_list(p, area(r), color, back) });
}

pub fn plus(p: &Painter, center: Pos2, color: Color32, back: Color32) {
    add(p, |p| unsafe { sign_plus(p, point(center), color, back) });
}

pub fn plus_small(p: &Painter, center: Pos2, color: Color32, back: Color32) {
    add(p, |p| unsafe { sign_plus_small(p, point(center), color, back) });
}

pub fn again(p: &Painter, r: Rect, color: Color32) {
    add(p, |p| unsafe { sign_again(p, area(r), color) });
}

pub fn cross(p: &Painter, r: Rect, width: f32, color: Color32) {
    add(p, |p| unsafe { sign_cross(p, area(r), width, color) });
}

pub fn eject(p: &Painter, center: Pos2, color: Color32) {
    add(p, |p| unsafe { sign_eject(p, point(center), color) });
}

pub fn tag_list(p: &Painter, center: Pos2, color: Color32, lines: Color32) {
    add(p, |p| unsafe { sign_tag_list(p, point(center), color, lines) });
}

/// `at` is the middle of its left side.
pub fn tag_box(p: &Painter, at: Pos2, tagged: Tagged) {
    add(p, |p| unsafe { sign_tag_box(p, point(at), tagged, crate::theme::is_light()) });
}

/// One of the colours for tracks; `None` is the field for no colour, with an edge in `none`.
pub fn color(p: &Painter, r: Rect, color: Option<Color32>, none: Color32) {
    add(p, |p| unsafe { sign_color(p, area(r), color.unwrap_or(Color32::TRANSPARENT), none) });
}

/// How far the preview of a track has played.
pub fn played(p: &Painter, r: Rect, x: f32, line: Color32) {
    add(p, |p| unsafe { sign_played(p, area(r), x, line) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::theme::*;
    use crate::{icons, icons_src as src};
    use egui::{pos2, vec2, StrokeKind, Stroke, Ui};
    use rand::Rng;

    const SIZE: f32 = 40.0;

    /// (colour, colour behind, radius, width, tagged, where)
    type Look = (Color32, Color32, f32, f32, u8, [f32; 4]);

    fn old_signs(s: &Look, ui: &mut Ui, r: Rect) {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let (p, (c, b)) = (ui.painter().clone(), (s.0, s.1));
        p.rect_filled(r, 0.0, gy(0x202020));
        let cell = |n: usize| Rect::from_min_size(r.min + vec2((n % 6) as f32, (n / 6) as f32) * SIZE + vec2(s.5[0], s.5[1]), vec2(24.0, 24.0));
        src::chevron(&p, Rect::from_min_size(cell(0).min, vec2(6.0, 10.0)), c);
        src::window_split(&p, Rect::from_min_size(cell(1).min, vec2(16.0, 16.0)), c, b);
        src::playlist_search(&p, Rect::from_min_size(cell(2).min, vec2(22.0, 23.0)), c, b);
        src::plus_disc(&p, cell(3).center(), c, b);
        src::add_disc11(&p, cell(4).center(), c);
        icons::sync(&p, cell(5), c);
        icons::cross(&p, cell(6), c, s.3);
        let m = cell(7).center();
        p.add(Shape::convex_polygon(vec![m + vec2(0.0, -5.0), m + vec2(5.0, 0.5), m + vec2(-5.0, 0.5)], c, Stroke::NONE));
        p.rect_filled(Rect::from_min_max(m + vec2(-5.0, 2.5), m + vec2(5.0, 4.5)), 0.0, c);
        let m = cell(8).center();
        let sheet = Rect::from_min_size(m + vec2(-6.0, -6.0), vec2(9.0, 10.0));
        p.rect_filled(sheet, 0.0, c);
        for k in 0..3 {
            let y = sheet.top() + 2.5 + k as f32 * 2.2;
            p.line_segment([pos2(sheet.left() + 1.8, y), pos2(sheet.right() - 1.8, y)], Stroke::new(1.0_f32, b));
        }
        p.add(Shape::line(vec![m + vec2(-1.5, 2.0), m + vec2(1.2, 5.0), m + vec2(6.5, -1.0)], Stroke::new(1.8_f32, c)));
        let bx = Rect::from_min_size(cell(9).min, vec2(12.0, 12.0));
        p.rect_filled(bx, 0.0, gy(0x282828));
        p.rect_stroke(bx, 0.0, Stroke::new(0.5_f32, gy(0x181818)), StrokeKind::Inside);
        match s.4 {
            0 => {}
            1 => drop(p.rect_filled(Rect::from_center_size(bx.center(), vec2(6.0, 1.5)), 0.0, DIM2)),
            _ => src::tick(&p, bx.center(), 12.0, WHITE.c()),
        }
        p.rect_filled(cell(10), 1.0, c);
        p.rect_stroke(cell(11), 1.0, Stroke::new(1.0_f32, b), StrokeKind::Inside);
        p.rect_filled(cell(12), s.2, c);
        p.rect_stroke(cell(13), s.2, Stroke::new(s.3, c), StrokeKind::Inside);
        let (x, y) = (cell(14), s.5[2]);
        p.line_segment([pos2(x.min.x, x.min.y + y), pos2(x.max.x, x.min.y + y)], Stroke::new(s.3, c));
        let (r, x) = (cell(15), cell(15).min.x + s.5[2]);
        p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + 1.0), pos2(x, r.max.y - 1.0)), 0.0, Color32::from_black_alpha(110));
        p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.5_f32, c));
    }

    fn new_signs(s: &Look, ui: &mut Ui, r: Rect) {
        let (p, (c, b)) = (ui.painter().clone(), (s.0, s.1));
        p.fill(r, 0.0, gy(0x202020));
        let cell = |n: usize| Rect::from_min_size(r.min + vec2((n % 6) as f32, (n / 6) as f32) * SIZE + vec2(s.5[0], s.5[1]), vec2(24.0, 24.0));
        fold(&p, Rect::from_min_size(cell(0).min, vec2(6.0, 10.0)), c);
        two_windows(&p, Rect::from_min_size(cell(1).min, vec2(16.0, 16.0)), c, b);
        search_list(&p, Rect::from_min_size(cell(2).min, vec2(22.0, 23.0)), c, b);
        plus(&p, cell(3).center(), c, b);
        plus_small(&p, cell(4).center(), c, gy(0x191919));
        again(&p, cell(5), c);
        cross(&p, cell(6), s.3, c);
        eject(&p, cell(7).center(), c);
        tag_list(&p, cell(8).center(), c, b);
        tag_box(&p, cell(9).min + vec2(0.0, 6.0), [Tagged::None, Tagged::Some, Tagged::All][s.4 as usize]);
        color(&p, cell(10), Some(c), b);
        color(&p, cell(11), None, b);
        p.fill(cell(12), s.2, c);
        p.edge(cell(13), s.2, s.3, c);
        let (x, y) = (cell(14), s.5[2]);
        p.straight(pos2(x.min.x, x.min.y + y), pos2(x.max.x, x.min.y + y), s.3, c);
        played(&p, cell(15), cell(15).min.x + s.5[2], c);
    }

    #[test]
    fn as_before() {
        for seed in 0..80 {
            compare(seed, vec2(6.0 * SIZE, 3.0 * SIZE), &[vec2(20.0, 20.0)], |rng| {
                let mut color = || Color32::from_rgb(rng.gen(), rng.gen(), rng.gen());
                let two = (color(), color());
                (two.0, two.1, rng.gen_range(0..5) as f32, [1.0, 1.2, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(0..3), std::array::from_fn(|_| rng.gen_range(0..32) as f32 / 4.0))
            }, old_signs, new_signs);
        }
    }

    #[test]
    fn stripes_as_before() {
        let cells = |s: &(Vec<[f32; 3]>, Vec2), ui: &mut Ui, row: usize| s.0[row].iter().for_each(|w| drop(ui.allocate_exact_size(vec2(*w, 10.0 + w / 3.0), egui::Sense::hover())));
        for seed in 0..60 {
            // (egui takes the sizes of the picture before, so they stay the same here.)
            let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(1000 + seed);
            let rows: Vec<[f32; 3]> = (0..rng.gen_range(2..9)).map(|_| std::array::from_fn(|_| rng.gen_range(4..60) as f32)).collect();
            let look = (rows, vec2(rng.gen_range(0..20) as f32, rng.gen_range(0..8) as f32));
            let grid = || Grid::new("grid").num_columns(3);
            let within = |ui: &mut Ui, r: Rect, show: &dyn Fn(&mut Ui)| drop(ui.allocate_new_ui(egui::UiBuilder::new().max_rect(r), |ui| show(ui)));
            compare(seed, vec2(300.0, 300.0), &[vec2(20.0, 20.0)], |_| look.clone(), |s, ui, r| within(ui, r, &|ui| {
                grid().spacing(s.1).striped(true).show(ui, |ui| (0..s.0.len()).for_each(|i| {
                    cells(s, ui, i);
                    ui.end_row();
                }));
            }), |s, ui, r| within(ui, r, &|ui| striped(ui, grid(), s.1, |ui, rows| (0..s.0.len()).for_each(|i| {
                cells(s, ui, i);
                rows.end(ui);
            }))));
        }
    }
}
