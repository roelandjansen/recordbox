//! The rows of the trees as they were drawn before, for the comparison with the C library.

use super::{Look, Row, TreeIcon};
use crate::c_text::Texts;
use crate::theme::*;
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use crate::gui::Sense;
use crate::ui::Ui;

const TREE_FONT: f32 = 10.5;

pub fn row(ui: &mut Ui, r: &Row) -> crate::response::Response {
    match r.look {
        Look::Branch => tree_row(ui, r.indent, r.name, r.count, r.selected, r.sign, r.height),
        Look::Collection => collection_row(ui, r.name, (r.sign != TreeIcon::None).then_some(r.sign == TreeIcon::Open), r.indent, r.count, r.selected, r.height),
        Look::Column => cv_row(ui, r.name, r.sign, r.count, r.sign == TreeIcon::FolderClosed, r.selected, r.height),
    }
}

fn tree_row(ui: &mut Ui, d: f32, text: &str, count: Option<usize>, selected: bool, icon: TreeIcon, pitch: f32) -> crate::response::Response {
    let (rr, resp) = crate::c_react::space(ui, vec2(ui.available_width(), pitch), Sense::click_and_drag());
    let p = ui.painter();
    let bg = crate::ui_feel::sel_col(resp.id, selected, crate::ui_feel::hot_col(&resp, crate::ui_feel::outside(BG2), gy(0x262626)), ROW_SEL.c());
    // (A selected row keeps rekordbox's fixed blue and white text in Light: `ListViewer::findTextColour`.)
    let _sel_dark = crate::theme::dark_scope(selected);
    if selected || bg != BG2.c() {
        p.rect_filled(rr, 0.0, bg);
    }
    if selected {
        crate::ui_feel::focus_row(ui, rr, true);
    }
    let cy = rr.center().y;
    let ic = pos2(rr.min.x + 31.0 + d, cy);
    let col = if selected { WHITE } else { TREE_ICON };
    let mut tx = rr.min.x + 43.0 + d;
    match icon {
        TreeIcon::None => tx = rr.min.x + 28.0 + d,
        TreeIcon::Open | TreeIcon::Closed => {
            tree_arrow(p, pos2(rr.min.x + 15.0 + d, cy), icon == TreeIcon::Open, WHITE.c());
            tx = rr.min.x + 28.0 + d;
        }
        TreeIcon::FolderOpen | TreeIcon::FolderClosed => {
            tree_arrow(p, pos2(ic.x - 23.5, cy), icon == TreeIcon::FolderOpen, WHITE.c());
            tree_folder(p, ic, col.c());
        }
        TreeIcon::Note => tree_note(p, ic, col.c()),
        TreeIcon::Playlist => tree_list(p, ic, col.c(), bg),
        TreeIcon::Smart => tree_smart(p, ic + vec2(2.5, 2.5), col.c(), bg),
        TreeIcon::Device => tree_device(p, ic, col.c(), bg),
        TreeIcon::CuePlaylist => tree_cue_list(p, ic, col.c()),
        TreeIcon::AllSamples => {
            // Two sheets, one behind the other (`samplerAllSample_icon`).
            p.rect_filled(Rect::from_min_max(ic + vec2(-1.5, -1.0), ic + vec2(6.5, 5.5)), 0.0, col);
            p.rect_filled(Rect::from_min_max(ic + vec2(-6.5, -5.5), ic + vec2(2.0, 0.5)), 0.0, bg);
            p.rect_filled(Rect::from_min_max(ic + vec2(-6.0, -5.0), ic + vec2(1.5, 0.0)), 0.0, col);
            p.rect_filled(Rect::from_min_max(ic + vec2(-4.5, -3.0), ic + vec2(0.0, -2.0)), 0.0, bg);
        }
        TreeIcon::Capture => {
            // Scissors (`samplerCapture_icon`): two blades and two rings.
            p.line_segment([ic + vec2(-3.5, -5.0), ic + vec2(2.5, 2.5)], Stroke::new(1.3_f32, col));
            p.line_segment([ic + vec2(3.5, -5.0), ic + vec2(-2.5, 2.5)], Stroke::new(1.3_f32, col));
            p.circle_stroke(ic + vec2(-3.6, 3.6), 1.9, Stroke::new(1.2_f32, col));
            p.circle_stroke(ic + vec2(3.6, 3.6), 1.9, Stroke::new(1.2_f32, col));
        }
    }
    let name = p.measure(text.to_string(), rb(TREE_FONT), WHITE.c());
    let count = count.map(|c| p.measure(c.to_string(), rb(TREE_FONT), WHITE.c()));
    let (end, count_x) = match &count {
        Some(c) => count_place(tx + name.size().x, c.size().x, rr.max.x),
        None => (rr.max.x - if icon == TreeIcon::CuePlaylist { 114.0 } else { 4.0 }, 0.0),
    };
    let clip = p.with_clip_rect(Rect::from_min_max(pos2(tx - 1.0, rr.min.y), pos2(end.max(tx + 20.0), rr.max.y)));
    clip.put(pos2(tx, cy - name.size().y / 2.0), &name);
    if let Some(c) = count {
        p.put(pos2(count_x, cy - c.size().y / 2.0), &c);
    }
    resp
}

