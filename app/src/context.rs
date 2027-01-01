//! What all windows of the program have in common: what is kept from one picture to the next (src/keep.rs), which picture of
//! which window is being made, and who has to know when one begins and ends. A copy is the same one.
//!
//! In the tests each has one of egui with it, in which the drawings of before are made.

use crate::keep::Kept;
use crate::gui::{Key, Modifiers, RawInput, ViewportId};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;

type Hook = Arc<dyn Fn(&Context) + Send + Sync>;

#[derive(Clone)]
pub struct Context(Arc<Inner>);

#[derive(Default)]
struct Inner {
    kept: Mutex<Kept>,
    now: Mutex<Now>,
    #[cfg(test)]
    egui: egui::Context,
    /// It makes this picture too.
    #[cfg(test)]
    both: std::sync::atomic::AtomicBool,
}

struct Now {
    windows: HashMap<ViewportId, Window>,
    /// Those of which a picture is being made: the main one, and a second one within that.
    open: Vec<ViewportId>,
    begins: Vec<Hook>,
    ends: Vec<Hook>,
    /// How much larger everything is than the screen asks for.
    zoom: f32,
}

impl Default for Now {
    fn default() -> Now {
        Now { windows: HashMap::new(), open: vec![], begins: vec![], ends: vec![], zoom: 1.0 }
    }
}

struct Window {
    /// How many are done.
    pictures: u64,
    begun: bool,
    /// Pixels to a point.
    scale: f32,
    input: RawInput,
    /// This one is made for the second time.
    second: bool,
    /// Something was not where it should be, so it is made once more before it shows.
    again: bool,
}

impl Default for Window {
    fn default() -> Window {
        Window { pictures: 0, begun: false, scale: 1.0, input: RawInput::default(), second: false, again: false }
    }
}

impl Now {
    fn window(&self) -> ViewportId {
        self.open.last().copied().unwrap_or(ViewportId::ROOT)
    }

    fn this(&mut self) -> &mut Window {
        self.windows.entry(self.window()).or_default()
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Context")
    }
}

impl Context {
    /// Works with what is kept (see src/keep.rs).
    pub(crate) fn with_kept<R>(&self, f: impl FnOnce(&mut Kept) -> R) -> R {
        f(&mut self.0.kept.lock())
    }

    //
    // Making a picture
    //

    /// Makes the next picture of a window, of what `draw` puts in it. Returns the pixels to a point in it.
    pub fn picture(&self, mut input: RawInput, mut draw: impl FnMut(&Context)) -> f32 {
        let window = input.viewport_id;
        // (What has come is only there the first time.)
        if self.pass(input.take(), false, &mut draw) {
            self.pass(input, true, &mut draw);
        }
        let scale = self.0.now.lock().windows[&window].scale;
        scale
    }

    /// Returns true if it has to be made once more.
    fn pass(&self, input: RawInput, second: bool, draw: &mut impl FnMut(&Context)) -> bool {
        let begins = {
            let mut now = self.0.now.lock();
            now.open.push(input.viewport_id);
            let scale = now.zoom * input.window.native_pixels_per_point.unwrap_or(1.0);
            let w = now.this();
            (w.begun, w.second, w.again, w.scale, w.input) = (true, second, false, scale, input);
            now.begins.clone()
        };
        begins.iter().for_each(|f| f(self));
        draw(self);
        let ends = self.0.now.lock().ends.clone();
        ends.iter().for_each(|f| f(self));
        self.zoom_by_keys();
        let mut now = self.0.now.lock();
        let w = now.this();
        w.pictures += 1;
        let again = w.again;
        now.open.pop();
        again
    }

    /// Ctrl with plus, minus and 0 makes everything larger, smaller, and as it was.
    fn zoom_by_keys(&self) {
        use crate::input::Seen as _;
        let pressed = self.seen_mut(|i| [Key::Num0, Key::Plus, Key::Equals, Key::Minus].map(|k| i.consume_key(Modifiers::COMMAND, k)));
        let zoom = self.zoom_factor();
        let step = |by: f32| ((zoom + by).clamp(0.2, 5.0) * 10.0).round() / 10.0;
        let to = match pressed {
            [true, ..] => 1.0,
            [_, _, _, true] => step(-0.1),
            [_, a, b, _] if a || b => step(0.1),
            _ => return,
        };
        if to != zoom {
            use crate::wake::Again as _;
            self.0.now.lock().zoom = to;
            self.again();
        }
    }

    //
    // About it
    //

    /// The window of which a picture is being made; else the main one.
    pub fn viewport_id(&self) -> ViewportId {
        self.0.now.lock().window()
    }

    /// How many pictures of this window there have been.
    pub fn cumulative_pass_nr(&self) -> u64 {
        self.cumulative_pass_nr_for(self.viewport_id())
    }

    pub fn cumulative_pass_nr_for(&self, window: ViewportId) -> u64 {
        self.0.now.lock().windows.get(&window).map_or(0, |w| w.pictures)
    }

    /// The first picture of this window has begun.
    pub fn has_begun(&self) -> bool {
        self.0.now.lock().this().begun
    }

    /// What has come for this picture.
    pub fn raw_input<R>(&self, f: impl FnOnce(&RawInput) -> R) -> R {
        f(&self.0.now.lock().this().input)
    }

    pub fn pixels_per_point(&self) -> f32 {
        self.0.now.lock().this().scale
    }

    pub fn zoom_factor(&self) -> f32 {
        self.0.now.lock().zoom
    }

    /// This picture is made once more before it shows, as the size of something was not known.
    pub fn request_discard(&self) {
        self.0.now.lock().this().again = true;
        #[cfg(test)]
        self.0.egui.request_discard("");
    }

