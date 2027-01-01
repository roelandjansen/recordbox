//! The top of a deck when EXPORT has two of them, from the C library (c/ui/deck_title.h). Here is only what it tells, and
//! what its buttons do.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::c_title::{RawText, RawTitle, Title};
use crate::gui::{Rect};
use crate::ui::Ui;

// The controls.
const ARTWORK: u32 = 1;
const TIME: u32 = 2;
const SYNC: u32 = 3;
const MASTER: u32 = 4;
const KEY_SYNC: u32 = 5;
const KEY_LOWER: u32 = 6;
const KEY_HIGHER: u32 = 7;
const KEY_RESET: u32 = 8;

#[repr(C)]
struct RawDeckTitle {
    track: RawTitle,
    sync: bool,
    master: bool,
    dual: bool,
    key_sync: bool,
    shift: RawText,
}

extern "C" {
    fn deck_title_show(p: *mut RawPanel, r: Area, t: *const RawDeckTitle) -> u32;
}

#[derive(Clone, Debug)]
struct DeckTitle {
    /// The key and the tempo as they are played.
    track: Title,
    sync: bool,
    master: bool,
    /// The Dual Player, which has what follows.
    dual: bool,
    key_sync: bool,
    /// Such as "+1".
    shift: String,
}

impl DeckTitle {
    /// Returns the control that was clicked.
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        let mut pictures = Pictures::default();
        let raw = RawDeckTitle {
            track: self.track.raw(&mut pictures),
            sync: self.sync,
            master: self.master,
            dual: self.dual,
            key_sync: self.key_sync,
            shift: (&self.shift).into(),
        };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("deck_title"), r, &pictures, |p, r| unsafe { deck_title_show(p, r, &raw) }).0
    }
}

