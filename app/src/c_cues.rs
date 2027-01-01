//! The panel at the right of a player in EXPORT, from the C library (c/ui/cues.h): MEMORY and HOT CUE. Here is only what
//! it tells, what its buttons do, the menus and the field for a comment. (For INFO see c_info.rs.)

use crate::focus::Keys as _;
use crate::app::App;
use crate::c_button::Buttons;
use crate::c_controls::Area;
use crate::c_field::TextField;
use crate::c_menu::{Items, RightMenu};
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::model::{Cue, CueKind};
use crate::theme::{hotcue_color, label_color, BAR_RED, DIM};
use crate::gui::{pos2, Color32, FontId, Rect, UiBuilder};
use crate::response::Response;
use crate::ui::Ui;

const ROWS: usize = 10;

const MEMORY: u32 = 0;
const HOT: u32 = 1;
const INFO: u32 = 2;

// The controls.
const OPEN: u32 = 1;
const OPEN_LAST: u32 = OPEN + INFO;
const ROW: u32 = 16;
const DELETE: u32 = 32;
const ACTIVE: u32 = 48;
const LAST: u32 = ROWS as u32 - 1;
const DELETE_LAST: u32 = DELETE + LAST;
const ACTIVE_LAST: u32 = ACTIVE + LAST;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawCue {
    set: bool,
    loop_: bool,
    active: bool,
    color: Color32,
    start: f64,
    comment: *const u8,
    comment_length: usize,
}

#[repr(C)]
struct RawCues {
    tab: u32,
    low: bool,
    writing: u32,
    cues: [RawCue; ROWS],
    tips: bool,
}

extern "C" {
    fn cues_show(p: *mut RawPanel, r: Area, c: *const RawCues) -> u32;
    fn cues_list(r: Area, low: bool) -> Area;
    fn cues_field(r: Area, tab: u32, low: bool, row: u32) -> Area;
}

pub(crate) fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

pub(crate) fn rect(a: Area) -> Rect {
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

#[derive(Clone, Debug)]
struct Cues {
    tab: u32,
    /// The panel of one of two players, which is less high.
    low: bool,
    /// The row whose comment is in the field.
    writing: Option<usize>,
    /// By row.
    cues: [Option<Cue>; ROWS],
    tips: bool,
}

impl Cues {
    fn color(&self, c: &Cue) -> Color32 {
        match (self.tab, c.color) {
            (HOT, n) => hotcue_color(n),
            (_, 0) => BAR_RED,
            (_, n) => label_color(n),
        }
    }

    fn show(&self, ui: &Ui, r: Rect) -> (u32, Controls) {
        let raw = RawCues {
            tab: self.tab,
            low: self.low,
            writing: self.writing.map_or(0, |n| n as u32 + 1),
            cues: std::array::from_fn(|n| {
                let c = self.cues[n].as_ref();
                RawCue {
                    set: c.is_some(),
                    loop_: c.is_some_and(Cue::is_loop),
                    active: c.is_some_and(|c| c.active_loop),
                    color: c.map_or(Color32::BLACK, |c| self.color(c)),
                    start: c.map_or(0.0, |c| c.start),
                    comment: c.map_or(std::ptr::null(), |c| c.comment.as_ptr()),
                    comment_length: c.map_or(0, |c| c.comment.len()),
                }
            }),
            tips: self.tips,
        };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("cues"), r, &Pictures::default(), |p, r| unsafe { cues_show(p, r, &raw) })
    }
}

