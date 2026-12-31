//! The app's windows, of SDL 3 (c/ui/window.h): egui still works out the picture.
//!
//! The windows are where they were at the last time, on a Wayland desktop as well, see c/ui/window.c.

use std::cell::RefCell;
use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{self, epaint, Event, ImeEvent, Key, Modifiers, OutputCommand, PointerButton, ViewportCommand, ViewportId, ViewportIdMap, ViewportInfo};
use parking_lot::Mutex;

use crate::Gui;

// ------------------------------------------------------------------ c/ui/window.h

#[repr(C)]
struct Win {
    _private: [u8; 0],
}

const MOVE: u32 = 0;
const LEAVE: u32 = 1;
const BUTTON: u32 = 2;
const WHEEL: u32 = 3;
const KEY: u32 = 4;
const TEXT: u32 = 5;
const COMPOSE: u32 = 6;
const FOCUS: u32 = 7;
const DROP_OVER: u32 = 8;
const DROP_FILE: u32 = 9;
const DROP_END: u32 = 10;
const CLOSE: u32 = 11;

#[repr(C)]
struct RawEvent {
    kind: u32,
    button: u32,
    modifiers: u32,
    pressed: bool,
    x: f32,
    y: f32,
    window: *mut Win,
    text: *const c_char,
    physical: *const c_char,
}

#[repr(C)]
struct Options {
    name: *const c_char,
    title: *const c_char,
    w: f32,
    h: f32,
    min_w: f32,
    min_h: f32,
    max_w: f32,
    max_h: f32,
    main: bool,
    plain: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Info {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    screen_w: i32,
    screen_h: i32,
    max_texture: i32,
    scale: f32,
    focused: bool,
    minimized: bool,
    maximized: bool,
    fullscreen: bool,
}

#[repr(C)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

// struct win_vertex is egui's, which is marked repr(C).
const _: () = assert!(size_of::<epaint::Vertex>() == 20 && std::mem::offset_of!(epaint::Vertex, uv) == 8 && std::mem::offset_of!(epaint::Vertex, color) == 16);

extern "C" {
    fn win_start(places: *const c_char) -> bool;
    fn win_stop();
    fn win_error() -> *const c_char;
    fn win_open(options: *const Options) -> *mut Win;
    fn win_close(w: *mut Win);
    fn win_get_info(w: *mut Win, info: *mut Info);
    fn win_set_title(w: *mut Win, title: *const c_char);
    fn win_set_icon(w: *mut Win, rgba: *const u8, width: i32, height: i32);
    fn win_set_size(w: *mut Win, width: f32, height: f32);
    fn win_set_min_size(w: *mut Win, width: f32, height: f32);
    fn win_set_max_size(w: *mut Win, width: f32, height: f32);
    fn win_set_fullscreen(w: *mut Win, on: bool);
    fn win_set_maximized(w: *mut Win, on: bool);
    fn win_set_minimized(w: *mut Win, on: bool);
    fn win_raise(w: *mut Win);
    fn win_hold_size(w: *mut Win, on: bool);
    fn win_next_event(event: *mut RawEvent, ms: i32) -> bool;
    fn win_wake();
    fn win_set_cursor(cursor: u32);
    fn win_set_typing(w: *mut Win, at: *const Area);
    fn win_copy_text(text: *const c_char) -> bool;
    fn win_paste_text() -> *mut c_char;
    fn win_free_text(text: *mut c_char);
    fn win_picture_new(id: u64, width: i32, height: i32, rgba: *const u8, smooth: bool) -> bool;
    fn win_picture_change(id: u64, part: *const Area, rgba: *const u8) -> bool;
    fn win_picture_free(id: u64);
    fn win_draw_begin(w: *mut Win) -> bool;
    fn win_draw_mesh(w: *mut Win, clip: *const Area, picture: u64, vertices: *const epaint::Vertex, vertex_count: usize, indices: *const u32, index_count: usize, scale: f32) -> bool;
    fn win_draw_read(w: *mut Win, rgba: *mut u8, width: i32, height: i32) -> bool;
    fn win_draw_end(w: *mut Win);
}

fn c_string(s: &str) -> CString {
    CString::new(s.replace('\0', " ")).unwrap()
}

// ------------------------------------------------------------------ for the rest of the app

/// The text of the clipboard; None if there is none. For the main thread.
pub fn paste() -> Option<String> {
    // SAFETY: SDL gives a text that ends with a zero, or NULL.
    unsafe {
        let p = win_paste_text();
        if p.is_null() {
            return None;
        }
        let text = CStr::from_ptr(p).to_string_lossy().replace("\r\n", "\n");
        win_free_text(p);
        Some(text).filter(|t| !t.is_empty())
    }
}

// ------------------------------------------------------------------ the windows

struct Window {
    win: *mut Win,
    viewport: ViewportId,
    /// Input for the next picture.
    raw: egui::RawInput,
    close: bool,
    /// The mouse is in it.
    mouse: bool,
    /// An input method is at work in a text field.
    composing: bool,
    /// Whoever asked for a picture of the window.
    shots: Vec<egui::UserData>,
    size_limits: [Option<egui::Vec2>; 2],
}

struct Shared {
    windows: Vec<Window>,
    /// Pictures that are not used any more, once all windows are drawn.
    freed: Vec<egui::TextureId>,
    start: Instant,
    cursor: Option<u32>,
}

impl Shared {
    fn index(&self, id: ViewportId) -> Option<usize> {
        self.windows.iter().position(|w| w.viewport == id)
    }

