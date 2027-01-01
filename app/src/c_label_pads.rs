//! The pads for BEAT JUMP, BEAT LOOP, KEY SHIFT, KEYBOARD, SLICER, ACT. CENSOR and USER of a deck in PERFORMANCE, and what is below them, from the C
//! library (c/ui/perf_pads.h). Here is only what they tell and what they do.

use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_label::Label;
use crate::c_menu::{Items, RightMenu};
use crate::c_tip::Tips;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_perf_pads::Form;
use crate::model::CueKind;
use crate::pads::*;
use crate::theme::hotcue_color;
use crate::gui::{Color32, Id, Rect};
use crate::ui::Ui;

const PADS: usize = 32;

// The controls.
const BACK: u32 = 3;
const ON: u32 = 4;
const EDIT: u32 = 5;
const CUE: u32 = 6;
const LOOP: u32 = 7;
const SHIFT_BACK: u32 = 8;
const SHIFT_ON: u32 = 9;
const SHORTER: u32 = 10;
const LONGER: u32 = 11;
const ROLL_SHORTER: u32 = 12;
const ROLL_LONGER: u32 = 13;
const PAD: u32 = 16;

/// How large the letters are, also those of BEAT LOOP in PAD Display.
const SIZE: f32 = 10.44;
const LARGE: f32 = 12.18;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawValue {
    text: *const u8,
    length: usize,
    less: bool,
    more: bool,
}

#[repr(C)]
struct RawSlicer {
    looping: bool,
    length: RawValue,
    roll: RawValue,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawPad {
    label: *const u8,
    length: usize,
    lit: bool,
    edge: bool,
    off: bool,
    held: bool,
    corner: *const u8,
    corner_length: usize,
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
    fn slicer_row_show(p: *mut RawPanel, r: Area, s: *const RawSlicer, tips: bool) -> u32;
    fn censor_row_show(p: *mut RawPanel, r: Area, tips: bool) -> u32;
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
    /// It was pressed before, and still is.
    held: bool,
    /// A second text, on its right below.
    corner: Option<String>,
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
    /// These eight are all there is, and do not scroll.
    page: bool,
    loaded: bool,
    size: f32,
    pads: Vec<LabelPad>,
}

impl LabelPads {
    /// Returns the pad that was pressed, and the controls: PAD and one more for each.
    fn show_all(&self, ui: &Ui, id: Id, r: Rect, scrolled: &mut f32) -> (Option<usize>, Controls) {
        let raw = |p: &LabelPad| RawPad {
            label: p.label.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            length: p.label.as_ref().map_or(0, |s| s.len()),
            lit: p.lit,
            edge: p.edge,
            off: p.off,
            held: p.held,
            corner: p.corner.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            corner_length: p.corner.as_ref().map_or(0, |s| s.len()),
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
        let (used, controls) = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { label_pads_show(p, r, &raw, scrolled) });
        (used.checked_sub(PAD).map(|n| n as usize), controls)
    }

