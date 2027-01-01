//! The row of buttons of each deck when EXPORT has two of them, from the C library (c/ui/deck_row.h). Here is only what it
//! tells, what its buttons do, and the field for the tempo.

use crate::wake::Again as _;
use crate::input::Seen as _;
use crate::focus::Keys as _;
use crate::keep::Keep as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_field::TextField;
use crate::c_loops::{Loops, RawLoops};
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::theme::WHITE;
use crate::ui_player2::grid_repeat;
use crate::gui::{pos2, vec2, FontId, Rect};
use crate::ui::Ui;

// The controls.
const GRID_LEFT: u32 = 1;
const GRID_HERE: u32 = 2;
const GRID_RIGHT: u32 = 3;
const MEMORY: u32 = 4;
const AUTO: u32 = 5;
const MANUAL: u32 = 6;
const LOOPS: u32 = 7;
const SLOWER: u32 = 14;
const TEMPO: u32 = 15;
const FASTER: u32 = 16;
const BEND_DOWN: u32 = 17;
const BEND_UP: u32 = 18;
const MASTER_TEMPO: u32 = 19;
const RESET: u32 = 20;
const QUANTIZE: u32 = 21;

#[repr(C)]
struct RawDeckRow {
    loaded: bool,
    loops: RawLoops,
    bpm: f64,
    follows: bool,
    typing: bool,
    master_tempo: bool,
    quantize: bool,
    tips: bool,
}

extern "C" {
    fn deck_row_show(p: *mut RawPanel, r: Area, d: *const RawDeckRow) -> u32;
    fn deck_row_field(r: Area) -> Area;
}

#[derive(Clone, Debug)]
struct DeckRow {
    loaded: bool,
    loops: Loops,
    /// As it is played; 0: not known.
    bpm: f64,
    /// The other deck sets the tempo.
    follows: bool,
    /// The field for the tempo is there.
    typing: bool,
    master_tempo: bool,
    quantize: bool,
    tips: bool,
}

impl DeckRow {
    /// Returns the control that was clicked, and all of them.
    fn show(&self, ui: &Ui, r: Rect) -> (u32, Controls) {
        let raw = RawDeckRow {
            loaded: self.loaded,
            loops: self.loops.raw(),
            bpm: self.bpm,
            follows: self.follows,
            typing: self.typing,
            master_tempo: self.master_tempo,
            quantize: self.quantize,
            tips: self.tips,
        };
        // SAFETY: `raw` and its text live until it returns.
        show_in(ui, ui.id().with("deck_row"), r, &Pictures::default(), |p, r| unsafe { deck_row_show(p, r, &raw) })
    }
}

pub fn show(app: &mut App, ui: &mut Ui, r: Rect) {
    let state = DeckRow {
        loaded: app.deck.track.is_some(),
        loops: Loops::of(app, ui),
        bpm: app.effective_bpm(),
        follows: app.sync_follower(),
        typing: app.deck.x.tempo_editing,
        master_tempo: app.deck.x.master_tempo,
        quantize: app.prefs.quantize,
        tips: app.prefs.tooltips,
    };
    let (clicked, controls) = state.show(ui, r);
    // What goes on while a button is held.
    if state.loaded {
        for (id, way) in [(GRID_LEFT, -1.0), (GRID_RIGHT, 1.0)] {
            let steps = controls.get(id).map_or(0, |b| grid_repeat::steps(ui, b));
            if steps != 0 {
                let fine = steps == 1 && ui.seen(|i| i.modifiers.shift);
                app.grid_shift(way * if fine { 0.005 } else { steps as f64 / 1000.0 });
            }
        }
    }
    for (id, way) in [(SLOWER, -1), (FASTER, 1)] {
        if controls.get(id).is_some_and(|b| click_or_repeat(ui, b)) && state.loaded {
            app.tempo_step(way);
        }
    }
    let held = |id| controls.get(id).is_some_and(|b| b.is_pointer_button_down_on());
    let bend = if held(BEND_DOWN) { -1 } else { held(BEND_UP) as i32 };
    app.pitch_bend(if state.loaded { bend } else { 0 });
    if bend != 0 {
        ui.ctx().again();
    }

    match clicked {
        GRID_HERE => app.grid_center(),
        MEMORY => app.memory_set(),
        AUTO => app.prefs.loop_auto = true,
        MANUAL => app.prefs.loop_auto = false,
        MASTER_TEMPO => app.toggle_master_tempo(),
        RESET => app.tempo_reset(),
        QUANTIZE => {
            app.prefs.quantize = !state.quantize;
            app.save_prefs();
        }
        TEMPO if state.loaded && state.bpm > 0.0 => {
            if state.follows {
                app.toast_err("Invalid operation. In Sync mode, Tempo Slider is only available for Master Deck.");
            } else {
                app.deck.x.tempo_editing = true;
                app.deck.x.tempo_text = format!("{:.2}", state.bpm);
                ui.ctx().again();
            }
        }
        _ => {}
    }
    state.loops.done(app, ui, &controls, clicked, LOOPS);
    if state.typing {
        type_tempo(app, ui, r);
    }
}

