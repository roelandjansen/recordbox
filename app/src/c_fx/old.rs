//! The effects of PERFORMANCE as they were drawn before, for the comparison with the C library. The differences with what
//! was here: all controls have a tip and light up under the mouse, COLOR can leave the middle slowly, and SAMPLE VOL has no
//! steps, the list of RELEASE FX does not light up while it cannot be used, and the two halves of a button of MERGE FX are
//! put together from other triangles.

use super::*;
use crate::c_text::Texts;
use crate::c_tip::Tips;
use crate::ui_feel::{hl, hl_if, hot_col, knob_dy, knob_shown, press};
use crate::ui_player::{lighten, press_fired};
use egui::StrokeKind;
use crate::gui::old::Shape;
use crate::gui::{vec2, Align2, Color32, Pos2, Stroke};
use crate::gui::Sense;
use crate::response::Response;

/// rekordbox lays the FX panel out in design units, 1280 across (`EffectPanelLayout`,
/// `SimpleMultiFxUnitLayout`, `SimpleSingleFxUnitLayout`, `SimpleReleaseFxLayout`,
/// `SimpleBPMController`, `SingleCFXDefaultSimple`, `MultiCFXSimple`, `MultiCfxControlSimple`):
/// x and width are scaled with the panel's width, y and height are not.
#[derive(Clone, Copy)]
struct Lay {
    x0: f32,
    y0: f32,
    k: f32,
}

impl Lay {
    /// A control's rectangle, as rekordbox's `resized` functions round it: the left edge down
    /// and the right edge up to whole points.
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_max(pos2(self.x0 + (x * self.k).floor(), self.y0 + y), pos2(self.x0 + ((x + w) * self.k).ceil(), self.y0 + y + h))
    }

    /// A panel inside this one (`x`, `w` in this panel's units): its own controls are scaled
    /// by its rounded width over its design width.
    fn sub(&self, x: f32, w: f32) -> Lay {
        let r = self.r(x, 0.0, w, 0.0);
        Lay { x0: r.min.x, y0: self.y0, k: r.width() / w }
    }
}

/// The colour of the panel's `<` `>` arrows (measured on reference performance/06).
const ARROW: Color32 = hex(0x888888);
const ARROW_OFF: Color32 = hex(0x464646);
/// The outline of the buttons that are not lit (RELEASE FX, TAP, USER).
const OUTLINE: Color32 = hex(0x646464);

impl Lay {
    fn at(self, x: f32, y: f32, w: f32) -> Self {
        let mut child = self.sub(x, w);
        child.y0 += y;
        child
    }

    // Keep child coordinates in the original design space.
    fn section(self, x: f32, w: f32) -> Self {
        let child = self.sub(x, w);
        Self {
            x0: child.x0 - x * child.k,
            ..child
        }
    }
}

struct BeatRow {
    units: [Lay; 2],
    releases: [Option<Lay>; 2],
    tempos: [Lay; 2],
    master: Option<(Lay, Lay)>,
    gutters: [Option<Rect>; 2],
}

impl BeatRow {
    fn new(r: Rect, tall: bool, master: bool) -> Self {
        let row = Lay {
            x0: r.min.x,
            y0: r.min.y,
            k: r.width() / 1280.0,
        };
        let (w, x2) = if master {
            (541.0, 739.0)
        } else {
            (639.0, 641.0)
        };
        let units = [row.sub(0.0, w), row.sub(x2, w)];
        let y = if tall { 11.0 } else { 0.0 };
        let releases = units.map(|l| (!master).then(|| l.at(441.0, y, 99.0)));
        let tempos = units.map(|l| l.at(if master { 442.0 } else { 540.0 }, y, 99.0));
        let centre = master.then(|| {
            let (x, y) = if tall { (639.0, 12.0) } else { (640.0, 0.0) };
            (row.at(542.0, y, 98.0), row.at(x, y, 98.0))
        });
        let gap = |left: f32, right: f32| {
            Rect::from_min_max(pos2(left, r.top()), pos2(right, r.bottom()))
        };
        let gutters = if master {
            let left = row.x0 + (541.0 * row.k).floor();
            let right = units[1].x0;
            [Some(gap(left, left + 2.0)), Some(gap(right - 2.0, right))]
        } else {
            [Some(gap(row.r(0.0, 0.0, w, 0.0).max.x, units[1].x0)), None]
        };
        Self {
            units,
            releases,
            tempos,
            master: centre,
            gutters,
        }
    }
}

struct SlotLay {
    name: Rect,
    list: Rect,
    level: Rect,
    down: Rect,
    value: Rect,
    up: Rect,
    captions: Option<(Rect, Rect)>,
}

