//! The effects of PERFORMANCE, from the C library (c/ui/beat_fx.h, c/ui/color_fx.h, c/ui/merge_fx.h). Here is what they
//! tell and do, and their lists. What is chosen is kept in ui_fx.rs.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::c_grid::Grid;
use crate::app::App;
use crate::c_bar::Bars;
use crate::c_button::{Button, Buttons};
use crate::c_controls::Area;
use crate::c_draw::Draw;
use crate::c_label::{Label, Labels};
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_tip::Tips;
use crate::fx::{self, Kind};
use crate::mfx;
use crate::theme::*;
use crate::ui_browser::dropdown;
use crate::ui_feel as feel;
use crate::ui_fx::{release, FxUi, Snap};
use crate::gui::{pos2, Rect};
use crate::ui::Ui;

#[cfg(test)]
mod old;

// The controls of a unit of the beat effects. Those of the second one are NEXT higher, and after them are those that both
// share.
const ASSIGN: u32 = 1;
const ASSIGN_LAST: u32 = 6;
const MULTI: u32 = 7;
const SINGLE: u32 = 8;
const KNOB: u32 = 32;
const BUTTON: u32 = 34;
const KEEP: u32 = 36;
const RELEASE: u32 = 40;
const RELEASE_LIST: u32 = 41;
const RELEASE_LESS: u32 = 42;
const RELEASE_MORE: u32 = 43;
const AUTO: u32 = 44;
const TAP: u32 = 45;
const NEXT: u32 = 64;
// Those of a slot; of the next one 5 higher.
const NAME: u32 = 10;
const LIST: u32 = 11;
const LEVEL: u32 = 12;
const LESS: u32 = 13;
const MORE: u32 = 14;

// Those of the colour effects.
const COLOR_MULTI: u32 = 1;
const COLOR_SINGLE: u32 = 2;
const COLOR_DEFAULT: u32 = 3;
const COLOR_USER: u32 = 4;
const COLOR_EFFECT: u32 = 5;
const COLOR_PARAM: u32 = 6;
const COLOR_KNOB: u32 = 16;
const COLOR_NAME: u32 = 32;
const COLOR_LIST: u32 = 48;

// Those of MERGE FX; the first ones are for each side.
const MERGE_DECK: u32 = 1;
const MERGE_SWITCH: u32 = 3;
const MERGE_LIST: u32 = 4;
const MERGE_KNOB: u32 = 5;
const MERGE_NEXT: u32 = 16;
const MERGE_VOLUME: u32 = 40;
const MERGE_SETTINGS: u32 = 41;

const CHANNELS: usize = 6;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    text: *const u8,
    length: usize,
}

impl From<&str> for RawText {
    fn from(s: &str) -> Self {
        RawText { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawSlot {
    name: RawText,
    value: RawText,
    on: bool,
    less: bool,
    more: bool,
    beats: bool,
    percent: bool,
    level: f32,
}

#[repr(C)]
struct RawKnob {
    name: RawText,
    shown: RawText,
    value: f32,
    middle: bool,
    button: RawText,
    on: bool,
}

#[repr(C)]
struct RawRelease {
    name: RawText,
    value: RawText,
    held: bool,
    less: bool,
    more: bool,
    automatic: bool,
    bpm: f32,
}

#[repr(C)]
struct RawUnit {
    assigned: u32,
    single: bool,
    slots: [RawSlot; 4],
    knobs: [RawKnob; 2],
    kept: bool,
    release: RawRelease,
}

#[repr(C)]
struct RawBeat {
    units: [RawUnit; 2],
    shared: bool,
    release: RawRelease,
    four_decks: bool,
    tips: bool,
}

#[repr(C)]
struct RawChannel {
    there: bool,
    value: f32,
    on: bool,
    name: RawText,
}

#[repr(C)]
struct RawColors {
    multi: bool,
    user: bool,
    name: RawText,
    param: f32,
    channels: [RawChannel; CHANNELS],
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq)]
struct Side {
    on: bool,
    /// It is for deck 3 or 4.
    upper: bool,
    selected: u32,
    value: f32,
}

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq)]
struct Merge {
    units: [Side; 2],
    four_decks: bool,
    /// In dB.
    volume: f32,
    tips: bool,
}

