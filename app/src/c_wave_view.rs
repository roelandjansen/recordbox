//! The enlarged waveform of a player: what belongs to it is from the C library (c/ui/wave_view.h). The waveform itself is
//! drawn in between by ui_wave.rs. Here is what it tells, and what the mouse does: it moves the track, a cue, or an end of
//! the loop, and changes the zoom.

use crate::wake::Again as _;
use crate::output::Output as _;
use crate::input::Seen as _;
use crate::app::{App, Deck};
use crate::c_controls::{area, Area, Point};
use crate::c_menu::RightMenu;
use crate::c_overview::{cues, phrases, Cue as Mark, Phrase, RawPhrase};
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::c_wave_marks::Wave;
use crate::model::{Cue, CueKind};
use crate::ui_perf_layouts::{span, zoom_step};
use crate::ui_wave::{Detail, Lane};
use crate::gui::{CursorIcon, Key, PointerButton, Pos2, Rect};
use crate::response::Response;
use crate::ui::Ui;
use std::sync::Arc;

#[cfg(test)]
mod old;

/// enum wave_form.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Both halves, with marks of the beats at the top and the bottom.
    Whole,
    /// The same with lines to set the beat grid by.
    Grid,
    /// The upper half, for the upper one of two decks that touch.
    Up,
    /// The lower half, for the lower one.
    Down,
    /// The time runs down.
    Upright,
}

/// enum wave_state.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Empty,
    Loads,
    Analyzes,
    Comes,
    Ready,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Beat {
    time: f64,
    bar: bool,
}

#[repr(C)]
struct RawView {
    form: Form,
    state: State,
    middle: f32,
    position: f64,
    scale: f64,
    length: f64,
    steps: bool,
    zero: f64,
    beats: *const Beat,
    beat_count: usize,
    count: *const u8,
    count_length: usize,
    loop_in: f64,
    loop_out: f64,
    edge: u32,
    cue: f64,
    cues: *const Mark,
    cue_count: usize,
    phrases: *const RawPhrase,
    phrase_count: usize,
    names: bool,
    vocals: *const u8,
    vocal_count: usize,
    vocal_step: f64,
}

const CONTROL: u32 = 1;

extern "C" {
    fn wave_view_back_show(p: *mut RawPanel, r: Area, v: *const RawView);
    fn wave_view_show(p: *mut RawPanel, r: Area, v: *const RawView);
    fn wave_view_cue_at(r: Area, v: *const RawView, at: Point) -> u32;
}

// SAFETY, for all calls of C here: `raw` keeps what it points to until they return.

#[derive(Clone, Debug)]
struct View {
    form: Form,
    state: State,
    /// Where it plays, across the window, or down.
    middle: f32,
    position: f64,
    /// Points per second.
    scale: f64,
    length: f64,
    /// It stands still.
    steps: bool,
    zero: f64,
    beats: Vec<Beat>,
    count: String,
    looped: Option<(f64, f64)>,
    /// The end of the loop that is being moved: 1 its begin, 2 its end.
    edge: u32,
    cue: f64,
    cues: Vec<Mark>,
    phrases: Vec<Phrase>,
    names: bool,
    vocals: Option<Arc<(f64, Vec<u8>)>>,
}

impl View {
    fn raw<R>(&self, f: impl FnOnce(&RawView) -> R) -> R {
        let phrases: Vec<_> = self.phrases.iter().map(RawPhrase::from).collect();
        let (vocal_step, vocals) = self.vocals.as_ref().map_or((0.0, &[][..]), |v| (v.0, &v.1[..]));
        let (loop_in, loop_out) = self.looped.unwrap_or_default();
        f(&RawView {
            form: self.form,
            state: self.state,
            middle: self.middle,
            position: self.position,
            scale: self.scale,
            length: self.length,
            steps: self.steps,
            zero: self.zero,
            beats: self.beats.as_ptr(),
            beat_count: self.beats.len(),
            count: self.count.as_ptr(),
            count_length: self.count.len(),
            loop_in,
            loop_out,
            edge: self.edge,
            cue: self.cue,
            cues: self.cues.as_ptr(),
            cue_count: self.cues.len(),
            phrases: phrases.as_ptr(),
            phrase_count: phrases.len(),
            names: self.names,
            vocals: vocals.as_ptr(),
            vocal_count: vocals.len(),
            vocal_step,
        })
    }

    fn back(&self, ui: &Ui, r: Rect) {
        self.raw(|raw| show_in(ui, ui.id().with("wave_back"), r, &Pictures::default(), |p, r| unsafe { wave_view_back_show(p, r, raw) }));
    }

