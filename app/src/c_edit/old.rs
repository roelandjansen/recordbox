//! EDIT mode as it was drawn before, for the comparison with the C library. What was wrong is right here too: a loop shows
//! as long as any of it is there, the arrow of the open zoom points down, and the signs of the zoom and of the bin differ.

use super::*;
use crate::c_text::Texts;
use crate::theme::*;
use crate::ui_kit::{self as kit, Bars};
use egui::StrokeKind;
use crate::gui::old::{Painter, Shape};
use crate::gui::{vec2, Align2, Stroke};
use crate::gui::Sense;
use crate::response::Response;

const ICON: Color32 = hex(0x969696);
const ICON_OVER: Color32 = hex(0xAFAFAF);
const ICON_DOWN: Color32 = hex(0x7D7D7D);
const BAR: Color32 = hex(0x191919);
const FRAME: Color32 = hex(0x323232);
const TAB_TEXT: Color32 = hex(0xAFAFAF);
const CURSOR: Color32 = hex(0x007DE1);
const SEL: Color32 = hex(0x40A0FF);

fn em(juce: f32) -> f32 {
    juce * 0.895
}

fn st(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}

/// The controls that were clicked.
type Clicked = Vec<u32>;

fn note(done: &mut Clicked, id: u32, r: &Response) {
    if r.clicked() {
        done.push(id);
    }
}

fn icon(p: &Painter, name: &str, r: Rect, c: Color32) {
    let (l, t, rt, b, m) = (r.min.x, r.min.y, r.max.x, r.max.y, r.center());
    match name {
        "play" => {
            p.add(Shape::convex_polygon(vec![pos2(l, t), pos2(rt, m.y), pos2(l, b)], c, Stroke::NONE));
        }
        "pause" => {
            p.rect_filled(Rect::from_min_max(pos2(l, t), pos2(l + r.width() * 0.36, b)), 0.0, c);
            p.rect_filled(Rect::from_min_max(pos2(rt - r.width() * 0.36, t), pos2(rt, b)), 0.0, c);
        }
        "stop" => {
            p.rect_filled(r, 0.0, c);
        }
        "head" => {
            p.rect_filled(Rect::from_min_max(pos2(l, t), pos2(l + 1.0, b)), 0.0, c);
            p.add(Shape::convex_polygon(vec![pos2(rt, t), pos2(rt, b), pos2(l + 2.0, m.y)], c, Stroke::NONE));
        }
        "loop" => {
            p.rect_stroke(r.shrink2(vec2(3.0, 2.5)), 5.0, st(2.5, c), StrokeKind::Middle);
        }
        "zoom_in" | "zoom_out" => {
            let k = r.width() / 12.0;
            let at = |x: f32, y: f32| m + vec2(x * k, y * k);
            p.circle_stroke(at(-0.5, -1.0), 4.075 * k, st(0.85 * k, c));
            p.line_segment([at(3.0, 2.5), at(5.5, 5.0)], st(0.9 * k, c));
            p.line_segment([at(-3.0, -1.0), at(2.0, -1.0)], st(0.75 * k, c));
            if name == "zoom_in" {
                p.line_segment([at(-0.5, -3.5), at(-0.5, 1.5)], st(0.75 * k, c));
            }
        }
        _ => {
            let at = |x: f32, y: f32| pos2(l + x, t + y);
            p.add(Shape::line(vec![at(1.6, 4.0), at(2.4, 16.4), at(11.6, 16.4), at(12.4, 4.0)], st(1.2, c)));
            p.add(Shape::line(vec![at(4.5, 3.0), at(4.5, 0.8), at(9.5, 0.8), at(9.5, 3.0)], st(1.2, c)));
            p.line_segment([at(0.0, 3.5), at(14.0, 3.5)], st(1.2, c));
            p.line_segment([at(5.2, 6.5), at(5.2, 14.0)], st(1.0, c));
            p.line_segment([at(8.8, 6.5), at(8.8, 14.0)], st(1.0, c));
        }
    }
}

