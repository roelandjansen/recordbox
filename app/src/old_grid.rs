//! What the tab GRID showed before c/ui/strip_grid.h, for its tests.

use super::{Grid, CLEAR, CUT, DOUBLE, EXPAND, FIRST_BEAT, HALVE, LEFT, LOCK, METRONOME, PARTIAL, PHRASE, REDO, RIGHT, SHRINK, TAP, UNDO, VOLUME, WHOLE};
use crate::c_strip::{MENU, QUANTIZE};
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_player::{button, icon_button, lighten, seg_button};
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke};
use crate::response::Response;
use crate::ui::Ui;

/// Icons of the GRID panel, drawn after the original skin's 30 × 30 pt buttons
/// (Grid_Export_Button_*): `m` maps a point of that 30 pt square into the button.
#[derive(Clone, Copy, PartialEq)]
enum GridIcon {
    MoveLeft,
    MoveRight,
    Narrow,
    Wide,
    Double,
    Half,
    Center,
    Whole,
    FromCurrent,
    Undo,
    Redo,
    Metronome(bool),
    Volume(u8),
    Lock(bool),
}

const SKIN_BLUE: Color32 = hex(0x0096FF);

fn grid_icon(p: &Painter, r: Rect, icon: GridIcon, c: Color32) {
    let k = r.height() / 30.0;
    let m = |x: f32, y: f32| pos2(r.center().x + (x - 15.0) * k, r.center().y + (y - 15.0) * k);
    let tri = |a: Pos2, b: Pos2, d: Pos2, col: Color32| {
        p.add(Shape::convex_polygon(vec![a, b, d], col, Stroke::NONE));
    };
    // Three thin beat lines starting at x (3 pt apart).
    let bars = |x: f32, y0: f32, y1: f32, col: Color32| {
        for i in 0..3 {
            let xx = x + 3.0 * i as f32 + 0.5;
            p.line_segment([m(xx, y0), m(xx, y1)], Stroke::new(1.0_f32, col));
        }
    };
    let grey = gy(0x646464);
    match icon {
        GridIcon::MoveLeft => {
            tri(m(5.0, 15.0), m(10.0, 12.0), m(10.0, 18.0), c);
            bars(15.0, 9.0, 21.0, grey.into());
        }
        GridIcon::MoveRight => {
            tri(m(25.0, 15.0), m(20.0, 18.0), m(20.0, 12.0), c);
            bars(8.0, 9.0, 21.0, grey.into());
        }
        GridIcon::Narrow => {
            // Arrows pointing in at the beat lines.
            tri(m(9.0, 15.0), m(4.0, 18.0), m(4.0, 12.0), c);
            tri(m(22.0, 15.0), m(27.0, 12.0), m(27.0, 18.0), c);
            bars(12.0, 9.0, 21.0, grey.into());
        }
        GridIcon::Wide => {
            tri(m(4.0, 15.0), m(9.0, 12.0), m(9.0, 18.0), c);
            tri(m(27.0, 15.0), m(22.0, 18.0), m(22.0, 12.0), c);
            bars(12.0, 9.0, 21.0, grey.into());
        }
        GridIcon::Double | GridIcon::Half => {
            // Three beat lines, a multiplication cross and "2" (Double) or "1/2" as a stacked
            // fraction (Half), where the skin's artwork has them.
            let half = icon == GridIcon::Half;
            let dx = if half { -1.0 } else { 0.0 };
            bars(4.0 + dx, 9.0, 21.0, grey.into());
            let xs = Stroke::new(1.6 * k, c);
            p.line_segment([m(13.9 + dx, 12.4), m(18.1 + dx, 17.6)], xs);
            p.line_segment([m(18.1 + dx, 12.4), m(13.9 + dx, 17.6)], xs);
            if half {
                crate::painter::Painter::of(p).write(m(23.0, 8.3), Align2::CENTER_CENTER, "1", caps(9.8 * k), c);
                p.rect_filled(Rect::from_min_max(m(20.0, 14.0), m(27.0, 15.0)), 0.0, c);
                crate::painter::Painter::of(p).write(m(23.3, 20.8), Align2::CENTER_CENTER, "2", caps(11.2 * k), c);
            } else {
                crate::painter::Painter::of(p).write(m(24.1, 14.0), Align2::CENTER_CENTER, "2", caps(12.0 * k), c);
            }
        }
        GridIcon::Center => {
            // A beat line, white above and red below, as beats are marked on the waveform.
            p.rect_filled(Rect::from_min_max(m(14.0, 7.0), m(16.0, 15.0)), 0.0, c);
            p.rect_filled(Rect::from_min_max(m(14.0, 15.0), m(16.0, 23.0)), 0.0, hex(0xFA0000));
        }
        GridIcon::Whole | GridIcon::FromCurrent => {
            bars(5.0, 10.0, 20.0, if icon == GridIcon::Whole { c } else { gy(0x4B4B4B).into() });
            bars(18.0, 10.0, 20.0, c);
            tri(m(15.0, 9.0), m(13.0, 6.0), m(17.0, 6.0), grey.into());
            tri(m(15.0, 21.0), m(17.0, 24.0), m(13.0, 24.0), grey.into());
        }
        GridIcon::Undo | GridIcon::Redo => {
            // A three-quarter turn with an arrow head at its open end (mirrored for Redo).
            let sgn = if icon == GridIcon::Undo { 1.0 } else { -1.0 };
            let mm = |x: f32, y: f32| m(15.0 + sgn * (x - 15.0), y);
            let mut pts = vec![];
            for i in 0..=16 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / 16.0 * std::f32::consts::PI;
                pts.push(mm(13.6 + a.cos() * 4.6, 15.0 + a.sin() * 4.2));
            }
            // The skin draws Undo / Redo in #969696.
            let c = if c == OFF { c } else { gy(0x969696).into() };
            p.add(Shape::line(pts, Stroke::new(1.7 * k / 0.8, c)));
            p.add(Shape::convex_polygon(vec![mm(9.0, 10.8), mm(13.6, 7.9), mm(13.6, 13.7)], c, Stroke::NONE));
        }
        GridIcon::Metronome(on) => {
            // The skin's glyph (Grid_Export_Button_Metronome, 29 x 30): a base, a short post at
            // the left, a pendulum leaning right, a top bar and a rounded column at the right;
            // white (blue while it ticks), as reference 03 shows it.
            let col = if c == OFF { c } else if on { SKIN_BLUE } else { WHITE.c().into() };
            let quad = |pts: [(f32, f32); 4]| {
                p.add(Shape::convex_polygon(pts.iter().map(|(x, y)| m(*x, *y)).collect(), col, Stroke::NONE));
            };
            quad([(8.989, 18.257), (20.0, 18.257), (20.0, 22.0), (8.989, 22.0)]);
            quad([(8.989, 12.341), (11.75, 16.386), (11.75, 18.257), (8.989, 18.257)]);
            quad([(9.0, 7.965), (10.833, 7.029), (16.333, 18.257), (14.5, 18.257)]);
            quad([(12.667, 7.029), (17.099, 7.010), (17.25, 8.901), (13.583, 8.901)]);
            quad([(18.167, 14.515), (20.0, 14.515), (20.0, 18.257), (18.167, 18.257)]);
            let bez = |a: (f32, f32), b: (f32, f32), c2: (f32, f32), d: (f32, f32), t: f32| {
                let u = 1.0 - t;
                (u * u * u * a.0 + 3.0 * u * u * t * b.0 + 3.0 * u * t * t * c2.0 + t * t * t * d.0, u * u * u * a.1 + 3.0 * u * u * t * b.1 + 3.0 * u * t * t * c2.1 + t * t * t * d.1)
            };
            let mut mesh = crate::gui::Mesh::default();
            let n = 10;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let o = bez((17.099, 7.010), (17.927, 7.010), (20.0, 7.172), (20.0, 14.515), t);
                let q = bez((17.25, 8.901), (17.481, 8.901), (18.166, 8.388), (18.167, 14.515), t);
                mesh.colored_vertex(m(o.0, o.1), col);
                mesh.colored_vertex(m(q.0, q.1), col);
                if i > 0 {
                    let j = (2 * i) as u32;
                    mesh.add_triangle(j - 2, j - 1, j);
                    mesh.add_triangle(j - 1, j + 1, j);
                }
            }
            p.add(Shape::mesh(mesh.into()));
        }
        GridIcon::Volume(v) => {
            for (i, (x, y0, y1)) in [(9.0, 12.0, 17.0), (13.0, 10.0, 19.0), (17.0, 8.0, 22.0)].iter().enumerate() {
                p.rect_filled(Rect::from_min_max(m(*x, *y0), m(*x + 2.0, *y1)), 0.0, if c == OFF { c } else if (i as u8) < v { SKIN_BLUE } else { WHITE.c().into() });
            }
        }
        GridIcon::Lock(on) => {
            let col = if c == OFF { c } else if on { hex(0x007DE1) } else { WHITE.c() };
            let body = Rect::from_min_max(m(9.0, 14.0), m(21.0, 23.0));
            p.rect_filled(body, 1.0, col);
            let mut pts = vec![];
            // Closed shackle when locked, swung open when not.
            let (cx, lift) = if on { (15.0, 0.0) } else { (15.0, -2.5) };
            for i in 0..=12 {
                let a = std::f32::consts::PI + i as f32 * std::f32::consts::PI / 12.0;
                pts.push(m(cx + a.cos() * 4.0, 11.0 + lift + a.sin() * 4.5));
            }
            let mut line = vec![m(cx - 4.0, 14.0)];
            line.extend(pts);
            if on {
                line.push(m(cx + 4.0, 14.0));
            }
            p.add(Shape::line(line, Stroke::new(1.8 * k / 0.8, col)));
            p.circle_filled(m(15.0, 18.0), 1.4 * k / 0.8, Color32::BLACK);
        }
    }
}

