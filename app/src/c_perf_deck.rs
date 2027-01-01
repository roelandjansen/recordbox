//! Small parts of a deck in PERFORMANCE, from the C library (c/ui/perf_deck.h): the row of its stems, the pads for STEMS,
//! and the tabs beside the pads.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::ui_perf_layouts::Dk;
use crate::gui::{Rect};
use crate::ui::Ui;

const STEMS: usize = 4;

// The controls.
const PART: u32 = 1;
const EFFECTS: u32 = PART + STEMS as u32;
const TAB_PADS: u32 = 1;
const TAB_GRID: u32 = 2;

/// Vocal, instruments, bass, drums.
#[repr(C)]
#[derive(Clone, Debug)]
struct Stems {
    loaded: bool,
    /// A click on a part is for it alone.
    solo: bool,
    /// The bass is with the instruments.
    no_bass: bool,
    lit: [bool; STEMS],
    effects: [bool; STEMS],
}

extern "C" {
    fn perf_stems_show(p: *mut RawPanel, r: Area, right: bool, s: *const Stems) -> u32;
    fn perf_stems_pads(p: *mut RawPanel, r: Area, column: bool, low: bool, s: *const Stems) -> u32;
    fn perf_tabs_show(p: *mut RawPanel, r: Area, on: u32) -> u32;
}

impl Stems {
    fn of(app: &App) -> Self {
        let on = app.player.state.lock().stem_on;
        let no_bass = app.prefs.stem_parts == 3;
        Stems {
            loaded: app.deck.track.is_some(),
            solo: app.prefs.stem_solo,
            no_bass,
            lit: sources(no_bass).map(|s| s.iter().all(|&n| on[n])),
            effects: app.px.stem_fx,
        }
    }

    /// Returns the control that was clicked.
    fn row(&self, ui: &Ui, r: Rect, right: bool) -> u32 {
        // SAFETY: `self` lives until it returns.
        show_in(ui, ui.id().with("perf_stems"), r, &Pictures::default(), |p, r| unsafe { perf_stems_show(p, r, right, self) }).0
    }

    /// Returns the control that was pressed.
    fn pads(&self, ui: &Ui, r: Rect, dk: Dk) -> u32 {
        let (column, low) = (dk == Dk::V2, dk.compact());
        // SAFETY: `self` lives until it returns.
        show_in(ui, ui.id().with("perf_stems_pads"), r, &Pictures::default(), |p, r| unsafe { perf_stems_pads(p, r, column, low, self) }).0
    }
}

/// Which of the separated parts each button is for: they are drums, bass, other, vocals.
fn sources(no_bass: bool) -> [&'static [usize]; STEMS] {
    [&[3], if no_bass { &[2, 1] } else { &[2] }, &[1], &[0]]
}

fn act(app: &mut App, stems: &Stems, control: u32) {
    if control >= EFFECTS {
        let on = &mut app.px.stem_fx[(control - EFFECTS) as usize];
        *on = !*on;
    } else if control >= PART {
        crate::prefs_ext::stem_part_click(app, sources(stems.no_bass)[(control - PART) as usize]);
    }
}

/// The row. `right`: the deck is on the right of the mixer.
pub(crate) fn stems(app: &mut App, ui: &Ui, r: Rect, right: bool) {
    let stems = Stems::of(app);
    act(app, &stems, stems.row(ui, r, right));
}

pub(crate) fn pads(app: &mut App, ui: &Ui, r: Rect, dk: Dk) {
    let stems = Stems::of(app);
    act(app, &stems, stems.pads(ui, r, dk));
}