impl SlotLay {
    fn new(unit: Lay, slot: usize, tall: bool) -> Self {
        let l = unit.section(157.0, 283.0);
        // Single and the first multi slot share a position.
        let i = if slot == 3 { 0 } else { slot };
        let dx = [0.0, 95.0, 188.0][i];
        let (top, level, x, y, w) = if tall {
            (8.0, 47.0, 191.0 + dx, 49.0, 18.0)
        } else {
            (2.0, 25.0, 190.0 + dx, 29.0, 16.0)
        };
        let mut name = l.r(163.0 + dx, top, 70.0, 18.0);
        name.max.x -= 2.0;
        let captions = tall.then(|| {
            let level = l.r([161.0, 258.0, 351.0][i], 36.0, 32.0, 11.0);
            let beat = if i == 0 {
                l.r(201.0, 36.0, 40.0, 11.0)
            } else {
                l.r(x + 2.0, 36.0, 56.0, 11.0)
            };
            (level, beat)
        });
        Self {
            name,
            list: l.r(233.0 + dx, top, w, 18.0),
            level: l.r(167.0 + dx, level, 20.0, 20.0),
            down: l.r(x, y, 15.0, 16.0),
            value: l.r(x + 2.0, y, 56.0, 16.0),
            up: l.r(x + 45.0, y, 15.0, 16.0),
            captions,
        }
    }
}

/// One or two rows of effects. The compact row uses the measured combined
/// layout and the full one uses the independent selector and channel panels.
struct ColourRow {
    row: Lay,
    body: Lay,
    tall: bool,
    multi: bool,
}

struct ColourChannel {
    title: Rect,
    knob: Rect,
    name: Rect,
    list: Rect,
}

impl ColourRow {
    fn new(r: Rect, multi: bool) -> Self {
        let tall = r.height() > 24.5;
        let row = Lay {
            x0: r.min.x,
            y0: r.min.y,
            k: r.width() / 1280.0,
        };
        let body = match (tall, multi) {
            (true, true) => row.section(224.0, 900.0),
            (true, false) => row.section(299.0, 917.0),
            (false, _) => row,
        };
        Self {
            row,
            body,
            tall,
            multi,
        }
    }

    fn modes(&self) -> [Rect; 2] {
        let l = self.row;
        if self.tall {
            [12.0, 38.0].map(|y| l.r(59.0, y, 24.0, 24.0))
        } else if self.multi {
            [70.0, 101.0].map(|x| l.r(x, 3.0, 26.0, 18.0))
        } else {
            [70.0, 90.0].map(|x| l.r(x, 3.0, 18.0, 18.0))
        }
    }

    fn choices(&self) -> [Rect; 2] {
        if self.tall {
            [117.0, 185.0].map(|x| self.row.r(x, 27.0, 66.0, 18.0))
        } else {
            [152.0, 220.0].map(|x| self.row.r(x, 3.5, 66.0, 16.0))
        }
    }

    fn param(&self) -> (Rect, Rect, f32) {
        let l = self.body;
        match (self.tall, self.multi) {
            (true, true) => (
                l.r(224.0, 12.0, 53.0, 12.0),
                l.r(233.0, 35.0, 32.0, 30.0),
                12.6,
            ),
            (true, false) => (
                l.r(583.0, 13.0, 44.0, 10.0),
                l.r(592.0, 32.0, 26.0, 24.0),
                9.6,
            ),
            (false, true) => (
                l.r(143.0, 1.0, 42.0, 22.0),
                l.r(185.0, 1.0, 22.0, 22.0),
                7.6,
            ),
            (false, false) => (
                l.r(439.0, 1.0, 42.0, 22.0),
                l.r(481.0, 1.0, 22.0, 22.0),
                7.6,
            ),
        }
    }

    fn selector(&self) -> (Rect, Rect) {
        if self.tall {
            // Without a hardware bank, CFXSelectorComponent lays the single
            // name and arrow out in 209 design points inside the 181 pt child.
            let mut l = self.body.sub(299.0, 181.0);
            l.k *= 181.0 / 209.0;
            let mut name = l.r(89.0, 29.0, 86.0, 18.0);
            let list = l.r(175.0, 29.0, 32.0, 18.0);
            name.max.x = list.min.x - 1.0;
            (name, list)
        } else {
            let mut name = self.row.r(323.0, 4.0, 58.0, 16.0);
            name.min.x += 1.0;
            name.max.x -= 4.0;
            (name, self.row.r(381.0, 4.0, 16.0, 16.0))
        }
    }

    fn single(&self, i: usize) -> (Rect, Rect) {
        let l = self.body;
        if self.tall {
            let x = [641.0, 720.0, 800.0, 880.0, 960.0, 1040.0][i];
            (
                l.r(x - 6.0, 13.0, 44.0, 10.0),
                l.r(x, if i == 0 { 29.0 } else { 28.0 }, 32.0, 30.0),
            )
        } else {
            let x = [560.0, 640.0, 720.0, 799.0, 879.0, 959.0][i];
            (l.r(x - 22.0, 0.0, 21.0, 24.0), l.r(x, 1.0, 22.0, 22.0))
        }
    }

