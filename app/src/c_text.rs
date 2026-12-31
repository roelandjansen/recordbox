//! Texts: letters and lines from the C library (c/ui/text.h, and c/ui/label.h for Preferences), as triangles that show a
//! picture of the letters. egui draws them with the rest.

use crate::c_controls::{area, with_mesh, Area, Paint, Point};
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Pos2, Rect, Vec2};
use std::sync::{Arc, Mutex};

const PICTURE: usize = 2048;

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
struct TextStyle {
    family: i32,
    size: f32,
    line: f32,
    spacing: f32,
    wrap: f32,
    color: Color32,
    raised: f32,
    align: f32,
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
pub(crate) struct RawText {
    _private: [u8; 0],
}

extern "C" {
    fn text_new() -> *mut RawText;
    fn text_free(t: *mut RawText);
    fn text_add_family(t: *mut RawText, faces: *const Face, count: usize) -> i32;
    fn text_begin(t: *mut RawText);
    fn text_extent(t: *mut RawText, scale: f32, style: *const TextStyle, s: *const u8, length: usize) -> Point;
    fn text_draw(t: *mut RawText, p: *const Paint, style: *const TextStyle, at: Point, s: *const u8, length: usize);
    fn text_picture(t: *const RawText) -> Picture;
    fn text_shown(t: *mut RawText);
    fn menu_item_size(t: *mut RawText, scale: f32, item: *const RawItem, room: f32) -> Point;
    fn menu_item_face(p: *const Paint, item: *const RawItem, r: Area, hovered: f32, pressed: f32, light: bool);
    fn menu_item_text(t: *mut RawText, p: *const Paint, item: *const RawItem, r: Area, room: f32, light: bool) -> Area;
    fn text_fit(t: *mut RawText, scale: f32, style: *const TextStyle, s: *const u8, length: usize, room: f32, keep: Keep) -> Part;
    fn text_line_height(t: *const RawText, scale: f32, style: *const TextStyle) -> f32;
    fn field_measure(f: *mut RawField, t: *mut RawText, scale: f32, style: *const TextStyle) -> Point;
    fn field_draw(f: *const RawField, t: *mut RawText, p: *const Paint, style: *const TextStyle, at: Point);
    fn label_extent(t: *mut RawText, scale: f32, style: *const Style, s: *const u8, length: usize) -> Point;
    fn label_draw_at(t: *mut RawText, p: *const Paint, style: *const Style, at: Point, s: *const u8, length: usize);
    fn label_draw(t: *mut RawText, p: *const Paint, style: *const Style, r: Area, place: u32, s: *const u8, length: usize) -> Area;
}

/// Each family with its fonts; egui has them too.
type Fonts = Vec<(FontFamily, Vec<Arc<egui::FontData>>)>;
static FONTS: Mutex<Option<Arc<Fonts>>> = Mutex::new(None);

/// Called when egui gets its fonts.
pub fn install(fonts: &egui::FontDefinitions) {
    let all = fonts.families.iter().map(|(name, list)| (name.clone(), list.iter().filter_map(|f| fonts.font_data.get(f).cloned()).collect())).collect();
    *FONTS.lock().unwrap() = Some(Arc::new(all));
}

/// The letters drawn so far for one egui context.
struct Text {
    raw: *mut RawText,
    /// The numbers that C gave them.
    families: Vec<(FontFamily, i32)>,
    pref: [i32; 2],
    texture: Option<egui::TextureHandle>,
    frame: u64,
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
        let families = fonts
            .iter()
            .map(|(name, list)| {
                let faces: Vec<Face> = list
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
                (name.clone(), unsafe { text_add_family(raw, faces.as_ptr(), faces.len()) })
            })
            .collect();
        let mut t = Text { raw, families, pref: [0; 2], texture: None, frame: 0, _fonts: fonts };
        t.pref = ["pref", "pref-bold"].map(|f| t.family(&FontFamily::Name(f.into())));
        t
    }

    /// -1, which draws nothing, for one that is not there.
    fn family(&self, f: &FontFamily) -> i32 {
        self.families.iter().find(|(name, _)| name == f).map_or(-1, |f| f.1)
    }

