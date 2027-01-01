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
            Event::PointerMoved(p) => egui::Event::PointerMoved(p),
            Event::PointerButton { pos, button, pressed, modifiers } => egui::Event::PointerButton { pos, button: button.into(), pressed, modifiers: modifiers.into() },
            Event::PointerGone => egui::Event::PointerGone,
            Event::MouseWheel { unit, delta, modifiers } => {
                let unit = [egui::MouseWheelUnit::Point, egui::MouseWheelUnit::Line, egui::MouseWheelUnit::Page][unit as usize];
                egui::Event::MouseWheel { unit, delta, modifiers: modifiers.into() }
            }
            Event::Zoom(by) => egui::Event::Zoom(by),
            Event::Ime(ImeEvent::Enabled) => egui::Event::Ime(egui::ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit(s)) => egui::Event::Ime(egui::ImeEvent::Preedit(s)),
            Event::Ime(ImeEvent::Commit(s)) => egui::Event::Ime(egui::ImeEvent::Commit(s)),
            Event::Ime(ImeEvent::Disabled) => egui::Event::Ime(egui::ImeEvent::Disabled),
            Event::WindowFocused(on) => egui::Event::WindowFocused(on),
            Event::Screenshot { user_data, image } => egui::Event::Screenshot { viewport_id: egui::ViewportId::ROOT, user_data: egui::UserData { data: user_data.data }, image },
        }
    }
}

impl From<RawInput> for egui::RawInput {
    fn from(i: RawInput) -> egui::RawInput {
        let window = egui::ViewportInfo {
            native_pixels_per_point: i.window.native_pixels_per_point,
            inner_rect: i.window.inner_rect,
            fullscreen: Some(i.window.fullscreen),
            events: if i.window.close { vec![egui::ViewportEvent::Close] } else { vec![] },
            ..Default::default()
        };
        egui::RawInput {
            viewport_id: i.viewport_id.into(),
            viewports: std::iter::once((i.viewport_id.into(), window)).collect(),
            screen_rect: i.screen_rect,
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
        let (main_dir, main_align) = (if l.is_horizontal() { egui::Direction::LeftToRight } else { egui::Direction::TopDown }, Align::Center);
        egui::Layout { main_dir, main_wrap: l.main_wrap, main_align, main_justify: l.main_justify, cross_align: l.cross_align, cross_justify: l.cross_justify }
    }
}

impl From<egui::Layout> for Layout {
    fn from(l: egui::Layout) -> Layout {
        let main_dir = if l.is_horizontal() { Direction::LeftToRight } else { Direction::TopDown };
        Layout { main_dir, main_wrap: l.main_wrap, main_justify: l.main_justify, cross_align: l.cross_align, cross_justify: l.cross_justify }
    }
}

impl From<UiBuilder> for egui::UiBuilder {
    fn from(b: UiBuilder) -> egui::UiBuilder {
        let mut to = egui::UiBuilder::new();
        to.id_salt = b.id_salt.map(Into::into);
        (to.layer_id, to.max_rect, to.layout) = (b.layer_id.map(Into::into), b.max_rect, b.layout.map(Into::into));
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
            TextWrapMode::Truncate => egui::TextWrapMode::Truncate,
        }
    }
}

impl From<egui::TextWrapMode> for TextWrapMode {
    fn from(w: egui::TextWrapMode) -> TextWrapMode {
        match w {
            egui::TextWrapMode::Wrap => TextWrapMode::Wrap,
            egui::TextWrapMode::Extend => TextWrapMode::Extend,
            egui::TextWrapMode::Truncate => TextWrapMode::Truncate,
        }
    }
}

impl From<AboveOrBelow> for egui::AboveOrBelow {
    fn from(a: AboveOrBelow) -> egui::AboveOrBelow {
        if a == AboveOrBelow::Above { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below }
    }
}
