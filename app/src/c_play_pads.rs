//! The pads of a deck in PERFORMANCE that play something, from the C library (c/ui/perf_play.h): PAD FX, SAMPLER and SEQ. CALL.
//! Here is only what they tell and what they do.

use crate::input::Seen as _;
use crate::keep::Keep as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_field::TextField;
use crate::c_label::Labels;
use crate::c_menu::RightMenu;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::sampler::SAMPLER;
use crate::ui_padfx::{self, NAMES};
use crate::ui_perf_layouts::Dk;
use crate::gui::{Color32, Id, Rect};
use crate::ui::Ui;

const PADS: usize = 8;

// The controls.
const BANK: u32 = 1;
const EDIT: u32 = 3;
const PAGE: u32 = 4;
const PAD: u32 = 16;
const PAD_LAST: u32 = PAD + PADS as u32 - 1;
const DELETE: u32 = 32;
const DELETE_LAST: u32 = DELETE + PADS as u32 - 1;

/// How the eight pads are placed.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// Two columns of four.
    List,
    /// The same, as four decks need.
    Low,
    /// One column.
    Column,
}

impl Form {
    pub(crate) fn of(dk: Dk) -> Self {
        match dk {
            Dk::V2 => Form::Column,
            Dk::H4 | Dk::V4 => Form::Low,
            _ => Form::List,
        }
    }
}

#[repr(C)]
struct RawText {
    text: *const u8,
    length: usize,
}

impl RawText {
    fn of(s: Option<&str>) -> Self {
        RawText { text: s.map_or(std::ptr::null(), |s| s.as_ptr()), length: s.map_or(0, |s| s.len()) }
    }
}

#[repr(C)]
struct RawEffect {
    name: RawText,
    value: RawText,
    tip: RawText,
    color: Color32,
    release: bool,
    lit: bool,
}

#[repr(C)]
#[derive(Clone, Debug)]
struct Row {
    bank: u32,
    /// The second page shows, pads 9 to 16.
    second: bool,
    editing: bool,
}

#[repr(C)]
struct RawSample {
    name: RawText,
    color: Color32,
    off: bool,
}

#[repr(C)]
struct RawSequence {
    name: RawText,
    bars: u32,
    saved: bool,
    lit: bool,
}

extern "C" {
    fn fx_pads_show(p: *mut RawPanel, r: Area, form: Form, pads: *const RawEffect) -> u32;
    fn fx_row_show(p: *mut RawPanel, r: Area, right: bool, f: *const Row) -> u32;
    fn sampler_pads_show(p: *mut RawPanel, r: Area, form: Form, first: u32, pads: *const RawSample) -> u32;
    fn sequence_pads_show(p: *mut RawPanel, r: Area, form: Form, pads: *const RawSequence) -> u32;
}

#[derive(Clone, Debug)]
struct Effect {
    name: &'static str,
    value: String,
    tip: String,
    color: Color32,
    /// It is a release effect.
    release: bool,
    lit: bool,
}

#[derive(Clone, Debug)]
struct Sample {
    /// None: the pad is empty.
    name: Option<String>,
    color: Color32,
    /// There is no such pad.
    off: bool,
}

#[derive(Clone, Debug)]
struct Sequence {
    name: String,
    bars: u32,
    /// It can be deleted.
    saved: bool,
    lit: bool,
}

/// Returns the pad that was pressed, from 0.
fn effects(ui: &Ui, r: Rect, form: Form, pads: &[Effect; PADS]) -> (Option<usize>, Controls) {
    let raw = pads.each_ref().map(|e| RawEffect { name: RawText::of(Some(e.name)), value: RawText::of(Some(&e.value)), tip: RawText::of(Some(&e.tip)), color: e.color, release: e.release, lit: e.lit });
    // SAFETY: `raw` and its texts live until it returns.
    let (used, controls) = show_in(ui, ui.id().with("fx_pads"), r, &Pictures::default(), |p, r| unsafe { fx_pads_show(p, r, form, raw.as_ptr()) });
    (used.checked_sub(PAD).map(|n| n as usize), controls)
}

/// Returns the button that was clicked, or 0.
fn row(ui: &Ui, r: Rect, right: bool, state: &Row) -> (u32, Controls) {
    // SAFETY: `state` lives until it returns.
    show_in(ui, ui.id().with("fx_row"), r, &Pictures::default(), |p, r| unsafe { fx_row_show(p, r, right, state) })
}

