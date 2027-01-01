//! What the tab GRID of a deck in PERFORMANCE shows in place of its pads, from the C library (c/ui/perf_grid.h). Here is
//! only what it tells, what its buttons do, and the list of phrases; the field for the BPM is that of c_strip_grid.rs.

use crate::app::App;
use crate::c_menu::Items;
use crate::c_controls::{Area, Point};
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::deck::{again_db, again_pos};
use crate::ui_browser::dropdown;
use crate::ui_perf_layouts::Dk;
use crate::ui_player2::grid_repeat;
use crate::gui::{pos2, Rect};
use crate::ui::Ui;

// The controls.
const FIRST_BAR: u32 = 1;
const GAIN: u32 = 2;
const PLAY: u32 = 3;
const CENTER: u32 = 4;
const TAP: u32 = 5;
const LEFT_FAST: u32 = 6;
const LEFT: u32 = 7;
const RIGHT: u32 = 8;
const RIGHT_FAST: u32 = 9;
const SHRINK_FAST: u32 = 10;
const SHRINK: u32 = 11;
const EXPAND: u32 = 12;
const EXPAND_FAST: u32 = 13;
const DOUBLE: u32 = 14;
const HALVE: u32 = 15;
const WHOLE: u32 = 16;
const PARTIAL: u32 = 17;
const UNDO: u32 = 18;
const REDO: u32 = 19;
const LOCK: u32 = 20;
const METRONOME: u32 = 21;
const VOLUME: u32 = 22;
const CUT: u32 = 23;
const PHRASE: u32 = 24;
const CLEAR: u32 = 25;

#[repr(C)]
struct RawGrid {
    from: Point,
    below: bool,
    loaded: bool,
    playing: bool,
    locked: bool,
    beats: bool,
    partial: bool,
    can_undo: bool,
    can_redo: bool,
    gain: f32,
    gain_rest: f32,
    metronome: bool,
    volume: u32,
    phrase: *const u8,
    phrase_length: usize,
    phrases_edited: bool,
    tips: bool,
}

#[repr(C)]
struct Use {
    clicked: u32,
    turned: bool,
    gain: f32,
}

extern "C" {
    fn perf_grid_begin(p: *mut RawPanel, r: Area, g: *const RawGrid) -> Use;
    fn perf_grid_bpm(r: Area, g: *const RawGrid) -> Area;
    fn perf_grid_show(p: *mut RawPanel, r: Area, g: *const RawGrid) -> Use;
}

/// `field` shows the BPM in its place. (In between, so that the Tab key goes from left to right.) The second value is where
/// the knob was turned to.
fn show_panel(g: &RawGrid, ui: &mut Ui, r: Rect, field: impl FnOnce(&mut Ui, Rect)) -> (u32, Option<f32>, Controls, Controls) {
    let (id, none) = (ui.id().with("perf_grid"), Pictures::default());
    // SAFETY, for all three: `g` and its text live until they return.
    let (first, a) = show_in(ui, id, r, &none, |p, r| unsafe { perf_grid_begin(p, r, g) });
    let place = unsafe { perf_grid_bpm(crate::c_controls::area(r), g) };
    field(ui, Rect::from_min_max(pos2(place.x0, place.y0), pos2(place.x1, place.y1)));
    let (rest, b) = show_in(ui, id, r, &none, |p, r| unsafe { perf_grid_show(p, r, g) });
    (if rest.clicked != 0 { rest.clicked } else { first.clicked }, first.turned.then_some(first.gain), a, b)
}

/// `r`: of the pads and the box for loops. `right`: of a deck at the right of the mixer.
pub(crate) fn show(app: &mut App, ui: &mut Ui, r: Rect, right: bool, dk: Dk) {
    let phrase = app.current_phrase();
    let name = phrase.map(|(mood, kind)| crate::phrase::label(mood, kind));
    let locked = app.deck.track.and_then(|t| app.track(t)).is_some_and(|t| t.grid_locked);
    let loaded = app.deck.track.is_some();
    let rest = again_pos(0.0);
    let grid = RawGrid {
        from: Point { x: if right { 16.0 } else { 0.0 }, y: if dk == Dk::H4 { -5.0 } else { 0.0 } },
        below: dk == Dk::V2,
        loaded,
        playing: app.playing(),
        locked,
        beats: !app.deck.grid.is_empty(),
        partial: app.deck.x.grid_start.is_some(),
        can_undo: !app.deck.grid_undo.is_empty(),
        can_redo: !app.deck.grid_redo.is_empty(),
        gain: again_pos(app.gain_db()),
        gain_rest: rest,
        metronome: app.deck.metronome,
        volume: app.prefs.metronome_vol.clamp(1, 3) as u32,
        phrase: name.map_or(std::ptr::null(), str::as_ptr),
        phrase_length: name.map_or(0, str::len),
        phrases_edited: app.deck.x.phrases_edited,
        tips: app.prefs.tooltips,
    };
    let (clicked, gain, first, controls) = show_panel(&grid, ui, r, |ui, r| crate::c_strip_grid::bpm(app, ui, r, loaded && !locked));

    if let Some(gain) = gain {
        app.set_gain_db(again_db(gain).max(-crate::player_ext::GAIN_RANGE_DB), true);
    }
    if let Some(knob) = first.get(GAIN) {
        crate::ui_feel::grab_cursor(knob);
        crate::ui_feel::knob_readout(ui, knob, knob.rect.center(), gain.unwrap_or(grid.gain), rest);
    }
    // These go on while they are held: a click is one step, and from one second on it is ten at a time. All are in
    // milliseconds.
    if loaded && !locked {
        let steps = |id: u32| controls.get(id).map_or(0, |r| grid_repeat::steps(ui, r));
        for (id, ms) in [(LEFT_FAST, -3), (LEFT, -1), (RIGHT, 1), (RIGHT_FAST, 3)] {
            let n = steps(id);
            if n != 0 {
                app.grid_shift((ms * n) as f64 / 1000.0);
            }
        }
        for (id, ms) in [(SHRINK_FAST, -3), (SHRINK, -1), (EXPAND, 1), (EXPAND_FAST, 3)] {
            let n = steps(id);
            if n != 0 {
                app.grid_interval(ms * n);
            }
        }
    }
    match clicked {
        FIRST_BAR => app.grid_set_bar_origin(),
        PLAY if loaded => app.play_pause_synced(),
        CENTER => app.grid_center(),
        TAP => app.grid_tap(),
        DOUBLE => app.grid_double_half(true),
        HALVE => app.grid_double_half(false),
        WHOLE => app.grid_adjust_from(false),
        PARTIAL => app.grid_adjust_from(true),
        UNDO => app.grid_undo(),
        REDO => app.grid_redo(),
        LOCK => {
            if let Some(id) = app.deck.track {
                if let Some(t) = app.track_mut(id) {
                    t.grid_locked = !t.grid_locked;
                }
                app.save_track(id);
            }
        }
        METRONOME => {
            app.deck.metronome = !grid.metronome;
            app.update_metronome();
        }
        VOLUME => app.set_metronome_volume(grid.volume as u8 % 3 + 1),
        CUT => app.phrase_cut(),
        CLEAR => app.phrase_clear(),
        _ => {}
    }

    if let (Some(list), Some((mood, kind))) = (controls.get(PHRASE), phrase) {
        dropdown(ui, list, "gridphkindpop", |ui| {
            for (k, name) in crate::phrase::kinds(mood) {
                if ui.item_on(crate::phrase::label(mood, kind) == *name, *name).clicked() {
                    app.phrase_set_kind(*k);
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    }
}
