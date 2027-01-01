//! GROOVE CIRCUIT of PERFORMANCE and DRUM CAPTURE, from the C library (c/ui/groove.h). Here is what they tell and do, and
//! their lists and menus. The windows, and what is dropped on the slots, are in ui_groove.rs.

#[cfg(test)]
use crate::keep::Keep as _;
use crate::app::App;
use crate::c_controls::{area, Area};
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_tip::Tips;
use crate::groove::{self, ROWS};
use crate::theme::BG;
use crate::ui_browser::dropdown;
use crate::gui::{pos2, Rect};
use crate::response::Response;
use crate::ui::Ui;

#[cfg(test)]
mod old;

const BANK: u32 = 1;
const BANK_B: u32 = 2;
const SINGLE: u32 = 3;
const MULTI: u32 = 4;
#[cfg(test)]
const GAIN: u32 = 5;
const LOAD: u32 = 6;
const SAVE: u32 = 7;
#[cfg(test)]
const EFFECT: u32 = 8;
const EFFECT_LIST: u32 = 9;
const SHORTER: u32 = 10;
const LONGER: u32 = 11;
const SLOT: u32 = 16;
const PLAY: u32 = 20;
const EJECT: u32 = 24;
const SLOT_GAIN: u32 = 28;
const SLOT_GAIN_LAST: u32 = 31;

const CAPTURE_LENGTH: u32 = 1;
const CAPTURE_DECK: u32 = 8;

#[repr(C)]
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
    ready: bool,
    playing: bool,
    waiting: bool,
    played: f32,
    level: f32,
    name: RawText,
    bpm: f32,
    beats: u32,
    wave: *const u8,
    wave_length: usize,
    gain: f32,
    shown: RawText,
}

#[repr(C)]
struct RawGroove {
    slots: [RawSlot; ROWS],
    second_bank: bool,
    multi: bool,
    gain: f32,
    rest: f32,
    effect: RawText,
    length: RawText,
    names: bool,
    capturing: bool,
    catching: bool,
    loading: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq)]
struct Used {
    /// Play and a slot of DRUM CAPTURE: as soon as the button goes down.
    clicked: u32,
    /// The knob whose value was changed, and the one that was let go.
    turned: u32,
    settled: u32,
    /// The release FX is.
    held: bool,
    /// The slot that shows its buttons, from 1.
    open: u32,
}

#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq)]
struct Capture {
    decks: u32,
    /// The deck it is on for, from 1.
    on: u32,
    beats: u32,
    tips: bool,
}

extern "C" {
    fn groove_slot_place(r: Area, slot: u32) -> Area;
    fn groove_show(p: *mut RawPanel, r: Area, g: *mut RawGroove) -> Used;
    fn drum_capture_show(p: *mut RawPanel, r: Area, d: *const Capture) -> u32;
}

/// A slot as it shows now; without a name it is empty.
#[derive(Clone, Debug, Default, PartialEq)]
struct Slot<'a> {
    ready: bool,
    playing: bool,
    waiting: bool,
    played: f32,
    level: f32,
    name: Option<&'a str>,
    bpm: f32,
    beats: u32,
    wave: Option<&'a [u8]>,
    gain: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Groove<'a> {
    slots: [Slot<'a>; ROWS],
    second_bank: bool,
    multi: bool,
    gain: f32,
    /// How far a knob is turned past a step.
    rest: f32,
    effect: &'static str,
    length: String,
    names: bool,
    capturing: bool,
    catching: bool,
    loading: bool,
    tips: bool,
}

