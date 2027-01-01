//! The pads of a deck in PERFORMANCE, from the C library (c/ui/perf_pads.h): those for HOT CUE and MEMORY CUE, and the button for the list
//! of modes. Here is only what they tell and what they do. (For the other modes see c_label_pads.rs.)

use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_menu::RightMenu;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::model::{Cue, CueKind};
use crate::pads::PadMode;
use crate::theme::{hex, hotcue_color, label_color};
use crate::gui::{Color32, Rect};
use crate::response::Response;
use crate::ui::Ui;

const PADS: usize = 16;
const MEMORY_PADS: usize = 32;

// The controls.
const MODE: u32 = 1;
const PAD: u32 = 16;
const PAD_LAST: u32 = PAD + PADS as u32 - 1;
const DELETE: u32 = 48;
const DELETE_LAST: u32 = DELETE + PADS as u32 - 1;

/// How the pads are placed.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// Columns of four.
    List,
    /// One column.
    Column,
    /// Four in a row, as on a controller.
    Grid,
}

#[repr(C)]
struct RawPad {
    set: bool,
    loop_: bool,
    color: Color32,
    start: f64,
    comment: *const u8,
    comment_length: usize,
}

impl RawPad {
    fn of(c: Option<&Cue>, color: impl Fn(&Cue) -> Color32) -> Self {
        RawPad {
            set: c.is_some(),
            loop_: c.is_some_and(|c| c.end.is_some()),
            color: c.map_or(Color32::BLACK, color),
            start: c.map_or(0.0, |c| c.start),
            comment: c.map_or(std::ptr::null(), |c| c.comment.as_ptr()),
            comment_length: c.map_or(0, |c| c.comment.len()),
        }
    }
}

#[repr(C)]
struct RawMemory {
    form: Form,
    count: u32,
    pads: [RawPad; MEMORY_PADS],
}

#[repr(C)]
struct RawPads {
    form: Form,
    loaded: bool,
    choose: bool,
    chosen: u32,
    writing: u32,
    pads: [RawPad; PADS],
}

extern "C" {
    fn pads_mode_show(p: *mut RawPanel, r: Area, mode: *const u8, length: usize, tips: bool) -> bool;
    fn hot_pads_show(p: *mut RawPanel, r: Area, h: *const RawPads, scrolled: *mut f32) -> u32;
    fn hot_pads_field(pad: Area, form: Form) -> Area;
    fn memory_pads_show(p: *mut RawPanel, r: Area, m: *const RawMemory, scrolled: *mut f32) -> u32;
}

#[derive(Clone, Debug)]
struct HotPads {
    form: Form,
    loaded: bool,
    /// Only one of them is wanted, and which one is.
    choose: bool,
    chosen: Option<i32>,
    /// The one whose comment is in a field.
    writing: Option<usize>,
    cues: [Option<Cue>; PADS],
}

impl HotPads {
    /// Returns the control that was used, and how far they are scrolled now, from 0 to 1.
    fn show(&self, ui: &Ui, r: Rect, mut scrolled: f32) -> (u32, f32, Controls) {
        let raw = RawPads {
            form: self.form,
            loaded: self.loaded,
            choose: self.choose,
            chosen: self.chosen.map_or(0, |n| n as u32 + 1),
            writing: self.writing.map_or(0, |n| n as u32 + 1),
            pads: std::array::from_fn(|n| RawPad::of(self.cues[n].as_ref(), |c| hotcue_color(c.color))),
        };
        // SAFETY: `raw` and its texts live until it returns.
        let (used, controls) = show_in(ui, ui.id().with("hot_pads"), r, &Pictures::default(), |p, r| unsafe { hot_pads_show(p, r, &raw, &mut scrolled) });
        (used, scrolled, controls)
    }
}

/// The button that opens the list of modes, for which the list needs it.
pub(crate) fn mode_button(ui: &Ui, r: Rect, mode: &str, tips: bool) -> Option<Response> {
    // SAFETY: `mode` lives until it returns.
    let (_, controls) = show_in(ui, ui.id().with("pads_mode"), r, &Pictures::default(), |p, r| unsafe { pads_mode_show(p, r, mode.as_ptr(), mode.len(), tips) });
    controls.get(MODE).cloned()
}