fn count_place(name_end: f32, count_width: f32, right: f32) -> (f32, f32) {
    const GAP: f32 = 6.0;
    let x = (name_end + GAP).clamp(right - 30.5 - count_width, right - 6.0 - count_width);
    (x - GAP, x)
}

fn collection_row(ui: &mut Ui, text: &str, arrow: Option<bool>, indent: f32, count: Option<usize>, selected: bool, pitch: f32) -> crate::response::Response {
    let (rr, resp) = crate::c_react::space(ui, vec2(ui.available_width(), pitch), Sense::click());
    let p = ui.painter();
    let bar = Rect::from_min_max(pos2(rr.min.x + 1.0, rr.min.y), pos2(rr.max.x - 1.0, rr.max.y));
    // (A selected row keeps rekordbox's fixed blue and white text in Light: `ListViewer::findTextColour`.)
    let _sel_dark = crate::theme::dark_scope(selected);
    let hov = crate::ui_feel::hover_fill_if(&resp, true, gy(0x262626)).unwrap_or(Color32::TRANSPARENT);
    let fill = crate::ui_feel::sel_col(resp.id, selected, hov, ROW_SEL.c());
    if fill.a() > 0 {
        p.rect_filled(bar, 0.0, fill);
    }
    if selected {
        crate::ui_feel::focus_row(ui, bar, true);
    }
    if let Some(open) = arrow {
        tree_arrow(p, pos2(rr.min.x + 9.0 + indent, rr.center().y), open, WHITE.c());
    }
    let tx = rr.min.x + 20.0 + indent;
    let right = if count.is_some() { rr.max.x - 40.0 } else { rr.max.x - 4.0 };
    p.with_clip_rect(Rect::from_min_max(pos2(tx - 1.0, rr.min.y), pos2(right, rr.max.y))).write(pos2(tx, rr.center().y), Align2::LEFT_CENTER, text, rb(TREE_FONT), WHITE.c());
    if let Some(c) = count {
        p.write(pos2(rr.max.x - 10.0, rr.center().y), Align2::RIGHT_CENTER, c.to_string(), rb(TREE_FONT), WHITE.c());
    }
    resp
}

fn cv_row(ui: &mut Ui, text: &str, icon: TreeIcon, count: Option<usize>, folder: bool, selected: bool, height: f32) -> crate::response::Response {
    let (rr, resp) = crate::c_react::space(ui, vec2(ui.available_width(), height), Sense::click());
    let p = ui.painter();
    let bg = crate::ui_feel::sel_col(resp.id, selected, crate::ui_feel::hot_col(&resp, crate::ui_feel::outside(BG2), gy(0x262626)), ROW_SEL.c());
    // (A selected row keeps rekordbox's fixed blue and white text in Light: `ListViewer::findTextColour`.)
    let _sel_dark = crate::theme::dark_scope(selected);
    if selected || bg != BG2.c() {
        p.rect_filled(rr, 0.0, bg);
    }
    let col = if selected { WHITE } else { TREE_ICON };
    let ic = pos2(rr.min.x + 11.0, rr.center().y);
    match icon {
        TreeIcon::Note => tree_note(p, ic, col.c()),
        TreeIcon::FolderClosed | TreeIcon::FolderOpen => tree_folder(p, ic, col.c()),
        TreeIcon::Smart => tree_smart(p, ic + vec2(2.5, 2.5), col.c(), bg),
        TreeIcon::CuePlaylist => tree_cue_list(p, ic, col.c()),
        _ => tree_list(p, ic, col.c(), bg),
    }
    let right = if folder { rr.max.x - 14.0 } else if count.is_some() { rr.max.x - 34.0 } else { rr.max.x - 4.0 };
    p.with_clip_rect(Rect::from_min_max(rr.min, pos2(right, rr.max.y)).intersect(ui.clip_rect())).write(pos2(rr.min.x + 22.0, rr.center().y), Align2::LEFT_CENTER, text, rb(TREE_FONT), WHITE.c());
    if folder {
        tree_arrow(p, pos2(rr.max.x - 8.0, rr.center().y), false, if selected { WHITE.c() } else { DIM.c() });
    } else if let Some(c) = count {
        p.write(pos2(rr.max.x - 6.0, rr.center().y), Align2::RIGHT_CENTER, c.to_string(), rb(TREE_FONT), WHITE.c());
    }
    resp
}

