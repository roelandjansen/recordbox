//! What draws: everything is triangles, which go to a layer of a window, inside of a part of it. The C library keeps them in
//! their order until the picture is done (c/ui/scene.h), and then src/windows.rs shows them.
//!
//! In the tests all of it goes to egui as well, so that it can be compared with drawings of egui.

use crate::c_controls::{area, Area};
use crate::c_layers::RawLayer;
use crate::keep::Keep as _;
use crate::gui::{Color32, Id, LayerId, Mesh, Rect, TextureId, ViewportId};
use crate::context::Context;
use crate::gui::Vertex;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

/// See struct scene_shape.
#[repr(C)]
pub struct Shape {
    pub clip: Area,
    pub picture: u64,
    pub vertices: *const Vertex,
    pub vertex_count: usize,
    pub indices: *const u32,
    pub index_count: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    toward: Color32,
    opacity: f32,
}

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

extern "C" {
    fn scene_new() -> *mut Raw;
    fn scene_free(s: *mut Raw);
    fn scene_clear(s: *mut Raw);
    fn scene_add(s: *mut Raw, layer: RawLayer, shape: *const Shape, look: Look) -> usize;
    fn scene_set(s: *mut Raw, layer: RawLayer, n: usize, shape: *const Shape, look: Look);
    fn scene_show(s: *const Raw, order: *const RawLayer, count: usize, show: extern "C" fn(*mut c_void, *const Shape), to: *mut c_void);
}

// SAFETY, for all calls of C here: the scene was made by scene_new, and what it is given lives until they return.

/// What one window shows.
struct Scene(*mut Raw);

// SAFETY: C keeps nothing outside of it, and only one thread at a time has it.
unsafe impl Send for Scene {}

impl Drop for Scene {
    fn drop(&mut self) {
        unsafe { scene_free(self.0) }
    }
}

type Scenes = HashMap<ViewportId, Arc<Mutex<Scene>>>;

fn scene(ctx: &Context, window: ViewportId) -> Arc<Mutex<Scene>> {
    let id = Id::new("painter");
    let (scene, first) = ctx.kept(|k| {
        let first = k.get::<()>(id).is_none();
        k.set(id, ());
        let scene = k.get_or(id, Scenes::default).entry(window).or_insert_with(|| {
            let raw = unsafe { scene_new() };
            assert!(!raw.is_null(), "no memory");
            Arc::new(Mutex::new(Scene(raw)))
        });
        (scene.clone(), first)
    });
    if first {
        ctx.at_begin(|ctx| unsafe { scene_clear(self::scene(ctx, ctx.viewport_id()).lock().unwrap().0) });
    }
    scene
}

/// 0 is for triangles without a picture.
fn number(id: TextureId) -> u64 {
    match id {
        TextureId::Managed(_) => 0,
        TextureId::User(n) => n,
    }
}

/// Gives all that a window shows, from back to front.
pub fn show(ctx: &Context, window: ViewportId, mut each: impl FnMut(&Shape)) {
    extern "C" fn one(to: *mut c_void, shape: *const Shape) {
        // SAFETY: it is the one of below, and the shape is there until this returns.
        unsafe { (*to.cast::<&mut dyn FnMut(&Shape)>())(&*shape) }
    }
    let order: Vec<RawLayer> = crate::c_layers::all_in(ctx, window).into_iter().map(crate::c_layers::raw).collect();
    let (scene, mut each) = (scene(ctx, window), &mut each as &mut dyn FnMut(&Shape));
    let scene = scene.lock().unwrap();
    unsafe { scene_show(scene.0, order.as_ptr(), order.len(), one, std::ptr::from_mut(&mut each).cast()) };
}

/// A place in a layer for something that is drawn later, behind what comes after it.
#[derive(Clone, Copy)]
pub struct Place {
    n: usize,
    #[cfg(test)]
    egui: egui::layers::ShapeIdx,
}