fn icon_btn(ui: &Ui, r: Rect, key: impl std::hash::Hash, name: &str, enabled: bool, lit: Option<Color32>) -> Response {
    let resp = crate::c_react::at(ui, r.expand(3.0), ui.id().with(("edit_icon", key)), if enabled { Sense::click() } else { Sense::hover() });
    let base = lit.unwrap_or(ICON);
    let col = if !enabled {
        base.gamma_multiply(0.4)
    } else if lit.is_some() {
        crate::ui_feel::face(&resp, base, Color32::from_rgb(base.r().saturating_add(40), base.g().saturating_add(40), base.b().saturating_add(40)), base.gamma_multiply(0.8))
    } else {
        crate::ui_feel::face(&resp, base, ICON_OVER, ICON_DOWN)
    };
    icon(ui.painter(), name, r, col);
    resp
}

fn tab(ui: &Ui, r: Rect, text: &str, front: bool, text_dy: f32) {
    let p = ui.painter();
    let fill = if front { FRAME } else { BAR };
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x - 20.0, r.max.y)), 0.0, fill);
    p.add(Shape::convex_polygon(vec![pos2(r.max.x - 20.0, r.min.y), r.right_bottom(), pos2(r.max.x - 20.0, r.max.y)], fill, Stroke::NONE));
    let tracking = match text {
        "PALETTE" => 0.136,
        "EDIT" => 0.08,
        "BROWSER" => 0.25,
        "BEAT SELECT" => 0.106,
        _ => 0.08,
    };
    let g = kit::galley(ui, text, rb(10.5), TAB_TEXT, tracking);
    p.put(pos2(r.min.x + 15.0, r.center().y + text_dy - g.size().y / 2.0), &g);
}

pub fn bar(b: &Bar, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let p = ui.painter().clone();
    p.rect_filled(r, 0.0, BAR);
    let cy = r.min.y + 15.0;
    let combo = Rect::from_min_size(r.min + vec2(18.0, 4.0), vec2(400.0, 22.0));
    let g = kit::galley(ui, &b.name, caps(em(16.0)), WHITE.c(), 0.0);
    p.put(pos2(combo.min.x + 6.1, cy - g.size().y / 2.0 - 0.5), &g);
    crate::c_marks::arrow_down(&p, pos2(combo.max.x - 4.25, cy + 0.5), 1.0, WHITE.c());
    note(&mut done, super::bar::PROJECT, &crate::c_react::at(ui, combo, ui.id().with("edit_project"), Sense::click()));
    let c = r.min.x + r.width() / 2.0;
    let y = r.min.y;
    note(&mut done, super::bar::HEAD, &icon_btn(ui, Rect::from_min_size(pos2(c - 27.0, y + 8.0), vec2(12.0, 14.0)), "head", "head", b.loaded, None));
    let (sign, pr) = if b.playing { ("pause", Rect::from_min_size(pos2(c + 10.0, y + 8.0), vec2(14.0, 14.0))) } else { ("play", Rect::from_min_size(pos2(c + 12.0, y + 8.0), vec2(10.0, 14.0))) };
    note(&mut done, super::bar::PLAY, &icon_btn(ui, pr, "play", sign, b.loaded, None));
    p.rect_filled(Rect::from_min_size(pos2(c + 47.0, y + 10.0), vec2(1.0, 10.0)), 0.0, FRAME);
    note(&mut done, super::bar::LOOP, &icon_btn(ui, Rect::from_min_size(pos2(c + 68.0, y + 7.79), vec2(23.0, 15.14)), "loop", "loop", true, b.loops.then_some(LOOP)));
    p.rect_filled(Rect::from_min_size(pos2(c + 111.0, y + 10.0), vec2(1.0, 10.0)), 0.0, FRAME);
    p.write(pos2(c + 141.5, cy), Align2::CENTER_CENTER, "Q", rb(em(16.0)), hex(0xFF0000));
    p.write(pos2(c + 159.5, cy + 0.5), Align2::CENTER_CENTER, ":", rb(em(16.0)), WHITE.c());
    let q = Rect::from_min_size(pos2(c + 162.0, y + 6.0), vec2(100.0, 18.0));
    p.write(pos2(q.min.x + 6.0, cy), Align2::LEFT_CENTER, b.quantize, caps(em(13.0)), WHITE.c());
    crate::c_marks::arrow_down(&p, pos2(q.max.x - 4.25, cy + 0.5), 1.0, WHITE.c());
    note(&mut done, super::bar::QUANTIZE, &crate::c_react::at(ui, q, ui.id().with("edit_quantize"), Sense::click()));
    done
}