/// The number of the first pad is `first`. Returns the pad that was pressed, from 0.
fn samples(ui: &Ui, r: Rect, form: Form, first: usize, pads: &[Sample; PADS]) -> Option<usize> {
    let raw = pads.each_ref().map(|s| RawSample { name: RawText::of(s.name.as_deref()), color: s.color, off: s.off });
    // SAFETY: `raw` and its texts live until it returns.
    let used = show_in(ui, ui.id().with("sampler_pads"), r, &Pictures::default(), |p, r| unsafe { sampler_pads_show(p, r, form, first as u32, raw.as_ptr()) }).0;
    used.checked_sub(PAD).map(|n| n as usize)
}

/// Returns the control that was used, or 0.
fn sequences(ui: &Ui, r: Rect, form: Form, pads: &[Sequence; PADS]) -> (u32, Controls) {
    let raw = pads.each_ref().map(|s| RawSequence { name: RawText::of(Some(&s.name)), bars: s.bars, saved: s.saved, lit: s.lit });
    // SAFETY: `raw` and its texts live until it returns.
    show_in(ui, ui.id().with("sequence_pads"), r, &Pictures::default(), |p, r| unsafe { sequence_pads_show(p, r, form, raw.as_ptr()) })
}

/// The pad that the mouse holds, once it lets go. `held` is where its number is kept.
fn let_go(ui: &Ui, held: Id) -> Option<usize> {
    if ui.seen(|i| i.pointer.any_released()) {
        ui.kept(|d| d.take(held))
    } else {
        None
    }
}

/// PAD FX: eight of the sixteen pads of a bank. (The second page is the Shift page of a controller.) `below`: the place for
/// the buttons, 126 wide.
pub(crate) fn pad_fx(app: &mut App, ui: &mut Ui, r: Rect, below: Rect, n: u8, form: Form) {
    let deck = (n as usize).min(3);
    app.px.fxx.pad.made[deck] = true;
    let bank = app.prefs.fx.padfx.bank[deck].min(1) as usize;
    let page = app.deck.x.pad_page.min(1) as usize;
    let first = bank * 16 + page * 8;
    let editing = app.px.fxx.pad.decks[deck].edit;
    let held = Id::new(("padfx_held", n));

    let pads = std::array::from_fn(|i| {
        let pad = (first + i) as u8;
        let mut info = app.prefs.fx.padfx.pad(deck, pad as usize);
        // (A shifted beat shows while the pad is held.)
        if let Some(s) = app.px.fxx.pad.decks[deck].shift.iter().find(|s| s.0 == pad) {
            (info.num, info.den) = (s.1, s.2);
        }
        Effect {
            name: NAMES[info.fx.min(40) as usize],
            value: ui_padfx::params_of(info.fx)[0].map_or(String::new(), |q| info.text(q)),
            tip: if editing { String::new() } else { ui_padfx::pad_tip(&info) },
            color: ui_padfx::pad_fx_color(&app.prefs.rb.pad_fx_colors, info.fx),
            release: ui_padfx::group(info.fx) == 3,
            lit: app.px.fxx.pad.decks[deck].lit(pad),
        }
    });
    let (pressed, controls) = effects(ui, r, form, &pads);
    for i in 0..PADS {
        let Some(control) = controls.get(PAD + i as u32) else { continue };
        app.px.fxx.pad.rects[deck][i] = control.rect;
        if editing {
            crate::ui_browser::dropdown(ui, control, &format!("padfxedit{n}{i}"), |ui| ui_padfx::edit_menu(app, ui, deck, (first + i) as u8));
        }
    }
    if let Some(i) = pressed.filter(|_| !editing) {
        ui_padfx::pad_down(app, deck, (first + i) as u8);
        ui.kept(|d| d.set(held, first + i));
    }
    if let Some(pad) = let_go(ui, held) {
        ui_padfx::pad_up(app, deck, pad as u8);
    }

    let (clicked, controls) = row(ui, below, n % 2 == 1, &Row { bank: bank as u32, second: page == 1, editing });
    for id in BANK..=PAGE {
        if let Some(control) = controls.get(id) {
            app.px.fxx.pad.rects[deck][PADS + (id - BANK) as usize] = control.rect;
        }
    }
    match clicked {
        BANK..EDIT if clicked - BANK != bank as u32 => {
            ui_padfx::stop_deck(app, deck);
            app.prefs.fx.padfx.bank[deck] = (clicked - BANK) as u8;
            app.save_prefs();
        }
        EDIT => {
            ui_padfx::stop_deck(app, deck);
            app.px.fxx.pad.decks[deck].edit = !editing;
        }
        PAGE => app.deck.x.pad_page = 1 - page as u8,
        _ => {}
    }
}

