//! Colours, pictures, and triangles in colour.

use super::{pos2, Pos2, Rect, Vec2};

/// Red, green, blue, and how opaque. The first three are already as much less as it is less opaque; with 0 for the last one the
/// colour is light that is added. It is struct colour of the C library (c/ui/mesh.h).
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Color32([u8; 4]);

/// The same as amounts of light, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba([f32; 4]);

/// To the nearest; what is beyond ends at 0 or 255.
fn byte(v: f32) -> u8 {
    (v + 0.5) as u8
}

/// The amount of light of a part of a colour.
fn light(v: u8) -> f32 {
    if v <= 10 { f32::from(v) / 3294.6 } else { ((f32::from(v) + 14.025) / 269.025).powf(2.4) }
}

fn of_light(v: f32) -> u8 {
    if v <= 0.0 {
        0
    } else if v <= 0.0031308 {
        byte(3294.6 * v)
    } else if v <= 1.0 {
        byte(269.025 * v.powf(1.0 / 2.4) - 14.025)
    } else {
        255
    }
}

impl Color32 {
    pub const TRANSPARENT: Color32 = Color32([0; 4]);
    pub const BLACK: Color32 = Color32::from_gray(0);
    #[cfg(test)]
    pub const GRAY: Color32 = Color32::from_gray(160);
    pub const WHITE: Color32 = Color32::from_gray(255);
    #[cfg(test)]
    pub const RED: Color32 = Color32::from_rgb(255, 0, 0);
    #[cfg(test)]
    pub const GREEN: Color32 = Color32::from_rgb(0, 255, 0);
    #[cfg(test)]
    pub const BLUE: Color32 = Color32::from_rgb(0, 0, 255);
    #[cfg(test)]
    pub const GOLD: Color32 = Color32::from_rgb(255, 215, 0);

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Color32 {
        Color32([r, g, b, 255])
    }

    pub const fn from_gray(v: u8) -> Color32 {
        Color32([v, v, v, 255])
    }

    pub const fn from_rgba_premultiplied(r: u8, g: u8, b: u8, a: u8) -> Color32 {
        Color32([r, g, b, a])
    }

    /// Of a colour that is not less yet.
    pub fn from_rgba_unmultiplied(r: u8, g: u8, b: u8, a: u8) -> Color32 {
        // (For whole pictures this has to be quick, so all results are made once.)
        static LESS: std::sync::OnceLock<Box<[u8]>> = std::sync::OnceLock::new();
        match a {
            0 => Color32::TRANSPARENT,
            255 => Color32::from_rgb(r, g, b),
            _ => {
                let less = LESS.get_or_init(|| (0..=u16::MAX).map(|i| of_light(light(i as u8) * (f32::from((i >> 8) as u8) / 255.0))).collect());
                let of = |v: u8| less[usize::from(a) << 8 | usize::from(v)];
                Color32([of(r), of(g), of(b), a])
            }
        }
    }

    pub const fn from_black_alpha(a: u8) -> Color32 {
        Color32([0, 0, 0, a])
    }

    #[cfg(test)]
    pub fn from_white_alpha(a: u8) -> Color32 {
        Rgba([f32::from(a) / 255.0; 4]).into()
    }

    pub const fn from_additive_luminance(v: u8) -> Color32 {
        Color32([v, v, v, 0])
    }

    pub const fn r(&self) -> u8 {
        self.0[0]
    }

    pub const fn g(&self) -> u8 {
        self.0[1]
    }

    pub const fn b(&self) -> u8 {
        self.0[2]
    }

    pub const fn a(&self) -> u8 {
        self.0[3]
    }

    pub const fn to_array(&self) -> [u8; 4] {
        self.0
    }

    /// As it would be if it were opaque, and how opaque it is.
    pub fn to_srgba_unmultiplied(&self) -> [u8; 4] {
        let [r, g, b, a] = Rgba::from(*self).0;
        let of = |v: f32| of_light(if a == 0.0 { v } else { v / a });
        [of(r), of(g), of(b), byte(a * 255.0)]
    }

    /// As light that is added.
    #[cfg(test)]
    pub const fn additive(self) -> Color32 {
        Color32([self.0[0], self.0[1], self.0[2], 0])
    }

    /// Paler, by numbers.
    pub fn gamma_multiply(self, by: f32) -> Color32 {
        Color32(self.0.map(|v| byte(f32::from(v) * by)))
    }

    /// Paler, by amount of light.
    pub fn linear_multiply(self, by: f32) -> Color32 {
        Rgba(Rgba::from(self).0.map(|v| by * v)).into()
    }

    /// On the way to another one.
    #[cfg(test)]
    pub fn lerp_to_gamma(&self, to: Color32, t: f32) -> Color32 {
        let on = |n: usize| byte((1.0 - t) * f32::from(self.0[n]) + t * f32::from(to.0[n]));
        Color32([on(0), on(1), on(2), on(3)])
    }
}

