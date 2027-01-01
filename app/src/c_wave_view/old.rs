//! What belongs to the enlarged waveform as it was drawn before, for the comparison with the C library.

use super::{Form, State, View};
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_kit::Bars;
use crate::gui::old::{Painter, Shape};
use crate::gui::{pos2, vec2, Align2, Color32, Pos2, Rect, Stroke};
use crate::gui::FontId;
use crate::ui::Ui;

// (Their points are in the order of the C library, as it decides where triangles are split.)
fn fill(p: &Painter, points: Vec<Pos2>, c: Color32) {
    p.add(Shape::convex_polygon(points, c, Stroke::NONE));
}

/// `dir` = 1 at the top edge `y`, -1 at the bottom edge.
fn beat_cap(p: &Painter, x: f32, y: f32, dir: f32, col: Color32) {
    fill(p, vec![pos2(x, y + dir * 3.0), pos2(x + 1.5, y), pos2(x - 1.5, y)], col);
    p.rect_filled(Rect::from_two_pos(pos2(x - 0.5, y), pos2(x + 0.5, y + dir * 4.0)), 0.0, col);
}

fn bar_cap(p: &Painter, x: f32, y: f32, dir: f32, col: Color32) {
    fill(p, vec![pos2(x, y + dir * 4.0), pos2(x + 2.5, y), pos2(x - 2.5, y)], col);
}

fn downbeat(p: &Painter, white: Rect, vertical: bool) {
    let offset = if vertical { vec2(0., white.height()) } else { vec2(white.width(), 0.) };
    p.rect_filled(white, 0., Color32::WHITE);
    p.rect_filled(white.translate(offset), 0., Color32::BLACK);
}

fn level(v: &View, step: f64, levels: &[u8], t0: f64, t1: f64) -> Option<Color32> {
    if t0 < 0.0 || t0 > v.length {
        return None;
    }
    let a = (t0 / step) as usize;
    let b = ((t1 / step) as usize).max(a + 1);
    let lvl = levels.get(a.min(levels.len())..b.min(levels.len())).and_then(|s| s.iter().max().copied()).unwrap_or(0);
    (lvl > 0).then(|| hex(0x4FC3D9).gamma_multiply(0.35 + 0.65 * (lvl.min(4) as f32 / 4.0)))
}

pub fn show(v: &View, ui: &Ui, r: Rect) {
    if v.form == Form::Upright { upright(v, ui, r) } else { across(v, ui, r) }
}

