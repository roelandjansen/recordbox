//! XML files, and that of a whole collection, through the C library (`c/src/xml.h`, `c/src/collection.h`).

use crate::export::c_api::{buf_free, given, text, Buf, Text};
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct XmlAttribute {
    pub name: Text,
    pub value: Text,
}

#[repr(C)]
pub(crate) struct Xml {
    pub name: Text,
    pub written: Text,
    pub depth: usize,
    pub attributes: *const XmlAttribute,
    pub attribute_count: usize,
    pub wrong: usize,
    pub error: Buf,
    pub memory: Buf,
    pub list: Buf,
    pub names: Buf,
    pub at: *mut i8,
    pub rest: *mut i8,
    pub rest_end: *mut i8,
}

#[repr(C)]
pub(crate) struct CollectionItem {
    pub kind: u32,
    pub parent: i64,
    pub text: Text,
    pub first: usize,
    pub count: usize,
}

#[repr(C)]
pub(crate) struct CCollection {
    pub items: *const CollectionItem,
    pub item_count: usize,
    pub attributes: *const XmlAttribute,
    pub attribute_count: usize,
    pub wrong: usize,
    pub entries: Text,
    pub xml: Xml,
    pub memory: [Buf; 2],
}

#[repr(C)]
pub(crate) struct CollectionMark {
    pub name: Text,
    pub start: f64,
    pub end: f64,
    pub number: i32,
    pub is_loop: bool,
    pub colored: bool,
    pub color: [u8; 3],
}

extern "C" {
    fn xml_start(x: *mut Xml, text: Text) -> bool;
    fn xml_free(x: *mut Xml);
    fn xml_next(x: *mut Xml) -> u32;
    fn xml_read_attributes(x: *mut Xml);

    fn collection_read(text: Text, c: *mut CCollection, error: *mut Buf) -> bool;
    fn collection_free(c: *mut CCollection);
    fn collection_read_location(out: *mut Buf, location: Text);
    fn collection_write_location(out: *mut Buf, path: Text);
    fn collection_write_start(out: *mut Buf, tracks: usize);
    fn collection_write_track(out: *mut Buf, id: Text, attributes: *const XmlAttribute, count: usize);
    fn collection_write_track_end(out: *mut Buf);
    fn collection_write_element(out: *mut Buf, name: Text, attributes: *const XmlAttribute, count: usize);
    fn collection_write_raw(out: *mut Buf, written: Text);
    fn collection_write_tempo(out: *mut Buf, ms: u32, bpm100: u16, beat: u16);
    fn collection_write_mark(out: *mut Buf, m: *const CollectionMark);
    fn collection_write_playlists(out: *mut Buf, count: usize);
    fn collection_write_folder(out: *mut Buf, depth: usize, name: Text, count: usize);
    fn collection_write_list(out: *mut Buf, depth: usize, name: Text, count: usize);
    fn collection_write_key(out: *mut Buf, depth: usize, key: Text);
    fn collection_write_node_end(out: *mut Buf, depth: usize);
    fn collection_write_end(out: *mut Buf);

    fn files_save(path: *const std::ffi::c_char, data: *const u8, len: usize) -> bool;
}

/// SAFETY: `count` of them have to be there as long as the list is used.
pub(crate) unsafe fn list<'a, T>(first: *const T, count: usize) -> &'a [T] {
    if count == 0 { &[] } else { std::slice::from_raw_parts(first, count) }
}

/// The text that `write` adds to a buffer.
pub(crate) fn written(write: impl FnOnce(*mut Buf)) -> String {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        write(&mut b);
        let s = String::from_utf8_lossy(list(b.data, b.len)).into_owned();
        buf_free(&mut b);
        s
    }
}

/// Attributes with their names, in the order of the file.
pub type Attributes = Vec<(String, String)>;

/// SAFETY: the texts have to be there during the call.
unsafe fn owned(attributes: &[XmlAttribute]) -> Attributes {
    attributes.iter().map(|a| (given(a.name).into_owned(), given(a.value).into_owned())).collect()
}

