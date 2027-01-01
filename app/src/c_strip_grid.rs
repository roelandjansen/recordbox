//! What the tab GRID shows in the strip below the player's waveform, from the C library (c/ui/strip_grid.h). Here is only
//! what it tells, what its buttons do, the field for the BPM, and the two lists.

use crate::input::Seen as _;
use crate::focus::Keys as _;
use crate::app::App;
use crate::c_button::Buttons;
use crate::c_controls::Area;
use crate::c_field::TextField;
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_strip::{MENU, QUANTIZE};
use crate::c_tip::Tips;
use crate::theme::WHITE;
use crate::ui_browser::dropdown;
use crate::ui_player2::grid_repeat;
use crate::gui::{pos2, vec2, Align, FontId, Key, Rect};
use crate::response::Response;
use crate::ui::Ui;

#[cfg(test)]
#[path = "old_grid.rs"]
mod old_grid;

// The controls.
const FIRST_BEAT: u32 = 64;
const TAP: u32 = 65;
const LEFT: u32 = 66;
const RIGHT: u32 = 67;
const EXPAND: u32 = 68;
const SHRINK: u32 = 69;
const DOUBLE: u32 = 70;
const HALVE: u32 = 71;
const WHOLE: u32 = 72;
const PARTIAL: u32 = 73;
const UNDO: u32 = 74;
const REDO: u32 = 75;
const METRONOME: u32 = 76;
const VOLUME: u32 = 77;
const LOCK: u32 = 78;
const CUT: u32 = 79;
const PHRASE: u32 = 80;
const CLEAR: u32 = 81;

#[repr(C)]
struct RawGrid {
    loaded: bool,
    locked: bool,
    partial: bool,
    can_undo: bool,
    can_redo: bool,
    metronome: bool,
    volume: u32,
    phrase: *const u8,
    phrase_length: usize,
    phrases_edited: bool,
    quantize: bool,
    tips: bool,
}

extern "C" {
    fn strip_grid_begin(p: *mut RawPanel, r: Area, g: *const RawGrid) -> u32;
    fn strip_grid_bpm(r: Area) -> Area;
    fn strip_grid_show(p: *mut RawPanel, r: Area, g: *const RawGrid) -> u32;
}

#[derive(Clone, Debug, Default)]
struct Grid {
    loaded: bool,
    locked: bool,
    /// Changes are only for the beats from here on.
    partial: bool,
    can_undo: bool,
    can_redo: bool,
    metronome: bool,
    volume: u8,
    /// The kind of the one that is played.
    phrase: Option<&'static str>,
    phrases_edited: bool,
    quantize: bool,
    tips: bool,
}

impl Grid {
    /// `field` shows the BPM in its place. (In between, so that the Tab key goes from left to right.)
    fn show(&self, ui: &mut Ui, r: Rect, field: impl FnOnce(&mut Ui, Rect)) -> (u32, Controls) {
        let raw = RawGrid {
            loaded: self.loaded,
            locked: self.locked,
            partial: self.partial,
            can_undo: self.can_undo,
            can_redo: self.can_redo,
            metronome: self.metronome,
            volume: self.volume as u32,
            phrase: self.phrase.map_or(std::ptr::null(), str::as_ptr),
            phrase_length: self.phrase.map_or(0, str::len),
            phrases_edited: self.phrases_edited,
            quantize: self.quantize,
            tips: self.tips,
        };
        let (id, none) = (crate::c_strip::panel_id(ui), Pictures::default());
        // SAFETY, for all three: `raw` and its text live until they return.
        let first = show_in(ui, id, r, &none, |p, r| unsafe { strip_grid_begin(p, r, &raw) }).0;
        let a = unsafe { strip_grid_bpm(crate::c_controls::area(r)) };
        field(ui, Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1)));
        let (rest, controls) = show_in(ui, id, r, &none, |p, r| unsafe { strip_grid_show(p, r, &raw) });
        (if rest != 0 { rest } else { first }, controls)
    }
}