/// HOT CUE. `choose`: for KEYBOARD, where a pad chooses the cue that the keys play.
pub(crate) fn hot_cues(app: &mut App, ui: &mut Ui, r: Rect, n: u8, form: Form, choose: bool) {
    let deck = (n as usize).min(3);
    let slot = PadMode::HotCue.value() as usize;
    let cues: [Option<Cue>; PADS] = std::array::from_fn(|n| app.deck.cues.iter().find(|c| c.kind == CueKind::Hot && c.slot == n as i32).cloned());
    let state = HotPads {
        form,
        loaded: app.deck.track.is_some(),
        choose,
        chosen: app.pads.deck[deck].key_cue,
        writing: app.deck.editing_comment.filter(|_| !choose).and_then(|id| cues.iter().position(|c| c.as_ref().is_some_and(|c| c.id == id))),
        cues,
    };
    let (used, scrolled, controls) = state.show(ui, r, app.pads.deck[deck].scroll[slot].unwrap_or(0.0));
    app.pads.deck[deck].scroll[slot] = Some(scrolled);
    match used {
        PAD..=PAD_LAST if choose => app.pad_key_cue((used - PAD) as i32),
        PAD..=PAD_LAST => app.hot_cue_down((used - PAD) as i32),
        DELETE..=DELETE_LAST => {
            if let Some(c) = &state.cues[(used - DELETE) as usize] {
                app.delete_cue(c.id);
            }
        }
        _ => {}
    }
    if !choose {
        for (n, c) in state.cues.iter().enumerate() {
            if let (Some(c), Some(pad)) = (c, controls.get(PAD + n as u32)) {
                if used != DELETE + n as u32 {
                    pad.right_menu(|ui| crate::ui_player::hot_cue_menu(app, ui, c));
                }
            }
        }
    }
    if let Some((n, c)) = state.writing.and_then(|n| Some((n, state.cues[n].as_ref()?))) {
        if let Some(pad) = controls.get(PAD + n as u32) {
            // SAFETY: it only computes.
            let field = crate::c_cues::rect(unsafe { hot_pads_field(crate::c_cues::area(pad.rect), form) });
            crate::c_cues::write_comment(app, ui, field, c);
        }
    }
    // A pad held while paused plays until it is let go (and SLIP comes back).
    let held = app.deck.hot_preview.is_some() || app.player.state.lock().slip_hold;
    if held && !ui.seen(|i| i.pointer.any_down()) && !crate::keycmd::holding(n) {
        app.hot_cue_up();
    }
}

#[derive(Clone, Debug)]
struct MemoryPads {
    form: Form,
    cues: Vec<Cue>,
}

impl MemoryPads {
    /// As for HotPads.
    fn show(&self, ui: &Ui, r: Rect, scrolled: &mut f32) -> u32 {
        // Two columns at least.
        let count = (self.cues.len().div_ceil(4).max(2) * 4).min(MEMORY_PADS);
        let color = |c: &Cue| if c.color == 0 { hex(0xE61E1E) } else { label_color(c.color) };
        let raw = RawMemory { form: self.form, count: count as u32, pads: std::array::from_fn(|n| RawPad::of(self.cues.get(n), color)) };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("memory_pads"), r, &Pictures::default(), |p, r| unsafe { memory_pads_show(p, r, &raw, scrolled) }).0
    }
}

