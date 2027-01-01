//! The types for everything that is drawn or that comes in: places and sizes, colours, names of controls, keys, events.
//! Nothing else in the program names where they are from.

pub use egui::ecolor::tint_color_towards;
pub use egui::emath::{GuiRounding, Numeric, Rangef};
pub use egui::epaint::Vertex;
pub use egui::{
    pos2, vec2, AboveOrBelow, Align, Align2, Color32, ColorImage, CornerRadius, CursorIcon, Direction, DroppedFile, Event, EventFilter, FontFamily, FontId,
    IconData, Id, IdMap, ImeEvent, Key, LayerId, Layout, Margin, Mesh, Modifiers, MouseWheelUnit, Order, PointerButton, Pos2, RawInput, Rect, Rgba, Sense,
    Stroke, TextWrapMode, TextureId, UiBuilder, UiKind, UiStackInfo, UserData, Vec2, ViewportEvent, ViewportId, ViewportIdMap, ViewportInfo,
};
