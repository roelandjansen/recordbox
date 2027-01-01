//! The lists of the browser that have the same look, from the C library (c/ui/table.h): Automix, samples, the libraries of
//! other programs, files and recordings. What their rows do is with each list.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::ui_browser::{list_font, ROW_H};
use crate::c_area::ScrollArea;
use crate::gui::{vec2, Id, Rect, Sense, UiBuilder, Vec2};
use crate::ui::Ui;
use std::ops::Range;

#[cfg(test)]
mod old;

const MOST: usize = 9;

/// The lists whose columns are the same for everyone.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Automix,
    Samples,
    Source,
    Files,
    Device,
}

/// What a row shows in the column for signs.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sign {
    #[default]
    None,
    Deck1,
    Deck2,
    Deck1Plays,
    Deck2Plays,
    Once,
    Loop,
    Tick,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    text: *const u8,
    length: usize,
}

impl From<&str> for RawText {
    fn from(s: &str) -> Self {
        RawText { text: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawColumn {
    name: RawText,
    width: f32,
    right: bool,
}

#[repr(C)]
struct RawHead {
    title: RawText,
    note: RawText,
    room: f32,
    columns: *const RawColumn,
    column_count: u32,
    empty: RawText,
}

#[repr(C)]
struct RawRow {
    number: u32,
    sign: Sign,
    selected: bool,
    missing: bool,
}

#[repr(C)]
struct RawRows {
    rows: *const RawRow,
    count: u32,
    cells: *const RawText,
    columns: *const RawColumn,
    column_count: u32,
    sign_column: u32,
    drag: bool,
    height: f32,
    font: u32,
    size: f32,
}

extern "C" {
    fn table_columns(kind: Kind, width: f32, columns: *mut RawColumn) -> u32;
    fn table_place(r: Area) -> Area;
    fn table_head_show(p: *mut RawPanel, r: Area, t: *const RawHead);
    fn table_rows_show(p: *mut RawPanel, r: Area, t: *const RawRows);
}

#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    pub width: f32,
    /// Its texts are at its right.
    pub right: bool,
}

impl Column {
    fn raw(&self) -> RawColumn {
        RawColumn { name: self.name.as_str().into(), width: self.width, right: self.right }
    }
}

/// `width`: of the list.
pub fn columns(kind: Kind, width: f32) -> Vec<Column> {
    let mut raw = [RawColumn { name: "".into(), width: 0.0, right: false }; MOST];
    // SAFETY: there is room for the most that it has, and the names are constants of the C library.
    unsafe {
        let count = table_columns(kind, width, raw.as_mut_ptr()) as usize;
        raw[..count].iter().map(|c| Column { name: String::from_utf8_lossy(std::slice::from_raw_parts(c.name.text, c.name.length)).into(), width: c.width, right: c.right }).collect()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub sign: Sign,
    pub selected: bool,
    /// Its file is not there.
    pub missing: bool,
    /// One for each column.
    pub cells: Vec<String>,
}

/// How the rows look. `sign_column`: where their signs are, if they have them.
#[derive(Clone, Copy, Debug)]
struct Look {
    sign_column: Option<usize>,
    drag: bool,
    height: f32,
    size: f32,
    bold: bool,
}

fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

/// The title and the names of the columns; without columns only the title. `room`: at the right of the title, for a button.
/// `empty` shows if there are no rows. Returns where the rows go.
pub fn head(ui: &Ui, r: Rect, title: &str, room: f32, columns: &[Column], empty: Option<&str>) -> Rect {
    head_with(ui, r, title, "", room, columns, empty)
}

/// The same, with a text at the right of the title.
pub fn head_with(ui: &Ui, r: Rect, title: &str, note: &str, room: f32, columns: &[Column], empty: Option<&str>) -> Rect {
    let raw: Vec<RawColumn> = columns.iter().map(Column::raw).collect();
    let all = RawHead { title: title.into(), note: note.into(), room, columns: raw.as_ptr(), column_count: raw.len() as u32, empty: empty.unwrap_or_default().into() };
    show_in(ui, ui.id().with("table"), r, &Pictures::default(), |p, r| unsafe { table_head_show(p, r, &all) });
    let a = unsafe { table_place(area(r)) };
    Rect { min: (a.x0, a.y0).into(), max: (a.x1, a.y1).into() }
}

/// `rows`: those from number `first` on, from the top of `r`.
fn show(ui: &Ui, r: Rect, first: u32, columns: &[Column], rows: &[Row], look: &Look) -> Controls {
    let raw_columns: Vec<RawColumn> = columns.iter().map(Column::raw).collect();
    let raw: Vec<RawRow> = rows.iter().zip(first..).map(|(r, number)| RawRow { number, sign: r.sign, selected: r.selected, missing: r.missing }).collect();
    let cells: Vec<RawText> = rows.iter().flat_map(|r| {
        assert_eq!(r.cells.len(), columns.len());
        r.cells.iter().map(|c| c.as_str().into())
    }).collect();
    let all = RawRows {
        rows: raw.as_ptr(),
        count: raw.len() as u32,
        cells: cells.as_ptr(),
        columns: raw_columns.as_ptr(),
        column_count: columns.len() as u32,
        sign_column: look.sign_column.map_or(u32::MAX, |c| c as u32),
        drag: look.drag,
        height: look.height,
        font: look.bold as u32,
        size: look.size,
    };
    show_in(ui, ui.id().with("table_rows"), r, &Pictures::default(), |p, r| unsafe { table_rows_show(p, r, &all) }).1
}

/// Which rows a list has, and how.
pub struct Rows<'a> {
    /// Of the list: how far it is scrolled goes with it.
    pub id: Id,
    pub columns: &'a [Column],
    pub count: usize,
    /// Where their signs are, if they have them.
    pub sign_column: Option<usize>,
    pub drag: bool,
}

/// Shows rows in `place` and scrolls them. `row` makes the row with this index; `used` gets those that show, and their
/// controls: `Controls::get` with the index and one more.
pub fn rows(app: &mut App, ui: &mut Ui, place: Rect, all: &Rows, row: impl Fn(&App, usize) -> Row, used: impl FnOnce(&mut App, &mut Ui, Range<usize>, &Controls)) {
    let mut ui = ui.new_child(UiBuilder::new().max_rect(place).id_salt(all.id));
    ui.set_clip_rect(place.intersect(ui.clip_rect()));
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let look = Look { sign_column: all.sign_column, drag: all.drag, height: ROW_H, size: list_font(app).size, bold: app.prefs.browse_bold };
    ScrollArea::vertical().id_salt(all.id).auto_shrink([false, false]).show_rows(&mut ui, ROW_H, all.count, |ui, range| {
        let shown: Vec<Row> = range.clone().map(|n| row(app, n)).collect();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H * shown.len() as f32), Sense::hover());
        let controls = show(ui, r, range.start as u32 + 1, all.columns, &shown, &look);
        used(app, ui, range, &controls);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use rand::rngs::StdRng;
    use rand::Rng;
    use Sign::*;

    fn rows_as_before(kind: Kind, signs: &'static [Sign], sign_column: usize, first: &'static [u32]) {
        #[derive(Debug)]
        struct State {
            first: u32,
            rows: Vec<Row>,
            look: Look,
        }
        // (Not with the largest letters: the empty edge of some was cut off at the end of the row.)
        let some = |rng: &mut StdRng| {
            let first = first[rng.gen_range(0..first.len())];
            let rows = (0..8)
                .map(|n| Row {
                    sign: signs[rng.gen_range(0..signs.len())],
                    selected: rng.gen_bool(0.3),
                    missing: rng.gen_bool(0.2),
                    cells: columns(kind, 900.0)
                        .iter()
                        .enumerate()
                        .map(|(c, column)| match (c == sign_column, column.right) {
                            (true, _) => String::new(),
                            (_, true) if c == 0 => (first + n).to_string(),
                            (_, true) => ["", "99.50", "03:20"][rng.gen_range(0..3)].into(),
                            _ => ["", "Am", "Äther", "Dub"][rng.gen_range(0..4)].into(),
                        })
                        .collect(),
                })
                .collect();
            State { first, rows, look: Look { sign_column: Some(sign_column), drag: false, height: ROW_H, size: 10.5 + rng.gen_range(0..2) as f32, bold: rng.gen_bool(0.3) } }
        };
        let mut pressed = 0;
        for seed in 0..60 {
            let size: Vec2 = vec2(700.0 + (seed * 37 % 400) as f32, 8.0 * ROW_H);
            let aims: Vec<Vec2> = (0..8).map(|n| vec2(200.0, (n as f32 + 0.5) * ROW_H)).collect();
            let new = |s: &State, ui: &mut Ui, r: Rect| {
                let c = show(ui, r, s.first, &columns(kind, r.width()), &s.rows, &s.look);
                (s.first..s.first + 8).filter(|n| c.get(*n).unwrap().clicked()).collect::<Vec<_>>()
            };
            let old = |s: &State, ui: &mut Ui, r: Rect| old::rows(ui, r, s.first, &columns(kind, r.width()), &s.rows, &s.look);
            pressed += compare_in(seed, size, &aims, true, some, old, new).iter().filter(|p| !p.is_empty()).count();
        }
        assert!(pressed > 100, "{pressed}");
    }

    #[test]
    fn automix_as_before() {
        rows_as_before(Kind::Automix, &[None, None, Deck1, Deck2, Deck1Plays, Deck2Plays], 1, &[1, 98, 430]);
    }

    #[test]
    fn samples_as_before() {
        rows_as_before(Kind::Samples, &[None, Once, Loop], 1, &[1, 98, 430]);
    }

    #[test]
    fn sources_as_before() {
        rows_as_before(Kind::Source, &[None, Tick], 0, &[1, 98]);
    }

    #[test]
    fn heads_as_before() {
        #[derive(Debug)]
        struct State {
            kind: Kind,
            title: &'static str,
            only_title: bool,
        }
        let some = |rng: &mut StdRng| State { kind: [Kind::Samples, Kind::Source][rng.gen_range(0..2)], title: ["Sampler › Capture (3 Tracks)", "iTunes"][rng.gen_range(0..2)], only_title: rng.gen_bool(0.2) };
        for seed in 0..40 {
            let size = vec2(700.0 + (seed * 37 % 400) as f32, 100.0);
            let columns = |s: &State, r: Rect| if s.only_title { vec![] } else { columns(s.kind, r.width()) };
            compare_in(seed, size, &[vec2(50.0, 20.0)], true, some, |s, ui, r| old::head(ui, r, s.title, &columns(s, r)), |s, ui, r| { head(ui, r, s.title, 0.0, &columns(s, r), Option::None); });
        }
    }
}
