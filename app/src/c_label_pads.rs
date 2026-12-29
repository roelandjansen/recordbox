//! The pads for BEAT JUMP, BEAT LOOP, KEY SHIFT, KEYBOARD and USER of a deck in PERFORMANCE, and what is below them, from the C
//! library (c/ui/perf_pads.h). Here is only what they tell and what they do.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_label::Label;
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_perf_pads::Form;
use crate::model::CueKind;
use crate::pads::*;
use crate::theme::hotcue_color;
use eframe::egui::{Color32, Id, Rect, Ui};

const PADS: usize = 32;

// The controls.
const BACK: u32 = 3;
const ON: u32 = 4;
const EDIT: u32 = 5;
const CUE: u32 = 6;
const PAD: u32 = 16;

/// How large the letters are, also those of BEAT LOOP in PAD Display.
const SIZE: f32 = 10.44;
const LARGE: f32 = 12.18;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawPad {
    label: *const u8,
    length: usize,
    lit: bool,
    edge: bool,
    off: bool,
    arrow: i32,
    cue: u8,
    set: bool,
    color: Color32,
}

#[repr(C)]
struct RawPads {
    form: Form,
    page: bool,
    loaded: bool,
    size: f32,
    count: u32,
    pads: [RawPad; PADS],
}

#[repr(C)]
#[derive(Clone, Debug)]
struct Jumps {
    form: Form,
    loaded: bool,
    looping: bool,
    /// The arrow that was pressed and is still held, from 1.
    held: u32,
    /// Of the four in PAD Display.
    first: u32,
}

extern "C" {
    fn label_pads_show(p: *mut RawPanel, r: Area, l: *const RawPads, scrolled: *mut f32) -> u32;
    fn jump_pads_show(p: *mut RawPanel, r: Area, j: *const Jumps, scrolled: *mut f32) -> u32;
    fn pads_pages_show(p: *mut RawPanel, r: Area, back: bool, on: bool, what: *const u8, length: usize, tips: bool) -> u32;
    fn pads_keys_show(p: *mut RawPanel, r: Area, right: bool, editing: bool, cue: u8, tips: bool) -> u32;
}

#[derive(Clone, Debug, Default)]
struct LabelPad {
    /// None: there is no pad, only its face.
    label: Option<String>,
    lit: bool,
    /// Otherwise it has a gray edge.
    edge: bool,
    /// It does nothing, also with a track.
    off: bool,
    /// Beside the text: -1: on its left, back; 1: on its right, on.
    arrow: i32,
    /// It is for this hot cue.
    cue: Option<u8>,
    /// That one is set, with this colour, and the text is about it.
    set: Option<Color32>,
}

#[derive(Clone, Debug)]
struct LabelPads {
    form: Form,
    /// They are all there is on this page, and do not scroll.
    page: bool,
    loaded: bool,
    size: f32,
    pads: Vec<LabelPad>,
}

impl LabelPads {
    /// Returns the pad that was pressed.
    fn show(&self, ui: &Ui, id: Id, r: Rect, scrolled: &mut f32) -> Option<usize> {
        let raw = |p: &LabelPad| RawPad {
            label: p.label.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            length: p.label.as_ref().map_or(0, |s| s.len()),
            lit: p.lit,
            edge: p.edge,
            off: p.off,
            arrow: p.arrow,
            cue: p.cue.map_or(0, |n| b'A' + n),
            set: p.set.is_some(),
            color: p.set.unwrap_or_default(),
        };
        let none = LabelPad::default();
        let raw = RawPads {
            form: self.form,
            page: self.page,
            loaded: self.loaded,
            size: self.size,
            count: self.pads.len().min(PADS) as u32,
            pads: std::array::from_fn(|n| raw(self.pads.get(n).unwrap_or(&none))),
        };
        // SAFETY: `raw` and its texts live until it returns.
        let (used, _) = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { label_pads_show(p, r, &raw, scrolled) });
        used.checked_sub(PAD).map(|n| n as usize)
    }
}

