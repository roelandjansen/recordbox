//! What is over the enlarged waveform of a deck in PERFORMANCE, from the C library (c/ui/wave_marks.h): the slicer, ACT.
//! CENSOR, the ranges that Automix fades over, and the part that a capture takes, which can be dragged to the sampler or to
//! GROOVE CIRCUIT. Here is what they tell and do.

use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::{Area, Point};
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::pads::PadMode;
use crate::ui_perf_layouts as lay;
use crate::gui::{pos2, Pos2, Rect};
use crate::ui::Ui;

#[cfg(test)]
mod old;

const SLICES: usize = 8;

const NO_CUT: u32 = 1;
const CUT: u32 = 2;
const DRUMS: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    text: *const u8,
    length: usize,
}

/// Its end is not after its begin: there is none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Span {
    from: f64,
    to: f64,
}

impl From<Option<(f64, f64)>> for Span {
    fn from(s: Option<(f64, f64)>) -> Self {
        s.map_or(Span::default(), |(from, to)| Span { from, to })
    }
}

#[repr(C)]
struct RawMarks {
    down: bool,
    position: f64,
    scale: f64,
    slices: *const f64,
    slice: u32,
    again: bool,
    behind: f64,
    censored: *const Span,
    censored_count: usize,
    censors: bool,
    censor_from: f64,
    fade_in: Span,
    fade_out: Span,
    cuts: bool,
    cut: Span,
    drums: Span,
}

extern "C" {
    fn wave_marks_show(p: *mut RawPanel, r: Area, m: *const RawMarks) -> u32;
    fn wave_drag_place(mouse: Point, drums: bool) -> Area;
    fn wave_drag_show(p: *mut RawPanel, mouse: Point, drums: bool, s: RawText);
}

/// Where a waveform is, and its times.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wave {
    /// The time runs down, not to the right.
    pub down: bool,
    /// What is in its middle, in seconds.
    pub position: f64,
    /// Points per second.
    pub scale: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Marks {
    wave: Wave,
    slices: Option<[f64; SLICES + 1]>,
    /// The one that sounds.
    slice: Option<usize>,
    again: bool,
    behind: Option<f64>,
    censored: Vec<Span>,
    censors: bool,
    censor_from: Option<f64>,
    fade_in: Span,
    fade_out: Span,
    cuts: bool,
    cut: Span,
    drums: Span,
}

impl Marks {
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        let raw = RawMarks {
            down: self.wave.down,
            position: self.wave.position,
            scale: self.wave.scale,
            slices: self.slices.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            slice: self.slice.map_or(0, |n| n as u32 + 1),
            again: self.again,
            behind: self.behind.unwrap_or(-1.0),
            censored: self.censored.as_ptr(),
            censored_count: self.censored.len(),
            censors: self.censors,
            censor_from: self.censor_from.unwrap_or(-1.0),
            fade_in: self.fade_in,
            fade_out: self.fade_out,
            cuts: self.cuts,
            cut: self.cut,
            drums: self.drums,
        };
        show_in(ui, ui.id().with("wave_marks"), r, &Pictures::default(), |p, r| unsafe { wave_marks_show(p, r, &raw) }).0
    }
}

/// Over the waveform in `r` of deck `n`, which is the current one. After the waveform, so that a part is dragged and not the
/// waveform under it.
pub fn show(app: &mut App, ui: &Ui, r: Rect, n: u8, wave: Wave) {
    let mut now = Marks { wave, ..Default::default() };
    let pads = &app.pads.deck[usize::from(n.min(3))];
    let slicer = pads.slicer.active;
    if slicer {
        now.slices = Some(pads.slicer.b);
        (now.slice, now.again) = app.slicer_now();
        let state = app.player.state.lock();
        let rate = state.audio.as_ref().map_or(44100.0, |a| f64::from(a.sr));
        now.behind = state.pads.slicer.bg.map(|at| at / rate);
    }
    let censor = &pads.censor;
    now.censors = censor.on;
    // (With its pads, or while it is on.)
    if censor.on || app.pad_mode() == PadMode::ActiveCensor {
        now.censored = censor.regions.iter().map(|c| Span { from: c.a, to: c.b }).collect();
        now.censor_from = censor.pending_in;
    }
    [now.fade_in, now.fade_out] = app.automix_ranges(n.into()).map(Span::from);
    now.cuts = lay::capture_mode() && app.deck.audio.is_some();
    if now.cuts {
        now.cut = now.slices.map(|s| (s[0], s[SLICES])).or(app.loop_active()).into();
    }
    // (It takes only what can be let go on a slot of GROOVE CIRCUIT.)
    let clip = if app.gc.capture_on == Some(n) && lay::groove_row(app) > 0.0 { app.groove_selection(n) } else { None };
    now.drums = clip.as_ref().map(|c| (c.start, c.end)).into();
    match now.show(ui, r) {
        NO_CUT => app.toast_err("Invalid operation. Capture is available during Loop or Slicer performance."),
        CUT => lay::capture_begin(n, slicer),
        DRUMS => {
            if std::env::var_os("PREPDECK_SHOT_PLAYER").is_some() {
                eprintln!("gctest: picked range {:.9}..{:.9}", now.drums.from, now.drums.to);
            }
            app.gc.drag_capture = clip;
        }
        _ => {}
    }
}

