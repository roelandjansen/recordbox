//! The row below the mixer of PERFORMANCE, from the C library (c/ui/mixer_row.h). Here is only what it tells, where the
//! values go, and the labels that show them beside a knob or the crossfader.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::ui_feel as feel;
use crate::gui::{pos2, Rect};
use crate::ui::Ui;

const DECKS: usize = 4;

// The controls.
const MIX: u32 = 1;
const LEVEL: u32 = 2;
const FADER: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    /// Of the crossfader, from the left of the window.
    middle: f32,
    /// How many there are.
    decks: u32,
    mix: f32,
    level: f32,
    fader: f32,
    /// 0: the crossfader is not for this deck; 1: left, 2: right.
    sides: [u32; DECKS],
    /// There is an output for them.
    headphones: bool,
    /// The crossfader moves by itself.
    locked: bool,
    /// Where the handle of the crossfader was drawn.
    fader_at: f32,
}

extern "C" {
    fn mixer_row_show(p: *mut RawPanel, r: Area, m: *mut Row) -> bool;
}

impl Row {
    /// Returns whether the crossfader or a side changed.
    fn show(&mut self, ui: &Ui, r: Rect) -> (bool, Controls) {
        // SAFETY: only it uses `self` until it returns.
        let done = show_in(ui, ui.id().with("mixer_row"), r, &Pictures::default(), |p, r| unsafe { mixer_row_show(p, r, self) });
        self.values(ui, &done.1);
        done
    }

    /// The labels beside what is used, and the hand of the mouse.
    fn values(&self, ui: &Ui, controls: &Controls) {
        for (id, value) in [(MIX, self.mix), (LEVEL, self.level)] {
            if let Some(knob) = controls.get(id) {
                feel::grab_cursor(knob);
                feel::knob_readout(ui, knob, knob.rect.center(), value, 0.5);
            }
        }
        if let Some(fader) = controls.get(FADER).filter(|_| !self.locked) {
            feel::xfader_feel(ui, fader, pos2(self.fader_at, fader.rect.min.y), self.fader);
        }
    }
}