fn fmt_len(ms: f64) -> (String, String) {
    let t = (ms / 100.0).floor().max(0.0) as i64;
    (format!("{:02}:{:02}", t / 600, (t / 10) % 60), format!(".{}", t % 10))
}

pub fn track(t: &Track, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let p = ui.painter().clone();
    let w = r.width();
    let loaded = t.state == State::Loaded;
    let art = Rect::from_min_size(r.min + vec2(10.0, 10.0), vec2(58.0, 58.0));
    p.rect_filled(art, 0.0, hex(0x181818));
    crate::icons::vinyl(&p, art);
    if loaded {
        let resp = crate::c_react::at(ui, art, ui.id().with("edit_art"), Sense::click());
        let ha = crate::ui_feel::hover(&resp);
        if ha > 0.0 {
            p.rect_filled(art, 0.0, crate::motion::fade(Color32::from_black_alpha(120), ha));
            let er = Rect::from_center_size(art.center(), vec2(19.0, 19.0));
            p.add(Shape::convex_polygon(vec![pos2(er.min.x, er.center().y + 2.0), pos2(er.center().x, er.min.y), pos2(er.max.x, er.center().y + 2.0)], crate::motion::fade(WHITE.c(), ha), Stroke::NONE));
            p.rect_filled(Rect::from_min_max(pos2(er.min.x, er.max.y - 4.0), er.max), 0.0, crate::motion::fade(WHITE.c(), ha));
        }
        note(&mut done, ARTWORK, &resp);
    }
    let time_x = r.min.x + w - 182.0;
    let cy = r.min.y + 15.0;
    let left = r.min.x + 80.0;
    if t.state == State::Loads {
        p.write(pos2(left + 5.5, cy - 0.5), Align2::LEFT_CENTER, "Loading…", caps(em(16.0)), hex(0x969696));
    } else {
        let (title, tcol) = if loaded { (t.title.as_str(), WHITE.c()) } else { ("Not Loaded.", hex(0x630000)) };
        let g = kit::galley(ui, title, caps(em(16.0)), tcol, if loaded { 0.0 } else { 0.15 });
        p.put(pos2(left + 4.7, cy - 0.5 - g.size().y / 2.0), &g);
    }
    let (big, small) = fmt_len(t.length);
    let gb = kit::galley(ui, &big, rb(em(16.0)), WHITE.c(), 0.0);
    let gs = kit::galley(ui, &small, rb(em(12.0)), WHITE.c(), 0.0);
    let tx = time_x + (50.0 - (gb.size().x + gs.size().x)) / 2.0 + 1.75;
    let base = cy + gb.size().y / 2.0 + 0.5;
    let (bw, sh) = (gb.size().x, gs.size().y);
    p.put(pos2(tx, base - gb.size().y), &gb);
    p.put(pos2(tx + bw, base - sh - 0.6), &gs);
    for x in [w - 123.0, w - 72.0] {
        p.rect_filled(Rect::from_min_size(r.min + vec2(x, 5.0), vec2(1.0, 20.0)), 0.0, FRAME);
    }
    if loaded {
        p.write(pos2(r.min.x + w - 97.0, cy - 0.5), Align2::CENTER_CENTER, &t.key, rb(em(16.0)), WHITE.c());
        p.write(pos2(r.min.x + w - 38.0, cy - 0.5), Align2::CENTER_CENTER, &t.bpm, rb(em(16.0)), WHITE.c());
        let top = r.min.y + 77.0;
        let end = r.min.y + r.height().min(380.0) - 8.0;
        p.rect_filled(Rect::from_min_max(pos2(r.min.x, top), pos2(r.max.x, top + 6.0)), 0.0, BAR);
        p.rect_filled(Rect::from_min_max(pos2(r.min.x, end), pos2(r.max.x, end + 6.0)), 0.0, BAR);
    }
    done
}

