//! What INFO shows beside the players in EXPORT, from the C library (c/ui/info.h). Here is only what it tells, what a click
//! does, and the field for the comment.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_field::TextField;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::theme::{gy, label_color, WHITE};
use crate::gui::{pos2, Color32, FontId, Rect};
use crate::ui::Ui;

const COLORS: usize = 9;

// The controls.
const STAR: u32 = 1;
const STAR_LAST: u32 = STAR + 4;
const COLOR: u32 = 16;
const COLOR_LAST: u32 = COLOR + COLORS as u32 - 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawText {
    s: *const u8,
    length: usize,
}

impl From<&String> for RawText {
    fn from(s: &String) -> Self {
        RawText { s: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
struct RawInfo {
    loaded: bool,
    rating: u32,
    color: u32,
    colors: [Color32; COLORS],
    names: [RawText; COLORS],
    tags: RawText,
    format: RawText,
}

extern "C" {
    fn info_show(p: *mut RawPanel, r: Area, i: *const RawInfo) -> u32;
    fn info_color_row(r: Area) -> Area;
    fn info_field(r: Area) -> Area;
}

fn area(r: Rect) -> Area {
    Area { x0: r.min.x, y0: r.min.y, x1: r.max.x, y1: r.max.y }
}

fn rect(a: Area) -> Rect {
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

#[derive(Clone, Debug, Default)]
struct Info {
    loaded: bool,
    rating: u8,
    /// 0: none.
    color: u8,
    /// Of the colours.
    names: [String; COLORS],
    tags: String,
    /// Of the file; shows while the mouse is on the panel.
    format: String,
}

impl Info {
    /// Returns the control that was clicked.
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        let raw = RawInfo {
            loaded: self.loaded,
            rating: self.rating.into(),
            color: self.color.into(),
            colors: std::array::from_fn(|n| label_color(n as u8)),
            names: self.names.each_ref().map(RawText::from),
            tags: (&self.tags).into(),
            format: (&self.format).into(),
        };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("info"), r, &Pictures::default(), |p, r| unsafe { info_show(p, r, &raw) }).0
    }
}

pub fn show(app: &mut App, ui: &mut Ui, r: Rect) {
    let track = app.deck.track.and_then(|id| app.track(id));
    let (id, comment) = track.map(|t| (t.id, t.comment.clone())).unwrap_or_default();
    let state = track.map_or_else(Info::default, |t| Info {
        loaded: true,
        rating: t.rating,
        color: t.color,
        names: std::array::from_fn(|n| app.prefs.color_name(n as u8)),
        tags: app.tag_text(t.id),
        format: format!("{} · {} kbps · {} Hz", t.file_type.to_uppercase(), t.bitrate, t.sample_rate),
    });
    let clicked = state.show(ui, r);
    if !state.loaded {
        return;
    }
    // The colours come and go softly. SAFETY: these only compute.
    let row = rect(unsafe { info_color_row(area(r)) });
    crate::ui_feel::swap_veil(ui.id().with("feel_infocol"), crate::c_layers::mouse_in(ui, row), row, gy(0x0F0F0F));
    let mut text = comment;
    let field = rect(unsafe { info_field(area(r)) });
    let field = ui.put(field, TextField::new(&mut text).frame(false).font(FontId::proportional(11.0)).text_color(WHITE.c()));
    let mut changed = field.changed();
    if let Some(t) = app.track_mut(id) {
        match clicked {
            // The same again takes it away.
            STAR..=STAR_LAST => {
                let stars = (clicked - STAR) as u8 + 1;
                t.rating = if t.rating == stars { 0 } else { stars };
                changed = true;
            }
            COLOR..=COLOR_LAST => {
                t.color = (clicked - COLOR) as u8;
                changed = true;
            }
            _ => {}
        }
        if field.changed() {
            t.comment = text;
        }
    }
    if changed {
        app.save_track(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::theme::*;
    use egui::{self, vec2, Align2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, Stroke, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before.
    fn old(t: &Info, ui: &mut Ui, r: Rect) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        let sheet = Rect::from_min_max(r.min, pos2(r.max.x - 5.0, r.max.y));
        p.rect_filled(sheet, 0.0, gy(0x0F0F0F));
        p.rect_filled(Rect::from_min_max(pos2(r.max.x - 3.0, r.min.y), pos2(r.max.x, r.max.y - 25.0)), 0.0, gy(0x555555));
        let (x0, y0) = (r.min.x, r.min.y);
        for (y, x1) in [(31.0, 179.0), (62.0, 179.0), (110.0, 170.0)] {
            p.rect_filled(Rect::from_min_max(pos2(x0 + 10.0, y0 + y), pos2(x0 + x1, y0 + y + 1.0)), 0.0, BG2);
        }
        if !t.loaded {
            return 0;
        }
        for s in 1..=5u8 {
            let c = pos2(x0 + 15.75 + (s - 1) as f32 * 16.0, y0 + 15.75);
            let resp = crate::c_react::at(ui, Rect::from_center_size(c, vec2(16.0, 20.0)), ui.id().with(("infostar", s)), Sense::click());
            crate::icons_player::star(&p, c, if t.rating >= s { WHITE.c() } else { DIM.c() }, t.rating >= s);
            if resp.clicked() {
                done = STAR + s as u32 - 1;
            }
        }
        let crow = Rect::from_min_max(pos2(x0, y0 + 32.0), pos2(sheet.max.x, y0 + 62.0));
        if crate::c_layers::mouse_in(ui, crow) {
            for i in 0..9u8 {
                let rr = Rect::from_min_size(pos2(x0 + 10.0 + i as f32 * 18.0, y0 + 40.0), vec2(14.0, 14.0));
                let resp = crate::c_react::at(ui, rr, ui.id().with(("infocol", i)), Sense::click());
                p.rect_filled(rr, 2.0, if i == 0 { BG2.c() } else { label_color(i) });
                if t.color == i {
                    p.rect_stroke(rr, 2.0, Stroke::new(1.5_f32, WHITE), egui::StrokeKind::Inside);
                }
                if resp.clicked() {
                    done = COLOR + i as u32;
                }
            }
        } else if t.color > 0 {
            p.rect_filled(Rect::from_min_size(pos2(x0 + 10.0, y0 + 41.0), vec2(12.0, 12.0)), 2.0, label_color(t.color));
            p.write(pos2(x0 + 28.0, y0 + 47.0), Align2::LEFT_CENTER, &t.names[t.color as usize], FontId::proportional(11.0), DIM2.c());
        }
        crate::icons_player::bubble(&p, pos2(x0 + 10.0, y0 + 72.0), DIM.c());
        if !t.tags.is_empty() {
            p.with_clip_rect(sheet).write(pos2(x0 + 10.0, y0 + 126.0), Align2::LEFT_CENTER, &t.tags, FontId::proportional(10.5), DIM2.c());
        }
        let fmt_a = crate::ui_feel::hover_rect(ui, ui.id().with("feel_infofmt"), sheet, true);
        if fmt_a > 0.0 {
            p.write(pos2(x0 + 10.0, r.max.y - 12.0), Align2::LEFT_CENTER, &t.format, FontId::proportional(10.0), crate::motion::fade(OFF.c(), fmt_a));
        }
        done
    }

    fn some(rng: &mut StdRng) -> Info {
        Info {
            loaded: rng.gen_bool(0.9),
            rating: rng.gen_range(0..=5),
            color: rng.gen_range(0..9),
            // (Without tips, which the old one here does not have.)
            names: crate::model::COLOR_NAMES.map(str::to_string),
            tags: ["", "Deep", "Deep, House, Où"][rng.gen_range(0..3)].into(),
            format: "FLAC · 912 kbps · 44100 Hz".into(),
        }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters and clicks.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0);
        for seed in 0..120 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut now = some(rng);
            let scale = [1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)];
            let r = Rect::from_min_size(pos2(rng.gen_range(8.0..30.0), rng.gen_range(0.0..30.0)), vec2(190.0, [48.0, 149.0, 219.0][rng.gen_range(0..3)]));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| crate::theme::apply(c));
            for step in 0..15 {
                if step % 3 == 2 {
                    now = some(rng);
                }
                let y = [rng.gen_range(0.0..r.height()), 16.0, 47.0][rng.gen_range(0..3)];
                let at = r.min + vec2(rng.gen_range(0.0..190.0), y);
                let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let mut events = vec![Event::PointerMoved(at), click(true), click(false)];
                if step % 4 == 3 {
                    events = (0..rng.gen_range(1..12)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect();
                }
                for (n, event) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 320.0))),
                            viewports: std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                            time: Some(step as f64 * 2.0 + n as f64 * 0.05),
                            events: vec![event.clone()],
                            ..Default::default()
                        };
                        let mut clicked = 0;
                        let out = both[i].run(input, |ctx| {
                            crate::ui::bare_panel(ctx, |ui| clicked = if i == 0 { old(&now, ui, r) } else { now.show(ui, r) });
                        });
                        let (flat, letters) = shapes(&both[i], out.shapes, scale);
                        (clicked, flat, letters)
                    });
                    let what = format!("seed {seed}, step {step}.{n}, scale {scale}, {r:?}, {at:?}, {now:?}");
                    assert_eq!(a.0, b.0, "{what}");
                    let left = missing(&a.1, &b.1);
                    assert!(a.1.len() == b.1.len() && left.is_empty(), "{} {} {left:?} {what}", a.1.len(), b.1.len());
                    assert_eq!(a.2, b.2, "{what}");
                    if a.0 != 0 {
                        *clicks.entry(a.0).or_insert(0) += 1;
                    }
                    triangles += a.1.len() / 3;
                    letters += a.2.len() / 4;
                }
            }
        }
        println!("clicks {clicks:?}, {triangles} triangles, {letters} letters");
        assert!((STAR..=STAR_LAST).chain(COLOR..=COLOR_LAST).all(|n| clicks.contains_key(&n)));
    }
}
