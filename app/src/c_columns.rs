//! The names of the columns over the list of tracks, from the C library (c/ui/columns.h). Here is what a click, moving a
//! column and a new width do.

use crate::output::Output as _;
use crate::app::{App, Col};
use crate::c_controls::Area;
use crate::c_draw::Draw;
use crate::c_menu::RightMenu;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::theme::BLUE;
use crate::ui_browser::col_width;
use crate::gui::{pos2, vec2, Rect, Sense};
use crate::ui::Ui;

#[cfg(test)]
mod old;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    text: *const u8,
    length: usize,
}

#[repr(C)]
struct RawItem {
    id: u32,
    name: RawText,
    width: f32,
}

#[repr(C)]
struct RawColumns {
    items: *const RawItem,
    count: u32,
    sorted: u32,
    rising: bool,
    attributes: bool,
    filtered: bool,
}

const NONE: u32 = u32::MAX;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Use {
    clicked: u32,
    filter: bool,
    moved: u32,
    before: u32,
    marked: u32,
    mark: f32,
    resized: u32,
    width: f32,
    resize_done: u32,
    over_edge: bool,
    edge: f32,
    edge_shows: f32,
}

extern "C" {
    fn columns_height() -> f32;
    fn columns_control(id: u32) -> u32;
    #[cfg(test)]
    fn columns_edge(id: u32) -> u32;
    fn columns_show(p: *mut RawPanel, r: Area, c: *const RawColumns) -> Use;
}

#[derive(Clone, Debug)]
struct Columns {
    /// Each with its width. The first one is that of the attributes.
    items: Vec<(Col, f32)>,
    sorted: Col,
    rising: bool,
    /// The list can be filtered by them, and is.
    attributes: bool,
    filtered: bool,
}

impl Columns {
    fn show(&self, ui: &Ui, r: Rect) -> (Use, Controls) {
        let items: Vec<RawItem> = self.items.iter().map(|(c, width)| RawItem { id: *c as u32, name: RawText { text: c.label().as_ptr(), length: c.label().len() }, width: *width }).collect();
        let raw = RawColumns {
            items: items.as_ptr(),
            count: items.len() as u32,
            sorted: self.items.iter().skip(1).position(|c| c.0 == self.sorted).map_or(NONE, |i| i as u32 + 1),
            rising: self.rising,
            attributes: self.attributes,
            filtered: self.filtered,
        };
        show_in(ui, ui.id().with("columns"), r, &Pictures::default(), |p, r| unsafe { columns_show(p, r, &raw) })
    }
}

/// Puts `c` in front of `before`, or at the end.
fn put_before(columns: &mut Vec<Col>, c: Col, before: Option<Col>) {
    columns.retain(|x| *x != c);
    let at = before.and_then(|b| columns.iter().position(|x| *x == b)).unwrap_or(columns.len());
    columns.insert(at, c);
}

/// Takes a row of the width `w` in `ui`. `columns`: with that of the attributes first. The list goes down to `bottom`.
pub fn show(app: &mut App, ui: &mut Ui, w: f32, columns: &[Col], bottom: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(w, unsafe { columns_height() }), Sense::hover());
    let names = Columns {
        items: columns.iter().map(|c| (*c, col_width(app, *c))).collect(),
        sorted: app.prefs.sort_col,
        rising: app.prefs.sort_asc,
        attributes: crate::ui_edit::attributes_available(app),
        filtered: app.edit.attr_filter.is_some(),
    };
    let (u, controls) = names.show(ui, r);
    let column = |i: u32| columns.get(i as usize).copied();
    if u.marked != NONE {
        let x = crate::ui_feel::slide_x(ui.id().with("col_drop"), u.mark);
        ui.painter().straight(pos2(x, r.min.y), pos2(x, r.max.y + 4.0), 2.0, BLUE);
        crate::ui_feel::column_guide(ui, x, r.max.y, bottom, 1.0);
    }
    if u.over_edge {
        ui.ctx().cursor(crate::gui::CursorIcon::ResizeHorizontal);
    }
    crate::ui_feel::column_guide(ui, u.edge - 0.5, r.min.y, bottom, u.edge_shows);
    if let Some(c) = column(u.moved) {
        put_before(&mut app.prefs.columns, c, column(u.before));
        app.save_prefs();
    }
    if let Some(c) = column(u.resized) {
        app.prefs.widths.insert(c.key(), u.width);
    }
    if column(u.resize_done).is_some() {
        app.save_prefs();
    }
    if let Some(c) = column(u.clicked) {
        if app.prefs.sort_col == c {
            app.prefs.sort_asc = !app.prefs.sort_asc;
        } else {
            app.prefs.sort_col = c;
            app.prefs.sort_asc = !matches!(c, Col::DateAdded | Col::Rating);
        }
        app.list_dirty = true;
        app.save_prefs();
    }
    for c in columns {
        if let Some(resp) = controls.get(unsafe { columns_control(*c as u32) }) {
            resp.right_menu(|ui| crate::ui_library_ext::header_menu(app, ui, *c));
        }
    }
    if names.attributes {
        crate::ui_edit::attribute_list(app, ui, u.filter, Rect::from_min_size(r.min, vec2(30.0, r.height())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::gui::Vec2;
    use rand::rngs::StdRng;
    use rand::Rng;
    use std::collections::BTreeSet;

    #[test]
    fn as_before() {
        const ALL: [Col; 6] = [Col::Title, Col::Artist, Col::Genre, Col::Bpm, Col::Key, Col::Time];
        let some = |rng: &mut StdRng| {
            // Where a name is stays the same, as the mouse goes for that.
            let items = std::iter::once((Col::Status, 60.0)).chain(ALL.iter().enumerate().map(|(i, c)| (*c, 90.0 + 7.0 * i as f32))).collect();
            Columns { items, sorted: ALL[rng.gen_range(0..ALL.len())], rising: rng.gen(), attributes: rng.gen(), filtered: rng.gen() }
        };
        let aims: Vec<Vec2> = [15.0, 45.0, 100.0, 150.0, 190.0, 247.0, 300.0, 351.0, 400.0, 462.0, 520.0].map(|x| vec2(x, 7.0)).into();
        let (mut clicked, mut filter, mut resized) = (BTreeSet::new(), 0, 0);
        for seed in 0..90 {
            for u in compare_in(seed, vec2(760.0, 14.0), &aims, true, some, |t, ui, r| old::show(t, ui, r), |t, ui, r| {
                let u = t.show(ui, r).0;
                (u.clicked, u.filter, (u.resized != NONE).then_some((u.resized, u.width)), u.resize_done, u.over_edge)
            }) {
                clicked.insert(u.0);
                filter += u32::from(u.1);
                resized += u32::from(u.2.is_some());
            }
        }
        assert!(clicked.len() >= 5 && filter > 3 && resized > 3, "{clicked:?} {filter} {resized}");
    }

    #[test]
    fn puts_columns() {
        let moved = |c, before| {
            let mut all = vec![Col::Title, Col::Artist, Col::Bpm, Col::Key];
            put_before(&mut all, c, before);
            all
        };
        assert_eq!(moved(Col::Title, Some(Col::Key)), [Col::Artist, Col::Bpm, Col::Title, Col::Key]);
        assert_eq!(moved(Col::Key, Some(Col::Title)), [Col::Key, Col::Title, Col::Artist, Col::Bpm]);
        assert_eq!(moved(Col::Title, None), [Col::Artist, Col::Bpm, Col::Key, Col::Title]);
    }
}