/// SAMPLER: the pads play the slots of the sampler's bank, 1 to 8 or 9 to 16. They follow MUTE and ERASE of the sequencer,
/// Shift stops, and an empty pad that is pressed while this deck loops captures the loop.
pub(crate) fn sampler(app: &mut App, ui: &Ui, r: Rect, n: u8, form: Form) {
    let bank = app.prefs.sampler.bank.min(3) as usize;
    let first = PADS * app.deck.x.pad_page.min(1) as usize;
    let there = app.sampler_pads();
    let held = Id::new(("smppad_held", n));
    let pads = std::array::from_fn(|i| {
        let slot = first + i;
        let at = bank * 16 + slot;
        let off = slot >= there;
        let name = app.prefs.sampler.slots.get(at).and_then(|s| s.as_ref()).map(|s| s.name.clone()).filter(|_| !off);
        let ready = name.is_some() && app.px.sampler.ready(at);
        let playing = ready && SAMPLER.lock().as_ref().is_some_and(|e| e.slot_state(slot, bank).0);
        let code = app.sampler_color_code(at);
        let color = if playing { crate::theme::hex(crate::sampler_ext::PAD_COLORS[code as usize]) } else { crate::sampler_ext::pad_color(code) };
        Sample { name, color: if app.px.sampler.is_muted(at) || !ready { color.gamma_multiply(0.45) } else { color }, off }
    });
    if let Some(slot) = samples(ui, r, form, first + 1, &pads).map(|i| first + i) {
        app.sampler_deck_pad_down(n, slot, ui.seen(|i| i.modifiers.shift));
        ui.kept(|d| d.set(held, slot));
    }
    if let Some(slot) = let_go(ui, held) {
        app.sampler_pad_up(slot);
    }
}