    fn open(&mut self, id: ViewportId, name: &str, b: &egui::ViewportBuilder, plain: bool) -> Result<usize, String> {
        let (name, title) = (c_string(name), c_string(b.title.as_deref().unwrap_or("recordbox")));
        let size = b.inner_size.unwrap_or(egui::vec2(800.0, 600.0));
        let (min, max) = (b.min_inner_size.unwrap_or(egui::Vec2::ZERO), b.max_inner_size.unwrap_or(egui::Vec2::ZERO));
        let main = id == ViewportId::ROOT;
        let options = Options { name: name.as_ptr(), title: title.as_ptr(), w: size.x, h: size.y, min_w: min.x, min_h: min.y, max_w: max.x, max_h: max.y, main, plain };
        // SAFETY: the texts live until the end of this function.
        let win = unsafe { win_open(&options) };
        if win.is_null() {
            return Err(error());
        }
        if let Some(icon) = crate::brand::app_icon(crate::desktop::dark()) {
            // SAFETY: there are width x height pixels.
            unsafe { win_set_icon(win, icon.rgba.as_ptr(), icon.width as i32, icon.height as i32) };
        }
        self.windows.push(Window { win, viewport: id, raw: Default::default(), close: false, mouse: false, composing: false, shots: vec![], size_limits: [b.min_inner_size, b.max_inner_size] });
        Ok(self.windows.len() - 1)
    }

    fn close(&mut self, i: usize) {
        // SAFETY: it is taken off the list, so it is not used again.
        unsafe { win_close(self.windows.remove(i).win) };
    }

    /// egui's input for window `i`: what came since its last picture, and how all windows are.
    fn input(&mut self, ctx: &egui::Context, i: usize) -> egui::RawInput {
        let zoom = ctx.zoom_factor();
        let viewports: ViewportIdMap<ViewportInfo> = self.windows.iter().map(|w| (w.viewport, w.info(zoom))).collect();
        let w = &mut self.windows[i];
        let info = info(w.win);
        let scale = info.scale * zoom;
        let modifiers = w.raw.modifiers;
        let mut raw = std::mem::take(&mut w.raw);
        w.raw.modifiers = modifiers;
        w.raw.hovered_files = raw.hovered_files.clone();
        raw.viewport_id = w.viewport;
        raw.viewports = viewports;
        raw.screen_rect = (info.w > 0 && info.h > 0).then(|| egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(info.w as f32, info.h as f32) / scale));
        raw.max_texture_side = Some(info.max_texture as usize);
        raw.time = Some(self.start.elapsed().as_secs_f64());
        raw.focused = info.focused;
        w.close = false;
        raw
    }

