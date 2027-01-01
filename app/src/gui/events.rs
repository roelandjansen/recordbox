//! What comes in for a window: the mouse, the keyboard, and how the window is.

use super::{ColorImage, Id, Key, Modifiers, Pos2, Rect, Vec2};
use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;

/// A window: the main one, or one with a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewportId(pub Id);

impl ViewportId {
    pub const ROOT: ViewportId = ViewportId(Id::NULL);

    pub fn from_hash_of(name: impl std::hash::Hash) -> ViewportId {
        ViewportId(Id::new(name))
    }
}

impl std::fmt::Debug for ViewportId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// What came for a window since its last picture, and how it is.
#[derive(Clone, Debug, PartialEq)]
pub struct RawInput {
    pub viewport_id: ViewportId,
    pub window: ViewportInfo,
    /// Of its contents; None as long as there are none.
    pub screen_rect: Option<Rect>,
    /// In seconds.
    pub time: Option<f64>,
    /// Until the next picture, in seconds.
    pub predicted_dt: f32,
    pub modifiers: Modifiers,
    pub events: Vec<Event>,
    pub dropped_files: Vec<PathBuf>,
    /// The keyboard is for it.
    pub focused: bool,
}

impl Default for RawInput {
    fn default() -> RawInput {
        RawInput {
            viewport_id: ViewportId::ROOT,
            window: ViewportInfo::default(),
            screen_rect: None,
            time: None,
            predicted_dt: 1.0 / 60.0,
            modifiers: Modifiers::NONE,
            events: vec![],
            dropped_files: vec![],
            focused: true,
        }
    }
}

impl RawInput {
    /// With what has come, which is gone from this one; how the window is stays.
    pub fn take(&mut self) -> RawInput {
        RawInput { events: std::mem::take(&mut self.events), dropped_files: std::mem::take(&mut self.dropped_files), ..self.clone() }
    }
}

/// How a window is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewportInfo {
    /// How much larger the screen asks things to be.
    pub native_pixels_per_point: Option<f32>,
    /// Where its contents are on the desktop.
    pub inner_rect: Option<Rect>,
    pub fullscreen: bool,
    /// The user wants to close it.
    pub close: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Copy,
    Cut,
    Paste(String),
    Text(String),
    Key {
        key: Key,
        /// The one that is at this place on an American keyboard.
        physical_key: Option<Key>,
        pressed: bool,
        /// It was down already.
        repeat: bool,
        modifiers: Modifiers,
    },
    PointerMoved(Pos2),
    PointerButton { pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers },
    /// The mouse left the window.
    PointerGone,
    MouseWheel { unit: MouseWheelUnit, delta: Vec2, modifiers: Modifiers },
    /// So many times larger. (SDL does not tell it yet; with the wheel and Ctrl it is a `MouseWheel`.)
    #[cfg_attr(not(test), allow(dead_code))]
    Zoom(f32),
    Ime(ImeEvent),
    WindowFocused(bool),
    /// The picture that was asked for, with what it is for.
    Screenshot { user_data: UserData, image: Arc<ColorImage> },
}

/// From an input method, for signs that take several keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
    Enabled,
    /// As far as it is.
    Preedit(String),
    Commit(String),
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
    Extra1,
    Extra2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseWheelUnit {
    Point,
    Line,
    #[cfg_attr(not(test), allow(dead_code))]
    Page,
}

/// Anything, to know again what a picture was asked for.
#[derive(Clone, Debug, Default)]
pub struct UserData {
    pub data: Option<Arc<dyn Any + Send + Sync>>,
}

impl UserData {
    pub fn new(data: impl Any + Send + Sync) -> UserData {
        UserData { data: Some(Arc::new(data)) }
    }
}

impl PartialEq for UserData {
    fn eq(&self, other: &UserData) -> bool {
        match (&self.data, &other.data) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

/// Which of the keys that move the keyboard to another control are for the one that has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventFilter {
    pub tab: bool,
    pub horizontal_arrows: bool,
    pub vertical_arrows: bool,
    pub escape: bool,
}

impl EventFilter {
    pub fn matches(&self, e: &Event) -> bool {
        match e {
            Event::Key { key: Key::Tab, .. } => self.tab,
            Event::Key { key: Key::ArrowLeft | Key::ArrowRight, .. } => self.horizontal_arrows,
            Event::Key { key: Key::ArrowUp | Key::ArrowDown, .. } => self.vertical_arrows,
            Event::Key { key: Key::Escape, .. } => self.escape,
            _ => true,
        }
    }
}

/// The form of the mouse's cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorIcon {
    #[default]
    Default,
    Text,
    Copy,
    Grab,
    Grabbing,
    ResizeHorizontal,
    ResizeEast,
    ResizeWest,
    ResizeVertical,
    ResizeNeSw,
    ResizeNwSe,
}

/// The picture for a window's title bar: red, green, blue, and how opaque.
pub struct IconData {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
