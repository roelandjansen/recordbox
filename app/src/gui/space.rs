//! Places and sizes in a window, in points, from its upper left corner.

use std::fmt;
use std::ops::{Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, RangeFrom, RangeFull, RangeInclusive, RangeToInclusive, Sub, SubAssign};

/// A place.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Pos2 {
    pub x: f32,
    pub y: f32,
}

/// A way or a size.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

pub const fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2 { x, y }
}

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    (1.0 - t) * a + t * b
}

/// What both have.
macro_rules! both {
    ($t:ident, $new:ident) => {
        impl $t {
            pub const ZERO: $t = $new(0.0, 0.0);

            fn each(self, f: impl Fn(f32) -> f32) -> $t {
                $new(f(self.x), f(self.y))
            }

            fn with(self, o: $t, f: impl Fn(f32, f32) -> f32) -> $t {
                $new(f(self.x, o.x), f(self.y, o.y))
            }

            pub const fn new(x: f32, y: f32) -> $t {
                $new(x, y)
            }

            pub fn floor(self) -> $t {
                self.each(f32::floor)
            }

            pub fn round(self) -> $t {
                self.each(f32::round)
            }

            pub fn ceil(self) -> $t {
                self.each(f32::ceil)
            }

            /// To 1/32 of a point, so that adding up always gives the same.
            pub fn round_ui(self) -> $t {
                self.each(|v| (v / (1.0 / 32.0)).round() * (1.0 / 32.0))
            }

            pub fn is_finite(self) -> bool {
                self.x.is_finite() && self.y.is_finite()
            }

            #[must_use]
            pub fn min(self, o: $t) -> $t {
                self.with(o, f32::min)
            }

            #[must_use]
            pub fn max(self, o: $t) -> $t {
                self.with(o, f32::max)
            }

            #[must_use]
            pub fn clamp(self, min: $t, max: $t) -> $t {
                $new(self.x.clamp(min.x, max.x), self.y.clamp(min.y, max.y))
            }
        }

        impl Mul<f32> for $t {
            type Output = $t;

            fn mul(self, by: f32) -> $t {
                self.each(|v| v * by)
            }
        }

        impl Mul<$t> for f32 {
            type Output = $t;

            fn mul(self, v: $t) -> $t {
                v * self
            }
        }

        impl Div<f32> for $t {
            type Output = $t;

            fn div(self, by: f32) -> $t {
                self.each(|v| v / by)
            }
        }

        impl Add<Vec2> for $t {
            type Output = $t;

            fn add(self, o: Vec2) -> $t {
                $new(self.x + o.x, self.y + o.y)
            }
        }

        impl Sub<Vec2> for $t {
            type Output = $t;

            fn sub(self, o: Vec2) -> $t {
                $new(self.x - o.x, self.y - o.y)
            }
        }

        impl AddAssign<Vec2> for $t {
            fn add_assign(&mut self, o: Vec2) {
                *self = *self + o;
            }
        }

        impl SubAssign<Vec2> for $t {
            fn sub_assign(&mut self, o: Vec2) {
                *self = *self - o;
            }
        }

        impl From<[f32; 2]> for $t {
            fn from(v: [f32; 2]) -> $t {
                $new(v[0], v[1])
            }
        }

        impl From<$t> for [f32; 2] {
            fn from(v: $t) -> [f32; 2] {
                [v.x, v.y]
            }
        }

        impl From<(f32, f32)> for $t {
            fn from(v: (f32, f32)) -> $t {
                $new(v.0, v.1)
            }
        }

        /// 0: across, 1: down.
        impl Index<usize> for $t {
            type Output = f32;

            fn index(&self, n: usize) -> &f32 {
                match n {
                    0 => &self.x,
                    1 => &self.y,
                    _ => panic!("there is no {n}"),
                }
            }
        }

        impl IndexMut<usize> for $t {
            fn index_mut(&mut self, n: usize) -> &mut f32 {
                match n {
                    0 => &mut self.x,
                    1 => &mut self.y,
                    _ => panic!("there is no {n}"),
                }
            }
        }

        impl fmt::Debug for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let digits = f.precision().unwrap_or(1);
                write!(f, "[{:.digits$} {:.digits$}]", self.x, self.y)
            }
        }
    };
}

