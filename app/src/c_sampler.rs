//! The sampler of PERFORMANCE, from the C library (c/ui/sampler.h, c/ui/sequencer.h). Here is what it tells and does, its
//! menus, the fields for the BPM and the name of a pattern, and what is dragged to and from it. The samples and patterns
//! themselves are in ui_sampler.rs and sampler_ext.rs.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::focus::Keys as _;
use crate::app::App;
use crate::c_bar::Bars;
use crate::c_controls::Area;
use crate::c_draw::Draw;
use crate::c_field::TextField;
use crate::c_menu::{Items, RightMenu};
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_text::Texts;
use crate::c_tip::Tips;
use crate::sampler::{Engine, PADS, SAMPLER};
use crate::sampler_ext::{pad_color, PAD_COLORS, PICKER};
use crate::sequencer::PATTERNS;
use crate::theme::*;
use crate::ui_browser::dropdown;
use crate::gui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense};
use crate::response::Response;
use crate::ui::Ui;

// The controls of a slot, each with its number.
const EMPTY: u32 = 16;
const WAVE: u32 = 32;
const PLAY: u32 = 48;
const MUTE: u32 = 64;
const ERASE: u32 = 80;
const EJECT: u32 = 96;
const EDIT: u32 = 112;

// Those of the sampler.
const GAIN: u32 = 1;
const CUE: u32 = 2;
const BPM: u32 = 4;
const FASTER: u32 = 5;
const SLOWER: u32 = 6;
const BANK: u32 = 7;
const BANK_LAST: u32 = 10;
const QUANTIZE: u32 = 16;
const SYNC: u32 = 17;
const MASTER: u32 = 18;
const OUTPUT: u32 = 19;

// Those of the panel for a sample.
const EDIT_ONCE: u32 = 2;
const EDIT_LOOP: u32 = 3;
const EDIT_GATE: u32 = 4;
const EDIT_TEMPO: u32 = 5;
const EDIT_SYNC: u32 = 6;
const EDIT_GAIN: u32 = 7;
const EDIT_EARLIER: u32 = 8;
const EDIT_LATER: u32 = 9;
const EDIT_HALF: u32 = 10;
const EDIT_DOUBLE: u32 = 11;

// Those of the sequencer.
const SEQ_RECORD: u32 = 1;
const SEQ_PLAY: u32 = 2;
const SEQ_SAVE: u32 = 3;
const SEQ_PREVIOUS: u32 = 4;
const SEQ_NEXT: u32 = 5;
const SEQ_NAME: u32 = 6;
const SEQ_DELETE: u32 = 7;
const SEQ_LENGTH: u32 = 8;
const SEQ_MUTE: u32 = 10;
const SEQ_ERASE: u32 = 11;
const SEQ_METRONOME: u32 = 12;
const SEQ_VOLUME: u32 = 13;

#[repr(C)]
struct RawSlot {
    name: *const u8,
    name_length: usize,
    wave: *const u8,
    wave_length: usize,
    loading: bool,
    playing: bool,
    position: f32,
    level: f32,
    color: Color32,
    muted: bool,
    editing: bool,
}

#[repr(C)]
struct RawSlots {
    slots: *const RawSlot,
    count: u32,
    mode: u32,
    recording: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Debug)]
struct Sampler {
    gain: f32,
    volume: f32,
    cue: bool,
    headphones: bool,
    to_headphones: bool,
    bpm: f32,
    /// The BPM is that of the master deck.
    follows: bool,
    typing: bool,
    bank: u32,
    quantize: bool,
    sync: bool,
    master: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
struct Used {
    clicked: u32,
    /// `gain` or `volume` was.
    changed: bool,
}

#[repr(C)]
#[derive(Clone, Debug)]
struct Edit {
    looped: bool,
    gate: bool,
    tempo: bool,
    sync: bool,
    gain: f32,
    bpm: f32,
    tips: bool,
}

#[repr(C)]
struct RawSequencer {
    recording: bool,
    playing: bool,
    position: f32,
    bars: u32,
    name: *const u8,
    name_length: usize,
    typing: bool,
    bright: bool,
    unsaved: bool,
    can_save: bool,
    can_delete: bool,
    mode: u32,
    metronome: bool,
    volume: u32,
    tips: bool,
}

extern "C" {
    fn sampler_slot_place(r: Area, n: u32) -> Area;
    fn sampler_slots_show(p: *mut RawPanel, r: Area, s: *const RawSlots) -> u32;
    fn sampler_show(p: *mut RawPanel, r: Area, s: *mut Sampler) -> Used;
    fn sampler_edit_show(p: *mut RawPanel, r: Area, s: *mut Edit) -> u32;
    fn sequencer_show(p: *mut RawPanel, r: Area, s: *const RawSequencer) -> u32;
}

/// Where a slot of the visible bank is; `r`: all of the sampler.
pub(crate) fn slot_place(r: Rect, pad: usize) -> Rect {
    // SAFETY: it only calculates.
    let a = unsafe { sampler_slot_place(crate::c_controls::area(r), pad as u32) };
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

/// A slot as it shows now.
#[derive(Clone, Debug)]
struct Slot<'a> {
    name: Option<&'a str>,
    wave: Option<&'a [u8]>,
    loading: bool,
    playing: bool,
    position: f32,
    level: f32,
    color: Color32,
    muted: bool,
    editing: bool,
}

/// `count`: of the slots that are in use. `mode`: of the sequencer, 1 to mute, 2 to erase.
fn slots(ui: &Ui, id: crate::gui::Id, r: Rect, slots: &[Slot; PADS], count: usize, mode: u8, recording: bool, tips: bool) -> (u32, Controls) {
    let raw = slots.each_ref().map(|s| RawSlot {
        name: s.name.map_or(std::ptr::null(), str::as_ptr),
        name_length: s.name.map_or(0, str::len),
        wave: s.wave.map_or(std::ptr::null(), <[u8]>::as_ptr),
        wave_length: s.wave.map_or(0, <[u8]>::len),
        loading: s.loading,
        playing: s.playing,
        position: s.position,
        level: s.level,
        color: s.color,
        muted: s.muted,
        editing: s.editing,
    });
    let all = RawSlots { slots: raw.as_ptr(), count: count as u32, mode: mode.into(), recording, tips };
    // SAFETY: `raw` and what it points to live until it returns.
    show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { sampler_slots_show(p, r, &all) })
}

impl Sampler {
    fn show(&mut self, ui: &Ui, r: Rect) -> (Used, Controls) {
        // SAFETY: `self` lives until it returns; nothing else uses it.
        show_in(ui, ui.id().with("sampler"), r, &Pictures::default(), |p, r| unsafe { sampler_show(p, r, self) })
    }
}

impl Edit {
    fn show(&mut self, ui: &Ui, id: crate::gui::Id, r: Rect) -> (u32, Controls) {
        // SAFETY: as above.
        show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { sampler_edit_show(p, r, self) })
    }
}

/// The sequencer as it shows now.
#[derive(Clone, Debug)]
struct Sequencer {
    recording: bool,
    playing: bool,
    position: f32,
    bars: u8,
    name: String,
    typing: bool,
    bright: bool,
    unsaved: bool,
    can_save: bool,
    can_delete: bool,
    mode: u8,
    metronome: bool,
    volume: u8,
    tips: bool,
}

impl Sequencer {
    fn show(&self, ui: &Ui, r: Rect) -> (u32, Controls) {
        let raw = RawSequencer {
            recording: self.recording,
            playing: self.playing,
            position: self.position,
            bars: self.bars.into(),
            name: self.name.as_ptr(),
            name_length: self.name.len(),
            typing: self.typing,
            bright: self.bright,
            unsaved: self.unsaved,
            can_save: self.can_save,
            can_delete: self.can_delete,
            mode: self.mode.into(),
            metronome: self.metronome,
            volume: self.volume.into(),
            tips: self.tips,
        };
        // SAFETY: `raw` and its name live until it returns.
        show_in(ui, ui.id().with("sequencer"), r, &Pictures::default(), |p, r| unsafe { sequencer_show(p, r, &raw) })
    }
}

/// What the engine says of the sequencer.
#[derive(Default)]
struct Pattern {
    playing: bool,
    recording: bool,
    position: f32,
    bars: u8,
    current: usize,
    /// It comes after this bar.
    next: Option<usize>,
    dirty: bool,
    has_events: bool,
}

fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
    SAMPLER.lock().as_mut().map(|e| f(e))
}

fn let_go(ui: &Ui) -> bool {
    ui.seen(|i| i.pointer.any_released())
}