    fn style(&self, height: f32, bold: bool, color: Color32) -> Style {
        Style { family: self.pref[bold as usize], height, bold, color }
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
    let frame = ctx.cumulative_pass_nr();
    let t = ctx.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::NULL, || Arc::new(Mutex::new(Text::new()))).clone());
    let mut t = t.lock().unwrap();
    if t.frame != frame {
        t.frame = frame;
        // SAFETY: nothing of this frame was drawn yet.
        unsafe { text_begin(t.raw) };
    }
    f(&mut t)
}

fn paint<R>(p: &egui::Painter, f: impl FnOnce(&Text, *const Paint) -> R) -> R {
    let (mesh, r) = with(p.ctx(), |t| {
        let (mut mesh, r) = with_mesh(p.ctx().pixels_per_point(), |paint| f(t, &paint));
        if !mesh.is_empty() {
            mesh.texture_id = t.show(p.ctx());
        }
        (mesh, r)
    });
    if !mesh.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
    r
}

// SAFETY, for all calls of C from here on: the text, the style and the mesh live until they return.

/// For what C measures with a text in it: the letters, and the number of this family of fonts.
pub(crate) fn measure_with<R>(ctx: &egui::Context, family: &FontFamily, f: impl FnOnce(*mut RawText, i32) -> R) -> R {
    with(ctx, |t| f(t.raw, t.family(family)))
}

/// The same for what it draws, with the mesh, which shows the letters.
pub(crate) fn draw_with<R>(p: &egui::Painter, family: &FontFamily, f: impl FnOnce(*mut RawText, *const Paint, i32) -> R) -> R {
    paint(p, |t, paint| f(t.raw, paint, t.family(family)))
}

/// For a panel that is wholly in C: the letters, the numbers of the fonts of the browser and the dialogs, and what gives the picture of the
/// letters once all of it is drawn.
pub(crate) fn panel_with<R>(ctx: &egui::Context, f: impl FnOnce(*mut RawText, [i32; 4], &mut dyn FnMut() -> egui::TextureId) -> R) -> R {
    with(ctx, |t| {
        let families = ["rb", "rb-bold", "inter", "inter-bold"].map(|n| t.family(&FontFamily::Name(n.into())));
        let mut shown = None;
        f(t.raw, families, &mut || *shown.get_or_insert_with(|| t.show(ctx)))
    })
}

// ---------------------------------------------------------------- all windows

/// Which part of a text stays when it is cut.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Keep {
    Start,
    /// For paths: the folder itself is at the end.
    End,
}

#[repr(C)]
struct Part {
    from: usize,
    to: usize,
    cut: bool,
}

/// A text in one font, and how large it is.
#[derive(Clone)]
pub struct Line {
    text: String,
    font: FontId,
    color: Color32,
    spacing: f32,
    wrap: f32,
    align: f32,
    raised: f32,
    size: Vec2,
}

impl Line {
    /// Lines longer than `wrap` are broken; 0: never. `spacing` is more room between letters.
    pub fn new(ctx: &egui::Context, text: impl Into<String>, font: FontId, color: Color32, spacing: f32, wrap: f32) -> Line {
        Line { text: text.into(), font, color, spacing, wrap, align: 0.0, raised: 0.0, size: Vec2::ZERO }.measured(ctx)
    }

    /// Each line in the middle (0.5) or at the right (1) of all of it. `raised`: where the letters are in a row that is rounded to
    /// more or fewer pixels: 0: at its bottom, 1: at its top.
    pub fn placed(self, ctx: &egui::Context, align: f32, raised: f32) -> Line {
        Line { align, raised, ..self }.measured(ctx)
    }

    fn measured(mut self, ctx: &egui::Context) -> Line {
        let l = &mut self;
        let scale = ctx.pixels_per_point();
        let s = with(ctx, |t| unsafe { text_extent(t.raw, scale, &l.style(t), l.text.as_ptr(), l.text.len()) });
        l.size = egui::vec2(s.x, s.y);
        self
    }