    /// Does what egui asks for besides the picture.
    fn output(&mut self, ctx: &egui::Context, i: usize, out: egui::PlatformOutput) {
        for c in out.commands {
            match c {
                // SAFETY: a text that ends with a zero.
                OutputCommand::CopyText(t) => unsafe {
                    win_copy_text(c_string(&t).as_ptr());
                },
                OutputCommand::OpenUrl(u) => {
                    let _ = std::process::Command::new("xdg-open").arg(&u.url).spawn();
                }
                OutputCommand::CopyImage(_) => {}
            }
        }
        let w = &mut self.windows[i];
        let info = info(w.win);
        let scale = info.scale * ctx.zoom_factor();
        // SAFETY: the window is on the list, so it is open.
        unsafe {
            match out.ime {
                Some(ime) => win_set_typing(w.win, &pixels(ime.rect, scale)),
                None => {
                    win_set_typing(w.win, null());
                    w.composing = false;
                }
            }
        }
        // (The window without the mouse has nothing to say about it.)
        if w.mouse {
            let cursor = cursor(out.cursor_icon);
            if self.cursor.replace(cursor) != Some(cursor) {
                // SAFETY: any number will do.
                unsafe { win_set_cursor(cursor) };
            }
        }
    }

    fn textures(&mut self, delta: egui::TexturesDelta) {
        for (id, d) in delta.set {
            let pixels: Vec<egui::Color32> = match &d.image {
                egui::ImageData::Color(c) => c.pixels.clone(),
                egui::ImageData::Font(f) => f.srgba_pixels(None).collect(),
            };
            let [w, h] = d.image.size();
            let smooth = d.options.magnification == egui::TextureFilter::Linear;
            // SAFETY: there are w x h pixels, of four bytes each.
            let ok = unsafe {
                match d.pos {
                    None => win_picture_new(number(id), w as i32, h as i32, pixels.as_ptr().cast(), smooth),
                    Some([x, y]) => win_picture_change(number(id), &Area { x: x as i32, y: y as i32, w: w as i32, h: h as i32 }, pixels.as_ptr().cast()),
                }
            };
            if !ok {
                eprintln!("recordbox: a picture of {w} x {h} could not be kept");
            }
        }
        self.freed.extend(delta.free);
    }

    fn draw(&mut self, ctx: &egui::Context, i: usize, shapes: &[epaint::ClippedShape], scale: f32) {
        let w = &mut self.windows[i];
        let info = info(w.win);
        // SAFETY: the window is open, and the lengths are those of the lists.
        unsafe {
            if !win_draw_begin(w.win) {
                return;
            }
            for s in shapes {
                draw_shape(w.win, &pixels(s.clip_rect, scale), &s.shape, scale);
            }
            for user_data in std::mem::take(&mut w.shots) {
                let mut image = egui::ColorImage::new([info.w as usize, info.h as usize], egui::Color32::BLACK);
                if win_draw_read(w.win, image.pixels.as_mut_ptr().cast(), info.w, info.h) {
                    w.raw.events.push(Event::Screenshot { viewport_id: w.viewport, user_data, image: Arc::new(image) });
                    ctx.request_repaint();
                }
            }
        }
    }

    fn show(&mut self, i: usize) {
        // SAFETY: the window is open.
        unsafe { win_draw_end(self.windows[i].win) };
    }