    fn front(&self, ui: &Ui, r: Rect) -> Response {
        let controls = self.raw(|raw| show_in(ui, ui.id().with("wave_view"), r, &Pictures::default(), |p, r| unsafe { wave_view_show(p, r, raw) })).1;
        controls.get(CONTROL).cloned().expect("it always has its control")
    }

    /// The number of the cue whose mark is there.
    fn cue_at(&self, r: Rect, at: Pos2) -> Option<usize> {
        let n = self.raw(|raw| unsafe { wave_view_cue_at(area(r), raw, Point { x: at.x, y: at.y }) });
        (n != u32::MAX).then_some(n as usize)
    }

    fn upright(&self) -> bool {
        self.form == Form::Upright
    }

    /// Along the time.
    fn along(&self, at: Pos2) -> f32 {
        if self.upright() { at.y } else { at.x }
    }

    fn time(&self, along: f32) -> f64 {
        self.position + (along - self.middle) as f64 / self.scale
    }
}

/// The beats from the one time to the other.
fn beats(d: &Deck, from: f64, to: f64) -> Vec<Beat> {
    let first = d.beats.partition_point(|b| b.time < from);
    d.beats[first..].iter().take_while(|b| b.time <= to).map(|b| Beat { time: b.time, bar: b.beat == 1 }).collect()
}

/// Of bars and beats, or until the next memory cue.
fn count(app: &App, pos: f64) -> String {
    let (d, mode) = (&app.deck, app.prefs.beat_count_mode);
    if d.track.is_none() {
        return String::new();
    }
    if let (0, Some(first)) = (mode, d.grid.bar_origin) {
        return crate::player_ext::bars_from(&d.beats, pos, first);
    }
    let memory: Vec<f64> = if mode == 0 { vec![] } else { d.cues.iter().filter(|c| c.kind == CueKind::Memory).map(|c| c.start).collect() };
    crate::player_ext::beat_count_label(&d.beats, &memory, pos, mode)
}

