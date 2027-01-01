//! The panels of the windows. How the main one is divided is from the C library (c/ui/main_view.h).

use crate::input::Seen as _;
use crate::c_controls::{area, Area};
use crate::c_panel::rect;
use crate::context::Context;
use crate::gui::{Id, LayerId, Rect, UiBuilder};
use crate::ui::Ui;

/// See enum main_screen.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub enum Screen {
    Export,
    Performance,
    Edit,
}

#[repr(C)]
struct View {
    window: Area,
    screen: Screen,
    browse: bool,
    recorder: bool,
    recorder_export: bool,
    browser_only: bool,
    browser: bool,
    player: f32,
}

#[repr(C)]
struct Raw {
    menubar: Area,
    header: Area,
    recorder: Area,
    player: Area,
    browser: Area,
    footer: Area,
}

extern "C" {
    fn main_view_place(v: *const View, to: *mut Raw);
}

/// What decides on the panels.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub screen: Screen,
    /// PERFORMANCE: one of the layouts that are mostly browser.
    pub browse: bool,
    /// The recorder is open: in PERFORMANCE, in EXPORT.
    pub recorder: bool,
    pub recorder_export: bool,
    /// EXPORT without a player.
    pub browser_only: bool,
    /// EDIT: the browser shows as well.
    pub browser: bool,
    /// How high the players are.
    pub player: f32,
}

/// Where they are; None for one that does not show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    pub menubar: Rect,
    pub header: Rect,
    pub recorder: Option<Rect>,
    /// The players or the editor.
    pub player: Option<Rect>,
    pub browser: Rect,
    pub footer: Rect,
}

pub fn places(window: Rect, s: &State) -> Places {
    let v = View {
        window: area(window),
        screen: s.screen,
        browse: s.browse,
        recorder: s.recorder,
        recorder_export: s.recorder_export,
        browser_only: s.browser_only,
        browser: s.browser,
        player: s.player,
    };
    let mut to = std::mem::MaybeUninit::<Raw>::uninit();
    // SAFETY: C reads the one and fills all of the other.
    let to = unsafe {
        main_view_place(&v, to.as_mut_ptr());
        to.assume_init()
    };
    let shows = |r: Area| Some(rect(r)).filter(|r| r.height() > 0.0);
    Places {
        menubar: rect(to.menubar),
        header: rect(to.header),
        recorder: shows(to.recorder),
        player: shows(to.player),
        browser: rect(to.browser),
        footer: rect(to.footer),
    }
}

/// Shows a part of a window, behind all dialogs. It cannot draw outside of `clip`.
pub fn panel<R>(ctx: &Context, name: &str, r: Rect, clip: Rect, show: impl FnOnce(&mut Ui) -> R) -> R {
    let mut ui = Ui::new(ctx.clone(), Id::new((ctx.viewport_id(), name)), UiBuilder::new().layer_id(LayerId::background()).max_rect(r));
    ui.set_clip_rect(clip);
    show(&mut ui)
}

/// The content of a window that has only one panel.
pub fn whole<R>(ctx: &Context, show: impl FnOnce(&mut Ui) -> R) -> R {
    let r = ctx.screen();
    panel(ctx, "whole", r, r, show)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{CentralPanel, Frame, TopBottomPanel};
    use crate::gui::{Pos2, Vec2};
    use rand::{Rng, SeedableRng};

    /// With the panels of egui, as it was.
    fn old(ctx: &Context, s: &State) -> Places {
        let mut at = |panel: TopBottomPanel, h: f32| panel.exact_height(h).show_separator_line(false).frame(Frame::NONE).show(ctx, |ui| ui.max_rect()).inner;
        let menubar = at(TopBottomPanel::top("menubar"), 22.0);
        let header = at(TopBottomPanel::top("header"), 28.0);
        let (perf, edit) = (matches!(s.screen, Screen::Performance), matches!(s.screen, Screen::Edit));
        let foot = if perf { if s.browse || s.recorder { 26.0 } else { 28.0 } } else if edit { 28.0 } else { 26.0 };
        let footer = at(TopBottomPanel::bottom("footer"), foot);
        let recorder = (!perf && s.recorder_export).then(|| at(TopBottomPanel::top("recstrip"), 44.0));
        let player = if edit {
            let room = ctx.available_rect().height();
            Some(at(TopBottomPanel::top("edit_panel"), if s.browser { 293.0_f32.min(room) } else { room }))
        } else {
            (!s.browser_only || perf).then(|| at(TopBottomPanel::top("player"), s.player))
        };
        let browser = CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| ui.max_rect()).inner;
        Places { menubar: menubar.into(), header: header.into(), recorder: recorder.map(Into::into), player: player.map(Into::into), browser: browser.into(), footer: footer.into() }
    }

    #[test]
    fn as_before() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        for _ in 0..2000 {
            let s = State {
                screen: [Screen::Export, Screen::Performance, Screen::Edit][rng.gen_range(0..3)],
                browse: rng.gen(),
                recorder: rng.gen(),
                recorder_export: rng.gen(),
                browser_only: rng.gen_range(0..4) == 0,
                browser: rng.gen(),
                player: [58.0, 256.0, rng.gen_range(50.0..560.0)][rng.gen_range(0..3)],
            };
            let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(rng.gen_range(1100..2600) as f32, rng.gen_range(3000..6000) as f32 / 4.0));
            let mut seen = None;
            let input = crate::gui::RawInput { screen_rect: Some(window), ..Default::default() };
            drop(Context::default().run(input, |ctx| seen = Some(old(ctx, &s))));
            let (old, new) = (seen.unwrap(), places(window, &s));
            let pairs = [
                (Some(old.menubar), Some(new.menubar)),
                (Some(old.header), Some(new.header)),
                (old.recorder, new.recorder),
                (old.player, new.player),
                (Some(old.browser), Some(new.browser)),
                (Some(old.footer), Some(new.footer)),
            ];
            for (n, (a, b)) in pairs.into_iter().enumerate() {
                let same = match (a, b) {
                    (Some(a), Some(b)) => (a.min - b.min).length() < 0.04 && (a.max - b.max).length() < 0.04,
                    (a, b) => a.is_none() && b.is_none(),
                };
                assert!(same, "{n}: {a:?} {b:?}, {window:?} {s:?}");
            }
        }
    }
}