fn tree_arrow(p: &Painter, c: Pos2, open: bool, col: Color32) {
    let pts = if open {
        vec![c + vec2(-4.0, -3.25), c + vec2(4.0, -3.25), c + vec2(0.0, 3.25)]
    } else {
        vec![c + vec2(-3.25, -4.0), c + vec2(3.25, 0.0), c + vec2(-3.25, 4.0)]
    };
    p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
}

fn tree_note(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 11.5, 13.0);
    p.add(Shape::ellipse_filled(g.p(3.0, 10.3), vec2(3.0, 2.6), col));
    g.fill(p, 5.0, 0.0, 6.1, 10.3, col);
    p.add(Shape::line(vec![g.p(5.6, 0.4), g.p(8.2, 2.6), g.p(10.6, 5.2), g.p(8.4, 8.4)], Stroke::new(1.15_f32, col)));
}

fn tree_folder(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 12.0, 10.0);
    g.fill(p, 0.0, 2.0, 12.0, 10.0, col);
    p.add(Shape::convex_polygon(vec![g.p(1.06, 2.1), g.p(2.0, 0.0), g.p(5.0, 0.0), g.p(6.03, 2.1)], col, Stroke::NONE));
}

fn tree_list(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 10.0, 11.0);
    g.fill(p, 0.0, 0.0, 10.0, 11.0, col);
    for y in [2.0, 4.0, 6.0, 8.0] {
        g.fill(p, 2.0, y, 3.0, y + 1.0, bg);
        g.fill(p, 4.0, y, 8.0, y + 1.0, bg);
    }
}

fn tree_smart(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 15.0, 16.0);
    g.fill(p, 0.0, 0.0, 10.0, 11.0, col);
    for y in [2.0, 4.0, 6.0, 8.0] {
        g.fill(p, 2.0, y, 3.0, y + 1.0, bg);
        if y < 3.0 {
            g.fill(p, 4.0, y, 8.0, y + 1.0, bg);
        }
    }
    let gc = g.p(9.5, 10.47);
    p.circle_filled(gc, 6.3, bg);
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let d = vec2(a.sin(), -a.cos()) * 5.5;
        p.line_segment([gc - d, gc + d], Stroke::new(1.25_f32, col));
    }
    p.circle_filled(gc, 3.7, col);
    p.circle_filled(gc, 2.05, bg);
}

fn tree_device(p: &Painter, c: Pos2, col: Color32, bg: Color32) {
    let g = G::at(c, 8.0, 14.0);
    g.fill(p, 0.0, 6.0, 8.0, 14.0, col);
    g.fill(p, 1.0, 0.0, 7.0, 5.0, col);
    g.fill(p, 2.0, 1.0, 3.0, 3.0, bg);
    g.fill(p, 5.0, 1.0, 6.0, 3.0, bg);
}

fn tree_cue_list(p: &Painter, c: Pos2, col: Color32) {
    let g = G::at(c, 12.0, 13.0);
    // Frame: top, left, and what is left of the bottom and right edges.
    g.fill(p, 0.86, 1.36, 9.43, 3.07, col);
    g.fill(p, 0.86, 1.36, 1.71, 11.64, col);
    g.fill(p, 8.57, 1.36, 9.43, 5.89, col);
    g.fill(p, 0.86, 9.93, 5.3, 11.64, col);
    // Rows.
    g.fill(p, 1.71, 4.36, 8.57, 5.64, col);
    g.fill(p, 1.71, 6.93, 3.57, 8.64, col);
    p.add(Shape::convex_polygon(vec![g.p(4.75, 6.91), g.p(11.17, 6.91), g.p(7.96, 12.48)], col, Stroke::NONE));
}

/// Grid for a glyph of `w` x `h` skin units centred on `c` (1 unit = 1 pt).
struct G(Pos2);
impl G {
    fn at(c: Pos2, w: f32, h: f32) -> G {
        G(c - vec2(w, h) * 0.5)
    }
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.0 + vec2(x, y)
    }
    fn fill(&self, p: &Painter, x0: f32, y0: f32, x1: f32, y1: f32, c: Color32) {
        p.rect_filled(Rect::from_min_max(self.p(x0, y0), self.p(x1, y1)), 0.0, c);
    }
}