    /// This picture does not show.
    pub fn will_discard(&self) -> bool {
        let mut now = self.0.now.lock();
        let w = now.this();
        w.again && !w.second
    }

    //
    // For what has to know of each picture, in the order in which they say so
    //

    pub fn at_begin(&self, f: impl Fn(&Context) + Send + Sync + 'static) {
        self.0.now.lock().begins.push(Arc::new(f));
    }

    pub fn at_end(&self, f: impl Fn(&Context) + Send + Sync + 'static) {
        self.0.now.lock().ends.push(Arc::new(f));
    }
}

impl Default for Context {
    fn default() -> Context {
        let all = Arc::<Inner>::default();
        // (Not the other way round as well, or neither would ever go.)
        #[cfg(test)]
        all.egui.data_mut(|d| d.insert_temp(crate::gui::Id::NULL.into(), Arc::downgrade(&all)));
        Context(all)
    }
}

#[cfg(test)]
impl std::ops::Deref for Context {
    type Target = egui::Context;

    fn deref(&self) -> &egui::Context {
        &self.0.egui
    }
}

/// With that of egui.
#[cfg(test)]
impl Context {
    /// The one that has it.
    pub fn of(egui: &egui::Context) -> Context {
        let all = egui.data(|d| d.get_temp::<std::sync::Weak<Inner>>(crate::gui::Id::NULL.into())).and_then(|w| w.upgrade());
        Context(all.expect("a context of egui alone"))
    }

    pub fn in_both(&self) -> bool {
        self.0.both.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// A picture in both.
    pub fn run(&self, input: RawInput, mut draw: impl FnMut(&Context)) -> egui::FullOutput {
        let mut second = false;
        let mut given = input.clone();
        self.0.egui.run(input.into(), |_| {
            self.0.both.store(true, std::sync::atomic::Ordering::Relaxed);
            self.pass(given.take(), second, &mut draw);
            second = true;
            self.0.both.store(false, std::sync::atomic::Ordering::Relaxed);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Seen as _;
    use crate::keep::Keep as _;
    use crate::gui::{Id};
    use crate::gui::{Event, ViewportInfo};

    fn key(key: Key) -> RawInput {
        let modifiers = Modifiers { ctrl: true, command: true, ..Default::default() };
        RawInput { modifiers, events: vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], ..Default::default() }
    }

    #[test]
    fn pictures_of_two_windows() {
        let (main, other) = (ViewportId::ROOT, ViewportId::from_hash_of("other"));
        let of = |window: ViewportId, scale: f32| RawInput { viewport_id: window, window: ViewportInfo { native_pixels_per_point: Some(scale), ..Default::default() }, ..Default::default() };
        let ctx = Context::default();
        let said = Arc::new(Mutex::new(Vec::new()));
        let (a, b) = (said.clone(), said.clone());
        ctx.at_begin(move |c| a.lock().push(('b', c.viewport_id(), c.cumulative_pass_nr())));
        ctx.at_end(move |c| b.lock().push(('e', c.viewport_id(), c.cumulative_pass_nr())));
        assert!(!ctx.has_begun());
        for n in 0..3 {
            let scale = ctx.picture(of(main, 1.5), |c| {
                assert_eq!((c.viewport_id(), c.pixels_per_point(), c.has_begun()), (main, 1.5, true));
                assert_eq!(c.picture(of(other, 2.0), |c| assert_eq!((c.viewport_id(), c.pixels_per_point(), c.cumulative_pass_nr_for(main)), (other, 2.0, n))), 2.0);
                assert_eq!((c.viewport_id(), c.pixels_per_point()), (main, 1.5));
            });
            assert_eq!(scale, 1.5);
            assert_eq!(std::mem::take(&mut *said.lock()), [('b', main, n), ('b', other, n), ('e', other, n), ('e', main, n)]);
        }
        assert_eq!((ctx.viewport_id(), ctx.cumulative_pass_nr_for(other)), (main, 3));
    }

    /// Once more, but not again and again, and without what has come.
    #[test]
    fn made_twice_at_most() {
        let ctx = Context::default();
        let mut seen = Vec::new();
        ctx.picture(key(Key::A), |c| {
            let before = c.will_discard();
            c.request_discard();
            seen.push((before, c.will_discard(), c.raw_input(|i| i.events.len())));
        });
        assert_eq!(seen, [(false, true, 1), (false, false, 0)]);
        let mut n = 0;
        ctx.picture(key(Key::A), |_| n += 1);
        assert_eq!((n, ctx.cumulative_pass_nr()), (1, 3));
    }

    /// As egui does it; not if somebody else took the key.
    #[test]
    fn larger_and_smaller() {
        let ctx = Context::default();
        crate::input::install(&ctx);
        for (k, zoom) in [(Key::Plus, 1.1), (Key::Equals, 1.2), (Key::Minus, 1.1), (Key::A, 1.1), (Key::Num0, 1.0), (Key::Minus, 0.9)] {
            ctx.picture(key(k), |_| ());
            assert_eq!(ctx.zoom_factor(), zoom);
            assert_eq!(ctx.picture(RawInput::default(), |_| ()), zoom);
        }
        ctx.picture(key(Key::Minus), |c| {
            c.seen_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Minus));
        });
        assert_eq!(ctx.zoom_factor(), 0.9);
    }

    #[test]
    fn a_copy_is_the_same() {
        let ctx = Context::default();
        let other = ctx.clone();
        std::thread::spawn(move || other.kept(|k| k.set(Id::new("a"), 5))).join().unwrap();
        assert_eq!(ctx.kept(|k| k.get::<i32>(Id::new("a"))), Some(5));
        assert_eq!(Context::of(&ctx.0.egui).kept(|k| k.get::<i32>(Id::new("a"))), Some(5));
    }
}