/// The sampler. `r`: 118 high, the full width of the window.
pub(crate) fn panel(app: &mut App, ui: &mut Ui, r: Rect) {
    let bank = app.prefs.sampler.bank.min(3) as usize;
    let dt = ui.seen(|i| i.stable_dt).min(0.1);

    // Levels and play positions of the visible bank, and the sequencer, read once.
    let mut states = [(false, 0.0f32); PADS];
    let mut pattern = Pattern { bars: 1, ..Default::default() };
    if let Some(e) = SAMPLER.lock().as_mut() {
        let q = &e.seq;
        let current = q.current();
        pattern = Pattern {
            playing: q.playing,
            recording: q.rec,
            position: (q.pos() / q.beats().max(1.0)).clamp(0.0, 1.0) as f32,
            bars: q.pattern(current).bars,
            current,
            next: q.reserved(),
            dirty: q.dirty(current),
            has_events: !q.pattern(current).events.is_empty(),
        };
        for (pad, state) in states.iter_mut().enumerate() {
            *state = e.slot_state(pad, bank);
            let peak = e.take_pad_peak(pad);
            let db = if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 };
            app.px.sampler.pad_db[pad] = crate::mixer::meter_fall(app.px.sampler.pad_db[pad], db, dt);
        }
    }
    if states.iter().any(|s| s.0) || app.px.sampler.pad_db.iter().any(|d| *d > -100.0) || !app.px.sampler.loading.is_empty() || pattern.playing {
        ui.ctx().again();
    }
    // MUTE and ERASE only last while the sequencer plays; EDIT is not available then.
    if !pattern.playing {
        app.px.sampler.seq_mode = 0;
    } else {
        app.px.sampler.edit = None;
    }
    // A pattern change that waited for its bar has happened: remember the pattern.
    if app.prefs.sampler.seq.current as usize != pattern.current {
        app.prefs.sampler.seq.current = pattern.current as u8;
        app.save_prefs();
    }

    dropped_files(app, ui, r, bank);
    show_slots(app, ui, r, bank, &states, &pattern);
    show_sampler(app, ui, r);
    show_sequencer(app, ui, r, &pattern);
    if let Some(idx) = app.px.sampler.edit.filter(|i| i / PADS == bank && app.prefs.sampler.slots[*i].is_some()) {
        show_edit(app, ui, r, idx);
    }
}

/// Files dropped from the file manager. The window is told no pointer position while a file is dragged over it, so the
/// files wait for the pointer's next move (it comes at once when the mouse is let go): on a slot the first audio file
/// loads there, anywhere else the files are imported as the browser does it.
fn dropped_files(app: &mut App, ui: &Ui, r: Rect, bank: usize) {
    let now = ui.seen(|i| i.time);
    let files: Vec<std::path::PathBuf> = ui.ctx().seen(|i| i.dropped.clone());
    if !files.is_empty() {
        ui.ctx().seen_mut(|i| i.dropped.clear());
        app.px.sampler.dropped = Some((files, now));
    }
    let Some((files, since)) = app.px.sampler.dropped.clone() else { return };
    let moved = ui.seen(|i| i.events.iter().any(|e| matches!(e, crate::gui::Event::PointerMoved(_))));
    if !moved && now - since <= 0.6 {
        ui.ctx().again();
        return;
    }
    app.px.sampler.dropped = None;
    let pointer = ui.mouse().filter(|_| moved);
    match pointer.and_then(|at| (0..app.sampler_pads()).find(|pad| slot_place(r, *pad).contains(at))) {
        Some(pad) => match crate::importer::collect_audio(&files).into_iter().find(|f| f.is_file()) {
            Some(f) => {
                let name = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                app.sampler_load_file(bank * PADS + pad, f.to_string_lossy().to_string(), name, 0.0);
            }
            None => app.toast_err("This file cannot be loaded into the sampler."),
        },
        None if !app.ext.in_sub => app.import_paths(files, app.is_manual_playlist()),
        None => {}
    }
}

fn show_slots(app: &mut App, ui: &mut Ui, r: Rect, bank: usize, states: &[(bool, f32); PADS], pattern: &Pattern) {
    let count = app.sampler_pads();
    let own = &app.px.sampler;
    let now = std::array::from_fn(|pad| {
        let idx = bank * PADS + pad;
        let code = app.sampler_color_code(idx);
        let (playing, position) = states[pad];
        Slot {
            name: app.prefs.sampler.slots.get(idx).and_then(|s| s.as_ref()).map(|s| s.name.as_str()),
            wave: own.wave[idx].as_deref(),
            loading: own.loading.iter().any(|(i, _)| *i == idx),
            playing,
            position,
            level: ((own.pad_db[pad] + 40.0) / 40.0).clamp(0.0, 1.0),
            // rekordbox's colour of the pad, all of it while it plays.
            color: if playing { hex(PAD_COLORS[code as usize]) } else { pad_color(code) },
            muted: own.mute[idx],
            editing: own.edit == Some(idx),
        }
    });
    let (used, controls) = slots(ui, ui.id().with(("sampler_slots", bank)), r, &now, count, own.seq_mode, pattern.recording, app.prefs.tooltips);

    // (With REC armed the engine starts the pattern when a pad is pressed, and records it.)
    let pad = (used % PADS as u32) as usize;
    let idx = bank * PADS + pad;
    match used / PADS as u32 * PADS as u32 {
        PLAY => {
            app.sampler_pad_down(pad, 1.0, ui.seen(|i| i.modifiers.shift), true);
            app.px.sampler.held = Some(idx);
        }
        MUTE => {
            app.px.sampler.toggle_mute(idx);
            app.sampler_push_slot(idx);
        }
        ERASE => {
            with_engine(|e| e.seq.erase_track(pad));
        }
        EJECT => app.sampler_eject(idx),
        EDIT if pattern.playing => app.toast_err("Invalid operation. EDIT is not available during sequencer playback/recording."),
        EDIT => app.px.sampler.edit = if app.px.sampler.edit == Some(idx) { None } else { Some(idx) },
        _ => {}
    }
    // Samples with a gate stop when the button is let go.
    if let_go(ui) {
        if let Some(idx) = app.px.sampler.held.take() {
            with_engine(|e| e.stop(idx % PADS, idx / PADS, false));
        }
    }
    for pad in 0..count {
        let idx = bank * PADS + pad;
        if let Some(slot) = controls.get(EMPTY + pad as u32) {
            capture_menu(app, slot, idx);
        }
        if let Some(button) = controls.get(PLAY + pad as u32).filter(|_| app.sampler_loaded(idx) && app.px.sampler.ready(idx)) {
            color_menu(app, button, idx);
        }
        if controls.get(WAVE + pad as u32).is_some_and(|w| w.drag_started()) {
            app.px.sampler.drag_slot = Some(idx);
        }
    }
    drop_on_slots(app, ui, r, bank, count);
}

/// Of an empty slot.
fn capture_menu(app: &mut App, slot: &Response, idx: usize) {
    slot.right_menu(|ui| {
        for d in 0..app.deck_count() {
            let looping = app.player.decks[d as usize].lock().loop_range.is_some();
            if ui.item_if(looping, format!("Capture the loop of DECK {}", d + 1)).tip_disabled("Invalid operation. Capture is available during Loop or Slicer performance.").clicked() {
                app.sampler_capture_loop(d, Some(idx));
                ui.close_menus();
            }
        }
    });
}

/// Of PLAY: rekordbox's 16 colours, and back to its own.
fn color_menu(app: &mut App, button: &Response, idx: usize) {
    let now = app.sampler_color_code(idx);
    button.right_menu(|ui| {
        if ui.item("Reset").clicked() {
            app.sampler_set_color(idx, None);
            ui.close_menus();
        }
        let (all, _) = ui.allocate_exact_size(vec2(78.0, 78.0), Sense::hover());
        for (k, code) in PICKER.iter().enumerate() {
            let r = Rect::from_min_size(all.min + vec2((k % 4) as f32 * 20.0, (k / 4) as f32 * 20.0), vec2(18.0, 18.0));
            let field = crate::c_react::at(ui, r, ui.id().with(("smp_col", idx, k)), Sense::click());
            ui.painter().fill(r, 0.0, pad_color(*code));
            let edge = if *code == now { 1.0 } else { crate::ui_feel::hover(&field) };
            if edge > 0.0 {
                ui.painter().edge(r, 0.0, 1.0, crate::motion::fade(WHITE.c(), edge));
            }
            if field.clicked() {
                app.sampler_set_color(idx, Some(*code));
                ui.close_menus();
            }
        }
    });
}

/// Tracks, samples of the sampler lists and those of other slots are dragged here.
fn drop_on_slots(app: &mut App, ui: &Ui, r: Rect, bank: usize, count: usize) {
    let pointer = ui.mouse();
    let released = let_go(ui);
    let mut from_slot = None;
    for pad in 0..count {
        let idx = bank * PADS + pad;
        let place = slot_place(r, pad);
        let over = pointer.is_some_and(|at| place.contains(at));
        let mark = || {
            ui.painter().edge(place.shrink(3.0), 0.0, 2.0, BLUE);
        };
        let glow = || crate::ui_feel::drop_glow(ui, crate::gui::Id::new(("feel_tgt", place.min.x as i32, place.min.y as i32)), place, over, 0.0);
        crate::ui_sampler_lib::note_slot(app, idx, place);
        if let Some(ids) = app.drag.clone() {
            if glow() {
                mark();
            }
            if let Some(id) = ids.first().filter(|_| over && released) {
                app.sampler_load(idx, *id);
            }
        } else if app.mixx.lib.drag.is_some() {
            if glow() {
                mark();
            }
            if over && released {
                app.smplib_drop_on_slot(idx);
            }
        }
        if let Some(from) = app.px.sampler.drag_slot.filter(|from| *from != idx && over) {
            mark();
            from_slot = released.then_some((from, idx));
        }
    }
    let Some(from) = app.px.sampler.drag_slot else { return };
    if let (Some(at), Some(s)) = (pointer, app.prefs.sampler.slots.get(from).cloned().flatten()) {
        let width = 8.0 + s.name.chars().count().min(40) as f32 * 6.5;
        drag_label(ui, "smp_dragl", at, width, app.sampler_color(from), |p, r| {
            p.write(r.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, &s.name, FontId::proportional(10.5), WHITE.c());
        });
    }
    if released || !ui.seen(|i| i.pointer.any_down()) {
        app.px.sampler.drag_slot = None;
        if let Some((from, to)) = from_slot {
            app.sampler_move(from, to);
        }
    }
}