impl std::ops::Index<usize> for Color32 {
    type Output = u8;

    fn index(&self, n: usize) -> &u8 {
        &self.0[n]
    }
}

impl std::ops::IndexMut<usize> for Color32 {
    fn index_mut(&mut self, n: usize) -> &mut u8 {
        &mut self.0[n]
    }
}

impl std::fmt::Debug for Color32 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b, a] = self.0;
        write!(f, "#{r:02X}_{g:02X}_{b:02X}_{a:02X}")
    }
}

impl Rgba {
    pub const fn from_rgba_premultiplied(r: f32, g: f32, b: f32, a: f32) -> Rgba {
        Rgba([r, g, b, a])
    }

    pub const fn to_array(&self) -> [f32; 4] {
        self.0
    }
}

impl From<Color32> for Rgba {
    fn from(c: Color32) -> Rgba {
        Rgba([light(c.0[0]), light(c.0[1]), light(c.0[2]), f32::from(c.0[3]) / 255.0])
    }
}

impl From<Rgba> for Color32 {
    fn from(c: Rgba) -> Color32 {
        Color32([of_light(c.0[0]), of_light(c.0[1]), of_light(c.0[2]), byte(c.0[3] * 255.0)])
    }
}

/// Halfway to what it is drawn on, for what cannot be used.
pub fn tint_color_towards(c: Color32, to: Color32) -> Color32 {
    let a = c.a();
    let part = |n: usize| match a {
        0 => c[n] / 2,
        1..170 => c[n] / 2 + to[n] / (2 * 255 / i32::from(a)) as u8,
        _ => c[n] / 2 + to[n] / 2,
    };
    Color32([part(0), part(1), part(2), if a < 170 { a / 2 } else { a }])
}

/// A line of some width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub color: Color32,
}

impl Stroke {
    pub const NONE: Stroke = Stroke { width: 0.0, color: Color32::TRANSPARENT };

    pub fn new(width: f32, color: impl Into<Color32>) -> Stroke {
        Stroke { width, color: color.into() }
    }
}

impl<C: Into<Color32>> From<(f32, C)> for Stroke {
    fn from((width, color): (f32, C)) -> Stroke {
        Stroke::new(width, color)
    }
}

/// A picture, from its upper left corner, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorImage {
    pub size: [usize; 2],
    pub pixels: Vec<Color32>,
}

impl ColorImage {
    pub fn new(size: [usize; 2], color: Color32) -> ColorImage {
        ColorImage { size, pixels: vec![color; size[0] * size[1]] }
    }

    fn of([w, h]: [usize; 2], bytes: &[u8], color: impl Fn(u8, u8, u8, u8) -> Color32) -> ColorImage {
        assert_eq!(w * h * 4, bytes.len());
        ColorImage { size: [w, h], pixels: bytes.chunks_exact(4).map(|p| color(p[0], p[1], p[2], p[3])).collect() }
    }

    pub fn from_rgba_unmultiplied(size: [usize; 2], bytes: &[u8]) -> ColorImage {
        ColorImage::of(size, bytes, Color32::from_rgba_unmultiplied)
    }

    pub fn from_rgba_premultiplied(size: [usize; 2], bytes: &[u8]) -> ColorImage {
        ColorImage::of(size, bytes, Color32::from_rgba_premultiplied)
    }
}

/// A picture that the windows have (src/pictures.rs), by its number; 0 is none, for plain colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureId(pub u64);

/// A corner of a triangle. It is struct vertex of the C library (c/ui/mesh.h).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: Pos2,
    /// Where in the picture, from 0 to 1.
    pub uv: Pos2,
    pub color: Color32,
}

/// Triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Three corners for each.
    pub indices: Vec<u32>,
    pub vertices: Vec<Vertex>,
    pub texture_id: TextureId,
}