impl Jumps {
    /// Returns the arrow that was pressed.
    fn show(&self, ui: &Ui, r: Rect, scrolled: &mut f32) -> Option<u8> {
        // SAFETY: `self` lives until it returns.
        let (used, _) = show_in(ui, ui.id().with(("jump_pads", self.first)), r, &Pictures::default(), |p, r| unsafe { jump_pads_show(p, r, self, scrolled) });
        used.checked_sub(PAD).map(|n| n as u8)
    }
}

/// The buttons for the page before and the next one, if there are. Returns whether it is the next one.
pub(crate) fn pages(ui: &Ui, r: Rect, back: bool, on: bool, what: &str, tips: bool) -> Option<bool> {
    // SAFETY: `what` lives until it returns.
    match show_in(ui, ui.id().with("pads_pages"), r, &Pictures::default(), |p, r| unsafe { pads_pages_show(p, r, back, on, what.as_ptr(), what.len(), tips) }).0 {
        BACK => Some(false),
        ON => Some(true),
        _ => None,
    }
}

/// How far the pads of a mode are scrolled.
fn scrolled(app: &mut App, n: usize, mode: PadMode) -> &mut Option<f32> {
    &mut app.pads.deck[n].scroll[mode.value() as usize]
}

/// `below`: the place for the buttons for pages.
pub(crate) fn beat_jump(app: &mut App, ui: &Ui, r: Rect, below: Rect, n: u8, form: Form) {
    let n = (n as usize).min(3);
    let page = app.prefs.pads.beat_jump_page[n].clamp(1, 9);
    let state = Jumps {
        form,
        loaded: app.deck.track.is_some(),
        looping: app.loop_active().is_some(),
        held: app.pads.deck[n].jump_down.map_or(0, |id| id as u32 + 1),
        first: if form == Form::Grid { jump_page_cells(page)[0] as u32 } else { 0 },
    };
    let mut at = scrolled(app, n, PadMode::BeatJump).unwrap_or(0.0);
    let pressed = state.show(ui, r, &mut at);
    if let Some(id) = pressed {
        app.pad_beat_jump(id);
        app.pads.deck[n].jump_down = Some(id);
    }
    if app.pads.deck[n].jump_down.is_some() && !ui.input(|i| i.pointer.any_down()) {
        app.pads.deck[n].jump_down = None;
    }
    if form != Form::Grid {
        *scrolled(app, n, PadMode::BeatJump) = Some(at);
    } else if let Some(on) = pages(ui, below, page > 1, page < 9, &format!("PAGE {page}"), app.prefs.tooltips) {
        app.prefs.pads.beat_jump_page[n] = jump_page_step(page, on, ui.input(|i| i.modifiers.shift));
        app.save_prefs();
    }
}

pub(crate) fn beat_loop(app: &mut App, ui: &Ui, r: Rect, n: u8, form: Form) {
    let n = (n as usize).min(3);
    let lit = app.beat_loop_lit();
    let state = LabelPads {
        form,
        page: false,
        loaded: app.deck.track.is_some(),
        size: if form == Form::Grid { LARGE } else { SIZE },
        pads: LOOP_LABELS.iter().enumerate().map(|(i, s)| LabelPad { label: Some(s.to_string()), lit: lit == Some(i), ..LabelPad::default() }).collect(),
    };
    let mut at = scrolled(app, n, PadMode::BeatLoop).unwrap_or(0.0);
    let pressed = state.show(ui, ui.id().with("loop_pads"), r, &mut at);
    *scrolled(app, n, PadMode::BeatLoop) = Some(at);
    if let Some(i) = pressed {
        app.pad_beat_loop(i);
    }
}