    /// Returns true if the window's closing was called off.
    fn commands(&mut self, i: usize, commands: Vec<ViewportCommand>) -> bool {
        let w = &mut self.windows[i];
        let mut stays = false;
        for c in commands {
            // SAFETY: the window is open.
            unsafe {
                match c {
                    ViewportCommand::Close => w.close = true,
                    ViewportCommand::CancelClose => stays = true,
                    ViewportCommand::Title(t) => win_set_title(w.win, c_string(&t).as_ptr()),
                    ViewportCommand::InnerSize(s) => win_set_size(w.win, s.x, s.y),
                    ViewportCommand::MinInnerSize(s) => win_set_min_size(w.win, s.x, s.y),
                    ViewportCommand::MaxInnerSize(s) => win_set_max_size(w.win, s.x, s.y),
                    ViewportCommand::Fullscreen(on) => win_set_fullscreen(w.win, on),
                    ViewportCommand::Maximized(on) => win_set_maximized(w.win, on),
                    ViewportCommand::Minimized(on) => win_set_minimized(w.win, on),
                    ViewportCommand::Focus => win_raise(w.win),
                    ViewportCommand::Screenshot(data) => w.shots.push(data),
                    // The app uses no others.
                    _ => {}
                }
            }
        }
        stays
    }

    /// One event of SDL.
    fn event(&mut self, ctx: &egui::Context, e: &RawEvent) {
        let Some(w) = self.windows.iter_mut().find(|w| w.win == e.window) else { return };
        let scale = info(w.win).scale * ctx.zoom_factor();
        let pos = egui::pos2(e.x, e.y) / scale;
        let ctrl = e.modifiers & 1 != 0;
        let modifiers = Modifiers { ctrl, command: ctrl, shift: e.modifiers & 2 != 0, alt: e.modifiers & 4 != 0, mac_cmd: false };
        // SAFETY: both are texts that end with a zero, until the next event.
        let (text, physical) = unsafe { (CStr::from_ptr(e.text).to_string_lossy(), CStr::from_ptr(e.physical).to_string_lossy()) };
        w.raw.modifiers = modifiers;
        let events = &mut w.raw.events;
        match e.kind {
            MOVE => {
                w.mouse = true;
                events.push(Event::PointerMoved(pos));
            }
            LEAVE => {
                w.mouse = false;
                events.push(Event::PointerGone);
            }
            BUTTON => {
                let button = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle, PointerButton::Extra1, PointerButton::Extra2][e.button.min(4) as usize];
                events.push(Event::PointerButton { pos, button, pressed: e.pressed, modifiers });
            }
            WHEEL => events.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(e.x, e.y), modifiers }),
            KEY => key(events, &text, &physical, e.pressed, modifiers),
            TEXT if w.composing => {
                w.composing = false;
                events.push(Event::Ime(ImeEvent::Commit(text.into())));
                events.push(Event::Ime(ImeEvent::Disabled));
            }
            TEXT => events.push(Event::Text(text.into())),
            COMPOSE => {
                if !text.is_empty() && !w.composing {
                    w.composing = true;
                    events.push(Event::Ime(ImeEvent::Enabled));
                }
                if w.composing {
                    events.push(Event::Ime(ImeEvent::Preedit(text.into())));
                }
            }
            FOCUS => events.push(Event::WindowFocused(e.pressed)),
            DROP_OVER => {
                events.push(Event::PointerMoved(pos));
                if w.raw.hovered_files.is_empty() {
                    w.raw.hovered_files.push(Default::default());
                }
            }
            DROP_FILE => {
                // The sampler and Groove Circuit look which slot it is for.
                events.push(Event::PointerMoved(pos));
                w.raw.dropped_files.push(egui::DroppedFile { path: Some(PathBuf::from(&*text)), ..Default::default() });
            }
            DROP_END => w.raw.hovered_files.clear(),
            CLOSE => w.close = true,
            _ => {}
        }
    }
}