    /// In one line, at most `room` wide; true: "…" is in place of what did not fit.
    pub fn fit(ctx: &egui::Context, text: &str, font: FontId, color: Color32, room: f32, keep: Keep) -> (Line, bool) {
        let l = Line { text: String::new(), font, color, spacing: 0.0, wrap: 0.0, align: 0.0, raised: 0.0, size: Vec2::ZERO };
        let p = with(ctx, |t| unsafe { text_fit(t.raw, ctx.pixels_per_point(), &l.style(t), text.as_ptr(), text.len(), room, keep) });
        // (Broken off within a letter it would not be a text; C does not do that.)
        let part = text.get(p.from..p.to).unwrap_or(text);
        let shown = match keep {
            _ if !p.cut => part.to_string(),
            Keep::Start => format!("{part}…"),
            Keep::End => format!("…{part}"),
        };
        (Line::new(ctx, shown, l.font, color, 0.0, 0.0), p.cut)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn style(&self, t: &Text) -> TextStyle {
        TextStyle { family: t.family(&self.font.family), size: self.font.size, line: 0.0, spacing: self.spacing, wrap: self.wrap, color: self.color, raised: self.raised, align: self.align }
    }

    pub fn size(&self) -> Vec2 {
        self.size
    }

    /// With its left top at `at`.
    pub fn draw(&self, p: &egui::Painter, at: Pos2) {
        // (Letters can be a little outside their line.)
        if !p.clip_rect().intersects(Rect::from_min_size(at, self.size).expand(self.font.size)) {
            return;
        }
        crate::contrast::note(p, Rect::from_min_size(at, self.size), self.color, &self.text);
        paint(p, |t, paint| unsafe { text_draw(t.raw, paint, &self.style(t), Point { x: at.x + self.align * self.size.x, y: at.y }, self.text.as_ptr(), self.text.len()) });
    }

    #[cfg(test)]
    /// The same, made narrower or wider by `k`; its height stays.
    pub fn draw_squeezed(&self, p: &egui::Painter, at: Pos2, k: f32) {
        crate::contrast::note(p, Rect::from_min_size(at, egui::vec2(k * self.size.x, self.size.y)), self.color, &self.text);
        let (mut mesh, texture) = with(p.ctx(), |t| {
            let mesh = with_mesh(p.ctx().pixels_per_point(), |paint| unsafe { text_draw(t.raw, &paint, &self.style(t), Point { x: at.x, y: at.y }, self.text.as_ptr(), self.text.len()) }).0;
            (mesh, t.show(p.ctx()))
        });
        mesh.texture_id = texture;
        for v in &mut mesh.vertices {
            v.pos.x = at.x + (v.pos.x - at.x) * k;
        }
        p.add(egui::Shape::mesh(mesh));
    }
}

/// The texts of a painter; the names of egui's own are `text` and `layout_no_wrap`.
pub trait Texts {
    /// Draws a text with this side or corner of it at `pos`. Returns where it is.
    fn write(&self, pos: Pos2, anchor: Align2, text: impl ToString, font: FontId, color: Color32) -> Rect;
    /// A text to be measured first, and drawn later.
    fn measure(&self, text: impl Into<String>, font: FontId, color: Color32) -> Line;
    /// Draws it with its left top at `pos`.
    fn put(&self, pos: Pos2, line: &Line);
}

impl Texts for egui::Painter {
    fn put(&self, pos: Pos2, line: &Line) {
        line.draw(self, pos);
    }

    fn write(&self, pos: Pos2, anchor: Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
        let l = self.measure(text.to_string(), font, color);
        let r = anchor.anchor_size(pos, l.size);
        l.draw(self, r.min);
        r
    }

