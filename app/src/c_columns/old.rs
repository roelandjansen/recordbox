//! The names of the columns as they were drawn before, for the comparison with the C library. Their edges can be taken from
//! both sides here too, which was not so before. Moving a column never worked, so that is not here.

use super::{columns_control, columns_edge, Columns, NONE};
use crate::app::Col;
use crate::c_text::Texts;
use crate::theme::*;
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use crate::gui::Sense;
use crate::ui::Ui;

/// Track filter funnel (skin: brows_filter, 10 x 10).
fn funnel(p: &Painter, c: Pos2, col: Color32) {
    let g = |x: f32, y: f32| c - vec2(5.0, 5.0) + vec2(x, y);
    p.add(Shape::convex_polygon(vec![g(0.0, 0.0), g(10.0, 0.0), g(6.0, 4.8), g(4.0, 4.8)], col, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![g(4.0, 4.6), g(6.0, 4.6), g(6.0, 10.0), g(4.0, 8.0)], col, Stroke::NONE));
}

/// Sort arrow of a column header (skins: sortUp / sortDown), in a 12 pt box centred on `c`.
fn sort_arrow(p: &Painter, c: Pos2, up: bool, col: Color32) {
    let s = if up { 1.0 } else { -1.0 };
    let st = Stroke::new(1.2_f32, col);
    p.line_segment([c + vec2(0.0, -5.0 * s), c + vec2(0.0, 5.4 * s)], st);
    p.add(Shape::line(vec![c + vec2(-3.6, -1.2 * s), c + vec2(0.0, -4.8 * s), c + vec2(3.6, -1.2 * s)], st));
}

/// What was clicked, whether the filter was, the new width of a column, which one got it, and whether the mouse is over an edge.
pub fn show(t: &Columns, ui: &mut Ui, hr: Rect) -> (u32, bool, Option<(u32, f32)>, u32, bool) {
    let mut used = (NONE, false, None, NONE, false);
    let p = ui.painter().with_clip_rect(hr.intersect(ui.clip_rect()));
    p.rect_filled(hr, 0.0, BG2);
    let mut x = hr.min.x;
    let mut edges = Vec::new();
    for (i, (c, cw)) in t.items.iter().enumerate() {
        let cr = Rect::from_min_size(pos2(x, hr.min.y), vec2(*cw, hr.height()));
        x += cw;
        let resp = crate::c_react::at(ui, cr, ui.id().with(unsafe { columns_control(*c as u32) }), if *c == Col::Status { Sense::click() } else { Sense::click_and_drag() });
        p.rect_filled(Rect::from_min_max(pos2(cr.max.x - 1.0, cr.min.y), cr.max), 0.0, BG);
        if *c == Col::Status {
            p.rect_filled(Rect::from_min_max(pos2(cr.min.x + 29.0, cr.min.y), pos2(cr.min.x + 30.0, cr.max.y)), 0.0, BG);
            if t.attributes {
                let cell = Rect::from_min_size(cr.min, vec2(30.0, cr.height()));
                funnel(&p, pos2(cell.center().x, cell.center().y - 1.0), if t.filtered { TILE_ON.c() } else { DIM.c() });
                used.1 = resp.clicked() && resp.interact_pointer_pos().map_or(true, |at| at.x <= cell.max.x);
            }
            continue;
        }
        let sorted = t.sorted == *c;
        p.with_clip_rect(cr).write(pos2(cr.min.x + 7.0, cr.center().y), Align2::LEFT_CENTER, c.label(), rb(10.5), if sorted { TILE_ON.c() } else { WHITE.c() });
        if sorted {
            sort_arrow(&p.with_clip_rect(cr), pos2(cr.max.x - 14.0, cr.center().y), t.rising, TILE_ON.c());
        }
        if resp.clicked() {
            used.0 = i as u32;
        }
        edges.push((i as u32, *c, *cw, cr));
    }
    for (i, c, cw, cr) in edges {
        let hr2 = Rect::from_min_max(pos2(cr.max.x - 3.0, cr.min.y), pos2(cr.max.x + 3.0, cr.max.y));
        let h = crate::c_react::at(ui, hr2, ui.id().with(unsafe { columns_edge(c as u32) }), Sense::drag());
        used.4 |= h.hovered() || h.dragged();
        if h.dragged() {
            used.2 = Some((i, (cw + h.drag_delta().x).clamp(24.0, 800.0)));
        }
        if h.drag_stopped() {
            used.3 = i;
        }
    }
    used
}