both!(Pos2, pos2);
both!(Vec2, vec2);

impl Pos2 {
    /// From the corner.
    pub fn to_vec2(self) -> Vec2 {
        vec2(self.x, self.y)
    }

    pub fn distance(self, o: Pos2) -> f32 {
        (self - o).length()
    }

    pub fn lerp(self, o: Pos2, t: f32) -> Pos2 {
        self.with(o, |a, b| lerp(a, b, t))
    }
}

impl Sub for Pos2 {
    type Output = Vec2;

    fn sub(self, o: Pos2) -> Vec2 {
        vec2(self.x - o.x, self.y - o.y)
    }
}

impl Vec2 {
    pub const X: Vec2 = vec2(1.0, 0.0);
    pub const Y: Vec2 = vec2(0.0, 1.0);
    pub const INFINITY: Vec2 = Vec2::splat(f32::INFINITY);

    pub const fn splat(v: f32) -> Vec2 {
        vec2(v, v)
    }

    pub fn to_pos2(self) -> Pos2 {
        pos2(self.x, self.y)
    }

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    /// Of length 1, or 0.
    #[must_use]
    pub fn normalized(self) -> Vec2 {
        let length = self.length();
        if length <= 0.0 { self } else { self / length }
    }

    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    #[must_use]
    pub fn abs(self) -> Vec2 {
        self.each(f32::abs)
    }

    pub fn min_elem(self) -> f32 {
        self.x.min(self.y)
    }

    pub fn max_elem(self) -> f32 {
        self.x.max(self.y)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;

    fn neg(self) -> Vec2 {
        self.each(|v| -v)
    }
}

impl Mul for Vec2 {
    type Output = Vec2;

    fn mul(self, o: Vec2) -> Vec2 {
        self.with(o, |a, b| a * b)
    }
}

impl Div for Vec2 {
    type Output = Vec2;

    fn div(self, o: Vec2) -> Vec2 {
        self.with(o, |a, b| a / b)
    }
}

impl MulAssign<f32> for Vec2 {
    fn mul_assign(&mut self, by: f32) {
        *self = *self * by;
    }
}

impl DivAssign<f32> for Vec2 {
    fn div_assign(&mut self, by: f32) {
        *self = *self / by;
    }
}

/// From one number to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rangef {
    pub min: f32,
    pub max: f32,
}

impl Rangef {
    pub const fn new(min: f32, max: f32) -> Rangef {
        Rangef { min, max }
    }

    #[cfg(test)]
    pub const fn point(v: f32) -> Rangef {
        Rangef::new(v, v)
    }

    #[cfg(test)]
    pub fn span(self) -> f32 {
        self.max - self.min
    }

    #[cfg(test)]
    pub fn center(self) -> f32 {
        0.5 * (self.min + self.max)
    }

    pub fn contains(self, v: f32) -> bool {
        self.min <= v && v <= self.max
    }
}

impl From<RangeInclusive<f32>> for Rangef {
    fn from(r: RangeInclusive<f32>) -> Rangef {
        Rangef::new(*r.start(), *r.end())
    }
}

impl From<RangeFrom<f32>> for Rangef {
    fn from(r: RangeFrom<f32>) -> Rangef {
        Rangef::new(r.start, f32::INFINITY)
    }
}

impl From<RangeToInclusive<f32>> for Rangef {
    fn from(r: RangeToInclusive<f32>) -> Rangef {
        Rangef::new(f32::NEG_INFINITY, r.end)
    }
}

impl From<RangeFull> for Rangef {
    fn from(_: RangeFull) -> Rangef {
        Rangef::new(f32::NEG_INFINITY, f32::INFINITY)
    }
}

