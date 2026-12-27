//! The texts of Preferences: letters and lines from the C library (c/ui/label.h), as triangles that show a picture of the
//! letters. egui draws them with the rest.

use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::sync::{Arc, Mutex};

const PICTURE: usize = 1024;

#[repr(C)]
struct Face {
    data: *const u8,
    index: i32,
    scale: f32,
    skip_from: u32,
    skip_to: u32,
}

#[repr(C)]
struct Style {
    family: i32,
    height: f32,
    bold: bool,
    color: Color32,
}

#[repr(C)]
struct Picture {
    pixels: *const Color32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    restarted: bool,
}

#[repr(C)]
struct RawText {
    _private: [u8; 0],
}

extern "C" {
    fn text_new() -> *mut RawText;
    fn text_free(t: *mut RawText);
    fn text_add_family(t: *mut RawText, faces: *const Face, count: usize) -> i32;
    fn text_picture(t: *const RawText) -> Picture;
    fn text_shown(t: *mut RawText);
    fn label_extent(t: *mut RawText, scale: f32, style: *const Style, s: *const u8, length: usize) -> Point;
    fn label_draw_at(t: *mut RawText, p: *const Paint, style: *const Style, at: Point, s: *const u8, length: usize);
    fn label_draw(t: *mut RawText, p: *const Paint, style: *const Style, r: Area, place: u32, s: *const u8, length: usize) -> Area;
}

/// The fonts of the regular and the bold family; egui has them too.
type Fonts = [Vec<Arc<egui::FontData>>; 2];
static FONTS: Mutex<Option<Arc<Fonts>>> = Mutex::new(None);

/// Called when egui gets its fonts.
pub fn install(fonts: &egui::FontDefinitions) {
    let family = |name: &str| -> Vec<Arc<egui::FontData>> {
        fonts.families.get(&egui::FontFamily::Name(name.into())).into_iter().flatten().filter_map(|f| fonts.font_data.get(f).cloned()).collect()
    };
    *FONTS.lock().unwrap() = Some(Arc::new([family("pref"), family("pref-bold")]));
}

/// The letters drawn so far for one egui context.
struct Text {
    raw: *mut RawText,
    families: [i32; 2],
    texture: Option<egui::TextureHandle>,
    /// `raw` reads them all its life.
    _fonts: Arc<Fonts>,
}

// SAFETY: nothing in it belongs to a thread, and the lock around it lets in one at a time.
unsafe impl Send for Text {}

impl Drop for Text {
    fn drop(&mut self) {
        // SAFETY: made by text_new, and freed only here.
        unsafe { text_free(self.raw) }
    }
}

impl Text {
    fn new() -> Text {
        let fonts = FONTS.lock().unwrap().clone().unwrap_or_default();
        // SAFETY: plain calls; the files of the fonts are there as long as `_fonts` is.
        let raw = unsafe { text_new() };
        assert!(!raw.is_null(), "no memory for texts");
        let families = [0, 1].map(|i: usize| {
            let faces: Vec<Face> = fonts[i]
                .iter()
                .map(|f| Face {
                    data: f.font.as_ptr(),
                    index: f.index as i32,
                    scale: f.tweak.scale,
                    // (The face of egui with symbols, which is drawn at 0.9, has wrong wide letters S to Y.)
                    skip_from: 'Ｓ' as u32,
                    skip_to: if f.tweak.scale == 0.9 { 'Ｙ' as u32 } else { 0 },
                })
                .collect();
            unsafe { text_add_family(raw, faces.as_ptr(), faces.len()) }
        });
        Text { raw, families, texture: None, _fonts: fonts }
    }

    fn style(&self, height: f32, bold: bool, color: Color32) -> Style {
        Style { family: self.families[bold as usize], height, bold, color }
    }

    /// Gives egui what is new in the picture.
    fn show(&mut self, ctx: &egui::Context) -> egui::TextureId {
        // SAFETY: the picture is PICTURE x PICTURE colours, and what changed lies in it.
        let (p, all) = unsafe {
            let p = text_picture(self.raw);
            (std::slice::from_raw_parts(p.pixels, PICTURE * PICTURE), p)
        };
        let image = |x: usize, y: usize, w: usize, h: usize| egui::ColorImage { size: [w, h], pixels: (y..y + h).flat_map(|r| &p[r * PICTURE + x..][..w]).copied().collect() };
        let options = egui::TextureOptions::LINEAR;
        match &mut self.texture {
            None => self.texture = Some(ctx.load_texture("letters", image(0, 0, PICTURE, PICTURE), options)),
            Some(t) if all.width > 0 => {
                let (x, y) = (all.x as usize, all.y as usize);
                t.set_partial([x, y], image(x, y, all.width as usize, all.height as usize), options);
            }
            _ => {}
        }
        if all.restarted {
            ctx.request_repaint();
        }
        // SAFETY: as above.
        unsafe { text_shown(self.raw) };
        self.texture.as_ref().unwrap().id()
    }
}

