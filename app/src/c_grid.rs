//! Cells in rows and columns. Where they are is from the C library (c/ui/grid.h).

use crate::wake::Again as _;
use crate::c_controls::{area, with_mesh, Area, Paint};
use crate::keep::Keep as _;
use crate::c_label::Labels as _;
use crate::gui::{Align, Color32, Layout, UiBuilder, Vec2};
use crate::context::Context;
use crate::response::Response;
use crate::ui::{Ui, Widget};
use std::hash::Hash;

const COLUMNS: usize = 8;
const ROWS: usize = 128;

/// See struct grid_look.
#[repr(C)]
#[derive(Clone, Copy)]
struct Look {
    columns: u32,
    between: Vec2,
    least: Vec2,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Sizes {
    column: [f32; COLUMNS],
    row: [f32; ROWS],
    cell: [[f32; COLUMNS]; ROWS],
    columns: u32,
    rows: u32,
}

/// See struct grid.
#[repr(C)]
#[derive(Clone, Copy)]
struct Raw {
    look: Look,
    room: Area,
    before: Sizes,
    now: Sizes,
    shown: bool,
    measured: bool,
    open: bool,
    column: u32,
    row: u32,
    x: f32,
    y: f32,
    all: Area,
    ends: [f32; ROWS],
}

extern "C" {
    fn grid_begin(g: *mut Raw, room: Area, look: *const Look) -> bool;
    fn grid_cell(g: *const Raw) -> Area;
    fn grid_put(g: *mut Raw, width: f32, height: f32);
    fn grid_end_row(g: *mut Raw);
    fn grid_end(g: *mut Raw) -> bool;
    fn grid_stripes(p: *const Paint, g: *const Raw, color: Color32);
}

// SAFETY, for all of these: C only works with what it is given, and any numbers will do.

/// The cells that are being shown.
pub struct Cells<'a> {
    raw: Box<Raw>,
    ui: &'a mut Ui,
}

impl Cells<'_> {
    /// Shows something in the next cell.
    pub fn cell<R>(&mut self, show: impl FnOnce(&mut Ui) -> R) -> R {
        let at = crate::c_panel::rect(unsafe { grid_cell(&*self.raw) });
        let mut ui = self.ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Min)));
        let done = show(&mut ui);
        let size = ui.min_size();
        unsafe { grid_put(&mut *self.raw, size.x, size.y) };
        done
    }

    pub fn text(&mut self, label: impl Into<crate::c_label::Label>) -> Response {
        self.cell(|ui| ui.put_text(label))
    }

    pub fn add(&mut self, control: impl Widget) -> Response {
        self.cell(|ui| ui.add(control))
    }

    /// Several things after each other.
    pub fn line<R>(&mut self, show: impl FnOnce(&mut Ui) -> R) -> R {
        self.cell(|ui| ui.horizontal(show).inner)
    }

    pub fn ctx(&self) -> &Context {
        self.ui.ctx()
    }

    pub fn end_row(&mut self) {
        unsafe { grid_end_row(&mut *self.raw) }
    }
}

pub struct Grid {
    name: crate::gui::Id,
    look: Look,
    least_width: Option<f32>,
    striped: bool,
}

impl Grid {
    /// The last of the columns has all the room to the right.
    pub fn new(name: impl Hash, columns: u32, between: Vec2) -> Self {
        Grid { name: crate::gui::Id::new(name), look: Look { columns, between, least: Vec2::ZERO }, least_width: None, striped: false }
    }

    /// No column is narrower.
    pub fn least_width(self, width: f32) -> Self {
        Grid { least_width: Some(width), ..self }
    }

    /// Every other row is on a ground of its own.
    pub fn striped(self) -> Self {
        Grid { striped: true, ..self }
    }

