//! The window "MIDI setting" and its table and lists, from the C library (c/ui/midi.h). What it changes is in ui_midi.rs.

use crate::output::Output as _;
use crate::c_controls::{area, Area};
use crate::c_panel::{rect, show_in, Controls, Pictures, RawPanel};
use crate::gui::{Id, Rect};
use crate::ui::Ui;

pub const COLUMNS: usize = 6;
pub const ROW_HEIGHT: f32 = 22.0;

/// struct fx_text.
#[repr(C)]
#[derive(Clone, Copy)]
struct Text {
    text: *const u8,
    length: usize,
}

impl Text {
    fn new(s: &str) -> Text {
        Text { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawWindow {
    device: Text,
    none: bool,
    note: Text,
    tabs: *const Text,
    tab_count: u32,
    tab: u32,
    live: bool,
    has_device: bool,
    has_row: bool,
    learns: bool,
    tips: bool,
}

#[repr(C)]
struct RawHeads {
    widths: [f32; COLUMNS],
    sorted: u32,
    up: bool,
    live: bool,
}

#[repr(C)]
struct RawHeadsDone {
    what: u32,
    column: u32,
    width: f32,
}

#[repr(C)]
struct RawRow {
    number: u32,
    cells: [Text; COLUMNS],
    lists: [bool; COLUMNS],
    chosen: bool,
    typing: u32,
}

#[repr(C)]
struct RawRows {
    rows: *const RawRow,
    count: u32,
    widths: [f32; COLUMNS],
    live: bool,
}

#[repr(C)]
struct RawRowsDone {
    row: u32,
    column: u32,
    twice: bool,
}

#[repr(C)]
struct RawItem {
    name: Text,
    opens: bool,
    inside: bool,
    off: bool,
}

extern "C" {
    fn midi_window_show(p: *mut RawPanel, r: Area, w: *const RawWindow) -> u32;
    fn midi_heads_place(r: Area) -> Area;
    fn midi_rows_place(r: Area) -> Area;
    fn midi_heads_show(p: *mut RawPanel, r: Area, h: *const RawHeads) -> RawHeadsDone;
    fn midi_cell_control(number: u32, column: u32) -> u32;
    fn midi_cell(r: Area, widths: *const f32, column: u32) -> Area;
    fn midi_rows_show(p: *mut RawPanel, r: Area, t: *const RawRows) -> RawRowsDone;
    fn midi_items_show(p: *mut RawPanel, r: Area, items: *const RawItem, count: u32) -> u32;
}

// SAFETY, for all calls of C here: what they are given lives until they return.

/// All but the table.
pub struct Window<'a> {
    pub device: &'a str,
    /// `device` only says that there is none.
    pub none: bool,
    /// What there is to know about it.
    pub note: &'a str,
    pub tabs: &'a [&'a str],
    pub tab: usize,
    pub live: bool,
    pub has_device: bool,
    pub has_row: bool,
    pub learns: bool,
    pub tips: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clicked {
    Device,
    Default,
    Learn,
    Add,
    Duplicate,
    Delete,
    Import,
    Export,
    Tab(usize),
}

impl Clicked {
    const BUTTONS: [Clicked; 8] = [Clicked::Device, Clicked::Default, Clicked::Learn, Clicked::Add, Clicked::Duplicate, Clicked::Delete, Clicked::Import, Clicked::Export];

    pub fn control(self) -> u32 {
        match self {
            Clicked::Tab(n) => 9 + n as u32,
            other => 1 + Clicked::BUTTONS.iter().position(|b| *b == other).unwrap_or(0) as u32,
        }
    }

    fn of(control: u32) -> Option<Clicked> {
        match control {
            0 => None,
            n => Some(Clicked::BUTTONS.get(n as usize - 1).copied().unwrap_or_else(|| Clicked::Tab(n as usize - 9))),
        }
    }
}

impl Window<'_> {
    /// 1000 x 600.
    pub fn show(&self, ui: &Ui, id: Id, r: Rect) -> (Option<Clicked>, Controls) {
        let tabs: Vec<_> = self.tabs.iter().map(|t| Text::new(t)).collect();
        let raw = RawWindow {
            device: Text::new(self.device),
            none: self.none,
            note: Text::new(self.note),
            tabs: tabs.as_ptr(),
            tab_count: tabs.len() as u32,
            tab: self.tab as u32,
            live: self.live,
            has_device: self.has_device,
            has_row: self.has_row,
            learns: self.learns,
            tips: self.tips,
        };
        let (clicked, controls) = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { midi_window_show(p, r, &raw) });
        (Clicked::of(clicked), controls)
    }
}