fn bpm_field(ui: &mut Ui, r: Rect, text: &mut String, enabled: bool) -> Response {
    // (In a narrow deck of PERFORMANCE the field is less wide.)
    let (size, margin) = if r.width() < 46.0 { (11.5 * r.width() / 46.0, 0.0) } else { (11.5, 3.0) };
    ui.put(r.shrink2(vec2(margin, (r.height() - 18.0 * size / 11.5) / 2.0)), TextField::new(text).horizontal_align(Align::Center).frame(false).font(FontId::proportional(size)).text_color(WHITE.c()).interactive(enabled))
}

/// The tempo where the track of this deck is now (for c_perf_grid.rs too). Another one (40 to 499) can be typed, with Enter.
pub(crate) fn bpm(app: &mut App, ui: &mut Ui, r: Rect, enabled: bool) {
    if !app.deck.x.bpm_editing {
        let b = app.current_bpm();
        app.deck.bpm_text = if app.deck.track.is_some() && b > 0.0 { format!("{b:.2}") } else { String::new() };
    }
    let resp = bpm_field(ui, r, &mut app.deck.bpm_text, enabled);
    if resp.got_keys() || resp.has_keys() {
        app.deck.x.bpm_editing = true;
    }
    if resp.lost_keys() {
        app.deck.x.bpm_editing = false;
        if ui.seen(|i| i.key_pressed(Key::Enter)) {
            let t = app.deck.bpm_text.clone();
            app.grid_enter_bpm(&t);
        }
    }
    if app.prefs.tooltips {
        resp.tip("Enter a BPM value");
    }
}