    fn show(&self, ui: &Ui, id: Id, r: Rect, scrolled: &mut f32) -> Option<usize> {
        self.show_all(ui, id, r, scrolled).0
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
    if app.pads.deck[n].jump_down.is_some() && !ui.seen(|i| i.pointer.any_down()) {
        app.pads.deck[n].jump_down = None;
    }
    if form != Form::Grid {
        *scrolled(app, n, PadMode::BeatJump) = Some(at);
    } else if let Some(on) = pages(ui, below, page > 1, page < 9, &format!("PAGE {page}"), app.prefs.tooltips) {
        app.prefs.pads.beat_jump_page[n] = jump_page_step(page, on, ui.seen(|i| i.modifiers.shift));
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
        if held && !ui.seen(|i| i.pointer.any_down()) && !crate::keycmd::holding(n) {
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
        app.user_pad_down(item, ui.seen(|i| i.modifiers.shift));
    }
    if !ui.seen(|i| i.pointer.any_down()) {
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

/// One of a row of values: its text, and whether there is one before and after it.
#[derive(Clone, Debug)]
struct Value(String, bool, bool);

impl Value {
    fn raw(&self) -> RawValue {
        RawValue { text: self.0.as_ptr(), length: self.0.len(), less: self.1, more: self.2 }
    }
}

/// Below the pads of SLICER. Returns the button that was clicked, or 0. `r` is 194 wide.
fn slicer_row(ui: &Ui, r: Rect, looping: bool, length: &Value, roll: &Value, tips: bool) -> u32 {
    let raw = RawSlicer { looping, length: length.raw(), roll: roll.raw() };
    // SAFETY: `raw` and its texts live until it returns.
    show_in(ui, ui.id().with("slicer_row"), r, &Pictures::default(), |p, r| unsafe { slicer_row_show(p, r, &raw, tips) }).0
}

/// The same for ACT. CENSOR, 120 wide.
fn censor_row(ui: &Ui, r: Rect, tips: bool) -> u32 {
    // SAFETY: it only draws.
    show_in(ui, ui.id().with("censor_row"), r, &Pictures::default(), |p, r| unsafe { censor_row_show(p, r, tips) }).0
}

/// `r`: for the pads; `below`: for the row, 194 wide.
pub(crate) fn slicer(app: &mut App, ui: &mut Ui, r: Rect, below: Rect, n: u8, form: Form) {
    let deck = (n as usize).min(3);
    let now = app.slicer_now().0;
    let state = {
        let s = &app.pads.deck[deck].slicer;
        let pads = (0..8).map(|i| LabelPad { label: Some(format!("{}", i + 1)), lit: now == Some(i), held: s.held.contains(&(i as u8)), ..LabelPad::default() });
        LabelPads { form, page: true, loaded: s.active, size: SIZE, pads: pads.collect() }
    };
    let (pressed, controls) = state.show_all(ui, ui.id().with("slicer_pads"), r, &mut 0.0);
    // The one that the mouse holds. (Keys and controllers can hold others.)
    let held = Id::new(("slicer_pad_held", n));
    if let Some(i) = pressed {
        app.slicer_pad(i as u8, true);
        ui.kept(|d| d.set(held, i as u8));
    }
    if ui.seen(|i| i.pointer.any_released() || !i.pointer.any_down()) {
        if let Some(i) = ui.kept(|d| d.take::<u8>(held)) {
            app.slicer_pad(i, false);
        }
    }
    for pad in (0..8).filter_map(|i| controls.get(PAD + i)) {
        pad.right_menu(|ui| {
            if ui.item_if(state.loaded, format!("Slicer Capture (Bank{})", app.prefs.sampler.slicer_bank.clamp(1, 4))).tip_disabled(MSG_CAPTURE).clicked() {
                app.slicer_capture();
                ui.close_menus();
            }
        });
    }

    let length = (app.prefs.pads.slicer_length[deck] as usize).min(3);
    let roll = (app.prefs.pads.slicer_roll[deck] as usize).min(7);
    let lengths = Value(format!("{}", SLICER_LENGTHS[length]), length > 0, length < 3);
    let rolls = Value(slicer_roll_label(roll), roll > slicer_clamp_roll(length, 0), roll < slicer_clamp_roll(length, 7));
    match slicer_row(ui, below, app.pads.deck[deck].slicer.loop_mode, &lengths, &rolls, app.prefs.tooltips) {
        LOOP => app.slicer_toggle_loop(),
        SHIFT_BACK => app.slicer_shift(false),
        SHIFT_ON => app.slicer_shift(true),
        SHORTER => app.slicer_set_length(length - 1),
        LONGER => app.slicer_set_length(length + 1),
        ROLL_SHORTER => app.slicer_set_roll(roll - 1),
        ROLL_LONGER => app.slicer_set_roll(roll + 1),
        _ => {}
    }
}

/// ACT. CENSOR: four effects, then what sets their regions. `below` is 120 wide.
pub(crate) fn censor(app: &mut App, ui: &Ui, r: Rect, below: Rect, n: u8, form: Form) {
    let state = {
        let c = &app.pads.deck[(n as usize).min(3)].censor;
        let kind = c.kind as usize;
        let (inside, adjust) = app.censor_adjust_state();
        let named = |label: &str, lit| LabelPad { label: Some(label.into()), lit, ..LabelPad::default() };
        // (Only TRANS and V.BRAKE have a beat that can be changed.)
        let mut pads: Vec<LabelPad> = CENSOR_FX.iter().enumerate().map(|(i, s)| LabelPad { corner: (kind == i && matches!(i, 1 | 3)).then(|| app.censor_beat_text()), ..named(s, kind == i) }).collect();
        pads.push(named(if inside { "IN ADJ" } else { "IN" }, c.pending_in.is_some() || adjust == 1));
        pads.push(named(if inside { "OUT ADJ" } else { "OUT" }, adjust == 2));
        pads.push(named("CLEAR", false));
        pads.push(named("ON/OFF", c.on));
        LabelPads { form, page: true, loaded: app.deck.track.is_some(), size: SIZE, pads }
    };
    match state.show(ui, ui.id().with("censor_pads"), r, &mut 0.0) {
        Some(i @ 0..=3) => app.censor_set_kind(i as u8),
        Some(4) => app.censor_in(),
        Some(5) => {
            app.censor_out();
        }
        Some(6) => {
            app.censor_clear();
        }
        Some(_) => app.censor_onoff(),
        None => {}
    }
    match censor_row(ui, below, app.prefs.tooltips) {
        BACK => app.censor_call(false),
        ON => app.censor_call(true),
        SHORTER => app.censor_beat(false),
        LONGER => app.censor_beat(true),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::LOOP;
    use crate::c_deck_side::tests::{compare, compare_in};
    use crate::c_perf_pads::tests::{arial, blend, old_body_of, old_body, old_scroll, BAR};
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if, press_if};
    use crate::ui_player::press_fired;
    use crate::gui::old::Painter;
    use crate::gui::{pos2, vec2, Align2, Pos2, Stroke, Vec2};
    use crate::gui::{FontId, Sense};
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
            (Form::Grid, true) => (((area.width() - 6.0) / 4.0).floor(), half(area.height()), area, area.min),
            // (The pads were 19 high, so that the last one was cut off.)
            (Form::Column, true) => (area.width().floor(), 18.0, area, area.min),
            (Form::List, true) => (half(area.width()), ((area.height() - 6.0) / 4.0).floor(), area, area.min),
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
            let face = if one.held { blend(BG2.c(), BG1.c(), 0.7) } else { BG1.c() };
            let resp = old_body_of(ui, &p, r, view, ui.id().with(("pad", i)), 0.0, enabled, one.lit, face);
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
            if let Some(corner) = &one.corner {
                p.write(pos2(r.max.x - 5.0, r.max.y - 7.0), Align2::RIGHT_CENTER, corner, font.clone(), col);
            }
        }
        used
    }

    fn triangle(p: &Painter, c: Pos2, w: f32, h: f32, left: bool, col: Color32) {
        let s = if left { -1.0 } else { 1.0 };
        p.add(crate::gui::old::Shape::convex_polygon(vec![c + vec2(s * w / 2.0, 0.0), c + vec2(-s * w / 2.0, -h / 2.0), c + vec2(-s * w / 2.0, h / 2.0)], col, Stroke::NONE));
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
            let resp = crate::c_react::at(ui, br, ui.id().with(("page", i)), Sense::click());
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

    fn old_shift(ui: &mut Ui, r: Rect, id: u32, left: bool, what: &str) -> bool {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        triangle(ui.painter(), r.center(), 6.0, 8.0, left, hl(&resp, gy(0x969696), WHITE.c()));
        resp.tip(what).clicked()
    }

    fn old_chevron(ui: &mut Ui, r: Rect, id: u32, right: bool, enabled: bool, what: &str) -> bool {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        let col = if enabled { hl(&resp, gy(0x969696), WHITE.c()) } else { gy(0x424242) };
        if right {
            crate::icons_player::chevron_right(ui.painter(), r.center(), 0.9, col);
        } else {
            crate::icons_player::chevron_left(ui.painter(), r.center(), 0.9, col);
        }
        resp.tip(what).clicked() && enabled
    }

    /// The row of SLICER as it was drawn before.
    fn old_slicer_row(ui: &mut Ui, s: Rect, looping: bool, values: [&Value; 2]) -> u32 {
        let mut used = 0;
        let p = ui.painter().clone();
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(s.min.x + x, s.min.y), vec2(w, 18.0));
        let lr = at(0.0, 24.0);
        let resp = crate::c_react::at(ui, lr, ui.id().with(LOOP), Sense::click());
        let lc = if looping { hex(0x007DE1) } else { gy(0x969696) };
        let body = Rect::from_center_size(lr.center() + vec2(1.0, 0.0), vec2(11.0, 7.0));
        p.rect_stroke(body, 2.5, Stroke::new(1.8_f32, lc), egui::StrokeKind::Middle);
        p.rect_filled(Rect::from_center_size(pos2(body.min.x, body.center().y + 0.5), vec2(4.0, 4.0)), 0.0, BG2);
        triangle(&p, pos2(body.min.x, body.center().y - 0.5), 5.0, 6.0, false, lc);
        if resp.tip("Slicer Loop:\nFix the position of Slicer for Loop playback.").clicked() {
            used = LOOP;
        }
        for (x, id) in [(29.0, SHIFT_BACK), (50.0, SHIFT_ON)] {
            if old_shift(ui, at(x, 16.0), id, id == SHIFT_BACK, if id == SHIFT_BACK { "Shift range of the Slicer backward." } else { "Shift range of the Slicer forward." }) {
                used = id;
            }
        }
        // (The tips of the last two were "ROLL", and the row of ACT. CENSOR had none.)
        let tips = ["Shrink the Slicer range (beat length).", "Expand the Slicer range (beat length).", "Shorten the roll.", "Lengthen the roll."];
        for (x, first, value) in [(71.0, SHORTER, values[0]), (133.0, ROLL_SHORTER, values[1])] {
            let r = Rect::from_min_size(pos2(s.min.x + x, s.min.y + 1.0), vec2(61.0, 16.0));
            p.rect_filled(r, 0.0, gy(0x282828));
            p.write(r.center(), Align2::CENTER_CENTER, &value.0, arial(12.0), gy(0x969696));
            for (i, enabled) in [value.1, value.2].into_iter().enumerate() {
                let br = Rect::from_min_size(pos2(if i == 1 { r.max.x - 21.0 } else { r.min.x }, r.min.y), vec2(21.0, 16.0));
                if old_chevron(ui, br, first + i as u32, i == 1, enabled, tips[(first - SHORTER) as usize + i]) {
                    used = first + i as u32;
                }
            }
        }
        used
    }

    /// The row of ACT. CENSOR as it was drawn before.
    fn old_censor_row(ui: &mut Ui, s: Rect) -> u32 {
        let mut used = 0;
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(s.min.x + x, s.min.y), vec2(w, 18.0));
        for (x, id) in [(0.0, BACK), (35.0, ON)] {
            if old_shift(ui, at(x, 30.0), id, id == BACK, if id == BACK { "To the start of the region before." } else { "To the start of the next region." }) {
                used = id;
            }
        }
        for (x, id) in [(70.0, SHORTER), (95.0, LONGER)] {
            if old_chevron(ui, at(x, 24.0), id, id == LONGER, true, if id == LONGER { "Lengthen the beat of TRANS or V.BRAKE in this region." } else { "Shorten the beat of TRANS or V.BRAKE in this region." }) {
                used = id;
            }
        }
        used
    }

    fn old_key_controls(ui: &mut Ui, r: Rect, right: bool, edit: bool, cue: Option<i32>) -> u32 {
        let mut used = 0;
        let p = ui.painter().clone();
        let at = |off: f32, w: f32| Rect::from_min_size(pos2(if right { r.max.x - off - w } else { r.min.x + off }, r.min.y), vec2(w, 18.0));
        let er = at(0.0, 20.0);
        let resp = crate::c_react::at(ui, er, ui.id().with("kbedit"), Sense::click());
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
        let resp = crate::c_react::at(ui, kr, ui.id().with("kbcue"), Sense::click());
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
    fn eight_as_before() {
        for form in [Form::List, Form::Column, Form::Grid] {
            let some = |rng: &mut StdRng| LabelPads {
                form,
                page: true,
                loaded: rng.gen_bool(0.8),
                size: SIZE,
                pads: (0..8)
                    .map(|n| LabelPad { label: Some(CENSOR_FX[n % 4].into()), lit: rng.gen_bool(0.2), held: rng.gen_bool(0.2), corner: rng.gen_bool(0.3).then(|| "1/16".into()), ..LabelPad::default() })
                    .collect(),
            };
            let (presses, _) = both(form, 0..40, some, old_labels, |s, ui, r, at| s.show(ui, ui.id().with("pads"), r, at));
            assert!(presses > 20);
        }
    }

    #[test]
    fn rows_as_before() {
        let mut used = [0; 16];
        for seed in 0..60 {
            let aims = [12.0, 37.0, 58.0, 81.0, 121.0, 143.0, 184.0].map(|x| vec2(x, 9.0));
            let some = |rng: &mut StdRng| (rng.gen::<bool>(), Value("8".into(), rng.gen(), rng.gen()), Value("1/16".into(), rng.gen(), rng.gen()));
            for n in compare(seed, vec2(194.0, 18.0), &aims, some, |s, ui, r| old_slicer_row(ui, r, s.0, [&s.1, &s.2]), |s, ui, r| slicer_row(ui, r, s.0, &s.1, &s.2, true)) {
                used[n as usize] += 1;
            }
            let aims = [15.0, 50.0, 82.0, 107.0].map(|x| vec2(x, 9.0));
            for n in compare(seed, vec2(120.0, 18.0), &aims, |_| (), |_, ui, r| old_censor_row(ui, r), |_, ui, r| censor_row(ui, r, true)) {
                used[n as usize] += 1;
            }
        }
        println!("{used:?}");
        assert!([BACK, ON, LOOP, SHIFT_BACK, SHIFT_ON, SHORTER, LONGER, ROLL_SHORTER, ROLL_LONGER].iter().all(|n| used[*n as usize] > 5));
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