/// What goes with the mouse while something is dragged.
fn drag_label(ui: &Ui, id: &'static str, at: Pos2, width: f32, color: Color32, text: impl FnOnce(&crate::painter::Painter, Rect)) {
    let p = crate::painter::Painter::on(ui.ctx(), crate::gui::LayerId::new(crate::gui::Order::Tooltip, crate::gui::Id::new(id)));
    let r = Rect::from_min_size(at + vec2(12.0, 6.0), vec2(width, 18.0));
    p.fill(r, 3.0, color);
    text(&p.with_clip_rect(r), r);
    ui.ctx().again();
}

/// GAIN, CUE, the fader, the BPM, and the line below the slots at the left.
fn show_sampler(app: &mut App, ui: &mut Ui, r: Rect) {
    let headphones = crate::audio::HP_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
    let prefs = &app.prefs.sampler;
    // (As the MASTER it is free.)
    let follows = prefs.sync && !app.px.sampler.master;
    let mut now = Sampler {
        gain: prefs.gain / 100.0,
        volume: prefs.volume / 100.0,
        cue: prefs.cue,
        headphones,
        to_headphones: prefs.output == 1,
        bpm: 0.0,
        follows,
        typing: app.px.sampler.bpm_edit.is_some(),
        bank: prefs.bank.min(3).into(),
        quantize: prefs.quantize,
        sync: prefs.sync,
        master: app.px.sampler.master,
        tips: app.prefs.tooltips,
    };
    now.bpm = app.sampler_shown_bpm();
    let (used, controls) = now.show(ui, r);
    if let Some(knob) = controls.get(GAIN) {
        crate::ui_feel::grab_cursor(knob);
        crate::ui_feel::knob_readout(ui, knob, knob.rect.center(), now.gain, 0.5);
    }
    let prefs = &mut app.prefs.sampler;
    let mut changed = used.changed;
    if used.changed {
        // (Not in whole steps, so that they can also go slowly, with Shift.)
        (prefs.gain, prefs.volume) = (now.gain * 100.0, now.volume * 100.0);
    }
    changed |= matches!(used.clicked, CUE | BANK..=BANK_LAST | QUANTIZE | SYNC | OUTPUT);
    match used.clicked {
        CUE => prefs.cue = !prefs.cue,
        BANK..=BANK_LAST => {
            prefs.bank = (used.clicked - BANK) as u8;
            app.px.sampler.edit = None;
        }
        QUANTIZE => prefs.quantize = !prefs.quantize,
        SYNC => prefs.sync = !prefs.sync,
        MASTER => app.sampler_toggle_master(),
        OUTPUT => prefs.output = 1 - prefs.output.min(1),
        _ => {}
    }
    if let Some(field) = controls.get(BPM) {
        changed |= if now.typing { type_bpm(app, ui, field.rect) } else { !follows && drag_bpm(app, ui, field) };
    }
    if !follows {
        changed |= step_bpm(app, ui, used.clicked, &controls);
    }
    if changed {
        app.save_prefs();
    }
}

/// A tempo from 40 to 499 can be typed.
fn type_bpm(app: &mut App, ui: &mut Ui, r: Rect) -> bool {
    let Some(mut text) = app.px.sampler.bpm_edit.take() else { return false };
    let field = ui.put(r.expand2(vec2(6.0, 0.0)), TextField::new(&mut text).id(ui.id().with("smp_bpm_edit")).font(bold(13.0)).horizontal_align(crate::gui::Align::Center).margin(vec2(2.0, 2.0)));
    if !field.lost_keys() {
        if !field.has_keys() {
            field.ask_keys();
        }
        app.px.sampler.bpm_edit = Some(text);
        return false;
    }
    if !ui.seen(|i| i.key_pressed(crate::gui::Key::Enter)) {
        return false;
    }
    match text.trim().replace(',', ".").parse::<f32>().ok().filter(|v| (40.0..=499.0).contains(v)) {
        Some(v) => app.prefs.sampler.bpm = (v * 100.0).round() / 100.0,
        None => {
            app.toast_err("BPM value should be between 40 and 499.");
            return false;
        }
    }
    true
}

/// It is dragged up and down, changed by the mouse wheel, and typed after a double click.
fn drag_bpm(app: &mut App, ui: &Ui, field: &Response) -> bool {
    let wheel = if field.hovered() { ui.seen(|i| i.raw_scroll_delta.y) } else { 0.0 };
    let by = if field.dragged() { field.drag_delta().y * -0.2 } else { 0.0 } + if wheel != 0.0 { 0.01 * wheel.signum() } else { 0.0 };
    let bpm = &mut app.prefs.sampler.bpm;
    if by != 0.0 {
        *bpm = (*bpm + by).clamp(40.0, 499.0);
    }
    if field.double_clicked() {
        app.px.sampler.bpm_edit = Some(format!("{:.2}", bpm));
    }
    by != 0.0
}

/// + and -: 0.01 when it is pressed. While it is held, it repeats every 100 ms after 500 ms: nine steps of 0.01, twenty
/// of 0.1, then 0.2.
fn step_bpm(app: &mut App, ui: &Ui, clicked: u32, controls: &Controls) -> bool {
    let now = ui.seen(|i| i.time);
    let round = |v: f32| ((v * 100.0).round() / 100.0).clamp(40.0, 499.0);
    let bpm = &mut app.prefs.sampler.bpm;
    let mut changed = false;
    if matches!(clicked, FASTER | SLOWER) {
        let way = if clicked == FASTER { 1.0 } else { -1.0 };
        *bpm = round(*bpm + 0.01 * way);
        app.px.sampler.bpm_hold = Some((way, now, 0));
        changed = true;
    }
    let Some((way, since, times)) = app.px.sampler.bpm_hold else { return changed };
    if !controls.get(if way > 0.0 { FASTER } else { SLOWER }).is_some_and(|b| b.is_pointer_button_down_on()) {
        app.px.sampler.bpm_hold = None;
        return changed;
    }
    ui.ctx().again();
    if ((now - since - 0.5) / 0.1).floor() >= times as f64 {
        let times = times + 1;
        let step = if times < 10 { 0.01 } else if times < 30 { 0.1 } else { 0.2 };
        let from = if times < 10 { *bpm } else { (*bpm / step).round() * step };
        *bpm = round(from + step * way);
        app.px.sampler.bpm_hold = Some((way, since, times));
        changed = true;
    }
    changed
}

