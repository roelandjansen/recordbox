//! The column browser over the list of tracks, from the C library (c/ui/browse.h): genres, artists and albums. Here is what
//! a click does.

use crate::app::App;
use crate::c_controls::{area, Area};
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::c_area::ScrollArea;
use crate::gui::{pos2, vec2, Rect, Sense, UiBuilder, Vec2};
use crate::ui::Ui;

#[cfg(test)]
mod old;

const LISTS: usize = 3;

#[repr(C)]
struct RawRow {
    text: *const u8,
    length: usize,
    tracks: u32,
    chosen: bool,
}

extern "C" {
    fn browse_height() -> f32;
    fn browse_row_height() -> f32;
    fn browse_place(r: Area, list: u32) -> Area;
    fn browse_show(p: *mut RawPanel, r: Area);
    fn browse_rows_show(p: *mut RawPanel, r: Area, rows: *const RawRow, count: u32, first: u32) -> u32;
}

#[derive(Clone, Debug)]
struct Row {
    name: String,
    tracks: usize,
    chosen: bool,
}

/// `first`: the number of the first one. Returns that of the one that was clicked.
fn rows(ui: &Ui, r: Rect, first: usize, rows: &[Row]) -> Option<usize> {
    let raw: Vec<RawRow> = rows.iter().map(|r| RawRow { text: r.name.as_ptr(), length: r.name.len(), tracks: r.tracks as u32, chosen: r.chosen }).collect();
    let clicked = show_in(ui, ui.id().with("browse_rows"), r, &Pictures::default(), |p, r| unsafe { browse_rows_show(p, r, raw.as_ptr(), raw.len() as u32, first as u32) }).0;
    (clicked != u32::MAX).then_some(clicked as usize)
}

fn head(ui: &Ui, r: Rect) {
    show_in(ui, ui.id().with("browse"), r, &Pictures::default(), |p, r| unsafe { browse_show(p, r) });
}

fn place(r: Rect, list: usize) -> Rect {
    let a = unsafe { browse_place(area(r), list as u32) };
    Rect { min: pos2(a.x0, a.y0), max: pos2(a.x1, a.y1) }
}

/// At the top of `r`. Returns the place that it took.
pub fn show(app: &mut App, ui: &mut Ui, r: Rect) -> Rect {
    let r = Rect::from_min_size(r.min, vec2(r.width(), unsafe { browse_height() }));
    if app.list_dirty {
        app.rebuild_list();
    }
    head(ui, r);
    for i in 0..LISTS {
        // (With its own id: the rows of all lists have the same numbers.)
        let mut list = ui.new_child(UiBuilder::new().max_rect(place(r, i)).id_salt(("browse", i)));
        list.spacing_mut().item_spacing = Vec2::ZERO;
        let height = unsafe { browse_row_height() };
        let mut clicked = None;
        // The first row is for all of them.
        let row = |app: &App, n: usize| match n {
            0 => Row { name: "All".into(), tracks: app.colbrowse_values[i].iter().map(|v| v.1).sum(), chosen: app.colbrowse[i].is_none() },
            _ => {
                let (value, tracks) = &app.colbrowse_values[i][n - 1];
                let name = if value.is_empty() { format!("(No {})", ["genre", "artist", "album"][i]) } else { value.clone() };
                Row { name, tracks: *tracks, chosen: app.colbrowse[i].as_ref() == Some(value) }
            }
        };
        ScrollArea::vertical().id_salt(("colbrowse", i)).auto_shrink([false, false]).show_rows(&mut list, height, app.colbrowse_values[i].len() + 1, |ui, range| {
            let shown: Vec<Row> = range.clone().map(|n| row(app, n)).collect();
            let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), height * shown.len() as f32), Sense::hover());
            clicked = rows(ui, at, range.start, &shown);
        });
        if let Some(n) = clicked {
            app.colbrowse[i] = n.checked_sub(1).map(|n| app.colbrowse_values[i][n].0.clone());
            // Those at its right are chosen again.
            app.colbrowse[i + 1..].fill(None);
            app.list_dirty = true;
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use rand::rngs::StdRng;
    use rand::Rng;

    #[test]
    fn as_before() {
        let some = |rng: &mut StdRng| -> Vec<Row> {
            (0..6).map(|n| Row { name: ["Demo", "Äther", "All", "(No genre)", "Drum & Bass"][rng.gen_range(0..5)].into(), tracks: [1, 12, 4321][rng.gen_range(0..3)], chosen: n == 2 || rng.gen_bool(0.3) }).collect()
        };
        let aims: Vec<Vec2> = (0..6).map(|n| vec2(150.0, n as f32 * 16.0 + 8.0)).collect();
        let mut clicked = 0;
        for seed in 0..60 {
            let first = (seed as usize % 3) * 40;
            clicked += compare_in(seed, vec2(300.0, 96.0), &aims, true, some, |t, ui, r| old::rows(ui, r, first, t), |t, ui, r| rows(ui, r, first, t)).iter().flatten().count();
            compare_in(seed, vec2(700.0 + seed as f32 * 7.0, 150.0), &aims, true, |_| (), |_, ui, r| old::head(ui, r), |_, ui, r| head(ui, r));
        }
        assert!(clicked > 50, "{clicked}");
    }
}