/// The tabs PAD and GRID. Returns whether GRID is on, after a click on one.
pub(crate) fn tabs(ui: &Ui, r: Rect, grid: bool) -> Option<bool> {
    let on = if grid { TAB_GRID } else { TAB_PADS };
    // SAFETY: it only draws.
    let clicked = show_in(ui, ui.id().with("perf_tabs"), r, &Pictures::default(), |p, r| unsafe { perf_tabs_show(p, r, on) }).0;
    (clicked != 0).then_some(clicked == TAB_GRID)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hl, hl_if};
    use crate::ui_perf_layouts::arial;
    use crate::ui_player::press_fired;
    use egui::{self, pos2, vec2, Align2, Color32, Stroke, Vec2};
    use crate::gui::{FontId, Sense};
    use rand::rngs::StdRng;
    use rand::Rng;

    const NAMES: [(&str, Color32); 4] = [("VOCAL", Color32::from_rgb(0x02, 0xDA, 0x0C)), ("INST", Color32::from_rgb(0xDA, 0x1B, 0x02)), ("BASS", Color32::from_rgb(0xD2, 0x00, 0x90)), ("DRUMS", Color32::from_rgb(0x46, 0x55, 0xFF))];

    /// The row as it was drawn before.
    fn old_row(s: &Stems, ui: &mut Ui, r: Rect, right: bool) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, tc(0x1E1E1E, 0xF0F0F0));
        let parts: Vec<usize> = (0..4).filter(|n| !(s.no_bass && *n == 2)).collect();
        let mut bx = if right { r.min.x + 46.0 } else { r.max.x - 5.0 - parts.len() as f32 * 50.0 + 5.0 };
        p.write(pos2(bx - 27.0, r.min.y + 9.0), Align2::CENTER_CENTER, if s.solo { "SOLO" } else { "MUTE" }, arial(11.0), gy(0x8C8C8C));
        for i in parts {
            let ((label, col), lit) = (NAMES[i], s.lit[i]);
            let br = Rect::from_min_size(pos2(bx, r.min.y + 1.0), vec2(45.0, 16.0));
            let resp = crate::c_react::at(ui, br, ui.id().with(("part", i)), Sense::click());
            p.rect_filled(br, 1.0, hl(&resp, gy(0x0F0F0F), gy(0x1E1E1E)));
            if lit {
                p.rect_stroke(br, 1.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Inside);
            }
            p.write(br.center(), Align2::CENTER_CENTER, label, arial(11.0), if lit { col } else { gy(0x8C8C8C) });
            if resp.tip(format!("STEM MUTE ({label}):\nThe {label} Stem is output when set to on. The {label} Stem is muted when set to off.")).clicked() && s.loaded {
                done = PART + i as u32;
            }
            bx += 50.0;
        }
        done
    }

    /// The pads as they were drawn before.
    fn old_pads(s: &Stems, ui: &mut Ui, r: Rect, dk: Dk) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        let (pad_h, pitch) = match dk {
            Dk::V2 => (17.5, 20.25),
            Dk::H4 | Dk::V4 => (17.5, 20.0),
            _ => (20.0, 22.33),
        };
        let pad = |c: usize, row: usize| {
            if dk == Dk::V2 {
                return Rect::from_min_size(pos2(r.min.x, r.min.y + (c * 4 + row) as f32 * pitch), vec2(r.width(), pad_h));
            }
            let col_w = ((r.width() - 2.0) / 2.0).floor();
            Rect::from_min_size(pos2(r.min.x + c as f32 * (col_w + 2.0), r.min.y + row as f32 * pitch), vec2(col_w, pad_h))
        };
        for (row, (label, col)) in NAMES.iter().enumerate() {
            let enabled = !(s.no_bass && *label == "BASS");
            for c in 0..2 {
                let pr = pad(c, row);
                let resp = crate::c_react::at(ui, pr, ui.id().with(("stempad", c, row)), Sense::click());
                let active = if c == 0 { s.lit[row] } else { s.effects[row] };
                p.rect_filled(pr, 0.0, hl_if(&resp, enabled, gy(0x0A0A0A), gy(0x1A1A1A)));
                if active && enabled {
                    p.rect_stroke(pr, 0.0, Stroke::new(1.0_f32, BLUE), egui::StrokeKind::Inside);
                }
                let a = if enabled && s.loaded { 1.0 } else { 0.5 };
                p.rect_filled(Rect::from_min_size(pos2(pr.min.x + 3.0, pr.center().y - 4.0), vec2(8.0, 8.0)), 0.0, col.gamma_multiply(a));
                let text = if c == 0 { label.to_string() } else { format!("FX {label}") };
                p.write(pos2(pr.min.x + 15.0, pr.center().y), Align2::LEFT_CENTER, text, FontId::proportional(11.5), if !enabled || !s.loaded { OFF.c() } else if active { hex(0x3C8CFF) } else { WHITE.c() });
                if c == 0 {
                    if press_fired(ui, &resp) && enabled && s.loaded {
                        done = PART + row as u32;
                    }
                } else if resp.tip(format!("STEM FX ({label}):\nSet when applying effects to the {label} Stem.\n(recordbox has no effects yet: the switch is kept but does nothing.)")).clicked() && enabled {
                    done = EFFECTS + row as u32;
                }
            }
        }
        done
    }

    /// The tabs as they were drawn before.
    fn old_tabs(ui: &mut Ui, r: Rect, grid_on: bool) -> Option<bool> {
        let p = ui.painter().clone();
        let half = r.height() / 2.0;
        let top = Rect::from_min_size(r.min, vec2(r.width(), half));
        let bot = Rect::from_min_max(pos2(r.min.x, r.min.y + half), r.max);
        p.rect_filled(top, 0.0, if grid_on { BG1 } else { BG2 });
        p.rect_filled(bot, 0.0, if grid_on { BG2 } else { BG1 });
        let mut out = None;
        for (i, rr) in [top, bot].into_iter().enumerate() {
            let resp = crate::c_react::at(ui, rr, ui.id().with(("decktab", i)), Sense::click());
            let on = (i == 1) == grid_on;
            let col = if on { WHITE.c() } else { hl(&resp, gy(0x646464), gy(0x969696)) };
            if i == 0 {
                for (dx, dy) in [(-3.5, -3.5), (3.5, -3.5), (-3.5, 3.5), (3.5, 3.5)] {
                    p.rect_filled(Rect::from_center_size(rr.center() + vec2(dx, dy), vec2(5.0, 5.0)), 0.5, col);
                }
            } else {
                for (dx, h) in [(-5.4, 9.6), (-3.0, 9.6), (0.0, 12.0), (3.0, 9.6), (5.4, 9.6)] {
                    p.rect_filled(Rect::from_center_size(rr.center() + vec2(dx, 0.0), vec2(if dx == 0.0 { 2.4 } else { 1.2 }, h)), 0.0, col);
                }
            }
            if resp.tip(if i == 0 { "PAD" } else { "GRID" }).clicked() {
                out = Some(i == 1);
            }
        }
        out
    }

    fn some(rng: &mut StdRng) -> Stems {
        Stems { loaded: rng.gen_bool(0.8), solo: rng.gen(), no_bass: rng.gen_bool(0.3), lit: rng.gen(), effects: rng.gen() }
    }

    #[test]
    fn row_as_before() {
        let mut clicks = [0; 5];
        for seed in 0..60 {
            let right = seed % 2 == 1;
            let aims = [0.0, 50.0, 100.0, 150.0].map(|x| vec2(x + if right { 68.0 } else { 422.0 }, 9.0));
            for n in compare(seed, vec2(600.0, 18.0), &aims, some, |s, ui, r| old_row(s, ui, r, right), |s, ui, r| s.row(ui, r, right)) {
                clicks[n as usize] += 1;
            }
        }
        println!("{clicks:?}");
        assert!(clicks.iter().all(|n| *n > 5));
    }

    #[test]
    fn pads_as_before() {
        let mut presses = [0; 9];
        for seed in 0..90 {
            let dk = [Dk::H2, Dk::V2, Dk::H4][seed as usize % 3];
            let size = if dk == Dk::V2 { vec2(269.3, 160.0) } else { vec2(359.0, 87.0) };
            let aims: Vec<Vec2> = (0..8).map(|i| if dk == Dk::V2 { vec2(130.0, 9.0 + 20.0 * i as f32) } else { vec2(90.0 + 180.0 * (i / 4) as f32, 9.0 + 21.0 * (i % 4) as f32) }).collect();
            for n in compare(seed, size, &aims, some, |s, ui, r| old_pads(s, ui, r, dk), |s, ui, r| s.pads(ui, r, dk)) {
                presses[n as usize] += 1;
            }
        }
        println!("{presses:?}");
        assert!(presses.iter().all(|n| *n > 3));
    }

    #[test]
    fn tabs_as_before() {
        let mut clicks = [0; 2];
        for seed in 0..60 {
            let h = [130.0, 203.0, 112.0][seed as usize % 3];
            for grid in compare(seed, vec2(28.0, h), &[vec2(14.0, h * 0.25), vec2(14.0, h * 0.75)], |rng| rng.gen(), |s, ui, r| old_tabs(ui, r, *s), |s, ui, r| tabs(ui, r, *s)).into_iter().flatten() {
                clicks[grid as usize] += 1;
            }
        }
        println!("{clicks:?}");
        assert!(clicks.iter().all(|n| *n > 5));
    }
}