/// `space`: the last 202 points of the player's width. `low`: it is one of two players.
pub fn show(app: &mut App, ui: &mut Ui, space: Rect, low: bool) {
    let r = Rect::from_min_max(pos2(space.min.x - 7.0, space.min.y), pos2(space.max.x - 3.0, space.max.y));
    let tab = app.deck.panel_tab as u32;
    let cues: [Option<Cue>; ROWS] = match tab {
        MEMORY => {
            let mut all = app.memory_cues().into_iter();
            std::array::from_fn(|_| all.next())
        }
        HOT => std::array::from_fn(|n| app.deck.cues.iter().find(|c| c.kind == CueKind::Hot && c.slot == n as i32).cloned()),
        _ => Default::default(),
    };
    let writing = app.deck.editing_comment.and_then(|id| cues.iter().position(|c| c.as_ref().is_some_and(|c| c.id == id)));
    let state = Cues { tab, low, writing, cues, tips: app.prefs.tooltips };
    let (clicked, controls) = state.show(ui, r);
    // SAFETY: they only compute.
    let list = rect(unsafe { cues_list(area(r), low) });
    let mut inside = ui.new_child(UiBuilder::new().max_rect(list));
    if tab >= INFO {
        crate::c_info::show(app, &mut inside, list);
    }
    if let (Some(n), Some(c)) = (writing, writing.and_then(|n| state.cues[n].as_ref())) {
        write_comment(app, &mut inside, rect(unsafe { cues_field(area(r), tab, low, n as u32) }), c);
    }
    let cue = |n: u32| state.cues[n as usize].clone();
    match clicked {
        OPEN..=OPEN_LAST => app.deck.panel_tab = (clicked - OPEN) as u8,
        DELETE..=DELETE_LAST => {
            if let Some(c) = cue(clicked - DELETE) {
                app.delete_cue(c.id);
            }
            return;
        }
        // The loop starts by itself when a player comes to it.
        ACTIVE..=ACTIVE_LAST => {
            if let Some(c) = cue(clicked - ACTIVE) {
                app.update_cue(Cue { active_loop: !c.active_loop, ..c });
            }
            return;
        }
        _ => {}
    }
    for (n, c) in state.cues.iter().enumerate() {
        if let (Some(c), Some(row)) = (c, controls.get(ROW + n as u32)) {
            use_row(app, row, c);
        }
    }
}

fn use_row(app: &mut App, row: &Response, c: &Cue) {
    let hot = c.kind == CueKind::Hot;
    if row.clicked() {
        if hot {
            app.seek(c.start);
            if !app.playing() {
                app.deck.cue_point = c.start;
            }
        } else {
            app.call_memory(c);
        }
    }
    if row.double_clicked() {
        app.deck.editing_comment = Some(c.id);
    }
    row.right_menu(|ui| if hot { crate::ui_player::hot_cue_menu(app, ui, c) } else { memory_menu(app, ui, c) });
}

pub(crate) fn write_comment(app: &mut App, ui: &mut Ui, r: Rect, c: &Cue) {
    let mut text = c.comment.clone();
    let field = ui.put(r, TextField::new(&mut text).font(FontId::proportional(10.5)));
    // Whether the field just gave up focus must be read before focus is asked for again.
    let gave_up = field.lost_keys();
    if !gave_up {
        field.ask_keys();
    }
    if text != c.comment {
        app.update_cue(Cue { comment: text, ..c.clone() });
    }
    if gave_up {
        app.deck.editing_comment = None;
    }
}