/// Where something is in a place that is larger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// Left or above.
    #[default]
    Min,
    Center,
    Max,
}

impl Align {
    /// From 0 to 1.
    pub fn to_factor(self) -> f32 {
        match self {
            Align::Min => 0.0,
            Align::Center => 0.5,
            Align::Max => 1.0,
        }
    }
}

/// The same for both ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Align2(pub [Align; 2]);

impl Align2 {
    pub const LEFT_BOTTOM: Align2 = Align2([Align::Min, Align::Max]);
    pub const LEFT_CENTER: Align2 = Align2([Align::Min, Align::Center]);
    pub const LEFT_TOP: Align2 = Align2([Align::Min, Align::Min]);
    #[cfg(test)]
    pub const CENTER_BOTTOM: Align2 = Align2([Align::Center, Align::Max]);
    pub const CENTER_CENTER: Align2 = Align2([Align::Center, Align::Center]);
    #[cfg(test)]
    pub const CENTER_TOP: Align2 = Align2([Align::Center, Align::Min]);
    #[cfg(test)]
    pub const RIGHT_BOTTOM: Align2 = Align2([Align::Max, Align::Max]);
    pub const RIGHT_CENTER: Align2 = Align2([Align::Max, Align::Center]);
    pub const RIGHT_TOP: Align2 = Align2([Align::Max, Align::Min]);

    pub fn x(self) -> Align {
        self.0[0]
    }

    pub fn y(self) -> Align {
        self.0[1]
    }

    /// Something of this size with this corner of it at `at`.
    pub fn anchor_size(self, at: Pos2, size: Vec2) -> Rect {
        let from = |a: Align, at: f32, size: f32| match a {
            Align::Min => at,
            Align::Center => at - 0.5 * size,
            Align::Max => at - size,
        };
        Rect::from_min_size(pos2(from(self.x(), at.x, size.x), from(self.y(), at.y, size.y)), size)
    }

    /// Something of this size in `r`.
    pub fn align_size_within_rect(self, size: Vec2, r: Rect) -> Rect {
        let within = |a: Align, size: f32, r: Rangef| {
            let from = match a {
                Align::Min => r.min,
                Align::Center => (r.min + r.max) / 2.0 - size / 2.0,
                Align::Max => return Rangef::new(r.max - size, r.max),
            };
            Rangef::new(from, from + size)
        };
        Rect::from_x_y_ranges(within(self.x(), size.x, r.x_range()), within(self.y(), size.y, r.y_range()))
    }
}

/// A part of a window.
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct Rect {
    pub min: Pos2,
    pub max: Pos2,
}

