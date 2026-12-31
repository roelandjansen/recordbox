//! The preparation player (top of the window): track header, overview and enlarged
//! waveforms with beat grid and cue markers, transport, hot cues, memory cues, loops,
//! grid editing and the MEMORY / HOT CUE / INFO side panel.

use crate::c_bar::Bars;
use crate::c_draw::Draw;
use crate::c_label::Labels;
use crate::c_tip::Tips;
use crate::c_wave_view::{self, Form};
use eframe::egui;
use crate::c_menu::Items;
use crate::app::*;
#[cfg(test)]
use crate::c_text::Texts;
use crate::model::*;
use crate::theme::*;
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};

#[cfg(test)]
pub fn button(ui: &mut Ui, rect: Rect, id: &str, label: &str, fill: Color32, text: Color32, size: f32) -> Response {
    let r = ui.interact(rect, ui.id().with(id), Sense::click());
    let f = crate::ui_feel::face(&r, fill, lighten(fill), fill.gamma_multiply(0.7));
    ui.painter().rect_filled(rect, 3.0, f);
    ui.painter().write(rect.center(), Align2::CENTER_CENTER, label, egui::FontId::proportional(size), text);
    r
}

#[cfg(test)]
pub(crate) fn lighten(c: Color32) -> Color32 {
    Color32::from_rgb(c.r().saturating_add(20), c.g().saturating_add(20), c.b().saturating_add(20))
}

pub(crate) fn tip(r: Response, app: &App, t: &str) -> Response {
    if app.prefs.tooltips {
        r.tip(t)
    } else {
        r
    }
}

#[cfg(test)]
/// An icon button: a box (optional) with a vector icon drawn by `draw`.
#[cfg(test)]
pub fn icon_button(ui: &mut Ui, rect: Rect, id: &str, fill: Option<Color32>, draw: impl FnOnce(&egui::Painter, Rect, Color32)) -> Response {
    let r = ui.interact(rect, ui.id().with(id), Sense::click());
    if let Some(f) = fill {
        let f = crate::ui_feel::face(&r, f, lighten(f), f.gamma_multiply(0.7));
        ui.painter().rect_filled(rect, 2.0, f);
    } else {
        let h = if crate::motion::on() { crate::ui_feel::hover(&r) } else { r.hovered() as u8 as f32 };
        if h > 0.0 {
            ui.painter().rect_filled(rect, 2.0, crate::motion::fade(gy(0x1A1A1A), h));
        }
    }
    draw(ui.painter(), rect, WHITE.c());
    r
}

/// Share of half the enlarged waveform's height a full-scale value reaches (see `draw_detail`).
pub const DETAIL_FULL_SCALE: f32 = 0.68;

/// True once per press of a pad-like control: on the frame the button goes down on it, or,
/// when press and release arrive within one frame (a quick tap), on the click itself.
pub fn press_fired(ui: &Ui, resp: &Response) -> bool {
    let key = resp.id.with("press_fired");
    let down_now = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed());
    if down_now {
        ui.ctx().data_mut(|d| d.insert_temp(key, true));
        return true;
    }
    if resp.clicked() {
        let was = ui.ctx().data_mut(|d| d.remove_temp::<bool>(key)).unwrap_or(false);
        return !was;
    }
    if !ui.input(|i| i.pointer.any_down()) {
        ui.ctx().data_mut(|d| d.remove::<bool>(key));
    }
    false
}

/// Horizontal positions in the player are measured on a 1512 pt wide window, where the
/// waveform area spans x = 80..1300. `sx` maps such an x to the current width.
pub(crate) fn sx(main: Rect, x: f32) -> f32 {
    main.min.x + (x - 80.0) * (main.width() / 1220.0)
}

#[cfg(test)]
/// The round CUE button (rekordbox's 36-unit button drawn `dia` pt across; 40 in the 1 Player
/// layout): a ring 1.5 units thick around a face of radius 15 units. `lit`: full-colour ring;
/// `loaded`: raised face, white label. Hover and press are amounts (`ui_feel::hover`, `ui_feel::press`).
pub(crate) fn cue_button_face_t(p: &egui::Painter, c: Pos2, dia: f32, lit: bool, loaded: bool, hovered: f32, pressed: f32) {
    let k = dia / 36.0;
    // Unlit: the ring at 40 % over the #1E1E1E column.
    crate::icons_player::ring(p, c, 17.25 * k, 1.5 * k, if lit { CUE_ORANGE } else { hex(0x785C28) });
    let face = crate::motion::mix((if loaded { BTN } else { BG2 }).c(), gy(0x2E2E2E), hovered);
    p.circle_filled(c, 15.0 * k, crate::motion::mix(face, gy(0x161616), 0.6 * pressed));
    p.write(c - vec2(0.0, 0.25), Align2::CENTER_CENTER, "CUE", caps(9.0 * k), if loaded { WHITE.c() } else { gy(0x323232) });
}

