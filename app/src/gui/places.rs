//! What is where: the numbers of controls, layers, how controls follow each other, and which font.

use super::{Align, Rect};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::num::NonZeroU64;
use std::sync::Arc;

/// By this a control or a layer is known from one picture to the next. Made of a name, or anything else that is the same each time.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id(NonZeroU64);

impl Id {
    pub const NULL: Id = Id(NonZeroU64::MAX);

    pub fn new(name: impl Hash) -> Id {
        // In the tests they are those of egui, to compare with.
        #[cfg(test)]
        return egui::Id::new(name).into();
        #[cfg(not(test))]
        Id::hash(name)
    }

    /// One that belongs to this one.
    pub fn with(self, name: impl Hash) -> Id {
        #[cfg(test)]
        return egui::Id::from(self).with(name).into();
        #[cfg(not(test))]
        Id::hash((self, name))
    }

    #[cfg_attr(test, allow(dead_code))]
    fn hash(name: impl Hash) -> Id {
        // (This one always begins the same.)
        let mut h = std::hash::DefaultHasher::new();
        name.hash(&mut h);
        Id::of_number(h.finish())
    }

    pub(super) fn of_number(n: u64) -> Id {
        Id(NonZeroU64::new(n).unwrap_or(NonZeroU64::MIN))
    }

    pub fn value(self) -> u64 {
        self.0.get()
    }

    /// The end of it, for messages.
    pub fn short_debug_format(self) -> String {
        format!("{:04X}", self.value() as u16)
    }
}

impl std::fmt::Debug for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.short_debug_format())
    }
}

/// An `Id` is a hash already, so it is not made into one again.
#[derive(Default)]
pub struct AsItIs(u64);

impl Hasher for AsItIs {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.0 = self.0 << 8 | u64::from(*b));
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

pub type IdMap<T> = HashMap<Id, T, BuildHasherDefault<AsItIs>>;

/// Kinds of layers, from the bottom to the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Order {
    Background,
    Middle,
    Foreground,
    Tooltip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayerId {
    pub order: Order,
    pub id: Id,
}

impl LayerId {
    pub fn new(order: Order, id: Id) -> LayerId {
        LayerId { order, id }
    }

    /// The one below everything.
    pub fn background() -> LayerId {
        LayerId::new(Order::Background, Id::new("background"))
    }

    /// For messages.
    pub fn short_debug_format(&self) -> String {
        let order = ["backg", "middl", "foreg", "toolt"][self.order as usize];
        format!("{order} {}", self.id.short_debug_format())
    }
}

/// What a control wants to know of the mouse and the keyboard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Sense(u8);

impl Sense {
    const HOVER: Sense = Sense(0);
    const CLICK: Sense = Sense(1);
    const DRAG: Sense = Sense(2);
    /// The keyboard can be for it.
    pub const FOCUSABLE: Sense = Sense(4);

    /// Only if the mouse is over it.
    pub fn hover() -> Sense {
        Sense::HOVER
    }

    pub fn click() -> Sense {
        Sense::CLICK | Sense::FOCUSABLE
    }

    pub fn drag() -> Sense {
        Sense::DRAG | Sense::FOCUSABLE
    }

    pub fn click_and_drag() -> Sense {
        Sense::click() | Sense::drag()
    }

    pub fn senses_click(self) -> bool {
        self.0 & Sense::CLICK.0 != 0
    }

    pub fn senses_drag(self) -> bool {
        self.0 & Sense::DRAG.0 != 0
    }

    pub fn is_focusable(self) -> bool {
        self.0 & Sense::FOCUSABLE.0 != 0
    }

    pub fn interactive(self) -> bool {
        self.senses_click() || self.senses_drag()
    }
}

impl std::ops::BitOr for Sense {
    type Output = Sense;

    fn bitor(self, other: Sense) -> Sense {
        Sense(self.0 | other.0)
    }
}

/// Without that.
impl std::ops::Sub for Sense {
    type Output = Sense;

    fn sub(self, other: Sense) -> Sense {
        Sense(self.0 & !other.0)
    }
}

impl std::fmt::Debug for Sense {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let all = [(self.senses_click(), "click"), (self.senses_drag(), "drag"), (self.is_focusable(), "focus")];
        f.debug_list().entries(all.iter().filter(|a| a.0).map(|a| a.1)).finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    LeftToRight,
    TopDown,
}

/// How controls follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub main_dir: Direction,
    /// Onwards in a next row or column when there is no room.
    pub main_wrap: bool,
    /// Each takes all that is left that way.
    pub main_justify: bool,
    /// Where in its row or column each is.
    pub cross_align: Align,
    /// Each is as high as the row, or as wide as the column.
    pub cross_justify: bool,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout::top_down(Align::Min)
    }
}

impl Layout {
    fn towards(main_dir: Direction, cross_align: Align) -> Layout {
        Layout { main_dir, main_wrap: false, main_justify: false, cross_align, cross_justify: false }
    }

    pub fn left_to_right(align: Align) -> Layout {
        Layout::towards(Direction::LeftToRight, align)
    }

    pub fn top_down(align: Align) -> Layout {
        Layout::towards(Direction::TopDown, align)
    }