impl Rect {
    pub const ZERO: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::ZERO);
    /// With anything else, `union` gives that.
    pub const NOTHING: Rect = Rect::from_min_max(pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY));

    pub const fn from_min_max(min: Pos2, max: Pos2) -> Rect {
        Rect { min, max }
    }

    pub fn from_min_size(min: Pos2, size: Vec2) -> Rect {
        Rect { min, max: min + size }
    }

    pub fn from_center_size(center: Pos2, size: Vec2) -> Rect {
        Rect { min: center - size * 0.5, max: center + size * 0.5 }
    }

    pub fn from_x_y_ranges(x: impl Into<Rangef>, y: impl Into<Rangef>) -> Rect {
        let (x, y) = (x.into(), y.into());
        Rect { min: pos2(x.min, y.min), max: pos2(x.max, y.max) }
    }

    /// Between two corners, whichever.
    #[cfg(test)]
    pub fn from_two_pos(a: Pos2, b: Pos2) -> Rect {
        Rect { min: a.min(b), max: a.max(b) }
    }

    /// Around all of them.
    #[cfg(test)]
    pub fn from_points(points: &[Pos2]) -> Rect {
        points.iter().fold(Rect::NOTHING, |r, p| Rect { min: r.min.min(*p), max: r.max.max(*p) })
    }

    #[must_use]
    #[cfg(test)]
    pub fn with_min_x(mut self, x: f32) -> Rect {
        self.min.x = x;
        self
    }

    #[must_use]
    pub fn with_min_y(mut self, y: f32) -> Rect {
        self.min.y = y;
        self
    }

    #[must_use]
    #[cfg(test)]
    pub fn with_max_x(mut self, x: f32) -> Rect {
        self.max.x = x;
        self
    }

    #[must_use]
    pub fn with_max_y(mut self, y: f32) -> Rect {
        self.max.y = y;
        self
    }

    #[cfg(test)]
    pub fn set_width(&mut self, width: f32) {
        self.max.x = self.min.x + width;
    }

    pub fn set_height(&mut self, height: f32) {
        self.max.y = self.min.y + height;
    }

    #[must_use]
    pub fn expand(self, by: f32) -> Rect {
        self.expand2(Vec2::splat(by))
    }

    #[must_use]
    pub fn expand2(self, by: Vec2) -> Rect {
        Rect { min: self.min - by, max: self.max + by }
    }

    #[must_use]
    pub fn shrink(self, by: f32) -> Rect {
        self.shrink2(Vec2::splat(by))
    }

    #[must_use]
    pub fn shrink2(self, by: Vec2) -> Rect {
        Rect { min: self.min + by, max: self.max - by }
    }

    #[must_use]
    pub fn translate(self, by: Vec2) -> Rect {
        Rect::from_min_size(self.min + by, self.size())
    }

    #[must_use]
    pub fn round_ui(self) -> Rect {
        Rect { min: self.min.round_ui(), max: self.max.round_ui() }
    }

    pub fn intersects(self, o: Rect) -> bool {
        self.min.x <= o.max.x && o.min.x <= self.max.x && self.min.y <= o.max.y && o.min.y <= self.max.y
    }

    pub fn contains(self, p: Pos2) -> bool {
        self.min.x <= p.x && p.x <= self.max.x && self.min.y <= p.y && p.y <= self.max.y
    }

    #[cfg(test)]
    pub fn contains_rect(self, o: Rect) -> bool {
        self.contains(o.min) && self.contains(o.max)
    }

    /// The nearest place in it.
    #[cfg(test)]
    pub fn clamp(self, p: Pos2) -> Pos2 {
        p.clamp(self.min, self.max)
    }

    /// Around both.
    #[must_use]
    pub fn union(self, o: Rect) -> Rect {
        Rect { min: self.min.min(o.min), max: self.max.max(o.max) }
    }

    /// What is in both.
    #[must_use]
    pub fn intersect(self, o: Rect) -> Rect {
        Rect { min: self.min.max(o.min), max: self.max.min(o.max) }
    }

    pub fn center(self) -> Pos2 {
        pos2((self.min.x + self.max.x) / 2.0, (self.min.y + self.max.y) / 2.0)
    }

    pub fn size(self) -> Vec2 {
        self.max - self.min
    }

    pub fn width(self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(self) -> f32 {
        self.max.y - self.min.y
    }

    #[cfg(test)]
    pub fn area(self) -> f32 {
        self.width() * self.height()
    }

    /// At this part of its width and height.
    #[cfg(test)]
    pub fn lerp_inside(self, t: Vec2) -> Pos2 {
        pos2(lerp(self.min.x, self.max.x, t.x), lerp(self.min.y, self.max.y, t.y))
    }

    pub fn x_range(self) -> Rangef {
        Rangef::new(self.min.x, self.max.x)
    }

    pub fn y_range(self) -> Rangef {
        Rangef::new(self.min.y, self.max.y)
    }

    /// There is something in it.
    pub fn is_positive(self) -> bool {
        self.min.x < self.max.x && self.min.y < self.max.y
    }

    #[cfg(test)]
    pub fn is_finite(self) -> bool {
        self.min.is_finite() && self.max.is_finite()
    }

    #[cfg(test)]
    pub fn left(self) -> f32 {
        self.min.x
    }

    #[cfg(test)]
    pub fn right(self) -> f32 {
        self.max.x
    }

    pub fn top(self) -> f32 {
        self.min.y
    }

    #[cfg(test)]
    pub fn bottom(self) -> f32 {
        self.max.y
    }

    pub fn left_top(self) -> Pos2 {
        self.min
    }

    #[cfg(test)]
    pub fn center_top(self) -> Pos2 {
        pos2(self.center().x, self.min.y)
    }

    #[cfg(test)]
    pub fn right_top(self) -> Pos2 {
        pos2(self.max.x, self.min.y)
    }

    pub fn left_center(self) -> Pos2 {
        pos2(self.min.x, self.center().y)
    }

    #[cfg(test)]
    pub fn right_center(self) -> Pos2 {
        pos2(self.max.x, self.center().y)
    }

    pub fn left_bottom(self) -> Pos2 {
        pos2(self.min.x, self.max.y)
    }

    #[cfg(test)]
    pub fn center_bottom(self) -> Pos2 {
        pos2(self.center().x, self.max.y)
    }

    #[cfg(test)]
    pub fn right_bottom(self) -> Pos2 {
        self.max
    }
}