    fn channel(&self, i: usize) -> ColourChannel {
        let l = self.body;
        if self.tall {
            let c = l.at([317.0, 428.0, 540.0, 653.0, 765.0, 877.0][i], 12.0, 86.0);
            ColourChannel {
                title: c.r(0.0, 26.0, 53.0, 17.0),
                knob: c.r(53.0, 23.0, 32.0, 30.0),
                name: c.r(2.0, 0.0, 64.0, 18.0),
                list: c.r(66.0, 0.0, 18.0, 18.0),
            }
        } else {
            let c = Lay {
                x0: l.x0 + (227.0 + 139.0 * i as f32) * l.k,
                ..l
            };
            ColourChannel {
                title: c.r(0.0, 0.0, 20.0, 24.0),
                knob: c.r(110.0, 1.0, 22.0, 22.0),
                name: c.r(21.0, 3.0, 68.0, 18.0),
                list: c.r(89.0, 3.0, 18.0, 18.0),
            }
        }
    }
}


fn small(ui: &mut Ui, r: Rect, id: u32, label: &str, lit: bool, enabled: bool) -> Response {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 2.0, if lit { BLUE.c() } else { hl_if(&resp, enabled, gy(0x282828), lighten(BTN.c())) });
    p.write(r.center(), Align2::CENTER_CENTER, label, caps(9.0), if enabled { WHITE.c() } else { OFF.c() });
    resp
}

fn choice(ui: &mut Ui, r: Rect, id: u32, label: &str, lit: bool) -> Response {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 2.0, if lit { BLUE.c() } else { hl(&resp, gy(0x1E1E1E), lighten(BTN.c())) });
    if !lit {
        p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, OUTLINE), StrokeKind::Inside);
    }
    p.write(r.center(), Align2::CENTER_CENTER, label, caps(9.0), WHITE.c());
    resp
}

fn fx_knob(ui: &mut Ui, c: Pos2, rad: f32, id: u32, value: f32, bipolar: bool) -> (Option<f32>, bool, Response) {
    let p = ui.painter().clone();
    let resp = crate::c_react::at(ui, Rect::from_center_size(c, vec2(rad * 2.0 + 7.0, rad * 2.0 + 7.0)), ui.id().with(id), Sense::click_and_drag());
    let mut out = None;
    if resp.double_clicked() {
        out = Some(0.5);
    } else if resp.dragged() {
        let dy = knob_dy(ui, &resp);
        if dy != 0.0 {
            out = Some((value - dy / 150.0).clamp(0.0, 1.0));
        }
    }
    let v = knob_shown(&resp, out.unwrap_or(value));
    paint_fx_knob(&p, c, rad, v, bipolar, hot_col(&resp, gy(0x323232), gy(0x464646)), WHITE.c());
    (out, resp.hovered() || resp.dragged(), resp)
}

fn paint_fx_knob(p: &crate::gui::old::Painter, c: Pos2, rad: f32, v: f32, bipolar: bool, ring: Color32, mark: Color32) {
    let ang = |x: f32| (-225.0 + 270.0 * x).to_radians();
    let arc = |a: f32, b: f32| -> Vec<Pos2> { (0..=32).map(|i| { let t = ang(a + (b - a) * i as f32 / 32.0); c + vec2(t.cos(), t.sin()) * rad }).collect() };
    p.add(Shape::line(arc(0.0, 1.0), Stroke::new(2.4_f32, ring)));
    let from = if bipolar { 0.5 } else { 0.0 };
    if (v - from).abs() > 0.012 {
        p.add(Shape::line(arc(from, v), Stroke::new(2.4_f32, BLUE)));
    }
    let a = ang(v);
    p.line_segment([c + vec2(a.cos(), a.sin()) * (rad - 2.4), c + vec2(a.cos(), a.sin()) * (rad + 2.0)], Stroke::new(2.0_f32, mark));
}

fn mode_button(ui: &mut Ui, r: Rect, id: u32, dots: i32, lit: bool, tooltip: &str) -> bool {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
    let p = ui.painter();
    if lit {
        p.rect_filled(r, 2.0, BLUE);
    } else {
        p.rect_filled(r, 2.0, hl(&resp, gy(0x181818), lighten(BTN.c())));
        p.rect_stroke(r, 2.0, Stroke::new(1.0_f32, gy(0x646464)), StrokeKind::Inside);
    }
    for k in 0..dots {
        p.circle_filled(r.center() + vec2((k as f32 - (dots - 1) as f32 / 2.0) * 5.3, 0.0), 1.8, WHITE);
    }
    let clicked = resp.clicked();
    let _ = resp.tip(tooltip);
    clicked
}