#[cfg(test)]
/// The round PLAY button on the same grid: stopped, a 40 % green ring and a grey triangle;
/// playing, the full ring, a raised face and white pause bars. Hover and press are amounts.
pub(crate) fn play_button_face_t(p: &egui::Painter, c: Pos2, dia: f32, playing: bool, hovered: f32, pressed: f32) {
    let k = dia / 36.0;
    crate::icons_player::ring(p, c, 17.25 * k, 1.5 * k, if playing { PLAY_GREEN } else { hex(0x246822) });
    let face = crate::motion::mix((if playing { BTN } else { BG2 }).c(), gy(0x2A2A2A), hovered);
    p.circle_filled(c, 15.0 * k, crate::motion::mix(face, gy(0x161616), 0.6 * pressed));
    if playing {
        crate::icons_player::pause_bars(p, c, k, WHITE.c());
    } else {
        crate::icons_player::play_tri(p, c + vec2(0.4, 0.0), k, gy(0x646464));
    }
}

pub fn player_panel(app: &mut App, ui: &mut Ui) {
    // All positions below were measured on rekordbox 7.2.19 at 1512 pt (y from the player's
    // top edge, which is 28 pt below the window's content top).
    let full = ui.max_rect();
    let p = ui.painter().clone();
    p.fill(full, 0.0, BG);
    let left = Rect::from_min_size(full.min, vec2(80.0, full.height()));
    let right = Rect::from_min_max(pos2(full.max.x - 202.0, full.min.y), full.max);
    let main = Rect::from_min_max(pos2(left.max.x, full.min.y), pos2(full.max.x - 212.0, full.max.y));

    let pos = crate::ui_feel::shown_pos(app);
    let playing = app.playing();

    crate::c_transport::show(app, ui, left);

    let my = main.min.y;
    // The waveform rectangle stays black in Light (`PlayerPanelL::paint`: its bottom is 48 pt
    // above the panel's; the top edge was not traced and is taken under the overview).
    p.fill(Rect::from_min_max(pos2(main.min.x, my + 62.0), pos2(main.max.x, my + 208.0)), 0.0, WAVE_BG);
    // ---------------- enlarged waveform (drawn first; the zoom buttons sit on top of it):
    // beats from y 88 to 202, the playhead 692.5 pt from the window's left edge.
    // PlayerPanelL::resized places WaveView three points inside its
    // 80 pt transport strip and three short of the outer panel edge.
    let det = Rect::from_min_max(pos2(main.min.x + 3.0, my + 88.0), pos2(main.max.x + 2.0, my + 202.0));
    let form = if app.deck.ctrl_tab == 1 { Form::Grid } else { Form::Whole };
    c_wave_view::show(app, ui, det, pos, 0.0, form);

    crate::c_title::show(app, ui, Rect::from_min_max(main.min, pos2(main.max.x, my + 208.0)), pos);

    // ---------------- overview waveform: track start at x 163.5, end at 1290; cue letters from
    // y 21, baseline at 51.
    let ov = Rect::from_min_max(pos2(sx(main, 163.5), my + 21.0), pos2(sx(main, 1290.0), my + 54.0));
    crate::c_overview::show(app, ui, ov, pos);

    // ---------------- control strip: 48 pt tall, from y 208
    let strip = Rect::from_min_max(pos2(left.max.x, my + 208.0), pos2(main.max.x, full.max.y));
    control_strip(app, ui, strip);

    // ---------------- right sub panel
    crate::c_cues::show(app, ui, right, false);

    // A track dragged from the list and dropped on the player is loaded.
    crate::ui_player2::drop_to_load(app, ui, full);

    if playing || app.searching() != 0 || app.deck.loading.is_some() {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
/// The largest rectangle of a picture's proportions centred in `bx`.
#[cfg(test)]
pub(crate) fn fit_rect(bx: Rect, size: egui::Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return bx;
    }
    let k = (bx.width() / size.x).min(bx.height() / size.y);
    Rect::from_center_size(bx.center(), size * k)
}

/// The players' grey text (artist, elapsed time): #878787 in references 01, 05, 06 and 07.
#[cfg(test)]
pub(crate) const HDR_GREY: Tc = gr(0x878787);

#[cfg(test)]
pub(crate) fn split_time(t: f64) -> (String, String) {
    let tenths = ((t * 10.0).floor() as i64).max(0);
    let secs = tenths / 10;
    (format!("{:02}:{:02}", secs / 60, secs % 60), format!("{}", tenths % 10))
}

#[cfg(test)]
/// (c/ui/marks.h has it now; this is for the tests.)
#[cfg(test)]
pub(crate) fn draw_note_icon(p: &egui::Painter, r: Rect) {
    let c = r.center();
    p.circle_filled(c + vec2(-4.0, 8.0), 5.0, OFF);
    p.line_segment([c + vec2(0.5, 8.0), c + vec2(0.5, -12.0)], Stroke::new(2.0_f32, OFF));
    p.line_segment([c + vec2(0.5, -12.0), c + vec2(9.0, -8.0)], Stroke::new(2.0_f32, OFF));
}

/// Colour + height for one waveform column according to the chosen display style.
pub fn wave_bars(mode: u8, v: [u8; 4]) -> Vec<(f32, Color32)> {
    let f = |x: u8| x as f32 / 255.0;
    match mode {
        0 => {
            let white = (f(v[3]) / (f(v[0]) + 0.05)).min(1.0);
            let c = Color32::from_rgb((30.0 + 180.0 * white) as u8, (120.0 + 110.0 * white) as u8, 255);
            vec![(f(v[0]), c)]
        }
        1 => {
            let (r, g, b) = (f(v[1]), f(v[2]), f(v[3]) * 1.3);
            let m = r.max(g).max(b).max(0.01);
            let c = Color32::from_rgb((255.0 * r / m) as u8, (255.0 * g / m) as u8, (255.0 * (b / m).min(1.0)) as u8);
            vec![(f(v[0]), c)]
        }
        // 3Band from display levels (track-list previews): blue body as the envelope, then
        // smaller orange and white layers, matching the original's balance of colours.
        _ => vec![(f(v[0]), WAVE_LOW), (f(v[2]) * 0.6, WAVE_MID), (f(v[3]) * 0.35, WAVE_HIGH)],
    }
}

#[cfg(test)]
pub(crate) fn tri_up(p: &egui::Painter, tip: Pos2, s: f32, c: Color32) {
    p.add(Shape::convex_polygon(vec![tip, tip + vec2(s, s * 1.2), tip + vec2(-s, s * 1.2)], c, Stroke::NONE));
}

fn control_strip(app: &mut App, ui: &mut Ui, s: Rect) {
    crate::c_strip::show(app, ui, s);
    match app.deck.ctrl_tab {
        crate::c_strip::GRID => crate::c_strip_grid::show(app, ui, s),
        crate::c_strip::STEMS => crate::c_strip_stems::show(app, ui, s),
        _ => {}
    }
}

#[cfg(test)]
/// Toggle buttons (AU / MA / Q, the panel tabs): blue when on, #1E1E1E with a 1 pt #646464 outline when off.
/// (c/ui/player_parts.h has it now; this is for the tests.)
#[cfg(test)]
pub(crate) fn seg_button(ui: &mut Ui, rect: Rect, id: &str, label: &str, on: bool) -> Response {
    let r = ui.interact(rect, ui.id().with(id), Sense::click());
    let lit = crate::ui_feel::state_amt(r.id, on);
    let fill = crate::motion::mix(crate::ui_feel::hl(&r, BG2.c(), gy(0x2A2A2A)), BLUE.c(), lit);
    ui.painter().rect_filled(rect, 2.0, fill);
    if lit < 1.0 {
        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0_f32, crate::motion::fade(OFF.c(), 1.0 - lit)), egui::StrokeKind::Inside);
    }
    ui.painter().write(rect.center(), Align2::CENTER_CENTER, label, caps(8.8), WHITE.c());
    r
}