#[derive(Clone)]
pub struct Painter {
    ctx: Context,
    scene: Arc<Mutex<Scene>>,
    layer: LayerId,
    clip: Rect,
    look: Look,
    #[cfg(test)]
    egui: egui::Painter,
}

const PLAIN: Look = Look { toward: Color32::TRANSPARENT, opacity: 1.0 };

impl Painter {
    pub fn new(ctx: Context, layer: LayerId, clip: Rect) -> Painter {
        Painter {
            scene: scene(&ctx, ctx.viewport_id()),
            #[cfg(test)]
            egui: egui::Painter::new((*ctx).clone(), layer.into(), clip),
            ctx,
            layer,
            clip,
            look: PLAIN,
        }
    }

    /// In a layer of its own, anywhere in the window.
    pub fn on(ctx: &Context, layer: LayerId) -> Painter {
        Painter::new(ctx.clone(), layer, crate::input::Seen::screen(ctx))
    }

    pub fn ctx(&self) -> &Context {
        &self.ctx
    }

    pub fn layer_id(&self) -> LayerId {
        self.layer
    }

    pub fn set_layer_id(&mut self, layer: LayerId) {
        self.layer = layer;
        #[cfg(test)]
        self.egui.set_layer_id(layer.into());
    }

    /// Nothing that it draws shows outside of this.
    pub fn clip_rect(&self) -> Rect {
        self.clip
    }

    pub fn set_clip_rect(&mut self, r: Rect) {
        self.clip = r;
        #[cfg(test)]
        self.egui.set_clip_rect(r);
    }

    /// One that draws only in there.
    pub fn with_clip_rect(&self, r: Rect) -> Painter {
        let mut p = self.clone();
        p.set_clip_rect(r.intersect(self.clip));
        p
    }

    /// From now on all colours are half this one, as of something that cannot be used.
    pub fn pale(&mut self, toward: Color32) {
        self.look.toward = toward;
        #[cfg(test)]
        self.egui.set_fade_to_color(Some(toward));
    }

    pub fn multiply_opacity(&mut self, by: f32) {
        if by.is_finite() {
            self.look.opacity *= by.clamp(0.0, 1.0);
        }
        #[cfg(test)]
        self.egui.multiply_opacity(by);
    }

    /// From now on it draws nothing.
    pub fn set_invisible(&mut self) {
        self.look.opacity = 0.0;
        #[cfg(test)]
        self.egui.set_invisible();
    }

    pub fn is_visible(&self) -> bool {
        self.look.opacity > 0.0
    }

    fn shape(&self, m: &Mesh) -> Shape {
        Shape {
            clip: area(self.clip),
            picture: number(m.texture_id),
            vertices: m.vertices.as_ptr(),
            vertex_count: m.vertices.len(),
            indices: m.indices.as_ptr(),
            index_count: m.indices.len(),
        }
    }

    /// Draws these triangles.
    pub fn mesh(&self, m: Mesh) {
        if m.is_empty() {
            return;
        }
        unsafe { scene_add(self.scene.lock().unwrap().0, crate::c_layers::raw(self.layer), &self.shape(&m), self.look) };
        #[cfg(test)]
        self.egui.add(egui::Shape::mesh(m));
    }

    /// Keeps a place for something that is drawn later.
    pub fn place(&self) -> Place {
        Place {
            n: unsafe { scene_add(self.scene.lock().unwrap().0, crate::c_layers::raw(self.layer), &self.shape(&Mesh::default()), self.look) },
            #[cfg(test)]
            egui: self.egui.add(egui::Shape::Noop),
        }
    }

    pub fn mesh_at(&self, place: Place, m: Mesh) {
        unsafe { scene_set(self.scene.lock().unwrap().0, crate::c_layers::raw(self.layer), place.n, &self.shape(&m), self.look) };
        #[cfg(test)]
        self.egui.set(place.egui, egui::Shape::mesh(m));
    }
}

/// So that the drawings of before, which are of egui, can be made where the new ones are.
#[cfg(test)]
impl std::ops::Deref for Painter {
    type Target = egui::Painter;