/// `<` or `>`.
fn arrow(ui: &mut Ui, r: Rect, id: u32, right: bool, on: bool, note: &str) -> bool {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
    let color = if on { hl(&resp, ARROW, WHITE.c()) } else { ARROW_OFF };
    if right {
        crate::icons_player::chevron_right(ui.painter(), pos2(r.min.x + 6.0, r.center().y), 1.15, color);
    } else {
        crate::icons_player::chevron_left(ui.painter(), pos2(r.min.x + 8.5, r.center().y), 1.15, color);
    }
    resp.tip(note).clicked() && on
}

fn list_button(ui: &mut Ui, r: Rect, id: u32, at: Pos2, k: f32, note: &str) -> bool {
    let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
    ui.painter().rect_filled(r, 2.0, hl(&resp, BTN.c(), lighten(BTN.c())));
    crate::c_marks::arrow_down(ui.painter(), at, k, WHITE.c());
    resp.tip(note).clicked()
}

fn slot(sp: &mut Slot, ui: &mut Ui, first: u32, s: usize, l: Lay, tall: bool, used: &mut Used) {
    let p = ui.painter().clone();
    let at = SlotLay::new(l, s, tall);
    let id = first + 5 * s as u32;
    let nresp = crate::c_react::at(ui, at.name, ui.id().with(id + NAME), Sense::click());
    p.rect_filled(at.name, 2.0, if sp.on { BLUE.c() } else { hl(&nresp, BTN.c(), lighten(BTN.c())) });
    p.write(at.name.center(), Align2::CENTER_CENTER, sp.name, caps(8.75), WHITE.c());
    if nresp.tip("Turns the effect on/off.").clicked() {
        used.clicked = id + NAME;
    }
    if list_button(ui, at.list, id + LIST, at.list.center(), 0.85, "Select the effect.") {
        used.clicked = id + LIST;
    }
    let (v, _, resp) = fx_knob(ui, at.level.center(), 7.6, id + LEVEL, sp.level, false);
    let _ = resp.tip("LEVEL/DEPTH of the effect.");
    if let Some(v) = v {
        sp.level = v;
        used.turned = id + LEVEL;
    }
    if let Some((level, beat)) = at.captions {
        p.write(level.center(), Align2::CENTER_CENTER, "L/D", caps(8.0), WHITE.c());
        if sp.beats || sp.percent {
            p.write(beat.center(), Align2::CENTER_CENTER, if sp.percent { "%" } else { "BEAT" }, caps(8.0), WHITE.c());
        }
    }
    if arrow(ui, at.down, id + LESS, false, sp.less, "The value before.") {
        used.clicked = id + LESS;
    }
    p.write(at.value.center(), Align2::CENTER_CENTER, &sp.value, bold(9.0), if sp.beats || sp.percent { WHITE.c() } else { OFF.c() });
    if arrow(ui, at.up, id + MORE, true, sp.more, "The next value.") {
        used.clicked = id + MORE;
    }
}

fn single_controls(unit: &mut Unit, ui: &mut Ui, first: u32, l: Lay, tall: bool, used: &mut Used) {
    let p = ui.painter().clone();
    let l = l.section(157.0, 283.0);
    for (k, knob) in unit.knobs.iter_mut().enumerate() {
        let dx = k as f32 * 88.0;
        let kc = if tall { l.r([266.0, 355.0][k], 49.0 + k as f32, 16.0, 16.0) } else { l.r(267.0 + dx, 29.0, 16.0, 16.0) }.center();
        let lr = l.r(249.0 + dx, if tall { 36.0 } else { 14.0 }, 56.0, 11.0);
        if knob.name.is_empty() {
            p.circle_stroke(kc, 6.0, Stroke::new(2.4_f32, gy(0x282828)));
        } else {
            let id = first + KNOB + k as u32;
            let (v, active, _) = fx_knob(ui, kc, 6.0, id, knob.value, knob.middle);
            if let Some(v) = v {
                knob.value = v;
                used.turned = id;
            }
            p.write(lr.center(), Align2::CENTER_CENTER, if active { &knob.shown } else { knob.name }, caps(8.0), WHITE.c());
        }
        if knob.button.is_empty() {
            continue;
        }
        let mut r = if tall { l.r([288.0, 381.0][k], 48.0, 51.0, 18.0) } else { l.r([287.0, 380.0][k], 28.0 - k as f32, 50.0, 18.0) };
        r.max.x -= 2.0;
        let id = first + BUTTON + k as u32;
        let resp = crate::c_react::at(ui, r, ui.id().with(id), Sense::click());
        p.rect_filled(r, 2.0, if knob.on { BLUE.c() } else { hl(&resp, BTN.c(), lighten(BTN.c())) });
        p.write(r.center(), Align2::CENTER_CENTER, knob.button, caps(8.0), WHITE.c());
        if resp.tip("Turns this part of the effect on/off.").clicked() {
            used.clicked = id;
        }
    }
    let r = if tall { l.r(385.0, 5.0, 46.0, 18.0) } else { l.r(415.0, 2.0, 20.0, 18.0) };
    let resp = crate::c_react::at(ui, r, ui.id().with(first + KEEP), Sense::click());
    p.rect_filled(r, 2.0, hl(&resp, BTN.c(), lighten(BTN.c())));
    let c = if unit.kept { hex(0x3C8CFF) } else { WHITE.c() };
    let body = Rect::from_center_size(r.center() + vec2(0.0, 0.5), vec2(12.0, 8.0));
    p.rect_stroke(body, 1.5, Stroke::new(1.0_f32, c), StrokeKind::Inside);
    p.circle_stroke(body.center(), 2.0, Stroke::new(1.0_f32, c));
    p.rect_filled(Rect::from_min_size(pos2(body.min.x + 2.0, body.min.y - 1.5), vec2(4.0, 1.5)), 0.0, c);
    if resp.tip("Snapshot: saves the positions of the knobs and buttons for this effect.").clicked() {
        used.clicked = first + KEEP;
    }
}

