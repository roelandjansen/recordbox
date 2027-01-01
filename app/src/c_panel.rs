//! Parts of the window that are wholly in C (c/ui/panel.h). egui only tells what the mouse does, and draws the triangles
//! with the rest.

use crate::input::Seen as _;
use crate::c_controls::{area, Area, Point, RawMesh};
use crate::c_react;
use crate::c_text::RawText;
use crate::c_tip::Tips;
use crate::gui::{Vertex, pos2, Color32, Id, Rect, Sense, TextureId};
use crate::response::Response;
use crate::ui::Ui;
use std::ffi::c_void;

const PARTS: usize = 192;
const LETTERS: u32 = 1;
const OWN: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct Part {
    picture: u32,
    start: u32,
    cut: bool,
    inside: Area,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Use {
    hovered: bool,
    held: bool,
    pressed: bool,
    clicked: bool,
    menu: bool,
    double_clicked: bool,
    dragged: bool,
    let_go: bool,
    fine: bool,
    with_key: bool,
    has_at: bool,
    at: Point,
    moved: Point,
    hover: f32,
    press: f32,
    active: f32,
}

#[repr(C)]
struct RawHost {
    data: *mut c_void,
    react: extern "C" fn(*mut c_void, u32, Area, u32) -> Use,
    tip: extern "C" fn(*mut c_void, u32, *const u8, usize),
    ease: extern "C" fn(*mut c_void, u32, u32, bool) -> f32,
    mouse_in: extern "C" fn(*mut c_void, Area) -> bool,
    wrote: Option<extern "C" fn(*mut c_void, Area, Color32, *const u8, usize)>,
    glide: extern "C" fn(*mut c_void, u32, f32, f32) -> f32,
    slide: extern "C" fn(*mut c_void, u32, Area, f32, f32, bool, *mut f32) -> bool,
}

/// struct panel.
#[repr(C)]
pub(crate) struct RawPanel {
    text: *mut RawText,
    scale: f32,
    light: bool,
    families: [i32; 4],
    host: RawHost,
    wheel: Point,
    mesh: RawMesh,
    parts: [Part; PARTS],
    part_count: u32,
    cut: bool,
    inside: Area,
}

/// The pictures that a panel shows, which C knows by number.
#[derive(Default)]
pub(crate) struct Pictures(Vec<TextureId>);

impl Pictures {
    /// 0 stands for one that is not there.
    pub fn add(&mut self, picture: Option<TextureId>) -> u32 {
        picture.map_or(0, |p| {
            self.0.push(p);
            OWN + self.0.len() as u32 - 1
        })
    }
}

/// What C asks for while it draws.
struct Host<'a> {
    ui: &'a Ui,
    /// The controls get theirs from it.
    id: Id,
    controls: Vec<(u32, Response)>,
    /// Shown afterwards, as their texts need the letters, which C has until then.
    tips: Vec<(u32, String)>,
}

/// SAFETY: `data` is the Host of `show`, which nothing else uses until C returns.
unsafe fn host<'a>(data: *mut c_void) -> &'a mut Host<'a> {
    unsafe { &mut *data.cast() }
}

/// SAFETY: `s` has `length` bytes.
unsafe fn string(s: *const u8, length: usize) -> String {
    if length == 0 { String::new() } else { String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(s, length) }).into_owned() }
}

pub(crate) fn rect(a: Area) -> Rect {
    Rect::from_min_max(pos2(a.x0, a.y0), pos2(a.x1, a.y1))
}

extern "C" fn react(data: *mut c_void, id: u32, a: Area, senses: u32) -> Use {
    let h = unsafe { host(data) };
    let sense = match senses {
        0 => Sense::hover(),
        1 => Sense::click(),
        2 => Sense::drag(),
        _ => Sense::click_and_drag(),
    };
    let r = c_react::at(h.ui, rect(a), h.id.with(id), sense);
    let (at, moved) = (r.interact_pointer_pos(), r.drag_delta());
    let ease = sense.interactive();
    let used = Use {
        hovered: r.hovered(),
        held: r.is_pointer_button_down_on(),
        pressed: ease && crate::ui_player::press_fired(h.ui, &r),
        clicked: r.clicked(),
        menu: r.secondary_clicked(),
        double_clicked: r.double_clicked(),
        dragged: r.dragged(),
        let_go: r.drag_stopped(),
        fine: crate::motion::extras() && h.ui.seen(|i| i.modifiers.shift),
        with_key: h.ui.seen(|i| i.modifiers.any()),
        has_at: at.is_some(),
        at: at.map_or(Point { x: 0.0, y: 0.0 }, |p| Point { x: p.x, y: p.y }),
        moved: Point { x: moved.x, y: moved.y },
        // (Also asked for when it cannot be used, or it would show how it was before that once it can be again.)
        hover: if sense.senses_drag() { crate::ui_feel::hot(&r) } else { crate::ui_feel::hover_if(&r, ease) },
        press: crate::ui_feel::press_if(&r, ease),
        active: if ease { crate::ui_feel::active(&r) } else { 0.0 },
    };
    h.controls.push((id, r));
    used
}

extern "C" fn tip(data: *mut c_void, id: u32, s: *const u8, length: usize) {
    unsafe { host(data).tips.push((id, string(s, length))) };
}

extern "C" fn ease(data: *mut c_void, id: u32, how: u32, on: bool) -> f32 {
    let id = unsafe { host(data) }.id.with(id);
    match how {
        0 => crate::ui_feel::hover_amt(id, on),
        1 => crate::ui_feel::near_amt(id, on),
        2 => crate::ui_feel::state_amt(id, on),
        _ => crate::ui_feel::sel_amt(id, on),
    }
}