/// `r`: the whole strip.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect) {
    let phrase = app.current_phrase();
    let state = Grid {
        loaded: app.deck.track.is_some(),
        locked: app.deck.track.and_then(|t| app.track(t)).is_some_and(|t| t.grid_locked),
        partial: app.deck.x.grid_start.is_some(),
        can_undo: !app.deck.grid_undo.is_empty(),
        can_redo: !app.deck.grid_redo.is_empty(),
        metronome: app.deck.metronome,
        volume: app.prefs.metronome_vol.clamp(1, 3),
        phrase: phrase.map(|(mood, kind)| crate::phrase::label(mood, kind)),
        phrases_edited: app.deck.x.phrases_edited,
        quantize: app.prefs.quantize,
        tips: app.prefs.tooltips,
    };
    let (clicked, controls) = state.show(ui, r, |ui, r| bpm(app, ui, r, state.loaded));

    // These go on while they are held: a click is one step, and from one second on it is ten at a time.
    if state.loaded && !state.locked {
        let steps = |id: u32| controls.get(id).map_or(0, |r| grid_repeat::steps(ui, r));
        for (id, way) in [(LEFT, -1.0), (RIGHT, 1.0)] {
            let n = if state.partial { 0 } else { steps(id) };
            if n != 0 {
                // With Shift a click is five milliseconds.
                let fine = ui.seen(|i| i.modifiers.shift) && n == 1;
                app.grid_shift(way * if fine { 0.005 } else { n as f64 / 1000.0 });
            }
        }
        for (id, way) in [(EXPAND, 1), (SHRINK, -1)] {
            let n = steps(id);
            if n != 0 {
                app.grid_interval(way * n);
            }
        }
    }
    match clicked {
        FIRST_BEAT => app.grid_set_downbeat(),
        TAP => app.grid_tap(),
        DOUBLE => app.grid_double_half(true),
        HALVE => app.grid_double_half(false),
        WHOLE => app.grid_adjust_from(false),
        PARTIAL => app.grid_adjust_from(true),
        UNDO => app.grid_undo(),
        REDO => app.grid_redo(),
        METRONOME => {
            app.deck.metronome = !state.metronome;
            app.update_metronome();
        }
        VOLUME => app.set_metronome_volume(state.volume % 3 + 1),
        LOCK => {
            if let Some(id) = app.deck.track {
                if let Some(t) = app.track_mut(id) {
                    t.grid_locked = !t.grid_locked;
                }
                app.save_track(id);
            }
        }
        CUT => app.phrase_cut(),
        CLEAR => app.phrase_clear(),
        QUANTIZE => {
            app.prefs.quantize = !state.quantize;
            app.save_prefs();
        }
        _ => {}
    }

    if let (Some(list), Some((mood, kind))) = (controls.get(PHRASE), phrase) {
        dropdown(ui, list, "phkindpop", |ui| {
            for (k, name) in crate::phrase::kinds(mood) {
                if ui.item_on(crate::phrase::label(mood, kind) == *name, *name).clicked() {
                    app.phrase_set_kind(*k);
                    crate::c_list::close(ui.ctx());
                }
            }
        });
    }
    if let Some(button) = controls.get(MENU) {
        dropdown(ui, button, "gridpop", |ui| {
            if ui.push("Set a beat to the current position").clicked() {
                app.grid_center();
            }
            crate::ui_player2::strip_menu_extra(app, ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    fn some(rng: &mut StdRng) -> Grid {
        let kinds: Vec<&str> = [1, 2, 3].iter().flat_map(|&m| crate::phrase::kinds(m)).map(|k| k.1).chain(["Phrase"]).collect();
        Grid {
            loaded: rng.gen_bool(0.8),
            locked: rng.gen_bool(0.3),
            partial: rng.gen_bool(0.3),
            can_undo: rng.gen(),
            can_redo: rng.gen(),
            metronome: rng.gen(),
            volume: rng.gen_range(1..4),
            phrase: rng.gen_bool(0.7).then(|| kinds[rng.gen_range(0..kinds.len())]),
            phrases_edited: rng.gen(),
            quantize: rng.gen(),
            tips: false,
        }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters, clicks, and what has the keyboard.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut in_field, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0, 0);
        // The middles of the controls that are 24 wide, and of the others, on the grid of 1220.
        let aims = [185, 232, 274, 308, 337, 371, 400, 434, 463, 497, 526, 560, 589, 617, 646, 675, 905, 980, 1055, 1222, 1259];
        for seed in 0..80 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(1200.0..1700.0));
            let r = Rect::from_min_size(pos2(80.0, 10.0), vec2(width, 48.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            let mut now = some(rng);
            let mut texts = ["128.00".to_string(), "128.00".to_string()];
            let mut time = 0.0;
            for step in 0..14 {
                // (It changes while the mouse is away.)
                let new = step % 4 == 3;
                let x = (aims[rng.gen_range(0..aims.len())] - 80) as f32 * width / 1220.0 + rng.gen_range(-12.0..12.0);
                let at = pos2(r.min.x + x, r.min.y + rng.gen_range(8.0..40.0));
                let click = |at, pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let events = match step % 4 {
                    0 => vec![vec![Event::PointerMoved(at)], vec![click(at, true), click(at, false)], vec![Event::Text("9".into())]],
                    1 => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![Event::PointerMoved(at + vec2(rng.gen_range(-40.0..40.0), 0.0))], vec![], vec![click(at, false)]],
                    2 => {
                        let tabs = rng.gen_range(1..22);
                        let mut all: Vec<_> = (0..tabs).flat_map(|_| [vec![key(Key::Tab, true)], vec![key(Key::Tab, false)]]).collect();
                        all.extend([vec![key(Key::Enter, true)], vec![key(Key::Enter, false)]]);
                        all
                    }
                    _ => vec![vec![Event::PointerGone], vec![], vec![], vec![Event::PointerMoved(at)], vec![click(at, true)], vec![click(at, false)], vec![]],
                };
                for (n, events) in events.into_iter().enumerate() {
                    time += if n == 0 { 2.0 } else { 0.05 };
                    if new && n == 1 {
                        now = some(rng);
                        time += 2.0;
                    }
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 120.0, 70.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(time),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let (mut clicked, mut typing) = (0, false);
                        let text = &mut texts[i];
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| {
                                let field = |ui: &mut Ui, r: Rect| typing = bpm_field(ui, r, text, now.loaded).has_keys();
                                clicked = if i == 0 { old_grid::grid_strip(ui, r, &now, field) } else { now.show(ui, r, field).0 };
                            });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        ((clicked, typing), flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, width {width}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    assert_eq!(texts[0], texts[1], "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0 .0 != 0 {
                        *clicks.entry(a.0 .0).or_insert(0) += 1;
                    }
                    in_field += a.0 .1 as usize;
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, in the field {in_field}, {triangles} triangles, {letters} letters");
        // Everything that can be clicked was.
        assert!((FIRST_BEAT..=CLEAR).chain([QUANTIZE, MENU]).all(|n| clicks.contains_key(&n)) && in_field > 20);
    }
}