    fn deref(&self) -> &egui::Painter {
        &self.egui
    }
}

#[cfg(test)]
impl Painter {
    /// One that draws where one of egui does.
    pub fn of(p: &egui::Painter) -> Painter {
        Painter { egui: p.clone(), ..Painter::new(Context::of(p.ctx()), p.layer_id().into(), p.clip_rect()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};
    use crate::gui::{Order};
    use crate::gui::{RawInput};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    type Seen = (Rect, u64, Vec<Vertex>, Vec<u32>);

    fn mesh(rng: &mut StdRng) -> Mesh {
        let mut m = Mesh::with_texture(if rng.gen() { TextureId::default() } else { TextureId::User(rng.gen_range(1..5)) });
        for _ in 0..rng.gen_range(0..3) {
            let c = Color32::from_rgba_premultiplied(rng.gen(), rng.gen(), rng.gen(), if rng.gen() { 255 } else { rng.gen() });
            m.add_rect_with_uv(Rect::from_min_size(pos2(rng.gen_range(0..90) as f32, 3.0), vec2(5.0, 6.0)), [egui::epaint::WHITE_UV, egui::epaint::WHITE_UV].into(), c);
        }
        m
    }

    fn fill(p: &Painter, rng: &mut StdRng, depth: u32) {
        let mut p = p.clone();
        let place = p.place();
        for _ in 0..rng.gen_range(1..6) {
            match rng.gen_range(0..8) {
                0..=3 => p.mesh(mesh(rng)),
                // (One of egui that is invisible would show again.)
                4 if p.is_visible() => p.pale(Color32::from_rgb(rng.gen(), rng.gen(), rng.gen())),
                5 => p.multiply_opacity(rng.gen_range(1..100) as f32 / 100.0),
                6 if depth < 3 => fill(&p.with_clip_rect(Rect::from_min_size(pos2(rng.gen_range(0..50) as f32, 1.0), vec2(40.0, 30.0))), rng, depth + 1),
                7 if depth == 2 => p.set_invisible(),
                _ => {}
            }
        }
        if rng.gen() {
            p.mesh_at(place, mesh(rng));
        }
    }

    /// The same triangles in the same colours and order as from egui; layers that come and go, and change places.
    #[test]
    fn same_as_egui() {
        let mut count = 0;
        for seed in 0..300 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let ctx = Context::default();
            crate::c_layers::install(&ctx);
            for _ in 0..4 {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 80.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    fill(&Painter::on(ctx, LayerId::background()), rng, 0);
                    for _ in 0..rng.gen_range(0..4) {
                        let n = rng.gen_range(0..5u32);
                        let order = if n < 3 { Order::Middle } else { Order::Foreground };
                        crate::c_layers::Layer::new(Id::new(n), order).show(ctx, |ui| {
                            fill(ui.painter(), rng, 0);
                            ui.allocate_space(vec2(10.0, 10.0));
                        });
                    }
                    fill(&Painter::on(ctx, LayerId::new(Order::Tooltip, Id::new("free"))), rng, 0);
                });
                let of_egui: Vec<Seen> = out.shapes.iter().filter_map(|s| match &s.shape {
                    egui::Shape::Mesh(m) if !m.is_empty() => Some((s.clip_rect, number(m.texture_id), m.vertices.clone(), m.indices.clone())),
                    _ => None,
                }).collect();
                let mut own: Vec<Seen> = vec![];
                // SAFETY: the lists have these lengths.
                show(&ctx, ViewportId::ROOT, |s| unsafe {
                    let (v, i) = (std::slice::from_raw_parts(s.vertices, s.vertex_count), std::slice::from_raw_parts(s.indices, s.index_count));
                    own.push((crate::c_panel::rect(s.clip), s.picture, v.to_vec(), i.to_vec()));
                });
                assert_eq!(own, of_egui, "{seed}");
                count += own.len();
            }
        }
        assert!(count > 5000, "{count}");
    }
}