/// KEY SHIFT, or KEYBOARD.
pub(crate) fn keys(app: &mut App, ui: &Ui, r: Rect, below: Rect, n: u8, form: Form, keyboard: bool) {
    let deck = (n as usize).min(3);
    let mode = if keyboard { PadMode::Keyboard } else { PadMode::KeyShift };
    let page = if keyboard { app.prefs.pads.keyboard_page[deck] } else { app.prefs.pads.key_shift_page[deck] }.clamp(1, 5);
    let (current, key_sync, s1) = (app.pad_current_key(), app.deck.x.key_sync, app.key_scale1());
    let paged = form == Form::Grid;
    // The places of a page, or all in a list from +12 down.
    let places: Vec<usize> = if paged { (page as usize - 1) * 8..page as usize * 8 } else { 0..0 }.chain(if paged { vec![] } else { key_list_in(s1) }).collect();
    let state = LabelPads {
        form,
        page: paged,
        loaded: app.deck.track.is_some(),
        size: SIZE,
        pads: places
            .iter()
            .map(|&at| {
                let key = key_at_in(at, s1);
                let lit = match key {
                    KEY_SYNC => key_sync,
                    k => key_semis(k).is_some_and(|s| s == current) && (-12..=12).contains(&k),
                };
                LabelPad { label: (key != KEY_NONE).then(|| key_label_in(at, !paged, s1)), lit, edge: key == 0, ..LabelPad::default() }
            })
            .collect(),
    };
    let mut at = scrolled(app, deck, mode).unwrap_or(0.0);
    let id = ui.id().with(("key_pads", keyboard, if paged { page } else { 0 }));
    let pressed = state.show(ui, id, r, &mut at);
    if let Some(&at) = pressed.and_then(|n| places.get(n)) {
        if keyboard {
            app.pad_keyboard_down(at);
        } else {
            app.pad_key(at);
        }
    }
    if !paged {
        *scrolled(app, deck, mode) = Some(at);
    } else {
        let what = if keyboard { "Change the page of the KEYBOARD mode." } else { "Change the page of the KEY SHIFT mode." };
        if let Some(on) = pages(ui, below, page > 1, page < 5, what, app.prefs.tooltips) {
            let page = if on { page + 1 } else { page - 1 };
            if keyboard {
                app.prefs.pads.keyboard_page[deck] = page;
            } else {
                app.prefs.pads.key_shift_page[deck] = page;
            }
            app.save_prefs();
        }
    }
    if keyboard {
        let held = app.deck.hot_preview.is_some() || app.player.state.lock().slip_hold;
        if held && !ui.input(|i| i.pointer.any_down()) && !crate::keycmd::holding(n) {
            app.pad_keyboard_up();
        }
    }
}

/// What a pad of USER shows. (Those for samples and patterns work without a track.)
fn user_pad(app: &App, item: &PadItem) -> LabelPad {
    let loaded = app.deck.track.is_some();
    let named = LabelPad { label: Some(user_label(item)), off: !loaded, ..LabelPad::default() };
    match user_act(item) {
        UserAct::HotCue(slot) => {
            let cue = app.deck.cues.iter().find(|c| c.kind == CueKind::Hot && c.slot == slot);
            let about = cue.map_or(String::new(), |c| {
                let ms = (c.start * 1000.0).round() as u64;
                let key = item.key.as_ref().map_or(String::new(), |k| format!("  KEY {k}"));
                format!("{:02}:{:02}:{:03}{key}", ms / 60000, (ms / 1000) % 60, ms % 1000)
            });
            LabelPad { label: Some(about), cue: Some(slot as u8), set: cue.map(|c| hotcue_color(c.color)), ..named }
        }
        UserAct::BeatJump(beats, on) => LabelPad { label: Some(beats.map_or("FINE".into(), crate::player_ext::beats_text)), arrow: if on { 1 } else { -1 }, ..named },
        UserAct::BeatLoop(beats) => LabelPad { lit: app.beat_loop_lit().is_some_and(|n| Some(n) == loop_pad_for(beats)), ..named },
        UserAct::Key(key) => LabelPad { lit: key_semis(key) == Some(app.pad_current_key()), ..named },
        UserAct::Sampler(_) | UserAct::SeqCall(_) | UserAct::PadFx(..) | UserAct::SampleScratch(_) | UserAct::Transport(Transport::Track(_)) => LabelPad { off: false, ..named },
        UserAct::Other => LabelPad { off: true, ..named },
        _ => named,
    }
}

