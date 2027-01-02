//! Searching lists and putting them in order: connecting code for `c/src/order.h`.

use crate::export::c_api::{buf_free, given, text, Buf, Text};
use std::mem::zeroed;

#[repr(C)]
pub(crate) struct CSearch {
    pub words: Buf,
    pub memory: Buf,
}

#[repr(C)]
pub(crate) struct OrderRow {
    pub text: Text,
    pub number: f64,
    pub second: f64,
    pub place: usize,
}

#[repr(C)]
pub(crate) struct OrderValue {
    pub text: Text,
    pub count: usize,
}

extern "C" {
    fn search_start(s: *mut CSearch, typed: Text) -> bool;
    fn search_has(s: *mut CSearch, texts: *const Text, count: usize) -> bool;
    fn search_free(s: *mut CSearch);
    fn order_rows(rows: *mut OrderRow, count: usize, by: u32, down: bool) -> bool;
    fn order_names(rows: *mut OrderRow, count: usize) -> bool;
    fn order_values(out: *mut Buf, texts: *const Text, count: usize) -> bool;
}

/// The words typed in a search field.
pub struct Search(CSearch);

impl Search {
    pub fn new(typed: &str) -> Search {
        // SAFETY: a search of zeros is an empty one.
        unsafe {
            let mut s = Search(zeroed());
            search_start(&mut s.0, text(typed));
            s
        }
    }
    pub fn is_empty(&self) -> bool {
        self.0.words.len == 0
    }
    /// Each of the words is in one of these texts.
    pub fn has(&mut self, texts: &[&str]) -> bool {
        let texts: Vec<Text> = texts.iter().map(|t| text(t)).collect();
        // SAFETY: the texts are there during the call.
        unsafe { search_has(&mut self.0, texts.as_ptr(), texts.len()) }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        // SAFETY: it is not used after this.
        unsafe { search_free(&mut self.0) }
    }
}

/// What the rows of a list are put in order by; the second number decides when the first are the same.
#[allow(dead_code)]
pub enum Keys<'a> {
    Numbers(Vec<f64>),
    /// As it is written: dates and paths.
    Exact(Vec<(&'a str, f64)>),
    /// Without regard to capitals and accents.
    Letters(Vec<std::borrow::Cow<'a, str>>),
}

fn places(rows: Vec<OrderRow>) -> Vec<usize> {
    rows.into_iter().map(|r| r.place).collect()
}

/// The places of the rows in their new order. Rows that are the same stay as they are.
pub fn order(keys: &Keys, down: bool) -> Vec<usize> {
    let none = || Text { s: std::ptr::null(), len: 0 };
    let (by, mut rows): (u32, Vec<OrderRow>) = match keys {
        Keys::Numbers(v) => (0, v.iter().enumerate().map(|(place, n)| OrderRow { text: none(), number: *n, second: 0.0, place }).collect()),
        Keys::Exact(v) => (1, v.iter().enumerate().map(|(place, (t, n))| OrderRow { text: text(t), number: 0.0, second: *n, place }).collect()),
        Keys::Letters(v) => (2, v.iter().enumerate().map(|(place, t)| OrderRow { text: text(t), number: 0.0, second: 0.0, place }).collect()),
    };
    // SAFETY: the rows and their texts are there during the call.
    unsafe { order_rows(rows.as_mut_ptr(), rows.len(), by, down) };
    places(rows)
}

/// The places of names in order, with the numbers in them as numbers.
pub fn names(names: &[&str]) -> Vec<usize> {
    let mut rows: Vec<OrderRow> = names.iter().enumerate().map(|(place, t)| OrderRow { text: text(t), number: 0.0, second: 0.0, place }).collect();
    // SAFETY: the rows and their texts are there during the call.
    unsafe { order_names(rows.as_mut_ptr(), rows.len()) };
    places(rows)
}

/// Each different text and how many have it, in order, the empty one last.
pub fn values(texts: &[&str]) -> Vec<(String, usize)> {
    let texts: Vec<Text> = texts.iter().map(|t| text(t)).collect();
    // SAFETY: what was found is copied before it is freed.
    unsafe {
        let mut b: Buf = zeroed();
        order_values(&mut b, texts.as_ptr(), texts.len());
        let list: &[OrderValue] = if b.len == 0 { &[] } else { std::slice::from_raw_parts(b.data.cast(), b.len / std::mem::size_of::<OrderValue>()) };
        let out = list.iter().map(|v| (given(v.text).into_owned(), v.count)).collect();
        buf_free(&mut b);
        out
    }
}