pub fn beat(now: &Beat, ui: &mut Ui, r: Rect) -> (Used, Beat) {
    let mut s = now.clone();
    let mut used = Used::default();
    let p = ui.painter().clone();
    p.rect_filled(r, 0.0, gy(0x1E1E1E));
    let tall = r.height() > 49.5;
    let row = BeatRow::new(r, tall, s.shared);
    for gutter in row.gutters.into_iter().flatten() {
        p.rect_filled(gutter, 0.0, BG);
    }
    for (u, l) in row.units.into_iter().enumerate() {
        let first = NEXT * u as u32;
        let unit = &mut s.units[u];
        p.write(pos2(l.x0 + 10.5, l.y0 + if tall { 38.0 } else { 12.0 }), Align2::LEFT_CENTER, format!("FX{}", u + 1), bold(12.5), gy(0x8C8C8C));
        for (i, label) in ["1", "2", "S", "3", "4", "M"].into_iter().enumerate() {
            let br = l.r(65.0 + (i % 3) as f32 * 18.0, (if tall { 20.0 } else { 8.0 }) + (i / 3) as f32 * 18.0, 17.0, 17.0);
            let there = !matches!(i, 3 | 4) || s.four_decks;
            let id = first + ASSIGN + i as u32;
            let resp = small(ui, br, id, label, unit.assigned >> i & 1 == 1, there);
            let note = match i {
                3 | 4 if !there => "Decks 3 and 4 are in the 4Deck layout.",
                2 => "Puts the effects on the sampler.",
                5 => "Puts the effects on the master.",
                _ => "Puts the effects on this deck.",
            };
            if resp.tip(note).clicked() && there {
                used.clicked = id;
            }
        }
        if mode_button(ui, l.r(134.0, if tall { 15.0 } else { 5.0 }, 20.0, 20.0).shrink(0.75), first + MULTI, 3, !unit.single, "Beat FX multi-mode:\nThis mode allows to use up to three effects simultaneously.") {
            used.clicked = first + MULTI;
        }
        if mode_button(ui, l.r(134.0, if tall { 39.0 } else { 25.0 }, 20.0, 20.0).shrink(0.75), first + SINGLE, 1, unit.single, "Beat FX single-mode:\nThis mode allows to use one effect with five parameters.") {
            used.clicked = first + SINGLE;
        }
        if unit.single {
            slot(&mut unit.slots[3], ui, first, 3, l, tall, &mut used);
            single_controls(unit, ui, first, l, tall, &mut used);
        } else {
            for n in 0..3 {
                slot(&mut unit.slots[n], ui, first, n, l, tall, &mut used);
            }
        }
        if let Some(rl) = row.releases[u] {
            release_controls(ui, &unit.release, u, rl, tall, &mut used);
        }
        tempo_controls(ui, &unit.release, u, row.tempos[u], tall, &mut used);
    }
    if let Some((rl, bl)) = row.master {
        release_controls(ui, &s.release, 2, rl, tall, &mut used);
        tempo_controls(ui, &s.release, 2, bl, tall, &mut used);
    }
    (used, s)
}

