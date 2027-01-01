//! The types for everything that is drawn or that comes in: places and sizes, colours, names of controls, keys, events.
//! Nothing else in the program names where they are from.

#[cfg(test)]
mod both;
mod events;
mod keys;
mod places;

pub use egui::ecolor::tint_color_towards;
pub use egui::emath::{GuiRounding, Numeric, Rangef};
pub use egui::epaint::Vertex;
pub use egui::{pos2, vec2, Align, Align2, Color32, ColorImage, CornerRadius, Margin, Mesh, Pos2, Rect, Rgba, Stroke, TextureId, Vec2};
pub use events::*;
pub use keys::*;
pub use places::*;