    fn measure(&self, text: impl Into<String>, font: FontId, color: Color32) -> Line {
        Line::new(self.ctx(), text, font, color, 0.0, 0.0)
    }
}

// ---------------------------------------------------------------- fields

/// See c_field.rs.
#[repr(C)]
pub(crate) struct RawField {
    _private: [u8; 0],
}

/// The size of the text of `f`, whose letters then have a place.
pub(crate) fn measure_field(ctx: &egui::Context, f: *mut RawField, font: &FontId) -> Vec2 {
    let l = Line { text: String::new(), font: font.clone(), color: Color32::WHITE, spacing: 0.0, wrap: 0.0, align: 0.0, raised: 0.0, size: Vec2::ZERO };
    let s = with(ctx, |t| unsafe { field_measure(f, t.raw, ctx.pixels_per_point(), &l.style(t)) });
    egui::vec2(s.x, s.y)
}

/// The height of a line as the font has it.
pub(crate) fn line_height(ctx: &egui::Context, font: &FontId) -> f32 {
    let l = Line { text: String::new(), font: font.clone(), color: Color32::WHITE, spacing: 0.0, wrap: 0.0, align: 0.0, raised: 0.0, size: Vec2::ZERO };
    with(ctx, |t| unsafe { text_line_height(t.raw, ctx.pixels_per_point(), &l.style(t)) })
}

pub(crate) fn draw_field(p: &egui::Painter, f: *const RawField, font: &FontId, color: Color32, at: Pos2) {
    let l = Line { text: String::new(), font: font.clone(), color, spacing: 0.0, wrap: 0.0, align: 0.0, raised: 0.0, size: Vec2::ZERO };
    paint(p, |t, paint| unsafe { field_draw(f, t.raw, paint, &l.style(t), Point { x: at.x, y: at.y }) });
}

// ---------------------------------------------------------------- Preferences

/// The width of the longest line, and `h` for each line.
pub fn size(ctx: &egui::Context, s: &str, h: f32, bold: bool) -> Vec2 {
    let scale = ctx.pixels_per_point();
    let p = with(ctx, |t| unsafe { label_extent(t.raw, scale, &t.style(h, bold, Color32::WHITE), s.as_ptr(), s.len()) });
    egui::vec2(p.x, p.y)
}

/// With its left top at `at`.
pub fn draw_at(p: &egui::Painter, at: Pos2, s: &str, h: f32, bold: bool, color: Color32) {
    if crate::contrast::wanted() {
        crate::contrast::note(p, Rect::from_min_size(at, size(p.ctx(), s, h, bold)), color, s);
    }
    paint(p, |t, paint| unsafe { label_draw_at(t.raw, paint, &t.style(h, bold, color), Point { x: at.x, y: at.y }, s.as_ptr(), s.len()) });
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

    let a = paint(p, |t, paint| unsafe { label_draw(t.raw, paint, &t.style(h, bold, color), area(r), place, s.as_ptr(), s.len()) });
    let r = Rect::from_min_max(egui::pos2(a.x0, a.y0), egui::pos2(a.x1, a.y1));
    crate::contrast::note(p, r, color, s);
    r
}

// ---------------------------------------------------------------- items of menus

#[repr(C)]
struct RawItem {
    label: *const u8,
    label_length: usize,
    key: *const u8,
    key_length: usize,
    family: i32,
    size: f32,
    color: Color32,
    pad: Point,
    gap: f32,
    min_height: f32,
    arrow: bool,
    open: bool,
    selected: bool,
}

/// An item of a menu, see struct menu_item in c/ui/menu.h.
#[derive(Default)]
pub struct Item {
    pub label: String,
    pub key: String,
    pub font: FontId,
    pub color: Color32,
    pub pad: Vec2,
    pub gap: f32,
    pub min_height: f32,
    pub arrow: bool,
    pub open: bool,
    pub selected: bool,
}

impl Item {
    fn raw(&self, t: &Text) -> RawItem {
        RawItem {
            label: self.label.as_ptr(),
            label_length: self.label.len(),
            key: self.key.as_ptr(),
            key_length: self.key.len(),
            family: t.family(&self.font.family),
            size: self.font.size,
            color: self.color,
            pad: Point { x: self.pad.x, y: self.pad.y },
            gap: self.gap,
            min_height: self.min_height,
            arrow: self.arrow,
            open: self.open,
            selected: self.selected,
        }
    }