fn release_controls(ui: &mut Ui, s: &Release, u: usize, rl: Lay, tall: bool, used: &mut Used) {
    let p = ui.painter().clone();
    let first = NEXT * u as u32;
    let (top, beat) = if tall { (7.0, 31.0) } else { (4.0, 26.0) };
    let rel_r = rl.r(15.0, top, 66.0, 18.0).shrink2(vec2(0.5, 0.0));
    let rresp = crate::c_react::at(ui, rel_r, ui.id().with(first + RELEASE), Sense::click_and_drag());
    let held = s.held || rresp.is_pointer_button_down_on();
    p.rect_filled(rel_r, 2.0, gy(0x1E1E1E));
    let pa = press(&rresp);
    let pa = if held { 1.0 } else { pa };
    p.rect_stroke(rel_r, 2.0, Stroke::new(1.0_f32, crate::motion::mix(OUTLINE, BLUE.c(), pa)), StrokeKind::Inside);
    p.write(rel_r.center(), Align2::CENTER_CENTER, s.name, caps(8.75), crate::motion::mix(WHITE.c(), hex(0x3C8CFF), pa));
    let _ = rresp.tip(if u == 2 { "MASTER RELEASE FX: on while the button is held." } else { "RELEASE FX: on while the button is held." });
    let mut lr = rl.r(81.0, top, 16.0, 18.0).shrink2(vec2(0.0, 0.5));
    lr.min.x += 1.5;
    let rlresp = crate::c_react::at(ui, lr, ui.id().with(first + RELEASE_LIST), if held { Sense::hover() } else { Sense::click() });
    p.rect_filled(lr, 2.0, hl_if(&rlresp, !held, BTN.c(), lighten(BTN.c())));
    crate::c_marks::arrow_down(&p, lr.center(), 0.85, if held { OFF.c() } else { WHITE.c() });
    if rlresp.tip("Select the RELEASE FX.").clicked() {
        used.clicked = first + RELEASE_LIST;
    }
    if arrow(ui, rl.r(20.0, beat, 15.0, 16.0), first + RELEASE_LESS, false, s.less, "Shorter.") {
        used.clicked = first + RELEASE_LESS;
    }
    p.write(rl.r(22.0, beat, 56.0, 16.0).center() - vec2(0.0, 0.5), Align2::CENTER_CENTER, &s.value, bold(8.5), WHITE.c());
    if arrow(ui, rl.r(65.0, beat, 15.0, 16.0), first + RELEASE_MORE, true, s.more, "Longer.") {
        used.clicked = first + RELEASE_MORE;
    }
}

fn tempo_controls(ui: &mut Ui, s: &Release, u: usize, bl: Lay, tall: bool, used: &mut Used) {
    let first = NEXT * u as u32;
    let (top, bottom, height) = if tall { (6.0, 30.0, 20.0) } else { (3.5, 25.0, 18.0) };
    let mut ar = bl.r(6.0, top, 88.0, height).shrink2(vec2(0.5, 1.0));
    ar.max.x -= 0.75;
    if choice(ui, ar, first + AUTO, "AUTO", s.automatic).tip("The effects follow the BPM of the deck.").clicked() {
        used.clicked = first + AUTO;
    }
    let label = if s.automatic { "TAP".to_string() } else { format!("TAP  {:.1}", s.bpm) };
    let mut tr = bl.r(6.0, bottom, 88.0, height).shrink2(vec2(0.5, 1.0));
    tr.max.x -= 0.75;
    let tresp = choice(ui, tr, first + TAP, &label, !s.automatic).tip("Tap the tempo for the effects.");
    if press_fired(ui, &tresp) {
        used.clicked = first + TAP;
    }
}

fn color_knob(s: &mut Colors, ui: &mut Ui, kc: Pos2, c: usize, rad: f32, used: &mut Used) {
    let from = s.channels[c].value;
    let (v, _, resp) = fx_knob(ui, kc, rad, COLOR_KNOB + c as u32, from, true);
    let _ = resp.tip("COLOR of this channel; in the middle it is off.");
    if let Some(v) = v {
        let (a, b) = (from - 0.5, v - 0.5);
        s.channels[c].value = if a * b < 0.0 || (b.abs() < a.abs() && b.abs() < 0.015) { 0.5 } else { v };
        used.turned = COLOR_KNOB + c as u32;
    }
}

fn channel_name(ui: &mut Ui, r: Rect, i: usize, there: bool) {
    ui.painter().write(r.center(), Align2::CENTER_CENTER, ["S", "3", "1", "2", "4", "M"][i], caps(10.0), if there { WHITE.c() } else { OFF.c() });
    if !there {
        let resp = ui.interact(r, ui.id().with(COLOR_NAME + i as u32), Sense::hover());
        let _ = resp.tip(if i == 0 { "For the sampler: Preferences > Controller > Effect > Apply CFX to Sampler." } else { "Decks 3 and 4 are in the 4Deck layout." });
    }
}