fn with<R>(ctx: &egui::Context, f: impl FnOnce(&mut Text) -> R) -> R {
    let t = ctx.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::new("c_text"), || Arc::new(Mutex::new(Text::new()))).clone());
    let mut t = t.lock().unwrap();
    f(&mut t)
}

/// The width of the longest line, and `h` for each line.
pub fn size(ctx: &egui::Context, s: &str, h: f32, bold: bool) -> Vec2 {
    let scale = ctx.pixels_per_point();
    // SAFETY: the text and the style live until it returns.
    let p = with(ctx, |t| unsafe { label_extent(t.raw, scale, &t.style(h, bold, Color32::WHITE), s.as_ptr(), s.len()) });
    egui::vec2(p.x, p.y)
}

fn paint<R>(p: &egui::Painter, h: f32, bold: bool, color: Color32, f: impl FnOnce(*mut RawText, *const Paint, *const Style) -> R) -> R {
    let (mut mesh, r) = with(p.ctx(), |t| {
        let style = t.style(h, bold, color);
        let (mut mesh, r) = with_mesh(p.ctx().pixels_per_point(), |paint| f(t.raw, &paint, &style));
        if !mesh.is_empty() {
            mesh.texture_id = t.show(p.ctx());
        }
        (mesh, r)
    });
    if !mesh.is_empty() {
        p.add(egui::Shape::mesh(std::mem::take(&mut mesh)));
    }
    r
}

/// With its left top at `at`.
pub fn draw_at(p: &egui::Painter, at: Pos2, s: &str, h: f32, bold: bool, color: Color32) {
    // SAFETY: all of it lives until it returns.
    paint(p, h, bold, color, |t, paint, style| unsafe { label_draw_at(t, paint, style, Point { x: at.x, y: at.y }, s.as_ptr(), s.len()) });
}