impl Window {
    fn info(&self, zoom: f32) -> ViewportInfo {
        let i = info(self.win);
        let scale = i.scale * zoom;
        let rect = egui::Rect::from_min_size(egui::pos2(i.x as f32, i.y as f32) / scale, egui::vec2(i.w as f32, i.h as f32) / scale);
        ViewportInfo {
            parent: (self.viewport != ViewportId::ROOT).then_some(ViewportId::ROOT),
            events: if self.close { vec![egui::ViewportEvent::Close] } else { vec![] },
            native_pixels_per_point: Some(i.scale),
            monitor_size: (i.screen_w > 0).then(|| egui::vec2(i.screen_w as f32, i.screen_h as f32) / scale),
            inner_rect: Some(rect),
            minimized: Some(i.minimized),
            maximized: Some(i.maximized),
            fullscreen: Some(i.fullscreen),
            focused: Some(i.focused),
            ..Default::default()
        }
    }
}

fn info(win: *mut Win) -> Info {
    let mut i = Info::default();
    // SAFETY: only windows on the list come here, which are open.
    unsafe { win_get_info(win, &mut i) };
    i
}

fn error() -> String {
    // SAFETY: a text that ends with a zero.
    unsafe { CStr::from_ptr(win_error()).to_string_lossy().into_owned() }
}

fn number(id: egui::TextureId) -> u64 {
    match id {
        egui::TextureId::Managed(n) => n,
        egui::TextureId::User(n) => n | 1 << 63,
    }
}

/// A part of the window in whole pixels.
fn pixels(r: egui::Rect, scale: f32) -> Area {
    let at = |v: f32| (v * scale).round().clamp(-1.0e6, 1.0e6) as i32;
    let (x, y) = (at(r.min.x).max(0), at(r.min.y).max(0));
    Area { x, y, w: at(r.max.x) - x, h: at(r.max.y) - y }
}

fn cursor(icon: egui::CursorIcon) -> u32 {
    use egui::CursorIcon::*;
    match icon {
        None => 1,
        PointingHand => 2,
        Text | VerticalText => 3,
        Crosshair | Cell => 4,
        // (SDL has no hands that take hold of something.)
        Move | AllScroll | Grab | Grabbing => 5,
        Wait => 6,
        Progress => 7,
        NoDrop | NotAllowed => 8,
        ResizeHorizontal | ResizeEast | ResizeWest | ResizeColumn => 9,
        ResizeVertical | ResizeNorth | ResizeSouth | ResizeRow => 10,
        ResizeNeSw | ResizeNorthEast | ResizeSouthWest => 11,
        ResizeNwSe | ResizeNorthWest | ResizeSouthEast => 12,
        _ => 0,
    }
}

/// Ctrl with X, C and V are events of their own, and a key that gives no Latin character counts as the one
/// at its place.
fn key(events: &mut Vec<Event>, text: &str, physical: &str, pressed: bool, modifiers: Modifiers) {
    let physical_key = Key::from_name(physical);
    let Some(key) = Key::from_name(text).or(physical_key) else { return };
    if pressed {
        match key {
            _ if key == Key::Cut || (modifiers.command && key == Key::X) => return events.push(Event::Cut),
            _ if key == Key::Copy || (modifiers.command && key == Key::C) => return events.push(Event::Copy),
            _ if key == Key::Paste || (modifiers.command && key == Key::V) => return events.extend(paste().map(Event::Paste)),
            _ => {}
        }
    }
    // (egui finds out itself that a key repeats.)
    events.push(Event::Key { key, physical_key, pressed, repeat: false, modifiers });
}

/// The name that a window's place is kept under.
fn place_name(id: ViewportId) -> &'static str {
    if id == ViewportId::from_hash_of("recordbox_browser") {
        "browser"
    } else if id == ViewportId::from_hash_of("recordbox_preferences") {
        "preferences"
    } else {
        "other"
    }
}

// ------------------------------------------------------------------ shapes