impl Mul<f32> for Rect {
    type Output = Rect;

    fn mul(self, by: f32) -> Rect {
        Rect { min: self.min * by, max: self.max * by }
    }
}

impl Div<f32> for Rect {
    type Output = Rect;

    fn div(self, by: f32) -> Rect {
        Rect { min: self.min / by, max: self.max / by }
    }
}

impl fmt::Debug for Rect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?} - {:?}]", self.min, self.max)
    }
}

/// How much is left free around something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Margin {
    pub left: i8,
    pub right: i8,
    pub top: i8,
    pub bottom: i8,
}

impl Margin {
    pub const ZERO: Margin = Margin::same(0);

    pub const fn same(all: i8) -> Margin {
        Margin::symmetric(all, all)
    }

    pub const fn symmetric(x: i8, y: i8) -> Margin {
        Margin { left: x, right: x, top: y, bottom: y }
    }

    pub fn left_top(self) -> Vec2 {
        vec2(self.left.into(), self.top.into())
    }

    pub fn right_bottom(self) -> Vec2 {
        vec2(self.right.into(), self.bottom.into())
    }

    /// Of both sides together.
    pub fn sum(self) -> Vec2 {
        self.left_top() + self.right_bottom()
    }
}

/// At both sides, and above and below.
impl From<Vec2> for Margin {
    fn from(v: Vec2) -> Margin {
        Margin::symmetric(v.x.round() as i8, v.y.round() as i8)
    }
}

/// With it around.
impl Add<Margin> for Rect {
    type Output = Rect;

    fn add(self, m: Margin) -> Rect {
        Rect { min: self.min - m.left_top(), max: self.max + m.right_bottom() }
    }
}

/// Without it.
impl Sub<Margin> for Rect {
    type Output = Rect;

    fn sub(self, m: Margin) -> Rect {
        Rect { min: self.min + m.left_top(), max: self.max - m.right_bottom() }
    }
}

/// How round each corner is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CornerRadius {
    pub nw: u8,
    pub ne: u8,
    pub sw: u8,
    pub se: u8,
}

impl CornerRadius {
    #[cfg(test)]
    pub const ZERO: CornerRadius = CornerRadius::same(0);

    pub const fn same(r: u8) -> CornerRadius {
        CornerRadius { nw: r, ne: r, sw: r, se: r }
    }
}

/// A number that can be changed with the mouse.
pub trait Numeric: Copy + PartialOrd + 'static {
    /// Without a fraction.
    const INTEGRAL: bool;

    fn to_f64(self) -> f64;
    fn from_f64(v: f64) -> Self;
}