/// In the box `r`; returns where the text is.
pub fn draw(p: &egui::Painter, r: Rect, s: &str, h: f32, bold: bool, color: Color32, just: crate::prefs_font::Just) -> Rect {
    use crate::prefs_font::Just;
    let place = match just {
        Just::TopLeft => 0,
        Just::Left => 1,
        Just::Centre => 2,
        Just::Right => 3,
        Just::TopRight => 4,
    };
    // SAFETY: as above.
    let a = paint(p, h, bold, color, |t, paint, style| unsafe { label_draw(t, paint, style, area(r), place, s.as_ptr(), s.len()) });
    Rect::from_min_max(egui::pos2(a.x0, a.y0), egui::pos2(a.x1, a.y1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::old_text as old;
    use crate::prefs_font::Just;
    use egui::{pos2, vec2};
    use std::collections::HashMap;

    /// Letters as egui is to draw them: where, the colour, and the picture (four values for each pixel).
    struct Drawn(Vec<(Rect, Color32, Vec<u8>)>, Rect);

    struct Screen {
        ctx: egui::Context,
        pictures: HashMap<egui::TextureId, egui::ColorImage>,
    }

    impl Screen {
        fn new() -> Screen {
            let ctx = egui::Context::default();
            crate::theme::apply(&ctx);
            // (What is new is not shown in its first frame.)
            let mut screen = Screen { ctx, pictures: HashMap::new() };
            screen.draw(1.0, &|_| Rect::NOTHING);
            screen
        }

        fn draw(&mut self, scale: f32, f: &dyn Fn(&egui::Ui) -> Rect) -> Drawn {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(2000.0, 1000.0))),
                viewports: std::iter::once((egui::ViewportId::ROOT, egui::ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() })).collect(),
                ..Default::default()
            };
            let mut place = Rect::NOTHING;
            let out = self.ctx.run(input, |c| {
                egui::Area::new("a".into()).fixed_pos(Pos2::ZERO).fade_in(false).show(c, |ui| place = f(ui));
            });
            for (id, d) in out.textures_delta.set {
                let image = match d.image {
                    egui::ImageData::Color(i) => (*i).clone(),
                    egui::ImageData::Font(i) => egui::ColorImage { size: i.size, pixels: i.srgba_pixels(None).collect() },
                };
                match d.pos {
                    None => drop(self.pictures.insert(id, image)),
                    Some([x, y]) => {
                        let old = self.pictures.get_mut(&id).unwrap();
                        for r in 0..image.size[1] {
                            let from = (y + r) * old.size[0] + x;
                            old.pixels[from..from + image.size[0]].copy_from_slice(&image.pixels[r * image.size[0]..][..image.size[0]]);
                        }
                    }
                }
            }
            let mut letters = vec![];
            for p in self.ctx.tessellate(out.shapes, scale) {
                let egui::epaint::Primitive::Mesh(m) = p.primitive else { panic!() };
                let picture = &self.pictures[&m.texture_id];
                for q in m.indices.chunks(6) {
                    let v = |i: usize| m.vertices[q[i] as usize];
                    let (a, b) = (v(0), v(5));
                    let at = |p: Pos2| ((p.x * picture.size[0] as f32).round() as usize, (p.y * picture.size[1] as f32).round() as usize);
                    let ((x0, y0), (x1, y1)) = (at(a.uv), at(b.uv));
                    let pixels = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| picture.pixels[y * picture.size[0] + x].a()).collect();
                    letters.push((Rect::from_min_max(a.pos, b.pos), a.color, pixels));
                }
            }
            Drawn(letters, place)
        }
    }

    /// Letters without curves.
    const STRAIGHT: &str = "AEFHIKLMNTVWXYZ kvwxz 147 /\\-+=<>|";
    const TEXTS: [&str; 13] = [
        "Memory Cue Call Lock",
        "Deck track information display",
        "AVATAR Type, 100% (1/2) [x] {y} | <z> & \"To\" 'We'",
        "é è ü ñ ç ø å ß Æ Œ ł ž š ő ț Ђ Ж я Ω λ",
        "two\nlines, the second one longer",
        "\nfirst one empty, last one too\n",
        "tab\tand thin\u{2009}space",
        "arrows → ← ↑ √ ∞ ♥ ☺ ✔ 🎵 🔥",
        "not there: \u{10fffd} 漢字かな Ｓ",
        "0123456789:.,;!?+-=*/@#$€£",
        "…“quotes” – — • ™ © ®",
        "  spaces  at  the  ends  ",
        STRAIGHT,
    ];

    #[test]
    fn same_letters_as_egui() {
        let (mut texts, mut letters, mut pixels, mut off, mut far, mut most) = (0, 0, 0usize, 0usize, 0usize, 0u8);
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for h in [20.0, 18.0, 16.15, 16.0, 15.0, 14.0, 9.0, 31.3] {
                // (egui keeps the first of all sizes that come out at the same pixels: a screen for each.)
                let mut screen = Screen::new();
                for bold in [false, true] {
                    for s in TEXTS {
                        for just in [Just::TopLeft, Just::Left, Just::Centre, Just::Right, Just::TopRight] {
                            let (r, c) = (Rect::from_min_size(pos2(500.3, 200.7), vec2(570.0, 22.0)), Color32::from_rgb(200, 100, 50));
                            let new = screen.draw(scale, &|ui| draw(ui.painter(), r, s, h, bold, c, just));
                            let before = screen.draw(scale, &|ui| old::draw(ui, r, s, h, bold, c, just));
                            let what = format!("{s:?}, height {h}, bold {bold}, {just:?}, scale {scale}");
                            // (egui adds the space between letters after a new line too, and has symbols at sizes of other texts: a pixel at most.)
                            let room = if s.contains('\n') { 1.0 / scale + 0.04 } else { 0.04 };
                            assert!((new.1.min - before.1.min).length() < room && (new.1.max - before.1.max).length() < room, "{what}: {} was {}", new.1, before.1);
                            let room = if s.contains(['\n', '✔', '漢']) { 1.0 / scale + 1e-3 } else { 1e-3 };
                            assert_eq!(new.0.len(), before.0.len(), "{what}");
                            for (i, (a, b)) in new.0.iter().zip(&before.0).enumerate() {
                                assert!((a.0.min - b.0.min).length() < room && (a.0.max - b.0.max).length() < room, "{what}, letter {i}: {} was {}", a.0, b.0);
                                assert_eq!(a.1, b.1, "{what}");
                                for (x, y) in a.2.iter().zip(&b.2) {
                                    most = most.max(x.abs_diff(*y));
                                    off += (x != y) as usize;
                                    far += (x.abs_diff(*y) > 2) as usize;
                                }
                                letters += 1;
                                pixels += a.2.len();
                            }
                            texts += 1;
                        }
                    }
                }
            }
        }
        println!("{texts} texts, {letters} letters; {off} of {pixels} pixels differ, {far} of them by more than 2 of 255, at most by {most}");
        // (Here and there a curve is made of one straight part more or less than in egui.)
        assert!(off < pixels / 1000 && far < pixels / 10000 && most < 64);
    }
}