/// SEQ. CALL: the eight patterns. A press starts one, with Shift it stops it, a right click is for its name, and the cross
/// clears a saved one.
pub(crate) fn sequence_call(app: &mut App, ui: &mut Ui, r: Rect, form: Form) {
    let (current, next, playing, bars) = match SAMPLER.lock().as_ref() {
        Some(e) => (e.seq.current(), e.seq.reserved(), e.seq.playing, std::array::from_fn::<u8, PADS, _>(|k| e.seq.pattern(k).bars)),
        None => (0, None, false, [1; PADS]),
    };
    // (The one that comes next blinks.)
    let blink = (ui.seen(|i| i.time) / 0.3) as i64 % 2 == 0;
    let pads = std::array::from_fn(|i| Sequence {
        name: app.prefs.sampler.seq.name(i),
        bars: bars[i] as u32,
        saved: app.prefs.sampler.seq.patterns.get(i).is_some_and(|x| x.is_some()),
        lit: (playing && current == i && next.is_none()) || (next == Some(i) && blink),
    });
    let (used, controls) = sequences(ui, r, form, &pads);
    match used {
        PAD..=PAD_LAST => app.sampler_seq_call((used - PAD) as usize, ui.seen(|i| i.modifiers.shift)),
        DELETE..=DELETE_LAST => app.sampler_seq_delete((used - DELETE) as usize),
        _ => {}
    }
    for i in 0..PADS {
        let Some(control) = controls.get(PAD + i as u32) else { continue };
        // (As it is typed, with its spaces, while the menu is open.)
        let typed = Id::new(("sequence_name", i));
        control.right_menu(|ui| {
            let mut name = ui.kept(|d| d.get::<String>(typed)).unwrap_or_else(|| app.prefs.sampler.seq.name(i));
            ui.put_text("Name");
            if ui.add(TextField::new(&mut name).char_limit(32).desired_width(140.0)).changed() {
                let names = &mut app.prefs.sampler.seq.names;
                names.resize(PADS, String::new());
                names[i] = if name.trim() == format!("PATTERN {}", i + 1) { String::new() } else { name.trim().to_string() };
                app.save_prefs();
                ui.kept(|d| d.set(typed, name));
            }
        });
        if !control.right_menu_open() {
            ui.kept(|d| d.take::<String>(typed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if};
    use crate::ui_player::{lighten, press_fired};
    use crate::gui::{pos2, vec2, Align2, Stroke, Vec2};
    use crate::gui::{FontId, Sense};
    use rand::rngs::StdRng;
    use rand::Rng;

    const FORMS: [(Form, Vec2); 3] = [(Form::List, vec2(359.0, 87.0)), (Form::Low, vec2(334.0, 77.0)), (Form::Column, vec2(269.0, 160.0))];

    /// Where pad `i` was. (In one column they were 19 high, so that the last one was under the button for the modes.)
    fn place(r: Rect, form: Form, i: usize) -> Rect {
        let (col, row) = if form == Form::Column { (0, i) } else { (i / 4, i % 4) };
        let h = [19.0, 16.0, 18.0][form as usize];
        let w = if form == Form::Column { r.width() } else { ((r.width() - 2.0) / 2.0).floor() };
        Rect::from_min_size(r.min + vec2(col as f32 * (w + 2.0), row as f32 * (h + 2.0)), vec2(w, h))
    }

    fn aims(size: Vec2, form: Form) -> Vec<Vec2> {
        (0..PADS).flat_map(|i| [0.3, 0.92].map(|x| place(Rect::from_min_size(crate::gui::Pos2::ZERO, size), form, i).lerp_inside(vec2(x, 0.5)).to_vec2())).collect()
    }

    fn dark(resp: &crate::response::Response) -> Color32 {
        hl(resp, gy(0x161616), gy(0x1E1E1E))
    }

    /// The pads for PAD FX as they were drawn before.
    fn old_effects(pads: &[Effect; PADS], ui: &mut Ui, r: Rect, form: Form) -> Option<usize> {
        let mut used = None;
        let p = ui.painter().clone();
        for (i, e) in pads.iter().enumerate() {
            let pr = place(r, form, i);
            let resp = crate::c_react::at(ui, pr, ui.id().with(("padfx", i)), Sense::click_and_drag());
            p.rect_filled(pr, 0.0, if e.lit { gy(0x2C2C2C) } else { dark(&resp) });
            if e.lit {
                p.rect_stroke(pr, 0.0, Stroke::new(1.0_f32, BLUE), egui::StrokeKind::Inside);
            }
            p.rect_filled(Rect::from_min_size(pos2(pr.min.x + 6.0, (pr.center().y - 4.0).round()), vec2(8.0, 8.0)), 0.0, if e.lit { lighten(e.color) } else { e.color });
            let text = gy(0xF4F4F4);
            let mut x = pr.min.x + 20.0;
            if e.release {
                let b = Rect::from_min_size(pos2(x, (pr.center().y - 5.5).round()), vec2(11.0, 11.0));
                p.rect_filled(b, 0.0, text);
                p.write(b.center(), Align2::CENTER_CENTER, "R", bold(8.5), gy(0x161616));
                x += 14.0;
            }
            p.with_clip_rect(pr).write(pos2(x, pr.center().y), Align2::LEFT_CENTER, e.name, FontId::proportional(10.5), text);
            p.write(pos2(pr.max.x - 6.0, pr.center().y), Align2::RIGHT_CENTER, &e.value, FontId::proportional(10.5), if e.lit { hex(0x3C8CFF) } else { text });
            if press_fired(ui, &resp) {
                used = Some(i);
            }
            let _ = resp.tip(&e.tip);
        }
        used
    }

    /// The row below them. (Its buttons were dark in the light appearance too.)
    fn old_row(s: &Row, ui: &mut Ui, strip: Rect, right: bool) -> u32 {
        let mut used = 0;
        let p = ui.painter().clone();
        let mut x = if right { strip.max.x } else { strip.min.x };
        let mut cell = |w: f32| {
            let r = Rect::from_min_size(pos2(if right { x - w } else { x }, strip.min.y), vec2(w, strip.height()));
            x += if right { -(w + 2.0) } else { w + 2.0 };
            r
        };
        for (id, w, on, tip) in [(BANK, 30.0, s.bank == 0, "PAD FX1"), (BANK + 1, 30.0, s.bank == 1, "PAD FX2"), (EDIT, 20.0, s.editing, "Edit the PAD FX pads"), (PAGE, 40.0, false, "Page")] {
            let r = cell(w);
            let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
            p.rect_filled(r, 2.0, if on { BLUE.c() } else { hl(&resp, BG2.c(), lighten(BTN.c())) });
            let c = r.center();
            if id == EDIT {
                p.circle_stroke(c, 3.2, Stroke::new(1.6_f32, WHITE));
                for k in 0..6 {
                    let a = k as f32 * std::f32::consts::TAU / 6.0;
                    p.line_segment([c + vec2(a.cos(), a.sin()) * 4.0, c + vec2(a.cos(), a.sin()) * 5.6], Stroke::new(1.6_f32, WHITE));
                }
            } else if id == PAGE {
                p.write(c, Align2::CENTER_CENTER, if s.second { "9 - 16" } else { "1 - 8" }, FontId::proportional(9.0), DIM2.c());
            } else {
                p.write(c, Align2::CENTER_CENTER, format!("{id}"), bold(9.5), WHITE.c());
            }
            if resp.tip(tip).clicked() {
                used = id;
            }
        }
        used
    }

    /// The pads for SAMPLER as they were drawn before.
    fn old_samples(pads: &[Sample; PADS], ui: &mut Ui, r: Rect, form: Form, first: usize) -> Option<usize> {
        let mut used = None;
        let p = ui.painter().clone();
        for (i, s) in pads.iter().enumerate() {
            let pr = place(r, form, i);
            let resp = crate::c_react::at(ui, pr, ui.id().with(("smppad", i)), Sense::click_and_drag());
            let at = pos2(pr.min.x + 9.0, pr.center().y);
            if let Some(name) = &s.name {
                p.rect_filled(pr, 0.0, hl(&resp, s.color, lighten(s.color)));
                p.write(at, Align2::LEFT_CENTER, format!("{}", first + i), bold(10.5), gy(0xF4F4F4));
                p.with_clip_rect(pr).write(pos2(pr.min.x + 26.0, pr.center().y), Align2::LEFT_CENTER, name, FontId::proportional(10.5), gy(0xF4F4F4));
            } else {
                p.rect_filled(pr, 0.0, hl_if(&resp, !s.off, gy(0x161616), gy(0x1E1E1E)));
                p.write(at, Align2::LEFT_CENTER, format!("{}", first + i), FontId::proportional(10.5), if s.off { gy(0x3C3C3C) } else { gy(0x8C8C8C) });
            }
            if press_fired(ui, &resp) && !s.off {
                used = Some(i);
            }
        }
        used
    }

    /// The pads for SEQ. CALL as they were drawn before.
    fn old_sequences(pads: &[Sequence; PADS], ui: &mut Ui, r: Rect, form: Form) -> u32 {
        let mut used = 0;
        let p = ui.painter().clone();
        for (i, s) in pads.iter().enumerate() {
            let pr = place(r, form, i);
            let resp = crate::c_react::at(ui, pr, ui.id().with(("seqpad", i)), Sense::click());
            p.rect_filled(pr, 0.0, if s.lit { BLUE.c() } else { dark(&resp) });
            let col = if s.saved || s.lit { gy(0xF4F4F4) } else { gy(0x8C8C8C) };
            p.write(pos2(pr.min.x + 9.0, pr.center().y), Align2::LEFT_CENTER, format!("P{}", i + 1), bold(10.5), col);
            p.write(pos2(pr.min.x + 30.0, pr.center().y), Align2::LEFT_CENTER, &s.name, FontId::proportional(10.5), col);
            p.write(pos2(pr.max.x - 20.0, pr.center().y), Align2::RIGHT_CENTER, if s.bars == 1 { "1Bar".to_string() } else { format!("{}Bars", s.bars) }, FontId::proportional(9.5), col);
            if s.saved {
                let c = pos2(pr.max.x - 9.0, pr.center().y);
                let dresp = crate::c_react::at(ui, Rect::from_center_size(c, vec2(12.0, 12.0)), ui.id().with(("seqpad_del", i)), Sense::click());
                let col = hl(&dresp, gy(0xA0A0A0), WHITE.c());
                p.line_segment([c + vec2(-3.0, -3.0), c + vec2(3.0, 3.0)], Stroke::new(1.2_f32, col));
                p.line_segment([c + vec2(-3.0, 3.0), c + vec2(3.0, -3.0)], Stroke::new(1.2_f32, col));
                if dresp.tip("Delete selected sequence").clicked() {
                    used = DELETE + i as u32;
                    continue;
                }
            }
            if press_fired(ui, &resp) && used == 0 {
                used = PAD + i as u32;
            }
        }
        used
    }

    #[test]
    fn effects_as_before() {
        for (form, size) in FORMS {
            let mut presses = 0;
            for seed in 0..30 {
                let some = |rng: &mut StdRng| -> [Effect; PADS] {
                    std::array::from_fn(|_| {
                        let fx = rng.gen_range(0..41);
                        Effect { name: NAMES[fx as usize], value: ["1/2", "16/1", "-100", ""][rng.gen_range(0..4)].into(), tip: "ECHO\nBEAT: 1/2".into(), color: ui_padfx::pad_fx_color(&Default::default(), fx), release: ui_padfx::group(fx) == 3, lit: rng.gen_bool(0.3) }
                    })
                };
                presses += compare(seed, size, &aims(size, form), some, |s, ui, r| old_effects(s, ui, r, form), |s, ui, r| effects(ui, r, form, s).0).iter().flatten().count();
            }
            println!("{form:?}: {presses} pressed");
            assert!(presses > 20);
        }
    }

    #[test]
    fn row_as_before() {
        let mut used = [0; 5];
        for seed in 0..60 {
            let right = seed % 2 == 0;
            let aims = [15.0, 47.0, 74.0, 106.0].map(|x| vec2(if right { 126.0 - x } else { x }, 8.0));
            for n in compare(seed, vec2(126.0, 17.0), &aims, |rng| Row { bank: rng.gen_range(0..2), second: rng.gen(), editing: rng.gen() }, |s, ui, r| old_row(s, ui, r, right), |s, ui, r| row(ui, r, right, s).0) {
                used[n as usize] += 1;
            }
        }
        println!("{used:?}");
        assert!(used.iter().all(|n| *n > 10));
    }

    #[test]
    fn samples_as_before() {
        for (form, size) in FORMS {
            let mut presses = 0;
            for seed in 0..30 {
                let first = if seed % 2 == 0 { 1 } else { 9 };
                let some = |rng: &mut StdRng| -> [Sample; PADS] {
                    std::array::from_fn(|_| {
                        let color = crate::sampler_ext::pad_color(rng.gen_range(0..64));
                        let name = rng.gen_bool(0.6).then(|| ["Horn", "Kick 2"][rng.gen_range(0..2)].into());
                        Sample { off: name.is_none() && rng.gen_bool(0.3), name, color: if rng.gen_bool(0.3) { color.gamma_multiply(0.45) } else { color } }
                    })
                };
                presses += compare(seed, size, &aims(size, form), some, |s, ui, r| old_samples(s, ui, r, form, first), |s, ui, r| samples(ui, r, form, first, s)).iter().flatten().count();
            }
            println!("{form:?}: {presses} pressed");
            assert!(presses > 20);
        }
    }

    #[test]
    fn sequences_as_before() {
        for (form, size) in FORMS {
            let (mut presses, mut deletes) = (0, 0);
            for seed in 0..40 {
                let some = |rng: &mut StdRng| -> [Sequence; PADS] { std::array::from_fn(|i| Sequence { name: ["Beat".into(), format!("PATTERN {}", i + 1)][rng.gen_range(0..2)].clone(), bars: [1, 2, 4][rng.gen_range(0..3)], saved: rng.gen(), lit: rng.gen_bool(0.2) }) };
                for n in compare(seed, size, &aims(size, form), some, |s, ui, r| old_sequences(s, ui, r, form), |s, ui, r| sequences(ui, r, form, s).0) {
                    presses += (PAD..DELETE).contains(&n) as usize;
                    deletes += (n >= DELETE) as usize;
                }
            }
            println!("{form:?}: {presses} pressed, {deletes} deleted");
            assert!(presses > 20 && deletes > 5);
        }
    }
}
