//! The top of the player in EXPORT and its zoom buttons, from the C library (c/ui/title.h). Here is only what it tells,
//! and what its buttons do.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::gui::{Color32, Rect, TextureId, Vec2};
use crate::ui::Ui;

// The controls.
const ZOOM_IN: u32 = 1;
const ZOOM_RESET: u32 = 2;
const ZOOM_OUT: u32 = 3;
const TIME: u32 = 4;
const ARTWORK: u32 = 5;

#[repr(C)]
pub(crate) struct RawText {
    s: *const u8,
    length: usize,
}

impl From<&String> for RawText {
    fn from(s: &String) -> Self {
        RawText { s: s.as_ptr(), length: s.len() }
    }
}

#[repr(C)]
pub(crate) struct RawTitle {
    loaded: bool,
    name: RawText,
    artist: RawText,
    key: RawText,
    bpm: f64,
    elapsed: f64,
    remaining: f64,
    remaining_first: bool,
    artwork: u32,
    artwork_size: [f32; 2],
    artwork_tint: Color32,
    tips: bool,
}

extern "C" {
    fn title_show(p: *mut RawPanel, r: Area, t: *const RawTitle) -> u32;
}

#[derive(Clone, Debug)]
pub(crate) struct Title {
    pub loaded: bool,
    pub name: String,
    pub artist: String,
    pub key: String,
    /// 0: not known.
    pub bpm: f64,
    pub elapsed: f64,
    pub remaining: f64,
    /// That is the bright one of the times.
    pub remaining_first: bool,
    /// Its size, and what its colours are multiplied by.
    pub artwork: Option<(TextureId, Vec2, Color32)>,
    pub tips: bool,
}

impl Title {
    /// `pos`: where the track of the deck is, in seconds.
    pub fn of(app: &mut App, pos: f64) -> Self {
        let alnum = app.prefs.key_alnum;
        let (name, artist, key, cover) = app.deck.track.and_then(|id| app.track(id)).map(|t| (t.display_title().to_string(), t.artist.clone(), t.key_label(alnum).to_string(), t.artwork.clone())).unwrap_or_default();
        // (The cover is decoded off the frame and fades in: decoding it here took 6-7 ms.)
        let artwork = crate::ui_feel::list_artwork(app, &cover).map(|t| (t.id(), t.size(), crate::ui_feel::art_tint(&cover)));
        Title {
            loaded: app.deck.track.is_some(),
            name,
            artist,
            key,
            bpm: app.current_bpm(),
            elapsed: pos,
            remaining: (app.deck.duration - pos).max(0.0),
            remaining_first: app.prefs.time_remain,
            artwork,
            tips: app.prefs.tooltips,
        }
    }

    /// It has pointers to the texts.
    pub fn raw(&self, pictures: &mut Pictures) -> RawTitle {
        RawTitle {
            loaded: self.loaded,
            name: (&self.name).into(),
            artist: (&self.artist).into(),
            key: (&self.key).into(),
            bpm: self.bpm,
            elapsed: self.elapsed,
            remaining: self.remaining,
            remaining_first: self.remaining_first,
            artwork: pictures.add(self.artwork.map(|a| a.0)),
            artwork_size: self.artwork.map_or([0.0; 2], |a| a.1.into()),
            artwork_tint: self.artwork.map_or(Color32::WHITE, |a| a.2),
            tips: self.tips,
        }
    }

    /// Returns the control that was clicked.
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        let mut pictures = Pictures::default();
        let raw = self.raw(&mut pictures);
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("title"), r, &pictures, |p, r| unsafe { title_show(p, r, &raw) }).0
    }
}