impl Mesh {
    #[cfg(test)]
    pub fn with_texture(texture_id: TextureId) -> Mesh {
        Mesh { texture_id, ..Mesh::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty() && self.vertices.is_empty()
    }

    #[cfg(test)]
    pub fn clear(&mut self) {
        self.indices.clear();
        self.vertices.clear();
    }

    pub fn colored_vertex(&mut self, pos: Pos2, color: Color32) {
        self.vertices.push(Vertex { pos, uv: Pos2::ZERO, color });
    }

    pub fn add_triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    /// With the part `uv` of its picture.
    pub fn add_rect_with_uv(&mut self, r: Rect, uv: Rect, color: Color32) {
        let n = self.vertices.len() as u32;
        self.add_triangle(n, n + 1, n + 2);
        self.add_triangle(n + 2, n + 1, n + 3);
        let corners = [(r.min, uv.min), (pos2(r.max.x, r.min.y), pos2(uv.max.x, uv.min.y)), (pos2(r.min.x, r.max.y), pos2(uv.min.x, uv.max.y)), (r.max, uv.max)];
        self.vertices.extend(corners.map(|(pos, uv)| Vertex { pos, uv, color }));
    }

    pub fn add_colored_rect(&mut self, r: Rect, color: Color32) {
        self.add_rect_with_uv(r, Rect::ZERO, color);
    }

    pub fn translate(&mut self, by: Vec2) {
        self.vertices.iter_mut().for_each(|v| v.pos += by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::vec2;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn same<T: PartialEq + std::fmt::Debug>(ours: T, egui: impl Into<T>, of: impl std::fmt::Debug) {
        assert_eq!(ours, egui.into(), "{of:?}");
    }

    /// All of it gives exactly the same colours as in egui.
    #[test]
    fn same_as_egui() {
        type E = egui::Color32;
        let named = [Color32::TRANSPARENT, Color32::BLACK, Color32::GRAY, Color32::WHITE, Color32::RED, Color32::GREEN, Color32::BLUE, Color32::GOLD];
        assert_eq!(named, [E::TRANSPARENT, E::BLACK, E::GRAY, E::WHITE, E::RED, E::GREEN, E::BLUE, E::GOLD].map(Color32::from));
        // Every amount of every part.
        for a in 0..=255u8 {
            assert_eq!([Color32::from_gray(a), Color32::from_black_alpha(a), Color32::from_white_alpha(a), Color32::from_additive_luminance(a)], [E::from_gray(a), E::from_black_alpha(a), E::from_white_alpha(a), E::from_additive_luminance(a)].map(Color32::from));
            for v in 0..=255u8 {
                same(Color32::from_rgba_unmultiplied(v, 255 - v, v / 2, a), E::from_rgba_unmultiplied(v, 255 - v, v / 2, a), (v, a));
                let (c, e) = (Color32::from_rgba_premultiplied(v, v / 2, 255 - v, a), E::from_rgba_premultiplied(v, v / 2, 255 - v, a));
                assert_eq!(Rgba::from(c).to_array(), egui::Rgba::from(e).to_array());
                assert_eq!(c.to_srgba_unmultiplied(), e.to_srgba_unmultiplied(), "{c:?}");
                same(c.additive(), e.additive(), c);
                assert_eq!(format!("{c:?}"), format!("{e:?}"));
            }
        }
        let rng = &mut StdRng::seed_from_u64(1);
        for _ in 0..300_000 {
            let (c, d) = (Color32(rng.gen()), Color32(rng.gen()));
            let (e, g): (E, E) = (c.into(), d.into());
            let by: f32 = match rng.gen_range(0..9) { 0 => 0.0, 1 => 1.0, _ => rng.gen() };
            same(c.gamma_multiply(by), e.gamma_multiply(by), (c, by));
            same(c.linear_multiply(by), e.linear_multiply(by), (c, by));
            same(c.lerp_to_gamma(d, by), e.lerp_to_gamma(g, by), (c, d, by));
            same(tint_color_towards(c, d), egui::ecolor::tint_color_towards(e, g), (c, d));
            let light: [f32; 4] = rng.gen();
            same(Color32::from(Rgba(light)), E::from(egui::Rgba::from_rgba_premultiplied(light[0], light[1], light[2], light[3])), light);
        }
    }

    #[test]
    fn triangles_and_pictures() {
        let rng = &mut StdRng::seed_from_u64(1);
        for _ in 0..2000 {
            let mut one = || rng.gen_range(-90.0..90.0f32);
            let (r, uv, by) = (Rect::from_min_size(pos2(one(), one()), vec2(one(), one())), Rect::from_min_max(pos2(one(), one()), pos2(one(), one())), vec2(one(), one()));
            let (c, d) = (Color32(rng.gen()), Color32(rng.gen()));
            let (mut m, mut e) = (Mesh::default(), egui::Mesh::default());
            assert!(m.is_empty());
            m.add_colored_rect(r, c);
            e.add_colored_rect(r.into(), c.into());
            m.colored_vertex(r.min, d);
            e.colored_vertex(r.min.into(), d.into());
            m.add_triangle(2, 3, 4);
            e.add_triangle(2, 3, 4);
            m.translate(by);
            e.translate(by.into());
            m.add_rect_with_uv(r, uv, d);
            e.add_rect_with_uv(r.into(), uv.into(), d.into());
            assert_eq!(egui::Mesh::from(m.clone()), e);
            m.clear();
            assert!(m.is_empty());
        }
        let bytes: Vec<u8> = (0..4 * 6 * 5).map(|_| rng.gen()).collect();
        assert_eq!(ColorImage::from_rgba_unmultiplied([6, 5], &bytes), egui::ColorImage::from_rgba_unmultiplied([6, 5], &bytes).into());
        assert_eq!(ColorImage::from_rgba_premultiplied([6, 5], &bytes), egui::ColorImage::from_rgba_premultiplied([6, 5], &bytes).into());
        assert_eq!(ColorImage::new([3, 2], Color32::GOLD), egui::ColorImage::new([3, 2], egui::Color32::GOLD).into());
    }
}