fn show_sequencer(app: &mut App, ui: &mut Ui, r: Rect, pattern: &Pattern) {
    let from = pos2(r.min.x + (r.width() / 2.0).floor() + 40.0, r.max.y - 30.0);
    let place = Rect::from_min_max(from, pos2(r.max.x.min(from.x + 590.0), r.max.y));
    let seq = &app.prefs.sampler.seq;
    let saved = seq.patterns.get(pattern.current).is_some_and(|x| x.is_some());
    // The one that waits for its bar blinks.
    let blink = (ui.seen(|i| i.time) / 0.3) as i64 % 2 == 0;
    let now = Sequencer {
        recording: pattern.recording,
        playing: pattern.playing,
        position: pattern.position,
        bars: pattern.bars,
        name: seq.name(pattern.next.unwrap_or(pattern.current)),
        typing: app.px.sampler.name_edit.is_some(),
        bright: if pattern.next.is_some() { blink } else { saved && !pattern.dirty },
        unsaved: pattern.dirty && pattern.has_events && pattern.next.is_none(),
        can_save: pattern.dirty,
        can_delete: (saved || pattern.has_events || pattern.dirty) && pattern.next.is_none(),
        mode: app.px.sampler.seq_mode,
        metronome: seq.metronome,
        volume: seq.metronome_vol.min(2),
        tips: app.prefs.tooltips,
    };
    let (clicked, controls) = now.show(ui, place);
    match clicked {
        SEQ_RECORD => {
            with_engine(|e| e.seq.set_rec(!pattern.recording));
        }
        SEQ_PLAY => {
            with_engine(|e| if pattern.playing { e.seq_stop() } else { e.seq_play() });
        }
        SEQ_SAVE => app.sampler_seq_save(),
        SEQ_PREVIOUS | SEQ_NEXT => {
            let way = if clicked == SEQ_NEXT { 1 } else { PATTERNS - 1 };
            let to = (pattern.next.unwrap_or(pattern.current) + way) % PATTERNS;
            // Stopped: at once. Playing: on the next bar.
            with_engine(|e| e.seq.select(to, 4.0));
        }
        SEQ_DELETE => app.sampler_seq_delete(pattern.current),
        SEQ_MUTE | SEQ_ERASE if !pattern.playing => app.toast_err("Invalid operation. Available during sequencer playback/recording."),
        SEQ_MUTE | SEQ_ERASE => {
            let mode = (clicked - SEQ_MUTE) as u8 + 1;
            app.px.sampler.seq_mode = if now.mode == mode { 0 } else { mode };
        }
        SEQ_METRONOME => {
            app.prefs.sampler.seq.metronome = !now.metronome;
            app.save_prefs();
        }
        SEQ_VOLUME => {
            app.prefs.sampler.seq.metronome_vol = (now.volume + 1) % 3;
            app.save_prefs();
        }
        _ => {}
    }
    if let Some(name) = controls.get(SEQ_NAME) {
        if now.typing {
            type_name(app, ui, name.rect);
        }
        drag_pattern(app, ui, name);
        pattern_menu(app, name, pattern.current);
    }
    if let Some(length) = controls.get(SEQ_LENGTH) {
        dropdown(ui, length, "seq_len_pop", |ui| {
            ui.set_min_width(70.0);
            for bars in [1u8, 2, 4] {
                if ui.item_on(now.bars == bars, format!("{bars}Bar{}", if bars == 1 { "" } else { "s" })).clicked() {
                    with_engine(|e| e.seq.set_bars(bars));
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    }
}

/// Enter keeps it; without one it is "PATTERN n" again.
fn type_name(app: &mut App, ui: &mut Ui, r: Rect) {
    let Some((slot, mut text)) = app.px.sampler.name_edit.take() else { return };
    let field = ui.put(r, TextField::new(&mut text).id(ui.id().with("seq_name_edit")).font(FontId::proportional(10.5)).char_limit(32));
    if !field.lost_keys() {
        if !field.has_keys() {
            field.ask_keys();
        }
        app.px.sampler.name_edit = Some((slot, text));
    } else if ui.seen(|i| i.key_pressed(crate::gui::Key::Enter)) {
        let names = &mut app.prefs.sampler.seq.names;
        names.resize(PATTERNS, String::new());
        names[slot % PATTERNS] = if text.trim() == format!("PATTERN {}", slot + 1) { String::new() } else { text.trim().to_string() };
        app.save_prefs();
    }
}

/// To a deck: Sequence Load.
fn drag_pattern(app: &mut App, ui: &Ui, name: &Response) {
    if name.drag_started() {
        app.px.sampler.drag_seq = true;
    }
    if !app.px.sampler.drag_seq {
        return;
    }
    let pointer = ui.mouse();
    let deck = pointer.and_then(|at| (0..app.deck_count()).find(|d| app.px.sampler.deck_rects[*d as usize].contains(at)));
    if let Some(at) = pointer {
        if let Some(d) = deck {
            let p = crate::painter::Painter::on(ui.ctx(), crate::gui::LayerId::new(crate::gui::Order::Tooltip, crate::gui::Id::new("seq_dragl")));
            p.edge(app.px.sampler.deck_rects[d as usize].shrink(1.0), 0.0, 2.0, BLUE);
        }
        drag_label(ui, "seq_dragl", at, 110.0, BLUE.into(), |p, r| {
            p.write(r.center(), Align2::CENTER_CENTER, "Sequence Load", FontId::proportional(10.5), WHITE.c());
        });
    }
    if let_go(ui) || !ui.seen(|i| i.pointer.any_down()) {
        app.px.sampler.drag_seq = false;
        if let Some(d) = deck {
            app.sampler_sequence_load(d);
        }
    }
}

fn pattern_menu(app: &mut App, name: &Response, current: usize) {
    name.right_menu(|ui| {
        if ui.item("Rename").clicked() {
            app.px.sampler.name_edit = Some((current, app.prefs.sampler.seq.name(current)));
            ui.close_menus();
        }
        ui.line();
        for d in 0..app.deck_count() {
            if ui.item(format!("Sequence Load (Deck{})", d + 1)).clicked() {
                app.sampler_sequence_load(d);
                ui.close_menus();
            }
        }
    });
}

/// Beside its slot, over both rows: at the right, or for the last column at the left.
fn edit_place(r: Rect, pad: usize) -> Rect {
    let slot = slot_place(r, pad);
    // (In a narrow window it is wider than a slot.)
    let width = (slot.width() - 2.0).max(146.0);
    let x = if pad == 11 || pad == 15 { slot.min.x - width } else { slot.max.x };
    Rect::from_min_size(pos2(x, r.min.y + 6.0), vec2(width, 84.0))
}

/// The panel for the sample of a slot.
fn show_edit(app: &mut App, ui: &mut Ui, r: Rect, idx: usize) {
    let Some(mut s) = app.prefs.sampler.slots[idx].clone() else { return };
    let mut now = Edit { looped: s.looped, gate: s.gate, tempo: s.mt, sync: s.sync, gain: s.gain / 100.0, bpm: s.bpm, tips: app.prefs.tooltips };
    let (clicked, controls) = now.show(ui, ui.id().with(("sampler_edit", idx)), edit_place(r, idx % PADS));
    if let Some(knob) = controls.get(EDIT_GAIN) {
        crate::ui_feel::grab_cursor(knob);
        crate::ui_feel::knob_readout(ui, knob, knob.rect.center(), now.gain, 0.5);
    }
    match clicked {
        EDIT_ONCE => s.looped = false,
        EDIT_LOOP => s.looped = true,
        EDIT_GATE => s.gate = !s.gate,
        EDIT_TEMPO => s.mt = !s.mt,
        EDIT_SYNC => s.sync = !s.sync,
        EDIT_GAIN => s.gain = now.gain * 100.0,
        EDIT_EARLIER => s.offset_ms = (s.offset_ms - 1.0).max(0.0),
        EDIT_LATER => s.offset_ms += 1.0,
        EDIT_HALF | EDIT_DOUBLE if s.bpm > 0.0 => {
            let bpm = s.bpm * if clicked == EDIT_HALF { 0.5 } else { 2.0 };
            if !(40.0..=499.0).contains(&bpm) {
                app.toast_err("The BPM must be between 40 and 499.");
                return;
            }
            s.bpm = bpm;
        }
        _ => return,
    }
    app.prefs.sampler.slots[idx] = Some(s);
    app.sampler_push_slot(idx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::ui_feel::{hl, hl_if, hot_col, press};
    use crate::ui_perf_layouts::arial;
    use crate::ui_player::{lighten, press_fired};
    use egui::StrokeKind;
    use crate::gui::old::Shape;
    use crate::gui::{Stroke, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;

    const OFF: Tc = gr(0x323232);

    fn box_button(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, label: &str, on: bool) -> Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        ui.painter().rect_filled(r, 2.0, if on { BLUE.c() } else { hl(&resp, BTN.c(), lighten(BTN.c())) });
        if !label.is_empty() {
            ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(8.0), WHITE.c());
        }
        resp
    }

    #[derive(Clone, Debug)]
    struct Sample {
        name: Option<String>,
        wave: Option<Vec<u8>>,
        rest: Slot<'static>,
    }

    #[derive(Clone, Debug)]
    struct Samples {
        all: Vec<Sample>,
        count: usize,
        mode: u8,
        recording: bool,
    }

    /// The slots as they were drawn before, without a tip for a PLAY that does nothing.
    fn old_slots(s: &Samples, ui: &mut Ui, r: Rect) -> u32 {
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, tc(0x1E1E1E, 0xF0F0F0));
        p.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 1.0)), 0.0, BG.c());
        let slot_w = ((r.width() - 80.0) / 8.0).floor();
        let mut used = 0;
        for (pad, slot) in s.all.iter().enumerate() {
            let n = pad as u32;
            let (col, row) = (pad & 3, (pad & 7) >> 2);
            let x = if pad < 8 { col as f32 * slot_w + 4.0 } else { r.width() + (col as f32 - 4.0) * slot_w - 4.0 };
            let sr = Rect::from_min_size(r.min + vec2(x, 44.0 * row as f32 + 4.0), vec2(slot_w, 44.0));
            let sw = slot_w;
            let s_at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(sr.min + vec2(x, y), vec2(w, h));
            if pad >= s.count {
                p.rect_filled(sr.shrink(4.0), 0.0, gy(0x141414));
                continue;
            }
            p.rect_filled(sr.shrink(4.0), 0.0, SLOT.c());
            if slot.name.is_none() {
                crate::c_react::at(ui, sr.shrink(4.0), ui.id().with(("smp_empty", pad)), Sense::click());
            }
            let (playing, frac) = (slot.rest.playing, slot.rest.position);
            let hovered = ui.ctx().pointer_latest_pos().is_some_and(|pp| sr.contains(pp.into()));
            let mr = s_at(sw - 11.0, 6.0, 4.0, 32.0);
            p.rect_filled(mr, 0.0, OFF);
            if slot.rest.level > 0.0 {
                p.rect_filled(Rect::from_min_max(pos2(mr.min.x, mr.max.y - mr.height() * slot.rest.level), mr.max), 0.0, hex(0x1EC81E));
            }
            let wr = s_at(6.0, 6.0, sw - 29.0, 16.0);
            if let Some(cols) = slot.wave.as_ref() {
                let mut bars = crate::ui_kit::Bars::new();
                let n = (wr.width() + 0.01).max(1.0) as usize;
                for i in 0..n {
                    let v = cols[(i * cols.len() / n).min(cols.len() - 1)] as f32 / 255.0;
                    let hh = (v * wr.height() / 2.0).max(0.5);
                    let x = wr.min.x + i as f32;
                    let done = playing && (i as f32 / n as f32) < frac;
                    bars.rect(Rect::from_min_max(pos2(x, wr.center().y - hh), pos2(x + 1.0, wr.center().y + hh)), if done { gy(0x5A5A5A) } else { gy(0xC8C8C8) });
                }
                bars.paint(&p);
                if playing {
                    let x = wr.min.x + wr.width() * frac.clamp(0.0, 1.0);
                    p.rect_filled(Rect::from_min_max(pos2(x - 0.5, wr.min.y - 1.0), pos2(x + 0.5, wr.max.y + 1.0)), 0.0, hex(0xE61E1E));
                }
            } else if slot.rest.loading {
                p.write(wr.left_center(), Align2::LEFT_CENTER, "Loading…", FontId::proportional(9.5), DIM.c());
            }
            let pr = s_at(6.0, 23.0, 26.0, 14.0);
            let loaded = slot.name.is_some() && slot.wave.is_some();
            if loaded && !playing && !s.recording {
                crate::c_react::at(ui, wr, ui.id().with(("smp_drag", pad)), Sense::drag());
            }
            let presp = crate::c_react::at(ui, pr, ui.id().with(("smp_play", pad)), Sense::click_and_drag());
            let col = slot.rest.color;
            p.rect_filled(pr, 2.0, if !loaded { OFF.c() } else if playing { col } else { hl(&presp, col, lighten(col)) });
            if loaded {
                let c = pr.center();
                p.add(Shape::convex_polygon(vec![c + vec2(-3.0, -4.0), c + vec2(4.0, 0.0), c + vec2(-3.0, 4.0)], WHITE, Stroke::NONE));
                if press_fired(ui, &presp) {
                    used = PLAY + n;
                }
                let _ = presp.tip("Play the sample. Shift + click stops it.");
            }
            let Some(name) = &slot.name else { continue };
            let tools = hovered || slot.rest.editing;
            let (mute_mode, erase_mode) = (s.mode == 1, s.mode == 2);
            let tx = if tools { 74.0 } else if mute_mode { 54.0 } else { 38.0 };
            let tw = sw - 53.0 - (tx - 38.0) - if tools || erase_mode { 34.0 } else { 0.0 };
            let clip = p.with_clip_rect(s_at(tx, 24.0, tw.max(10.0), 14.0));
            clip.write(sr.min + vec2(tx, 31.0), Align2::LEFT_CENTER, name, FontId::proportional(10.5), WHITE.c());
            if (tools || mute_mode) && box_button(ui, s_at(34.0, 23.0, 16.0, 14.0), ("smp_mute", pad), "M", slot.rest.muted).tip("Mute").clicked() {
                used = MUTE + n;
            }
            if erase_mode {
                let er = s_at(sw - 47.0, 23.0, 30.0, 14.0);
                let eresp = crate::c_react::at(ui, er, ui.id().with(("smp_seq_erase", pad)), Sense::click());
                let dn = press(&eresp);
                p.rect_filled(er, 2.0, crate::motion::mix(OFF.c(), hex(0x007DE1), dn));
                let (c, xc) = (er.center(), crate::motion::mix(DIM.c(), WHITE.c(), dn));
                p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], Stroke::new(1.4_f32, xc));
                p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], Stroke::new(1.4_f32, xc));
                if eresp.tip("Erase button:\nErase Sampler sequence per Sampler Slot.").clicked() {
                    used = ERASE + n;
                }
            }
            if tools {
                let er = s_at(54.0, 23.0, 16.0, 14.0);
                let eresp = box_button(ui, er, ("smp_eject", pad), "", false);
                let c = er.center();
                p.add(Shape::convex_polygon(vec![c + vec2(-4.0, 0.5), c + vec2(0.0, -4.0), c + vec2(4.0, 0.5)], WHITE, Stroke::NONE));
                p.rect_filled(Rect::from_center_size(c + vec2(0.0, 3.0), vec2(8.0, 1.5)), 0.0, WHITE);
                if eresp.tip("Eject").clicked() {
                    used = EJECT + n;
                }
                if !erase_mode && box_button(ui, s_at(sw - 47.0, 23.0, 30.0, 14.0), ("smp_edit", pad), "EDIT", slot.rest.editing).tip("EDIT").clicked() {
                    used = EDIT + n;
                }
            }
        }
        used
    }

    fn some_slots(rng: &mut StdRng) -> Samples {
        let all = (0..PADS)
            .map(|_| {
                let name = rng.gen_bool(0.7).then(|| ["Kit", "Hi", "Ä"][rng.gen_range(0..3)].to_string());
                Sample {
                    wave: (name.is_some() && rng.gen_bool(0.8)).then(|| (0..rng.gen_range(1..200)).map(|_| rng.gen()).collect()),
                    rest: Slot {
                        name: None,
                        wave: None,
                        loading: rng.gen(),
                        playing: rng.gen_bool(0.3),
                        position: rng.gen_range(0.0..1.0),
                        level: if rng.gen() { 0.0 } else { rng.gen_range(0.0..1.0) },
                        color: pad_color(PICKER[rng.gen_range(0..16)]),
                        muted: rng.gen(),
                        editing: rng.gen_bool(0.1),
                    },
                    name,
                }
            })
            .collect();
        Samples { all, count: if rng.gen_bool(0.8) { PADS } else { 8 }, mode: rng.gen_range(0..3), recording: rng.gen_bool(0.3) }
    }

    #[test]
    fn slots_same_as_before() {
        let mut all = Vec::new();
        for seed in 0..120 {
            let size = vec2(1300.0 + (seed % 7) as f32 * 50.0, 118.0);
            let width = ((size.x - 80.0) / 8.0).floor();
            let aims: Vec<Vec2> = [(0, 8.0, 14.0), (1, 19.0, 30.0), (4, 42.0, 30.0), (5, 62.0, 30.0), (7, width - 32.0, 30.0), (2, width - 32.0, 30.0), (0, 19.0, 30.0)].map(|(pad, x, y)| slot_place(Rect::from_min_size(Pos2::ZERO, size), pad).min.to_vec2() + vec2(x, y)).into();
            all.extend(compare(seed, size, &aims, some_slots, old_slots, |s, ui, r| {
                let now = std::array::from_fn(|i| Slot { name: s.all[i].name.as_deref(), wave: s.all[i].wave.as_deref(), ..s.all[i].rest.clone() });
                slots(ui, ui.id().with("sampler_slots"), r, &now, s.count, s.mode, s.recording, true).0
            }));
        }
        for kind in [PLAY, MUTE, ERASE, EJECT, EDIT] {
            let n = all.iter().filter(|u| **u / PADS as u32 * PADS as u32 == kind).count();
            println!("slots: {} pictures, kind {kind} used {n} times", all.len());
            assert!(n > 5);
        }
    }

    fn text_button(ui: &mut Ui, r: Rect, id: &str, label: &str, on: bool) -> Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(9.5), if on { BLUE.c() } else { hl(&resp, gy(0x8C8C8C), WHITE.c()) });
        resp
    }

    /// The controls as they were drawn before. Their values were rounded to whole steps, so that they stood still with
    /// Shift, the knob was drawn twice, and the fader, + and - had no tips.
    fn old_sampler(s: &Sampler, ui: &mut Ui, r: Rect) -> (Used, [f32; 2]) {
        let p = ui.painter().clone();
        let (x0, y0, w, h) = (r.min.x, r.min.y, r.width(), r.height());
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x0 + x, y0 + y), vec2(w, h));
        let slot_w = ((w - 80.0) / 8.0).floor();
        let mut used = Used { clicked: 0, changed: false };
        let (mut gain, mut volume) = (s.gain, s.volume);
        let c = ((w - 80.0) / 2.0).floor();
        let kc = pos2(x0 + c + 22.0, y0 + 21.0);
        let kr = crate::c_react::at(ui, Rect::from_center_size(kc, vec2(24.0, 24.0)), ui.id().with("smp_gain"), Sense::click_and_drag());
        if kr.double_clicked() {
            gain = 0.5;
            used.changed = true;
        } else if kr.dragged() && kr.drag_delta().y != 0.0 {
            gain = (gain - kr.drag_delta().y / 150.0).clamp(0.0, 1.0);
            used.changed = true;
        }
        crate::c_marks::knob(&p, kc, 8.5, 3.0, crate::ui_feel::knob_shown(&kr, gain), hot_col(&kr, gy(0x323232), gy(0x464646)), BLUE.c(), WHITE.c());
        p.write(pos2(x0 + c + 22.0, y0 + 36.0), Align2::CENTER_CENTER, "GAIN", arial(9.5), gy(0x969696));
        let cr = at(c + 7.0, 47.5, 30.0, 14.0);
        let cresp = crate::c_react::at(ui, cr, ui.id().with("smp_cue"), Sense::click());
        p.rect_filled(cr, 2.0, if s.cue { hex(0xFFA500) } else { hl(&cresp, gy(0x323232), lighten(gy(0x323232))) });
        p.write(cr.center() - vec2(0.0, 1.0), Align2::CENTER_CENTER, "CUE", arial(9.5), if s.cue { BG.c() } else { gy(0x969696) });
        if cresp.tip(if s.headphones { "Headphones CUE of the sampler" } else { "Headphones CUE of the sampler.\nNo headphones output is set: choose one in Preferences > Audio > Input/Output." }).clicked() {
            used.clicked = CUE;
        }
        let fr = at(c + 46.0, 14.5, 26.0, 47.0);
        let (ft, fb, fx) = (fr.min.y + 3.5, fr.max.y - 2.0, fr.center().x);
        let fresp = crate::c_react::at(ui, fr, ui.id().with("smp_vol"), Sense::click_and_drag());
        if let Some(pp) = crate::ui_kit::slider_pos(ui, &fresp, fr) {
            volume = ((fb - pp.y) / (fb - ft)).clamp(0.0, 1.0);
            used.changed = true;
        }
        let hy = fb - volume * (fb - ft);
        for k in [19.0, 39.0] {
            p.rect_filled(Rect::from_min_max(pos2(fr.min.x, ft + k), pos2(fr.max.x, ft + k + 1.0)), 0.0, gy(0x323232));
        }
        p.rect_filled(Rect::from_min_max(pos2(fx - 1.0, ft), pos2(fx + 1.0, fb)), 0.0, OFF);
        p.rect_filled(Rect::from_min_max(pos2(fx - 1.0, hy), pos2(fx + 1.0, fb)), 0.0, BLUE);
        p.rect_filled(Rect::from_center_size(pos2(fx, hy), vec2(fr.width(), 2.0)), 0.0, hot_col(&fresp, gy(0x646464), WHITE.c()));
        let _ = fresp.tip("Sampler volume");
        let br = at(w / 2.0 - 28.0, 64.5, 52.0, 20.0);
        let bresp = crate::c_react::at(ui, br, ui.id().with("smp_bpm"), if s.typing { Sense::hover() } else { Sense::click_and_drag() });
        if !s.typing {
            let whole = format!("{}", s.bpm.floor() as i32);
            let frac = format!(".{:02}", ((s.bpm - s.bpm.floor()) * 100.0).round().min(99.0) as i32);
            let g1 = p.measure(whole, bold(16.5), WHITE.c());
            let g2 = p.measure(frac, bold(12.5), WHITE.c());
            let tx = br.center().x - (g1.size().x + g2.size().x) / 2.0;
            let base = br.center().y + g1.size().y / 2.0;
            p.put(pos2(tx, base - g1.size().y), &g1);
            p.put(pos2(tx + g1.size().x, base - g2.size().y - 1.0), &g2);
        }
        let _ = bresp.tip("Sampler BPM");
        for (id, x, tip) in [(FASTER, w / 2.0 - 22.0, "Raise the BPM; hold for more"), (SLOWER, w / 2.0 + 2.0, "Lower the BPM; hold for more")] {
            let rr = at(x, h - 28.0, 20.0, 20.0);
            let resp = crate::c_react::at(ui, rr, ui.id().with(("smp_bpm_step", id)), Sense::click_and_drag());
            p.rect_filled(rr, 1.0, hl_if(&resp, !s.follows, gy(0x282828), lighten(gy(0x282828))));
            let col = if s.follows { gy(0x424242) } else { WHITE.c() };
            p.rect_filled(Rect::from_center_size(rr.center(), vec2(10.0, 1.5)), 0.0, col);
            if id == FASTER {
                p.rect_filled(Rect::from_center_size(rr.center(), vec2(1.5, 10.0)), 0.0, col);
            }
            if press_fired(ui, &resp) && !s.follows {
                used.clicked = id;
            }
            let _ = resp.tip(if s.follows { "The BPM is that of the master deck (BPM SYNC)" } else { tip });
        }
        p.write(pos2(x0 + 6.0, y0 + h - 13.0), Align2::LEFT_CENTER, "BANK", caps(9.5), gy(0xC8C8C8));
        for b in 0..4u32 {
            let rr = at(43.0 + 28.0 * b as f32, h - 19.0, 22.0, 10.0);
            let resp = crate::c_react::at(ui, rr, ui.id().with(("smp_bank", b)), Sense::click());
            p.rect_filled(rr, 1.0, if s.bank == b { BLUE.c() } else { hl(&resp, gy(0x282828), lighten(gy(0x282828))) });
            if press_fired(ui, &resp) && s.bank != b {
                used.clicked = BANK + b;
            }
            let _ = resp.tip(format!("BANK {}", b + 1));
        }
        let master_r = at(4.0 * slot_w - 92.0, h - 20.0, 51.0, 10.0);
        let sync_r = Rect::from_min_size(pos2(master_r.min.x - 88.0, master_r.min.y), vec2(68.0, 10.0));
        let q_r = Rect::from_min_size(pos2(sync_r.min.x - 30.0, y0 + h - 19.0), vec2(9.0, 10.0));
        if text_button(ui, q_r.expand(3.0), "smp_q", "Q", s.quantize).tip("QUANTIZE: samples start on the sampler's next beat").clicked() {
            used.clicked = QUANTIZE;
        }
        if text_button(ui, sync_r, "smp_sync", "BPM SYNC", s.sync).tip("BPM SYNC: the sampler follows the master deck's BPM").clicked() {
            used.clicked = SYNC;
        }
        if text_button(ui, master_r, "smp_master", "MASTER", s.master).tip("MASTER: the sampler deck becomes the sync master; decks with BEAT SYNC follow its BPM and beats").clicked() {
            used.clicked = MASTER;
        }
        if s.headphones {
            let or = Rect::from_min_size(pos2(q_r.min.x - 96.0, sync_r.min.y - 2.0), vec2(74.0, 14.0));
            if box_button(ui, or, "smp_out", if s.to_headphones { "HEADPHONES" } else { "MASTER OUT" }, false).tip("Select audio output of the sampler deck.").clicked() {
                used.clicked = OUTPUT;
            }
        }
        (used, [gain, volume])
    }

    fn some_sampler(rng: &mut StdRng) -> Sampler {
        Sampler {
            gain: rng.gen_range(0.0..1.0),
            volume: rng.gen_range(0.0..1.0),
            cue: rng.gen(),
            headphones: rng.gen(),
            to_headphones: rng.gen(),
            bpm: rng.gen_range(4000..49900) as f32 / 100.0,
            follows: rng.gen_bool(0.3),
            typing: rng.gen_bool(0.1),
            bank: rng.gen_range(0..4),
            quantize: rng.gen(),
            sync: rng.gen(),
            master: rng.gen(),
            tips: true,
        }
    }

    #[test]
    fn controls_same_as_before() {
        let mut all = Vec::new();
        for seed in 0..160 {
            let w = 1300.0 + (seed % 7) as f32 * 50.0;
            let (c, right) = (((w - 80.0) / 2.0).floor(), 4.0 * ((w - 80.0) / 8.0).floor());
            let aims = [(c + 22.0, 21.0), (c + 22.0, 54.0), (c + 59.0, 38.0), (w / 2.0 - 2.0, 74.0), (w / 2.0 - 12.0, 100.0), (w / 2.0 + 12.0, 100.0), (54.0, 104.0), (138.0, 104.0), (right - 205.0, 104.0), (right - 146.0, 103.0), (right - 67.0, 103.0), (right - 269.0, 103.0)].map(|a| vec2(a.0, a.1));
            all.extend(compare(seed, vec2(w, 118.0), &aims, some_sampler, old_sampler, |s, ui, r| {
                let mut s = s.clone();
                (s.show(ui, r).0, [s.gain, s.volume])
            }));
        }
        let count = |id: u32| all.iter().filter(|u| u.0.clicked == id).count();
        println!("controls: {} pictures, changed {}, {:?}", all.len(), all.iter().filter(|u| u.0.changed).count(), [CUE, FASTER, SLOWER, BANK, BANK_LAST, QUANTIZE, SYNC, MASTER, OUTPUT].map(count));
        assert!([CUE, FASTER, SLOWER, QUANTIZE, SYNC, MASTER, OUTPUT].into_iter().all(|id| count(id) > 5));
    }

    /// The panel for a sample as it was drawn before.
    fn old_edit(s: &Edit, ui: &mut Ui, er: Rect) -> (u32, f32) {
        let (mut used, mut gain) = (0, s.gain);
        let p = ui.painter().clone();
        let _ = crate::c_react::at(ui, er, ui.id().with("smp_editbg"), Sense::click());
        p.rect_filled(er, 2.0, gy(0x141414));
        p.rect_stroke(er, 2.0, Stroke::new(1.0_f32, gy(0x3C3C3C)), StrokeKind::Inside);
        let o = er.min;
        let v = 2.0 + ((er.width() - 146.0) / 2.0).max(0.0).floor();
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(o.x + v + x, o.y + y), vec2(w, h));
        let one = box_button(ui, at(4.0, 8.0, 20.0, 14.0), "smp_one", "", !s.looped);
        let c = one.rect.center();
        p.line_segment([c + vec2(-5.0, 0.0), c + vec2(3.0, 0.0)], Stroke::new(1.2_f32, WHITE));
        p.line_segment([c + vec2(5.0, -4.0), c + vec2(5.0, 4.0)], Stroke::new(1.2_f32, WHITE));
        p.add(Shape::convex_polygon(vec![c + vec2(0.5, -3.0), c + vec2(4.0, 0.0), c + vec2(0.5, 3.0)], WHITE, Stroke::NONE));
        if one.tip("One-shot: the sample plays once").clicked() {
            used = EDIT_ONCE;
        }
        let lp = box_button(ui, at(25.0, 8.0, 21.0, 14.0), "smp_loop", "", s.looped);
        let c = lp.rect.center();
        let ring: Vec<Pos2> = (0..=10).map(|i| { let a = (40.0 + 28.0 * i as f32).to_radians(); c + vec2(a.cos() * 5.5, a.sin() * 3.5) }).collect();
        let tipp = *ring.last().unwrap();
        p.add(Shape::line(ring, Stroke::new(1.2_f32, WHITE)));
        p.add(Shape::convex_polygon(vec![tipp + vec2(-3.0, -1.0), tipp + vec2(1.5, -2.5), tipp + vec2(0.5, 2.5)], WHITE, Stroke::NONE));
        if lp.tip("Loop: the sample repeats; only loop samples follow the sampler's BPM").clicked() {
            used = EDIT_LOOP;
        }
        let gate = box_button(ui, at(50.0, 8.0, 18.0, 14.0), "smp_gate", "", s.gate);
        let c = gate.rect.center();
        p.add(Shape::line(vec![c + vec2(-6.0, 3.0), c + vec2(-3.0, 3.0), c + vec2(-3.0, -3.0), c + vec2(3.0, -3.0), c + vec2(3.0, 3.0), c + vec2(6.0, 3.0)], Stroke::new(1.2_f32, WHITE)));
        if gate.tip("Gate: the sample sounds only while its PLAY button is held").clicked() {
            used = EDIT_GATE;
        }
        for (x, label, on, id, hint) in [(74.0, "MT", s.tempo, EDIT_TEMPO, "MASTER TEMPO: the sample keeps its pitch when its tempo changes"), (108.0, "SYNC", s.sync, EDIT_SYNC, "SYNC: the loop sample follows the sampler's BPM")] {
            let rr = at(x, 8.0, 30.0, 14.0);
            let resp = crate::c_react::at(ui, rr, ui.id().with(id), Sense::click());
            p.rect_filled(rr, 2.0, if on && s.looped { BLUE.c() } else { hl_if(&resp, s.looped, BTN.c(), lighten(BTN.c())) });
            p.write(rr.center(), Align2::CENTER_CENTER, label, caps(8.0), if s.looped { WHITE.c() } else { gy(0x424242) });
            if resp.tip(hint).clicked() && s.looped {
                used = id;
            }
        }
        let kc = pos2(o.x + v + 37.0, o.y + 41.0);
        let kr = crate::c_react::at(ui, Rect::from_center_size(kc, vec2(24.0, 24.0)), ui.id().with("smp_slot_gain"), Sense::click_and_drag());
        if kr.double_clicked() {
            (gain, used) = (0.5, EDIT_GAIN);
        } else if kr.dragged() && kr.drag_delta().y != 0.0 {
            (gain, used) = ((gain - kr.drag_delta().y / 150.0).clamp(0.0, 1.0), EDIT_GAIN);
        }
        let ring = hot_col(&kr, gy(0x323232), gy(0x464646));
        crate::c_marks::knob(&p, kc, 8.5, 3.0, crate::ui_feel::knob_shown(&kr, gain), ring, ring, WHITE.c());
        p.write(pos2(o.x + v + 38.0, o.y + 55.5), Align2::CENTER_CENTER, "GAIN", caps(8.0), gy(0x8C8C8C));
        let bpm_r = at(75.0, 34.0, 64.0, 20.0);
        p.write(bpm_r.center(), Align2::CENTER_CENTER, if s.bpm > 0.0 { format!("{:.2}", s.bpm) } else { "---.--".to_string() }, bold(13.0), if s.bpm > 0.0 { WHITE.c() } else { gy(0x646464) });
        let sl = box_button(ui, at(4.0, 64.0, 30.0, 14.0), "smp_shl", "", false);
        crate::icons_player::chevron_left(&p, sl.rect.center(), 0.9, WHITE.c());
        if sl.tip("Move the start point 1 ms earlier").clicked() {
            used = EDIT_EARLIER;
        }
        let sr = box_button(ui, at(38.0, 64.0, 30.0, 14.0), "smp_shr", "", false);
        crate::icons_player::chevron_right(&p, sr.rect.center(), 0.9, WHITE.c());
        if sr.tip("Move the start point 1 ms later").clicked() {
            used = EDIT_LATER;
        }
        for (x, label, id, hint) in [(74.0, "/2", EDIT_HALF, "Halve the sample's BPM"), (108.0, "x2", EDIT_DOUBLE, "Double the sample's BPM")] {
            if box_button(ui, at(x, 64.0, 30.0, 14.0), label, label, false).tip(hint).clicked() {
                used = id;
            }
        }
        (used, gain)
    }

    #[test]
    fn edit_same_as_before() {
        let aims = [(16, 15), (37, 15), (61, 15), (91, 15), (125, 15), (39, 41), (21, 71), (55, 71), (91, 71), (125, 71)].map(|a| vec2(a.0 as f32, a.1 as f32));
        let some = |rng: &mut StdRng| Edit { looped: rng.gen(), gate: rng.gen(), tempo: rng.gen(), sync: rng.gen(), gain: rng.gen_range(0.0..1.0), bpm: if rng.gen_bool(0.2) { 0.0 } else { rng.gen_range(40.0..499.0) }, tips: true };
        let mut all = Vec::new();
        for seed in 0..160 {
            all.extend(compare(seed, vec2(146.0 + (seed % 5) as f32 * 9.0, 84.0), &aims, some, old_edit, |s, ui, r| {
                let mut s = s.clone();
                (s.show(ui, ui.id().with("edit"), r).0, s.gain)
            }));
        }
        assert!((EDIT_ONCE..=EDIT_DOUBLE).all(|id| all.iter().filter(|u| u.0 == id).count() > 5));
    }

    /// The sequencer as it was drawn before; its button MUTE reached a little under ERASE, the sign of PLAY had an
    /// outline, and the cross was gone once the mouse was on it.
    fn old_sequencer(s: &Sequencer, ui: &mut Ui, r: Rect) -> u32 {
        let mut used = 0;
        let so = r.min;
        let p = ui.painter().clone();
        let q_at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(so + vec2(x, y), vec2(w, h));
        let seq_box = |r: Rect, fill: Color32| {
            p.rect_filled(Rect::from_min_size(r.min + vec2(0.5, 0.0), vec2(20.0, 20.0)), 2.0, fill);
            r.min + vec2(0.5, 1.0)
        };
        const RED: Color32 = hex(0xFF0000);
        let mut done = |resp: Response, id: u32, tip: &str, on: bool| {
            if resp.tip(tip).clicked() && on {
                used = id;
            }
        };
        let rr = q_at(0.0, 5.0, 21.0, 20.0);
        let resp = crate::c_react::at(ui, rr, ui.id().with("seq_rec"), Sense::click());
        let o = seq_box(rr, if s.recording { RED } else { BTN.c() });
        let ic = if s.recording { WHITE.c() } else { RED };
        p.circle_filled(o + vec2(9.5, 9.0), 3.0, ic);
        p.circle_stroke(o + vec2(9.5, 9.0), 4.5, Stroke::new(1.0_f32, ic));
        done(resp, SEQ_RECORD, "Sequence Rec:\nRec Sampler Sequence", true);
        let pr = q_at(25.0, 5.0, 21.0, 20.0);
        let resp = crate::c_react::at(ui, pr, ui.id().with("seq_play"), Sense::click());
        let o = seq_box(pr, if s.playing { BLUE.c() } else { BTN.c() });
        p.add(Shape::convex_polygon(vec![o + vec2(6.0, 5.3), o + vec2(12.7, 9.0), o + vec2(6.0, 12.7)], WHITE, Stroke::NONE));
        done(resp, SEQ_PLAY, "Sequence Play:\nPlay Sampler sequence", true);
        let save = q_at(50.0, 5.0, 46.0, 20.0);
        let resp = crate::c_react::at(ui, save, ui.id().with("seq_save"), Sense::click());
        p.rect_filled(save, 2.0, gy(0x0A0A0A));
        p.write(save.center(), Align2::CENTER_CENTER, "SAVE", caps(10.5), if !s.can_save { gy(0x303030) } else { hl(&resp, gy(0x8C8C8C), WHITE.c()) });
        done(resp, SEQ_SAVE, "Sequence Save:\nSave Sampler sequence", s.can_save);
        for (dir, x, id) in [(-1i32, 105.0f32, SEQ_PREVIOUS), (1, 200.0, SEQ_NEXT)] {
            let ar = q_at(x, 11.0, 5.0, 8.0);
            let resp = crate::c_react::at(ui, ar.expand2(vec2(4.0, 6.0)), ui.id().with(id), Sense::click());
            let col = hl(&resp, gy(0x969696), WHITE.c());
            let (tipx, backx) = if dir < 0 { (ar.min.x, ar.max.x) } else { (ar.max.x, ar.min.x) };
            let s = if dir < 0 { 1.0 } else { -1.0 };
            for arm in [-1.0f32, 1.0] {
                p.add(Shape::convex_polygon(vec![pos2(tipx, ar.center().y), pos2(backx, ar.center().y + 4.0 * arm), pos2(backx, ar.center().y + 2.2 * arm), pos2(tipx + 2.3 * s, ar.center().y)], col, Stroke::NONE));
            }
            done(resp, id, "Select sequence to Rec/Play", true);
        }
        let resp = crate::c_react::at(ui, q_at(112.0, 5.0, 86.0, 20.0), ui.id().with("seq_slot"), Sense::click_and_drag());
        let slot_hover = crate::c_panel::mouse_near(ui, resp.rect);
        if !s.typing {
            p.with_clip_rect(q_at(112.0, 4.5, 86.0, 20.0)).write(q_at(100.0, 4.5, 110.0, 20.0).center(), Align2::CENTER_CENTER, &s.name, caps(9.0), if s.bright { WHITE.c() } else { gy(0x505050) });
            if s.unsaved {
                p.circle_filled(so + vec2(120.0, 15.0), 4.0, RED);
            }
        }
        done(resp, 0, "Sequence Slot:\nIndicates how sequence is saved:\n- Sequence name in white indicates the sequence is saved.\n- Gray out sequence name indicates the sequence is not saved.\n- Gray out sequence name with red circle indicates the sequence is temporarily recorded.\nUp to eight sequences can be saved.", false);
        let seq_del = slot_hover && s.can_delete && !s.typing;
        let del_a = crate::ui_feel::appear(ui.id().with("feel_seqdel"), seq_del);
        if del_a > 0.0 && !s.typing {
            let dr = q_at(185.0, 9.0, 12.0, 12.0);
            let dresp = seq_del.then(|| crate::c_react::at(ui, dr, ui.id().with("seq_delete"), Sense::click()));
            let col = crate::motion::fade(dresp.as_ref().map_or(gy(0xA0A0A0), |d| hl(d, gy(0xA0A0A0), WHITE.c())), del_a);
            let c = dr.center();
            p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], Stroke::new(1.3_f32, col));
            p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], Stroke::new(1.3_f32, col));
            if let Some(dresp) = dresp {
                done(dresp, SEQ_DELETE, "Delete selected sequence", true);
            }
        }
        let len = q_at(213.0, 6.0, 48.0, 18.0);
        let resp = crate::c_react::at(ui, len, ui.id().with("seq_len"), Sense::click());
        p.write(len.left_center() + vec2(5.5, -0.5), Align2::LEFT_CENTER, if s.bars == 1 { "1Bar".to_string() } else { format!("{}Bars", s.bars) }, FontId::proportional(11.0), WHITE.c());
        crate::c_marks::arrow_down(&p, len.right_center() + vec2(-4.0, 0.5), 1.0, WHITE.c());
        done(resp, SEQ_LENGTH, "Change sequence length", true);
        let beat = q_at(270.0, 10.0, 163.0, 12.0);
        let resp = ui.interact(beat, ui.id().with("seq_beat"), Sense::hover());
        p.rect_filled(Rect::from_min_size(beat.min + vec2(0.0, 3.0), vec2(163.0, 6.0)), 0.0, gy(0x000000));
        let marks = s.bars as usize * 4;
        for k in 0..=marks {
            let strong = if s.bars == 1 { k % 2 == 0 } else { k % 4 == 0 };
            let x = beat.min.x + 1.0 + 160.0 * k as f32 / marks as f32;
            p.rect_filled(Rect::from_min_size(pos2(x, beat.min.y + 4.0), vec2(1.0, 4.0)), 0.0, if strong { gy(0x808080) } else { gy(0x404040) });
        }
        let mk = Rect::from_min_size(pos2(beat.min.x + s.position * (163.0 - 8.0), beat.min.y), vec2(8.0, 12.0));
        p.rect_filled(mk, 1.5, gy(0x000000));
        p.rect_filled(mk.shrink2(vec2(2.0, 1.5)), 0.0, if s.recording && s.playing { hex(0xFE0000) } else { WHITE.c() });
        done(resp, 0, "Beat Counter:\nIndicates sequence length and beats.\nDuring recording or playback of a sequence, a marker that indicates playback position is moving.", false);
        for (mode, x, w, label, id, hint) in [(1u8, 445.0f32, 43.0, "MUTE", SEQ_MUTE, "Sequence Mute mode:\nMute Sampler sequence per Sampler Slot"), (2, 488.0, 46.0, "ERASE", SEQ_ERASE, "Sequence Erase mode:\nErase Sampler sequence per Sampler Slot")] {
            let resp = crate::c_react::at(ui, q_at(x, 5.0, w, 20.0), ui.id().with(id), Sense::click());
            let col = if !s.playing { gy(0x484848) } else if s.mode == mode { BLUE.c() } else { hl(&resp, gy(0x8C8C8C), WHITE.c()) };
            p.write(q_at(x, 5.0, 46.0, 20.0).center(), Align2::CENTER_CENTER, label, caps(10.5), col);
            done(resp, id, hint, true);
        }
        let mr = q_at(545.0, 4.0, 19.0, 18.0);
        let resp = crate::c_react::at(ui, mr, ui.id().with("seq_metro"), Sense::click());
        p.rect_filled(Rect::from_min_size(mr.min + vec2(0.5, 0.0), vec2(18.0, 18.0)), 2.0, if s.metronome { BLUE } else { BTN });
        let m = |x: f32, y: f32| mr.min + vec2(x, y);
        for pts in [
            vec![m(5.95, 11.0), m(13.05, 11.0), m(13.5, 14.0), m(5.5, 14.0)],
            vec![m(7.0, 4.0), m(12.0, 4.0), m(11.14, 5.0), m(7.86, 5.0)],
            vec![m(12.0, 4.0), m(13.05, 11.0), m(12.0, 11.0), m(11.14, 5.0)],
            vec![m(6.35, 8.4), m(7.17, 9.8), m(7.0, 11.0), m(5.95, 11.0)],
            vec![m(5.3, 4.5), m(6.5, 4.5), m(10.3, 11.0), m(9.0, 11.0)],
        ] {
            p.add(Shape::convex_polygon(pts, WHITE, Stroke::NONE));
        }
        p.rect_filled(Rect::from_min_size(m(8.5, 6.0), vec2(2.0, 1.0)), 0.0, WHITE);
        p.rect_filled(Rect::from_min_size(m(8.5, 8.0), vec2(2.0, 1.0)), 0.0, WHITE);
        done(resp, SEQ_METRONOME, "Metronome On/Off", true);
        let vr = q_at(570.0, 4.0, 19.0, 18.0);
        let resp = crate::c_react::at(ui, vr, ui.id().with("seq_metro_vol"), Sense::click());
        for (k, (x, y0, y1)) in [(3.0f32, 5.0f32, 13.0f32), (8.0, 3.0, 15.0), (13.0, 1.0, 17.0)].into_iter().enumerate() {
            p.rect_filled(Rect::from_min_max(vr.min + vec2(x, y0), vr.min + vec2(x + 3.0, y1)), 0.0, if k as u8 <= s.volume { BLUE.c() } else { OFF.c() });
        }
        done(resp, SEQ_VOLUME, "Metronome Volume", true);
        used
    }

    #[test]
    fn sequencer_same_as_before() {
        let aims = [10.0, 35.0, 73.0, 107.0, 155.0, 191.0, 202.0, 237.0, 350.0, 466.0, 511.0, 554.0, 580.0, 191.0].map(|x| vec2(x, 15.0));
        let some = |rng: &mut StdRng| Sequencer {
            recording: rng.gen(),
            playing: rng.gen(),
            position: rng.gen_range(0.0..1.0),
            bars: [1, 2, 4][rng.gen_range(0..3)],
            name: ["PATTERN 3", "Drums"][rng.gen_range(0..2)].into(),
            typing: rng.gen_bool(0.1),
            bright: rng.gen(),
            unsaved: rng.gen(),
            can_save: rng.gen(),
            can_delete: rng.gen_bool(0.7),
            mode: rng.gen_range(0..3),
            metronome: rng.gen(),
            volume: rng.gen_range(0..3),
            tips: true,
        };
        let mut all = Vec::new();
        for seed in 0..200 {
            all.extend(compare(seed, vec2(590.0, 30.0), &aims, some, old_sequencer, |s, ui, r| s.show(ui, r).0));
        }
        let count = |id: u32| all.iter().filter(|u| **u == id).count();
        println!("sequencer: {} pictures, {:?}", all.len(), [SEQ_RECORD, SEQ_PLAY, SEQ_SAVE, SEQ_PREVIOUS, SEQ_NEXT, SEQ_DELETE, SEQ_LENGTH, SEQ_MUTE, SEQ_ERASE, SEQ_METRONOME, SEQ_VOLUME].map(count));
        assert!([SEQ_RECORD, SEQ_PLAY, SEQ_SAVE, SEQ_PREVIOUS, SEQ_NEXT, SEQ_DELETE, SEQ_LENGTH, SEQ_MUTE, SEQ_ERASE, SEQ_METRONOME, SEQ_VOLUME].into_iter().all(|id| count(id) > 5));
    }
}
