//! Between our types and those of egui, for the tests that compare with it.

use super::*;

impl From<egui::Key> for Key {
    fn from(k: egui::Key) -> Key {
        Key::ALL[k as usize]
    }
}

impl From<Key> for egui::Key {
    fn from(k: Key) -> egui::Key {
        egui::Key::from_name(k.name()).unwrap()
    }
}

impl From<egui::Modifiers> for Modifiers {
    fn from(m: egui::Modifiers) -> Modifiers {
        Modifiers { alt: m.alt, ctrl: m.ctrl, shift: m.shift, command: m.command }
    }
}

impl From<Modifiers> for egui::Modifiers {
    fn from(m: Modifiers) -> egui::Modifiers {
        egui::Modifiers { alt: m.alt, ctrl: m.ctrl, shift: m.shift, command: m.command, mac_cmd: false }
    }
}

impl From<egui::ViewportId> for ViewportId {
    fn from(v: egui::ViewportId) -> ViewportId {
        ViewportId(v.0.into())
    }
}

impl From<ViewportId> for egui::ViewportId {
    fn from(v: ViewportId) -> egui::ViewportId {
        egui::ViewportId(v.0.into())
    }
}

impl From<PointerButton> for egui::PointerButton {
    fn from(b: PointerButton) -> egui::PointerButton {
        [egui::PointerButton::Primary, egui::PointerButton::Secondary, egui::PointerButton::Middle, egui::PointerButton::Extra1, egui::PointerButton::Extra2][b as usize]
    }
}

impl From<egui::PointerButton> for PointerButton {
    fn from(b: egui::PointerButton) -> PointerButton {
        [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle, PointerButton::Extra1, PointerButton::Extra2][b as usize]
    }
}

impl From<EventFilter> for egui::EventFilter {
    fn from(f: EventFilter) -> egui::EventFilter {
        egui::EventFilter { tab: f.tab, horizontal_arrows: f.horizontal_arrows, vertical_arrows: f.vertical_arrows, escape: f.escape }
    }
}

impl From<CursorIcon> for egui::CursorIcon {
    fn from(c: CursorIcon) -> egui::CursorIcon {
        *egui::CursorIcon::ALL.iter().find(|e| format!("{e:?}") == format!("{c:?}")).unwrap()
    }
}

impl From<Event> for egui::Event {
    fn from(e: Event) -> egui::Event {
        match e {
            Event::Copy => egui::Event::Copy,
            Event::Cut => egui::Event::Cut,
            Event::Paste(s) => egui::Event::Paste(s),
            Event::Text(s) => egui::Event::Text(s),
            Event::Key { key, physical_key, pressed, repeat, modifiers } => egui::Event::Key { key: key.into(), physical_key: physical_key.map(Into::into), pressed, repeat, modifiers: modifiers.into() },
            Event::PointerMoved(p) => egui::Event::PointerMoved(p.into()),
            Event::PointerButton { pos, button, pressed, modifiers } => egui::Event::PointerButton { pos: pos.into(), button: button.into(), pressed, modifiers: modifiers.into() },
            Event::PointerGone => egui::Event::PointerGone,
            Event::MouseWheel { unit, delta, modifiers } => {
                let unit = [egui::MouseWheelUnit::Point, egui::MouseWheelUnit::Line, egui::MouseWheelUnit::Page][unit as usize];
                egui::Event::MouseWheel { unit, delta: delta.into(), modifiers: modifiers.into() }
            }
            Event::Zoom(by) => egui::Event::Zoom(by),
            Event::Ime(ImeEvent::Enabled) => egui::Event::Ime(egui::ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit(s)) => egui::Event::Ime(egui::ImeEvent::Preedit(s)),
            Event::Ime(ImeEvent::Commit(s)) => egui::Event::Ime(egui::ImeEvent::Commit(s)),
            Event::Ime(ImeEvent::Disabled) => egui::Event::Ime(egui::ImeEvent::Disabled),
            Event::WindowFocused(on) => egui::Event::WindowFocused(on),
            Event::Screenshot { user_data, image } => egui::Event::Screenshot { viewport_id: egui::ViewportId::ROOT, user_data: egui::UserData { data: user_data.data }, image: std::sync::Arc::new((*image).clone().into()) },
        }
    }
}