/// `r`: from the marks of the beats at one side to those at the other; upright, all of its lane. `pos`: what plays, in
/// seconds. `off`: how far right of the middle that is.
pub fn show(app: &mut App, ui: &Ui, r: Rect, pos: f64, off: f32, form: Form) -> Wave {
    let upright = form == Form::Upright;
    let half = matches!(form, Form::Up | Form::Down);
    let seconds = span(app).unwrap_or_else(|| if upright { 2.0 } else { f64::from(app.prefs.export_zoom()) });
    let seconds = crate::ui_feel::zoom_span(ui, r, seconds) * crate::wave_drag::tempo_scale(app);
    // The single player's renderer takes its width from the viewport.
    // The playhead is drawn on the centre pixel of the one-point overlay.
    let single = !app.performance() && !half;
    let scale = if upright { f64::from(r.height()) } else { f64::from((if single { r.width() - 1. } else { r.width() }).max(1.)) } / seconds;
    let middle = if upright { r.center().y } else { r.center().x + off };
    let still = !app.performance() && !app.playing() && app.deck.drag_origin.is_none();
    // WidgetWaveView::calcImageTopPosition and drawBackgroundBeatGridGL.
    let offset = if still { ((pos * 1000.).trunc() * scale / 1000.).trunc() } else { pos * scale };
    let zero = f64::from(middle - if single { 0.5 } else { 0. }) - offset;
    if !upright {
        app.deck.detail_map = Some((r, pos, scale));
    }
    if app.loop_active().is_none() {
        app.deck.x.loop_adjust = 0;
        app.deck.x.adjust_drag = None;
    }

    let stems = app.stem_wave_shown();
    let d = &app.deck;
    let wave = d.x.stem_wave.as_ref().filter(|_| stems).map(|s| &s.1).or(d.wave.as_ref());
    let state = match (d.track, wave) {
        (None, _) => State::Empty,
        _ if app.stem_wave_preparing() => State::Comes,
        (_, Some(_)) => State::Ready,
        _ if d.loading.is_some() => State::Loads,
        _ => State::Analyzes,
    };
    let time = |along: f32| pos + (along - middle) as f64 / scale;
    let (first, last) = if upright { (r.min.y, r.max.y) } else { (r.min.x, r.max.x) };
    let view = View {
        form,
        state,
        middle,
        position: pos,
        scale,
        length: d.duration,
        steps: still && single,
        zero,
        beats: beats(d, time(first), time(last)),
        count: if upright { String::new() } else { count(app, pos) },
        looped: app.loop_active(),
        edge: match d.x.loop_adjust {
            0 => 0,
            1 => 1,
            _ => 2,
        },
        cue: d.cue_point,
        cues: cues(d),
        phrases: if app.prefs.phrase_enlarged { phrases(d) } else { vec![] },
        names: app.prefs.phrase_types_always,
        vocals: d.vocal.clone().filter(|_| app.prefs.vocal_enlarged),
    };

    view.back(ui, r);
    if state == State::Comes {
        // Empty while the waveform of the sounding parts is worked out.
        ui.ctx().again_after(std::time::Duration::from_millis(50));
    } else if let Some(w) = wave {
        let half_wave = half || app.prefs.wave_half;
        let full = if app.performance() || upright {
            // h_lane placed the beat marks 1 pt and 2.5 pt inside
            // the viewport. The native margins use the whole lane.
            crate::analysis::rb_wave::zoom::performance_span(if upright { r.width() } else { r.height() + 3.5 }, upright, half_wave)
        } else if half_wave {
            r.height() - 8.0
        } else {
            // PlayerWaveView removes two points from the panel and
            // keeps 42 pt inside the full image for labels and markers.
            r.height() + 23.0 - 42.0
        };
        let baseline = match (upright, half_wave) {
            (true, true) => r.max.x - 2.5,
            (true, false) => (r.min.x + 1.0 + r.max.x - 2.5) / 2.0,
            (false, true) if form == Form::Down => r.min.y,
            (false, true) => r.max.y,
            (false, false) => r.center().y + 0.5,
        };
        let around = match form {
            Form::Up => Rect::from_min_max(r.min - crate::gui::vec2(0.0, 27.0), r.max + crate::gui::vec2(0.0, 0.5)),
            Form::Down => Rect::from_min_max(r.min - crate::gui::vec2(0.0, 0.5), r.max + crate::gui::vec2(0.0, 27.0)),
            Form::Upright => r,
            _ => Rect::from_min_max(r.min - crate::gui::vec2(0.0, 20.0), r.max + crate::gui::vec2(0.0, 6.0)),
        };
        let lane = Lane { range: first..last, baseline, vertical: upright, half: half_wave, down: form == Form::Down, full, duration: d.duration, pps: scale, zero };
        Detail::new(w, app.prefs.wave_color, (!stems).then_some(d)).paint(&ui.painter_at(around), lane);
    }
    let resp = view.front(ui, r);
    if app.deck.audio.is_some() {
        buttons(app, ui, &resp, &view);
        drag(app, ui, &resp, &view, r);
        wheel(app, ui, &resp, &view);
    }
    Wave { down: upright, position: pos, scale }
}

/// The right one opens the menu, for the place that was clicked. With "Click on the waveform for PLAY and CUE" the left one
/// is PLAY/PAUSE and the right one CUE; the menu then opens with Alt, or from the ≡ menu for what plays.
fn buttons(app: &mut App, ui: &Ui, resp: &Response, v: &View) {
    let click_mode = app.prefs.wave_click_play_cue;
    let (alt, pressed, down) = ui.seen(|i| (i.modifiers.alt, i.pointer.button_pressed(PointerButton::Secondary), i.pointer.button_down(PointerButton::Secondary)));
    if resp.hovered() && pressed {
        if click_mode && !alt {
            app.deck.x.wave_cue_held = true;
            app.cue_down();
        } else if let Some(at) = resp.hover_pos() {
            app.deck.x.menu_time = Some(v.time(v.along(at)));
        }
    }
    if app.deck.x.wave_cue_held && !down {
        app.deck.x.wave_cue_held = false;
        app.cue_up();
    }
    if click_mode && resp.clicked() {
        app.play_pause();
    }
    if !click_mode || alt || resp.right_menu_open() {
        let t = app.deck.x.menu_time.unwrap_or(v.position);
        resp.right_menu(|ui| crate::ui_player2::wave_menu(app, ui, t));
    }
}