fn pad(ui: &Ui, r: Rect, id: u32, label: &str, enabled: bool) -> Response {
    let resp = crate::c_react::at(ui, r, ui.id().with(("edit_pad", id)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter().clone();
    let k = if enabled { 1.0 } else { 0.4 };
    p.rect_filled(r, 0.0, BAR.gamma_multiply(k));
    p.rect_filled(r.shrink(1.0), 0.0, FRAME);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x + 1.0, r.min.y + 38.0), r.max - vec2(1.0, 1.0)), 0.0, hex(0x3C3C3C).gamma_multiply(k));
    p.write(pos2(r.center().x, r.min.y + 52.5), Align2::CENTER_CENTER, label, rb(11.0), WHITE.gamma_multiply(k));
    if let Some(c) = crate::ui_feel::overlay(&resp, enabled, Color32::from_white_alpha(26), Color32::from_black_alpha(140)) {
        p.rect_filled(r, 0.0, c);
    }
    resp
}

pub fn pads(e: &Pads, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let p = ui.painter().clone();
    let left = Rect::from_min_max(pos2(r.min.x + 1.0, r.min.y), pos2(r.min.x + 741.0_f32.min(r.width() / 2.0 - 1.0), r.max.y));
    let right = Rect::from_min_max(pos2(left.max.x + 1.0, r.min.y), pos2(r.max.x - 1.0, r.max.y));
    let tab_w = left.width() / 2.0;
    let body = |half: Rect| Rect::from_min_max(pos2(half.min.x, half.min.y + 30.0), half.max);
    p.rect_filled(body(left), 0.0, FRAME);
    p.rect_filled(body(right), 0.0, FRAME);
    let front = u32::from(e.lengths);
    for i in [1 - front, front] {
        let tr = Rect::from_min_size(pos2(left.min.x + tab_w * i as f32, left.min.y), vec2(tab_w, 30.0));
        tab(ui, tr, ["BEAT SELECT", "SELECT"][i as usize], i == front, 0.5);
        note(&mut done, super::pads::TAB + i, &crate::c_react::at(ui, tr, ui.id().with(("edit_padtab", i)), Sense::click()));
    }
    tab(ui, Rect::from_min_size(right.min, vec2(tab_w, 30.0)), "EDIT", true, 0.5);
    let mut pad = |r: Rect, i: usize, label: &str| note(&mut done, super::pads::PAD + i as u32, &pad(ui, r, i as u32, label, e.enabled[i]));
    let at = |o: Pos2, i: usize| Rect::from_min_size(o + vec2((i % 4) as f32 * 112.0, (i / 4) as f32 * 77.0), vec2(102.0, 67.0));
    let lb = body(left).center();
    if e.lengths {
        let o = pos2((lb.x - 221.0).round(), (lb.y - 72.0).floor());
        for (i, label) in ["HALF", "DOUBLE", "CANCEL"].into_iter().enumerate() {
            pad(Rect::from_min_size(o + vec2(i as f32 * 113.0, 0.0), vec2(103.0, 67.0)), 8 + i, label);
        }
    } else {
        let o = pos2((lb.x - 219.0).round(), (lb.y - 72.0).floor());
        for (i, n) in crate::edit_model::BEAT_SELECT.iter().enumerate() {
            pad(at(o, i), i, &format!("{n} BEAT"));
        }
    }
    let rb_ = body(right).center();
    let o = pos2((rb_.x - 219.0).floor(), (rb_.y - 72.0).floor());
    for (i, label) in ["CLONE", "COPY", "PASTE", "INSERT", "DELETE", "CLEAR", "UNDO", "REDO"].into_iter().enumerate() {
        pad(at(o, i), 11 + i, label);
    }
    done
}