impl From<RawInput> for egui::RawInput {
    fn from(i: RawInput) -> egui::RawInput {
        let window = egui::ViewportInfo {
            native_pixels_per_point: i.window.native_pixels_per_point,
            inner_rect: i.window.inner_rect.map(Into::into),
            fullscreen: Some(i.window.fullscreen),
            events: if i.window.close { vec![egui::ViewportEvent::Close] } else { vec![] },
            ..Default::default()
        };
        egui::RawInput {
            viewport_id: i.viewport_id.into(),
            viewports: std::iter::once((i.viewport_id.into(), window)).collect(),
            screen_rect: i.screen_rect.map(Into::into),
            time: i.time,
            predicted_dt: i.predicted_dt,
            modifiers: i.modifiers.into(),
            events: i.events.into_iter().map(Into::into).collect(),
            dropped_files: i.dropped_files.into_iter().map(|p| egui::DroppedFile { path: Some(p), ..Default::default() }).collect(),
            focused: i.focused,
            ..Default::default()
        }
    }
}

impl From<egui::Id> for Id {
    fn from(id: egui::Id) -> Id {
        Id::of_number(id.value())
    }
}

impl From<Id> for egui::Id {
    fn from(id: Id) -> egui::Id {
        // SAFETY: it is nothing but such a number, but egui has no way to make one of it. (The compiler checks the size.)
        unsafe { std::mem::transmute::<Id, egui::Id>(id) }
    }
}

impl From<Order> for egui::Order {
    fn from(o: Order) -> egui::Order {
        [egui::Order::Background, egui::Order::Middle, egui::Order::Foreground, egui::Order::Tooltip][o as usize]
    }
}

impl From<egui::Order> for Order {
    fn from(o: egui::Order) -> Order {
        // (That of egui has one more, for what it draws in tests.)
        [Order::Background, Order::Middle, Order::Foreground, Order::Tooltip, Order::Tooltip][o as usize]
    }
}

impl From<LayerId> for egui::LayerId {
    fn from(l: LayerId) -> egui::LayerId {
        egui::LayerId::new(l.order.into(), l.id.into())
    }
}

impl From<egui::LayerId> for LayerId {
    fn from(l: egui::LayerId) -> LayerId {
        LayerId::new(l.order.into(), l.id.into())
    }
}

impl From<Sense> for egui::Sense {
    fn from(s: Sense) -> egui::Sense {
        let (mut to, all) = (egui::Sense::hover(), [(s.senses_click(), egui::Sense::CLICK), (s.senses_drag(), egui::Sense::DRAG), (s.is_focusable(), egui::Sense::FOCUSABLE)]);
        all.iter().filter(|a| a.0).for_each(|a| to |= a.1);
        to
    }
}

impl From<egui::Sense> for Sense {
    fn from(s: egui::Sense) -> Sense {
        let all = [(s.senses_click(), Sense::click() - Sense::FOCUSABLE), (s.senses_drag(), Sense::drag() - Sense::FOCUSABLE), (s.is_focusable(), Sense::FOCUSABLE)];
        all.iter().filter(|a| a.0).fold(Sense::hover(), |to, a| to | a.1)
    }
}

impl From<Layout> for egui::Layout {
    fn from(l: Layout) -> egui::Layout {
        let (main_dir, main_align) = (if l.is_horizontal() { egui::Direction::LeftToRight } else { egui::Direction::TopDown }, egui::Align::Center);
        egui::Layout { main_dir, main_wrap: l.main_wrap, main_align, main_justify: l.main_justify, cross_align: l.cross_align.into(), cross_justify: l.cross_justify }
    }
}

impl From<egui::Layout> for Layout {
    fn from(l: egui::Layout) -> Layout {
        let main_dir = if l.is_horizontal() { Direction::LeftToRight } else { Direction::TopDown };
        Layout { main_dir, main_wrap: l.main_wrap, main_justify: l.main_justify, cross_align: l.cross_align.into(), cross_justify: l.cross_justify }
    }
}

impl From<UiBuilder> for egui::UiBuilder {
    fn from(b: UiBuilder) -> egui::UiBuilder {
        let mut to = egui::UiBuilder::new();
        to.id_salt = b.id_salt.map(Into::into);
        (to.layer_id, to.max_rect, to.layout) = (b.layer_id.map(Into::into), b.max_rect.map(Into::into), b.layout.map(Into::into));
        (to.disabled, to.invisible, to.sizing_pass) = (b.disabled, b.invisible, b.sizing_pass);
        to
    }
}

impl From<FontFamily> for egui::FontFamily {
    fn from(f: FontFamily) -> egui::FontFamily {
        match f {
            FontFamily::Proportional => egui::FontFamily::Proportional,
            FontFamily::Monospace => egui::FontFamily::Monospace,
            FontFamily::Name(n) => egui::FontFamily::Name(n),
        }
    }
}

impl From<egui::FontFamily> for FontFamily {
    fn from(f: egui::FontFamily) -> FontFamily {
        match f {
            egui::FontFamily::Proportional => FontFamily::Proportional,
            egui::FontFamily::Monospace => FontFamily::Monospace,
            egui::FontFamily::Name(n) => FontFamily::Name(n),
        }
    }
}

