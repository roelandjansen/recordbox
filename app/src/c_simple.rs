//! The simple player of EXPORT, from the C library (c/ui/simple.h). Here is only what it tells, and what its buttons do.

use crate::app::App;
use crate::c_controls::Area;
use crate::c_panel::{show_in, Pictures, RawPanel};
use crate::c_title::{RawTitle, Title};
use crate::gui::Rect;
use crate::ui::Ui;

// The controls.
const PLAY: u32 = 1;
const ARTWORK: u32 = 2;
const TIME: u32 = 3;

#[repr(C)]
struct RawSimple {
    track: RawTitle,
    playing: bool,
}

extern "C" {
    fn simple_show(p: *mut RawPanel, r: Area, s: *const RawSimple) -> u32;
}

#[derive(Clone, Debug)]
struct Simple {
    track: Title,
    playing: bool,
}

impl Simple {
    /// Returns the control that was clicked.
    fn show(&self, ui: &Ui, r: Rect) -> u32 {
        let mut pictures = Pictures::default();
        let raw = RawSimple { track: self.track.raw(&mut pictures), playing: self.playing };
        // SAFETY: `raw` and its texts live until it returns.
        show_in(ui, ui.id().with("simple"), r, &pictures, |p, r| unsafe { simple_show(p, r, &raw) }).0
    }
}

/// `pos`: where the track is, in seconds.
pub fn show(app: &mut App, ui: &Ui, r: Rect, pos: f64) {
    let state = Simple { track: Title::of(app, pos), playing: app.playing() };
    match state.show(ui, r) {
        PLAY => app.play_pause(),
        ARTWORK => app.unload_track(),
        TIME => app.prefs.time_remain = !app.prefs.time_remain,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c_text::Texts;
    use crate::theme::*;
    use crate::ui_player::{draw_note_icon, fit_rect, split_time, sx, HDR_GREY};
    use crate::gui::{pos2, vec2, Align2};
    use crate::gui::{FontId, Sense};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// As it was drawn before.
    fn old(s: &Simple, ui: &mut Ui, full: Rect) -> u32 {
        let mut done = 0;
        let track = &s.track;
        let loaded = track.loaded;
        let p = ui.painter().clone();
        let (l, t, r) = (full.min.x, full.min.y, full.max.x);
        p.rect_filled(full, 0.0, BG);
        p.rect_filled(Rect::from_min_max(pos2(l, t + 1.0), pos2(l + 58.0, full.max.y)), 0.0, BG2);
        let play_c = pos2(l + 29.0, t + 30.0);
        let pr = crate::c_react::at(ui, Rect::from_center_size(play_c, vec2(42.0, 42.0)), ui.id().with("playbtn"), Sense::click());
        crate::ui_feel::round_face(&p, play_c, 40.0, s.playing, true, &pr, false);
        if pr.clicked() {
            done = PLAY;
        }
        let art = Rect::from_min_size(pos2(l + 66.0, t + 6.0), vec2(48.0, 48.0));
        if loaded {
            if let Some((picture, size, tint)) = track.artwork {
                p.image(picture, fit_rect(art, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
            } else {
                p.rect_filled(art, 0.0, gy(0x141414));
                draw_note_icon(&p.with_clip_rect(art), art);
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
        let main = Rect::from_min_max(pos2(l + 80.0, t), pos2(r - 212.0, full.max.y));
        let x = |v: f32| sx(main, v);
        let (x_artist, x_time, x_key, x_bpm) = (x(640.0), x(1011.0), x(1168.0), x(1224.0));
        if loaded {
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(l + 119.0, t), pos2(x_artist - 8.0, t + 27.0)));
            clip.write(pos2(l + 119.3, t + 16.3), Align2::LEFT_CENTER, &track.name, caps(16.2), WHITE.c());
            let clip = p.with_clip_rect(Rect::from_min_max(pos2(x_artist, t), pos2(x_time - 8.0, t + 27.0)));
            clip.write(pos2(x_artist + 16.5, t + 16.7), Align2::LEFT_CENTER, &track.artist, FontId::proportional(12.25), HDR_GREY.c());
            p.write(pos2((x_key + x_bpm) / 2.0 + 0.5, t + 16.2), Align2::CENTER_CENTER, &track.key, FontId::proportional(13.0), WHITE.c());
            let b = track.bpm;
            p.write(pos2(x(1263.0), t + 16.2), Align2::CENTER_CENTER, if b > 0.0 { format!("{b:.2}") } else { "--.--".into() }, FontId::proportional(13.0), WHITE.c());
        }
        for dx in [x_artist, x_time, x_key, x_bpm] {
            p.rect_filled(Rect::from_min_max(pos2(dx.floor(), t + 8.0), pos2(dx.floor() + 1.0, t + 24.5)), 0.0, OFF);
        }
        let (dim_t, bright_t) = if loaded { (HDR_GREY.c(), WHITE.c()) } else { (OFF.c(), OFF.c()) };
        let (c1, c2) = if track.remaining_first { (bright_t, dim_t) } else { (dim_t, bright_t) };
        let ty = t + 15.4;
        let (big, small) = split_time(if loaded { track.remaining } else { 0.0 });
        let tr = p.write(pos2(x_time + 20.5, ty), Align2::LEFT_CENTER, format!("-{big}"), FontId::proportional(15.0), c1);
        p.write(pos2(tr.max.x, ty + 1.4), Align2::LEFT_CENTER, format!(".{small}"), FontId::proportional(11.5), c1);
        let (big2, small2) = split_time(if loaded { track.elapsed } else { 0.0 });
        let er = p.write(pos2(x_time + 89.0, ty), Align2::LEFT_CENTER, &big2, FontId::proportional(15.0), c2);
        p.write(pos2(er.max.x, ty + 1.4), Align2::LEFT_CENTER, format!(".{small2}"), FontId::proportional(11.5), c2);
        if crate::c_react::at(ui, Rect::from_min_max(pos2(x_time, t + 6.0), pos2(x_key, t + 27.0)), ui.id().with("timesw"), Sense::click()).clicked() {
            done = TIME;
        }
        p.rect_filled(Rect::from_min_max(pos2(r - 209.0, t + 1.0), pos2(r - 3.0, full.max.y)), 0.0, BG2);
        done
    }

    #[test]
    fn same_as_before() {
        let mut all = Vec::new();
        for seed in 0..120 {
            let size = vec2(StdRng::seed_from_u64(seed).gen_range(1000.0..1900.0), 59.0);
            let time = 80.0 + 1010.0 * (size.x - 292.0) / 1220.0;
            let aims = [vec2(29.0, 30.0), vec2(90.0, 30.0), vec2(time, 16.0)];
            let some = |rng: &mut StdRng| Simple { track: crate::c_title::tests::some(rng), playing: rng.gen() };
            all.extend(crate::c_deck_side::tests::compare(seed, size, &aims, some, old, |s, ui, r| s.show(ui, r)));
        }
        println!("{} pictures", all.len());
        assert!([PLAY, ARTWORK, TIME].iter().all(|n| all.iter().filter(|c| *c == n).count() > 20));
    }
}