pub(crate) fn memory_cues(app: &mut App, ui: &Ui, r: Rect, n: u8, form: Form) {
    let deck = (n as usize).min(3);
    let slot = PadMode::MemoryCue.value() as usize;
    let state = MemoryPads { form, cues: app.memory_cues() };
    let mut scrolled = app.pads.deck[deck].scroll[slot].unwrap_or(0.0);
    let used = state.show(ui, r, &mut scrolled);
    app.pads.deck[deck].scroll[slot] = Some(scrolled);
    let cue = |first: u32| used.checked_sub(first).and_then(|n| state.cues.get(n as usize));
    if let Some(c) = cue(DELETE) {
        app.delete_cue(c.id);
    } else if let Some(c) = cue(PAD) {
        if crate::prefs_bridge::memory_call_locked(app) {
            return;
        }
        app.seek(c.start);
        if let Some(e) = c.end.filter(|e| *e > c.start) {
            app.player.state.lock().loop_range = Some((c.start, e));
            app.deck.last_loop = Some((c.start, e));
        }
        if !app.playing() {
            app.deck.cue_point = c.start;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::fmt_time;
    use crate::c_deck_side::tests::{compare, compare_in};
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if, press_if};
    use crate::ui_player::press_fired;
    use crate::gui::old::Painter;
    use crate::gui::{pos2, vec2, Align2, Stroke, Vec2};
    use crate::gui::{FontId, Sense};
    use rand::rngs::StdRng;
    use rand::Rng;

    pub(crate) const BAR: f32 = 5.0;

    pub(crate) fn arial(size: f32) -> FontId {
        FontId::new(size * 0.87, crate::gui::FontFamily::Name("arial".into()))
    }

    pub(crate) fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
    }

    /// The button as it was drawn before.
    fn old_mode(mode: &str, ui: &mut Ui, r: Rect) -> bool {
        let p = ui.painter().clone();
        let resp = crate::c_react::at(ui, r, ui.id().with("padmode"), Sense::click());
        p.rect_filled(r, 2.0, hl(&resp, gy(0x282828), blend(gy(0x282828), Color32::WHITE, 0.1)));
        let avail = r.width() - 7.5 - 17.5;
        let wide = p.measure(mode.to_string(), caps(8.7), WHITE.c()).size().x;
        let mut size = 8.7 * (avail / wide.max(1.0)).clamp(0.7, 1.0);
        // (It did this only once, and then some names touched the arrow.)
        while size > 6.3 && p.measure(mode.to_string(), caps(size), WHITE.c()).size().x > avail {
            size -= 0.2;
        }
        p.write(pos2(r.min.x + 7.5, r.center().y), Align2::LEFT_CENTER, mode, caps(size), WHITE.c());
        crate::c_marks::arrow_down(&p, pos2(r.max.x - 8.5, r.center().y + 0.5), 1.35, WHITE.c());
        resp.tip("Displays the PAD mode.").clicked()
    }

    /// The view, and how far the pads are moved, as it was before.
    pub(crate) fn old_scroll(ui: &mut Ui, area: Rect, frac: &mut f32, content: f32, vertical: bool) -> (Rect, f32) {
        let p = ui.painter().clone();
        let view = if vertical { Rect::from_min_max(area.min, pos2(area.max.x - BAR, area.max.y)) } else { Rect::from_min_max(area.min, pos2(area.max.x, area.max.y - BAR)) };
        let len = if vertical { view.height() } else { view.width() };
        let over = (content - len).max(0.0);
        if over <= 0.5 {
            *frac = 0.0;
            return (view, 0.0);
        }
        let strip = if vertical { Rect::from_min_max(pos2(area.max.x - BAR, area.min.y), area.max) } else { Rect::from_min_max(pos2(area.min.x, area.max.y - BAR), area.max) };
        let full = if vertical { strip.height() } else { strip.width() };
        let thumb = (full * len / content).max(12.0);
        let resp = crate::c_react::at(ui, strip.expand(2.0), ui.id().with("padscroll"), Sense::click_and_drag());
        if resp.dragged() {
            *frac += if vertical { resp.drag_delta().y } else { resp.drag_delta().x } / (full - thumb).max(1.0);
        } else if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                let at = if vertical { pp.y - strip.min.y } else { pp.x - strip.min.x };
                let t0 = *frac * (full - thumb);
                if at < t0 {
                    *frac -= len / over;
                } else if at > t0 + thumb {
                    *frac += len / over;
                }
            }
        }
        *frac = frac.clamp(0.0, 1.0);
        let t0 = *frac * (full - thumb);
        if vertical {
            p.rect_filled(Rect::from_min_max(pos2(strip.max.x - 2.0, strip.min.y), strip.max), 0.0, gy(0x323232));
            p.rect_filled(Rect::from_min_size(pos2(strip.max.x - 3.0, strip.min.y + t0), vec2(3.0, thumb)), 0.0, gy(0x555555));
        } else {
            p.rect_filled(Rect::from_min_max(pos2(strip.min.x, strip.max.y - 2.0), strip.max), 0.0, gy(0x323232));
            p.rect_filled(Rect::from_min_size(pos2(strip.min.x + t0, strip.max.y - 3.0), vec2(thumb, 3.0)), 0.0, gy(0x555555));
        }
        (view, (*frac * over).round())
    }

    pub(crate) fn old_body(ui: &mut Ui, p: &Painter, r: Rect, clip: Rect, id: crate::gui::Id, radius: f32, enabled: bool, lit: bool) -> crate::response::Response {
        old_body_of(ui, p, r, clip, id, radius, enabled, lit, BG1.c())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn old_body_of(ui: &mut Ui, p: &Painter, r: Rect, clip: Rect, id: crate::gui::Id, radius: f32, enabled: bool, lit: bool, face: Color32) -> crate::response::Response {
        let resp = crate::c_react::at(ui, r.intersect(clip), id, Sense::click());
        let mut fill = hl_if(&resp, enabled, face, blend(face, Color32::WHITE, 0.1));
        let dn = press_if(&resp, enabled);
        if dn > 0.0 {
            fill = crate::motion::mix(fill, blend(BG2.c(), fill, 0.7), dn);
        }
        p.rect_filled(r, radius, fill);
        if lit {
            p.rect_stroke(r, radius, Stroke::new(1.0_f32, hex(0x1473EB)), egui::StrokeKind::Inside);
        }
        resp
    }

    /// The pads as they were drawn before. (A comment that is too long now ends with "…", so there are only short ones.)
    fn old_pads(s: &HotPads, ui: &mut Ui, area: Rect, frac: &mut f32) -> u32 {
        let mut used = 0;
        let grid = s.form == Form::Grid;
        let (w, h) = (area.width(), area.height());
        let (cw, ch, pitch) = match s.form {
            Form::Grid => (((w - BAR - 6.0) / 4.0).floor(), ((2.0 * h + 1.0 - 6.0) / 4.0).floor(), 0.0),
            Form::Column => ((w - BAR).floor(), 19.0, 21.0),
            Form::List => (((2.0 * w + 1.0 - 6.0) / 4.0).floor(), ((h - BAR - 6.0) / 4.0).floor(), 0.0),
        };
        let (view, off) = match s.form {
            Form::Grid => old_scroll(ui, area, frac, 4.0 * (ch + 2.0) - 2.0, true),
            Form::Column => old_scroll(ui, area, frac, 16.0 * pitch - 2.0, true),
            Form::List => old_scroll(ui, area, frac, 4.0 * (cw + 2.0) - 2.0, false),
        };
        let o = if s.form == Form::List { view.min - vec2(off, 0.0) } else { view.min - vec2(0.0, off) };
        let p = ui.painter().with_clip_rect(view);
        let font = arial(if grid { 15.0 } else { 12.0 });
        for slot in 0..PADS {
            let (col, row) = match s.form {
                Form::Grid => (slot % 4, slot / 4),
                Form::Column => (0, slot),
                Form::List => (slot / 4, slot % 4),
            };
            let pr = Rect::from_min_size(o + vec2(col as f32 * (cw + 2.0), row as f32 * (ch + 2.0)), vec2(cw, ch));
            if !pr.intersect(view).is_positive() {
                continue;
            }
            let letter = ((b'A' + slot as u8) as char).to_string();
            let cue = &s.cues[slot];
            let lit = s.choose && s.chosen == Some(slot as i32) && cue.is_some();
            let resp = old_body(ui, &p, pr, view, ui.id().with(("hotpad", slot)), 2.0, s.loaded, lit);
            let cy = pr.center().y;
            let mut over_delete = false;
            match cue {
                Some(c) if grid => {
                    let chip = Rect::from_center_size(pr.center(), vec2(15.0, 15.0));
                    p.rect_filled(chip, 0.0, hotcue_color(c.color));
                    p.write(chip.center(), Align2::CENTER_CENTER, &letter, font.clone(), Color32::BLACK);
                }
                Some(c) => {
                    let chip = Rect::from_min_size(pos2(pr.min.x + 10.0, (cy - 5.5).round()), vec2(11.0, 11.0));
                    p.rect_filled(chip, 0.0, hotcue_color(c.color));
                    p.write(chip.center(), Align2::CENTER_CENTER, &letter, arial(10.5), Color32::BLACK);
                    let tr = p.write(pos2(pr.min.x + 31.0, cy), Align2::LEFT_CENTER, fmt_time(c.start, false), FontId::proportional(10.7), gy(0xF4F4F4));
                    let mut x = tr.max.x.max(pr.min.x + 60.0) + 7.0;
                    if !c.comment.is_empty() {
                        x = p.write(pos2(x, cy), Align2::LEFT_CENTER, &c.comment, FontId::proportional(10.7), gy(0xF4F4F4)).max.x + 4.0;
                    }
                    if c.end.is_some() {
                        p.rect_stroke(Rect::from_min_size(pos2(x, cy - 3.3), vec2(11.0, 6.6)), 3.0, Stroke::new(1.4_f32, LOOP), egui::StrokeKind::Inside);
                    }
                    let dr = Rect::from_min_size(pos2(pr.max.x - 24.0, cy - 7.0), vec2(14.0, 14.0));
                    if !s.choose {
                        let part = dr.intersect(view);
                        let dresp = part.is_positive().then(|| crate::c_react::at(ui, part, ui.id().with(("hotdel", slot)), Sense::click()));
                        let col = dresp.as_ref().map_or(gy(0x969696), |d| hl(d, gy(0x969696), WHITE.c()));
                        crate::icons_player::cross(&p, dr.center(), 8.0, 1.0, col);
                        if let Some(d) = dresp {
                            over_delete = d.hovered() || d.is_pointer_button_down_on();
                            if d.tip("Clear a Hot Cue.").clicked() {
                                used = DELETE + slot as u32;
                            }
                        }
                    }
                }
                None => {
                    let at = if grid { pr.center() } else { pos2(pr.min.x + 15.5, cy) };
                    p.write(at, Align2::CENTER_CENTER, &letter, font.clone(), gy(0x646464));
                }
            }
            if press_fired(ui, &resp) && s.loaded && !over_delete && used == 0 {
                used = PAD + slot as u32;
            }
        }
        used
    }

    fn some(rng: &mut StdRng, form: Form) -> HotPads {
        HotPads {
            form,
            loaded: rng.gen_bool(0.8),
            choose: rng.gen_bool(0.2),
            chosen: rng.gen_bool(0.7).then(|| rng.gen_range(0..PADS as i32)),
            writing: None,
            cues: std::array::from_fn(|n| {
                let start = rng.gen_range(0.0..800.0);
                rng.gen_bool(0.6).then(|| Cue {
                    id: n as i64 + 1,
                    track_id: 1,
                    kind: CueKind::Hot,
                    slot: n as i32,
                    start,
                    end: rng.gen_bool(0.3).then_some(start + 4.0),
                    color: rng.gen_range(0..63),
                    comment: ["", "", "in", "Vocal"][rng.gen_range(0..4)].into(),
                    active_loop: false,
                })
            }),
        }
    }

    fn pads(form: Form, size: Vec2, seeds: std::ops::Range<u64>) {
        let (mut presses, mut deletes, mut scrolls) = (0, 0, 0);
        for seed in seeds {
            let aims: Vec<Vec2> = match form {
                Form::List => [(80.0, 10.0), (80.0, 70.0), (162.0, 10.0), (162.0, 50.0), (260.0, 30.0), (342.0, 50.0), (342.0, 72.0), (20.0, 84.0), (300.0, 85.0)].map(|a| vec2(a.0, a.1)).into(),
                Form::Column => (0..8).flat_map(|n| [vec2(100.0, 10.0 + n as f32 * 20.0), vec2(247.0, 10.0 + n as f32 * 20.0)]).chain([vec2(267.0, 20.0), vec2(267.0, 140.0)]).collect(),
                Form::Grid => (0..8).map(|n| vec2(45.0 + 88.0 * (n % 4) as f32, 20.0 + 44.0 * (n / 4) as f32)).chain([vec2(357.0, 10.0), vec2(357.0, 80.0)]).collect(),
            };
            // Each side has its own place of the bar.
            let at = [0.0_f32, 0.37, 1.0][seed as usize % 3];
            let (one, two) = (std::cell::Cell::new(at), std::cell::Cell::new(at));
            let all = compare_in(
                seed,
                size,
                &aims,
                true,
                |rng| some(rng, form),
                |s, ui, r| {
                    let mut f = one.get();
                    let used = old_pads(s, ui, r, &mut f);
                    one.set(f);
                    (used, (f * 1e4).round() as i32)
                },
                |s, ui, r| {
                    let (used, f, _) = s.show(ui, r, two.get());
                    two.set(f);
                    (used, (f * 1e4).round() as i32)
                },
            );
            presses += all.iter().filter(|u| (PAD..=PAD_LAST).contains(&u.0)).count();
            deletes += all.iter().filter(|u| u.0 >= DELETE).count();
            scrolls += all.windows(2).filter(|w| w[0].1 != w[1].1).count();
        }
        println!("{form:?}: {presses} pressed, {deletes} deleted, {scrolls} scrolled");
        assert!(presses > 20 && scrolls > 3 && (deletes > 5) == (form != Form::Grid));
    }

    #[test]
    fn list_as_before() {
        pads(Form::List, vec2(359.0, 87.0), 0..40);
        pads(Form::List, vec2(334.0, 77.0), 40..80);
    }

    #[test]
    fn column_as_before() {
        pads(Form::Column, vec2(269.0, 160.0), 0..60);
    }

    #[test]
    fn grid_as_before() {
        pads(Form::Grid, vec2(359.0, 87.0), 0..60);
    }

    /// MEMORY CUE as it was drawn before. (Here too only with short comments.)
    fn old_memory(s: &MemoryPads, ui: &mut Ui, area: Rect, frac: &mut f32) -> u32 {
        let mut used = 0;
        let count = s.cues.len().div_ceil(4).max(2) * 4;
        let column = s.form == Form::Column;
        let cw = if column { (area.width() - BAR).floor() } else { ((area.width() - 2.0) / 2.0).floor() };
        let ch = if column { 19.0 } else { ((area.height() - BAR - 6.0) / 4.0).floor() };
        let (view, off) = if column { old_scroll(ui, area, frac, count as f32 * 21.0 - 2.0, true) } else { old_scroll(ui, area, frac, (count / 4) as f32 * (cw + 2.0) - 2.0, false) };
        let o = if column { view.min - vec2(0.0, off) } else { view.min - vec2(off, 0.0) };
        let p = ui.painter().with_clip_rect(view);
        for i in 0..count {
            let (col, row) = if column { (0, i) } else { (i / 4, i % 4) };
            let r = Rect::from_min_size(o + vec2(col as f32 * (cw + 2.0), row as f32 * (ch + 2.0)), vec2(cw, ch));
            if !r.intersect(view).is_positive() {
                continue;
            }
            let Some(c) = s.cues.get(i) else {
                p.rect_filled(r, 2.0, BG1);
                continue;
            };
            let resp = old_body(ui, &p, r, view, ui.id().with(("mempad", i)), 2.0, true, false);
            let cy = r.center().y;
            let col = if c.end.is_some() { LOOP } else if c.color == 0 { hex(0xE61E1E) } else { label_color(c.color) };
            let at = pos2(r.min.x + 14.0, cy);
            p.add(crate::gui::old::Shape::convex_polygon(vec![at + vec2(3.5, 0.0), at + vec2(-3.5, -4.0), at + vec2(-3.5, 4.0)], col, Stroke::NONE));
            let ms = (c.start * 1000.0).round() as u64;
            let tr = p.write(pos2(r.min.x + 26.0, cy), Align2::LEFT_CENTER, format!("{:02}:{:02}:{:03}", ms / 60000, (ms / 1000) % 60, ms % 1000), FontId::proportional(10.7), gy(0xF4F4F4));
            if !c.comment.is_empty() {
                p.write(pos2(tr.max.x + 8.0, cy), Align2::LEFT_CENTER, &c.comment, FontId::proportional(10.7), gy(0xF4F4F4));
            }
            let dr = Rect::from_min_size(pos2(r.max.x - 24.0, cy - 7.0), vec2(14.0, 14.0));
            let part = dr.intersect(view);
            let dresp = part.is_positive().then(|| crate::c_react::at(ui, part, ui.id().with(("memdel", i)), Sense::click()));
            crate::icons_player::cross(&p, dr.center(), 8.0, 1.0, dresp.as_ref().map_or(gy(0x969696), |d| hl(d, gy(0x969696), WHITE.c())));
            let over = dresp.as_ref().is_some_and(|d| d.hovered() || d.is_pointer_button_down_on());
            if dresp.is_some_and(|d| d.clicked()) {
                used = DELETE + i as u32;
            } else if press_fired(ui, &resp) && !over && used == 0 {
                used = PAD + i as u32;
            }
        }
        used
    }

    #[test]
    fn memory_as_before() {
        for form in [Form::List, Form::Column] {
            let (size, aims) = if form == Form::List {
                (vec2(334.0, 77.0), [(80.0, 10.0), (80.0, 60.0), (150.0, 10.0), (150.0, 45.0), (260.0, 30.0), (318.0, 28.0), (20.0, 74.0), (300.0, 75.0)].map(|a| vec2(a.0, a.1)).to_vec())
            } else {
                (vec2(269.0, 160.0), (0..8).flat_map(|n| [vec2(100.0, 10.0 + n as f32 * 20.0), vec2(247.0, 10.0 + n as f32 * 20.0)]).chain([vec2(267.0, 20.0), vec2(267.0, 140.0)]).collect())
            };
            let (mut presses, mut deletes, mut scrolls) = (0, 0, 0);
            for seed in 0..60 {
                let at = [0.0_f32, 0.37, 1.0][seed as usize % 3];
                let (one, two) = (std::cell::Cell::new(at), std::cell::Cell::new(at));
                let end = |at: &std::cell::Cell<f32>, now: f32, used: u32| {
                    at.set(now);
                    (used, (now * 1e4).round() as i32)
                };
                let some = |rng: &mut StdRng| {
                    let cues = (0..rng.gen_range(0..11)).map(|n| {
                        let start = rng.gen_range(0.0..800.0);
                        Cue { id: n, track_id: 1, kind: CueKind::Memory, slot: -1, start, end: rng.gen_bool(0.3).then_some(start + 4.0), color: rng.gen_range(0..9), comment: ["", "in", "Vocal"][rng.gen_range(0..3)].into(), active_loop: false }
                    });
                    MemoryPads { form, cues: cues.collect() }
                };
                let all = compare_in(
                    seed,
                    size,
                    &aims,
                    true,
                    some,
                    |s, ui, r| {
                        let mut now = one.get();
                        let used = old_memory(s, ui, r, &mut now);
                        end(&one, now, used)
                    },
                    |s, ui, r| {
                        let mut now = two.get();
                        let used = s.show(ui, r, &mut now);
                        end(&two, now, used)
                    },
                );
                presses += all.iter().filter(|u| (PAD..DELETE).contains(&u.0)).count();
                deletes += all.iter().filter(|u| u.0 >= DELETE).count();
                scrolls += all.windows(2).filter(|w| w[0].1 != w[1].1).count();
            }
            println!("{form:?}: {presses} pressed, {deletes} deleted, {scrolls} scrolled");
            assert!(presses > 20 && deletes > 5 && scrolls > 3);
        }
    }

    #[test]
    fn mode_as_before() {
        let names = ["HOT CUE", "SLICER", "ACT. CENSR", "KEYBOARD", "MEMORY CUE", "KEY SHIFT", "A LONG NAME OF A USER"];
        let clicks: usize = (0..40).map(|seed| compare(seed, vec2(70.0, 20.0), &[vec2(35.0, 10.0)], |rng| names[rng.gen_range(0..names.len())], |s, ui, r| old_mode(s, ui, r), |s, ui, r| mode_button(ui, r, s, true).is_some_and(|b| b.clicked())).into_iter().filter(|c| *c).count()).sum();
        assert!(clicks > 20);
    }
}