fn across(v: &View, ui: &Ui, r: Rect) {
    let half_mode = matches!(v.form, Form::Up | Form::Down);
    let flip = v.form == Form::Down;
    let grid_edit = v.form == Form::Grid;
    let fy = |y: f32| if flip { r.min.y + r.max.y - y } else { y };
    let dir = if flip { -1.0f32 } else { 1.0 };
    let p = ui.painter_at(match v.form {
        Form::Up => Rect::from_min_max(r.min - vec2(0.0, 27.0), r.max + vec2(0.0, 0.5)),
        Form::Down => Rect::from_min_max(r.min - vec2(0.0, 0.5), r.max + vec2(0.0, 27.0)),
        _ => Rect::from_min_max(r.min - vec2(0.0, 20.0), r.max + vec2(0.0, 6.0)),
    });
    let (cx, pos) = (v.middle, v.position);
    let beat_x = |t: f64| {
        if v.steps {
            (v.zero + (t * 1000.).trunc() * v.scale / 1000.).floor() as f32 + 0.5
        } else {
            (cx - 0.5 + ((t - pos) * v.scale) as f32).round() + 0.5
        }
    };
    let t_of = |x: f32| pos + (x - cx) as f64 / v.scale;
    let x_of = |t: f64| cx + ((t - pos) * v.scale) as f32;
    if let Some((a, b)) = v.looped {
        p.rect_filled(Rect::from_min_max(pos2(x_of(a), r.min.y), pos2(x_of(b), r.max.y)), 0.0, LOOP.gamma_multiply(0.22));
        if v.edge != 0 {
            let x = x_of(if v.edge == 1 { a } else { b });
            p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(2.0_f32, LOOP));
            // (In the lower half it was at the marks of the beats.)
            let x = if v.edge == 1 { x } else { x - 26.0 };
            let tag = Rect::from_two_pos(pos2(x, fy(r.max.y - 13.0)), pos2(x + 26.0, fy(r.max.y)));
            p.rect_filled(tag, 0.0, LOOP);
            p.write(tag.center(), Align2::CENTER_CENTER, if v.edge == 1 { "IN" } else { "OUT" }, bold(8.5), Color32::BLACK);
        }
    }
    for c in &v.cues {
        if c.end > c.start {
            p.rect_filled(Rect::from_two_pos(pos2(x_of(c.start), fy(r.max.y - 6.0)), pos2(x_of(c.end), fy(r.max.y))), 0.0, LOOP.gamma_multiply(0.6));
        }
    }
    if !grid_edit {
        let (y0, y1) = if half_mode { (fy(r.min.y + 4.0), fy(r.max.y)) } else { (r.min.y + 5.0, r.max.y - 5.0) };
        for b in &v.beats {
            if half_mode && b.bar {
                continue;
            }
            let x = beat_x(b.time);
            p.line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(1.0_f32, hex(0x4C4C4C)));
        }
    }
    if matches!(v.state, State::Loads | State::Analyzes) {
        p.write(r.center() + vec2(60.0, 0.0), Align2::LEFT_CENTER, if v.state == State::Loads { "Loading…" } else { "Analyzing…" }, FontId::proportional(12.0), fixed(0x969696).c());
    }
    if let Some(levels) = &v.vocals {
        let mut x = r.min.x;
        let mut band = Bars::new();
        while x < r.max.x {
            if let Some(c) = level(v, levels.0, &levels.1, t_of(x), t_of(x + 1.0)) {
                band.rect(Rect::from_two_pos(pos2(x, fy(r.min.y + 5.0)), pos2(x + 1.0, fy(r.min.y + 7.0))), c);
            }
            x += 1.0;
        }
        band.paint(&p);
    }
    let hover = ui.ctx().pointer_latest_pos().filter(|_| crate::c_panel::mouse_near(ui, r.expand(8.0)));
    let (y0, y1) = if half_mode { (fy(r.max.y - 3.0), fy(r.max.y)) } else { (r.max.y + 2.0, r.max.y + 5.0) };
    for ph in &v.phrases {
        let (x0, x1) = (x_of(ph.start), x_of(ph.end));
        if x1 < r.min.x || x0 > r.max.x {
            continue;
        }
        let (left, right) = (x0.max(r.min.x) + 0.5, (x1.min(r.max.x) - 0.5).max(x0 + 1.0));
        // (Less than nothing was drawn as something.)
        if right > left {
            p.rect_filled(Rect::from_two_pos(pos2(left, y0), pos2(right, y1)), 0.0, ph.color);
        }
        let hovered = hover.map(|pp| pp.x >= x0 && pp.x < x1).unwrap_or(false);
        if (v.names || hovered) && x0 >= r.min.x - 60.0 {
            // (In the lower half it was 5.5 further in than in the upper one.)
            let top = if half_mode { fy(r.max.y - 9.0) - 5.5 } else { r.max.y - 16.0 };
            let tag = Rect::from_min_size(pos2(x0 + 1.0, top), vec2(ph.name.len() as f32 * 5.2 + 7.0, 11.0));
            p.rect_filled(tag, 1.0, ph.color);
            p.write(tag.center(), Align2::CENTER_CENTER, ph.name, FontId::proportional(8.5), Color32::BLACK);
        }
    }
    let gray = hex(0x7C7C7C);
    for b in &v.beats {
        let x = beat_x(b.time);
        if half_mode {
            if b.bar {
                bar_cap(&p, x, fy(r.min.y), dir, BAR_RED);
                if matches!(v.state, State::Comes | State::Ready) {
                    downbeat(&p, Rect::from_two_pos(pos2(x - 0.5, fy(r.min.y + 4.0)), pos2(x + 0.5, fy(r.max.y))), false);
                }
            } else {
                beat_cap(&p, x, fy(r.min.y), dir, gray);
            }
        } else if grid_edit {
            let (core, edge) = if b.bar { (hex(0xD43024), hex(0x450F0B)) } else { (hex(0x52B1E1), hex(0x04263A)) };
            let line = Rect::from_min_max(pos2(x - 0.5, r.min.y + 4.0), pos2(x + 0.5, r.max.y - 5.0));
            p.rect_filled(line.expand2(vec2(0.5, 0.0)), 0.0, edge);
            p.rect_filled(line, 0.0, core);
            let cap = if b.bar { bar_cap } else { beat_cap };
            cap(&p, x, r.min.y - 1.0, 1.0, if b.bar { BAR_RED } else { gray });
            cap(&p, x, r.max.y, -1.0, if b.bar { BAR_RED } else { gray });
        } else if b.bar {
            bar_cap(&p, x, r.min.y, 1.0, BAR_RED);
            bar_cap(&p, x, r.max.y, -1.0, BAR_RED);
            downbeat(&p, Rect::from_min_max(pos2(x - 0.5, r.min.y + 5.0), pos2(x + 0.5, r.max.y - 5.0)), false);
        } else {
            beat_cap(&p, x, r.min.y, 1.0, gray);
            beat_cap(&p, x, r.max.y, -1.0, gray);
        }
    }
    let loaded = v.state != State::Empty;
    if loaded && !v.count.is_empty() {
        let ly = if half_mode { fy(r.min.y + 6.5) } else { r.min.y - 10.2 };
        p.write(pos2(cx - 2.0, ly), Align2::RIGHT_CENTER, &v.count, bold(14.0), BEAT_BLUE.c());
    }
    for c in &v.cues {
        let x = x_of(c.start);
        if x < r.min.x - 20.0 || x > r.max.x + 20.0 {
            continue;
        }
        if c.letter != 0 {
            p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], Stroke::new(1.0_f32, c.color));
            let lr = if half_mode { Rect::from_center_size(pos2(x, fy(r.min.y - 6.0)), vec2(11.0, 11.0)) } else { Rect::from_min_size(pos2(x - 5.5, r.min.y - 10.5), vec2(11.0, 11.0)) };
            p.rect_filled(lr, 0.0, c.color);
            p.write(lr.center(), Align2::CENTER_CENTER, (c.letter as char).to_string(), FontId::proportional(10.0), Color32::BLACK);
        } else if half_mode {
            fill(&p, vec![pos2(x, fy(r.max.y - 7.2)), pos2(x + 6.0, fy(r.max.y)), pos2(x - 6.0, fy(r.max.y))], c.color);
        } else {
            let tip = pos2(x, r.max.y - 9.0);
            fill(&p, vec![tip, tip + vec2(6.0, 7.2), tip + vec2(-6.0, 7.2)], c.color);
        }
    }
    if !loaded {
        return;
    }
    let x = x_of(v.cue);
    let ph = if half_mode {
        fill(&p, vec![pos2(x, fy(r.max.y - 10.0)), pos2(x + 6.3, fy(r.max.y)), pos2(x - 6.3, fy(r.max.y))], CUE_MARK);
        Rect::from_two_pos(pos2(cx - 0.5, fy(r.min.y - 2.0)), pos2(cx + 0.5, fy(r.max.y)))
    } else {
        crate::icons_player::cue_tri(&p, pos2(x, r.max.y - 7.0), 11.5, CUE_MARK);
        Rect::from_min_max(pos2(cx - 0.5, r.min.y - 18.0), pos2(cx + 0.5, r.max.y + 4.0))
    };
    p.rect_filled(ph.expand2(vec2(1.0, 0.0)), 0.0, Color32::from_black_alpha(128));
    p.rect_filled(ph, 0.0, hex(0xE0E0E0));
}

