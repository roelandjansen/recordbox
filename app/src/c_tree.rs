//! The rows of the trees of the browser, from the C library (c/ui/tree.h). What a click on one does is with each tree.

use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::gui::{vec2, Sense};
use crate::response::Response;
use crate::ui::Ui;

#[cfg(test)]
mod old;

/// Its control.
const ROW: u32 = 1;

/// What is before the name of a row.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TreeIcon {
    None,
    Note,
    Open,
    Closed,
    FolderOpen,
    FolderClosed,
    Playlist,
    Smart,
    Device,
    /// The CUE Analysis Playlist: its name stops before the [Start] button.
    CuePlaylist,
    AllSamples,
    Capture,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Branch,
    Collection,
    Column,
}

#[repr(C)]
struct RawRow {
    look: Look,
    sign: TreeIcon,
    indent: f32,
    name: *const u8,
    length: usize,
    count: i64,
    selected: bool,
    drags: bool,
}

extern "C" {
    fn tree_row_show(p: *mut RawPanel, r: Area, t: *const RawRow);
}

#[derive(Clone, Copy, Debug)]
struct Row<'a> {
    look: Look,
    sign: TreeIcon,
    indent: f32,
    name: &'a str,
    count: Option<usize>,
    selected: bool,
    drags: bool,
    height: f32,
}

impl Row<'_> {
    fn show(&self, ui: &mut Ui) -> Response {
        let (r, place) = ui.allocate_exact_size(vec2(ui.available_width(), self.height), Sense::hover());
        let raw = RawRow {
            look: self.look,
            sign: self.sign,
            indent: self.indent,
            name: self.name.as_ptr(),
            length: self.name.len(),
            count: self.count.map_or(-1, |c| c as i64),
            selected: self.selected,
            drags: self.drags,
        };
        let ((), controls) = show_in(ui, place.id.with("tree"), r, &Pictures::default(), |p, r| unsafe { tree_row_show(p, r, &raw) });
        if self.selected && self.look != Look::Column {
            // (It is seen while the keyboard is used.)
            crate::ui_feel::focus_row(ui, if self.look == Look::Collection { r.shrink2(vec2(1.0, 0.0)) } else { r }, true);
        }
        controls.get(ROW).cloned().unwrap_or(place)
    }
}

/// Each level of `depth` is further to the right.
pub(crate) fn tree_row(ui: &mut Ui, depth: usize, name: &str, count: Option<usize>, selected: bool, sign: TreeIcon, height: f32) -> Response {
    Row { look: Look::Branch, sign, indent: depth as f32 * 20.0, name, count, selected, drags: true, height }.show(ui)
}

/// Of the genres, artists and so on in the collection. `arrow`: whether what is in it shows.
pub(crate) fn collection_row(ui: &mut Ui, name: &str, arrow: Option<bool>, indent: f32, count: Option<usize>, selected: bool, height: f32) -> Response {
    let sign = match arrow {
        None => TreeIcon::None,
        Some(true) => TreeIcon::Open,
        Some(false) => TreeIcon::Closed,
    };
    Row { look: Look::Collection, sign, indent, name, count, selected, drags: false, height }.show(ui)
}

/// Of the view with a column for each level.
pub(crate) fn column_row(ui: &mut Ui, name: &str, sign: TreeIcon, count: Option<usize>, selected: bool) -> Response {
    Row { look: Look::Column, sign, indent: 0.0, name, count, selected, drags: false, height: 15.0 }.show(ui)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::gui::{Rect, Vec2};
    use crate::gui::UiBuilder;
    use rand::rngs::StdRng;
    use rand::Rng;
    use TreeIcon::*;

    const SIGNS: [TreeIcon; 12] = [None, Note, Open, Closed, FolderOpen, FolderClosed, Playlist, Smart, Device, CuePlaylist, AllSamples, Capture];

    fn as_before(look: Look, signs: &[TreeIcon]) {
        let some = |rng: &mut StdRng| -> Vec<Row<'static>> {
            (0..8)
                .map(|_| Row {
                    look,
                    sign: signs[rng.gen_range(0..signs.len())],
                    indent: if look == Look::Column { 0.0 } else { rng.gen_range(0..3) as f32 * 20.0 },
                    name: ["", "All Tracks", "Warehouse", "Äther", "2026"][rng.gen_range(0..5)],
                    count: rng.gen_bool(0.5).then(|| [0, 7, 345][rng.gen_range(0..3)]),
                    selected: rng.gen_bool(0.3),
                    drags: look == Look::Branch,
                    height: 16.0,
                })
                .collect()
        };
        // The rows from the top of `r`; returns those that were clicked.
        fn all(rows: &[Row], ui: &mut Ui, r: Rect, show: impl Fn(&Row, &mut Ui) -> Response) -> Vec<usize> {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(r));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            // (So that there is always something to see.)
            ui.painter().rect_filled(r, 0.0, crate::gui::Color32::from_rgb(9, 9, 9));
            rows.iter().enumerate().filter(|(_, row)| show(row, &mut ui).clicked()).map(|(n, _)| n).collect()
        }
        let mut pressed = 0;
        for seed in 0..80 {
            let size = vec2(240.0 + (seed * 37 % 200) as f32, 8.0 * 16.0);
            let aims: Vec<Vec2> = (0..8).map(|n| vec2(100.0, (n as f32 + 0.5) * 16.0)).collect();
            let used = compare_in(seed, size, &aims, true, some, |rows, ui, r| all(rows, ui, r, |row, ui| old::row(ui, row)), |rows, ui, r| all(rows, ui, r, |row, ui| row.show(ui)));
            pressed += used.iter().filter(|u| !u.is_empty()).count();
        }
        assert!(pressed > 100, "{pressed}");
    }

    #[test]
    fn branches_as_before() {
        as_before(Look::Branch, &SIGNS);
    }

    #[test]
    fn collection_as_before() {
        as_before(Look::Collection, &[None, Open, Closed]);
    }

    #[test]
    fn columns_as_before() {
        as_before(Look::Column, &[Note, FolderClosed, Playlist, Smart, CuePlaylist]);
    }
}