pub fn tools(t: &Tools, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let p = ui.painter().clone();
    let strip = Rect::from_min_max(r.min, pos2(r.min.x + 22.0, r.max.y));
    let sresp = crate::c_react::at(ui, strip, ui.id().with("edit_tool_strip"), Sense::click());
    p.rect_filled(strip, 0.0, FRAME);
    p.write(pos2(strip.center().x, t.arrow), Align2::CENTER_CENTER, if t.open { ">" } else { "<" }, rb(em(13.0)), crate::ui_feel::hl(&sresp, hex(0xC8C8C8), WHITE.c()));
    note(&mut done, super::tools::FOLD, &sresp);
    if !t.open {
        return done;
    }
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + 2.0)), 0.0, FRAME);
    p.rect_filled(Rect::from_min_max(pos2(r.max.x - 2.0, r.min.y), r.max), 0.0, FRAME);
    let area = Rect::from_min_max(r.min + vec2(24.0, 4.0), pos2(r.min.x + 316.0, r.max.y));
    tab(ui, Rect::from_min_size(area.min, vec2(146.0, 30.0)), "PALETTE", true, 0.5);
    let body = Rect::from_min_max(pos2(area.min.x, area.min.y + 30.0), area.max);
    p.rect_filled(body, 0.0, FRAME);
    let trash = Rect::from_min_size(pos2(r.max.x - 34.0, r.min.y + 9.0), vec2(14.0, 17.0));
    note(&mut done, super::tools::TRASH, &icon_btn(ui, trash, "trash", "trash", t.filled, t.deletes.then_some(BLUE.c())));
    if t.takes {
        p.rect_stroke(body, 0.0, st(1.0, WHITE.c()), StrokeKind::Inside);
    }
    done
}

