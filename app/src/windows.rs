//! The app's windows, of SDL 3 (c/ui/window.h).
//!
//! The windows are where they were at the last time, on a Wayland desktop as well, see c/ui/window.c.

use crate::context::Context;
use crate::output::Command;
use crate::wake::Again as _;
use std::cell::RefCell;
use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::ptr::null;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::gui::{Vertex, Event, ImeEvent, Key, Modifiers, PointerButton, ViewportId, ViewportIdMap, ViewportInfo};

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

// struct win_vertex is that of epaint, which is marked repr(C).
const _: () = assert!(size_of::<Vertex>() == 20 && std::mem::offset_of!(Vertex, uv) == 8 && std::mem::offset_of!(Vertex, color) == 16);

extern "C" {
    fn win_start(places: *const c_char) -> bool;
    fn win_stop();
    fn win_error() -> *const c_char;
    fn win_open(options: *const Options) -> *mut Win;
    fn win_close(w: *mut Win);
    fn win_get_info(w: *mut Win, info: *mut Info);
    fn win_set_icon(w: *mut Win, rgba: *const u8, width: i32, height: i32);
    fn win_set_size(w: *mut Win, width: f32, height: f32);
    fn win_set_min_size(w: *mut Win, width: f32, height: f32);
    fn win_set_max_size(w: *mut Win, width: f32, height: f32);
    fn win_set_fullscreen(w: *mut Win, on: bool);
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
    fn win_draw_mesh(w: *mut Win, clip: *const Area, picture: u64, vertices: *const Vertex, vertex_count: usize, indices: *const u32, index_count: usize, scale: f32) -> bool;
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

/// How a window begins, and how small and large it can be made.
pub struct About {
    pub title: &'static str,
    pub size: crate::gui::Vec2,
    pub min: crate::gui::Vec2,
    pub max: Option<crate::gui::Vec2>,
}

// ------------------------------------------------------------------ the windows

struct Window {
    win: *mut Win,
    viewport: ViewportId,
    /// Input for the next picture.
    raw: crate::gui::RawInput,
    close: bool,
    /// The mouse is in it.
    mouse: bool,
    /// An input method is at work in a text field.
    composing: bool,
    /// Whoever asked for a picture of the window.
    shots: Vec<crate::gui::UserData>,
    /// What the program asks of it, until the main picture is done.
    commands: Vec<Command>,
    size_limits: (crate::gui::Vec2, crate::gui::Vec2),
}

struct Shared {
    windows: Vec<Window>,
    /// Those that are part of this picture, besides the main one.
    shown: Vec<ViewportId>,
    /// Pictures that are not used any more, once all windows are drawn.
    freed: Vec<u64>,
    start: Instant,
    cursor: Option<u32>,
}

impl Shared {
    fn index(&self, id: ViewportId) -> Option<usize> {
        self.windows.iter().position(|w| w.viewport == id)
    }

    fn open(&mut self, id: ViewportId, name: &str, b: &About, plain: bool) -> Result<usize, String> {
        let (name, title) = (c_string(name), c_string(b.title));
        let (size, min, max) = (b.size, b.min, b.max.unwrap_or(crate::gui::Vec2::ZERO));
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
        self.windows.push(Window { win, viewport: id, raw: Default::default(), close: false, mouse: false, composing: false, shots: vec![], commands: vec![], size_limits: (min, max) });
        Ok(self.windows.len() - 1)
    }

    fn close(&mut self, i: usize) {
        // SAFETY: it is taken off the list, so it is not used again.
        unsafe { win_close(self.windows.remove(i).win) };
    }

    /// The input for window `i`: what came since its last picture, and how all windows are.
    fn input(&mut self, ctx: &Context, i: usize) -> crate::gui::RawInput {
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
        raw.screen_rect = (info.w > 0 && info.h > 0).then(|| crate::gui::Rect::from_min_size(crate::gui::Pos2::ZERO, crate::gui::vec2(info.w as f32, info.h as f32) / scale));
        raw.max_texture_side = Some(info.max_texture as usize);
        raw.time = Some(self.start.elapsed().as_secs_f64());
        raw.focused = info.focused;
        // What it leads to, such as this window being gone, shows in the picture after this one.
        if std::mem::take(&mut w.close) {
            ctx.again();
        }
        raw
    }

    /// Does what the program asks for besides the picture.
    fn output(&mut self, ctx: &Context, i: usize) {
        let w = &mut self.windows[i];
        let asked = crate::output::take(ctx, w.viewport);
        if let Some(t) = asked.copied {
            // SAFETY: a text that ends with a zero.
            unsafe { win_copy_text(c_string(&t).as_ptr()) };
        }
        w.commands.extend(asked.commands);
        let info = info(w.win);
        let scale = info.scale * ctx.zoom_factor();
        // SAFETY: the window is on the list, so it is open.
        unsafe {
            match asked.typing {
                Some(r) => win_set_typing(w.win, &pixels(r, scale)),
                None => {
                    win_set_typing(w.win, null());
                    w.composing = false;
                }
            }
        }
        // (The window without the mouse has nothing to say about it.)
        if w.mouse {
            let cursor = cursor(asked.cursor);
            if self.cursor.replace(cursor) != Some(cursor) {
                // SAFETY: any number will do.
                unsafe { win_set_cursor(cursor) };
            }
        }
    }

    fn pictures(&mut self, news: crate::pictures::News) {
        for c in news.changes {
            let ([w, h], pixels) = (c.image.size, c.image.pixels.as_ptr().cast());
            // SAFETY: there are w x h pixels, of four bytes each.
            let ok = unsafe {
                match c.at {
                    None => win_picture_new(c.id, w as i32, h as i32, pixels, c.smooth),
                    Some([x, y]) => win_picture_change(c.id, &Area { x: x as i32, y: y as i32, w: w as i32, h: h as i32 }, pixels),
                }
            };
            if !ok {
                eprintln!("recordbox: a picture of {w} x {h} could not be kept");
            }
        }
        self.freed.extend(news.gone);
    }

    fn draw(&mut self, ctx: &Context, i: usize, scale: f32) {
        let w = &mut self.windows[i];
        let info = info(w.win);
        // SAFETY: the window is open, and the lengths are those of the lists.
        unsafe {
            if !win_draw_begin(w.win) {
                return;
            }
            // Everything that shows is triangles already, made by the C library.
            crate::painter::show(ctx, w.viewport, |s| {
                let clip = pixels(crate::c_panel::rect(s.clip), scale);
                win_draw_mesh(w.win, &clip, s.picture, s.vertices, s.vertex_count, s.indices, s.index_count, scale);
            });
            for user_data in std::mem::take(&mut w.shots) {
                let mut image = crate::gui::ColorImage::new([info.w as usize, info.h as usize], crate::gui::Color32::BLACK);
                if win_draw_read(w.win, image.pixels.as_mut_ptr().cast(), info.w, info.h) {
                    w.raw.events.push(Event::Screenshot { viewport_id: w.viewport, user_data, image: Arc::new(image) });
                    ctx.again();
                }
            }
        }
    }

    fn show(&mut self, i: usize) {
        // SAFETY: the window is open.
        unsafe { win_draw_end(self.windows[i].win) };
    }

    /// Returns true if the window's closing was called off.
    fn commands(&mut self, i: usize, commands: Vec<Command>) -> bool {
        let w = &mut self.windows[i];
        let mut stays = false;
        for c in commands {
            // SAFETY: the window is open.
            unsafe {
                match c {
                    Command::Close => w.close = true,
                    Command::CancelClose => stays = true,
                    Command::Size(s) => win_set_size(w.win, s.x, s.y),
                    Command::MinSize(s) => win_set_min_size(w.win, s.x, s.y),
                    Command::Fullscreen(on) => win_set_fullscreen(w.win, on),
                    Command::Minimized(on) => win_set_minimized(w.win, on),
                    Command::Focus => win_raise(w.win),
                    Command::Screenshot(data) => w.shots.push(data),
                    _ => {}
                }
            }
        }
        stays
    }

    /// One event of SDL.
    fn event(&mut self, ctx: &Context, e: &RawEvent) {
        let Some(w) = self.windows.iter_mut().find(|w| w.win == e.window) else { return };
        let scale = info(w.win).scale * ctx.zoom_factor();
        let pos = crate::gui::pos2(e.x, e.y) / scale;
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
            WHEEL => events.push(Event::MouseWheel { unit: crate::gui::MouseWheelUnit::Line, delta: crate::gui::vec2(e.x, e.y), modifiers }),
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
                w.raw.dropped_files.push(crate::gui::DroppedFile { path: Some(PathBuf::from(&*text)), ..Default::default() });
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
        let rect = crate::gui::Rect::from_min_size(crate::gui::pos2(i.x as f32, i.y as f32) / scale, crate::gui::vec2(i.w as f32, i.h as f32) / scale);
        ViewportInfo {
            parent: (self.viewport != ViewportId::ROOT).then_some(ViewportId::ROOT),
            events: if self.close { vec![crate::gui::ViewportEvent::Close] } else { vec![] },
            native_pixels_per_point: Some(i.scale),
            monitor_size: (i.screen_w > 0).then(|| crate::gui::vec2(i.screen_w as f32, i.screen_h as f32) / scale),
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

/// A part of the window in whole pixels.
fn pixels(r: crate::gui::Rect, scale: f32) -> Area {
    let at = |v: f32| (v * scale).round().clamp(-1.0e6, 1.0e6) as i32;
    let (x, y) = (at(r.min.x).max(0), at(r.min.y).max(0));
    Area { x, y, w: at(r.max.x) - x, h: at(r.max.y) - y }
}

fn cursor(icon: crate::gui::CursorIcon) -> u32 {
    use crate::gui::CursorIcon::*;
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
    // (src/input.rs finds out that a key repeats.)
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

// ------------------------------------------------------------------ one picture

/// Works out and draws window `i`. `ui` runs without the shared state being held, as it may show more windows.
fn picture(shared: &RefCell<Shared>, ctx: &Context, i: usize, raw: crate::gui::RawInput, ui: impl FnMut(&Context)) {
    let viewport = raw.viewport_id;
    let scale = ctx.picture(raw, ui);
    let mut s = shared.borrow_mut();
    // (Closing a window may have moved this one on the list.)
    let i = s.index(viewport).unwrap_or(i);
    s.output(ctx, i);
    s.pictures(crate::pictures::news(ctx));
    s.draw(ctx, i, scale);
}

thread_local! {
    /// The windows of the program, for what is drawn in them.
    static ALL: RefCell<Option<Rc<RefCell<Shared>>>> = const { RefCell::new(None) };
}

/// Shows a second window, in this picture of the main one: Preferences, Split Screen. It is gone once a picture is made in
/// which nobody asks for it. Returns false if there can be none.
pub fn second(ctx: &Context, id: ViewportId, about: &About, mut draw: impl FnMut(&Context)) -> bool {
    let Some(shared) = ALL.with_borrow(|a| a.clone()) else { return false };
    let (i, raw) = {
        let mut s = shared.borrow_mut();
        let i = match s.index(id) {
            Some(i) => i,
            None => match s.open(id, place_name(id), about, false) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("recordbox: no window: {e}");
                    return false;
                }
            },
        };
        s.shown.push(id);
        let limits = (about.min, about.max.unwrap_or(crate::gui::Vec2::ZERO));
        if s.windows[i].size_limits != limits {
            s.windows[i].size_limits = limits;
            // SAFETY: the window is open.
            unsafe {
                win_set_min_size(s.windows[i].win, limits.0.x, limits.0.y);
                win_set_max_size(s.windows[i].win, limits.1.x, limits.1.y);
            }
        }
        (i, s.input(ctx, i))
    };
    picture(&shared, ctx, i, raw, &mut draw);
    let mut s = shared.borrow_mut();
    if let Some(i) = s.index(id) {
        s.show(i);
    }
    true
}

/// Runs the app until its main window is closed. `plain`: for a picture by --screenshot.
pub fn run(plain: bool, app: impl FnOnce(&Context) -> Gui) -> Result<(), String> {
    let places = (!plain).then(|| c_string(&crate::db::data_dir().join("windows.txt").to_string_lossy()));
    // SAFETY: a path that ends with a zero, or NULL.
    if !unsafe { win_start(places.as_ref().map_or(null(), |p| p.as_ptr())) } {
        return Err(error());
    }

    let shared = Rc::new(RefCell::new(Shared { windows: vec![], shown: vec![], freed: vec![], start: Instant::now(), cursor: None }));
    let about = About { title: "recordbox", size: crate::gui::Vec2::from(crate::WINDOW), min: crate::gui::Vec2::from(crate::WINDOW_MIN), max: None };
    shared.borrow_mut().open(ViewportId::ROOT, "main", &about, plain)?;

    let ctx = Context::default();
    // SAFETY: for any thread.
    crate::wake::install(&ctx, || unsafe { win_wake() });
    ALL.set(Some(shared.clone()));
    let mut gui = app(&ctx);
    let mut cpu = None;

    loop {
        // What has come, waiting for the next picture if there is nothing.
        let mut wait = crate::wake::wait(&ctx).unwrap_or(Duration::MAX);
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
        if !changed && crate::wake::wait(&ctx).is_none_or(|w| !w.is_zero()) {
            continue;
        }

        crate::wake::start(&ctx);
        let t = Instant::now();
        let mut raw = shared.borrow_mut().input(&ctx, 0);
        let closing = raw.viewports[&ViewportId::ROOT].close_requested();
        gui.raw_input(&ctx, &mut raw);
        shared.borrow_mut().shown.clear();
        picture(&shared, &ctx, 0, raw, |c| gui.update(c, cpu));
        cpu = Some(t.elapsed().as_secs_f32());

        let mut s = shared.borrow_mut();
        // Split Screen makes the main window smaller for as long as it lasts.
        // SAFETY: the main window is open.
        unsafe { win_hold_size(s.windows[0].win, gui.app.split.open) };
        let mut stays = false;
        while let Some(i) = s.windows.iter().skip(1).position(|w| !s.shown.contains(&w.viewport)) {
            s.close(i + 1);
        }
        for i in 0..s.windows.len() {
            let all = std::mem::take(&mut s.windows[i].commands);
            let off = s.commands(i, all);
            stays |= off && i == 0;
            if s.windows[i].close || !s.windows[i].shots.is_empty() {
                ctx.again();
            }
        }
        let minimized = info(s.windows[0].win).minimized;
        s.show(0);
        for id in std::mem::take(&mut s.freed) {
            // SAFETY: any number will do.
            unsafe { win_picture_free(id) };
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
    ALL.set(None);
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