// ------------------------------------------------------------------------------------------
// Any XML
// ------------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
pub enum Event {
    Open(String, Attributes),
    Empty(String, Attributes),
    Close(String),
}

/// Goes over the elements of an XML text. After one that is wrong there are no more.
pub struct Elements(Xml);

impl Elements {
    pub fn of(xml: &str) -> Elements {
        // SAFETY: a reader of zeros is an empty one. (Without memory it has no elements.)
        unsafe {
            let mut x: Xml = zeroed();
            xml_start(&mut x, text(xml));
            Elements(x)
        }
    }
}

impl Iterator for Elements {
    type Item = Result<Event, String>;

    fn next(&mut self) -> Option<Self::Item> {
        // SAFETY: the texts are copied before the reader goes on.
        unsafe {
            let x = &mut self.0;
            if x.memory.data.is_null() || x.error.len > 0 {
                return None;
            }
            let event = xml_next(x);
            if event == 1 || event == 2 {
                xml_read_attributes(x);
            }
            let name = given(x.name).into_owned();
            match event {
                0 => None,
                1 => Some(Ok(Event::Open(name, owned(list(x.attributes, x.attribute_count))))),
                2 => Some(Ok(Event::Empty(name, owned(list(x.attributes, x.attribute_count))))),
                3 => Some(Ok(Event::Close(name))),
                _ => Some(Err(String::from_utf8_lossy(list(x.error.data, x.error.len)).into_owned())),
            }
        }
    }
}

impl Drop for Elements {
    fn drop(&mut self) {
        // SAFETY: it is not used any more.
        unsafe { xml_free(&mut self.0) }
    }
}

// ------------------------------------------------------------------------------------------
// Reading a collection
// ------------------------------------------------------------------------------------------

/// In the order of their numbers in C.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Track,
    Tempo,
    Mark,
    Other,
    Raw,
    Node,
    Key,
}

const KINDS: [Kind; 7] = [Kind::Track, Kind::Tempo, Kind::Mark, Kind::Other, Kind::Raw, Kind::Node, Kind::Key];

pub struct Item<'a> {
    pub kind: Kind,
    /// The number of the item that it is in.
    pub parent: Option<usize>,
    text: Text,
    attributes: &'a [XmlAttribute],
}

impl Item<'_> {
    pub fn text(&self) -> String {
        // SAFETY: the texts live as long as the collection, as the item does.
        unsafe { given(self.text).into_owned() }
    }

    pub fn attributes(&self) -> Attributes {
        // SAFETY: as above.
        unsafe { owned(self.attributes) }
    }

    pub fn get(&self, name: &str) -> Option<String> {
        // SAFETY: as above.
        unsafe { self.attributes.iter().find(|a| given(a.name) == name).map(|a| given(a.value).into_owned()) }
    }
}

pub struct Collection(CCollection);

impl Collection {
    pub fn read(xml: &str) -> Result<Collection, String> {
        // SAFETY: a collection of zeros is an empty one; `drop` frees it, and the buffer is freed here.
        unsafe {
            let mut c = Collection(zeroed());
            let mut done = false;
            let why = written(|e| done = collection_read(text(xml), &mut c.0, e));
            if done { Ok(c) } else { Err(why) }
        }
    }

    pub fn items(&self) -> impl Iterator<Item = Item<'_>> {
        // SAFETY: these lists live as long as the collection, and each item names a part of the attributes.
        let (items, attributes) = unsafe { (list(self.0.items, self.0.item_count), list(self.0.attributes, self.0.attribute_count)) };
        items.iter().map(move |i| Item { kind: KINDS[i.kind as usize], parent: usize::try_from(i.parent).ok(), text: i.text, attributes: &attributes[i.first..i.first + i.count] })
    }

    /// How many attributes were wrong.
    pub fn wrong(&self) -> usize {
        self.0.wrong
    }

    /// How many tracks the file says that it has.
    pub fn entries(&self) -> Option<usize> {
        // SAFETY: as for an item.
        unsafe { given(self.0.entries).parse().ok() }
    }
}

