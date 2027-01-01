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
        ViewportId(v.0)
    }
}

impl From<ViewportId> for egui::ViewportId {
    fn from(v: ViewportId) -> egui::ViewportId {
        egui::ViewportId(v.0)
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