pub fn clip(c: &Clip, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let row = crate::c_react::at(ui, r, ui.id().with("edit_pal_row"), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(r, 0.0, BAR);
    p.rect_stroke(r, 0.0, st(1.0, FRAME), StrokeKind::Inside);
    let wr = Rect::from_min_size(r.min + vec2(2.0, 2.0), vec2(r.width() - 4.0, 48.0));
    p.rect_filled(wr, 0.0, FRAME);
    let len = c.length.max(1.0);
    let ppb = wr.width() as f64 / len;
    let step = [1.0, 4.0, 16.0, 64.0].into_iter().find(|n| n * ppb >= 4.0).unwrap_or(256.0);
    let mut k = 0.0;
    while k < len {
        let x = wr.min.x + (k * ppb) as f32;
        p.rect_filled(Rect::from_min_max(pos2(x, wr.min.y), pos2(x + 1.0, wr.max.y)), 0.0, Color32::BLACK);
        k += step;
    }
    if let Some(at) = c.at {
        let x = wr.min.x + (at * ppb) as f32;
        p.rect_filled(Rect::from_min_max(pos2(x - 0.5, wr.min.y), pos2(x + 0.5, wr.max.y)), 0.0, WHITE);
    }
    let wresp = crate::c_react::at(ui, wr, ui.id().with("edit_pal_wave"), Sense::click_and_drag());
    let y = wr.max.y;
    let play = Rect::from_min_size(pos2(r.min.x + 14.0, y + 7.0), vec2(14.0, 14.0));
    let (sign, size) = if c.at.is_some() { ("stop", vec2(10.0, 10.0)) } else { ("play", vec2(10.0, 14.0)) };
    let presp = icon_btn(ui, Rect::from_center_size(play.center(), size), "pal_play", sign, true, None);
    let name_r = Rect::from_min_max(pos2(r.min.x + 50.0, y + 6.0), pos2(r.max.x - 34.0, y + 22.0));
    let mut nresp = None;
    if !c.named {
        p.write(pos2(name_r.min.x + 2.0, name_r.center().y), Align2::LEFT_CENTER, &c.name, rb(em(13.0)), hex(0xC8C8C8));
        nresp = Some(crate::c_react::at(ui, name_r, ui.id().with("edit_pal_name"), Sense::click()));
    }
    note(&mut done, super::clip::ROW, &row);
    note(&mut done, super::clip::WAVE, &wresp);
    note(&mut done, super::clip::PLAY, &presp);
    nresp.iter().for_each(|r| note(&mut done, super::clip::NAME, r));
    if c.deletes {
        let tr = Rect::from_min_size(pos2(r.max.x - 26.0, y + 6.0), vec2(14.0, 17.0));
        note(&mut done, super::clip::DELETE, &icon_btn(ui, tr, "pal_del", "trash", true, None));
    }
    done
}

pub fn add(enabled: bool, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let resp = crate::c_react::at(ui, r, ui.id().with("edit_add"), Sense::click());
    let add = Rect::from_min_size(r.min + vec2(2.0, 0.0), vec2(r.width() - 4.0, 34.0));
    let p = ui.painter();
    p.rect_filled(add, 0.0, BAR);
    let col = if !enabled { ICON.gamma_multiply(0.4) } else { crate::ui_feel::face(&resp, ICON, ICON_OVER, ICON_DOWN) };
    p.rect_filled(Rect::from_center_size(add.center(), vec2(7.0, 1.0)), 0.0, col);
    p.rect_filled(Rect::from_center_size(add.center(), vec2(1.0, 7.0)), 0.0, col);
    note(&mut done, 1, &resp);
    done
}

pub fn browser(open: bool, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    tab(ui, r, "BROWSER", open, 0.25);
    note(&mut done, 1, &crate::c_react::at(ui, r, ui.id().with("edit_browser_tab"), Sense::click()));
    done
}

pub fn whole(w: &Whole, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let p = ui.painter().with_clip_rect(r);
    let len = w.length.max(1.0);
    let ppb = r.width() as f64 / len;
    p.rect_filled(r, 0.0, hex(0x4B4B4B));
    let mut k = 32.0;
    while k < len {
        let x = r.min.x + (k * ppb) as f32;
        p.rect_filled(Rect::from_min_max(pos2(x, r.min.y), pos2(x + 1.0, r.max.y)), 0.0, BAR);
        k += 32.0;
    }
    let x_of = |b: f64| r.min.x + (b * ppb) as f32;
    if w.shows.to > w.shows.from {
        let v = Rect::from_min_max(pos2(x_of(w.shows.from), r.min.y), pos2(x_of(w.shows.to).max(x_of(w.shows.from) + 2.0), r.max.y));
        p.rect_stroke(v, 0.0, st(1.0, CURSOR), StrokeKind::Inside);
    }
    let lines = match w.chosen {
        Selection::Range(a, b) => vec![a, b],
        Selection::Point(a) => vec![a],
        Selection::None => vec![],
    };
    for x in lines.into_iter().map(x_of) {
        p.rect_filled(Rect::from_min_max(pos2(x, r.min.y), pos2(x + 1.0, r.max.y)), 0.0, CURSOR);
    }
    let cx = x_of(w.play);
    p.rect_filled(Rect::from_min_max(pos2(cx - 2.0, r.min.y + 2.0), pos2(cx + 2.0, r.max.y - 2.0)), 0.0, Color32::BLACK);
    p.rect_filled(Rect::from_min_max(pos2(cx - 1.5, r.min.y + 2.0), pos2(cx + 1.5, r.max.y - 2.0)), 0.0, CURSOR);
    note(&mut done, 1, &crate::c_react::at(ui, r, ui.id().with("edit_whole"), Sense::click_and_drag()));
    done
}

pub fn wave(w: &Wave, ui: &Ui, d: Rect) -> Clicked {
    let mut done = vec![];
    let ruler = Rect::from_min_max(d.min, pos2(d.max.x, d.min.y + 16.0));
    let wave = Rect::from_min_max(pos2(d.min.x, ruler.max.y), d.max);
    let (ppb, v0, len) = (w.scale, w.from, w.length);
    let x_of = |b: f64| wave.min.x + ((b - v0) * ppb) as f32;
    let b_of = |x: f32| v0 + (x - wave.min.x) as f64 / ppb;
    let p = ui.painter().with_clip_rect(d);
    p.rect_filled(d, 0.0, Color32::BLACK);
    let (x0, x1) = (x_of(0.0).max(d.min.x), x_of(len).min(d.max.x));
    p.rect_filled(Rect::from_min_max(pos2(x0, ruler.min.y), pos2(x1, ruler.max.y)), 0.0, FRAME);
    p.rect_filled(Rect::from_min_max(pos2(x0, wave.min.y), pos2(x1, wave.max.y)), 0.0, BAR);
    let first = b_of(d.min.x).floor().max(0.0) as i64;
    let last = b_of(d.max.x).ceil().min(len) as i64;
    let line_step: i64 = if ppb >= 5.0 { 1 } else if ppb * 4.0 >= 5.0 { 4 } else if ppb * 16.0 >= 5.0 { 16 } else { 64 };
    let label_step: i64 = [1i64, 4, 8, 16, 32, 64, 128, 256].into_iter().find(|n| *n as f64 * ppb >= 38.0).unwrap_or(512);
    let off = w.bar.rem_euclid(4) as i64;
    let mut lines = Bars::new();
    for k in first..=last {
        let rel = k - off;
        let is_bar = rel.rem_euclid(4) == 0;
        if (line_step == 1 || rel.rem_euclid(line_step) == 0) && k as f64 <= len {
            let x = (x_of(k as f64) - 0.5).round() + 0.5;
            lines.rect(Rect::from_min_max(pos2(x - 0.5, if is_bar { ruler.min.y + 10.0 } else { ruler.min.y + 13.0 }), pos2(x + 0.5, wave.max.y)), if is_bar { hex(0x4B4B4B) } else { FRAME });
        }
        if rel.rem_euclid(label_step) == 0 && (label_step == 1 || is_bar) && (k as f64) < len {
            let (bar, beat) = (rel.div_euclid(4) + 1 + i64::from(off > 0), rel.rem_euclid(4) + 1);
            p.write(pos2(x_of(k as f64) + 3.0, ruler.min.y + 7.0), Align2::LEFT_CENTER, format!("{bar}.{beat}"), rb(em(12.0)), hex(0xAFAFAF));
        }
    }
    lines.paint(&p);
    for m in &w.silent {
        let (a, b) = (x_of(m.from).max(wave.min.x), x_of(m.to).min(wave.max.x));
        if b > a {
            p.rect_filled(Rect::from_min_max(pos2(a, wave.min.y), pos2(b, wave.max.y)), 0.0, Color32::from_rgba_unmultiplied(0x70, 0x70, 0x70, 204));
        }
    }
    for c in &w.cues {
        let x = x_of(c.start);
        if c.letter == 0 {
            crate::icons_player::mem_tri(&p, pos2(x, wave.min.y), 1.0, c.color);
            continue;
        }
        if c.end > c.start {
            p.rect_filled(Rect::from_min_max(pos2(x, wave.max.y - 5.0), pos2(x_of(c.end), wave.max.y)), 0.0, c.color.gamma_multiply(0.6));
        }
        p.rect_filled(Rect::from_min_max(pos2(x - 0.5, ruler.min.y), pos2(x + 0.5, wave.max.y)), 0.0, c.color);
        let flag = Rect::from_min_size(pos2(x, ruler.min.y + 1.0), vec2(12.0, 12.0));
        p.rect_filled(flag, 1.0, c.color);
        p.write(flag.center(), Align2::CENTER_CENTER, c.letter as char, bold(8.5), Color32::BLACK);
    }
    match w.chosen {
        Selection::Range(a, b) => {
            let (xa, xb) = (x_of(a), x_of(b));
            p.rect_filled(Rect::from_min_max(pos2(xa, wave.min.y), pos2(xb, wave.max.y)), 0.0, Color32::from_rgba_unmultiplied(0x40, 0xA0, 0xFF, 76));
            for x in [xa, xb] {
                p.rect_filled(Rect::from_min_max(pos2(x - 0.5, ruler.min.y), pos2(x + 0.5, wave.max.y)), 0.0, SEL);
            }
            let (bars, beats, time) = crate::edit_model::readout(b - a, w.bpm);
            let cx = ((xa.max(wave.min.x) + xb.min(wave.max.x)) / 2.0).clamp(wave.min.x + 50.0, wave.max.x - 50.0);
            let mut y = wave.center().y - 26.0;
            for (text, size) in [(bars, 18.0), (beats, 14.0), (time, 14.0)] {
                for dxy in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
                    p.write(pos2(cx, y) + dxy, Align2::CENTER_TOP, &text, rb(em(size)), Color32::BLACK);
                }
                p.write(pos2(cx, y), Align2::CENTER_TOP, &text, rb(em(size)), WHITE.c());
                y += size + 1.0;
            }
        }
        Selection::Point(a) => {
            let x = x_of(a);
            p.rect_filled(Rect::from_min_max(pos2(x - 0.5, ruler.min.y), pos2(x + 0.5, wave.max.y)), 0.0, SEL);
            p.add(Shape::convex_polygon(vec![pos2(x - 4.0, ruler.min.y), pos2(x + 4.0, ruler.min.y), pos2(x, ruler.min.y + 6.0)], SEL, Stroke::NONE));
        }
        Selection::None => {}
    }
    let x = x_of(w.play);
    p.rect_filled(Rect::from_min_max(pos2(x - 1.5, ruler.min.y), pos2(x + 1.5, wave.max.y)), 0.0, Color32::BLACK);
    p.rect_filled(Rect::from_min_max(pos2(x - 0.5, ruler.min.y), pos2(x + 0.5, wave.max.y)), 0.0, WHITE);
    let b = Rect::from_min_size(d.min + vec2(0.0, 31.0), vec2(56.0, 26.0));
    p.rect_filled(b, 0.0, Color32::from_black_alpha(153));
    let whole = format!("{}.", w.bpm.floor() as i64);
    let frac = format!("{:02}", ((w.bpm - w.bpm.floor()) * 100.0).round() as i64 % 100);
    let g = kit::galley(ui, &whole, rb(em(18.0)), WHITE.c(), 0.0);
    p.put(pos2(b.min.x + 5.0, b.center().y - g.size().y / 2.0), &g);
    p.write(pos2(b.min.x + 5.0 + g.size().x, b.center().y + 2.0), Align2::LEFT_CENTER, frac, rb(em(13.0)), WHITE.c());
    if let Some(at) = w.drop {
        let x = (x_of(at) - 0.5).round() + 0.5;
        p.rect_filled(Rect::from_min_max(pos2(x - 1.0, d.min.y), pos2(x + 1.0, d.max.y)), 0.0, WHITE);
    }
    note(&mut done, super::wave::RULER, &crate::c_react::at(ui, ruler, ui.id().with("edit_ruler"), Sense::drag()));
    note(&mut done, super::wave::WAVE, &crate::c_react::at(ui, wave, ui.id().with("edit_wave"), Sense::click_and_drag()));
    done
}