/// The 16 pads of USER `which`, from 0.
pub(crate) fn user(app: &mut App, ui: &Ui, r: Rect, n: u8, form: Form, which: u8) {
    let n = (n as usize).min(3);
    let mode = PadMode::User(which);
    let items = app.user_items(which as usize);
    let state = LabelPads { form, page: false, loaded: true, size: SIZE, pads: items.iter().take(16).map(|item| user_pad(app, item)).collect() };
    let mut at = scrolled(app, n, mode).unwrap_or(0.0);
    let pressed = state.show(ui, ui.id().with(("user_pads", which)), r, &mut at);
    *scrolled(app, n, mode) = Some(at);
    if let Some(item) = pressed.and_then(|n| items.get(n)) {
        app.user_pad_down(item, ui.input(|i| i.modifiers.shift));
    }
    if !ui.input(|i| i.pointer.any_down()) {
        app.user_pad_up();
    }
}

fn key_controls(ui: &Ui, r: Rect, right: bool, editing: bool, cue: Option<i32>, tips: bool) -> (u32, Controls) {
    let letter = cue.map_or(0, |s| b'A' + s as u8);
    // SAFETY: it only draws.
    show_in(ui, ui.id().with("pads_keys"), r, &Pictures::default(), |p, r| unsafe { pads_keys_show(p, r, right, editing, letter, tips) })
}