    pub fn show<R>(mut self, ui: &mut Ui, show: impl FnOnce(&mut Cells) -> R) -> R {
        let id = ui.make_persistent_id(self.name);
        let least = ui.spacing().interact_size;
        self.look.least = Vec2::new(self.least_width.unwrap_or(least.x), least.y);
        // SAFETY: all of it is numbers, for which zero will do.
        let mut raw = ui.kept(|k| k.take::<Box<Raw>>(id)).unwrap_or_else(|| Box::new(unsafe { std::mem::zeroed() }));
        let room = ui.available_rect_before_wrap();
        let mut around = UiBuilder::new().max_rect(room);
        if !unsafe { grid_begin(&mut *raw, area(room), &self.look) } {
            // This picture is only to measure it; as nobody should see that, it is done again at once.
            if ui.is_visible() {
                ui.ctx().request_discard();
            }
            around = around.sizing_pass().invisible();
        }
        let ctx = ui.ctx().clone();
        let (raw, done) = ui.allocate_new_ui(around, |ui| {
            let ground = ui.painter().place();
            let mut cells = Cells { raw, ui };
            let done = show(&mut cells);
            let mut raw = cells.raw;
            if unsafe { grid_end(&mut *raw) } {
                ctx.again();
            }
            if self.striped {
                let color = ui.visuals().faint_bg_color;
                ui.painter().mesh_at(ground, with_mesh(ctx.pixels_per_point(), |p| unsafe { grid_stripes(&p, &*raw, color) }).0);
            }
            ui.expand_to_include_rect(crate::c_panel::rect(raw.all));
            (raw, done)
        }).inner;
        ctx.kept(|k| k.set(id, raw));
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::{vec2, Rect};
    use crate::gui::Sense;
    use rand::{Rng, SeedableRng};

    /// The places of the cells and of what is below, in three pictures. In the last some of the cells have other sizes.
    fn places(own: bool, columns: usize, sizes: &[Vec<Vec2>], between: Vec2, least: f32) -> Vec<Vec<Rect>> {
        let ctx = Context::default();
        (0..5).map(|n| {
            let mut seen = Vec::new();
            let input = crate::gui::RawInput { screen_rect: Some(Rect::from_min_size(crate::gui::Pos2::ZERO, vec2(900.0, 900.0))), ..Default::default() };
            let size = |s: Vec2| if n >= 3 && s.x > 60.0 { s + vec2(7.0, 5.0) } else { s };
            drop(ctx.run(input, |ctx| crate::c_main_view::whole(ctx, |ui| {
                seen.clear();
                ui.add_space(13.0);
                if own {
                    Grid::new("g", columns as u32, between).least_width(least).show(ui, |g| for row in sizes {
                        for s in row {
                            seen.push(g.cell(|ui| ui.allocate_exact_size(size(*s), Sense::hover()).0));
                            seen.push(g.cell(|ui| ui.available_rect_before_wrap()));
                        }
                        g.end_row();
                    });
                } else {
                    ui.egui(|ui| egui::Grid::new("g").num_columns(columns).spacing(between).min_col_width(least).show(ui, |ui| for row in sizes {
                        for s in row {
                            seen.push(ui.allocate_exact_size(size(*s).into(), Sense::hover().into()).0.into());
                            seen.push(ui.available_rect_before_wrap().into());
                            ui.allocate_exact_size(Vec2::ZERO.into(), Sense::hover().into());
                        }
                        ui.end_row();
                    }));
                }
                seen.push(ui.allocate_exact_size(vec2(5.0, 5.0), Sense::hover()).0);
            })));
            seen
        }).collect()
    }

    #[test]
    fn as_before() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        for seed in 0..200 {
            let columns = rng.gen_range(1..4);
            let sizes: Vec<Vec<Vec2>> = (0..rng.gen_range(1..12)).map(|_| (0..columns).map(|_| vec2(rng.gen_range(4..90) as f32, rng.gen_range(8..40) as f32)).collect()).collect();
            let (between, least) = (vec2(rng.gen_range(0..20) as f32, rng.gen_range(0..9) as f32), rng.gen_range(0..60) as f32);
            let [old, new] = [false, true].map(|own| places(own, columns * 2, &sizes, between, least));
            // (The one after a change of the sizes is half way in both, each in its own way.)
            for n in [0, 1, 2, 4] {
                assert_eq!(old[n].len(), new[n].len());
                for (i, (a, b)) in old[n].iter().zip(&new[n]).enumerate() {
                    // What is free is asked at the top of the row there; the height that is left does not matter.
                    let free = i % 2 == 1 && i + 1 < old[n].len();
                    let far = if free { ((a.min.x - b.min.x).abs()).max((a.max.x - b.max.x).abs()) } else { (a.min - b.min).length().max((a.max - b.max).length()) };
                    assert!(far < 0.05, "{seed} picture {n} cell {i}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn many_rows_and_none() {
        let ctx = Context::default();
        for rows in [0, 1, 300, 0] {
            for _ in 0..2 {
                let mut last = 0.0;
                drop(ctx.run(Default::default(), |ctx| crate::c_main_view::whole(ctx, |ui| {
                    Grid::new("g", 2, vec2(4.0, 2.0)).striped().show(ui, |g| for _ in 0..rows {
                        g.cell(|ui| ui.allocate_exact_size(vec2(20.0, 30.0), Sense::hover()));
                        g.end_row();
                    });
                    last = ui.cursor().min.y;
                })));
                assert!(last >= rows as f32 * 32.0 - 2.0, "{rows} {last}");
            }
        }
    }
}