/// Where the names of the columns go, and the rows.
pub fn table_places(r: Rect) -> (Rect, Rect) {
    unsafe { (rect(midi_heads_place(area(r))), rect(midi_rows_place(area(r)))) }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Head {
    /// Sort by this column.
    Sort(usize),
    /// It is so wide now.
    Width(usize, f32),
}

/// `sorted`: by which column, and whether up.
pub fn heads(ui: &Ui, id: Id, r: Rect, widths: &[f32; COLUMNS], sorted: Option<(usize, bool)>, live: bool) -> Option<Head> {
    let raw = RawHeads { widths: *widths, sorted: sorted.map_or(0, |s| s.0 as u32 + 1), up: sorted.is_some_and(|s| s.1), live };
    let (done, controls) = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { midi_heads_show(p, r, &raw) });
    if (0..COLUMNS as u32).filter_map(|n| controls.get(100 + n)).any(|r| r.hovered() || r.dragged()) {
        ui.ctx().cursor(crate::gui::CursorIcon::ResizeHorizontal);
    }
    match done.what {
        1 => Some(Head::Sort(done.column as usize)),
        2 => Some(Head::Width(done.column as usize, done.width)),
        _ => None,
    }
}

pub struct Row {
    /// In the table.
    pub number: usize,
    pub cells: [String; COLUMNS],
    /// Which have a list to choose from.
    pub lists: [bool; COLUMNS],
    pub chosen: bool,
    /// In this column, which stays empty.
    pub typing: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// Which of the rows that are shown.
    pub row: usize,
    pub column: Option<usize>,
    pub twice: bool,
}

pub fn cell_control(number: usize, column: usize) -> u32 {
    unsafe { midi_cell_control(number as u32, column as u32) }
}

/// In the row at the top of `r`.
pub fn cell(r: Rect, widths: &[f32; COLUMNS], column: usize) -> Rect {
    rect(unsafe { midi_cell(area(r), widths.as_ptr(), column as u32) })
}

/// Returns what was clicked.
pub fn rows(ui: &Ui, id: Id, r: Rect, rows: &[Row], widths: &[f32; COLUMNS], live: bool) -> (Option<Cell>, Controls) {
    let raw: Vec<_> = rows.iter().map(|m| RawRow { number: m.number as u32, cells: std::array::from_fn(|n| Text::new(&m.cells[n])), lists: m.lists, chosen: m.chosen, typing: m.typing.map_or(0, |n| n as u32 + 1) }).collect();
    let all = RawRows { rows: raw.as_ptr(), count: raw.len() as u32, widths: *widths, live };
    let (done, controls) = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { midi_rows_show(p, r, &all) });
    let cell = (done.row > 0).then(|| Cell { row: done.row as usize - 1, column: Some(done.column as usize).filter(|c| *c < COLUMNS), twice: done.twice });
    (cell, controls)
}

#[derive(Default)]
pub struct Item<'a> {
    pub name: &'a str,
    /// It has functions of its own, which show below it, and
    pub opens: bool,
    /// it is one of those.
    pub inside: bool,
    pub off: bool,
}

/// The items of a list, at least so wide. Returns the one that was clicked, and where they are.
pub fn items(ui: &mut Ui, width: f32, items: &[Item]) -> (Option<usize>, Rect) {
    let raw: Vec<_> = items.iter().map(|i| RawItem { name: Text::new(i.name), opens: i.opens, inside: i.inside, off: i.off }).collect();
    let size = crate::gui::vec2(ui.available_width().max(width), ROW_HEIGHT * raw.len() as f32);
    let (r, _) = crate::c_react::space(ui, size, crate::gui::Sense::hover());
    let clicked = show_in(ui, ui.id().with("midi_items"), r, &Pictures::default(), |p, r| unsafe { midi_items_show(p, r, raw.as_ptr(), raw.len() as u32) }).0;
    ((clicked as usize).checked_sub(1), r)
}