/// `pos`: where the track is, in seconds.
pub fn show(app: &mut App, ui: &Ui, r: Rect, pos: f64) {
    let state = Title::of(app, pos);
    match state.show(ui, r) {
        n @ ZOOM_IN..=ZOOM_OUT => {
            crate::ui_perf_layouts::zoom_step(app, n as i32 - ZOOM_RESET as i32);
        }
        TIME => app.prefs.time_remain = !app.prefs.time_remain,
        ARTWORK => app.unload_track(),
        _ => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::c_button::tests::{missing, shapes};
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{button, draw_note_icon, fit_rect, icon_button, split_time, sx, HDR_GREY};
    use egui::{self, pos2, vec2, Align2, Event, FontId, Key, Modifiers, PointerButton, Pos2, RawInput, Sense, ViewportId, ViewportInfo};
    use crate::context::Context;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before.
    fn old(t: &Title, ui: &mut Ui, main: Rect) -> u32 {
        let mut done = 0;
        let p = ui.painter().clone();
        let my = main.min.y;
        ui.painter().rect_filled(Rect::from_min_max(pos2(main.min.x, my + 100.0), pos2(main.min.x + 26.0, my + 176.0)), 0.0, ZOOM_BG.c());
        let zc = |y: f32| Rect::from_center_size(pos2(main.min.x + 14.0, my + y), vec2(22.0, 20.0));
        if icon_button(ui, zc(113.0), "zin", None, |p, r, c| crate::icons_player::zoom(p, r.center(), 7.0 / 6.0, c, true)).clicked() {
            done = ZOOM_IN;
        }
        if button(ui, zc(137.4), "zrst", "RST", Color32::TRANSPARENT, WHITE.c(), 8.2).clicked() {
            done = ZOOM_RESET;
        }
        if icon_button(ui, zc(163.0), "zout", None, |p, r, c| crate::icons_player::zoom(p, r.center(), 7.0 / 6.0, c, false)).clicked() {
            done = ZOOM_OUT;
        }
        let div = |x: f32| p.rect_filled(Rect::from_min_max(pos2(x.floor(), my + 2.0), pos2(x.floor() + 1.0, my + 19.0)), 0.0, OFF);
        let [x_artist, x_time, x_key, x_bpm] = [733.0, 1011.0, 1168.0, 1224.0].map(|x| sx(main, x));
        if t.loaded {
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(sx(main, 156.5), my), pos2(x_artist - 8.0, my + 21.0)));
            clip.write(pos2(sx(main, 156.5), my + 11.8), Align2::LEFT_CENTER, &t.name, caps(16.2), WHITE.c());
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(x_artist, my), pos2(x_time - 8.0, my + 21.0)));
            clip.write(pos2(x_artist + 16.5, my + 11.2), Align2::LEFT_CENTER, &t.artist, FontId::proportional(12.25), HDR_GREY.c());
        }
        for x in [x_artist, x_time, x_key, x_bpm] {
            div(x);
        }
        let dim_t = if t.loaded { HDR_GREY.c() } else { OFF.c() };
        let bright_t = if t.loaded { WHITE.c() } else { OFF.c() };
        let (big, small) = split_time(if t.loaded { t.remaining } else { 0.0 });
        let (c1, c2) = if t.remaining_first { (bright_t, dim_t) } else { (dim_t, bright_t) };
        let tr = p.write(pos2(x_time + 20.5, my + 9.9), Align2::LEFT_CENTER, format!("-{big}"), FontId::proportional(15.0), c1);
        p.write(pos2(tr.max.x, my + 9.9 + 1.4), Align2::LEFT_CENTER, format!(".{small}"), FontId::proportional(11.5), c1);
        let (big2, small2) = split_time(if t.loaded { t.elapsed } else { 0.0 });
        let er = p.write(pos2(x_time + 89.0, my + 9.9), Align2::LEFT_CENTER, &big2, FontId::proportional(15.0), c2);
        p.write(pos2(er.max.x, my + 9.9 + 1.4), Align2::LEFT_CENTER, format!(".{small2}"), FontId::proportional(11.5), c2);
        if crate::c_react::at(ui, Rect::from_min_max(pos2(x_time, my), pos2(x_key, my + 21.0)), ui.id().with("timesw"), Sense::click()).clicked() {
            done = TIME;
        }
        if t.loaded {
            p.write(pos2((x_key + x_bpm) / 2.0 + 0.5, my + 11.2 - 0.5), Align2::CENTER_CENTER, &t.key, FontId::proportional(13.0), WHITE.c());
            let b = t.bpm;
            p.write(pos2(sx(main, 1263.0), my + 11.2 - 0.5), Align2::CENTER_CENTER, if b > 0.0 { format!("{b:.2}") } else { "--.--".into() }, FontId::proportional(13.0), WHITE.c());
        }
        let art = Rect::from_min_size(pos2(sx(main, 95.0), my + 11.0), vec2(48.0, 48.0));
        if t.loaded {
            if let Some((picture, size, tint)) = t.artwork {
                p.image(picture, fit_rect(art, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            } else {
                p.rect_filled(art, 0.0, gy(0x141414));
                draw_note_icon(&p, art);
            }
            if crate::c_react::at(ui, art, ui.id().with("artwork"), Sense::click()).clicked() {
                done = ARTWORK;
            }
        } else {
            p.rect_filled(art, 0.0, gy(0x0F0F0F));
            for (rad, col) in [(21.5, 0x141414), (21.0, 0x181818), (20.5, 0x1D1D1D), (19.5, 0x1E1E1E), (6.5, 0x191919), (6.0, 0x141414), (5.5, 0x0F0F0F)] {
                p.circle_filled(art.center(), rad, Tc(hex(col), hex(if rad > 10.0 { 0xF0F0F0 } else { 0xFFFFFF })).c());
            }
        }
        done
    }

    pub fn some(rng: &mut StdRng) -> Title {
        let pick = |rng: &mut StdRng, texts: &[&str]| texts[rng.gen_range(0..texts.len())].to_string();
        let size = vec2(rng.gen_range(1.0..900.0), rng.gen_range(1.0..900.0));
        let mut time = || if rng.gen_bool(0.2) { rng.gen_range(-9.0..9000.0) } else { rng.gen_range(0.0..600.0) };
        let (elapsed, remaining) = (time(), time());
        Title {
            loaded: rng.gen_bool(0.8),
            name: pick(rng, &["", "Demo Loop 1", "Où est l'été? (Remix)"]),
            artist: pick(rng, &["", "Somebody", "Björk & Friends"]),
            key: pick(rng, &["", "8A", "F#m"]),
            bpm: if rng.gen_bool(0.2) { 0.0 } else { rng.gen_range(60.0..200.0) },
            elapsed,
            remaining,
            remaining_first: rng.gen(),
            artwork: rng.gen::<bool>().then(|| (TextureId::User(7), size, Color32::WHITE.gamma_multiply(rng.gen()))),
            tips: false,
        }
    }

    /// The same mouse and keys on the old and the new one: triangles, letters and clicks.
    #[test]
    fn same_as_before() {
        let (mut clicks, mut triangles, mut letters) = (std::collections::BTreeMap::new(), 0, 0);
        let aims = [(94.0, 113.0), (94.0, 137.0), (94.0, 163.0), (1090.0, 10.0), (119.0, 35.0)];
        for seed in 0..100 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut now = some(rng);
            let (scale, width) = ([1.0, 1.25, 1.5, 2.0][rng.gen_range(0..4)], rng.gen_range(1000.0..1700.0));
            let r = Rect::from_min_size(pos2(80.0, rng.gen_range(0.0..40.0)), vec2(width, 208.0));
            let both = [Context::default(), Context::default()];
            both.iter().for_each(|c| {
                crate::theme::apply(c);
                c.tessellation_options_mut(|o| o.prerasterized_discs = false);
            });
            for step in 0..12 {
                if step % 3 == 2 {
                    now = some(rng);
                }
                let aim = aims[rng.gen_range(0..aims.len())];
                let x = if aim.0 < 100.0 { aim.0 } else { sx(r, aim.0) };
                let at = pos2(x + rng.gen_range(-14.0..14.0), r.min.y + aim.1 + rng.gen_range(-11.0..11.0));
                let click = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                let mut events = vec![Event::PointerMoved(at), click(true), click(false)];
                if step % 4 == 3 {
                    events = (0..rng.gen_range(1..7)).flat_map(|_| [key(Key::Tab, true), key(Key::Tab, false)]).chain([key(Key::Enter, true), key(Key::Enter, false)]).collect();
                }
                for (n, event) in events.into_iter().enumerate() {
                    let [a, b] = [0, 1].map(|i| {
                        let input = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width + 120.0, 260.0))),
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
        assert!((ZOOM_IN..=ARTWORK).all(|n| clicks.contains_key(&n)));
    }
}