pub fn colors(now: &Colors, ui: &mut Ui, r: Rect) -> (Used, Colors) {
    let mut s = now.clone();
    let mut used = Used::default();
    let p = ui.painter().clone();
    p.rect_filled(r, 0.0, gy(0x1E1E1E));
    let row = ColourRow::new(r, s.multi);
    p.write(pos2(r.min.x + 10.5, r.center().y - 0.5), Align2::LEFT_CENTER, "CFX", bold(12.5), gy(0x8C8C8C));
    let [m1, m2] = row.modes();
    let (label_rect, param, param_rad) = row.param();
    let rad = if row.tall { 12.6 } else { 7.6 };
    if mode_button(ui, m1.shrink2(vec2(0.5, 0.0)), COLOR_MULTI, 3, s.multi, "CFX multi-mode: an effect for each channel.") {
        used.clicked = COLOR_MULTI;
    }
    if mode_button(ui, m2.shrink2(vec2(0.5, 0.0)), COLOR_SINGLE, 1, !s.multi, "CFX single-mode: one effect for all channels.") {
        used.clicked = COLOR_SINGLE;
    }
    let param_knob = |s: &mut Colors, ui: &mut Ui, used: &mut Used, note: &str| {
        p.write(label_rect.center(), Align2::CENTER_CENTER, "PARAM", caps(9.0), WHITE.c());
        let (v, _, resp) = fx_knob(ui, param.center(), param_rad, COLOR_PARAM, s.param, false);
        let _ = resp.tip(note);
        if let Some(v) = v {
            s.param = v;
            used.turned = COLOR_PARAM;
        }
    };
    if s.multi {
        param_knob(&mut s, ui, &mut used, "PARAM of the effect that was used last.");
        for i in 0..CHANNELS {
            let c = row.channel(i);
            let n = i as u32;
            let there = s.channels[i].there;
            channel_name(ui, c.title, i, there);
            if !there {
                p.circle_stroke(c.knob.center(), rad, Stroke::new(2.4_f32, gy(0x282828)));
                continue;
            }
            let er = c.name.shrink2(vec2(0.5, 0.0));
            let eresp = crate::c_react::at(ui, er, ui.id().with(COLOR_NAME + n), Sense::click());
            p.rect_filled(er, 2.0, if s.channels[i].on { BLUE.c() } else { hl(&eresp, BTN.c(), lighten(BTN.c())) });
            p.write(er.center(), Align2::CENTER_CENTER, s.channels[i].name, caps(9.0), WHITE.c());
            if eresp.tip("Turns the effect on/off.").clicked() {
                used.clicked = COLOR_NAME + n;
            }
            let lr = c.list.shrink2(vec2(0.5, 0.0));
            if list_button(ui, lr, COLOR_LIST + n, lr.center() + vec2(0.0, 0.5), 1.0, "Select the effect.") {
                used.clicked = COLOR_LIST + n;
            }
            color_knob(&mut s, ui, c.knob.center(), i, rad, &mut used);
        }
        return (used, s);
    }
    let [default_r, user_r] = row.choices();
    if choice(ui, default_r.shrink2(vec2(0.5, 0.0)), COLOR_DEFAULT, "DEFAULT", !s.user).tip("The effect of the mixer: FILTER.").clicked() {
        used.clicked = COLOR_DEFAULT;
    }
    if choice(ui, user_r.shrink2(vec2(0.5, 0.0)), COLOR_USER, "USER", s.user).tip("An effect that is chosen here.").clicked() {
        used.clicked = COLOR_USER;
    }
    let (er, list) = row.selector();
    p.rect_filled(er, 2.0, gy(0x1E1E1E));
    p.rect_stroke(er, 2.0, Stroke::new(0.75_f32, BLUE), StrokeKind::Inside);
    p.write(er.center(), Align2::CENTER_CENTER, s.name, caps(9.0), WHITE.c());
    if s.user {
        crate::c_marks::arrow_down(&p, list.center() + vec2(0.0, 0.5), 1.0, WHITE.c());
        if crate::c_react::at(ui, er.union(list), ui.id().with(COLOR_EFFECT), Sense::click()).tip("Select the effect.").clicked() {
            used.clicked = COLOR_EFFECT;
        }
    }
    param_knob(&mut s, ui, &mut used, "PARAM of the effect.");
    for i in 0..CHANNELS {
        let (title, knob) = row.single(i);
        channel_name(ui, title, i, s.channels[i].there);
        if s.channels[i].there {
            color_knob(&mut s, ui, knob.center(), i, rad, &mut used);
        } else {
            p.circle_stroke(knob.center(), rad, Stroke::new(2.4_f32, gy(0x282828)));
        }
    }
    (used, s)
}

struct MergeStrip {
    units: [Rect; 2],
    volume: Rect,
    settings: Rect,
}

impl MergeStrip {
    fn new(r: Rect) -> Self {
        let half = (r.width() * 0.5).floor();
        let unit_size = vec2(half - 1.0, r.height() - 3.0);
        Self {
            units: [Rect::from_min_size(r.min, unit_size), Rect::from_min_size(r.min + vec2(half + 1.0, 0.0), unit_size)],
            volume: Rect::from_min_size(r.right_top() - vec2(196.0, 0.0), vec2(152.0, unit_size.y)),
            settings: Rect::from_min_size(r.right_top() + vec2(-29.0, 6.0), vec2(18.0, 18.0)),
        }
    }
}