pub fn zoom(z: &Zoom, ui: &Ui, r: Rect) -> Clicked {
    let mut done = vec![];
    let p = ui.painter().clone();
    let arrow = Rect::from_min_size(pos2(r.min.x + if z.open { 90.0 } else { 0.0 }, r.min.y), vec2(26.0, 30.0));
    p.rect_filled(if z.open { r } else { arrow }, 0.0, Color32::from_black_alpha(153));
    if z.open {
        note(&mut done, super::zoom::CLOSER, &icon_btn(ui, Rect::from_min_size(r.min + vec2(10.0, 7.5), vec2(15.0, 15.0)), "zoom_in", "zoom_in", z.closer, None));
        let rst = Rect::from_min_size(r.min + vec2(35.0, 11.0), vec2(19.0, 8.0));
        let resp = crate::c_react::at(ui, rst.expand(4.0), ui.id().with("edit_rst"), Sense::click());
        p.write(rst.center(), Align2::CENTER_CENTER, "RST", caps(em(10.0)), crate::ui_feel::face(&resp, ICON, ICON_OVER, ICON_DOWN));
        note(&mut done, super::zoom::RESET, &resp);
        note(&mut done, super::zoom::FARTHER, &icon_btn(ui, Rect::from_min_size(r.min + vec2(64.0, 7.5), vec2(15.0, 15.0)), "zoom_out", "zoom_out", z.farther, None));
    }
    let ar = Rect::from_center_size(arrow.center(), vec2(10.0, 6.0));
    let resp = crate::c_react::at(ui, arrow, ui.id().with("edit_zoom_fold"), Sense::click());
    let col = crate::ui_feel::hl(&resp, hex(0x646464), ICON_OVER);
    let (a, b) = if z.open { (ar.min.y, ar.max.y) } else { (ar.max.y, ar.min.y) };
    p.add(Shape::line(vec![pos2(ar.min.x, a), pos2(ar.center().x, b), pos2(ar.max.x, a)], st(1.5, col)));
    note(&mut done, super::zoom::FOLD, &resp);
    done
}