fn upright(v: &View, ui: &Ui, lane: Rect) {
    let p = ui.painter_at(lane);
    let cy = v.middle;
    let (xl, xr) = (lane.min.x + 1.0, lane.max.x - 2.5);
    let y_of = |t: f64| cy + ((t - v.position) * v.scale) as f32;
    let t_of = |y: f32| v.position + (y - cy) as f64 / v.scale;
    if let Some((a, b)) = v.looped {
        p.rect_filled(Rect::from_min_max(pos2(xl, y_of(a)), pos2(xr, y_of(b))), 0.0, LOOP.gamma_multiply(0.22));
        if v.edge != 0 {
            let y = y_of(if v.edge == 1 { a } else { b });
            p.line_segment([pos2(xl, y), pos2(xr, y)], Stroke::new(2.0_f32, LOOP));
            // (It had no name.)
            let tag = Rect::from_min_size(pos2(xr - 26.0, if v.edge == 1 { y } else { y - 13.0 }), vec2(26.0, 13.0));
            p.rect_filled(tag, 0.0, LOOP);
            p.write(tag.center(), Align2::CENTER_CENTER, if v.edge == 1 { "IN" } else { "OUT" }, bold(8.5), Color32::BLACK);
        }
    }
    for c in &v.cues {
        if c.end > c.start {
            p.rect_filled(Rect::from_min_max(pos2(xr - 6.0, y_of(c.start)), pos2(xr, y_of(c.end))), 0.0, LOOP.gamma_multiply(0.6));
        }
    }
    let beat_y = |t: f64| (y_of(t) - 0.5).round() + 0.5;
    for b in &v.beats {
        // (Their gray was another one in Light, on the same black.)
        let y = beat_y(b.time);
        p.line_segment([pos2(xl + 5.0, y), pos2(xr - 5.0, y)], Stroke::new(1.0_f32, hex(0x4C4C4C)));
    }
    if matches!(v.state, State::Loads | State::Analyzes) {
        p.write(pos2((xl + xr) / 2.0, lane.center().y + 20.0), Align2::CENTER_CENTER, if v.state == State::Loads { "Loading…" } else { "Analyzing…" }, FontId::proportional(11.0), hex(0x969696));
    }
    if let Some(levels) = &v.vocals {
        let mut band = Bars::new();
        let mut y = lane.min.y;
        while y < lane.max.y {
            if let Some(c) = level(v, levels.0, &levels.1, t_of(y), t_of(y + 1.0)) {
                band.rect(Rect::from_min_max(pos2(xl + 5.0, y), pos2(xl + 7.0, y + 1.0)), c);
            }
            y += 1.0;
        }
        band.paint(&p);
    }
    let hover = ui.ctx().pointer_latest_pos().filter(|_| crate::c_panel::mouse_near(ui, lane));
    for ph in &v.phrases {
        let (y0, y1) = (y_of(ph.start), y_of(ph.end));
        if y1 < lane.min.y || y0 > lane.max.y {
            continue;
        }
        p.rect_filled(Rect::from_min_max(pos2(xr - 3.0, y0.max(lane.min.y) + 0.5), pos2(xr, (y1.min(lane.max.y) - 0.5).max(y0 + 1.0))), 0.0, ph.color);
        let hovered = hover.map(|pp| pp.y >= y0 && pp.y < y1).unwrap_or(false);
        if (v.names || hovered) && y0 >= lane.min.y - 12.0 {
            let tw = (ph.name.len() as f32 * 5.2 + 7.0).min(xr - xl - 8.0);
            let tag = Rect::from_min_size(pos2(xr - 4.0 - tw, y0 + 1.0), vec2(tw, 11.0));
            p.rect_filled(tag, 1.0, ph.color);
            p.write(tag.center(), Align2::CENTER_CENTER, ph.name, FontId::proportional(8.5), Color32::BLACK);
        }
    }
    let cap = |x: f32, y: f32, dir: f32, col: Color32, bar: bool| {
        if bar {
            fill(&p, vec![pos2(x + dir * 4.0, y), pos2(x, y + 2.5), pos2(x, y - 2.5)], col);
        } else {
            fill(&p, vec![pos2(x + dir * 3.0, y), pos2(x, y + 1.5), pos2(x, y - 1.5)], col);
            p.rect_filled(Rect::from_two_pos(pos2(x, y - 0.5), pos2(x + dir * 4.0, y + 0.5)), 0.0, col);
        }
    };
    for b in &v.beats {
        let y = beat_y(b.time);
        let col = if b.bar { BAR_RED } else { hex(0x7C7C7C) };
        cap(xl, y, 1.0, col, b.bar);
        cap(xr, y, -1.0, col, b.bar);
        if b.bar && matches!(v.state, State::Comes | State::Ready) {
            downbeat(&p, Rect::from_min_max(pos2(xl + 5.0, y - 0.5), pos2(xr - 5.0, y + 0.5)), true);
        }
    }
    for c in &v.cues {
        let y = y_of(c.start);
        if y < lane.min.y - 12.0 || y > lane.max.y + 12.0 {
            continue;
        }
        if c.letter != 0 {
            p.line_segment([pos2(xl, y), pos2(xr, y)], Stroke::new(1.0_f32, c.color));
            let lr = Rect::from_center_size(pos2(xl + 5.5, y), vec2(11.0, 11.0));
            p.rect_filled(lr, 0.0, c.color);
            p.write(lr.center(), Align2::CENTER_CENTER, (c.letter as char).to_string(), FontId::proportional(10.0), Color32::BLACK);
        } else {
            fill(&p, vec![pos2(xr - 7.2, y), pos2(xr, y + 6.0), pos2(xr, y - 6.0)], c.color);
        }
    }
    if v.state != State::Empty {
        let y = y_of(v.cue);
        fill(&p, vec![pos2(xr - 8.5, y), pos2(xr, y + 5.35), pos2(xr, y - 5.35)], CUE_MARK);
        let ph = Rect::from_min_max(pos2(lane.min.x, cy - 0.5), pos2(lane.max.x - 1.5, cy + 0.5));
        p.rect_filled(ph.expand2(vec2(0.0, 1.0)), 0.0, Color32::from_black_alpha(128));
        p.rect_filled(ph, 0.0, hex(0xE0E0E0));
    }
}

/// The cue whose marker is under `p`.
pub fn cue_at(v: &View, r: Rect, p: Pos2) -> Option<usize> {
    let (upright, flip) = (v.form == Form::Upright, v.form == Form::Down);
    let y = if flip { r.min.y + r.max.y - p.y } else { p.y };
    let (xl, xr) = (r.min.x + 1.0, r.max.x - 2.5);
    let mut best: Option<(f32, usize)> = None;
    for (n, c) in v.cues.iter().enumerate() {
        let at = v.middle + ((c.start - v.position) * v.scale) as f32;
        let d = (if upright { p.y } else { p.x } - at).abs();
        let hit = match (upright, c.letter != 0) {
            (true, true) => p.x >= xl && p.x <= xl + 12.0 && d <= 6.0,
            (true, false) => p.x >= xr - 9.0 && p.x <= xr + 1.0 && d <= 7.0,
            (false, true) => y >= r.min.y - 13.0 && y <= r.min.y && d <= 6.0,
            (false, false) => y >= r.max.y - 18.0 && y <= r.max.y && d <= 7.0,
        };
        if hit && best.map(|b| d < b.0).unwrap_or(true) {
            best = Some((d, n));
        }
    }
    best.map(|b| b.1)
}