/// A part that is dragged, at the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dragged {
    Loop,
    Slicer,
    Drums,
}

pub fn dragged(ctx: &crate::context::Context, mouse: Pos2, what: Dragged) {
    let layer = crate::gui::LayerId::new(crate::gui::Order::Tooltip, crate::gui::Id::new("wave_drag"));
    let ui = Ui::new(ctx.clone(), crate::gui::Id::new("wave_drag"), crate::gui::UiBuilder::new().layer_id(layer).max_rect(ctx.screen()));
    show_dragged(&ui, mouse, what);
}

fn show_dragged(ui: &Ui, mouse: Pos2, what: Dragged) {
    let text = match what {
        Dragged::Loop => "LOOP",
        Dragged::Slicer => "SLICER",
        Dragged::Drums => "",
    };
    let (at, drums) = (Point { x: mouse.x, y: mouse.y }, what == Dragged::Drums);
    let a = unsafe { wave_drag_place(at, drums) };
    let r = Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1));
    show_in(ui, ui.id().with("wave_drag"), r, &Pictures::default(), |p, _| unsafe { wave_drag_show(p, at, drums, RawText { text: text.as_ptr(), length: text.len() }) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::{compare, compare_in};
    use crate::gui::{vec2, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;

    const SIZE: Vec2 = vec2(700.0, 68.0);

    fn some(rng: &mut StdRng) -> Marks {
        let span = |rng: &mut StdRng, there: f64| {
            let from = rng.gen_range(0.0..24.0);
            if rng.gen_bool(there) { Span { from, to: from + rng.gen_range(0.2..12.0) } } else { Span::default() }
        };
        let (first, length) = (rng.gen_range(0.0..20.0), rng.gen_range(0.1..2.0));
        Marks {
            wave: Wave { down: false, position: 12.0, scale: rng.gen_range(20.0..200.0) },
            slices: rng.gen_bool(0.5).then(|| std::array::from_fn(|i| first + length * i as f64)),
            slice: rng.gen_bool(0.7).then(|| rng.gen_range(0..SLICES)),
            again: rng.gen(),
            behind: rng.gen_bool(0.5).then(|| rng.gen_range(0.0..24.0)),
            censored: (0..rng.gen_range(0..4)).map(|_| span(rng, 1.0)).collect(),
            censors: rng.gen(),
            censor_from: rng.gen_bool(0.3).then(|| rng.gen_range(0.0..24.0)),
            fade_in: span(rng, 0.3),
            fade_out: span(rng, 0.3),
            cuts: rng.gen_bool(0.6),
            cut: span(rng, 0.8),
            drums: span(rng, 0.3),
        }
    }

    // (On a ground, as there may be nothing.)
    fn ground(ui: &Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, crate::theme::WAVE_BG);
    }

    #[test]
    fn marks_as_before() {
        let aims: Vec<Vec2> = (0..12).map(|n| vec2(30.0 + 58.0 * n as f32, 34.0)).collect();
        let mut used = [0; 4];
        for seed in 0..160 {
            for n in compare_in(seed, SIZE, &aims, true, some, |s, ui, r| { ground(ui, r); old::marks(s, ui, r) }, |s, ui, r| { ground(ui, r); s.show(ui, r) }) {
                used[n as usize] += 1;
            }
        }
        println!("used {used:?}");
        assert!(used.iter().all(|n| *n > 20));
    }

    #[test]
    fn dragged_as_before() {
        for seed in 0..12 {
            let some = |rng: &mut StdRng| [Dragged::Loop, Dragged::Slicer, Dragged::Drums][rng.gen_range(0..3)];
            compare(seed, SIZE, &[vec2(100.0, 20.0)], some, |s, ui, r| old::dragged(ui, r.center(), *s), |s, ui, r| show_dragged(ui, r.center(), *s));
        }
    }
}
