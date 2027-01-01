//! The top of the Automix playlist beside the list of tracks, from the C library (c/ui/automix.h). What its buttons do is in
//! ui_automix.rs.

use crate::c_controls::Area;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::gui::Rect;
use crate::ui::Ui;

#[cfg(test)]
mod old;

pub const START: u32 = 1;
pub const CLEAR: u32 = 2;
pub const SAVE: u32 = 3;
pub const SETTINGS: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// Of its tracks.
    pub count: u32,
    pub running: bool,
    pub tips: bool,
}

extern "C" {
    fn automix_place(r: Area) -> Area;
    fn automix_show(p: *mut RawPanel, r: Area, m: *const Head) -> u32;
}

fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

/// Where the rows go in the pane `r`.
pub fn place(r: Rect) -> Rect {
    let a = unsafe { automix_place(area(r)) };
    Rect { min: (a.x0, a.y0).into(), max: (a.x1, a.y1).into() }
}

/// Returns the button that was clicked, or 0.
pub fn head(ui: &Ui, r: Rect, m: &Head) -> (u32, Controls) {
    show_in(ui, ui.id().with("automix"), r, &Pictures::default(), |p, r| unsafe { automix_show(p, r, m) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::gui::vec2;
    use rand::rngs::StdRng;
    use rand::Rng;

    #[test]
    fn head_as_before() {
        let some = |rng: &mut StdRng| Head { count: [0, 1, 25, 1234][rng.gen_range(0..4)], running: rng.gen(), tips: false };
        let mut used = std::collections::BTreeSet::new();
        for seed in 0..60 {
            // (A narrower one cuts off its title, which ends with "…" now.)
            let size = vec2(340.0 + (seed * 53 % 500) as f32, 120.0 + (seed % 7 * 30) as f32);
            let x0 = size.x - 168.0;
            let aims = [11.0, 70.0, 110.0, 150.0].map(|x| vec2(x0 + x, 13.0));
            used.extend(compare_in(seed, size, &aims, true, some, |m, ui, r| old::head(m, ui, r), |m, ui, r| head(ui, r, m).0));
        }
        assert_eq!(used.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }
}
