//! The controls as egui drew them before c/ui/controls.c did: what the test of c_controls.rs compares with.

use crate::theme::{gr, ON_ACCENT, WHITE};
use crate::theme::ARROW;
use crate::theme::GREY;
use crate::ui_kit::PBLUE;
use egui::StrokeKind;
use crate::gui::{pos2, vec2, Color32, Rect, Stroke};

thread_local! {
    /// The light appearance, for this test only.
    /// Lists are popups of egui, as its tips hide for those only.
    pub static POPUP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub static LIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn gy(v: u32) -> Color32 {
    gr(v).pick(LIGHT.get()).into()
}

/// A colour at JUCE's `setOpacity` for a control that is switched off (0.3 for switches,
/// 0.5 for radio buttons and check boxes).
fn faded(c: Color32, enabled: bool, opacity: f32) -> Color32 {
    if enabled { c } else { c.gamma_multiply(opacity) }
}

/// `paint_pill` with the on state and the hover as amounts (0..1, from `ui_feel`): the knob
/// slides and the track's colour and hover light fade. At 0 and 1 it draws exactly what
/// `paint_pill` draws.
pub fn paint_pill_t(p: &crate::gui::old::Painter, min: crate::gui::Pos2, h: f32, on: f32, enabled: bool, hovered: f32) {
    let t = 0.85 * h;
    let track = Rect::from_min_size(min, vec2(2.0 * t, t));
    let col = if on >= 1.0 { PBLUE } else if on <= 0.0 { GREY.pick(LIGHT.get()) } else { crate::motion::mix(GREY.pick(LIGHT.get()), PBLUE, on) };
    p.rect_filled(track, t / 2.0, faded(col.into(), enabled, 0.3));
    let kx = if on >= 1.0 { 1.1 * t } else if on <= 0.0 { 0.1 * t } else { (0.1 + on) * t };
    p.circle_filled(pos2(min.x + kx + 0.4 * t, min.y + 0.5 * t), 0.4 * t, faded(ON_ACCENT.pick(LIGHT.get()).into(), enabled, 0.3));
    if enabled && hovered > 0.0 {
        p.rect_filled(track, t / 2.0, Color32::from_white_alpha(if hovered >= 1.0 { 26 } else { (26.0 * hovered).round() as u8 }));
    }
}

/// `paint_radio_at` with the choice as an amount (0..1): the disc's blue fades in and the dot
/// grows. Exactly `paint_radio_at` at 0 and 1.
pub fn paint_radio_t(p: &crate::gui::old::Painter, min: crate::gui::Pos2, h: f32, on: f32, enabled: bool) {
    let t = 0.85 * h;
    let c = pos2(min.x + t / 2.0, min.y + t / 2.0);
    let col = if on >= 1.0 { PBLUE } else if on <= 0.0 { GREY.pick(LIGHT.get()) } else { crate::motion::mix(GREY.pick(LIGHT.get()), PBLUE, on) };
    p.circle_filled(c, t / 2.0, faded(col.into(), enabled, 0.5));
    if on > 0.0 {
        let r = if on >= 1.0 { 0.2125 * h } else { 0.2125 * h * (0.4 + 0.6 * on) };
        p.circle_filled(pos2(min.x + 0.425 * h, min.y + 0.425 * h), r, faded(ON_ACCENT.pick(LIGHT.get()).into(), enabled, 0.5));
    }
}

/// The check box at `min`: a square t across with a 1 pt grey outline; blue with JUCE's tick
/// when ticked.
fn paint_check_at(p: &crate::gui::old::Painter, min: crate::gui::Pos2, t: f32, on: bool, enabled: bool) {
    let r = Rect::from_min_size(min, vec2(t, t));
    if on {
        p.rect_filled(r, 0.0, faded(PBLUE.into(), enabled, 0.5));
    }
    p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, faded(GREY.pick(LIGHT.get()).into(), enabled, 0.5)), StrokeKind::Middle);
    if on {
        // rekordbox's tick, measured on View > Layout (in 32nds of the box): thicker than
        // the box's own lines and reaching just above its top right corner.
        let at = |x: f32, y: f32| pos2(min.x + x * t / 32.0, min.y + y * t / 32.0);
        let c = faded(WHITE.pick(LIGHT.get()).into(), enabled, 0.5);
        p.add(crate::gui::old::Shape::convex_polygon(vec![at(3.0, 12.5), at(7.5, 9.5), at(13.5, 17.0), at(14.5, 24.5)], c, Stroke::NONE));
        p.add(crate::gui::old::Shape::convex_polygon(vec![at(13.5, 17.0), at(26.0, -0.5), at(32.0, 1.5), at(14.5, 24.5)], c, Stroke::NONE));
    }
}

