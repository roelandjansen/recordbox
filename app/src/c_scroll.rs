//! The scroll bar at the right of the list of tracks, from the C library (c/ui/scroll.h).

use crate::keep::Keep as _;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::gui::Rect;
use crate::ui::Ui;

#[cfg(test)]
mod old;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Scroll {
    /// How much of its height is beside the names of the columns.
    pub top: f32,
    /// The height of what shows of the rows, and of all of them.
    pub shown: f32,
    pub all: f32,
    /// How far they are scrolled.
    pub at: f32,
    /// Where its handle is held.
    held: f32,
}

extern "C" {
    fn scroll_show(p: *mut RawPanel, r: Area, s: *mut Scroll) -> bool;
}

impl Scroll {
    pub fn new(top: f32, shown: f32, all: f32, at: f32) -> Scroll {
        Scroll { top, shown, all, at, held: 0.0 }
    }

    /// Returns how far the rows are to be scrolled, if the mouse has moved it.
    pub fn show(mut self, ui: &Ui, r: Rect) -> Option<f32> {
        let id = ui.id().with("list_scroll");
        self.held = ui.kept(|d| d.get(id)).unwrap_or(0.0);
        let moved = show_in(ui, id, r, &Pictures::default(), |p, r| unsafe { scroll_show(p, r, &mut self) }).0;
        ui.kept(|d| d.set(id, self.held));
        moved.then_some(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::gui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;

    /// (What moving it does is not as before: see c/tests/test_scroll.c.)
    #[test]
    fn as_before() {
        let some = |rng: &mut StdRng| {
            let all = [100.0, 288.0, 700.0, 90000.0][rng.gen_range(0..4)];
            Scroll::new(14.0, 288.0, all, rng.gen_range(0.0..1.0) * f32::max(all - 288.0, 0.0))
        };
        let aims: Vec<Vec2> = [30.0, 100.0, 170.0, 280.0].map(|y| vec2(6.0, y)).into();
        for seed in 0..60 {
            compare_in(seed, vec2(12.0, 314.0), &aims, true, some, |s, ui, r| old::show(s, ui, r), |s, ui, r| { s.show(ui, r); });
        }
    }
}