/// Where one of them is.
pub fn item_at(r: Rect, n: usize) -> crate::gui::Pos2 {
    crate::gui::pos2(r.center().x, r.min.y + ROW_HEIGHT * (n as f32 + 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare;
    use crate::c_text::Texts;
    use crate::c_tip::Tips;
    use crate::theme::*;
    use crate::ui_feel::{hover, hover_if, press_if};
    use egui::{self, StrokeKind};
    use crate::gui::old::Shape;
    use crate::gui::{pos2, vec2, Align2, Color32, CornerRadius, Mesh, Pos2, Stroke, Vec2};
    use crate::gui::{FontId, Sense, UiBuilder};
    use crate::response::Response;
    use rand::{rngs::StdRng, Rng};

    fn jf(h: f32) -> FontId {
        rb(h * 0.895)
    }

    fn mix(c: Color32, amount: f32) -> Color32 {
        let to = if c.r() as u32 + c.g() as u32 + c.b() as u32 >= 384 { 0.0 } else { 255.0 };
        let f = |v: u8| (v as f32 + (to - v as f32) * amount).round() as u8;
        Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
    }

    fn sense(on: bool) -> Sense {
        if on { Sense::click() } else { Sense::hover() }
    }

    fn old_button(ui: &Ui, r: Rect, label: &str, on: bool, enabled: bool, join: (bool, bool)) -> Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(label), sense(enabled));
        let mut bg = gy(if on { 0x808080 } else { 0x0A0A0A });
        let (hv, dn) = (hover_if(&resp, enabled), press_if(&resp, enabled));
        if hv > 0.0 || dn > 0.0 {
            bg = mix(bg, 0.05 * hv + (0.2 - 0.05 * hv) * dn);
        }
        let a = if enabled { 1.0 } else { 0.5 };
        let cr = |sq: bool| if sq { 0 } else { 6 };
        let rounding = CornerRadius { nw: cr(join.0), sw: cr(join.0), ne: cr(join.1), se: cr(join.1) };
        let p = ui.painter();
        p.rect_filled(r.shrink(0.5), rounding, bg.gamma_multiply(a));
        p.rect_stroke(r.shrink(0.5), rounding, Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Middle);
        p.write(r.center(), Align2::CENTER_CENTER, label, jf((r.height() * 0.6).min(16.0)), gy(0xEDEDED).gamma_multiply(a));
        resp
    }

    fn old_box(ui: &Ui, r: Rect, id: impl std::hash::Hash, text: &str, dim: bool, enabled: bool) -> Response {
        let resp = crate::c_react::at(ui, r, ui.id().with(id), sense(enabled));
        let p = ui.painter();
        p.rect_filled(r, 3.0, gy(0x202020));
        p.rect_stroke(r.shrink(0.5), 3.0, Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Middle);
        let (ax, cy) = (r.max.x - 30.0, r.center().y);
        let col = WHITE.c().gamma_multiply(if enabled { 0.9 } else { 0.2 });
        p.add(Shape::line(vec![pos2(ax + 3.0, cy - 2.0), pos2(ax + 10.0, cy + 3.0), pos2(ax + 17.0, cy - 2.0)], Stroke::new(2.0_f32, col)));
        p.write(pos2(r.min.x + 6.0, cy), Align2::LEFT_CENTER, text, jf((r.height() * 0.85).min(15.0)), gy(0xEDEDED).gamma_multiply(if dim || !enabled { 0.5 } else { 1.0 }));
        resp
    }

    /// (tab, can be used, a device, a row, learns)
    type State = (usize, bool, bool, bool, bool);
    const TABS: [&str; 4] = ["DECK", "BROWSE", "EXTENDED MIXER", "FX"];

    fn old_window(s: &State, ui: &mut Ui, r: Rect) -> Option<Clicked> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let _dark = dark_scope(true);
        let (tab, live, has_dev, has_row, learns) = *s;
        let p = ui.painter().clone();
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
        let mut done = None;
        p.rect_filled(r, 0.0, gy(0x000000));
        p.write(r.min + vec2(37.0, 24.0), Align2::LEFT_CENTER, "Connected device", jf(15.0), WHITE.c());
        if old_box(ui, at(16.0, 40.0, 208.0, 24.0), "device", if has_dev { "DDJ-400" } else { "Please Select" }, !has_dev, live).tip("Display devices connected to the computer that can set MIDI setting.\nWhen multiple rekordbox dj supporting devices are connected, only one device will be displayed. \nYou can edit MIDI setting of the selected device.").clicked() {
            done = Some(Clicked::Device);
        }
        let mut tx = r.min.x + 8.0;
        for (n, name) in TABS.into_iter().enumerate() {
            let wd = (p.measure(name, jf(18.0), WHITE.c()).size().x - 2.0).clamp(60.0, 240.0).round();
            let tr = Rect::from_min_size(pos2(tx, r.min.y + 72.0), vec2(wd, 30.0));
            let resp = crate::c_react::at(ui, tr, ui.id().with(("tab", n)), Sense::click());
            if tab == n {
                p.rect_filled(tr, 0.0, gy(0x555555));
            } else {
                let mut m = Mesh::default();
                for (at, c) in [(tr.left_top(), 0x4D4D4D), (tr.right_top(), 0x4D4D4D), (tr.right_bottom(), 0x717171), (tr.left_bottom(), 0x717171)] {
                    m.colored_vertex(at, gy(c));
                }
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                p.add(Shape::mesh(m));
            }
            p.write(tr.center(), Align2::CENTER_CENTER, name, jf(15.0), WHITE.c().gamma_multiply(0.8 + 0.2 * hover(&resp)));
            if resp.clicked() {
                done = Some(Clicked::Tab(n));
            }
            tx += wd + 1.0;
        }
        let frame = at(8.0, 102.0, 982.0, 453.0);
        p.rect_filled(frame, 0.0, hex(0x8E989B));
        p.rect_filled(frame.shrink(1.0), 0.0, gy(0x1B1B1E));
        let en = live && has_dev;
        for (x, y, name, on, enabled, join, tip, what) in [
            (816.0, 40.0, "DEFAULT", false, en, (false, false), "Reset MIDI setting of the selected equipment back to default.", Clicked::Default),
            (16.0, 567.0, "LEARN", learns, en, (false, false), "Click to enter the MIDI LEARN standby mode. \nUsing a MIDI controller, you can operate selected feature.", Clicked::Learn),
            (176.0, 567.0, "ADD", false, en, (false, true), "Add functions that can be selected for MIDI LEARN", Clicked::Add),
            (328.0, 567.0, "DUPLICATE", false, en && has_row, (true, true), "Duplicate the selected item", Clicked::Duplicate),
            (480.0, 567.0, "DELETE", false, en && has_row, (true, false), "Delete the selected item", Clicked::Delete),
            (664.0, 567.0, "IMPORT", false, en, (false, true), "Import MIDI setting file", Clicked::Import),
            (816.0, 567.0, "EXPORT", false, en, (true, false), "Export MIDI setting file", Clicked::Export),
        ] {
            if old_button(ui, at(x, y, 150.0, 24.0), name, on, enabled, join).tip(tip).clicked() {
                done = Some(what);
            }
        }
        done
    }

    fn new_window(s: &State, ui: &mut Ui, r: Rect) -> Option<Clicked> {
        let _dark = dark_scope(true);
        let (tab, live, has_device, has_row, learns) = *s;
        Window { device: if has_device { "DDJ-400" } else { "Please Select" }, none: !has_device, note: "", tabs: &TABS, tab, live, has_device, has_row, learns, tips: true }.show(ui, ui.id().with("midi"), r).0
    }

    #[test]
    fn window_as_before() {
        let aims: Vec<Vec2> = [(100.0, 52.0), (890.0, 52.0), (90.0, 580.0), (250.0, 580.0), (400.0, 580.0), (550.0, 580.0), (740.0, 580.0), (890.0, 580.0), (30.0, 85.0), (110.0, 85.0), (200.0, 85.0)].map(|(x, y)| vec2(x, y)).to_vec();
        let make = |rng: &mut StdRng| (rng.gen_range(0..5), rng.gen_bool(0.8), rng.gen_bool(0.8), rng.gen_bool(0.8), rng.gen());
        let all: Vec<_> = (0..60).flat_map(|seed| compare(seed, vec2(1000.0, 600.0), &aims, make, old_window, new_window)).collect();
        assert!(Clicked::BUTTONS.iter().chain(&[Clicked::Tab(0), Clicked::Tab(1)]).all(|c| all.contains(&Some(*c))), "{all:?}");
    }

    const WIDTHS: [f32; COLUMNS] = [200.0, 100.0, 100.0, 150.0, 100.0, 200.0];

    fn old_heads(s: &(Option<(usize, bool)>, bool), ui: &mut Ui, r: Rect) -> Option<Head> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let _dark = dark_scope(true);
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, gy(0x242428));
        let mut done = None;
        let mut x = r.min.x;
        for (i, name) in ["Function", "Deck", "MIDI IN", "Type", "MIDI OUT", "Comment"].into_iter().enumerate() {
            let w = WIDTHS[i];
            let hr = Rect::from_min_size(pos2(x, r.min.y), vec2(w, 28.0));
            if crate::c_react::at(ui, hr, ui.id().with(i), sense(s.1)).clicked() {
                done = Some(Head::Sort(i));
            }
            p.rect_filled(Rect::from_min_size(pos2(x + w - 1.0, r.max.y - 18.0), vec2(1.0, 18.0)), 0.0, gy(0x404042));
            p.write(pos2(x + 4.0, r.center().y), Align2::LEFT_CENTER, name, jf(13.0), gy(0xC0C0C0));
            if let Some((_, asc)) = s.0.filter(|c| c.0 == i) {
                let c0 = pos2(x + w - 12.0, r.center().y);
                let d = if asc { -1.0 } else { 1.0 };
                p.add(Shape::convex_polygon(vec![c0 + vec2(-4.0, -2.5 * d), c0 + vec2(4.0, -2.5 * d), c0 + vec2(0.0, 2.5 * d)], gy(0xC0C0C0), Stroke::NONE));
            }
            x += w;
        }
        // (The edges came between the heads; the Tab key now goes past the heads first.)
        let mut x = r.min.x;
        for (i, w) in WIDTHS.into_iter().enumerate() {
            x += w;
            let edge = Rect::from_center_size(pos2(x - 0.5, r.center().y), vec2(6.0, 28.0));
            let e = crate::c_react::at(ui, edge, ui.id().with(("edge", i)), if s.1 { Sense::drag() } else { Sense::hover() });
            if e.dragged() && e.drag_delta().x != 0.0 {
                done = Some(Head::Width(i, (w + e.drag_delta().x).clamp(50.0, 400.0)));
            }
        }
        done
    }

    fn new_heads(s: &(Option<(usize, bool)>, bool), ui: &mut Ui, r: Rect) -> Option<Head> {
        let _dark = dark_scope(true);
        heads(ui, ui.id().with("heads"), r, &WIDTHS, s.0, s.1)
    }

    #[test]
    fn heads_as_before() {
        let aims = [60.0, 250.0, 350.0, 480.0, 600.0, 700.0].map(|x| vec2(x, 14.0));
        let all: Vec<_> = (0..40).flat_map(|seed| compare(seed, vec2(980.0, 28.0), &aims, |rng| (rng.gen_bool(0.7).then(|| (rng.gen_range(0..6), rng.gen())), rng.gen_bool(0.8)), old_heads, new_heads)).collect();
        assert!((0..COLUMNS).all(|n| all.contains(&Some(Head::Sort(n)))));
    }

    const COUNT: usize = 6;
    /// (first row, chosen, typed, can be used)
    type Table = (usize, usize, Option<(usize, usize)>, bool);

    fn cells(n: usize) -> ([String; COLUMNS], [bool; COLUMNS]) {
        let deck = n % 3 > 0;
        (["PlayPause".into(), if deck { "2".into() } else { String::new() }, "900B".into(), "Button".into(), if n % 2 == 0 { "900B".into() } else { String::new() }, "Play".into()], [false, deck, false, true, false, false])
    }

    fn old_rows(s: &Table, ui: &mut Ui, r: Rect) -> Option<Cell> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let _dark = dark_scope(true);
        let p = ui.painter().clone();
        let mut done = None;
        for i in 0..COUNT {
            let n = s.0 + i;
            let row = Rect::from_min_size(r.min + vec2(0.0, 22.0 * i as f32), vec2(r.width(), 22.0));
            let resp = crate::c_react::at(ui, row, ui.id().with(n), sense(s.3));
            p.rect_filled(row, 0.0, if s.1 == n { hex(0x352A79) } else if n % 2 == 1 { gy(0x131314) } else { gy(0x0A0A0B) });
            if resp.clicked() {
                done = Some(Cell { row: i, column: None, twice: false });
            }
            let (texts, lists) = cells(n);
            let mut x = row.min.x;
            for c in 0..COLUMNS {
                let cell = Rect::from_min_size(pos2(x, row.min.y), vec2(WIDTHS[c], 22.0));
                x += WIDTHS[c];
                p.rect_filled(Rect::from_min_size(pos2(cell.max.x - 1.0, cell.min.y), vec2(1.0, 22.0)), 0.0, WHITE.c().gamma_multiply(0.2));
                let cr = if matches!(c, 1 | 3) {
                    old_box(ui, cell.shrink(1.0), ("cell", n, c), &texts[c], false, s.3 && lists[c])
                } else if s.2 == Some((n, c)) {
                    continue;
                } else {
                    p.write(pos2(cell.min.x + 2.0, cell.center().y), Align2::LEFT_CENTER, &texts[c], jf(18.0), WHITE.c());
                    if c == 0 || !s.3 {
                        continue;
                    }
                    crate::c_react::at(ui, cell, ui.id().with(("cell", n, c)), Sense::click())
                };
                if cr.clicked() || cr.double_clicked() {
                    done = Some(Cell { row: i, column: Some(c), twice: cr.double_clicked() });
                }
            }
        }
        done
    }

    fn new_rows(s: &Table, ui: &mut Ui, r: Rect) -> Option<Cell> {
        let _dark = dark_scope(true);
        let all: Vec<_> = (s.0..s.0 + COUNT).map(|n| {
            let (cells, lists) = cells(n);
            Row { number: n, cells, lists, chosen: s.1 == n, typing: s.2.filter(|t| t.0 == n).map(|t| t.1) }
        }).collect();
        rows(ui, ui.id().with("rows"), r, &all, &WIDTHS, s.3).0
    }

    #[test]
    fn rows_as_before() {
        let aims: Vec<Vec2> = (0..COUNT).flat_map(|n| [60.0, 250.0, 350.0, 480.0, 600.0, 700.0, 900.0].map(|x| vec2(x, 22.0 * n as f32 + 11.0))).collect();
        let make = |rng: &mut StdRng| {
            let first = rng.gen_range(0..9);
            (first, first + rng.gen_range(0..8), rng.gen_bool(0.3).then(|| (first + rng.gen_range(0..COUNT), [2, 4, 5][rng.gen_range(0..3)])), rng.gen_bool(0.9))
        };
        let all: Vec<_> = (0..80).flat_map(|seed| compare(seed, vec2(970.0, 22.0 * COUNT as f32), &aims, make, old_rows, new_rows)).flatten().collect();
        assert!((0..COLUMNS).map(|c| Some(c).filter(|c| *c > 0)).all(|c| all.iter().any(|a| a.column == c)), "{all:?}");
    }

    fn old_items(s: &u8, ui: &mut Ui, r: Rect) -> Option<usize> {
        ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
        let _dark = dark_scope(true);
        ui.painter().rect_filled(r, 0.0, gy(0x202020));
        let mut done = None;
        for (n, name) in ["Deck", "Loop", "Cue"].into_iter().enumerate() {
            let row = Rect::from_min_size(r.min + vec2(0.0, 22.0 * n as f32), vec2(r.width(), 22.0));
            let resp = crate::c_react::at(ui, row, ui.id().with(n), Sense::click());
            if let Some(c) = crate::ui_feel::hover_fill(&resp, gy(0x555555)) {
                ui.painter().rect_filled(row, 0.0, c);
            }
            ui.painter().write(pos2(row.min.x + 10.0, row.center().y), Align2::LEFT_CENTER, name, jf(15.0), gy(0xEDEDED));
            if s >> n & 1 == 1 {
                let c = pos2(row.max.x - 10.0, row.center().y);
                ui.painter().add(Shape::convex_polygon(vec![c + vec2(-3.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-3.0, 4.0)], gy(0xEDEDED), Stroke::NONE));
            }
            if resp.clicked() {
                done = Some(n);
            }
        }
        done
    }

    fn new_items(s: &u8, ui: &mut Ui, r: Rect) -> Option<usize> {
        let _dark = dark_scope(true);
        ui.painter().rect_filled(r, 0.0, gy(0x202020));
        let all: Vec<_> = ["Deck", "Loop", "Cue"].into_iter().enumerate().map(|(n, name)| Item { name, opens: s >> n & 1 == 1, ..Default::default() }).collect();
        items(&mut ui.new_child(UiBuilder::new().max_rect(r)), 140.0, &all).0
    }

    #[test]
    fn items_as_before() {
        let aims = [0, 1, 2].map(|n| vec2(50.0, 11.0 + 22.0 * n as f32));
        let all: Vec<_> = (0..30).flat_map(|seed| compare(seed, vec2(190.0, 66.0), &aims, |rng| rng.gen_range(0..8), old_items, new_items)).collect();
        assert!((0..3).all(|n| all.contains(&Some(n))));
    }

    #[test]
    fn middle_of_an_item() {
        let at: Pos2 = item_at(Rect::from_min_size(crate::gui::pos2(10.0, 20.0), vec2(100.0, 66.0)), 1);
        assert_eq!(at, pos2(60.0, 53.0));
    }
}