    pub fn top_down_justified(align: Align) -> Layout {
        Layout::top_down(align).with_cross_justify(true)
    }

    /// One control that takes everything.
    pub fn centered_and_justified(main_dir: Direction) -> Layout {
        Layout { main_justify: true, cross_justify: true, ..Layout::towards(main_dir, Align::Center) }
    }

    pub fn with_main_wrap(self, main_wrap: bool) -> Layout {
        Layout { main_wrap, ..self }
    }

    pub fn with_cross_justify(self, cross_justify: bool) -> Layout {
        Layout { cross_justify, ..self }
    }

    pub fn is_horizontal(&self) -> bool {
        self.main_dir == Direction::LeftToRight
    }

    pub fn is_vertical(&self) -> bool {
        !self.is_horizontal()
    }

    /// Where something is in a place that is wider.
    pub fn horizontal_align(&self) -> Align {
        if self.is_horizontal() {
            Align::Center
        } else {
            self.cross_align
        }
    }

    /// The same for one that is higher.
    pub fn vertical_align(&self) -> Align {
        if self.is_horizontal() { self.cross_align } else { Align::Center }
    }

    /// Where a text is in its lines.
    pub fn horizontal_placement(&self) -> Align {
        if self.is_horizontal() { Align::Min } else { self.cross_align }
    }

    /// A control takes all of the width.
    pub fn horizontal_justify(&self) -> bool {
        if self.is_horizontal() { self.main_justify } else { self.cross_justify }
    }
}

/// What a new part of a window is to be; what is not said is as in the one that it is in.
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct UiBuilder {
    pub id_salt: Option<Id>,
    pub layer_id: Option<LayerId>,
    pub max_rect: Option<Rect>,
    pub layout: Option<Layout>,
    pub disabled: bool,
    pub invisible: bool,
    pub sizing_pass: bool,
}

impl UiBuilder {
    pub fn new() -> UiBuilder {
        UiBuilder::default()
    }

    /// Its name within the one that it is in.
    pub fn id_salt(mut self, name: impl Hash) -> UiBuilder {
        self.id_salt = Some(Id::new(name));
        self
    }

    pub fn layer_id(mut self, layer: LayerId) -> UiBuilder {
        self.layer_id = Some(layer);
        self
    }

    /// Where it is, and how large it may get.
    pub fn max_rect(mut self, r: Rect) -> UiBuilder {
        self.max_rect = Some(r);
        self
    }

    pub fn layout(mut self, layout: Layout) -> UiBuilder {
        self.layout = Some(layout);
        self
    }

    pub fn disabled(mut self) -> UiBuilder {
        self.disabled = true;
        self
    }

    pub fn invisible(mut self) -> UiBuilder {
        self.invisible = true;
        self.disabled = true;
        self
    }

    /// Only to know how large it gets.
    pub fn sizing_pass(mut self) -> UiBuilder {
        self.sizing_pass = true;
        self
    }
}

/// On which side of its field a list opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboveOrBelow {
    Above,
    Below,
}

/// What a text does that is too long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextWrapMode {
    /// On in a next line.
    Wrap,
    /// It makes its place wider.
    Extend,
    /// It ends in "…".
    Truncate,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontFamily {
    Proportional,
    Monospace,
    Name(Arc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontId {
    /// In points.
    pub size: f32,
    pub family: FontFamily,
}

impl Default for FontId {
    fn default() -> FontId {
        FontId::proportional(14.0)
    }
}

impl FontId {
    pub const fn new(size: f32, family: FontFamily) -> FontId {
        FontId { size, family }
    }

    pub const fn proportional(size: f32) -> FontId {
        FontId::new(size, FontFamily::Proportional)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Those that the program makes.
    #[test]
    fn a_number_for_each_name() {
        assert_eq!(Id::hash("list"), Id::hash(String::from("list")));
        assert_ne!(Id::hash("list"), Id::NULL);
        let (a, b) = (Id::hash("a"), Id::hash("b"));
        let mut all = std::collections::HashSet::new();
        for n in 0..50_000u64 {
            assert!(all.insert(Id::hash(n)) && all.insert(Id::hash((a, n))) && all.insert(Id::hash((b, n))) && all.insert(Id::hash(("row", n))), "{n}");
        }
        let mut map: IdMap<u64> = IdMap::default();
        (0..1000).for_each(|n| drop(map.insert(Id::hash(n), n)));
        assert!((0..1000).all(|n| map.get(&Id::hash(n)) == Some(&n)) && map.len() == 1000);
    }

    #[test]
    fn senses() {
        for s in [Sense::hover(), Sense::click(), Sense::drag(), Sense::click_and_drag(), Sense::click() - Sense::FOCUSABLE, Sense::hover() | Sense::FOCUSABLE] {
            let e = egui::Sense::from(s);
            assert_eq!((s.senses_click(), s.senses_drag(), s.is_focusable(), s.interactive()), (e.senses_click(), e.senses_drag(), e.is_focusable(), e.interactive()));
            assert_eq!(Sense::from(e), s);
        }
        assert_eq!(format!("{:?}", Sense::click()), "[\"click\", \"focus\"]");
    }
}