/// Everything that shows is triangles already, made by the C library. What egui adds itself has no colour.
///
/// # Safety
/// The window is open, and being drawn.
unsafe fn draw_shape(w: *mut Win, clip: &Area, shape: &epaint::Shape, scale: f32) {
    match shape {
        epaint::Shape::Mesh(m) => {
            win_draw_mesh(w, clip, number(m.texture_id), m.vertices.as_ptr(), m.vertices.len(), m.indices.as_ptr(), m.indices.len(), scale);
        }
        epaint::Shape::Vec(all) => all.iter().for_each(|s| draw_shape(w, clip, s, scale)),
        s if s.visual_bounding_rect().is_positive() => {
            static TOLD: std::sync::Once = std::sync::Once::new();
            TOLD.call_once(|| eprintln!("recordbox: a shape that is not drawn: {s:?}"));
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ one picture

/// Works out and draws window `i`. `ui` runs without the shared state being held, as it may show more windows.
/// Returns what egui wants done with the windows.
fn picture(shared: &RefCell<Shared>, ctx: &egui::Context, i: usize, raw: egui::RawInput, ui: impl FnMut(&egui::Context)) -> ViewportIdMap<egui::ViewportOutput> {
    let viewport = raw.viewport_id;
    let out = ctx.run(raw, ui);
    let mut s = shared.borrow_mut();
    // (Closing a window may have moved this one on the list.)
    let i = s.index(viewport).unwrap_or(i);
    s.output(ctx, i, out.platform_output);
    s.textures(out.textures_delta);
    s.draw(ctx, i, &out.shapes, out.pixels_per_point);
    out.viewport_output
}

/// A window that egui shows from within the picture of the main one: Preferences, Split Screen.
fn child(shared: &RefCell<Shared>, ctx: &egui::Context, mut v: egui::ImmediateViewport) {
    let id = v.ids.this;
    let (i, raw) = {
        let mut s = shared.borrow_mut();
        let i = match s.index(id) {
            Some(i) => i,
            None => match s.open(id, place_name(id), &v.builder, false) {
                Ok(i) => i,
                Err(e) => return eprintln!("recordbox: no window: {e}"),
            },
        };
        let limits = [v.builder.min_inner_size, v.builder.max_inner_size];
        if s.windows[i].size_limits != limits {
            s.windows[i].size_limits = limits;
            let [min, max] = limits.map(|l| l.unwrap_or(egui::Vec2::ZERO));
            // SAFETY: the window is open.
            unsafe {
                win_set_min_size(s.windows[i].win, min.x, min.y);
                win_set_max_size(s.windows[i].win, max.x, max.y);
            }
        }
        (i, s.input(ctx, i))
    };
    picture(shared, ctx, i, raw, |c| (v.viewport_ui_cb)(c));
    let mut s = shared.borrow_mut();
    if let Some(i) = s.index(id) {
        s.show(i);
    }
}

/// Runs the app until its main window is closed. `plain`: for a picture by --screenshot.
pub fn run(plain: bool, app: impl FnOnce(&egui::Context) -> Gui) -> Result<(), String> {
    let places = (!plain).then(|| c_string(&crate::db::data_dir().join("windows.txt").to_string_lossy()));
    // SAFETY: a path that ends with a zero, or NULL.
    if !unsafe { win_start(places.as_ref().map_or(null(), |p| p.as_ptr())) } {
        return Err(error());
    }

    let shared = std::rc::Rc::new(RefCell::new(Shared { windows: vec![], freed: vec![], start: Instant::now(), cursor: None }));
    let builder = egui::ViewportBuilder::default().with_title("recordbox").with_inner_size(crate::WINDOW).with_min_inner_size(crate::WINDOW_MIN);
    shared.borrow_mut().open(ViewportId::ROOT, "main", &builder, plain)?;

    let ctx = egui::Context::default();
    ctx.set_embed_viewports(false);
    // When the next picture is due.
    let due: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(Some(Instant::now())));
    {
        let due = due.clone();
        ctx.set_request_repaint_callback(move |r| {
            // (A very long delay means never.)
            let Some(at) = Instant::now().checked_add(r.delay) else { return };
            let mut due = due.lock();
            if due.map_or(true, |d| at < d) {
                *due = Some(at);
                // SAFETY: for any thread.
                unsafe { win_wake() };
            }
        });
        let shared = shared.clone();
        egui::Context::set_immediate_viewport_renderer(move |ctx, v| child(&shared, ctx, v));
    }
    let mut gui = app(&ctx);
    let mut cpu = None;

    loop {
        // What has come, waiting for the next picture if there is nothing.
        let mut wait = due.lock().map_or(Duration::MAX, |d| d.saturating_duration_since(Instant::now()));
        let mut changed = false;
        loop {
            let mut e = std::mem::MaybeUninit::<RawEvent>::uninit();
            let ms = if wait == Duration::MAX { -1 } else { wait.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32 };
            // SAFETY: the event is there when this returns true.
            let got = unsafe { win_next_event(e.as_mut_ptr(), ms) };
            if !got {
                break;
            }
            shared.borrow_mut().event(&ctx, unsafe { e.assume_init_ref() });
            changed = true;
            wait = Duration::ZERO;
        }
        if !changed && due.lock().map_or(true, |d| d > Instant::now()) {
            continue;
        }

        *due.lock() = None;
        let t = Instant::now();
        let mut raw = shared.borrow_mut().input(&ctx, 0);
        let closing = raw.viewports[&ViewportId::ROOT].close_requested();
        gui.raw_input(&ctx, &mut raw);
        let outputs = picture(&shared, &ctx, 0, raw, |c| gui.update(c, cpu));
        cpu = Some(t.elapsed().as_secs_f32());

        let mut s = shared.borrow_mut();
        // Split Screen makes the main window smaller for as long as it lasts.
        // SAFETY: the main window is open.
        unsafe { win_hold_size(s.windows[0].win, gui.app.split.open) };
        let mut stays = false;
        for (id, out) in &outputs {
            if let Some(i) = s.index(*id) {
                let off = s.commands(i, out.commands.clone());
                stays |= off && i == 0;
                if s.windows[i].close || !s.windows[i].shots.is_empty() {
                    ctx.request_repaint();
                }
            }
        }
        while let Some(i) = s.windows.iter().position(|w| !outputs.contains_key(&w.viewport)) {
            s.close(i);
        }
        let minimized = info(s.windows[0].win).minimized;
        s.show(0);
        for id in std::mem::take(&mut s.freed) {
            // SAFETY: any number will do.
            unsafe { win_picture_free(number(id)) };
        }
        drop(s);
        if closing && !stays {
            break;
        }
        // Nothing waits for the screen then.
        if minimized {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    gui.on_exit();
    shared.borrow_mut().windows.clear();
    // SAFETY: closes the windows, none of which is used after this.
    unsafe { win_stop() };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waking the app must not keep events waiting: with a playing track they came later and later.
    #[test]
    fn wakes_hold_up_no_events() {
        std::env::set_var("SDL_VIDEO_DRIVER", "dummy");
        // SAFETY: SDL and its window are used by this test alone, on this thread.
        unsafe {
            assert!(win_start(null()), "{}", error());
            let next = |ms| {
                let mut e = std::mem::MaybeUninit::<RawEvent>::uninit();
                win_next_event(e.as_mut_ptr(), ms)
            };
            for _ in 0..5 {
                win_wake();
            }
            let name = c_string("test");
            let w = win_open(&Options { name: name.as_ptr(), title: name.as_ptr(), w: 100.0, h: 100.0, min_w: 0.0, min_h: 0.0, max_w: 0.0, max_h: 0.0, main: true, plain: true });
            assert!(!w.is_null(), "{}", error());
            // The events of the new window come after the wakes.
            assert!(next(0));
            while next(0) {}
            // A wake ends the waiting, once.
            for _ in 0..5 {
                win_wake();
            }
            let t = Instant::now();
            assert!(!next(10_000) && t.elapsed() < Duration::from_secs(5));
            let t = Instant::now();
            assert!(!next(100) && t.elapsed() >= Duration::from_millis(90));
            win_wake();
            let t = Instant::now();
            assert!(!next(10_000) && t.elapsed() < Duration::from_secs(5));
            win_stop();
        }
    }
}
