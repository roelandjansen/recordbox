//! What two decks in EXPORT share, from the C library (c/ui/decks.h): the crossfader, the zoom buttons, the link of the
//! waveforms, and jumps for both. Here is only what it tells, and what its buttons do.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::gui::Rect;
use crate::ui::Ui;

// The controls.
const ZOOM_IN: u32 = 2;
const ZOOM_RESET: u32 = 3;
const ZOOM_OUT: u32 = 4;
const LINK: u32 = 5;
const BOTH: u32 = 6;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Decks {
    dual: bool,
    /// From 0, the upper deck, to 1.
    fader: f32,
    linked: bool,
    /// Jumps are for both.
    both: bool,
    tips: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Use {
    clicked: u32,
    /// The crossfader, to `fader`.
    moved: bool,
    fader: f32,
}

extern "C" {
    fn decks_show(p: *mut RawPanel, r: Area, d: *const Decks) -> Use;
}

impl Decks {
    fn show(&self, ui: &Ui, r: Rect) -> Use {
        // SAFETY: it only reads `self`.
        show_in(ui, ui.id().with("decks"), r, &Pictures::default(), |p, r| unsafe { decks_show(p, r, self) }).0
    }
}

/// `r` ends where the waveforms do.
pub fn show(app: &mut App, ui: &Ui, r: Rect, dual: bool) {
    let state = Decks { dual, fader: app.px.crossfader, linked: app.px.wave_link, both: app.px.dual_control, tips: app.prefs.tooltips };
    let done = state.show(ui, r);
    if done.moved {
        app.set_crossfader(done.fader);
    }
    match done.clicked {
        n @ ZOOM_IN..=ZOOM_OUT => {
            crate::ui_perf_layouts::zoom_step(app, n as i32 - ZOOM_RESET as i32);
        }
        LINK => app.px.wave_link = !state.linked,
        BOTH => app.px.dual_control = !state.both,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{button, icon_button};
    use crate::gui::{pos2, vec2, Align2, Color32, Vec2};
    use crate::gui::Sense;
    use rand::rngs::StdRng;
    use rand::Rng;

    /// As it was drawn before.
    fn old(d: &Decks, ui: &mut Ui, full: Rect) -> Use {
        let mut done = Use { fader: d.fader, ..Default::default() };
        let p = ui.painter().clone();
        let (l, t) = (full.min.x, full.min.y);
        let cx = l + if d.dual { 97.0 } else { 38.0 };
        let (y0, y1) = (t + 162.0, t + 215.0);
        let label = gy(0x989898);
        p.write(pos2(cx, t + 150.0), Align2::CENTER_CENTER, "A", bold(10.0), label);
        p.write(pos2(cx, t + if d.dual { 226.0 } else { 230.0 }), Align2::CENTER_CENTER, "B", bold(10.0), label);
        let rail = gy(0x323232);
        p.rect_filled(Rect::from_min_max(pos2(cx - 0.5, y0), pos2(cx + 0.5, y1)), 0.0, rail);
        p.rect_filled(Rect::from_min_max(pos2(cx - 12.0, y0), pos2(cx + 12.0, y0 + 1.0)), 0.0, rail);
        p.rect_filled(Rect::from_min_max(pos2(cx - 12.0, y1 - 1.0), pos2(cx + 12.0, y1)), 0.0, rail);
        let area = Rect::from_min_max(pos2(cx - 16.0, y0 - 5.0), pos2(cx + 16.0, y1 + 5.0));
        let resp = crate::c_react::at(ui, area, ui.id().with("crossfader"), Sense::click_and_drag());
        if resp.dragged() || resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                (done.moved, done.fader) = (true, ((pp.y - y0) / (y1 - y0)).clamp(0.0, 1.0));
            }
        }
        if resp.double_clicked() {
            (done.moved, done.fader) = (true, 0.5);
        }
        let hy = y0 + done.fader * (y1 - y0);
        p.rect_filled(Rect::from_center_size(pos2(cx, hy), vec2(28.0, 3.0)), 0.0, crate::ui_feel::hot_col(&resp, gy(0x646464), gy(0x8C8C8C)));

        let mx0 = l + if d.dual { 124.0 } else { 79.0 };
        p.rect_filled(Rect::from_min_max(pos2(mx0, t + 148.0), pos2(mx0 + 24.0, t + 224.0)), 0.0, ZOOM_BG.c());
        let zc = |y: f32| Rect::from_center_size(pos2(mx0 + 11.0, t + y), vec2(22.0, 20.0));
        if icon_button(ui, zc(161.0), "zin", None, |p, r, c| crate::icons_player::zoom(p, r.center(), 7.0 / 6.0, c, true)).clicked() {
            done.clicked = ZOOM_IN;
        }
        if button(ui, zc(185.4), "zrst", "RST", Color32::TRANSPARENT, WHITE.c(), 8.2).clicked() {
            done.clicked = ZOOM_RESET;
        }
        if icon_button(ui, zc(211.0), "zout", None, |p, r, c| crate::icons_player::zoom(p, r.center(), 7.0 / 6.0, c, false)).clicked() {
            done.clicked = ZOOM_OUT;
        }

        let lr = Rect::from_min_max(pos2(full.max.x - 30.0, t + 173.0), pos2(full.max.x, t + 203.0));
        let resp = crate::c_react::at(ui, lr, ui.id().with("wavelink"), Sense::click());
        p.rect_filled(lr, 0.0, crate::ui_feel::hl(&resp, gy(0x0A0A0A), gy(0x1E1E1E)));
        crate::icons_player::link(&p, lr.center(), 1.25, if d.linked { BLUE.c() } else { gy(0x686868) });
        if resp.clicked() {
            done.clicked = LINK;
        }

        if d.dual {
            let c = pos2(l + 35.0, t + 188.0);
            let resp = crate::c_react::at(ui, Rect::from_center_size(c, vec2(30.0, 26.0)), ui.id().with("dualctl"), Sense::click());
            if let Some(c) = crate::ui_feel::hover_fill(&resp, gy(0x2A2A2A)) {
                p.rect_filled(resp.rect, 2.0, c);
            }
            crate::icons_player::dual_control(&p, c, d.both);
            if resp.clicked() {
                done.clicked = BOTH;
            }
        }
        done
    }

    #[test]
    fn same_as_before() {
        let mut all = Vec::new();
        for seed in 0..160 {
            let dual = seed % 2 == 0;
            let aims: [(f32, f32); 7] = if dual { [(97.0, 170.0), (97.0, 200.0), (135.0, 161.0), (135.0, 185.0), (135.0, 211.0), (285.0, 188.0), (35.0, 188.0)] } else { [(38.0, 170.0), (38.0, 200.0), (90.0, 161.0), (90.0, 185.0), (90.0, 211.0), (285.0, 188.0), (38.0, 188.0)] };
            let some = |rng: &mut StdRng| Decks { dual, fader: rng.gen(), linked: rng.gen(), both: rng.gen(), tips: false };
            all.extend(crate::c_deck_side::tests::compare(seed, vec2(300.0, 375.0), &aims.map(Vec2::from), some, old, |s, ui, r| s.show(ui, r)));
        }
        let count = |f: &dyn Fn(&Use) -> bool| all.iter().filter(|u| f(u)).count();
        println!("{} pictures, moved {}, to the middle {}", all.len(), count(&|u| u.moved), count(&|u| u.moved && u.fader == 0.5));
        assert!((ZOOM_IN..=BOTH).all(|n| count(&|u| u.clicked == n) > 5) && count(&|u| u.moved) > 50 && count(&|u| u.moved && u.fader == 0.5) > 5);
    }
}