extern "C" fn mouse_in(data: *mut c_void, a: Area) -> bool {
    mouse_near(unsafe { host(data) }.ui, rect(a))
}

/// Whether the mouse is there and nothing else covers it, except a tip: what shows while the mouse is near stays then.
pub(crate) fn mouse_near(ui: &Ui, r: Rect) -> bool {
    let Some(at) = ui.seen(|i| i.pointer.interact_pos()) else { return false };
    let top = crate::c_layers::under(ui.ctx(), at);
    r.intersect(ui.clip_rect()).contains(at) && top.is_some_and(|top| top == ui.layer_id() || top.order == crate::gui::Order::Tooltip)
}

extern "C" fn glide(data: *mut c_void, id: u32, value: f32, far: f32) -> f32 {
    crate::ui_feel::glide(unsafe { host(data) }.id.with(id), value, far)
}

/// For a fader that `react` was called for. SAFETY: `value` is one of C, which waits.
extern "C" fn slide(data: *mut c_void, id: u32, a: Area, from: f32, to: f32, across: bool, value: *mut f32) -> bool {
    let h = unsafe { host(data) };
    let Some(r) = h.controls.iter().rev().find(|c| c.0 == id).map(|c| &c.1) else { return false };
    // (This also covers a quick click or drag whose events are all in one picture.)
    let Some(at) = crate::ui_kit::slider_pos(h.ui, r, rect(a)) else { return false };
    let at = if across { at.x } else { at.y };
    let along = if to < from { -at } else { at };
    let value = unsafe { &mut *value };
    *value = crate::ui_feel::fader_fine(h.ui, r, *value, (to - from).abs(), along).unwrap_or(((at - from) / (to - from)).clamp(0.0, 1.0));
    true
}

extern "C" fn wrote(data: *mut c_void, a: Area, color: Color32, s: *const u8, length: usize) {
    unsafe { crate::contrast::note(host(data).ui.painter(), rect(a), color, &string(s, length)) };
}

/// The controls that a panel had, by the numbers that it gave them.
pub(crate) struct Controls(Vec<(u32, Response)>);

impl Controls {
    pub fn get(&self, id: u32) -> Option<&Response> {
        self.0.iter().find(|c| c.0 == id).map(|c| &c.1)
    }
}

/// Shows a panel that fills `ui`; `draw` calls the function of C that draws it.
pub(crate) fn show<R>(ui: &Ui, pictures: &Pictures, draw: impl FnOnce(*mut RawPanel, Area) -> R) -> (R, Controls) {
    show_in(ui, ui.id(), ui.max_rect(), pictures, draw)
}

/// The same in a part of `ui`. `id`: of the panel; its controls have it with their numbers.
pub(crate) fn show_in<R>(ui: &Ui, id: Id, place: Rect, pictures: &Pictures, draw: impl FnOnce(*mut RawPanel, Area) -> R) -> (R, Controls) {
    let ctx = ui.ctx();
    let nowhere = Area { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 };
    let wheel = ui.seen(|i| i.smooth_scroll_delta);
    let mut h = Host { ui, id, controls: vec![], tips: vec![] };
    let (meshes, r) = crate::c_text::panel_with(ctx, |text, families, letters| {
        let mut p = RawPanel {
            text,
            scale: ctx.pixels_per_point(),
            light: crate::theme::is_light(),
            families,
            host: RawHost { data: (&raw mut h).cast(), react, tip, ease, mouse_in, wrote: crate::contrast::wanted().then_some(wrote), glide, slide },
            wheel: Point { x: wheel.x, y: wheel.y },
            mesh: RawMesh::default(),
            parts: [Part { picture: 0, start: 0, cut: false, inside: nowhere }; PARTS],
            part_count: 0,
            cut: false,
            inside: nowhere,
        };
        let r = draw(&mut p, area(place));
        let mut meshes = vec![];
        // SAFETY: C made the lists, of these lengths.
        let (vertices, indices) = unsafe { p.mesh.lists() };
        let parts = &p.parts[..p.part_count as usize];
        for (n, part) in parts.iter().enumerate() {
            let end = parts.get(n + 1).map_or(indices.len(), |next| next.start as usize);
            let texture = match part.picture {
                0 => TextureId::default(),
                LETTERS => letters(),
                own => pictures.0[(own - OWN) as usize],
            };
            let inside = part.cut.then(|| rect(part.inside));
            meshes.extend(mesh(vertices, indices.get(part.start as usize..end).unwrap_or(&[]), texture).map(|m| (m, inside)));
        }
        // SAFETY: nothing uses the lists from here on.
        unsafe { p.mesh.free() };
        (meshes, r)
    });
    for (m, inside) in meshes {
        let p = ui.painter();
        let clip = inside.map_or(p.clip_rect(), |r| r.intersect(p.clip_rect()));
        p.with_clip_rect(clip).mesh(m);
    }
    let controls = Controls(h.controls);
    for (id, text) in h.tips {
        if let Some(r) = controls.get(id) {
            r.clone().tip(text);
        }
    }
    (r, controls)
}

/// These triangles only, with their own list of vertices.
fn mesh(vertices: &[Vertex], indices: &[u32], texture: TextureId) -> Option<crate::gui::Mesh> {
    let (first, last) = (*indices.iter().min()?, *indices.iter().max()?);
    Some(crate::gui::Mesh { indices: indices.iter().map(|i| i - first).collect(), vertices: vertices[first as usize..=last as usize].to_vec(), texture_id: texture })
}