/// Returns what was clicked.
pub fn grid_strip(ui: &mut Ui, s: Rect, g: &Grid, field: impl FnOnce(&mut Ui, Rect)) -> u32 {
    let mut done = 0;
    let p = ui.painter().clone();
    let y = s.min.y + 24.0;
    let (locked, loaded, fc) = (g.locked, g.loaded, g.partial);
    let x_of = |x: f32| crate::ui_player::sx(s, x);
    p.write(pos2(x_of(173.0), s.min.y + 6.0), Align2::LEFT_CENTER, "GRID EDIT", caps(8.8), WHITE.c());
    let mut ib = |ui: &mut Ui, x: f32, id: u32, icon: GridIcon, dim: bool| {
        let r = Rect::from_min_size(pos2(x_of(x), y - 12.0), vec2(24.0, 24.0));
        let resp = icon_button(ui, r, &format!("g{id}"), Some(if dim { gy(0x212121) } else { BTN.c() }), |p, r, c| grid_icon(p, r.expand2(vec2(2.0, 0.0)), icon, if loaded && !dim { c.into() } else { OFF.c().into() }));
        if resp.clicked() && (id != FIRST_BEAT || !dim) {
            done = id;
        }
    };
    ib(ui, 173.0, FIRST_BEAT, GridIcon::Center, fc || locked);
    let r = Rect::from_min_max(pos2(x_of(207.0), y - 12.0), pos2(x_of(257.0), y + 12.0));
    p.rect_filled(r, 2.0, gy(0x0F0F0F));
    field(ui, r);
    let r = Rect::from_min_size(pos2(x_of(262.0), y - 12.0), vec2(24.0, 24.0));
    let tap = button(ui, r, "gtap", "TAP", gy(0x212121), if loaded { gy(0x969696) } else { gy(0x505050) }, 8.5).clicked();
    ib(ui, 296.0, LEFT, GridIcon::MoveLeft, fc || locked || !loaded);
    ib(ui, 325.0, RIGHT, GridIcon::MoveRight, fc || locked || !loaded);
    ib(ui, 359.0, EXPAND, GridIcon::Wide, locked);
    ib(ui, 388.0, SHRINK, GridIcon::Narrow, locked);
    ib(ui, 422.0, DOUBLE, GridIcon::Double, false);
    ib(ui, 451.0, HALVE, GridIcon::Half, false);
    ib(ui, 485.0, WHOLE, GridIcon::Whole, fc);
    ib(ui, 514.0, PARTIAL, GridIcon::FromCurrent, !fc);
    ib(ui, 548.0, UNDO, GridIcon::Undo, !g.can_undo);
    ib(ui, 577.0, REDO, GridIcon::Redo, !g.can_redo);
    ib(ui, 605.0, METRONOME, GridIcon::Metronome(g.metronome), false);
    ib(ui, 634.0, VOLUME, GridIcon::Volume(g.volume), false);
    ib(ui, 663.0, LOCK, GridIcon::Lock(locked), false);
    if tap {
        done = TAP;
    }

    let has = g.phrase.is_some();
    let ink = if has { WHITE.c() } else { gy(0x505050) };
    p.write(pos2(x_of(880.0), s.min.y + 6.0), Align2::LEFT_CENTER, "PHRASE EDIT", caps(8.8), if has { WHITE.c() } else { gy(0x787878) });
    let pb = |x0: f32, x1: f32| Rect::from_min_max(pos2(x_of(x0), y - 8.5), pos2(x_of(x1), y + 8.5));
    let flat = |ui: &mut Ui, r: Rect, id: &str, label: &str, col: Color32| -> Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click().into());
        ui.painter().rect_filled(r, 2.0, crate::ui_feel::hl_if(&resp, col == WHITE, gy(0x212121), lighten(gy(0x212121))));
        ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(8.8), col);
        resp
    };
    if flat(ui, pb(880.0, 930.5), "phcut", "CUT", ink.into()).clicked() && has {
        done = CUT;
    }
    let lr = pb(940.0, 1020.0);
    let lresp = crate::c_react::at(ui, lr, ui.id().with("phkind"), Sense::click().into());
    p.rect_filled(lr, 2.0, gy(0x212121));
    if let Some(name) = g.phrase {
        p.with_clip_rect(lr).write(pos2(lr.min.x + 8.0, lr.center().y), Align2::LEFT_CENTER, name, FontId::proportional(11.0).into(), WHITE.c());
    }
    crate::c_marks::arrow_down(&p, pos2(lr.max.x - 10.0, lr.center().y), 1.0, if has { WHITE.c() } else { gy(0x505050) });
    if lresp.clicked() {
        done = PHRASE;
    }
    let edited = g.phrases_edited;
    if flat(ui, pb(1030.0, 1080.5), "phclear", "CLEAR", if edited { WHITE.c().into() } else { gy(0x505050).into() }).clicked() && edited {
        done = CLEAR;
    }
    if seg_button(ui, Rect::from_center_size(pos2(x_of(1222.5), y), vec2(33.0, 20.0)), "quant", "Q", g.quantize).clicked() {
        done = QUANTIZE;
    }
    let r = Rect::from_center_size(pos2(x_of(1259.5), y - 0.5), vec2(21.0, 21.0));
    if icon_button(ui, r, "stripmenu", Some(BTN.c()), |p, r, c| crate::icons_player::menu(p, r.center(), 1.625, c)).clicked() {
        done = MENU;
    }
    done
}
