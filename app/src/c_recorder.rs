//! The strip with which one records, from the C library (c/ui/recorder.h). Here is only what it tells, and the list.

use crate::input::Seen as _;
use crate::app::App;
use crate::c_controls::Area;
use crate::c_menu::Items;
use crate::c_panel::{show_in, Controls, Pictures, RawPanel};
use crate::c_tip::Tips;
use crate::recorder as rec;
#[cfg(test)]
use crate::gui::Color32;
use crate::gui::Rect;
use crate::ui::Ui;

const SOURCE: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Recorder {
    /// In EXPORT it is larger.
    wide: bool,
    lit: bool,
    tips: bool,
    level: f32,
    shown: [u32; 2],
    held: [u32; 2],
    recorded: u64,
    left: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Use {
    level: f32,
    level_set: bool,
    pressed: bool,
}

extern "C" {
    fn recorder_show(p: *mut RawPanel, r: Area, rec: *const Recorder) -> Use;
    #[cfg(test)]
    fn recorder_segment(n: u32) -> Color32;
}

#[cfg(test)]
/// The colour of a segment of the level indicator, from 0 to 87.
pub fn segment_color(n: usize) -> Color32 {
    // SAFETY: it only calculates.
    unsafe { recorder_segment(n as u32) }
}

impl Recorder {
    fn show(&self, ui: &Ui, r: Rect) -> (Use, Controls) {
        // SAFETY: it lives until C returns.
        show_in(ui, ui.id().with("recorder"), r, &Pictures::default(), |p, r| unsafe { recorder_show(p, r, self) })
    }
}

/// `r`: the row of EXPORT, or that under the decks, where it is at the right.
pub fn strip(app: &mut App, ui: &mut Ui, r: Rect) {
    let now = ui.seen(|i| i.time);
    let recording = app.rec.recording();
    let recorded = if recording { rec::engine().elapsed() as u64 } else { 0 };
    let level = app.rec_level();
    let (shown, held) = app.rec.segments(now);
    let strip = Recorder {
        wide: !app.performance(),
        lit: recording || app.rec.blinks(),
        tips: app.prefs.tooltips,
        level,
        shown,
        held,
        recorded,
        left: rec::remaining_secs(recorded, app.rec.free),
    };
    let (done, controls) = strip.show(ui, r);
    if done.level != level {
        *(if strip.wide { &mut app.prefs.rec.level_export } else { &mut app.prefs.rec.level }) = done.level;
    }
    if done.level_set {
        app.save_prefs();
    }
    if done.pressed {
        app.rec_button();
    }
    let Some(source) = controls.get(SOURCE) else { return };
    crate::ui_browser::dropdown(ui, source, "recsrcpop", |ui| {
        if ui.item_on(true, "Master Out").clicked() {
            crate::c_list::close(ui.ctx());
        }
        // rekordbox lists these with DJ hardware that has the inputs.
        for name in ["Channel1", "Channel2", "Channel3", "Channel4", "MIC"] {
            ui.item_on_if(false, false, name).tip_disabled("Needs DJ hardware with this input; recordbox records its own master output.");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::theme::{caps, gy, rb, BG2, WHITE};
    use crate::ui_feel::{hl, hot_col};
    use crate::gui::{pos2, vec2, Align2, Pos2, Stroke};
    use crate::gui::Sense;
    use crate::gui::{Event, Modifiers, PointerButton, RawInput, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    fn old_colors() -> Vec<Color32> {
        let stops = [(0.0, [5.0, 153.0, 66.0]), (44.0, [10.0, 153.0, 65.0]), (70.0, [224.0, 143.0, 0.0]), (78.0, [224.0, 143.0, 0.0]), (87.0, [196.0, 12.0, 10.0])];
        (0..88)
            .map(|k| {
                let x = k as f32;
                let i = stops.iter().rposition(|s| s.0 <= x).unwrap_or(0).min(stops.len() - 2);
                let t = ((x - stops[i].0) / (stops[i + 1].0 - stops[i].0)).clamp(0.0, 1.0);
                let c: Vec<u8> = (0..3).map(|j| (stops[i].1[j] + (stops[i + 1].1[j] - stops[i].1[j]) * t) as u8).collect();
                Color32::from_rgb(c[0], c[1], c[2])
            })
            .collect()
    }

    #[test]
    fn colors_run_from_green_to_red() {
        let c: Vec<Color32> = (0..88).map(segment_color).collect();
        assert_eq!(c, old_colors());
        assert!(c[0].g() > c[0].r() && c[87].r() > c[87].g());
    }

    /// As it was drawn before. Also whether the list opens.
    fn old(s: &Recorder, ui: &Ui, row: Rect) -> (Use, bool) {
        let p = ui.painter();
        let mut done = Use { level: s.level, ..Default::default() };
        let o = pos2(row.max.x - 10.0 - if s.wide { 438.0 } else { 344.0 }, row.min.y);
        if s.wide {
            p.rect_filled(row, 0.0, BG2);
        }
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(o.x + x, o.y + y), vec2(w, h));
        let b: [Rect; 7] = if s.wide {
            [at(0.0, 14.0, 88.0, 18.0), at(112.0, 14.0, 24.0, 24.0), at(141.0, 18.0, 80.0, 11.0), at(245.0, 6.0, 32.0, 32.0), at(301.0, 12.0, 70.0, 20.0), at(373.0, 16.0, 9.0, 15.0), at(384.0, 16.0, 54.0, 15.0)]
        } else {
            [at(0.0, 10.0, 88.0, 18.0), at(98.0, 10.0, 24.0, 24.0), at(127.0, 15.0, 80.0, 9.0), at(217.0, 9.0, 21.0, 19.0), at(243.0, 13.0, 50.0, 14.0), at(295.0, 15.0, 7.0, 11.0), at(304.0, 15.0, 40.0, 11.0)]
        };
        let src = crate::c_react::at(ui, b[0], ui.id().with("recsrc"), Sense::click());
        p.write(pos2(b[0].min.x + 6.0, b[0].center().y + 0.25), Align2::LEFT_CENTER, "Master Out", caps(11.75), WHITE.c());
        let cc = pos2(b[0].max.x - 4.25, b[0].center().y + 0.25);
        p.add(crate::gui::old::Shape::line(vec![cc + vec2(-3.6, -2.0), cc + vec2(0.0, 2.0), cc + vec2(3.6, -2.0)], Stroke::new(1.0_f32, WHITE)));
        let kc = b[1].center();
        let kresp = crate::c_react::at(ui, b[1], ui.id().with("reclevel"), Sense::click_and_drag());
        if kresp.double_clicked() {
            done.level = 0.0;
        } else if kresp.dragged() {
            done.level = (s.level - kresp.drag_delta().y / 75.0).clamp(-1.0, 1.0);
        }
        let ang = |x: f32| (-225.0 + 270.0 * x).to_radians();
        let ring: Vec<Pos2> = (0..=36).map(|i| kc + vec2(ang(i as f32 / 36.0).cos(), ang(i as f32 / 36.0).sin()) * 8.75).collect();
        p.add(crate::gui::old::Shape::line(ring, Stroke::new(2.5_f32, hot_col(&kresp, gy(0x323232), gy(0x464646)))));
        let a = ang((done.level + 1.0) / 2.0);
        p.line_segment([kc + vec2(a.cos(), a.sin()) * 5.5, kc + vec2(a.cos(), a.sin()) * 10.0], Stroke::new(2.0_f32, WHITE));
        done.level_set = kresp.drag_stopped() || kresp.double_clicked();
        let (bar_h, cols) = (if s.wide { 4.0 } else { 3.0 }, old_colors());
        for c in 0..2 {
            let br = Rect::from_min_size(pos2(b[2].min.x, if c == 0 { b[2].min.y } else { b[2].max.y - bar_h }), vec2(b[2].width(), bar_h));
            p.rect_filled(br, 0.0, gy(0x323232));
            let (lit, held, seg) = (s.shown[c] as usize, s.held[c] as usize, br.width() / 88.0);
            let mut bars = crate::ui_kit::Bars::new();
            let held = (held > lit).then(|| held - 1);
            for k in (0..lit).chain(held) {
                bars.rect(Rect::from_min_size(pos2(br.min.x + k as f32 * seg, br.min.y), vec2(seg, bar_h)), cols[k]);
            }
            bars.paint(p);
        }
        let rresp = crate::c_react::at(ui, b[3], ui.id().with("recbtn"), Sense::click());
        let k = (b[3].width() / 21.0).min(b[3].height() / 19.0);
        let tile = Rect::from_center_size(b[3].center(), vec2(21.0 * k, 19.0 * k));
        let red = Color32::from_rgb(200, 0, 0);
        p.rect_filled(tile, 2.0 * k, if s.lit { red } else { hl(&rresp, gy(0x292929), gy(0x343434)) });
        p.circle_filled(tile.center() + vec2(0.0, -0.5 * k), 5.0 * k, if s.lit { gy(0xAFAFAF) } else { red });
        done.pressed = rresp.clicked();
        let grey = gy(0x878787);
        let (f_el, f_sl, f_re) = if s.wide { (rb(17.0), rb(12.5), rb(13.4)) } else { (rb(9.0), rb(9.0), rb(9.0)) };
        p.write(pos2(b[4].max.x + 0.25, b[4].center().y + 0.25), Align2::RIGHT_CENTER, rec::hms(s.recorded), f_el, if s.wide { grey } else { WHITE.c() });
        p.write(pos2(b[5].center().x - 0.5, b[5].center().y + 0.25), Align2::CENTER_CENTER, "/", f_sl, grey);
        p.write(pos2(b[6].min.x, b[6].center().y + 0.25), Align2::LEFT_CENTER, rec::hms(s.left), f_re, grey);
        (done, src.clicked())
    }

    /// The same mouse on the old and the new one: triangles, letters, clicks, the knob.
    #[test]
    fn same_as_before() {
        let (mut pressed, mut opened, mut turned, mut set, mut triangles, mut letters) = (0, 0, 0, 0, 0, 0);
        for seed in 0..200 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let wide = rng.gen();
            let s = Recorder {
                wide,
                lit: rng.gen(),
                tips: false,
                level: [0.0, -1.0, 1.0, rng.gen_range(-1.0..1.0)][rng.gen_range(0..4)],
                shown: [0; 2].map(|_| [0, 88, rng.gen_range(0..89)][rng.gen_range(0..3)]),
                held: [0; 2].map(|_| [0, rng.gen_range(0..89)][rng.gen_range(0..2)]),
                recorded: [0, rng.gen_range(0..10_800)][rng.gen_range(0..2)],
                left: [10_800, rng.gen_range(0..400_000)][rng.gen_range(0..2)],
            };
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(700.0..1800.0));
            let row = Rect::from_min_size(pos2(0.0, rng.gen_range(0.0..30.0)), vec2(width, 44.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            let mut levels = [s.level; 2];
            for step in 0..14 {
                let left = width - 10.0 - if wide { 438.0 } else { 344.0 };
                let x = left + [rng.gen_range(-20.0..340.0), if wide { 124.0 } else { 110.0 } + rng.gen_range(-13.0..13.0)][rng.gen_range(0..2)];
                let at = pos2(x, row.min.y + rng.gen_range(4.0..40.0));
                let click = |at, pressed| Event::PointerButton { pos: at, button: if step % 5 == 4 { PointerButton::Secondary } else { PointerButton::Primary }, pressed, modifiers: Modifiers::NONE };
                let mut events = vec![vec![Event::PointerMoved(at)], vec![click(at, true)], vec![click(at, false)]];
                match step % 3 {
                    0 => events.extend([vec![click(at, true)], vec![click(at, false)]]),
                    1 => {
                        let to = at + vec2(rng.gen_range(-20.0..20.0), rng.gen_range(-60.0..60.0));
                        events.splice(2..3, [vec![Event::PointerMoved(at.lerp(to, 0.4))], vec![Event::PointerMoved(to)], vec![click(to, false)]]);
                    }
                    _ => {}
                }
                for (n, events) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 100.0))),
                            window: ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() },
                            time: Some(step as f64 * 2.0 + n as f64 * 0.08),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut done = Default::default();
                        let now = Recorder { level: levels[i], ..s };
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| {
                                done = if i == 0 {
                                    old(&now, ui, row)
                                } else {
                                    let (done, controls) = now.show(ui, row);
                                    (done, controls.get(SOURCE).unwrap().clicked())
                                }
                            });
                        });
                        levels[i] = done.0.level;
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (done, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, width {width}, {at:?}, {s:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    pressed += a.0 .0.pressed as usize;
                    opened += a.0 .1 as usize;
                    turned += (a.0 .0.level != s.level) as usize;
                    set += a.0 .0.level_set as usize;
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("{pressed} times recorded, {opened} times the list, volume turned in {turned} pictures, set {set} times, {triangles} triangles, {letters} letters");
        assert!(pressed > 30 && opened > 60 && turned > 200 && set > 100);
    }
}