/// The control that was clicked, and the knob whose value was changed.
#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq)]
struct Used {
    clicked: u32,
    turned: u32,
}

extern "C" {
    fn beat_fx_show(p: *mut RawPanel, r: Area, f: *mut RawBeat) -> Used;
    fn color_fx_show(p: *mut RawPanel, r: Area, f: *mut RawColors) -> Used;
    fn merge_fx_show(p: *mut RawPanel, r: Area, f: *mut Merge) -> Used;
}

/// An effect as it shows now.
#[derive(Clone, Debug, Default, PartialEq)]
struct Slot {
    name: &'static str,
    value: String,
    on: bool,
    /// There is a lower value, and a higher one.
    less: bool,
    more: bool,
    /// What its value is; without either it has none.
    beats: bool,
    percent: bool,
    level: f32,
}

/// Of an effect alone; without a name there is no knob, or no button.
#[derive(Clone, Debug, Default, PartialEq)]
struct Knob {
    name: &'static str,
    shown: String,
    value: f32,
    /// It rests in the middle.
    middle: bool,
    button: &'static str,
    on: bool,
}

/// RELEASE FX, and the tempo.
#[derive(Clone, Debug, Default, PartialEq)]
struct Release {
    name: &'static str,
    value: String,
    held: bool,
    less: bool,
    more: bool,
    automatic: bool,
    bpm: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Unit {
    /// A bit for each of ASSIGNED.
    assigned: u32,
    single: bool,
    slots: [Slot; 4],
    knobs: [Knob; 2],
    kept: bool,
    release: Release,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Beat {
    units: [Unit; 2],
    /// Both have the same RELEASE FX.
    shared: bool,
    release: Release,
    four_decks: bool,
    tips: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Channel {
    there: bool,
    value: f32,
    on: bool,
    name: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Colors {
    multi: bool,
    user: bool,
    name: &'static str,
    param: f32,
    channels: [Channel; CHANNELS],
    tips: bool,
}

impl Release {
    fn raw(&self) -> RawRelease {
        RawRelease { name: self.name.into(), value: self.value.as_str().into(), held: self.held, less: self.less, more: self.more, automatic: self.automatic, bpm: self.bpm }
    }
}

impl Unit {
    fn raw(&self) -> RawUnit {
        RawUnit {
            assigned: self.assigned,
            single: self.single,
            slots: self.slots.each_ref().map(|s| RawSlot { name: s.name.into(), value: s.value.as_str().into(), on: s.on, less: s.less, more: s.more, beats: s.beats, percent: s.percent, level: s.level }),
            knobs: self.knobs.each_ref().map(|k| RawKnob { name: k.name.into(), shown: k.shown.as_str().into(), value: k.value, middle: k.middle, button: k.button.into(), on: k.on }),
            kept: self.kept,
            release: self.release.raw(),
        }
    }
}

/// What shows the value of a knob above it.
fn read_out(ui: &Ui, controls: &Controls, id: u32, radius: f32, value: f32, middle: bool) {
    if let Some(knob) = controls.get(id) {
        let at = knob.rect.center();
        feel::grab_cursor(knob);
        feel::knob_readout(ui, knob, pos2(at.x, at.y - radius + 6.0), value, if middle { 0.5 } else { -1.0 });
    }
}

/// What was used shows at once.
fn again(ui: &Ui, used: &Used) {
    if *used != Used::default() {
        ui.ctx().again();
    }
}

impl Beat {
    fn show(&mut self, ui: &Ui, r: Rect) -> (Used, Controls) {
        let mut raw = RawBeat { units: self.units.each_ref().map(Unit::raw), shared: self.shared, release: self.release.raw(), four_decks: self.four_decks, tips: self.tips };
        // SAFETY: `raw` and its texts, which are in `self`, live until it returns.
        let (used, controls) = show_in(ui, ui.id().with("beat_fx"), r, &Pictures::default(), |p, r| unsafe { beat_fx_show(p, r, &mut raw) });
        let values = raw.units.map(|u| (u.slots.map(|s| s.level), u.knobs.map(|k| k.value)));
        for (n, (unit, (levels, knobs))) in self.units.iter_mut().zip(values).enumerate() {
            let first = NEXT * n as u32;
            for (i, (slot, level)) in (0..).zip(unit.slots.iter_mut().zip(levels)) {
                slot.level = level;
                read_out(ui, &controls, first + 5 * i + LEVEL, 7.6, level, false);
            }
            for (i, (knob, value)) in (0..).zip(unit.knobs.iter_mut().zip(knobs)) {
                knob.value = value;
                read_out(ui, &controls, first + KNOB + i, 6.0, value, knob.middle);
            }
        }
        again(ui, &used);
        (used, controls)
    }
}

impl Colors {
    fn show(&mut self, ui: &Ui, r: Rect) -> (Used, Controls) {
        let mut raw = RawColors {
            multi: self.multi,
            user: self.user,
            name: self.name.into(),
            param: self.param,
            channels: self.channels.each_ref().map(|c| RawChannel { there: c.there, value: c.value, on: c.on, name: c.name.into() }),
            tips: self.tips,
        };
        // SAFETY: `raw` lives until it returns, and its texts always.
        let (used, controls) = show_in(ui, ui.id().with("color_fx"), r, &Pictures::default(), |p, r| unsafe { color_fx_show(p, r, &mut raw) });
        self.param = raw.param;
        let tall = r.height() > 24.5;
        read_out(ui, &controls, COLOR_PARAM, if !tall { 7.6 } else if self.multi { 12.6 } else { 9.6 }, self.param, false);
        for (i, (channel, now)) in (0..).zip(self.channels.iter_mut().zip(raw.channels)) {
            channel.value = now.value;
            read_out(ui, &controls, COLOR_KNOB + i, if tall { 12.6 } else { 7.6 }, now.value, true);
        }
        again(ui, &used);
        (used, controls)
    }
}

impl Merge {
    fn show(&mut self, ui: &Ui, r: Rect) -> (Used, Controls) {
        // SAFETY: only it uses `self` until it returns.
        let (used, controls) = show_in(ui, ui.id().with("merge_fx"), r, &Pictures::default(), |p, r| unsafe { merge_fx_show(p, r, self) });
        for (i, unit) in (0..).zip(&self.units) {
            read_out(ui, &controls, MERGE_NEXT * i + MERGE_KNOB, 9.6, unit.value, true);
        }
        read_out(ui, &controls, MERGE_VOLUME, 7.6, (self.volume + 12.0) / 24.0, true);
        again(ui, &used);
        (used, controls)
    }
}

/// The beat effects and the colour effects, each with more room if the other one is not shown.
pub fn panel(app: &mut App, ui: &mut Ui, full: Rect) {
    ui.painter().fill(full, 0.0, BG);
    let (beat_row, color_row) = app.prefs.rb.fx_rows();
    let r = full.with_max_y(full.max.y - 3.0);
    if color_row {
        colors(app, ui, if beat_row { r.with_min_y(r.max.y - 24.0) } else { r });
    }
    if beat_row {
        beat(app, ui, if color_row { r.with_max_y(r.min.y + 49.0) } else { r });
    }
}

//
// The beat effects
//

/// What the assign buttons are for, in their order.
const ASSIGNED: [usize; 6] = [0, 1, fx::SAMPLER, 2, 3, fx::MASTER];

fn there(channel: usize, four_decks: bool) -> bool {
    four_decks || !matches!(channel, 2 | 3)
}

fn slot(unit: &FxUi, s: usize) -> Slot {
    let (now, index) = if s == 3 { (unit.params.one, unit.one_idx) } else { (unit.params.slots[s], unit.idx[s]) };
    let (table, _, percent) = fx::beat_table(now.kind);
    let index = index.min(table.len().saturating_sub(1));
    Slot {
        name: fx::name(now.kind),
        value: fx::value_text(now.kind, now.value),
        on: now.on,
        less: index > 0,
        more: index + 1 < table.len(),
        beats: !table.is_empty() && !percent,
        percent: !table.is_empty() && percent,
        level: now.level,
    }
}

fn knob(unit: &FxUi, k: usize) -> Knob {
    let one = unit.params.one;
    let labels = fx::info_of(one.kind).labels;
    Knob {
        name: labels[k],
        shown: fx::single_knob_text(one.kind, k, one.knob[k]),
        value: one.knob[k],
        middle: matches!(labels[k], "PITCH" | "FILTER" | "SWING" | "LR RATIO" | "LOW / HI CUT" | "SPEED" | "TIME"),
        button: labels[2 + k],
        on: one.btn[k],
    }
}

fn release_now(control: &release::Control, tempo: &release::Tempo) -> Release {
    let index = control.index();
    Release {
        name: fx::RELEASE[control.kind() as usize].0,
        value: fx::beat_text(fx::RELEASE_BEATS[index], false),
        held: control.held(),
        less: index > 0,
        more: index + 1 < fx::RELEASE_BEATS.len(),
        automatic: tempo.auto,
        bpm: tempo.tap_bpm,
    }
}

fn snapshot(unit: &FxUi) -> Snap {
    let one = &unit.params.one;
    (one.knob[0], one.knob[1], one.btn[0], one.btn[1])
}

fn beat(app: &mut App, ui: &mut Ui, r: Rect) {
    let four_decks = app.deck_count() == 4;
    let mut now = Beat {
        units: app.px.fx.each_ref().map(|u| Unit {
            assigned: (0..).zip(ASSIGNED).filter(|(_, c)| there(*c, four_decks) && u.params.assign[*c]).map(|(i, _)| 1 << i).sum(),
            single: u.params.single,
            slots: std::array::from_fn(|s| slot(u, s)),
            knobs: std::array::from_fn(|k| knob(u, k)),
            kept: u.snapshot() == Some(snapshot(u)),
            release: release_now(&u.release, &u.tempo),
        }),
        shared: app.prefs.fx.effect.release_units == 1,
        release: release_now(&app.px.fxx.master_release, &app.px.fxx.master_tempo),
        four_decks,
        tips: app.prefs.tooltips,
    };
    let (used, controls) = now.show(ui, r);
    for (n, unit) in now.units.iter().enumerate() {
        let params = &mut app.px.fx[n].params;
        for (slot, now) in params.slots.iter_mut().chain([&mut params.one]).zip(&unit.slots) {
            slot.level = now.level;
        }
        for (value, now) in params.one.knob.iter_mut().zip(&unit.knobs) {
            *value = now.value;
        }
    }
    let of = (used.clicked / NEXT) as usize;
    if let Some(unit) = app.px.fx.get_mut(of) {
        unit_clicked(unit, used.clicked % NEXT);
    }
    for u in 0..app.px.fx.len() {
        for s in 0..4 {
            effect_list(app, ui, &controls, u, s);
        }
        let unit = &mut app.px.fx[u];
        release_used(ui, &controls, &used, u, &mut unit.release, &mut unit.tempo);
    }
    release_used(ui, &controls, &used, 2, &mut app.px.fxx.master_release, &mut app.px.fxx.master_tempo);
}

/// What does not belong to the release or the tempo.
fn unit_clicked(unit: &mut FxUi, id: u32) {
    match id {
        ASSIGN..=ASSIGN_LAST => {
            let channel = ASSIGNED[(id - ASSIGN) as usize];
            let on = !unit.params.assign[channel];
            crate::midi::fx_assign_set(&mut unit.params.assign, channel, on);
        }
        MULTI => unit.params.single = false,
        SINGLE => unit.params.single = true,
        NAME..KNOB => {
            let s = ((id - NAME) / 5) as usize;
            let index = if s == 3 { unit.one_idx } else { unit.idx[s] };
            match NAME + (id - NAME) % 5 {
                NAME => {
                    let slot = if s == 3 { &mut unit.params.one } else { &mut unit.params.slots[s] };
                    slot.on = !slot.on;
                }
                LESS => unit.set_index(s, index.saturating_sub(1)),
                MORE => unit.set_index(s, index + 1),
                _ => {}
            }
        }
        BUTTON | 35 => {
            let on = &mut unit.params.one.btn[(id - BUTTON) as usize];
            *on = !*on;
        }
        KEEP => unit.keep(snapshot(unit)),
        _ => {}
    }
}

fn effect_list(app: &mut App, ui: &mut Ui, controls: &Controls, u: usize, s: usize) {
    let Some(button) = controls.get(NEXT * u as u32 + 5 * s as u32 + LIST) else { return };
    let single = s == 3;
    let params = &app.px.fx[u].params;
    let kind: Kind = if single { params.one.kind } else { params.slots[s].kind };
    dropdown(ui, button, &format!("fxpop{u}{s}"), |ui| {
        crate::c_area::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            // (rekordbox draws a line before the last nine, its "FX+ pack".)
            let n = fx::list(single).count();
            for (i, info) in fx::list(single).enumerate() {
                if i + 9 == n {
                    ui.line();
                }
                if ui.item_on(kind == info.kind, info.name).clicked() {
                    app.px.fx[u].set_kind(s, info.kind);
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    });
}

/// `u`: 2 for the one that both units share.
fn release_used(ui: &mut Ui, controls: &Controls, used: &Used, u: usize, control: &mut release::Control, tempo: &mut release::Tempo) {
    let first = NEXT * u as u32;
    // (Also when it is not shown any more.)
    control.pointer(controls.get(first + RELEASE).is_some_and(|b| b.is_pointer_button_down_on()));
    match used.clicked.wrapping_sub(first) {
        RELEASE_LESS => control.step(-1),
        RELEASE_MORE => control.step(1),
        AUTO => tempo.auto = true,
        TAP => tempo.tap(ui.seen(|i| i.time)),
        _ => {}
    }
    if let Some(button) = controls.get(first + RELEASE_LIST) {
        dropdown(ui, button, &format!("fxrelpop{u}"), |ui| {
            for (i, (name, _)) in (0..).zip(fx::RELEASE) {
                if ui.item_on(control.kind() == i, name).clicked() {
                    control.select(i);
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    }
}

//
// The colour effects
//

/// Of which channels the knobs are, in their order.
const COLORED: [usize; CHANNELS] = [fx::SAMPLER, 2, 0, 1, 3, fx::MASTER];

/// The list of effects. Returns the one that was chosen.
fn color_list(ui: &mut Ui, button: &crate::response::Response, id: &str, kind: u8) -> Option<u8> {
    let mut chosen = None;
    dropdown(ui, button, id, |ui| {
        for (name, k) in crate::cfx::LIST {
            let Some(k) = k else { continue };
            if ui.item_on(kind == k, name).clicked() {
                chosen = Some(k);
                crate::c_list::close(ui.ctx());
            }
        }
    });
    chosen
}

fn colors(app: &mut App, ui: &mut Ui, r: Rect) {
    let four_decks = app.deck_count() == 4;
    let user = app.px.cfx_user;
    let kind = if user { app.px.cfx_kind } else { crate::cfx::DEFAULT_LIST[0] };
    // In multi mode PARAM is that of the effect that was used last.
    let param = app.px.fxx.param_kind(user, app.px.cfx_kind) as usize;
    let own = &app.px.fxx;
    let mut now = Colors {
        multi: own.cfx_multi,
        user,
        name: crate::cfx::name(kind),
        param: own.cfx_params[param],
        channels: COLORED.map(|c| Channel {
            there: if c == fx::SAMPLER { app.prefs.sampler.cfx_on_sampler } else { there(c, four_decks) },
            value: if c == fx::SAMPLER { app.px.sampler.cfx_color } else { app.px.cfx_color[c] },
            on: own.cfx_multi_on[c],
            name: crate::cfx::name(own.cfx_multi_kind[c]),
        }),
        tips: app.prefs.tooltips,
    };
    let (used, controls) = now.show(ui, r);

    if used.turned == COLOR_PARAM {
        app.px.fxx.cfx_params[param] = now.param;
    } else if let Some(n) = used.turned.checked_sub(COLOR_KNOB) {
        let c = COLORED[n as usize];
        app.px.fxx.touch_colour(c);
        let value = now.channels[n as usize].value;
        if c == fx::SAMPLER {
            app.px.sampler.cfx_color = value;
        } else {
            app.px.cfx_color[c] = value;
        }
    }
    match used.clicked {
        COLOR_MULTI => app.px.fxx.cfx_multi = true,
        COLOR_SINGLE => app.px.fxx.cfx_multi = false,
        COLOR_DEFAULT => app.px.cfx_user = false,
        COLOR_USER => app.px.cfx_user = true,
        COLOR_NAME..COLOR_LIST => {
            let c = COLORED[(used.clicked - COLOR_NAME) as usize];
            app.px.fxx.cfx_multi_on[c] = !app.px.fxx.cfx_multi_on[c];
            app.px.fxx.touch_colour(c);
        }
        _ => {}
    }
    if let Some(button) = controls.get(COLOR_EFFECT) {
        if let Some(k) = color_list(ui, button, "cfxpop", kind) {
            app.px.cfx_kind = k;
        }
    }
    for (i, c) in (0..).zip(COLORED) {
        let Some(button) = controls.get(COLOR_LIST + i) else { continue };
        if let Some(k) = color_list(ui, button, &format!("cfxmpop{c}"), app.px.fxx.cfx_multi_kind[c]) {
            app.px.fxx.cfx_multi_kind[c] = k;
            app.px.fxx.touch_colour(c);
        }
    }
}

//
// MERGE FX
//

pub fn merge(app: &mut App, ui: &mut Ui, r: Rect) {
    let kept = &app.prefs.fx.mfx;
    let mut now = Merge {
        units: std::array::from_fn(|u| {
            let unit = &app.px.fxx.mfx.units[u];
            Side { on: unit.on, upper: kept.upper[u], selected: kept.select[u].min(3).into(), value: 0.5 + 0.5 * unit.knob }
        }),
        four_decks: app.deck_count() == 4,
        volume: kept.volume,
        tips: app.prefs.tooltips,
    };
    let (used, controls) = now.show(ui, r);
    if used.turned == MERGE_VOLUME {
        app.prefs.fx.mfx.volume = now.volume;
        app.px.fxx.pending.get_or_insert_with(std::time::Instant::now);
    }
    for u in 0..now.units.len() {
        let first = MERGE_NEXT * u as u32;
        if used.turned == first + MERGE_KNOB {
            app.px.fxx.mfx.units[u].knob = (now.units[u].value - 0.5) * 2.0;
        }
        match used.clicked.wrapping_sub(first) {
            id @ (MERGE_DECK | 2) => {
                app.prefs.fx.mfx.upper[u] = id != MERGE_DECK;
                app.save_prefs();
            }
            MERGE_SWITCH => mfx::toggle(app, u, ui.seen(|i| i.modifiers.shift)),
            _ => {}
        }
        if let Some(button) = controls.get(first + MERGE_LIST) {
            dropdown(ui, button, &format!("mfxselpop{u}"), |ui| {
                for i in 0..4 {
                    if ui.item_on(app.prefs.fx.mfx.select[u] == i, format!("MERGE FX {}", i + 1)).clicked() {
                        app.prefs.fx.mfx.select[u] = i;
                        app.save_prefs();
                        crate::c_list::close(ui.ctx());
                    }
                }
            });
        }
    }
    if let Some(gear) = controls.get(MERGE_SETTINGS) {
        merge_settings(app, ui, gear);
    }
}

fn merge_settings(app: &mut App, ui: &mut Ui, gear: &crate::response::Response) {
    dropdown(ui, gear, "mfxsettingspop", |ui| {
        // "MERGE FX Settings": for each of MERGE FX 1..4 a preset and its four parts.
        ui.set_min_width(640.0);
        ui.put_text(Label::new("MERGE FX Settings").strong());
        Grid::new("mfxgrid", 6, crate::gui::vec2(8.0, 4.0)).show(ui, |g| {
            g.text("");
            g.text("PRESET");
            for (title, _) in mfx::COLUMNS {
                g.text(title);
            }
            g.end_row();
            for i in 0..4usize {
                g.text(format!("MERGE FX {}", i + 1));
                let cur = app.prefs.fx.mfx.preset[i].min(7) as usize;
                let custom = app.prefs.fx.mfx.comps[i] != mfx::PRESETS[cur].1;
                g.cell(|ui| crate::c_list::Field::new(("mfxpreset", i)).width(110.0).selected_text(if custom { format!("{} *", mfx::PRESETS[cur].0) } else { mfx::PRESETS[cur].0.to_string() }).show_ui(ui, |ui| {
                    for (k, (name, comps)) in mfx::PRESETS.iter().enumerate() {
                        if ui.item_on(cur == k && !custom, *name).clicked() {
                            app.prefs.fx.mfx.preset[i] = k as u8;
                            app.prefs.fx.mfx.comps[i] = *comps;
                            app.prefs.fx.mfx.paths[i] = Default::default();
                            app.save_prefs();
                        }
                    }
                }));
                for (col, (_, ids)) in mfx::COLUMNS.iter().enumerate() {
                    let id = app.prefs.fx.mfx.comps[i][col];
                    g.line(|ui| {
                        crate::c_list::Field::new(("mfxcomp", i, col)).width(120.0).selected_text(mfx::name(id)).show_ui(ui, |ui| {
                            for k in ids.iter() {
                                if ui.item_on(id == *k, mfx::name(*k)).clicked() {
                                    app.prefs.fx.mfx.comps[i][col] = *k;
                                    app.save_prefs();
                                }
                            }
                        });
                        // BUILD SAMPLE and DROP SAMPLE: the file of REPEAT SAMPLE / SAMPLER, from
                        // the sampler's slots (rekordbox's sample button and its menu).
                        if col == 1 || col == 3 {
                            mfx_sample_button(app, ui, i, col / 2, mfx::path_selectable(id));
                        }
                    });
                }
                if g.cell(|ui| ui.push("RESET")).clicked() {
                    app.prefs.fx.mfx.comps[i] = mfx::PRESETS[cur].1;
                    app.prefs.fx.mfx.paths[i] = Default::default();
                    app.save_prefs();
                }
                g.end_row();
            }
        });
    });
}

/// The sample button beside a MERGE FX column: lit while a file is chosen, enabled for
/// REPEAT SAMPLE / REPEAT UP SAMPLE / SAMPLER; its menu lists the file in use, then BANK 1..4
/// with the sampler's slots, the chosen one ticked (`PresetComponent::showSampleSelectionAt`).
fn mfx_sample_button(app: &mut App, ui: &mut Ui, i: usize, slot: usize, enabled: bool) {
    let path = app.prefs.fx.mfx.paths[i][slot].clone();
    let stem = |p: &str| std::path::Path::new(p).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let lit = !path.is_empty();
    let resp = ui.add_enabled(enabled, Button::new("SAMPLE").size(9.0).selected(lit)).tip(if lit { stem(&path) } else { "No sample selected".into() });
    let banks = mfx::sample_menu(&app.prefs.sampler.slots);
    let mut pick = None;
    dropdown(ui, &resp, &format!("mfxsample{i}{slot}"), |ui| {
        ui.set_min_width(180.0);
        if lit {
            ui.add_enabled(false, Button::new(stem(&path)).frame(false));
            ui.line();
        }
        for (b, list) in banks.iter().enumerate() {
            ui.menu(format!("BANK {}", b + 1), |ui| {
                for (name, p) in list {
                    if ui.item_on(*p == path, name).clicked() {
                        pick = Some(p.clone());
                        ui.close_menus();
                    }
                }
            });
        }
    });
    if let Some(p) = pick {
        app.prefs.fx.mfx.paths[i][slot] = p;
        app.save_prefs();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::gui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::seq::SliceRandom;
    use rand::Rng;

    fn value(rng: &mut StdRng) -> f32 {
        [0.0, 0.5, 1.0, rng.gen()][rng.gen_range(0..4)]
    }

    fn some_release(rng: &mut StdRng) -> Release {
        let mut control = release::Control::default();
        control.select(rng.gen_range(0..3));
        (0..rng.gen_range(0..8)).for_each(|_| control.step([-1, 1][rng.gen_range(0..2)]));
        let mut tempo = release::Tempo::default();
        (tempo.auto, tempo.tap_bpm) = (rng.gen(), rng.gen_range(60.0..200.0));
        Release { held: rng.gen_bool(0.2), ..release_now(&control, &tempo) }
    }

    fn some_beat(rng: &mut StdRng) -> Beat {
        let four_decks = rng.gen();
        Beat {
            units: [(); 2].map(|_| {
                let mut u = FxUi::new();
                for s in 0..4 {
                    let all: Vec<_> = fx::list(s == 3).collect();
                    u.set_kind(s, all.choose(rng).unwrap().kind);
                    u.set_index(s, rng.gen_range(0..22));
                    let slot = if s == 3 { &mut u.params.one } else { &mut u.params.slots[s] };
                    (slot.on, slot.level) = (rng.gen(), value(rng));
                    (slot.knob, slot.btn) = ([value(rng), value(rng)], rng.gen());
                }
                Unit { assigned: rng.gen_range(0..64), single: rng.gen(), slots: std::array::from_fn(|s| slot(&u, s)), knobs: std::array::from_fn(|k| knob(&u, k)), kept: rng.gen(), release: some_release(rng) }
            }),
            shared: rng.gen_bool(0.3),
            release: some_release(rng),
            four_decks,
            tips: true,
        }
    }

    fn some_colors(rng: &mut StdRng) -> Colors {
        let four = rng.gen();
        let user = rng.gen();
        let mut name = || crate::cfx::LIST.iter().filter(|l| l.1.is_some()).collect::<Vec<_>>().choose(rng).unwrap().0;
        let names = [(); CHANNELS].map(|_| name());
        Colors {
            multi: rng.gen(),
            user,
            name: if user { names[0] } else { crate::cfx::name(crate::cfx::DEFAULT_LIST[0]) },
            param: value(rng),
            channels: std::array::from_fn(|i| Channel { there: if i == 0 { rng.gen() } else { there(COLORED[i], four) }, value: value(rng), on: rng.gen(), name: names[i] }),
            tips: true,
        }
    }

    fn some_merge(rng: &mut StdRng) -> Merge {
        Merge {
            units: [(); 2].map(|_| Side { on: rng.gen(), upper: rng.gen(), selected: rng.gen_range(0..4), value: value(rng) }),
            four_decks: rng.gen(),
            volume: value(rng) * 24.0 - 12.0,
            tips: true,
        }
    }

    /// All over the row, or half of the times where the most is.
    fn aims(rng: &mut StdRng, size: Vec2) -> Vec<Vec2> {
        (0..40).map(|_| vec2(rng.gen_range(0.04..1.0) * size.x, rng.gen_range(0.1..0.95) * size.y)).collect()
    }

    fn counted<S>(all: Vec<(Used, S)>, least: usize) {
        let mut clicked: Vec<u32> = all.iter().map(|a| a.0.clicked).filter(|id| *id > 0).collect();
        let turned = all.iter().filter(|a| a.0.turned > 0).count();
        let clicks = clicked.len();
        clicked.sort_unstable();
        clicked.dedup();
        println!("{} pictures, {clicks} clicks on {} controls, {turned} turns", all.len(), clicked.len());
        assert!(clicked.len() >= least && turned > 20);
    }

    // Letters get smaller only if there is no room, which there is from here on.
    const WIDTHS: [f32; 4] = [1512.0, 1600.0, 1728.0, 1920.0];

    #[test]
    fn beats_as_before() {
        use rand::SeedableRng;
        let mut all = vec![];
        for seed in 0..90 {
            let rng = &mut StdRng::seed_from_u64(seed + 1000);
            let size = vec2(*WIDTHS.choose(rng).unwrap(), if seed % 3 == 0 { 74.0 } else { 49.0 });
            all.extend(compare(seed, size, &aims(rng, size), some_beat, old::beat, |s, ui, r| {
                let mut now = s.clone();
                let used = now.show(ui, r).0;
                (used, now)
            }));
        }
        counted(all, 50);
    }

    #[test]
    fn colors_as_before() {
        use rand::SeedableRng;
        let mut all = vec![];
        for seed in 0..90 {
            let rng = &mut StdRng::seed_from_u64(seed + 1000);
            let size = vec2(*WIDTHS.choose(rng).unwrap(), if seed % 2 == 0 { 74.0 } else { 24.0 });
            all.extend(compare(seed, size, &aims(rng, size), some_colors, old::colors, |s, ui, r| {
                let mut now = s.clone();
                let used = now.show(ui, r).0;
                (used, now)
            }));
        }
        counted(all, 10);
    }

    #[test]
    fn merge_as_before() {
        use rand::SeedableRng;
        let mut all = vec![];
        for seed in 0..90 {
            let rng = &mut StdRng::seed_from_u64(seed + 1000);
            let size = vec2(*WIDTHS.choose(rng).unwrap(), 33.0);
            let left = [73.0, 93.0, 155.0, 198.0, 236.0];
            let aims: Vec<_> = left.iter().flat_map(|x| [*x, (size.x / 2.0).floor() + 1.0 + x]).chain([size.x - 99.0, size.x - 20.0]).map(|x| vec2(x, 15.0)).collect();
            all.extend(compare(seed, size, &aims, some_merge, old::merge, |s, ui, r| {
                let mut now = s.clone();
                let used = now.show(ui, r).0;
                (used, now)
            }));
        }
        counted(all, 9);
    }
}