/// A slider's track and handle as rekordbox draws them: the track is the middle fifth of the
/// height (#0F0F0F), the handle a 5 pt wide bar from `x`, white at 0.9 to full by `hot`, the
/// handle's light as an amount (0..1, eased by `ui_feel::hot`).
pub fn paint_slider_t(p: &crate::gui::old::Painter, track: Rect, x: f32, enabled: bool, hot: f32) {
    let h = track.height();
    p.rect_filled(Rect::from_min_size(pos2(track.min.x, track.min.y + (0.4 * h).round()), vec2(track.width(), (0.2 * h).round())), 0.0, faded(gy(0x0F0F0F), enabled, 0.3));
    let a = if !enabled { 0.35 } else if hot >= 1.0 { 1.0 } else if hot <= 0.0 { 0.9 } else { 0.9 + 0.1 * hot };
    p.rect_filled(Rect::from_min_size(pos2(x, track.min.y), vec2(5.0, h)), 0.0, WHITE.pick(LIGHT.get()).gamma_multiply(a));
}

/// `paint_check_at` with the tick as an amount (0..1): the blue and the tick fade in.
/// Exactly `paint_check_at` at 0 and 1.
pub fn paint_check_t(p: &crate::gui::old::Painter, min: crate::gui::Pos2, t: f32, on: f32, enabled: bool) {
    if on <= 0.0 || on >= 1.0 {
        return paint_check_at(p, min, t, on >= 1.0, enabled);
    }
    let r = Rect::from_min_size(min, vec2(t, t));
    p.rect_filled(r, 0.0, crate::motion::fade(faded(PBLUE.into(), enabled, 0.5).into(), on));
    p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, faded(GREY.pick(LIGHT.get()).into(), enabled, 0.5)), StrokeKind::Middle);
    let at = |x: f32, y: f32| pos2(min.x + x * t / 32.0, min.y + y * t / 32.0);
    let c = crate::motion::fade(faded(WHITE.pick(LIGHT.get()).into(), enabled, 0.5).into(), on);
    p.add(crate::gui::old::Shape::convex_polygon(vec![at(3.0, 12.5), at(7.5, 9.5), at(13.5, 17.0), at(14.5, 24.5)], c, Stroke::NONE));
    p.add(crate::gui::old::Shape::convex_polygon(vec![at(13.5, 17.0), at(26.0, -0.5), at(32.0, 1.5), at(14.5, 24.5)], c, Stroke::NONE));
}

fn gradient(p: &crate::gui::old::Painter, r: Rect, top: Color32, bot: Color32) {
    let mut m = crate::gui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bot);
    m.colored_vertex(r.left_bottom(), bot);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(crate::gui::old::Shape::mesh(m.into()));
}

/// `paint_button` with hover and press as amounts (0..1, from `ui_feel`); exactly
/// `paint_button` at 0 and 1.
pub fn paint_button_t(p: &crate::gui::old::Painter, r: Rect, hovered: f32, down: f32) {
    p.rect_filled(r, 2.5, gy(0x000000));
    let i = r.shrink(0.75);
    let m = crate::motion::mix;
    let (top, bot) = (m(gy(0x242427), gy(0x2E2E32), hovered), m(gy(0x1A1A1C), gy(0x232326), hovered));
    let (top, bot) = (m(top, gy(0x161618).into(), down), m(bot, gy(0x1C1C1E).into(), down));
    gradient(p, i, top, bot);
    if down < 1.0 {
        let c = gy(0x323335);
        p.rect_filled(Rect::from_min_max(pos2(i.min.x + 0.5, i.min.y), pos2(i.max.x - 0.5, i.min.y + 0.5)), 0.0, if down <= 0.0 { c } else { crate::motion::fade(c.into(), 1.0 - down).into() });
    }
}

/// From the right edge w and the middle m of the field: (w - 17, m - 2), (w - 10, m + 3), (w - 3, m - 2), 2 pt wide.
pub fn chevron(p: &crate::gui::old::Painter, rect: Rect, padding: f32, c: Color32) {
    let w = rect.max.x + padding;
    let m = rect.center().y.floor();
    p.add(crate::gui::old::Shape::line(vec![pos2(w - 17.0, m - 2.0), pos2(w - 10.0, m + 3.0), pos2(w - 3.0, m - 2.0)], Stroke::new(2.0_f32, c)));
}

pub fn arrow_color(enabled: bool, dimmed: bool) -> Color32 {
    if dimmed { gy(0x2E2E2E) } else if enabled { ARROW.pick(LIGHT.get()).into() } else { gy(0x4A4A4A) }
}

pub fn hint(p: &crate::gui::old::Painter, r: Rect) {
    p.rect_stroke(r, 1.0, Stroke::new(0.6_f32, gy(0x646464)), StrokeKind::Inside);
}