impl Groove<'_> {
    fn show(&mut self, ui: &mut Ui, r: Rect) -> (Used, Controls) {
        let shown = self.slots.each_ref().map(|s| groove::knob_text(s.gain));
        let none = || RawText { text: std::ptr::null(), length: 0 };
        let mut raw = RawGroove {
            slots: std::array::from_fn(|i| {
                let s = &self.slots[i];
                RawSlot {
                    ready: s.ready,
                    playing: s.playing,
                    waiting: s.waiting,
                    played: s.played,
                    level: s.level,
                    name: s.name.map_or_else(none, |n| n.into()),
                    bpm: s.bpm,
                    beats: s.beats,
                    wave: s.wave.map_or(std::ptr::null(), |w| w.as_ptr()),
                    wave_length: s.wave.map_or(0, |w| w.len()),
                    gain: s.gain,
                    shown: shown[i].as_str().into(),
                }
            }),
            second_bank: self.second_bank,
            multi: self.multi,
            gain: self.gain,
            rest: self.rest,
            effect: self.effect.into(),
            length: self.length.as_str().into(),
            names: self.names,
            capturing: self.capturing,
            catching: self.catching,
            loading: self.loading,
            tips: self.tips,
        };
        let done = show_in(ui, ui.id().with("groove"), r, &Pictures::default(), |p, r| unsafe { groove_show(p, r, &mut raw) });
        (self.gain, self.rest) = (raw.gain, raw.rest);
        for (s, raw) in self.slots.iter_mut().zip(&raw.slots) {
            s.gain = raw.gain;
        }
        done
    }
}

