//! The column of buttons at the left of the player in EXPORT, from the C library (c/ui/transport.h). Here is only what it
//! tells, what its buttons do, and the list of the jumps.

use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::ui_browser::dropdown;
use crate::gui::{Rect};
use crate::ui::Ui;

// The controls.
const PREVIOUS: u32 = 1;
const NEXT: u32 = 2;
const BACK: u32 = 3;
const FORWARD: u32 = 4;
const LENGTH: u32 = 5;
const PLAY: u32 = 7;

#[repr(C)]
struct RawTransport {
    loaded: bool,
    playing: bool,
    cue_lit: bool,
    jump: *const u8,
    jump_length: usize,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Use {
    clicked: u32,
    cue_pressed: bool,
    cue_held: bool,
}

extern "C" {
    fn transport_show(p: *mut RawPanel, r: Area, t: *const RawTransport) -> Use;
}

#[derive(Clone, Debug)]
struct Transport {
    loaded: bool,
    playing: bool,
    cue_lit: bool,
    /// How far the jumps are, such as "4Beats".
    jump: String,
    tips: bool,
}

impl Transport {
    fn show(&self, ui: &Ui, r: Rect) -> (Use, Controls) {
        let raw = RawTransport {
            loaded: self.loaded,
            playing: self.playing,
            cue_lit: self.cue_lit,
            jump: self.jump.as_ptr(),
            jump_length: self.jump.len(),
            tips: self.tips,
        };
        // SAFETY: `raw` and its text live until it returns.
        show_in(ui, ui.id().with("transport"), r, &Pictures::default(), |p, r| unsafe { transport_show(p, r, &raw) })
    }
}

pub fn show(app: &mut App, ui: &mut Ui, r: Rect) {
    let (loaded, playing) = (app.deck.track.is_some(), app.playing());
    let state = Transport {
        loaded,
        playing,
        cue_lit: loaded && (!playing || app.deck.cue_preview),
        jump: crate::player_ext::jump_label(app.prefs.beat_jump, app.prefs.beat_jump_bars),
        tips: app.prefs.tooltips,
    };
    let (done, controls) = state.show(ui, r);
    let beats = app.prefs.beat_jump;
    match done.clicked {
        // (First back to the start of this one, as on a player.)
        PREVIOUS => app.previous_track(),
        NEXT => app.load_adjacent(1),
        BACK => app.beat_jump(-beats),
        FORWARD => app.beat_jump(beats),
        PLAY => app.play_pause(),
        _ => {}
    }
    if app.searching() != 0 {
        app.search(0);
    }
    if done.cue_pressed && !app.deck.cue_preview {
        app.cue_down();
    }
    let key_held = app.prefs.key_for("cue").is_some_and(|k| ui.seen(|i| i.key_down(k)));
    if !done.cue_held && app.deck.cue_preview && !key_held {
        app.cue_up();
    }
    if let Some(length) = controls.get(LENGTH) {
        dropdown(ui, length, "bjpop", |ui| crate::ui_player2::jump_size_menu(app, ui));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::icons_player as icons;
    use crate::theme::*;
    use crate::ui_player::{icon_button, lighten, press_fired};
    use egui::{self, pos2, vec2, Align2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before.
    fn old(t: &Transport, ui: &mut Ui, left: Rect) -> Use {
        let mut done = Use::default();
        let p = ui.painter().clone();
        let (lx, ly) = (left.min.x, left.min.y);
        p.rect_filled(Rect::from_min_max(pos2(lx, ly + 1.0), left.max), 0.0, BG2);
        let tile = |x: f32, y: f32| Rect::from_min_size(pos2(lx + x, ly + y), vec2(26.0, 26.0));
        let btn = Some(BTN.c());
        if icon_button(ui, tile(12.0, 22.0), "front", btn, |p, r, c| icons::track_jump(p, r.center(), 1.5, c, -1.0)).clicked() {
            done.clicked = PREVIOUS;
        }
        if icon_button(ui, tile(42.0, 22.0), "rear", btn, |p, r, c| icons::track_jump(p, r.center(), 1.5, c, 1.0)).clicked() {
            done.clicked = NEXT;
        }
        if icon_button(ui, tile(12.0, 68.0), "bjl", btn, |p, r, c| icons::chevron_left(p, r.center(), 1.5, c)).clicked() {
            done.clicked = BACK;
        }
        if icon_button(ui, tile(42.0, 68.0), "bjr", btn, |p, r, c| icons::chevron_right(p, r.center(), 1.5, c)).clicked() {
            done.clicked = FORWARD;
        }
        let bj_rect = Rect::from_min_size(pos2(lx + 12.0, ly + 98.0), vec2(56.0, 26.0));
        let r = crate::c_react::at(ui, bj_rect, ui.id().with("bjsize"), Sense::click());
        p.rect_filled(bj_rect, 0.0, crate::ui_feel::hl(&r, BTN.c(), lighten(BTN.c())));
        p.write(pos2(bj_rect.center().x, ly + 106.2), Align2::CENTER_CENTER, &t.jump, bold(9.0), WHITE.c());
        crate::c_marks::arrow_down(&p, pos2(lx + 40.75, ly + 118.0), 1.0, WHITE.c());
        if r.clicked() {
            done.clicked = LENGTH;
        }
        let cue_c = pos2(lx + 40.0, ly + 164.0);
        let cr = crate::c_react::at(ui, Rect::from_center_size(cue_c, vec2(42.0, 42.0)), ui.id().with("cuebtn"), Sense::click_and_drag());
        crate::ui_feel::round_face(&p, cue_c, 40.0, t.cue_lit, t.loaded, &cr, true);
        done.cue_pressed = press_fired(ui, &cr);
        done.cue_held = cr.is_pointer_button_down_on();
        let play_c = pos2(lx + 40.0, ly + 214.0);
        let pr = crate::c_react::at(ui, Rect::from_center_size(play_c, vec2(42.0, 42.0)), ui.id().with("playbtn"), Sense::click());
        crate::ui_feel::round_face(&p, play_c, 40.0, t.playing, true, &pr, false);
        if pr.clicked() {
            done.clicked = PLAY;
        }
        done
    }

    fn some(rng: &mut StdRng) -> Transport {
        let jumps = ["1/64Beat", "1/2Beat", "1Beat", "4Beats", "2Bars", "128Bars"];
        Transport { loaded: rng.gen(), playing: rng.gen(), cue_lit: rng.gen(), jump: jumps[rng.gen_range(0..jumps.len())].into(), tips: false }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters, and what was done.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut cues, mut held, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0, 0, 0);
        let aims = [(25.0, 35.0), (55.0, 35.0), (25.0, 81.0), (55.0, 81.0), (40.0, 111.0), (40.0, 164.0), (40.0, 164.0), (40.0, 214.0)];
        for seed in 0..120 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut now = some(rng);
            let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
            let r = Rect::from_min_size(pos2(rng.gen_range(0.0..20.0), rng.gen_range(0.0..60.0)), vec2(80.0, 256.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            for step in 0..12 {
                if step % 3 == 2 {
                    now = some(rng);
                }
                let aim = aims[rng.gen_range(0..aims.len())];
                let at = r.min + vec2(aim.0 + rng.gen_range(-15.0..15.0), aim.1 + rng.gen_range(-15.0..15.0));
                let to = at + vec2(rng.gen_range(-30.0..30.0), rng.gen_range(-30.0..30.0));
                let click = |at, pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }];
                let events = match step % 4 {
                    0 => vec![vec![Event::PointerMoved(at)], vec![click(at, true), click(at, false)], vec![]],
                    1 => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![Event::PointerMoved(to)], vec![], vec![click(to, false)], vec![]],
                    2 => (0..rng.gen_range(1..9)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect(),
                    _ => vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![], vec![click(at, false)], vec![]],
                };
                for (n, events) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(140.0, 340.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut done = Use::default();
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| done = if i == 0 { old(&now, ui, r) } else { now.show(ui, r).0 });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (done, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, {r:?}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0.clicked != 0 {
                        *clicks.entry(a.0.clicked).or_insert(0) += 1;
                    }
                    cues += a.0.cue_pressed as usize;
                    held += a.0.cue_held as usize;
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, CUE {cues}, held {held}, {triangles} triangles, {letters} letters");
        // Everything that can be clicked was.
        assert!((PREVIOUS..=LENGTH).chain([PLAY]).all(|n| clicks.contains_key(&n)) && cues > 50 && held > 50);
    }
}