fn memory_menu(app: &mut App, ui: &mut Ui, c: &Cue) {
    if ui.item("Call Memory Cue(Loop)").clicked() {
        app.call_memory(c);
        ui.close_menus();
    }
    if ui.item("Add comments to the memory cue (loop)").clicked() {
        app.deck.editing_comment = Some(c.id);
        ui.close_menus();
    }
    if c.is_loop() && ui.tick(&mut c.active_loop.clone(), "Active Loop Playback").clicked() {
        app.update_cue(Cue { active_loop: !c.active_loop, ..c.clone() });
        ui.close_menus();
    }
    ui.menu("Color", |ui| {
        for i in 0..9u8 {
            if ui.item_colored(c.color == i, format!("■ {}", app.prefs.color_name(i)), if i == 0 { DIM.c() } else { label_color(i) }).clicked() {
                app.update_cue(Cue { color: i, ..c.clone() });
                ui.close_menus();
            }
        }
    });
    if ui.item("Delete Memory Cue(Loop)").clicked() {
        app.delete_cue(c.id);
        ui.close_menus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{seg_button, tri_up};
    use egui::{self, vec2, Align2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    fn cue_time(t: f64) -> String {
        let ms = (t * 1000.0).round() as u64;
        format!("{:02}:{:02}:{:03}", ms / 60000, (ms / 1000) % 60, ms % 1000)
    }

    /// As it was drawn before.
    fn old(st: &Cues, ui: &mut Ui, r: Rect) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        let (mem_pitch, hot_pitch, list_bottom, tabs_y) = if st.low { (15.0, 18.75, 155.0, 161.0) } else { (22.0, 27.0, 225.0, 230.0) };
        p.rect_filled(Rect::from_min_max(pos2(r.min.x - 7.0, r.min.y + 1.0), pos2(r.max.x - 3.0, r.max.y)), 0.0, gy(0x1E1E1E));
        let list = Rect::from_min_max(pos2(r.min.x + 1.0, r.min.y + 6.0), pos2(r.max.x - 11.0, r.min.y + list_bottom));
        for (i, name) in ["MEMORY", "HOT CUE", "INFO"].iter().enumerate() {
            let tr = Rect::from_min_size(pos2(r.min.x + 1.0 + i as f32 * 64.0, r.min.y + tabs_y), vec2(62.0, 18.0));
            if seg_button(ui, tr, &format!("ptab{i}"), name, st.tab == i as u32).clicked() {
                done = OPEN + i as u32;
            }
        }
        if st.tab == MEMORY {
            for i in 0..10 {
                let rr = Rect::from_min_size(pos2(list.min.x, list.min.y + i as f32 * mem_pitch), vec2(list.width(), mem_pitch - 1.0));
                p.rect_filled(rr, 2.0, gy(0x0F0F0F));
                let Some(c) = &st.cues[i] else {
                    crate::icons_player::cross(&p, pos2(rr.max.x - 10.0, rr.center().y - 0.5), 8.0, 0.9, gy(0x454545));
                    continue;
                };
                let col = if c.color > 0 { label_color(c.color) } else { BAR_RED };
                tri_up(&p, pos2(rr.min.x + 9.0, rr.center().y - 4.0), 4.0, col);
                p.write(pos2(rr.min.x + 18.0, rr.center().y), Align2::LEFT_CENTER, cue_time(c.start), FontId::proportional(10.5), WHITE.c());
                if c.is_loop() {
                    p.write(pos2(rr.min.x + 82.0, rr.center().y), Align2::LEFT_CENTER, "∞", FontId::proportional(11.0), if c.active_loop { LOOP } else { DIM.c() });
                }
                let del = Rect::from_center_size(pos2(rr.max.x - 10.0, rr.center().y), vec2(16.0, mem_pitch));
                if st.writing != Some(i) {
                    p.write(pos2(rr.min.x + 96.0, rr.center().y), Align2::LEFT_CENTER, &c.comment, FontId::proportional(10.5), DIM2.c());
                }
                crate::icons_player::cross(&p, pos2(rr.max.x - 10.0, rr.center().y - 0.5), 8.0, 0.9, WHITE.c());
                if crate::c_react::at(ui, del, ui.id().with(("memdel", i)), Sense::click()).clicked() {
                    done = DELETE + i as u32;
                }
                let resp = crate::c_react::at(ui, Rect::from_min_max(rr.min, pos2(del.min.x, rr.max.y)), ui.id().with(("mem", i)), Sense::click());
                if resp.clicked() {
                    done = ROW + i as u32;
                }
                if c.is_loop() {
                    let lr = Rect::from_center_size(pos2(rr.min.x + 87.0, rr.center().y), vec2(14.0, mem_pitch - 2.0));
                    if crate::c_react::at(ui, lr, ui.id().with(("memactive", i)), Sense::click()).clicked() {
                        done = ACTIVE + i as u32;
                    }
                }
            }
        } else if st.tab == HOT {
            for slot in 0..8 {
                let rr = Rect::from_min_size(pos2(list.min.x, list.min.y + slot as f32 * hot_pitch), vec2(list.width(), hot_pitch - 1.0));
                p.rect_filled(rr, 2.0, gy(0x0F0F0F));
                let chip = Rect::from_center_size(pos2(rr.min.x + 15.5, rr.center().y - 0.5), vec2(11.0, 11.0));
                let letter = ((b'A' + slot as u8) as char).to_string();
                if let Some(c) = &st.cues[slot] {
                    p.rect_filled(chip, 0.0, hotcue_color(c.color));
                    p.write(chip.center(), Align2::CENTER_CENTER, &letter, FontId::proportional(10.0), Color32::BLACK);
                    p.write(pos2(rr.min.x + 31.5, rr.center().y - 0.5), Align2::LEFT_CENTER, crate::app::fmt_time(c.start, false), FontId::proportional(10.7), WHITE.c());
                    let del = Rect::from_center_size(pos2(rr.max.x - 17.0, rr.center().y), vec2(18.0, rr.height()));
                    if st.writing != Some(slot) {
                        p.write(pos2(rr.min.x + 67.0, rr.center().y - 0.5), Align2::LEFT_CENTER, &c.comment, FontId::proportional(10.7), WHITE.c());
                    }
                    crate::icons_player::cross(&p, pos2(rr.max.x - 17.0, rr.center().y), 8.0, 1.0, WHITE.c());
                    if crate::c_react::at(ui, del, ui.id().with(("hcdel", slot)), Sense::click()).clicked() {
                        done = DELETE + slot as u32;
                    }
                    if crate::c_react::at(ui, Rect::from_min_max(rr.min, pos2(del.min.x, rr.max.y)), ui.id().with(("hc", slot)), Sense::click()).clicked() {
                        done = ROW + slot as u32;
                    }
                } else {
                    p.write(chip.center() + vec2(0.0, -0.5), Align2::CENTER_CENTER, &letter, FontId::proportional(11.0), OFF.c());
                }
            }
        }
        done
    }

    fn some(rng: &mut StdRng, low: bool) -> Cues {
        let tab = [MEMORY, MEMORY, HOT, HOT, INFO][rng.gen_range(0..5)];
        let count = if tab == MEMORY { rng.gen_range(0..=ROWS) } else { 8 };
        let cues = std::array::from_fn(|n| {
            let there = n < count && (tab == MEMORY || rng.gen_bool(0.7));
            let start = if rng.gen_bool(0.1) { rng.gen_range(3000.0..9000.0) } else { rng.gen_range(0.0..600.0) };
            let comment = ["", "break", "Vocal in", "∞ été"][rng.gen_range(0..4)].into();
            let color = rng.gen_range(0..if tab == HOT { 63 } else { 9 });
            there.then(|| Cue { id: n as i64, track_id: 1, kind: if tab == HOT { CueKind::Hot } else { CueKind::Memory }, slot: n as i32, start, end: rng.gen::<bool>().then_some(start + 2.0), color, comment, active_loop: rng.gen() })
        });
        Cues { tab, low, writing: rng.gen_bool(0.3).then(|| rng.gen_range(0..ROWS)), cues, tips: false }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters and clicks.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0);
        for seed in 0..120 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let low = rng.gen();
            let mut now = some(rng, low);
            let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
            let r = Rect::from_min_size(pos2(rng.gen_range(8.0..30.0), rng.gen_range(0.0..30.0)), vec2(202.0, if low { 186.0 } else { 256.0 }));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| crate::theme::apply(c));
            for step in 0..15 {
                if step % 3 == 2 {
                    now = some(rng, low);
                }
                let x = [rng.gen_range(0.0..202.0), 88.0, 178.0, 184.0][rng.gen_range(0..4)];
                let at = r.min + vec2(x, rng.gen_range(0.0..r.height()));
                let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let mut events = vec![Event::PointerMoved(at), click(true), click(false)];
                if step % 4 == 3 {
                    events = (0..rng.gen_range(1..12)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect();
                }
                for (n, event) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 320.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: vec![event.clone()],
                            ..Default::default()
                        };
                        let new = Rect::from_min_max(pos2(r.min.x - 7.0, r.min.y), pos2(r.max.x - 3.0, r.max.y));
                        let mut clicked = 0;
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| clicked = if i == 0 { old(&now, ui, r) } else { now.show(ui, new).0 });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (clicked, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, {r:?}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0 != 0 {
                        *clicks.entry(if a.0 < ROW { a.0 } else { a.0 / 16 * 16 }).or_insert(0) += 1;
                    }
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, {triangles} triangles, {letters} letters");
        assert!((OPEN..=OPEN_LAST).chain([ROW, DELETE, ACTIVE]).all(|n| clicks.contains_key(&n)));
    }
}