impl Drop for Collection {
    fn drop(&mut self) {
        // SAFETY: it is not used any more.
        unsafe { collection_free(&mut self.0) }
    }
}

/// The path of a file from "file://localhost/Music/a%20b.mp3".
pub fn read_location(location: &str) -> String {
    // SAFETY: the text is there during the call.
    written(|out| unsafe { collection_read_location(out, text(location)) })
}

pub fn write_location(path: &str) -> String {
    // SAFETY: as above.
    written(|out| unsafe { collection_write_location(out, text(path)) })
}

// ------------------------------------------------------------------------------------------
// Writing one
// ------------------------------------------------------------------------------------------

pub struct Writer(Buf);

/// A list of attributes for C, which has to be used while `a` is there.
fn listed<K: AsRef<str>>(a: &[(K, String)]) -> Vec<XmlAttribute> {
    a.iter().map(|(k, v)| XmlAttribute { name: text(k.as_ref()), value: text(v) }).collect()
}

/// SAFETY for all of these: the buffer is a valid one, and the texts and lists are there during the call.
impl Writer {
    pub fn new() -> Writer {
        Writer(unsafe { zeroed() })
    }

    pub fn start(&mut self, tracks: usize) {
        unsafe { collection_write_start(&mut self.0, tracks) }
    }

    pub fn track<K: AsRef<str>>(&mut self, id: &str, attributes: &[(K, String)]) {
        let list = listed(attributes);
        unsafe { collection_write_track(&mut self.0, text(id), list.as_ptr(), list.len()) }
    }

    pub fn track_end(&mut self) {
        unsafe { collection_write_track_end(&mut self.0) }
    }

    pub fn element(&mut self, name: &str, attributes: &Attributes) {
        let list = listed(attributes);
        unsafe { collection_write_element(&mut self.0, text(name), list.as_ptr(), list.len()) }
    }

    pub fn raw(&mut self, written: &str) {
        unsafe { collection_write_raw(&mut self.0, text(written)) }
    }

    pub fn tempo(&mut self, ms: u32, bpm100: u16, beat: u16) {
        unsafe { collection_write_tempo(&mut self.0, ms, bpm100, beat) }
    }

    pub fn mark(&mut self, m: &CollectionMark) {
        unsafe { collection_write_mark(&mut self.0, m) }
    }

    pub fn playlists(&mut self, count: usize) {
        unsafe { collection_write_playlists(&mut self.0, count) }
    }

    pub fn folder(&mut self, depth: usize, name: &str, count: usize) {
        unsafe { collection_write_folder(&mut self.0, depth, text(name), count) }
    }

    pub fn list(&mut self, depth: usize, name: &str, count: usize) {
        unsafe { collection_write_list(&mut self.0, depth, text(name), count) }
    }

    pub fn key(&mut self, depth: usize, key: &str) {
        unsafe { collection_write_key(&mut self.0, depth, text(key)) }
    }

    pub fn node_end(&mut self, depth: usize) {
        unsafe { collection_write_node_end(&mut self.0, depth) }
    }

    pub fn end(&mut self) {
        unsafe { collection_write_end(&mut self.0) }
    }

    #[cfg(test)]
    pub fn text(&self) -> String {
        String::from_utf8(unsafe { list(self.0.data, self.0.len) }.to_vec()).unwrap()
    }

    /// Writes the file when it is complete; the one that was there stays when that fails.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if self.0.failed {
            return Err(std::io::ErrorKind::OutOfMemory.into());
        }
        // SAFETY: the buffer has that many bytes.
        save_file(path, unsafe { list(self.0.data, self.0.len) })
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        unsafe { buf_free(&mut self.0) }
    }
}

/// Writes a file when it is complete; the one that was there stays when that fails.
pub fn save_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: the path and the bytes are there during the call.
    if unsafe { files_save(path.as_ptr(), bytes.as_ptr(), bytes.len()) } { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}