/// Only the outer corners are round.
fn half(p: &crate::gui::old::Painter, r: Rect, left: bool, color: Color32) {
    p.rect_filled(r, 2.0, color);
    p.rect_filled(if left { r.with_min_x(r.max.x - 3.0) } else { r.with_max_x(r.min.x + 3.0) }, 0.0, color);
}

pub fn merge(now: &Merge, ui: &mut Ui, r: Rect) -> (Used, Merge) {
    let mut s = now.clone();
    let mut used = Used::default();
    let p = ui.painter().clone();
    p.rect_filled(r, 0.0, BG);
    let row = MergeStrip::new(r);
    for (u, place) in row.units.into_iter().enumerate() {
        let first = MERGE_NEXT * u as u32;
        let unit = &mut s.units[u];
        p.rect_filled(place, 0.0, tc(0x1E1E1E, 0xF0F0F0));
        let h = Lay { x0: place.min.x, y0: place.min.y, k: 1.0 };
        p.write(h.r(10.5, 3.0, 42.5, 24.0).left_center(), Align2::LEFT_CENTER, format!("MFX{}", u + 1), bold(12.5), tc(0x878787, 0x000000).c());
        for (i, upper) in [false, true].into_iter().enumerate() {
            let enabled = !unit.on && (!upper || s.four_decks);
            let id = first + MERGE_DECK + i as u32;
            let resp = small(ui, h.r(64.0 + i as f32 * 20.0, 6.0, 18.0, 18.0), id, &format!("{}", 1 + u + 2 * i), unit.upper == upper, enabled);
            if resp.tip("Sets the deck to apply MERGE FX.").clicked() && enabled {
                used.clicked = id;
            }
        }
        let button = h.r(120.0, 6.0, 70.0, 18.0);
        let bresp = crate::c_react::at(ui, button, ui.id().with(first + MERGE_SWITCH), Sense::click());
        half(&p, button, true, if unit.on { BLUE.c() } else { hl(&bresp, BTN.c(), lighten(BTN.c())) });
        p.write(button.center(), Align2::CENTER_CENTER, format!("MERGE FX {}", unit.selected + 1), caps(9.0), if unit.on { Color32::WHITE } else { WHITE.c() });
        if bresp.tip("Switch MERGE FX on or off. Shift-click to cancel.").clicked() {
            used.clicked = first + MERGE_SWITCH;
        }
        let arrow = h.r(190.0, 6.0, 16.0, 18.0);
        let resp = crate::c_react::at(ui, arrow, ui.id().with(first + MERGE_LIST), Sense::click());
        half(&p, arrow, false, hl(&resp, BTN.c(), lighten(BTN.c())));
        crate::c_marks::arrow_down(&p, arrow.center(), 0.85, WHITE.c());
        if resp.tip("Select the MERGE FX type.").clicked() {
            used.clicked = first + MERGE_LIST;
        }
        let kc = h.r(224.0, 3.0, 24.0, 24.0).center();
        if unit.on {
            if let (Some(v), ..) = fx_knob(ui, kc, 9.6, first + MERGE_KNOB, unit.value, true) {
                unit.value = v;
                used.turned = first + MERGE_KNOB;
            }
        } else {
            paint_fx_knob(&p, kc, 9.6, 0.5, true, gy(0x323232), OFF.c());
        }
    }
    let v = row.volume;
    p.write(v.left_center() + vec2(73.0, 0.0), Align2::RIGHT_CENTER, "SAMPLE VOL", caps(9.0), WHITE.c());
    p.hline(v.min.x + 78.0..=v.min.x + 84.0, v.center().y - 0.5, Stroke::new(1.0_f32, WHITE));
    let (value, _, resp) = fx_knob(ui, v.left_center() + vec2(97.0, 0.0), 7.6, MERGE_VOLUME, (s.volume + 12.0) / 24.0, true);
    let _ = resp.tip("Volume of the samples of MERGE FX.");
    if let Some(value) = value {
        s.volume = value * 24.0 - 12.0;
        used.turned = MERGE_VOLUME;
    }
    p.write(v.right_center() - vec2(22.5, 0.0), Align2::CENTER_CENTER, format!("{:+.1}dB", (s.volume * 10.0).round() / 10.0 + 0.0), bold(8.5), WHITE.c());
    let gr = row.settings;
    let gresp = crate::c_react::at(ui, gr, ui.id().with(MERGE_SETTINGS), Sense::click());
    let bg = hl(&gresp, BTN.c(), lighten(BTN.c()));
    p.rect_filled(gr, 2.0, bg);
    crate::c_marks::gear(&p, gr.center(), 0.86, WHITE.c(), bg);
    if gresp.tip("MERGE FX settings.").clicked() {
        used.clicked = MERGE_SETTINGS;
    }
    (used, s)
}
