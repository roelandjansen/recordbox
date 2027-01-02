//! MIDI ports: connecting code for `c/src/midi_ports.h`.

use crate::export::c_api::{Buf, Text};
use std::ffi::{c_char, c_int, c_void, CString};
use std::mem::zeroed;
use std::ptr::null;

/// Where a port is, until it goes away.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiPlace {
    pub client: i32,
    pub port: i32,
}

#[repr(C)]
pub(crate) struct MidiPort {
    pub place: MidiPlace,
    pub name: Text,
    pub old_name: Text,
}

#[repr(C)]
pub(crate) struct MidiList {
    pub list: *mut MidiPort,
    pub count: usize,
    pub texts: Buf,
}

#[repr(C)]
struct RawFinder {
    _private: [u8; 0],
}

#[repr(C)]
struct RawIn {
    _private: [u8; 0],
}

#[repr(C)]
struct RawOut {
    _private: [u8; 0],
}

const FROM: c_int = 0;
const TO: c_int = 1;

extern "C" {
    fn midi_finder_open() -> *mut RawFinder;
    fn midi_finder_close(f: *mut RawFinder);
    fn midi_find(f: *mut RawFinder, way: c_int, l: *mut MidiList) -> bool;
    fn midi_list_free(l: *mut MidiList);
    fn midi_in_open(name: *const c_char, place: *const MidiPlace, take: unsafe extern "C" fn(*mut c_void, u64, *const u8, usize), context: *mut c_void) -> *mut RawIn;
    fn midi_in_lost(i: *const RawIn) -> bool;
    fn midi_in_close(i: *mut RawIn);
    fn midi_out_open(name: *const c_char, place: *const MidiPlace) -> *mut RawOut;
    fn midi_out_send(o: *mut RawOut, data: *const u8, len: usize) -> bool;
    fn midi_out_close(o: *mut RawOut);
}

/// A port of a controller or another program.
#[derive(Clone, Debug)]
pub struct Port {
    pub place: MidiPlace,
    /// That of the controller. A second one of the same kind has " 2" behind it.
    pub name: String,
    /// How the app named ports before, with numbers that change.
    pub old_name: String,
}

impl Port {
    pub fn id(&self) -> String {
        format!("{}:{}", self.place.client, self.place.port)
    }
}

struct Finder(*mut RawFinder);

// SAFETY: it is used by one thread at a time, see `FINDER`.
unsafe impl Send for Finder {}

static FINDER: parking_lot::Mutex<Option<Finder>> = parking_lot::Mutex::new(None);

/// None when the system has no MIDI.
fn find(way: c_int) -> Option<Vec<Port>> {
    let mut finder = FINDER.lock();
    // SAFETY: what C gives is copied before it is freed, and the finder is only closed here.
    unsafe {
        if finder.is_none() {
            let f = midi_finder_open();
            if f.is_null() {
                return None;
            }
            *finder = Some(Finder(f));
        }
        let mut l: MidiList = zeroed();
        let done = midi_find(finder.as_ref()?.0, way, &mut l);
        let text = |t: Text| if t.len == 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(t.s.cast(), t.len)).into_owned() };
        let ports = (0..l.count).map(|i| &*l.list.add(i)).map(|p| Port { place: p.place, name: text(p.name), old_name: text(p.old_name) }).collect();
        midi_list_free(&mut l);
        if !done {
            midi_finder_close(finder.take()?.0);
            return None;
        }
        Some(ports)
    }
}

/// The ports that send to us. None when the system has no MIDI.
pub fn sources() -> Option<Vec<Port>> {
    find(FROM)
}

/// The ports that we can send to.
pub fn targets() -> Option<Vec<Port>> {
    find(TO)
}

fn place_of(place: &Option<MidiPlace>) -> *const MidiPlace {
    place.as_ref().map_or(null(), |p| p as *const _)
}

type Take = Box<dyn FnMut(u64, &[u8]) + Send>;

/// Receives messages until it is dropped.
pub struct Input {
    raw: *mut RawIn,
    /// What C calls with. It stays in its place.
    context: *mut Take,
}

// SAFETY: C has a thread of its own for the messages; the other calls can come from any thread.
unsafe impl Send for Input {}

unsafe extern "C" fn take(context: *mut c_void, time: u64, data: *const u8, len: usize) {
    let take = &mut *context.cast::<Take>();
    let data = std::slice::from_raw_parts(data, len);
    // (A panic may not go through C.)
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| take(time, data)));
}

impl Input {
    /// From a port; or without one, a port with this name that others can send to. `f` gets each message, and its time in
    /// microseconds.
    pub fn open(name: &str, from: Option<MidiPlace>, f: impl FnMut(u64, &[u8]) + Send + 'static) -> Option<Input> {
        let name = CString::new(name).ok()?;
        let context = Box::into_raw(Box::new(Box::new(f) as Take));
        // SAFETY: the context is there until C is done with it: here when it does not open, else see `drop`.
        unsafe {
            let raw = midi_in_open(name.as_ptr(), place_of(&from), take, context.cast());
            if raw.is_null() {
                drop(Box::from_raw(context));
                return None;
            }
            Some(Input { raw, context })
        }
    }

    /// The port went away, also when another has its number by now.
    pub fn lost(&self) -> bool {
        // SAFETY: it is there until it is dropped.
        unsafe { midi_in_lost(self.raw) }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        // SAFETY: after the first call nothing uses the context any more.
        unsafe {
            midi_in_close(self.raw);
            drop(Box::from_raw(self.context));
        }
    }
}

/// Sends messages until it is dropped.
pub struct Output(*mut RawOut);

// SAFETY: sending needs it for itself alone.
unsafe impl Send for Output {}

impl Output {
    /// To a port; or without one, a port with this name that others can receive from.
    pub fn open(name: &str, to: Option<MidiPlace>) -> Option<Output> {
        let name = CString::new(name).ok()?;
        // SAFETY: the name is there during the call.
        let raw = unsafe { midi_out_open(name.as_ptr(), place_of(&to)) };
        (!raw.is_null()).then_some(Output(raw))
    }

    /// Whether it took the whole message.
    pub fn send(&mut self, message: &[u8]) -> bool {
        // SAFETY: it is there until it is dropped.
        unsafe { midi_out_send(self.0, message.as_ptr(), message.len()) }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: it is used no more.
        unsafe { midi_out_close(self.0) }
    }
}