/// `middle`: of the crossfader, from the left of the window.
pub fn show(app: &mut App, ui: &Ui, r: Rect, middle: f32) {
    let mut row = Row {
        middle,
        decks: app.deck_count().into(),
        mix: app.px.hp_mix,
        level: app.px.hp_level,
        fader: app.px.crossfader,
        sides: std::array::from_fn(|n| app.px.mix[n].assign.into()),
        headphones: crate::audio::HP_ACTIVE.load(std::sync::atomic::Ordering::Relaxed),
        locked: crate::automix::crossfader_locked(app),
        fader_at: 0.0,
    };
    let (changed, controls) = row.show(ui, r);
    app.mixx.automix.ui.xfader = controls.get(FADER).map(|f| f.rect);
    (app.px.hp_mix, app.px.hp_level) = (row.mix, row.level);
    if changed {
        app.px.crossfader = row.fader;
        app.px.mix.iter_mut().zip(row.sides).for_each(|(m, side)| m.assign = side as u8);
        app.poll_decks();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl_if, hot, hot_col};
    use crate::ui_perf::knob;
    use crate::ui_perf_layouts::arial_b;
    use crate::ui_player::lighten;
    use crate::gui::{vec2, Align2, Stroke, Vec2};
    use crate::gui::Sense;
    use rand::rngs::StdRng;
    use rand::Rng;

    /// As it was drawn before; but LEVEL was drawn twice, the second time without lighting up under the mouse.
    fn old(s: &Row, ui: &mut Ui, r: Rect) -> (bool, Row) {
        let mut m = *s;
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, tc(0x1E1E1E, 0xF0F0F0));
        let cy = r.min.y + 21.0;
        let x = |v: f32| s.middle + (v - 756.0);
        let hc = pos2(x(450.0), cy);
        p.add(crate::gui::old::Shape::line((0..=16).map(|i| { let a = (180.0 + 180.0 * i as f32 / 16.0).to_radians(); hc + vec2(a.cos() * 7.5, a.sin() * 7.5 + 2.0) }).collect(), Stroke::new(1.8_f32, WHITE)));
        p.rect_filled(Rect::from_min_size(hc + vec2(-9.0, 1.5), vec2(3.5, 7.0)), 1.0, WHITE);
        p.rect_filled(Rect::from_min_size(hc + vec2(5.5, 1.5), vec2(3.5, 7.0)), 1.0, WHITE);
        let note = if s.headphones { "Headphones: MIX balances the cued decks (left) and the master (right); LEVEL is the headphones volume." } else { "Headphones.\nNo headphones output is set: choose one in Preferences > Audio > Input/Output (it needs a device with four or more outputs)." };
        if let Some(v) = knob(ui, pos2(x(491.0), cy), "hpmix", m.mix, 0.5, WHITE.c()) {
            m.mix = v;
        }
        p.write(pos2(x(513.5), cy - 0.25), Align2::CENTER_CENTER, "MIX", arial_b(10.0), gy(0x8C8C8C));
        for dx in [466.0, 530.0] {
            p.rect_filled(Rect::from_min_size(pos2(x(dx), cy - 0.5), vec2(8.0, 1.0)), 0.0, gy(0x646464));
        }
        {
            let c = pos2(x(554.5), cy);
            let resp = crate::c_react::at(ui, Rect::from_center_size(c, vec2(24.0, 24.0)), ui.id().with("hplevel"), Sense::click_and_drag());
            if resp.double_clicked() {
                m.level = 0.5;
            } else if resp.dragged() && feel::knob_dy(ui, &resp) != 0.0 {
                m.level = (m.level - feel::knob_dy(ui, &resp) / 150.0).clamp(0.0, 1.0);
            }
            feel::knob_readout(ui, &resp, c, m.level, 0.5);
            let shown = feel::knob_shown(&resp, m.level);
            crate::c_marks::knob(&p, c, 8.5, 3.0, shown, crate::motion::mix(gy(0x323232), gy(0x464646), hot(&resp)), BLUE.c(), WHITE.c());
        }
        p.write(pos2(x(584.25), cy - 0.25), Align2::CENTER_CENTER, "LEVEL", arial_b(10.0), gy(0x8C8C8C));
        let _ = ui.interact(Rect::from_min_max(pos2(x(440.0), r.min.y), pos2(x(600.0), r.max.y)), ui.id().with("hpnote"), Sense::hover()).tip(note);

        let mut changed = false;
        for side in 1..=2u32 {
            let bx = if side == 1 { x(629.0) } else { x(821.0) };
            for d in 0..4usize {
                let br = Rect::from_min_size(pos2(bx + (d % 2) as f32 * 32.0, r.min.y + 5.0 + (d / 2) as f32 * 16.0), vec2(30.0, 13.5));
                let exists = d < s.decks as usize;
                let lit = if exists { m.sides[d] == side } else { (d % 2 + 1) as u32 == side };
                let resp = crate::c_react::at(ui, br, ui.id().with(("assign", side, d)), Sense::click());
                p.rect_filled(br, 1.0, if lit { BLUE.c() } else { hl_if(&resp, exists, BTN.c(), lighten(BTN.c())) });
                p.write(br.center(), Align2::CENTER_CENTER, format!("{}", d + 1), arial_b(10.0), WHITE.c());
                if resp.clicked() && exists {
                    m.sides[d] = if lit { 0 } else { side };
                    changed = true;
                }
            }
        }
        let (fl, fr) = (x(711.0), x(801.0));
        let cy = cy + 1.0;
        let rr = Rect::from_min_max(pos2(fl - 6.0, cy - 12.0), pos2(fr + 6.0, cy + 12.0));
        let resp = crate::c_react::at(ui, rr, ui.id().with("xfader"), if s.locked { Sense::hover() } else { Sense::click_and_drag() });
        let mut xf = m.fader;
        if resp.double_clicked() || (resp.clicked() && ui.ctx().input(|i| i.modifiers.any())) {
            xf = 0.5;
            changed = true;
        } else if let Some(pp) = crate::ui_kit::slider_pos(ui, &resp, rr) {
            xf = feel::fader_fine(ui, &resp, xf, fr - fl, pp.x).unwrap_or(((pp.x - fl) / (fr - fl)).clamp(0.0, 1.0));
            changed = true;
        }
        m.fader = xf;
        p.rect_filled(Rect::from_min_max(pos2(fl, cy - 0.5), pos2(fr, cy + 0.5)), 0.0, gy(0x323232));
        p.rect_filled(Rect::from_min_max(pos2(fl, cy - 10.0), pos2(fl + 1.0, cy + 10.0)), 0.0, gy(0x323232));
        p.rect_filled(Rect::from_min_max(pos2(fr - 1.0, cy - 10.0), pos2(fr, cy + 10.0)), 0.0, gy(0x323232));
        let hx = fl + feel::fader_shown(ui, &resp, xf) * (fr - fl);
        if !s.locked {
            feel::xfader_feel(ui, &resp, pos2(hx, cy - 12.0), xf);
        }
        p.rect_filled(Rect::from_center_size(pos2(hx, cy), vec2(2.0, 24.0)), 0.0, if s.locked { gy(0x646464).gamma_multiply(0.3) } else { hot_col(&resp, gy(0x646464), WHITE.c()) });
        (changed, m)
    }

    fn new(s: &Row, ui: &mut Ui, r: Rect) -> (bool, Row) {
        let mut now = *s;
        let changed = now.show(ui, r).0;
        (changed, Row { fader_at: 0.0, ..now })
    }

    fn some(rng: &mut StdRng) -> Row {
        let value = |rng: &mut StdRng| [0.0, 0.5, 1.0, rng.gen()][rng.gen_range(0..4)];
        Row {
            // (The left 400 points of the row are empty, and are not in this window.)
            middle: 356.0,
            decks: if rng.gen() { 2 } else { 4 },
            mix: value(rng),
            level: value(rng),
            fader: value(rng),
            sides: std::array::from_fn(|_| rng.gen_range(0..3)),
            headphones: rng.gen(),
            locked: rng.gen_bool(0.2),
            fader_at: 0.0,
        }
    }

    #[test]
    fn same_as_before() {
        let kinds = std::cell::Cell::new([0; 4]);
        let mut pictures = 0;
        for seed in 0..140 {
            let aims = [(91.0, 21.0), (154.0, 21.0), (311.0, 22.0), (401.0, 22.0), (245.0, 11.0), (277.0, 27.0), (437.0, 11.0), (469.0, 27.0)].map(Vec2::from);
            let watched = |s: &Row, ui: &mut Ui, r: Rect| {
                let now = old(s, ui, r);
                let mut n = kinds.get();
                n.iter_mut().zip([s.mix != now.1.mix, s.level != now.1.level, s.fader != now.1.fader, s.sides != now.1.sides]).for_each(|(n, k)| *n += k as usize);
                kinds.set(n);
                now
            };
            pictures += crate::c_deck_side::tests::compare(seed, vec2(500.0, 40.0), &aims, some, watched, new).len();
        }
        println!("{pictures} pictures, changes: {:?}", kinds.get());
        assert!(kinds.get().iter().all(|n| *n > 5), "{:?}", kinds.get());
    }
}