macro_rules! numeric {
    ($whole:literal: $($t:ident)*) => {
        $(impl Numeric for $t {
            const INTEGRAL: bool = $whole;

            fn to_f64(self) -> f64 {
                self as f64
            }

            fn from_f64(v: f64) -> $t {
                v as $t
            }
        })*
    };
}

numeric!(false: f32 f64);
numeric!(true: i8 u8 i16 u16 i32 u32 i64 u64 usize);

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, Rng, SeedableRng};

    fn one<T: PartialEq + fmt::Debug>(ours: T, egui: impl Into<T>, what: &str, of: impl fmt::Debug) {
        assert_eq!(ours, egui.into(), "{what} of {of:?}");
    }

    /// All of it gives exactly the same numbers as in egui.
    #[test]
    fn same_as_egui() {
        use egui::emath::GuiRounding as _;
        type E = egui::Rect;
        let all = [Align2::LEFT_BOTTOM, Align2::LEFT_CENTER, Align2::LEFT_TOP, Align2::CENTER_BOTTOM, Align2::CENTER_CENTER, Align2::CENTER_TOP, Align2::RIGHT_BOTTOM, Align2::RIGHT_CENTER, Align2::RIGHT_TOP];
        let of_egui = [egui::Align2::LEFT_BOTTOM, egui::Align2::LEFT_CENTER, egui::Align2::LEFT_TOP, egui::Align2::CENTER_BOTTOM, egui::Align2::CENTER_CENTER, egui::Align2::CENTER_TOP, egui::Align2::RIGHT_BOTTOM, egui::Align2::RIGHT_CENTER, egui::Align2::RIGHT_TOP];
        assert_eq!(all.map(egui::Align2::from), of_egui);
        let rng = &mut StdRng::seed_from_u64(1);
        for n in 0..200_000 {
            let whole = n % 3 == 0;
            let mut some = || { let v: f32 = rng.gen_range(-900.0..900.0); if whole { v.round() } else { v } };
            let (a, b, v, w, by) = (pos2(some(), some()), pos2(some(), some()), vec2(some(), some()), vec2(some(), some()), some());
            let (p, q, x, y): (egui::Pos2, egui::Pos2, egui::Vec2, egui::Vec2) = (a.into(), b.into(), v.into(), w.into());
            macro_rules! same {
                ($($ours:expr, $egui:expr;)*) => { $(one($ours, $egui, stringify!($ours), (a, b, v, w, by));)* };
            }
            same! {
                a + v, p + x;
                a - v, p - x;
                a - b, p - q;
                v + w, x + y;
                v - w, x - y;
                v * w, x * y;
                v / w, x / y;
                -v, -x;
                v * by, x * by;
                by * v, by * x;
                v / by, x / by;
                a * by, p * by;
                a / by, p / by;
                a.round(), p.round();
                v.floor(), x.floor();
                v.ceil(), x.ceil();
                a.round_ui(), p.round_ui();
                v.round_ui(), x.round_ui();
                v.length(), x.length();
                v.normalized(), x.normalized();
                v.angle(), x.angle();
                v.abs(), x.abs();
                v.min_elem(), x.min_elem();
                v.max_elem(), x.max_elem();
                a.distance(b), p.distance(q);
                a.lerp(b, by / 900.0), p.lerp(q, by / 900.0);
                a.min(b), p.min(q);
                a.max(b), p.max(q);
                Rect::from_min_max(a, b), E::from_min_max(p, q);
                Rect::from_min_size(a, v), E::from_min_size(p, x);
                Rect::from_center_size(a, v), E::from_center_size(p, x);
                Rect::from_two_pos(a, b), E::from_two_pos(p, q);
                Rect::from_points(&[a, b, v.to_pos2()]), E::from_points(&[p, q, x.to_pos2()]);
                Rect::from_x_y_ranges(a.x..=b.x, a.y..=b.y), E::from_x_y_ranges(a.x..=b.x, a.y..=b.y);
            }
            // (Also those with a corner on the wrong side.)
            let (r, o) = (Rect::from_min_size(a, v), Rect::from_two_pos(b, a + w * 0.5));
            let (e, u): (E, E) = (r.into(), o.into());
            let m = Margin { left: v.x as i8, right: v.y as i8, top: w.x as i8, bottom: w.y as i8 };
            same! {
                r.expand(by), e.expand(by);
                r.expand2(w), e.expand2(y);
                r.shrink(by), e.shrink(by);
                r.shrink2(w), e.shrink2(y);
                r.translate(w), e.translate(y);
                r.round_ui(), e.round_ui();
                r.union(o), e.union(u);
                r.intersect(o), e.intersect(u);
                r.intersects(o), e.intersects(u);
                r.contains(b), e.contains(q);
                r.contains_rect(o), e.contains_rect(u);
                o.clamp(b), u.clamp(q);
                r.center(), e.center();
                r.size(), e.size();
                r.width(), e.width();
                r.height(), e.height();
                r.area(), e.area();
                r.is_positive(), e.is_positive();
                r.is_finite(), e.is_finite();
                r.lerp_inside(w / 900.0), e.lerp_inside(y / 900.0);
                r.x_range(), e.x_range();
                r.y_range(), e.y_range();
                r.x_range().span(), e.x_range().span();
                r.x_range().center(), e.x_range().center();
                r.x_range().contains(by), e.x_range().contains(by);
                r.left_top(), e.left_top();
                r.center_top(), e.center_top();
                r.right_top(), e.right_top();
                r.left_center(), e.left_center();
                r.right_center(), e.right_center();
                r.left_bottom(), e.left_bottom();
                r.center_bottom(), e.center_bottom();
                r.right_bottom(), e.right_bottom();
                r.with_min_x(by), e.with_min_x(by);
                r.with_min_y(by), e.with_min_y(by);
                r.with_max_x(by), e.with_max_x(by);
                r.with_max_y(by), e.with_max_y(by);
                r * by, e * by;
                r / by, e / by;
                r + m, e + egui::Margin::from(m);
                r - m, e - egui::Margin::from(m);
                m.sum(), egui::Margin::from(m).sum();
                Margin::from(v / 9.0), egui::Margin::from(x / 9.0);
            }
            assert_eq!((format!("{a:?} {v:?} {r:?}")), format!("{p:?} {x:?} {e:?}"));
            for (ours, egui) in all.into_iter().zip(of_egui) {
                same! {
                    ours.anchor_size(b, v), egui.anchor_size(q, x);
                    ours.align_size_within_rect(w, o), egui.align_size_within_rect(y, u);
                }
            }
        }
        assert_eq!([Rect::NOTHING, Rect::ZERO], [E::NOTHING, E::ZERO].map(Rect::from));
    }

    /// As many as egui has, and the same.
    #[test]
    fn numbers() {
        fn same<T: Numeric + egui::emath::Numeric + std::fmt::Debug>(some: &[f64]) {
            assert_eq!(<T as Numeric>::INTEGRAL, <T as egui::emath::Numeric>::INTEGRAL);
            for v in some {
                let (a, b) = (<T as Numeric>::from_f64(*v), <T as egui::emath::Numeric>::from_f64(*v));
                assert_eq!((a, Numeric::to_f64(a)), (b, egui::emath::Numeric::to_f64(b)));
            }
        }
        let some = [0.0, 1.5, -1.5, 126.9, 127.1, -300.0, 1e7, 1e30, -1e30, 0.1];
        same::<f32>(&some);
        same::<f64>(&some);
        same::<i8>(&some);
        same::<u8>(&some);
        same::<i16>(&some);
        same::<u16>(&some);
        same::<i32>(&some);
        same::<u32>(&some);
        same::<i64>(&some);
        same::<u64>(&some);
        same::<usize>(&some);
    }
}