/// `n`: which deck this is. `pos`: where its track is, in seconds.
pub fn show(app: &mut App, ui: &Ui, r: Rect, n: u8, dual: bool, pos: f64) {
    let mut track = Title::of(app, pos);
    track.key = app.result_key_label();
    track.bpm = app.effective_bpm();
    let state = DeckTitle {
        track,
        sync: app.deck.x.beat_sync,
        master: app.px.master == n,
        dual,
        key_sync: app.deck.x.key_sync,
        shift: crate::player_ext::shift_text(app.deck.x.key_shift),
    };
    match state.show(ui, r) {
        ARTWORK => app.unload_track(),
        TIME => app.prefs.time_remain = !app.prefs.time_remain,
        SYNC => app.toggle_beat_sync(),
        MASTER => app.set_master(),
        KEY_SYNC => app.toggle_key_sync(),
        KEY_LOWER => app.key_shift_step(-1),
        KEY_HIGHER => app.key_shift_step(1),
        KEY_RESET => app.key_reset(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{draw_note_icon, fit_rect, lighten, split_time, HDR_GREY};
    use egui::{self, pos2, vec2, Align2, Event, FontId, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, Stroke, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// The button of the rows of a deck, as it was drawn before.
    fn row_button(ui: &mut Ui, r: Rect, id: &str, label: &str, lit: bool) -> crate::response::Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        let fill = if lit { BLUE.c() } else { crate::ui_feel::face(&resp, BTN.c(), lighten(BTN.c()), BG2.c()) };
        ui.painter().rect_filled(r, 2.0, fill);
        ui.painter().write(r.center(), Align2::CENTER_CENTER, label, caps(8.8), WHITE.c());
        resp
    }

    /// As it was drawn before.
    fn old(d: &DeckTitle, ui: &mut Ui, r: Rect) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        let t = &d.track;
        let loaded = t.loaded;
        let (mx0, mx1, y0) = (r.min.x, r.max.x, r.min.y);
        let art = Rect::from_min_size(pos2(mx0 + 5.0, y0), vec2(36.0, 36.0));
        if loaded {
            if let Some((picture, size, tint)) = t.artwork {
                p.image(picture, fit_rect(art, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            } else {
                p.rect_filled(art, 0.0, gy(0x141414));
                draw_note_icon(&p.with_clip_rect(art), art);
            }
            if crate::c_react::at(ui, art, ui.id().with("artwork"), Sense::click()).clicked() {
                done = ARTWORK;
            }
        } else {
            p.rect_filled(art, 0.0, gy(0x0F0F0F));
            for (rad, col) in [(21.5, 0x141414), (21.0, 0x181818), (20.5, 0x1D1D1D), (19.5, 0x1E1E1E), (6.5, 0x191919), (6.0, 0x141414), (5.5, 0x0F0F0F)] {
                p.circle_filled(art.center(), rad * 0.75, Tc(hex(col), hex(if rad > 10.0 { 0xF0F0F0 } else { 0xFFFFFF })).c());
            }
        }
        let shift = if d.dual { 84.0 } else { 0.0 };
        let (d1, d2, d3) = (mx1 - 372.5 - shift, mx1 - 231.5 - shift, mx1 - 175.5 - shift);
        if loaded {
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(mx0 + 49.0, y0 - 4.0), pos2(d1 - 8.0, y0 + 38.0)));
            clip.write(pos2(mx0 + 49.5, y0 + 8.3), Align2::LEFT_CENTER, &t.name, caps(16.2), WHITE.c());
            clip.write(pos2(mx0 + 49.5, y0 + 28.7), Align2::LEFT_CENTER, &t.artist, FontId::proportional(12.25), HDR_GREY.c());
        }
        let ty = y0 + 28.0;
        for x in [d1, d2, d3] {
            p.rect_filled(Rect::from_min_max(pos2(x.floor(), y0 + 21.0), pos2(x.floor() + 1.0, y0 + 36.0)), 0.0, OFF);
        }
        // Remaining and elapsed time; a click switches which one is bright.
        {
            let remain = t.remaining;
            let (dim_t, bright_t) = if loaded { (HDR_GREY.c(), WHITE.c()) } else { (gy(0x323232), gy(0x323232)) };
            let (c1, c2) = if t.remaining_first { (bright_t, dim_t) } else { (dim_t, bright_t) };
            let (big, small) = split_time(if loaded { remain } else { 0.0 });
            p.write(pos2(d1 + 22.0, ty), Align2::LEFT_CENTER, format!("-{big}.{small}"), FontId::proportional(12.0), c1);
            let (big2, small2) = split_time(if loaded { t.elapsed } else { 0.0 });
            p.write(pos2(d1 + 79.5, ty), Align2::LEFT_CENTER, format!("{big2}.{small2}"), FontId::proportional(12.0), c2);
            let hit = crate::c_react::at(ui, Rect::from_min_max(pos2(d1 + 4.0, y0 + 19.0), pos2(d2 - 4.0, y0 + 38.0)), ui.id().with("timesw"), Sense::click());
            if hit.clicked() {
                done = TIME;
            }
        }
        if loaded {
            p.write(pos2((d2 + d3) / 2.0, ty), Align2::CENTER_CENTER, &t.key, FontId::proportional(12.0), WHITE.c());
            let b = t.bpm;
            p.write(pos2(d3 + 38.5, ty), Align2::CENTER_CENTER, if b > 0.0 { format!("{b:.2}") } else { "--.--".into() }, FontId::proportional(12.0), WHITE.c());
        }
        let is_master = d.master;
        let sync_on = d.sync;
        let top_btn = |x: f32, row: f32| Rect::from_min_size(pos2(mx1 - x, y0 + row), vec2(70.0, 16.0));
        if row_button(ui, top_btn(75.0, 0.0), "beatsync", "BEAT SYNC", sync_on).clicked() {
            done = SYNC;
        }
        {
            // MASTER: outlined; blue while this deck is the master.
            let r = top_btn(75.0, 20.0);
            let resp = crate::c_react::at(ui, r, ui.id().with("master"), Sense::click());
            p.rect_filled(r, 2.0, crate::ui_feel::hl(&resp, BG.c(), gy(0x1A1A1A)));
            p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, if is_master { BLUE } else { OFF }), egui::StrokeKind::Inside);
            p.write(r.center(), Align2::CENTER_CENTER, "MASTER", caps(8.8), WHITE.c());
            if resp.clicked() {
                done = MASTER;
            }
        }
        if d.dual {
            if row_button(ui, top_btn(159.0, 0.0), "keysync", "KEY SYNC", d.key_sync).clicked() {
                done = KEY_SYNC;
            }
            // Key shift: ‹ key ±n ›
            let col = if loaded { WHITE.c() } else { gy(0x3C3C3C) };
            let lr = Rect::from_center_size(pos2(mx1 - 154.0, ty), vec2(14.0, 16.0));
            let rr = Rect::from_center_size(pos2(mx1 - 94.0, ty), vec2(14.0, 16.0));
            let lresp = crate::c_react::at(ui, lr, ui.id().with("keydn"), Sense::click());
            let rresp = crate::c_react::at(ui, rr, ui.id().with("keyup"), Sense::click());
            crate::icons_player::chevron_left(&p, lr.center(), 1.0, col);
            crate::icons_player::chevron_right(&p, rr.center(), 1.0, col);
            if lresp.clicked() {
                done = KEY_LOWER;
            }
            if rresp.clicked() {
                done = KEY_HIGHER;
            }
            if loaded {
                p.write(pos2(mx1 - 136.5, ty), Align2::CENTER_CENTER, &t.key, bold(10.5), WHITE.c());
                p.write(pos2(mx1 - 109.0, ty), Align2::CENTER_CENTER, &d.shift, bold(10.5), WHITE.c());
                let mid = crate::c_react::at(ui, Rect::from_min_max(pos2(mx1 - 146.0, ty - 8.0), pos2(mx1 - 101.0, ty + 8.0)), ui.id().with("keyreset"), Sense::click());
                if mid.double_clicked() {
                    done = KEY_RESET;
                }
            }
        }
    
        done
    }

    fn some(rng: &mut StdRng, dual: bool) -> DeckTitle {
        DeckTitle {
            track: crate::c_title::tests::some(rng),
            sync: rng.gen(),
            master: rng.gen(),
            dual,
            key_sync: rng.gen(),
            shift: ["±0", "+1", "-12"][rng.gen_range(0..3)].into(),
        }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters and clicks.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0);
        // From the right, but the artwork.
        let aims = [(300.0, 28.0), (384.0, 28.0), (40.0, 8.0), (40.0, 28.0), (124.0, 8.0), (154.0, 28.0), (94.0, 28.0), (123.0, 28.0), (0.0, 18.0)];
        for seed in 0..100 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let dual = rng.gen_bool(0.7);
            let mut now = some(rng, dual);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(800.0..1700.0));
            let r = Rect::from_min_size(pos2([79.0, 124.0][dual as usize], rng.gen_range(6.0..40.0)), vec2(width, 38.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            for step in 0..14 {
                if step % 3 == 2 {
                    now = some(rng, dual);
                }
                let aim = aims[rng.gen_range(0..aims.len())];
                let x = if aim.0 == 0.0 { r.min.x + 23.0 } else { r.max.x - aim.0 };
                let at = pos2(x + rng.gen_range(-12.0..12.0), r.min.y + aim.1 + rng.gen_range(-9.0..9.0));
                let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let mut events = vec![Event::PointerMoved(at), click(true), click(false)];
                if rng.gen() {
                    events.extend([click(true), click(false)]);
                }
                if step % 4 == 3 {
                    events = (0..rng.gen_range(1..9)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect();
                }
                for (n, event) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 160.0, 120.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: vec![event.clone()],
                            ..Default::default()
                        };
                        let mut clicked = 0;
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| clicked = if i == 0 { old(&now, ui, r) } else { now.show(ui, r) });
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
                        *clicks.entry(a.0).or_insert(0) += 1;
                    }
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, {triangles} triangles, {letters} letters");
        assert!((ARTWORK..=KEY_RESET).all(|n| clicks.contains_key(&n)));
    }
}