impl From<FontId> for egui::FontId {
    fn from(f: FontId) -> egui::FontId {
        egui::FontId::new(f.size, f.family.into())
    }
}

impl From<egui::FontId> for FontId {
    fn from(f: egui::FontId) -> FontId {
        FontId::new(f.size, f.family.into())
    }
}

impl From<TextWrapMode> for egui::TextWrapMode {
    fn from(w: TextWrapMode) -> egui::TextWrapMode {
        match w {
            TextWrapMode::Wrap => egui::TextWrapMode::Wrap,
            TextWrapMode::Extend => egui::TextWrapMode::Extend,
        }
    }
}

impl From<egui::TextWrapMode> for TextWrapMode {
    fn from(w: egui::TextWrapMode) -> TextWrapMode {
        match w {
            egui::TextWrapMode::Wrap => TextWrapMode::Wrap,
            egui::TextWrapMode::Extend => TextWrapMode::Extend,
            egui::TextWrapMode::Truncate => unreachable!(),
        }
    }
}

impl From<AboveOrBelow> for egui::AboveOrBelow {
    fn from(a: AboveOrBelow) -> egui::AboveOrBelow {
        if a == AboveOrBelow::Above { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below }
    }
}

/// Types with the same parts.
macro_rules! parts {
    ($($t:ident { $($part:ident),* })*) => {
        $(
            impl From<$t> for egui::$t {
                fn from(v: $t) -> egui::$t {
                    egui::$t { $($part: v.$part.into()),* }
                }
            }

            impl From<egui::$t> for $t {
                fn from(v: egui::$t) -> $t {
                    $t { $($part: v.$part.into()),* }
                }
            }
        )*
    };
}

parts! {
    Pos2 { x, y }
    Vec2 { x, y }
    Rect { min, max }
    Rangef { min, max }
    Margin { left, right, top, bottom }
    CornerRadius { nw, ne, sw, se }
    Stroke { width, color }
}

impl From<Align> for egui::Align {
    fn from(a: Align) -> egui::Align {
        [egui::Align::Min, egui::Align::Center, egui::Align::Max][a as usize]
    }
}

impl From<egui::Align> for Align {
    fn from(a: egui::Align) -> Align {
        [Align::Min, Align::Center, Align::Max][a as usize]
    }
}

impl From<Align2> for egui::Align2 {
    fn from(a: Align2) -> egui::Align2 {
        egui::Align2(a.0.map(Into::into))
    }
}

impl From<egui::Align2> for Align2 {
    fn from(a: egui::Align2) -> Align2 {
        Align2(a.0.map(Into::into))
    }
}

impl From<Color32> for egui::Color32 {
    fn from(c: Color32) -> egui::Color32 {
        egui::Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3])
    }
}

impl From<egui::Color32> for Color32 {
    fn from(c: egui::Color32) -> Color32 {
        Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3])
    }
}

impl From<TextureId> for egui::TextureId {
    fn from(t: TextureId) -> egui::TextureId {
        if t.0 == 0 { egui::TextureId::default() } else { egui::TextureId::User(t.0) }
    }
}

impl From<egui::TextureId> for TextureId {
    fn from(t: egui::TextureId) -> TextureId {
        TextureId(if let egui::TextureId::User(n) = t { n } else { 0 })
    }
}

impl From<Vertex> for egui::epaint::Vertex {
    fn from(v: Vertex) -> egui::epaint::Vertex {
        egui::epaint::Vertex { pos: v.pos.into(), uv: v.uv.into(), color: v.color.into() }
    }
}

impl From<egui::epaint::Vertex> for Vertex {
    fn from(v: egui::epaint::Vertex) -> Vertex {
        Vertex { pos: v.pos.into(), uv: v.uv.into(), color: v.color.into() }
    }
}

impl From<Mesh> for egui::Mesh {
    fn from(m: Mesh) -> egui::Mesh {
        egui::Mesh { indices: m.indices, vertices: m.vertices.into_iter().map(Into::into).collect(), texture_id: m.texture_id.into() }
    }
}

impl From<egui::Mesh> for Mesh {
    fn from(m: egui::Mesh) -> Mesh {
        Mesh { indices: m.indices, vertices: m.vertices.into_iter().map(Into::into).collect(), texture_id: m.texture_id.into() }
    }
}

impl From<ColorImage> for egui::ColorImage {
    fn from(i: ColorImage) -> egui::ColorImage {
        egui::ColorImage { size: i.size, pixels: i.pixels.into_iter().map(Into::into).collect() }
    }
}

impl From<egui::ColorImage> for ColorImage {
    fn from(i: egui::ColorImage) -> ColorImage {
        ColorImage { size: i.size, pixels: i.pixels.into_iter().map(Into::into).collect() }
    }
}