/// The two controls of KEYBOARD beside the button for the modes: which hot cue the keys play, on the pads or from a list.
/// `r` is 65 wide.
pub(crate) fn keyboard_cue(app: &mut App, ui: &mut Ui, r: Rect, n: u8) {
    let deck = (n as usize).min(3);
    let mut slots: Vec<i32> = app.deck.cues.iter().filter(|c| c.kind == CueKind::Hot && (0..16).contains(&c.slot)).map(|c| c.slot).collect();
    slots.sort();
    let editing = app.pads.deck[deck].key_edit;
    let cue = app.pads.deck[deck].key_cue.filter(|s| slots.contains(s));
    let (clicked, controls) = key_controls(ui, r, n % 2 == 1, editing, cue, app.prefs.tooltips);
    if clicked == EDIT {
        app.pads.deck[deck].key_edit = !editing;
    }
    let Some(list) = controls.get(CUE) else { return };
    crate::ui_browser::dropdown(ui, list, "kbcuepop", |ui| {
        ui.set_min_width(110.0);
        for s in &slots {
            if ui.item_on(cue == Some(*s), format!("HOT CUE {}", (b'A' + *s as u8) as char)).clicked() {
                app.pads.deck[deck].key_cue = Some(*s);
                crate::c_list::close(ui.ctx());
            }
        }
        if slots.is_empty() {
            ui.add_enabled(false, Label::new("---"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::{compare, compare_in};
    use crate::c_perf_pads::tests::{arial, blend, old_body, old_scroll, BAR};
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if, press_if};
    use crate::ui_player::press_fired;
    use eframe::egui::{self, pos2, vec2, Align2, FontId, Painter, Pos2, Sense, Stroke, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;
    use std::cell::Cell;

    fn off() -> Color32 {
        gy(0x323232)
    }

    /// The pads as they were drawn before.
    fn old_labels(s: &LabelPads, ui: &mut Ui, area: Rect, frac: &mut f32) -> Option<usize> {
        let mut used = None;
        let half = |x: f32| ((x - 2.0) / 2.0).floor();
        let lines = s.pads.len().div_ceil(4) as f32;
        let (cw, ch, view, o) = match (s.form, s.page) {
            (_, true) => (((area.width() - 6.0) / 4.0).floor(), half(area.height()), area, area.min),
            (Form::Grid, _) => {
                let ch = half(area.height());
                let (view, off) = old_scroll(ui, area, frac, lines * (ch + 2.0) - 2.0, true);
                (((area.width() - BAR - 6.0) / 4.0).floor(), ch, view, view.min - vec2(0.0, off))
            }
            (Form::Column, _) => {
                let (view, off) = old_scroll(ui, area, frac, s.pads.len() as f32 * 21.0 - 2.0, true);
                ((area.width() - BAR).floor(), 19.0, view, view.min - vec2(0.0, off))
            }
            _ => {
                let cw = half(area.width());
                let (view, off) = old_scroll(ui, area, frac, lines * (cw + 2.0) - 2.0, false);
                (cw, ((area.height() - BAR - 6.0) / 4.0).floor(), view, view.min - vec2(off, 0.0))
            }
        };
        let p = ui.painter().with_clip_rect(view);
        let font = arial(if s.form == Form::Grid && !s.page { 14.0 } else { 12.0 });
        for (i, one) in s.pads.iter().enumerate() {
            let (col, row) = match s.form {
                Form::Grid => (i % 4, i / 4),
                Form::Column => (0, i),
                Form::List => (i / 4, i % 4),
            };
            let r = Rect::from_min_size(o + vec2(col as f32 * (cw + 2.0), row as f32 * (ch + 2.0)), vec2(cw, ch));
            if !r.intersect(view).is_positive() {
                continue;
            }
            let Some(label) = &one.label else {
                p.rect_filled(r, 0.0, BG1);
                continue;
            };
            let enabled = s.loaded && !one.off;
            let resp = old_body(ui, &p, r, view, ui.id().with(("pad", i)), 0.0, enabled, one.lit);
            if one.edge && !one.lit {
                p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, gy(0x4B4B4B)), egui::StrokeKind::Inside);
            }
            let col = if enabled { WHITE.c() } else { off() };
            if press_fired(ui, &resp) && enabled {
                used = Some(i);
            }
            if let Some(cue) = one.cue {
                let letter = ((b'A' + cue) as char).to_string();
                if let Some(color) = one.set {
                    let chip = Rect::from_min_size(pos2(r.min.x + 10.0, (r.center().y - 5.5).round()), vec2(11.0, 11.0));
                    p.rect_filled(chip, 0.0, color);
                    p.write(chip.center(), Align2::CENTER_CENTER, &letter, arial(10.5), Color32::BLACK);
                    p.write(pos2(r.min.x + 31.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(10.7), gy(0xF4F4F4));
                } else {
                    p.write(pos2(r.min.x + 15.5, r.center().y), Align2::CENTER_CENTER, &letter, font.clone(), if enabled { gy(0x646464) } else { off() });
                }
                continue;
            }
            if one.arrow != 0 {
                triangle(&p, pos2(r.center().x + 22.0 * one.arrow as f32, r.center().y), 6.4, 7.2, one.arrow < 0, if enabled { hex(0xE62828) } else { off() });
            }
            let mut y = r.center().y - font.size * 0.55 * (label.lines().count() as f32 - 1.0);
            for line in label.lines() {
                p.write(pos2(r.center().x, y), Align2::CENTER_CENTER, line, font.clone(), col);
                y += font.size * 1.1;
            }
        }
        used
    }

    fn triangle(p: &Painter, c: Pos2, w: f32, h: f32, left: bool, col: Color32) {
        let s = if left { -1.0 } else { 1.0 };
        p.add(egui::Shape::convex_polygon(vec![c + vec2(s * w / 2.0, 0.0), c + vec2(-s * w / 2.0, -h / 2.0), c + vec2(-s * w / 2.0, h / 2.0)], col, Stroke::NONE));
    }

    /// BEAT JUMP as it was drawn before.
    fn old_jumps(s: &Jumps, ui: &mut Ui, area: Rect, frac: &mut f32) -> Option<u8> {
        let mut used = None;
        let grid = s.form == Form::Grid;
        let half = |x: f32| ((x - 2.0) / 2.0).floor();
        let (cw, ch, view, o) = match s.form {
            Form::Grid => (half(area.width()), half(area.height()), area, area.min),
            Form::Column => {
                let (view, off) = old_scroll(ui, area, frac, 12.0 * 21.0 - 2.0, true);
                ((area.width() - BAR).floor(), 19.0, view, view.min - vec2(0.0, off))
            }
            Form::List => {
                let cw = half(area.width());
                let (view, off) = old_scroll(ui, area, frac, 3.0 * (cw + 2.0) - 2.0, false);
                (cw, ((area.height() - BAR - 6.0) / 4.0).floor(), view, view.min - vec2(off, 0.0))
            }
        };
        let p = ui.painter().with_clip_rect(view);
        for k in 0..if grid { 4 } else { 12 } {
            let cell = s.first as usize + k;
            let (col, row) = match s.form {
                Form::Grid => (k % 2, k / 2),
                Form::Column => (0, k),
                Form::List => (k / 4, k % 4),
            };
            let r = Rect::from_min_size(o + vec2(col as f32 * (cw + 2.0), row as f32 * (ch + 2.0)), vec2(cw, ch));
            if cell >= 12 || !r.intersect(view).is_positive() {
                continue;
            }
            let one = half(r.width());
            for dir in 0..2u8 {
                let id = (cell * 2) as u8 + dir;
                let br = Rect::from_min_size(pos2(r.min.x + dir as f32 * (one + 2.0), r.min.y), vec2(one, r.height()));
                if !br.intersect(view).is_positive() {
                    // (It had a control that nothing could reach but the Tab key.)
                    continue;
                }
                let resp = old_body(ui, &p, br, view, ui.id().with(("bjpad", id)), 0.0, s.loaded, false);
                let col = if !s.loaded {
                    off()
                } else if s.held == id as u32 + 1 {
                    hex(0x0178D7)
                } else {
                    crate::motion::mix(if s.looping { hex(0xE0641B) } else { hex(0xE62828) }, hex(0x0178D7), press_if(&resp, s.loaded))
                };
                triangle(&p, pos2(br.min.x + (r.width() / 4.0).floor(), br.center().y), 6.4, 7.2, dir == 0, col);
                if press_fired(ui, &resp) && s.loaded {
                    used = Some(id);
                }
            }
            let font = arial(12.0);
            let tw = p.measure(JUMP_LABELS[cell].to_string(), font.clone(), WHITE.c()).size().x + 2.0;
            let lr = Rect::from_center_size(pos2(r.center().x.round(), r.center().y), vec2(tw + if grid { 4.0 } else { 0.0 }, if grid { 16.0 } else { 10.0 }));
            p.rect_filled(lr, 0.0, BG1);
            p.write(lr.center(), Align2::CENTER_CENTER, JUMP_LABELS[cell], font, if s.loaded { WHITE.c() } else { off() });
        }
        used
    }

    fn old_pages(ui: &mut Ui, r: Rect, back: bool, on: bool) -> Option<bool> {
        let p = ui.painter().clone();
        let mut out = None;
        for (i, en) in [back, on].into_iter().enumerate() {
            let br = Rect::from_min_size(pos2(r.min.x + i as f32 * 26.0, r.min.y), vec2(24.0, 18.0));
            let resp = ui.interact(br, ui.id().with(("page", i)), Sense::click());
            p.rect_filled(br, 0.0, hl_if(&resp, en, BG1.c(), blend(BG1.c(), Color32::WHITE, 0.1)));
            let col = if en { gy(0x646464) } else { off() };
            if i == 1 {
                crate::icons_player::chevron_right(&p, br.center(), 1.1, col);
            } else {
                crate::icons_player::chevron_left(&p, br.center(), 1.1, col);
            }
            if resp.tip("PAGE 2").clicked() && en {
                out = Some(i == 1);
            }
        }
        out
    }

    fn old_key_controls(ui: &mut Ui, r: Rect, right: bool, edit: bool, cue: Option<i32>) -> u32 {
        let mut used = 0;
        let p = ui.painter().clone();
        let at = |off: f32, w: f32| Rect::from_min_size(pos2(if right { r.max.x - off - w } else { r.min.x + off }, r.min.y), vec2(w, 18.0));
        let er = at(0.0, 20.0);
        let resp = ui.interact(er, ui.id().with("kbedit"), Sense::click());
        let col = if edit { hex(0x007DE1) } else { WHITE.c() };
        p.circle_stroke(er.center(), 4.2, Stroke::new(2.2_f32, col));
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            let d = vec2(a.cos(), a.sin());
            p.line_segment([er.center() + d * 4.6, er.center() + d * 7.0], Stroke::new(2.0_f32, col));
        }
        if resp.tip("KEYBOARD Edit button:\nSet or select a Hot Cue to use in a KEYBOARD function.\nIf you click a Hot Cue already set, you can use it in a KEYBOARD function.").clicked() {
            used = EDIT;
        }
        let kr = at(30.0, 35.0);
        let resp = ui.interact(kr, ui.id().with("kbcue"), Sense::click());
        p.rect_filled(kr, 2.0, hl(&resp, gy(0x282828), blend(gy(0x282828), Color32::WHITE, 0.1)));
        let text = cue.map(|s| ((b'A' + s as u8) as char).to_string()).unwrap_or_else(|| "---".into());
        p.write(pos2(kr.min.x + 5.0, kr.center().y), Align2::LEFT_CENTER, text, caps(10.0), WHITE.c());
        crate::c_marks::arrow_down(&p, pos2(kr.max.x - 8.0, kr.center().y + 0.5), 0.8, WHITE.c());
        if resp.tip("Select a Hot Cue used in a KEYBOARD function.\nIf no Hot Cues are displayed, click a KEYBOARD Edit button to set a Hot Cue.").clicked() {
            used = CUE;
        }
        used
    }

    /// Places all over the pads, and on the bar.
    fn aims(form: Form) -> (Vec2, Vec<Vec2>) {
        match form {
            Form::List => (vec2(334.0, 77.0), (0..8).map(|n| vec2(45.0 + 42.0 * n as f32, 8.0 + 18.0 * (n % 4) as f32)).chain([vec2(20.0, 74.0), vec2(300.0, 75.0)]).collect()),
            Form::Column => (vec2(269.0, 160.0), (0..8).map(|n| vec2(60.0 + 130.0 * (n % 2) as f32, 10.0 + 20.0 * n as f32)).chain([vec2(267.0, 20.0), vec2(267.0, 140.0)]).collect()),
            Form::Grid => (vec2(359.0, 87.0), (0..8).map(|n| vec2(45.0 + 88.0 * (n % 4) as f32, 20.0 + 44.0 * (n / 4) as f32)).chain([vec2(357.0, 10.0), vec2(357.0, 80.0)]).collect()),
        }
    }

    /// Both with their own place of the bar. Returns how often something was pressed, and scrolled.
    fn both<S: std::fmt::Debug, R: PartialEq + std::fmt::Debug + Clone>(form: Form, seeds: std::ops::Range<u64>, some: impl Fn(&mut StdRng) -> S, old: impl Fn(&S, &mut Ui, Rect, &mut f32) -> Option<R>, new: impl Fn(&S, &mut Ui, Rect, &mut f32) -> Option<R>) -> (usize, usize) {
        let (size, aims) = aims(form);
        let (mut presses, mut scrolls) = (0, 0);
        for seed in seeds {
            let at = [0.0_f32, 0.37, 1.0][seed as usize % 3];
            let (one, two) = (Cell::new(at), Cell::new(at));
            let end = |at: &Cell<f32>, now: f32, used| {
                at.set(now);
                (used, (now * 1e4).round() as i32)
            };
            let all = compare_in(
                seed,
                size,
                &aims,
                true,
                &some,
                |s, ui, r| {
                    let mut now = one.get();
                    let used = old(s, ui, r, &mut now);
                    end(&one, now, used)
                },
                |s, ui, r| {
                    let mut now = two.get();
                    let used = new(s, ui, r, &mut now);
                    end(&two, now, used)
                },
            );
            presses += all.iter().filter(|u| u.0.is_some()).count();
            scrolls += all.windows(2).filter(|w| w[0].1 != w[1].1).count();
        }
        println!("{form:?}: {presses} pressed, {scrolls} scrolled");
        (presses, scrolls)
    }

    #[test]
    fn labels_as_before() {
        for (form, page) in [(Form::List, false), (Form::Column, false), (Form::Grid, false), (Form::Grid, true)] {
            let some = |rng: &mut StdRng| LabelPads {
                form,
                page,
                loaded: rng.gen_bool(0.8),
                size: if form == Form::Grid && !page { LARGE } else { SIZE },
                pads: (0..if page { 8 } else { [16, 32][rng.gen_range(0..2)] })
                    .map(|n| LabelPad { label: (!page || rng.gen_bool(0.9)).then(|| if page && rng.gen_bool(0.3) { "SEMITONE\nDOWN".into() } else { format!("+{n}") }), lit: rng.gen_bool(0.2), edge: rng.gen_bool(0.2), ..LabelPad::default() })
                    .collect(),
            };
            let (presses, scrolls) = both(form, 0..40, some, old_labels, |s, ui, r, at| s.show(ui, ui.id().with("pads"), r, at));
            assert!(presses > 20 && (scrolls > 3) == !page);
        }
    }

    #[test]
    fn user_as_before() {
        for form in [Form::List, Form::Column] {
            let some = |rng: &mut StdRng| LabelPads {
                form,
                page: false,
                loaded: true,
                size: SIZE,
                pads: (0..16)
                    .map(|n| {
                        let cue = rng.gen_bool(0.4).then_some(n as u8);
                        let label = if cue.is_some() { "00:12:500  KEY 3" } else { "LOOP 1/2" };
                        LabelPad { label: Some(label.into()), lit: rng.gen_bool(0.2), off: rng.gen_bool(0.2), arrow: rng.gen_range(-1..2), cue, set: cue.and_then(|_| rng.gen_bool(0.7).then(|| hotcue_color(rng.gen_range(0..63)))), ..LabelPad::default() }
                    })
                    .collect(),
            };
            let (presses, scrolls) = both(form, 0..40, some, old_labels, |s, ui, r, at| s.show(ui, ui.id().with("pads"), r, at));
            assert!(presses > 20 && scrolls > 3);
        }
    }

    #[test]
    fn jumps_as_before() {
        // (Only one page at a time, as in C the pads of another page light up on their own.)
        for (form, first) in [(Form::List, 0), (Form::Column, 0), (Form::Grid, 0), (Form::Grid, 5), (Form::Grid, 10)] {
            let some = |rng: &mut StdRng| Jumps { form, loaded: rng.gen_bool(0.8), looping: rng.gen(), held: if rng.gen() { rng.gen_range(1..25) } else { 0 }, first };
            let (presses, scrolls) = both(form, 0..40, some, old_jumps, |s, ui, r, at| s.show(ui, r, at));
            assert!(presses > 20 && (scrolls > 3) == (form != Form::Grid));
        }
    }

    #[test]
    fn below_as_before() {
        let (mut pages_used, mut keys_used) = (0, [0; 7]);
        for seed in 0..60 {
            let aims = [vec2(12.0, 9.0), vec2(38.0, 9.0), vec2(55.0, 9.0)];
            pages_used += compare(seed, vec2(50.0, 18.0), &aims[..2], |rng| (rng.gen::<bool>(), rng.gen::<bool>()), |s, ui, r| old_pages(ui, r, s.0, s.1), |s, ui, r| pages(ui, r, s.0, s.1, "PAGE 2", true)).into_iter().flatten().count();
            let right = seed % 2 == 0;
            for n in compare(seed, vec2(65.0, 18.0), &aims, |rng| (rng.gen::<bool>(), rng.gen_bool(0.7).then(|| rng.gen_range(0..16))), |s, ui, r| old_key_controls(ui, r, right, s.0, s.1), |s, ui, r| key_controls(ui, r, right, s.0, s.1, true).0) {
                keys_used[n as usize] += 1;
            }
        }
        println!("{pages_used} {keys_used:?}");
        assert!(pages_used > 10 && keys_used[EDIT as usize] > 10 && keys_used[CUE as usize] > 10);
    }
}