fn type_tempo(app: &mut App, ui: &mut Ui, r: Rect) {
    // SAFETY: it only computes.
    let field = unsafe { deck_row_field(Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }) };
    let field = Rect::from_min_max(pos2(field.x0, field.y0), pos2(field.x1, field.y1)).shrink2(vec2(4.0, 0.0));
    let mut text = std::mem::take(&mut app.deck.x.tempo_text);
    let resp = ui.put(field, TextField::new(&mut text).horizontal_align(crate::gui::Align::Center).select_all().frame(false).font(FontId::proportional(11.5)).text_color(WHITE.c()));
    // Whether the field just gave up focus must be read before focus is asked for again.
    if resp.lost_keys() {
        app.deck.x.tempo_editing = false;
        if ui.seen(|i| i.key_pressed(crate::gui::Key::Enter)) {
            app.tempo_enter_bpm(&text);
        }
    } else if !resp.has_keys() {
        resp.ask_keys();
    }
    app.deck.x.tempo_text = text;
}

/// True on a click, and again every 50 ms once the button has been held for 0.4 s.
pub(crate) fn click_or_repeat(ui: &Ui, resp: &crate::response::Response) -> bool {
    if resp.clicked() {
        return true;
    }
    if resp.is_pointer_button_down_on() {
        ui.ctx().again();
        let key = resp.id.with("repeat");
        let now = ui.seen(|i| i.time);
        let held = ui.seen(|i| i.pointer.press_start_time()).map(|s| now - s).unwrap_or(0.0);
        if held > 0.4 {
            let last = ui.ctx().kept(|d| d.get::<f64>(key)).unwrap_or(0.0);
            if now - last >= 0.05 {
                ui.ctx().kept(|d| d.set(key, now));
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_strip::tests::some_loops;
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{button, lighten, seg_button};
    use crate::gui::old::Painter;
    use crate::gui::{Align2, Color32, Pos2};
    use crate::gui::Sense;
    use crate::gui::{Event, Key, Modifiers, PointerButton, RawInput, ViewportInfo};
    use crate::context::Context;
    use crate::response::Response;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};
    use std::cell::Cell;

    // As it was drawn before; but the two ends of a loop and the way back were wider than their buttons.

    fn row_button(ui: &mut Ui, r: Rect, id: &str, label: &str, lit: bool, enabled: bool) -> crate::response::Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        let fill = if lit { BLUE.c() } else { crate::ui_feel::face(&resp, BTN.c(), lighten(BTN.c()), BG2.c()) };
        ui.painter().rect_filled(r, 2.0, fill);
        ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(8.8), if enabled { WHITE.c() } else { OFF.c() });
        resp
    }

    fn row_icon(ui: &mut Ui, r: Rect, id: &str, draw: impl FnOnce(&Painter, Pos2, Color32, bool)) -> crate::response::Response {
        row_icon_on(ui, r, id, true, draw)
    }

    fn row_icon_on(ui: &mut Ui, r: Rect, id: &str, enabled: bool, draw: impl FnOnce(&Painter, Pos2, Color32, bool)) -> crate::response::Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        let fill = if !enabled { gy(0x212121) } else { crate::ui_feel::face(&resp, BTN.c(), lighten(BTN.c()), BG2.c()) };
        ui.painter().rect_filled(r, 2.0, fill);
        draw(ui.painter(), r.center(), WHITE.c(), resp.is_pointer_button_down_on());
        resp
    }

    fn old(d: &DeckRow, ui: &mut Ui, s: Rect) -> u32 {
        let done = Cell::new(0);
        let click = |r: Response, id: u32| {
            if r.clicked() {
                done.set(id);
            }
        };
        let p = ui.painter().clone();
        let (loaded, l) = (d.loaded, &d.loops);
        p.rect_filled(s, 0.0, BG2);
        let cy = s.min.y + 13.5;
        let b = |x: f32, w: f32| Rect::from_min_size(pos2(s.min.x + x, cy - 9.5), vec2(w, 18.0));
        let br = |x: f32, w: f32| Rect::from_min_size(pos2(s.max.x - x, cy - 9.5), vec2(w, 18.0));
        let ink = if loaded { WHITE.c() } else { gy(0x404040) };
        click(row_icon_on(ui, b(5.0, 40.0), "g2l", loaded, |p, c, _, _| crate::icons_player::grid2_move(p, c, -1.0, ink)), GRID_LEFT);
        click(row_icon_on(ui, b(49.0, 30.0), "g2c", loaded, |p, c, _, _| crate::icons_player::grid2_center(p, c, ink, if loaded { BAR_RED } else { hex(0x631818) })), GRID_HERE);
        click(row_icon_on(ui, b(83.0, 40.0), "g2r", loaded, |p, c, _, _| crate::icons_player::grid2_move(p, c, 1.0, ink)), GRID_RIGHT);
        click(row_button(ui, b(147.0, 70.0), "mem", "MEMORY", false, true), MEMORY);
        click(seg_button(ui, b(241.0, 40.0), "au", "AU", l.automatic), AUTO);
        click(seg_button(ui, b(285.0, 40.0), "ma", "MA", !l.automatic), MANUAL);
        if l.automatic {
            click(row_icon(ui, b(335.0, 20.0), "lhalf", |p, c, col, _| crate::icons_player::chevron_left(p, c, 1.25, col)), LOOPS);
            let field = b(359.0, 66.0);
            let lresp = button(ui, field, "lbeat", "", if l.looping { LOOP.gamma_multiply(0.7) } else { BTN.c() }, WHITE.c(), 11.0);
            p.write(field.center() - vec2(0.0, 1.0), Align2::CENTER_CENTER, &l.beats, FontId::proportional(11.0), WHITE.c());
            click(lresp, LOOPS + 1);
            let dr = Rect::from_min_max(pos2(field.max.x - 14.0, field.min.y), field.max);
            let dresp = crate::c_react::at(ui, dr, ui.id().with("lsize"), Sense::click());
            let fa = crate::ui_feel::hover_rect(ui, dresp.id, field, true);
            if fa > 0.0 {
                crate::c_marks::arrow_down(&p, dr.center(), 0.9, crate::motion::fade(crate::ui_feel::hl(&dresp, DIM.c(), WHITE.c()), fa));
            }
            click(dresp, LOOPS + 2);
            click(row_icon(ui, b(429.0, 20.0), "ldouble", |p, c, col, _| crate::icons_player::chevron_right(p, c, 1.25, col)), LOOPS + 3);
        } else {
            let fill = |on: bool, moves: bool| match (moves, l.blink, on) {
                (true, true, _) => LOOP,
                (true, false, _) => LOOP.gamma_multiply(0.4),
                (_, _, true) => LOOP.gamma_multiply(0.7),
                _ => BTN.c(),
            };
            click(button(ui, b(335.0, 20.0), "lin", "IN", fill(l.looping || l.loop_start, l.moves == 1), WHITE.c(), 8.7), LOOPS + 4);
            click(button(ui, b(357.0, 26.0), "lout", "OUT", fill(l.looping, l.moves == 2), WHITE.c(), 8.7), LOOPS + 5);
            click(button(ui, b(385.0, 64.0), "lre", "RELOOP/EXIT", BTN.c(), if l.looping || l.can_reloop { WHITE.c() } else { OFF.c() }, 8.7), LOOPS + 6);
        }
        let ink = if loaded { WHITE.c() } else { gy(0x626262) };
        click(row_icon_on(ui, b(473.0, 30.0), "tminus", loaded, |p, c, _, _| crate::icons_player::tempo_sign(p, c, false, ink)), SLOWER);
        let field = b(507.0, 65.0);
        p.rect_filled(field, 2.0, BTN);
        if !d.typing {
            if loaded && d.bpm > 0.0 {
                p.write(field.center() - vec2(2.0, 1.0), Align2::CENTER_CENTER, format!("{:.2}", d.bpm), FontId::proportional(11.0), if d.follows { hex(0x6FA8F5) } else { WHITE.c() });
            }
            click(crate::c_react::at(ui, field, ui.id().with("tempofield"), Sense::click()), TEMPO);
        }
        click(row_icon_on(ui, b(576.0, 30.0), "tplus", loaded, |p, c, _, _| crate::icons_player::tempo_sign(p, c, true, ink)), FASTER);
        click(row_icon(ui, b(630.0, 40.0), "bendl", |p, c, col, _| crate::icons_player::bend(p, c, 1.5, -1.0, col)), BEND_DOWN);
        click(row_icon(ui, b(675.0, 40.0), "bendr", |p, c, col, _| crate::icons_player::bend(p, c, 1.5, 1.0, col)), BEND_UP);
        click(row_button(ui, br(193.0, 60.0), "mt", "MT", d.master_tempo, true), MASTER_TEMPO);
        click(row_button(ui, br(129.0, 60.0), "rst", "RST", false, true), RESET);
        click(seg_button(ui, br(45.0, 40.0), "quant", "Q", d.quantize), QUANTIZE);
        done.get()
    }

    fn some(rng: &mut StdRng) -> DeckRow {
        DeckRow {
            loaded: rng.gen_bool(0.7),
            loops: some_loops(rng),
            bpm: if rng.gen_bool(0.2) { 0.0 } else { rng.gen_range(60.0..200.0) },
            follows: rng.gen(),
            typing: rng.gen_bool(0.2),
            master_tempo: rng.gen(),
            quantize: rng.gen(),
            tips: false,
        }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters, clicks, and which button is held.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles, mut letters, mut bends) = (std::collections::BTreeMap::new(), 0, 0, 0);
        // The middles of the controls; those below 0 are from the right.
        let aims = [25, 64, 103, 180, 260, 305, 345, 348, 376, 385, 418, 420, 439, 488, 540, 590, 650, 695, -163, -99, -25];
        for seed in 0..150 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut now = some(rng);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(930.0..1700.0));
            let r = Rect::from_min_size(pos2([79.0, 124.0][rng.gen_range(0..2)], rng.gen_range(0.0..30.0)), vec2(width, 26.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| crate::theme::apply(c));
            for step in 0..14 {
                if step % 4 == 3 {
                    now = some(rng);
                }
                let aim = aims[rng.gen_range(0..aims.len())] as f32;
                let at = pos2(if aim < 0.0 { r.max.x } else { r.min.x } + aim + rng.gen_range(-14.0..14.0), r.min.y + rng.gen_range(0.0..26.0));
                let click = |at, pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let events = match step % 4 {
                    0 => vec![vec![Event::PointerMoved(at)], vec![click(at, true), click(at, false)], vec![]],
                    1 => {
                        let to = at + vec2(rng.gen_range(-60.0..60.0), rng.gen_range(-20.0..20.0));
                        vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![Event::PointerMoved(to)], vec![], vec![click(to, false)]]
                    }
                    2 => {
                        let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                        (0..rng.gen_range(1..20)).flat_map(|_| [vec![key(Key::Tab, true)], vec![key(Key::Tab, false)]]).chain([vec![key(Key::Enter, true)], vec![key(Key::Enter, false)]]).collect()
                    }
                    _ => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![], vec![click(at, false)], vec![]],
                };
                for (n, events) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 160.0, 70.0))),
                            window: ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() },
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut done = (0, 0);
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| {
                                done = if i == 0 {
                                    let clicked = old(&now, ui, r);
                                    let held = |id: &str| ui.ctx().read_response(ui.id().with(id).into()).is_some_and(|r| r.is_pointer_button_down_on());
                                    (clicked, held("bendl") as u32 + 2 * held("bendr") as u32)
                                } else {
                                    let (clicked, controls) = now.show(ui, r);
                                    let held = |id| controls.get(id).is_some_and(|r| r.is_pointer_button_down_on());
                                    (clicked, held(BEND_DOWN) as u32 + 2 * held(BEND_UP) as u32)
                                };
                            });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (done, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, {r:?}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0 .0 != 0 {
                        *clicks.entry(a.0 .0).or_insert(0) += 1;
                    }
                    bends |= a.0 .1;
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, bends {bends}, {triangles} triangles, {letters} letters");
        assert!((GRID_LEFT..=QUANTIZE).all(|n| clicks.contains_key(&n)) && bends == 3);
    }
}