/// Where a slot is in the panel, which is the last 53 points of a deck.
pub fn slot_place(r: Rect, slot: usize) -> Rect {
    let a = unsafe { groove_slot_place(area(r), slot as u32) };
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

/// One deck's panel.
pub fn panel(app: &mut App, ui: &mut Ui, r: Rect, deck: usize) {
    let set = &app.gc.set.decks[deck];
    let bank = set.bank.min(1) as usize;
    let kind = set.fx_type.min(2) as usize;
    let states: [groove::RowState; ROWS] = {
        let engine = groove::ENGINES[deck].lock();
        std::array::from_fn(|i| engine.as_deref().map(|e| e.row_state(i)).unwrap_or_default())
    };
    let mut now = Groove {
        slots: std::array::from_fn(|row| {
            let idx = row + ROWS * bank;
            let (info, st) = (app.groove_slot(deck, idx), &states[row]);
            Slot {
                ready: info.is_some() && app.groove_ready(deck, idx),
                playing: st.playing == Some(bank),
                waiting: st.pending == Some(bank),
                played: st.progress,
                level: app.gc.meter[deck][row],
                name: info.map(|s| s.name.as_str()),
                bpm: info.map_or(0.0, |s| s.bpm),
                beats: info.map_or(0, |s| groove::loop_beats(s.length.max(0) as usize, s.samplingrate, s.bpm)),
                wave: app.gc.wave[deck][idx].as_deref(),
                gain: info.map_or(50.0, |s| s.gain),
            }
        }),
        second_bank: bank == 1,
        multi: set.multi,
        gain: app.gc.gain[deck],
        rest: app.gc.rest[deck],
        effect: groove::RFX_NAMES[kind],
        length: groove::beat_text(set.fx_beats[kind]),
        names: app.prefs.groove.show_title,
        capturing: app.gc.capture_on.is_some(),
        catching: app.gc.drag_capture.is_some(),
        loading: app.drag.is_some(),
        tips: app.prefs.tooltips,
    };
    let (used, controls) = now.show(ui, r);
    let gains = now.slots.each_ref().map(|s| s.gain);
    (app.gc.gain[deck], app.gc.rest[deck]) = (now.gain, now.rest);
    app.groove_release_fx(deck, used.held);
    for row in 0..ROWS {
        let place = slot_place(r, row);
        app.gc.slot_rects[deck][row] = place;
        crate::ui_feel::swap_veil(ui.id().with(("feel_gcslot", row)), used.open == row as u32 + 1, place, BG.c());
    }
    let row = |id: u32| (id % ROWS as u32) as usize;
    let idx = |id: u32| row(id) + ROWS * bank;
    if (SLOT_GAIN..=SLOT_GAIN_LAST).contains(&used.turned) {
        app.groove_set_slot_gain(deck, idx(used.turned), gains[row(used.turned)]);
    }
    if (SLOT_GAIN..=SLOT_GAIN_LAST).contains(&used.settled) {
        app.groove_save();
    }
    match used.clicked {
        id @ (BANK | BANK_B) => app.groove_set_bank(deck, (id - BANK) as u8),
        id @ (SINGLE | MULTI) => app.groove_set_multi(deck, id == MULTI),
        SHORTER => app.groove_fx_beat_step(deck, -1),
        LONGER => app.groove_fx_beat_step(deck, 1),
        id @ SLOT..PLAY => {
            app.groove_capture(deck, idx(id));
        }
        id @ PLAY..EJECT => {
            app.groove_slot_play(deck, idx(id));
        }
        id @ EJECT..SLOT_GAIN => {
            app.groove_eject(deck, idx(id), false);
        }
        _ => {}
    }
    if let Some(button) = controls.get(EFFECT_LIST) {
        dropdown(ui, button, "rfxpop", |ui| {
            ui.set_min_width(110.0);
            for (i, name) in groove::RFX_NAMES.iter().enumerate() {
                if ui.item_on(i == kind, *name).clicked() {
                    app.groove_select_fx(deck, i as u8);
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    }
    // (Each menu has its own id, so that one closes only itself.)
    for id in [LOAD, SAVE] {
        if let Some(button) = controls.get(id) {
            let ui = ui.new_child(crate::gui::UiBuilder::new().max_rect(button.rect).id_salt(("gcpreset", id)));
            preset_menu(app, &ui, button, deck, id == LOAD);
        }
    }
}

/// The menus of Load and Save Drum Preset.
fn preset_menu(app: &mut App, ui: &Ui, button: &Response, deck: usize, load: bool) {
    let presets: Vec<(i64, String)> = app.gc.set.presets.iter().map(|p| (p.id, p.name.clone())).collect();
    crate::c_menu::under(ui, button, |ui| {
        ui.set_min_width(180.0);
        if load {
            ui.menu("Factory presets", |ui| {
                // (The first one comes with rekordbox itself, or from the same pack as the others.)
                let there = groove::factory_pack_there();
                if there && ui.item(groove::FACTORY_KIT).clicked() {
                    app.groove_load_factory(&[deck]);
                    ui.close_menus();
                }
                for k in std::iter::once(groove::FACTORY_KIT).filter(|_| !there).chain(groove::DOWNLOAD_KITS) {
                    let id = groove::kits::downloaded_id(&app.db.conn, k);
                    if ui.item_if(id.is_some(), k)
                        .tip_disabled("Import a local GROOVE CIRCUIT FACTORY SAMPLES PACK from File > Additional contents.")
                        .clicked()
                    {
                        if let Some(id) = id {
                            match groove::kits::list_slots(&app.db.conn, id) {
                                Ok(slots) if slots.iter().any(Option::is_some) => { app.groove_load_slots(deck, &slots); }
                                Ok(_) => app.toast_err("The samples for this preset are missing."),
                                Err(e) => app.toast_err(e.to_string()),
                            }
                        }
                        ui.close_menus();
                    }
                }
            });
            ui.menu("User presets", |ui| {
                if presets.is_empty() {
                    ui.item_if(false, "(none)");
                }
                for (id, name) in &presets {
                    if ui.item(name).clicked() {
                        app.groove_preset_load(deck, *id);
                        ui.close_menus();
                    }
                }
            });
        } else {
            if ui.item_if(presets.len() < groove::MAX_USER_PRESETS, "Save as New Preset").clicked() {
                app.gc.name_dialog = Some((None, deck, "Untitled Preset".into()));
                ui.close_menus();
            }
            for (id, name) in &presets {
                ui.menu(name, |ui| {
                    if ui.item("Overwrite").clicked() {
                        app.groove_preset_overwrite(deck, *id);
                        ui.close_menus();
                    }
                    if ui.item("Rename").clicked() {
                        app.gc.name_dialog = Some((Some(*id), deck, name.clone()));
                        ui.close_menus();
                    }
                    if ui.item("Delete").clicked() {
                        app.gc.confirm_delete = Some(*id);
                        ui.close_menus();
                    }
                });
            }
        }
    });
}

/// DRUM CAPTURE, over the left of the waveforms.
pub fn capture_buttons(app: &mut App, ui: &mut Ui, r: Rect) {
    let now = Capture { decks: app.deck_count().into(), on: app.gc.capture_on.map_or(0, |d| u32::from(d) + 1), beats: app.gc.capture_len, tips: app.prefs.tooltips };
    match now.show(ui, r) {
        CAPTURE_LENGTH => app.groove_capture_length_next(),
        id if id >= CAPTURE_DECK => app.groove_capture_toggle((id - CAPTURE_DECK) as u8),
        _ => {}
    }
}

impl Capture {
    fn show(&self, ui: &mut Ui, r: Rect) -> u32 {
        show_in(ui, ui.id().with("drum_capture"), r, &Pictures::default(), |p, r| unsafe { drum_capture_show(p, r, self) }).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::gui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    const NAMES: [&str; 3] = ["Kick", "Hat", "Snare 2"];
    const LEVELS: [f32; 5] = [-120.0, -45.0, -20.0, -3.0, 0.5];

    fn some_groove(rng: &mut StdRng) -> Groove<'static> {
        let wave: &'static [u8] = Box::leak((0..240).map(|_| rng.gen()).collect::<Vec<u8>>().into_boxed_slice());
        let kind = rng.gen_range(0..3);
        Groove {
            slots: std::array::from_fn(|_| {
                let there = rng.gen_bool(0.8);
                let ready = there && rng.gen_bool(0.9);
                Slot {
                    ready,
                    playing: ready && rng.gen(),
                    waiting: ready && rng.gen_bool(0.3),
                    played: rng.gen(),
                    level: LEVELS[rng.gen_range(0..5)],
                    name: there.then(|| NAMES[rng.gen_range(0..3)]),
                    bpm: if rng.gen_bool(0.1) { 0.0 } else { rng.gen_range(60.0..200.0) },
                    beats: [1, 4, 8, 16, 32, 64][rng.gen_range(0..6)],
                    wave: ready.then_some(wave),
                    gain: rng.gen_range(0..=100) as f32,
                }
            }),
            second_bank: rng.gen(),
            multi: rng.gen(),
            gain: rng.gen_range(0..=100) as f32,
            rest: 0.0,
            effect: groove::RFX_NAMES[kind],
            length: groove::beat_text(groove::RFX_BEATS[rng.gen_range(0..11)]),
            names: rng.gen_bool(0.8),
            capturing: rng.gen_bool(0.2),
            catching: rng.gen_bool(0.2),
            loading: rng.gen_bool(0.1),
            tips: false,
        }
    }

    #[test]
    fn groove_as_before() {
        let (mut clicked, mut turns, mut held, mut count) = (std::collections::BTreeSet::new(), 0, 0, 0);
        for seed in 0..160 {
            let rng = &mut StdRng::seed_from_u64(seed + 1000);
            let size = vec2([402.0, 510.0, 603.5, 760.0][rng.gen_range(0..4)], 53.0);
            let aims: Vec<Vec2> = (0..30).map(|_| vec2(rng.gen_range(0.02..0.98) * size.x, [14.0, 40.0][rng.gen_range(0..2)])).collect();
            // (The value stays the same here, so that a turn adds up in `rest`. The old one keeps it elsewhere.)
            let all = compare(seed, size, &aims, some_groove, old::groove, |s, ui, r| {
                let id = ui.id().with("rest");
                let mut now = Groove { rest: ui.kept(|d| d.get(id)).unwrap_or(0.0), ..s.clone() };
                let used = now.show(ui, r).0;
                let gains = |g: &Groove| g.gain + g.slots.iter().map(|s| s.gain).sum::<f32>();
                ui.kept(|d| d.set(id, gains(&now) - gains(s) + now.rest));
                now.rest = 0.0;
                (used, now)
            });
            count += all.len();
            for (used, _) in all {
                clicked.insert(used.clicked);
                turns += (used.turned > 0) as u32;
                held += used.held as u32;
            }
        }
        println!("{count} pictures, clicked {clicked:?}, {turns} turns, held {held}");
        assert!(clicked.len() >= 22 && turns > 20 && held > 20 && !clicked.contains(&EFFECT));
    }

    #[test]
    fn capture_as_before() {
        let some = |rng: &mut StdRng| Capture { decks: [2, 4][rng.gen_range(0..2)], on: rng.gen_range(0..5), beats: [4, 8, 16, 32][rng.gen_range(0..4)], tips: false };
        let mut clicked = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let rng = &mut StdRng::seed_from_u64(seed + 1000);
            let size = vec2(32.0, rng.gen_range(140.0..320.0));
            let aims: Vec<Vec2> = [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875].map(|y| vec2(11.0, y * size.y)).to_vec();
            clicked.extend(compare(seed, size, &aims, some, old::capture, |s, ui, r| s.show(ui, r)));
        }
        println!("clicked {clicked:?}");
        assert!(clicked.len() == 6);
    }
}
