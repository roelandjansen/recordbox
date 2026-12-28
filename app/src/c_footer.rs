//! The row at the foot of the window, from the C library (c/ui/footer.h). Here is only what it tells.

use crate::app::{App, View};
use crate::c_controls::Area;
use crate::c_panel::{show, Pictures, RawPanel};
use crate::theme::WHITE;
use eframe::egui::Ui;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

#[repr(C)]
struct RawFooter {
    logo: u32,
    split_picture: u32,
    line: u32,
    message: *const u8,
    message_length: usize,
    stop: *const u8,
    stop_length: usize,
    shown: f32,
    tracks: u64,
    seconds: f64,
    bytes: u64,
    split: bool,
    tips: bool,
}

const QUIET: u32 = 0;
const MESSAGE: u32 = 1;
const ERROR: u32 = 2;
const WORK: u32 = 3;

const SPLIT: u32 = 1;
const STOP: u32 = 2;

extern "C" {
    fn footer_show(p: *mut RawPanel, r: Area, f: *const RawFooter) -> u32;
}

/// What goes on: which kind of line, the text, what stops it, and how much of it is there already.
#[derive(Default)]
struct Line {
    kind: u32,
    text: String,
    stop: &'static str,
    shown: f32,
}

struct Footer {
    line: Line,
    totals: (usize, f64, u64),
    /// Whether Split Screen is on; none: there is no button for it.
    split: Option<bool>,
    tips: bool,
}

impl Footer {
    fn show(&self, ui: &Ui) -> u32 {
        let mut pictures = Pictures::default();
        let logo = pictures.add(crate::brand::logo_texture(ui, WHITE.c(), 14.0));
        let split_picture = self.split.and_then(|on| crate::ui_perf_layouts::skin(ui.ctx(), if on { "split_on.svg" } else { "split_off.svg" }));
        let l = &self.line;
        let raw = RawFooter {
            logo,
            split_picture: pictures.add(split_picture.map(|t| t.id())),
            line: l.kind,
            message: l.text.as_ptr(),
            message_length: l.text.len(),
            stop: l.stop.as_ptr(),
            stop_length: l.stop.len(),
            shown: l.shown,
            tracks: self.totals.0 as u64,
            seconds: self.totals.1,
            bytes: self.totals.2,
            split: self.split.is_some(),
            tips: self.tips,
        };
        // SAFETY: the texts live until it returns.
        show(ui, &pictures, |p, r| unsafe { footer_show(p, r, &raw) }).0
    }
}

fn line(app: &mut App, ui: &Ui) -> Line {
    let work = |text: String, stop| Line { kind: WORK, text, stop, shown: 1.0 };
    app.toasts.retain(|t| t.until > std::time::Instant::now());
    if let Some(t) = app.toasts.last() {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        Line { kind: if t.error { ERROR } else { MESSAGE }, text: t.text.clone(), stop: "", shown: crate::ui_feel::toast_in(&t.text) }
    } else if let Some(text) = crate::stem_export::footer_text(app) {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        work(text, "Stop Exporting")
    } else if let Some(job) = &app.export_job {
        let (done, all, what) = &job.last;
        work(format!("Exporting {done}/{all} · {what}"), "")
    } else if app.analysis_total > 0 {
        let pending = app.pool.pending.load(Relaxed);
        work(format!("Analyzing… {} of {}", app.analysis_total - pending, app.analysis_total), "Stop Analyzing")
    } else if app.importing.is_some() {
        work(format!("Importing… {}", app.import_count), "")
    } else {
        Line { kind: QUIET, ..Default::default() }
    }
}

