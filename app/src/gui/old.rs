//! The painter of egui for the tests, in which the drawings of before are made; it takes our types.

use super::{Color32, Mesh, Pos2, Rect, Stroke, TextureId, Vec2};
use egui::{CornerRadius, StrokeKind};

#[derive(Clone)]
pub struct Painter(pub egui::Painter);

impl Painter {
    pub fn add(&self, s: impl Into<egui::Shape>) -> egui::layers::ShapeIdx {
        self.0.add(s)
    }

    pub fn clip_rect(&self) -> Rect {
        self.0.clip_rect().into()
    }

    pub fn set_clip_rect(&mut self, r: impl Into<egui::Rect>) {
        self.0.set_clip_rect(r.into());
    }

    pub fn with_clip_rect(&self, r: impl Into<egui::Rect>) -> Painter {
        Painter(self.0.with_clip_rect(r.into()))
    }

    pub fn rect_filled(&self, r: impl Into<egui::Rect>, round: impl Into<CornerRadius>, color: impl Into<Color32>) {
        self.0.rect_filled(r.into(), round, color.into());
    }

    pub fn rect_stroke(&self, r: impl Into<egui::Rect>, round: impl Into<CornerRadius>, line: impl Into<Stroke>, kind: StrokeKind) {
        self.0.rect_stroke(r.into(), round, line.into(), kind);
    }

    pub fn rect(&self, r: impl Into<egui::Rect>, round: impl Into<CornerRadius>, color: impl Into<Color32>, line: impl Into<Stroke>, kind: StrokeKind) {
        self.0.rect(r.into(), round, color.into(), line.into(), kind);
    }

    pub fn line_segment(&self, points: [Pos2; 2], line: impl Into<Stroke>) {
        self.0.line_segment(points.map(Into::into), line.into());
    }

    pub fn line(&self, points: Vec<Pos2>, line: impl Into<Stroke>) {
        self.add(Shape::line(points, line));
    }

    pub fn circle_filled(&self, at: impl Into<egui::Pos2>, radius: f32, color: impl Into<Color32>) {
        self.0.circle_filled(at.into(), radius, color.into());
    }

    pub fn circle_stroke(&self, at: impl Into<egui::Pos2>, radius: f32, line: impl Into<Stroke>) {
        self.0.circle_stroke(at.into(), radius, line.into());
    }

    pub fn circle(&self, at: impl Into<egui::Pos2>, radius: f32, color: impl Into<Color32>, line: impl Into<Stroke>) {
        self.0.circle(at.into(), radius, color.into(), line.into());
    }

    pub fn image(&self, id: TextureId, r: Rect, uv: Rect, color: Color32) {
        self.0.image(id.into(), r.into(), uv.into(), color.into());
    }

    pub fn arrow(&self, from: Pos2, way: Vec2, line: impl Into<Stroke>) {
        self.0.arrow(from.into(), way.into(), line.into());
    }
}

impl std::ops::Deref for Painter {
    type Target = egui::Painter;

    fn deref(&self) -> &egui::Painter {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct Shape(pub egui::Shape);

impl From<Shape> for egui::Shape {
    fn from(s: Shape) -> egui::Shape {
        s.0
    }
}

fn places(points: Vec<Pos2>) -> Vec<egui::Pos2> {
    points.into_iter().map(Into::into).collect()
}

impl Shape {
    pub fn line(points: Vec<Pos2>, line: impl Into<Stroke>) -> Shape {
        Shape(egui::Shape::line(places(points), egui::Stroke::from(line.into())))
    }

    pub fn closed_line(points: Vec<Pos2>, line: impl Into<Stroke>) -> Shape {
        Shape(egui::Shape::closed_line(places(points), egui::Stroke::from(line.into())))
    }

    pub fn convex_polygon(points: Vec<Pos2>, color: impl Into<Color32>, line: impl Into<Stroke>) -> Shape {
        Shape(egui::Shape::convex_polygon(places(points), color.into(), egui::Stroke::from(line.into())))
    }

    pub fn ellipse_filled(at: Pos2, radius: Vec2, color: impl Into<Color32>) -> Shape {
        Shape(egui::Shape::ellipse_filled(at.into(), radius.into(), color.into()))
    }

    pub fn mesh(m: Mesh) -> Shape {
        Shape(egui::Shape::mesh(egui::Mesh::from(m)))
    }
}

impl std::ops::DerefMut for Painter {
    fn deref_mut(&mut self) -> &mut egui::Painter {
        &mut self.0
    }
}