/// A mark of a cue moves the cue; elsewhere the track is moved, or the end of the loop that is chosen for that.
fn drag(app: &mut App, ui: &Ui, resp: &Response, v: &View, r: Rect) {
    let both_ways = if v.upright() { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal };
    let moved = f64::from(if v.upright() { resp.drag_delta().y } else { resp.drag_delta().x });
    let at = resp.interact_pointer_pos().map(|at| v.along(at));
    if app.deck.cue_drag.is_none() && resp.hover_pos().is_some_and(|at| v.cue_at(r, at).is_some()) {
        ui.ctx().cursor(both_ways);
    }
    if resp.drag_started() {
        // Where the button went down: a drag is only recognised after the pointer has
        // moved a few pixels, and the marker under the press is the one being dragged.
        let press = ui.seen(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
        let down = press.map_or(v.middle, |at| v.along(at));
        match (v.looped, v.edge) {
            (Some((a, _)), 1) => app.deck.x.adjust_drag = Some((down, a)),
            (Some((_, b)), 2) => app.deck.x.adjust_drag = Some((down, b)),
            _ => match press.and_then(|at| v.cue_at(r, at)).and_then(|n| app.deck.cues.get(n)).map(|c| (c.id, c.start)) {
                Some((id, start)) => app.deck.cue_drag = Some((id, app.deck.cues.clone(), v.time(down) - start)),
                None => crate::wave_drag::start(app, down, v.position, at.unwrap_or(down), moved as f32),
            },
        }
    }
    if let Some((id, _, grab)) = app.deck.cue_drag.clone() {
        ui.ctx().cursor(both_ways);
        if ui.seen(|i| i.key_pressed(Key::Escape)) {
            app.commit_cue_drag(true);
        } else if let (true, Some(at)) = (resp.dragged(), at) {
            let t = app.quantized(v.time(at) - grab);
            if let Some(c) = app.deck.cues.iter_mut().find(|c| c.id == id) {
                *c = moved_cue(c, t, v.length);
            }
        }
        if resp.drag_stopped() {
            app.commit_cue_drag(false);
        }
    } else if let Some((from, t)) = app.deck.x.adjust_drag {
        ui.ctx().cursor(both_ways);
        if let (true, Some(at)) = (resp.dragged(), at) {
            app.loop_adjust_to(t + (at - from) as f64 / v.scale);
        }
        if resp.drag_stopped() || !resp.dragged() {
            app.deck.x.adjust_drag = None;
        }
    } else if let (true, Some((from, t)), Some(at)) = (resp.dragged(), app.deck.drag_origin, at) {
        let dt = ui.seen(|i| i.unstable_dt) as f64;
        app.deck.x.scrub += crate::wave_drag::to(app, t - (at - from) as f64 / v.scale, -moved / v.scale, dt);
        ui.ctx().again();
    }
    if (resp.drag_stopped() || !ui.seen(|i| i.pointer.primary_down())) && app.deck.drag_origin.is_some() {
        app.deck.drag_origin = None;
        crate::wave_drag::end(app);
        if !app.playing() {
            let q = app.quantized(app.pos());
            app.deck.cue_point = q;
            app.seek(q);
        }
    }
}

/// It moves the track, and with Ctrl it changes the zoom.
fn wheel(app: &mut App, ui: &Ui, resp: &Response, v: &View) {
    if !resp.hovered() {
        return;
    }
    let (turned, zoom) = ui.seen(|i| (i.raw_scroll_delta, i.modifiers.command || i.modifiers.ctrl));
    if zoom && turned.y.abs() > 0.5 {
        zoom_step(app, if turned.y > 0.0 { -1 } else { 1 });
    } else if turned.x.abs() > 0.5 || turned.y.abs() > 0.5 {
        let d = if turned.x.abs() > turned.y.abs() { turned.x } else { turned.y };
        let t = v.position - d as f64 / v.scale;
        app.deck.x.scrub += t.clamp(0.0, v.length.max(0.0)) - app.pos();
        let was = app.pos();
        app.seek(t);
        crate::ui_feel::shift_pos(app, app.pos() - was);
    }
}

/// `c` moved to start at `t`: a loop keeps its length, and the cue stays inside the track.
fn moved_cue(c: &Cue, t: f64, duration: f64) -> Cue {
    let len = c.end.map(|e| e - c.start).filter(|l| *l > 0.0);
    let max = if duration > 0.0 { (duration - len.unwrap_or(0.0)).max(0.0) } else { f64::MAX };
    let start = t.clamp(0.0, max);
    Cue { start, end: match len { Some(l) => Some(start + l), None => c.end.map(|_| start) }, ..c.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_deck_side::tests::compare_in;
    use crate::gui::{vec2, Color32, Vec2};
    use rand::rngs::StdRng;
    use rand::Rng;

    fn some(rng: &mut StdRng, form: Form, long: f32) -> View {
        let scale = [12.0, 60.0, 150.0, 400.0][rng.gen_range(0..4)];
        let position = rng.gen_range(0.0..60.0);
        let steps = matches!(form, Form::Whole | Form::Grid) && rng.gen();
        let middle = 40.0 + long / 2.0;
        let from = position - middle as f64 / scale;
        let any = |rng: &mut StdRng| from + rng.gen_range(0.0..1.0) * 500.0 / scale;
        let colors = [Color32::from_rgb(200, 30, 90), Color32::from_rgb(40, 226, 20)];
        let cues = (0..5).map(|n| {
            let start = any(rng);
            Mark { start, end: if rng.gen() { start + rng.gen_range(0.0..4.0) } else { 0.0 }, letter: if rng.gen() { b'A' + n } else { 0 }, color: colors[rng.gen_range(0..2)] }
        });
        let cues = cues.collect();
        let mut at = from.max(0.0);
        let phrases = (0..4).map(|n| {
            let start = at;
            at += rng.gen_range(0.2..200.0) / scale;
            Phrase { start, end: at, color: colors[n % 2], name: ["Intro", "Up 2", "Chorus 1"][n % 3] }
        });
        let phrases = phrases.collect();
        View {
            form,
            state: [State::Empty, State::Loads, State::Analyzes, State::Comes, State::Ready, State::Ready, State::Ready][rng.gen_range(0..7)],
            middle,
            position,
            scale,
            length: 70.0,
            steps,
            zero: f64::from(middle) - 0.5 - position * scale,
            beats: (0..30).map(|n| Beat { time: from + (n as f64 * 23.7 + 3.1) / scale, bar: n % 4 == 1 }).collect(),
            count: ["1.1", "-12.3", ""][rng.gen_range(0..3)].into(),
            looped: rng.gen::<bool>().then(|| { let a = any(rng); (a, a + 90.0 / scale) }),
            edge: rng.gen_range(0..3),
            cue: any(rng),
            cues,
            phrases,
            names: rng.gen(),
            vocals: rng.gen::<bool>().then(|| Arc::new((0.37, (0..180).map(|_| rng.gen_range(0..6)).collect()))),
        }
    }

    #[test]
    fn as_before() {
        let mut found = 0;
        for seed in 0..100 {
            let form = [Form::Whole, Form::Grid, Form::Up, Form::Down, Form::Upright][seed as usize % 5];
            let (size, long) = if form == Form::Upright { (vec2(96.0, 400.0), 400.0) } else { (vec2(480.0, 90.0), 480.0) };
            let aims: Vec<Vec2> = if form == Form::Upright {
                (0..12).flat_map(|n| [6.0, 48.0, 88.0].map(|x| vec2(x, n as f32 * 33.0))).collect()
            } else {
                (0..12).flat_map(|n| [-4.0, 45.0, 82.0].map(|y| vec2(n as f32 * 40.0, y))).collect()
            };
            let hits = compare_in(seed, size, &aims, true, |rng| some(rng, form, long), |v, ui, r| {
                // (Otherwise egui leaves out what is just outside, with its soft edge, which can show.)
                ui.ctx().tessellation_options_mut(|o| o.coarse_tessellation_culling = false);
                old::show(v, ui, r);
                ui.ctx().input(|i| i.pointer.latest_pos()).and_then(|at| old::cue_at(v, r, at.into()))
            }, |v, ui, r| {
                v.back(ui, r);
                v.front(ui, r);
                ui.ctx().input(|i| i.pointer.latest_pos()).and_then(|at| v.cue_at(r, at.into()))
            });
            found += hits.iter().flatten().count();
        }
        assert!(found > 100, "{found}");
    }

    #[test]
    fn moved_cues_keep_loop_length_and_stay_in_the_track() {
        let cue = |start: f64, end: Option<f64>| Cue { id: 1, track_id: 1, kind: CueKind::Hot, slot: 0, start, end, color: 0, comment: String::new(), active_loop: false };
        let l = cue(10.0, Some(14.0));
        let m = moved_cue(&l, 20.0, 100.0);
        assert_eq!((m.start, m.end), (20.0, Some(24.0)));
        // A loop can't run past the end, and nothing goes before 0.
        assert_eq!(moved_cue(&l, 99.0, 100.0).start, 96.0);
        assert_eq!(moved_cue(&l, -3.0, 100.0).start, 0.0);
        assert_eq!(moved_cue(&cue(5.0, None), 7.5, 100.0).end, None);
        assert_eq!(moved_cue(&cue(5.0, Some(5.0)), 8.0, 100.0).end, Some(8.0));
    }
}