pub fn footer(app: &mut App, ui: &Ui) {
    let line = line(app, ui);
    let totals = if let View::Device { .. } = app.view { (0, 0.0, 0) } else { crate::ui_feel::list_totals(app) };
    let split = app.performance().then_some(app.split.open);
    let done = Footer { line, totals, split, tips: app.prefs.tooltips }.show(ui);
    if done & SPLIT != 0 {
        app.split_toggle();
    }
    if done & STOP != 0 {
        if app.stemx.active.is_some() {
            crate::stem_export::stop(app);
        } else {
            app.pool.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::shapes;
    use crate::c_text::Texts;
    use crate::motion::fade;
    use crate::theme::{rb, rb_bold, BG, BLUE, CAUTION_BG, CAUTION_TX, DIM, TEXT};
    use eframe::egui::{self, pos2, vec2, Align2, Context, Event, Modifiers, PointerButton, RawInput, Rect, Sense, Stroke, ViewportId, ViewportInfo};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before, but for the pictures.
    fn old(f: &Footer, ui: &Ui) -> u32 {
        let (r, p, l) = (ui.max_rect(), ui.painter(), &f.line);
        let mut done = 0;
        p.rect_filled(r, 0.0, BG);
        let (n, secs, bytes) = f.totals;
        let h = (secs / 3600.0).floor();
        let m = ((secs - h * 3600.0) / 60.0).floor();
        let total = format!("{n} Tracks, {} hours {} minutes, {:.1} GB", h, m, bytes as f64 / 1e9);
        p.write(pos2(r.max.x - if f.split.is_some() { 74.5 } else { 34.5 }, r.max.y - 11.0), Align2::RIGHT_CENTER, total, rb_bold(11.5), DIM.c());
        if f.split.is_some() {
            let br = Rect::from_min_size(pos2(r.max.x - 28.0, r.max.y - 20.0), vec2(16.0, 16.0));
            p.rect_stroke(Rect::from_min_max(pos2(br.min.x, br.min.y + 3.2), pos2(br.min.x + 14.4, br.max.y - 1.6)), 0.0, Stroke::new(0.8_f32, WHITE), egui::StrokeKind::Inside);
            done |= SPLIT * ui.interact(br.expand(3.0), ui.id().with("split_btn"), Sense::click()).clicked() as u32;
        }
        let mid = Rect::from_min_max(pos2(r.min.x + 120.0, r.min.y + 3.0), pos2(r.max.x - 300.0, r.max.y - 3.0));
        if l.kind == ERROR {
            p.rect_filled(mid, 0.0, fade(CAUTION_BG, l.shown));
        }
        if !l.stop.is_empty() {
            let stop = ui.interact(Rect::from_min_size(pos2(mid.max.x - 120.0, mid.min.y), vec2(110.0, mid.height())), ui.id().with("stopan"), Sense::click());
            p.write(pos2(mid.max.x - 64.0, mid.center().y), Align2::CENTER_CENTER, l.stop, rb(11.0), BLUE.c());
            done |= STOP * stop.clicked() as u32;
        }
        if l.kind != QUIET {
            p.write(pos2(mid.min.x + 8.0, mid.center().y), Align2::LEFT_CENTER, &l.text, rb(11.5), fade(if l.kind == ERROR { CAUTION_TX } else { TEXT.c() }, l.shown));
        }
        done
    }

    /// The same mouse on the old and the new one: places, triangles, letters, clicks.
    #[test]
    fn same_as_before() {
        let (mut splits, mut stops, mut letters) = (0, 0, 0);
        for seed in 0..200 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let kind = rng.gen_range(0..4);
            let text = ["Imported 3 tracks", "Exporting 12/34 · Beyoncé", "Analyzing… 1 of 2", "x"][rng.gen_range(0..4)];
            let f = Footer {
                line: Line { kind, text: text.into(), stop: if kind == WORK { ["", "Stop Analyzing"][rng.gen_range(0..2)] } else { "" }, shown: [1.0, rng.gen()][rng.gen_range(0..2)] },
                totals: (rng.gen_range(0..200_000), [0.0, 3600.0, rng.gen_range(0.0..5e7)][rng.gen_range(0..3)], [0, 949_999_999, rng.gen_range(0..2_000_000_000_000)][rng.gen_range(0..3)]),
                split: [None, Some(false), Some(true)][rng.gen_range(0..3)],
                tips: false,
            };
            let (scale, size) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], vec2(rng.gen_range(900.0..1800.0), [26.0, 28.0][rng.gen_range(0..2)]));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(crate::theme::apply);
            for step in 0..12 {
                let at = if rng.gen() { pos2(size.x - rng.gen_range(5.0..35.0), rng.gen_range(0.0..size.y)) } else { pos2(size.x - rng.gen_range(290.0..430.0), rng.gen_range(0.0..size.y)) };
                let button = |pressed| Event::PointerButton { pos: at, button: if step % 4 == 3 { PointerButton::Secondary } else { PointerButton::Primary }, pressed, modifiers: Modifiers::NONE };
                let events = [vec![Event::PointerMoved(at)], vec![button(true)], vec![button(false)]];
                for (n, events) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 + n as f64 * 0.1),
                            events: events.clone(),
                            ..Default::default()
                        };
                        let mut done = 0;
                        let out = both[i].run(input, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| done = if i == 0 { old(&f, ui) } else { f.show(ui) });
                        });
                        // (The logo is not in the old one.)
                        let logo = |v: &(i32, i32, [u8; 4])| v.0 > 50 * 116;
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (done, flat, letters.into_iter().filter(logo).collect::<Vec<_>>())
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, size {size:?}, {at:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let mut left = b.1.clone();
                    left.retain(|v| !a.1.contains(v));
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    splits += (a.0 & SPLIT != 0) as usize;
                    stops += (a.0 & STOP != 0) as usize;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("{splits} times Split Screen, {stops} times stopped, {letters} letters");
        assert!(splits > 100 && stops > 30);
    }

    /// The tip of a message that does not fit has all of it.
    #[test]
    fn a_long_message_has_a_tip() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let mut seen = vec![];
        for text in ["The file is there already.".to_string(), "/a/rather/long/folder".repeat(9)] {
            let f = Footer { line: Line { kind: ERROR, text, stop: "", shown: 1.0 }, totals: (1, 1.0, 1), split: None, tips: true };
            let mut letters = vec![];
            for step in 0..20 {
                let events = if step < 8 { vec![Event::PointerMoved(pos2(300.0, 330.0 + 8.0 * step as f32))] } else { vec![] };
                let time = seen.len() as f64 * 10.0 + if step < 8 { step as f64 * 0.02 } else { step as f64 * 0.2 };
                let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 400.0))), time: Some(time), events, ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    egui::TopBottomPanel::bottom("foot").exact_height(26.0).show_separator_line(false).frame(egui::Frame::NONE).show(ctx, |ui| f.show(ui));
                });
                letters.push(shapes(&ctx, out.shapes, 1.0).1.iter().filter(|v| v.1 < 50 * 370).count() / 4);
            }
            // Above the footer there is nothing but the tip.
            assert_eq!(letters[7], 0);
            seen.push(letters[19]);
        }
        assert!(seen[0] == 0 && seen[1] > 150, "{seen:?}");
    }
}