    /// `room` is how wide it may be; 0: any width.
    pub fn size(&self, ctx: &egui::Context, room: f32) -> Vec2 {
        let scale = ctx.pixels_per_point();
        let s = with(ctx, |t| unsafe { menu_item_size(t.raw, scale, &self.raw(t), room) });
        egui::vec2(s.x, s.y)
    }

    pub fn draw(&self, p: &egui::Painter, r: Rect, room: f32, hovered: f32, pressed: f32) {
        let light = crate::theme::is_light();
        let face = with(p.ctx(), |t| with_mesh(p.ctx().pixels_per_point(), |paint| unsafe { menu_item_face(&paint, &self.raw(t), area(r), hovered, pressed, light) }).0);
        if !face.is_empty() {
            p.add(egui::Shape::mesh(face));
        }
        self.text(p, r, room);
    }

    /// The texts only.
    pub fn text(&self, p: &egui::Painter, r: Rect, room: f32) {
        let light = crate::theme::is_light();
        let a = paint(p, |t, paint| unsafe { menu_item_text(t.raw, paint, &self.raw(t), area(r), room, light) });
        let color = if self.color == Color32::TRANSPARENT { crate::theme::TEXT.c() } else { self.color };
        crate::contrast::note(p, Rect::from_min_max(egui::pos2(a.x0, a.y0), egui::pos2(a.x1, a.y1)), color, &self.label);
    }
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
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(2000.0, 6000.0))),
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

    #[derive(Default)]
    struct Compared {
        texts: usize,
        letters: usize,
        pixels: usize,
        off: usize,
        /// By more than 2 of 255.
        far: usize,
        most: u8,
    }

    impl Compared {
        fn add(&mut self, new: &Drawn, before: &Drawn, size_room: f32, room: f32, what: &str) {
            assert!((new.1.min - before.1.min).length() < size_room && (new.1.max - before.1.max).length() < size_room, "{what}: {} was {}", new.1, before.1);
            assert_eq!(new.0.len(), before.0.len(), "{what}");
            for (i, (a, b)) in new.0.iter().zip(&before.0).enumerate() {
                assert!((a.0.min - b.0.min).length() < room && (a.0.max - b.0.max).length() < room, "{what}, letter {i}: {} was {}", a.0, b.0);
                assert_eq!(a.1, b.1, "{what}");
                for (x, y) in a.2.iter().zip(&b.2) {
                    self.most = self.most.max(x.abs_diff(*y));
                    self.off += (x != y) as usize;
                    self.far += (x.abs_diff(*y) > 2) as usize;
                }
                self.letters += 1;
                self.pixels += a.2.len();
            }
            self.texts += 1;
        }

        fn end(self) {
            let Compared { texts, letters, pixels, off, far, most } = self;
            println!("{texts} texts, {letters} letters; {off} of {pixels} pixels differ, {far} of them by more than 2 of 255, at most by {most}");
            // (Here and there a curve is made of one straight part more or less than in egui.)
            assert!(off < pixels / 1000 && far < pixels / 10000 && most < 64);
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
        let mut all = Compared::default();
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
                            let size_room = if s.contains('\n') { 1.0 / scale + 0.04 } else { 0.04 };
                            let room = if s.contains(['\n', '✔', '漢']) { 1.0 / scale + 1e-3 } else { 1e-3 };
                            all.add(&new, &before, size_room, room, &what);
                        }
                    }
                }
            }
        }
        all.end();
    }

    #[test]
    fn same_lines_as_egui() {
        let long = [
            "The length of time before a track is added to Histories, and a-few-dashes-in-it, and/or marks.",
            "one_very_long_word_without_any_place_to_break_it_at_all and more",
            "漢字かなの長い文、これは。スペースがありません Latin 漢字",
            "first line which is long\n\nthird line which is long too ",
        ];
        let mut all = Compared::default();
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for size in [8.0, 10.5, 11.0, 13.5, 24.7] {
                let mut screen = Screen::new();
                let families: Vec<FontFamily> = screen.ctx.fonts(|f| f.families());
                for family in families {
                    let font = FontId::new(size, family);
                    let mut one = |s: &str, spacing: f32, wrap: f32, anchor: Align2| {
                        let (at, c) = (pos2(700.3, 2900.7), Color32::from_rgba_unmultiplied(200, 100, 50, 180));
                        let new = screen.draw(scale, &|ui| {
                            let l = Line::new(ui.ctx(), s, font.clone(), c, spacing, wrap);
                            let r = anchor.anchor_size(at, l.size());
                            ui.painter().put(r.min, &l);
                            r
                        });
                        let before = screen.draw(scale, &|ui| {
                            let mut job = egui::text::LayoutJob::simple(s.into(), font.clone(), c, if wrap > 0.0 { wrap } else { f32::INFINITY });
                            job.sections.iter_mut().for_each(|s| s.format.extra_letter_spacing = spacing);
                            let g = ui.painter().layout_job(job);
                            let r = anchor.anchor_size(at, g.size());
                            ui.painter().galley(r.min, g, c);
                            r
                        });
                        let shift = if s.contains('\n') { spacing } else { 0.0 };
                        let room = if shift > 0.0 || s.contains(['✔', '漢']) { shift + 1.0 / scale + 0.04 } else { 0.04 };
                        all.add(&new, &before, room, room, &format!("{s:?}, {font:?}, spacing {spacing}, wrap {wrap}, {anchor:?}, scale {scale}"));
                    };
                    for s in TEXTS {
                        for anchor in [Align2::CENTER_CENTER, Align2::LEFT_CENTER, Align2::RIGHT_CENTER] {
                            one(s, 0.0, 0.0, anchor);
                        }
                        one(s, 0.6, 0.0, Align2::LEFT_CENTER);
                    }
                    for s in long {
                        for wrap in [3.0, 47.3, 100.0, 161.8, 400.0] {
                            one(s, 0.0, wrap, Align2::LEFT_CENTER);
                        }
                    }
                }
            }
        }
        all.end();
    }

    #[test]
    fn same_cut_lines_as_egui() {
        let mut all = Compared::default();
        let (mut cut, mut other) = (0, 0);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for size in [8.0, 11.5, 13.5, 24.7] {
                let mut screen = Screen::new();
                let families: Vec<FontFamily> = screen.ctx.fonts(|f| f.families());
                for family in families {
                    let font = FontId::new(size, family);
                    for s in TEXTS {
                        for room in [3.0, 21.0, 47.3, 80.0, 100.0, 161.8, 400.0] {
                            let (at, c) = (pos2(700.3, 2900.7), Color32::from_rgb(200, 100, 50));
                            let new = screen.draw(scale, &|ui| {
                                let l = Line::fit(ui.ctx(), s, font.clone(), c, room, Keep::Start).0;
                                ui.painter().put(at, &l);
                                Rect::from_min_size(at, l.size())
                            });
                            let before = screen.draw(scale, &|ui| {
                                let mut job = egui::text::LayoutJob::simple(s.into(), font.clone(), c, room);
                                job.wrap.max_rows = 1;
                                job.wrap.break_anywhere = true;
                                let g = ui.painter().layout_job(job);
                                let r = Rect::from_min_size(at, g.size());
                                ui.painter().galley(at, g, c);
                                r
                            });
                            // (egui does not put the "…" at a whole pixel before it draws it.)
                            let near = 1.0 / scale + 0.04;
                            // So where it just fits or just does not, one letter more or less can stay.
                            cut += 1;
                            if (new.1.width() - before.1.width()).abs() > near || new.0.len() != before.0.len() {
                                assert!(new.0.len().abs_diff(before.0.len()) <= 1 && new.1.width() < room + 1.04, "{s:?}, {font:?}, room {room}, scale {scale}: {} was {}", new.1, before.1);
                                other += 1;
                                continue;
                            }
                            all.add(&new, &before, 1.5 * near, near, &format!("{s:?}, {font:?}, room {room}, scale {scale}"));
                        }
                    }
                }
            }
        }
        println!("{other} of {cut} with another letter at the end");
        assert!(other < cut / 50);
        all.end();
    }
}