pub(crate) fn hot_cue_menu(app: &mut App, ui: &mut Ui, c: &Cue) {
    ui.put_text(format!("Hot Cue {}", (b'A' + c.slot as u8) as char));
    ui.line();
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(180.0);
        for idx in HOTCUE_PICKER {
            let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
            ui.painter().rect_filled(r, 2.0, hotcue_color(idx));
            if c.color == idx {
                ui.painter().rect_stroke(r, 2.0, Stroke::new(2.0_f32, WHITE), egui::StrokeKind::Inside);
            }
            if resp.clicked() {
                let mut n = c.clone();
                n.color = idx;
                app.update_cue(n);
                ui.close_menu();
            }
        }
    });
    if ui.item("Add comments").clicked() {
        app.deck.panel_tab = 1;
        app.deck.editing_comment = Some(c.id);
        ui.close_menu();
    }
    if ui.item("Delete").clicked() {
        app.delete_cue(c.id);
        ui.close_menu();
    }
}

#[cfg(test)]
pub fn star(p: &egui::Painter, c: Pos2, r: f32, col: Color32, filled: bool) {
    let mut pts = vec![];
    for i in 0..10 {
        let a = std::f32::consts::PI / 5.0 * i as f32 - std::f32::consts::FRAC_PI_2;
        let rr = if i % 2 == 0 { r } else { r * 0.45 };
        pts.push(c + vec2(a.cos() * rr, a.sin() * rr));
    }
    if filled {
        // convex fan from centre (star isn't convex)
        for i in 0..10 {
            p.add(Shape::convex_polygon(vec![c, pts[i], pts[(i + 1) % 10]], col, Stroke::NONE));
        }
    } else {
        let mut closed = pts.clone();
        closed.push(pts[0]);
        p.add(Shape::line(closed, Stroke::new(1.0_f32, col)));
    }
}

