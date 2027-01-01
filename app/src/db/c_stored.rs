//! Beat grids and the rules of intelligent playlists as the library keeps them (JSON), through the C library (`c/src/stored.h`).

use super::c_database::string;
use crate::export::c_api::{buf_free, text, Buf, Text};
use crate::model::{BeatGrid, GridAnchor};
use crate::smart::{Condition, Op, SmartRule, FIELDS};
use anyhow::{ensure, Result};
use std::collections::HashMap;
use std::mem::zeroed;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct StoredBeat {
    pub time: f64,
    pub bpm: f64,
    pub beat: u8,
}

#[repr(C)]
pub(crate) struct StoredGrid {
    pub parts: *const StoredBeat,
    pub part_count: usize,
    pub beats: *const StoredBeat,
    pub beat_count: usize,
    pub beats_for: u64,
    pub bar_start: i64,
    pub memory: Buf,
}

#[repr(C)]
pub(crate) struct StoredCondition {
    pub value: Text,
    pub value2: Text,
    pub field: u8,
    pub test: u8,
    pub months: bool,
}

#[repr(C)]
pub(crate) struct StoredRule {
    pub conditions: *const StoredCondition,
    pub count: usize,
    pub all: bool,
    pub auto_update: bool,
    pub memory: Buf,
    pub texts: Buf,
}

#[repr(C)]
pub(crate) struct RuleTag {
    pub id: Text,
    pub category: Text,
    pub name: Text,
}

#[repr(C)]
pub(crate) struct RuleKey {
    pub id: Text,
    pub name: Text,
}

#[repr(C)]
pub(crate) struct RuleNames {
    pub tags: *const RuleTag,
    pub tag_count: usize,
    pub keys: *const RuleKey,
    pub key_count: usize,
}

extern "C" {
    fn stored_write_grid(out: *mut Buf, g: *const StoredGrid, plain: bool);
    fn stored_read_grid(json: Text, g: *mut StoredGrid) -> bool;
    fn stored_free_grid(g: *mut StoredGrid);
    fn stored_write_rule(out: *mut Buf, r: *const StoredRule);
    fn stored_read_rule(json: Text, r: *mut StoredRule) -> bool;
    fn stored_free_rule(r: *mut StoredRule);
    fn rb_read_rule(xml: Text, names: *const RuleNames, r: *mut StoredRule) -> bool;
}

/// In the order of their numbers in C. (The fields have `FIELDS`.)
const TESTS: [Op; 11] = [Op::Is, Op::IsNot, Op::Contains, Op::NotContains, Op::StartsWith, Op::EndsWith, Op::Greater, Op::Less, Op::InRange, Op::InLast, Op::NotInLast];

/// SAFETY: `count` of them have to be there as long as the list is used.
unsafe fn list<'a, T>(first: *const T, count: usize) -> &'a [T] {
    if count == 0 { &[] } else { std::slice::from_raw_parts(first, count) }
}

/// What `write` adds to a buffer.
fn written(write: impl FnOnce(*mut Buf)) -> Result<String> {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    let (bytes, failed) = unsafe {
        let mut b: Buf = zeroed();
        write(&mut b);
        let bytes = list(b.data, b.len).to_vec();
        let failed = b.failed;
        buf_free(&mut b);
        (bytes, failed)
    };
    ensure!(!failed, "out of memory");
    Ok(String::from_utf8(bytes)?)
}

pub(crate) fn encode_grid(g: &BeatGrid) -> Result<String> {
    let parts: Vec<_> = g.anchors.iter().map(|a| StoredBeat { time: a.time, bpm: a.bpm, beat: a.beat }).collect();
    let beats: Vec<_> = g.listed.iter().map(|&(time, bpm, beat)| StoredBeat { time, bpm, beat }).collect();
    let bar_start = g.bar_origin.map_or(-1, |i| i as i64);
    // SAFETY: the lists are there during the call, and the memory is not used.
    let grid = StoredGrid { parts: parts.as_ptr(), part_count: parts.len(), beats: beats.as_ptr(), beat_count: beats.len(), beats_for: g.listed_for, bar_start, memory: unsafe { zeroed() } };
    written(|out| unsafe { stored_write_grid(out, &grid, false) })
}

pub(crate) fn decode_grid(json: &str) -> Option<BeatGrid> {
    // SAFETY: a grid of zeros is an empty one; its lists are copied before it is freed.
    unsafe {
        let mut g: StoredGrid = zeroed();
        let grid = stored_read_grid(text(json), &mut g).then(|| BeatGrid {
            anchors: list(g.parts, g.part_count).iter().map(|b| GridAnchor { time: b.time, bpm: b.bpm, beat: b.beat }).collect(),
            listed: list(g.beats, g.beat_count).iter().map(|b| (b.time, b.bpm, b.beat)).collect(),
            listed_for: g.beats_for,
            bar_origin: usize::try_from(g.bar_start).ok(),
        });
        stored_free_grid(&mut g);
        grid
    }
}

/// Gives `f` the rule as the C library has it, for during the call.
pub(crate) fn with_rule<T>(r: &SmartRule, f: impl FnOnce(*const StoredRule) -> T) -> T {
    let conditions: Vec<_> = r.conditions.iter().map(|c| StoredCondition { value: text(&c.value), value2: text(&c.value2), field: c.field as u8, test: c.op as u8, months: c.months }).collect();
    // SAFETY: as for a grid.
    let rule = StoredRule { conditions: conditions.as_ptr(), count: conditions.len(), all: r.match_all, auto_update: r.auto_update, memory: unsafe { zeroed() }, texts: unsafe { zeroed() } };
    f(&rule)
}

pub(crate) fn encode_rule(r: &SmartRule) -> Result<String> {
    written(|out| with_rule(r, |rule| unsafe { stored_write_rule(out, rule) }))
}

/// SAFETY: the lists and texts of `r` have to be there during the call.
unsafe fn rule_of(r: &StoredRule) -> SmartRule {
    SmartRule {
        match_all: r.all,
        conditions: list(r.conditions, r.count)
            .iter()
            .map(|c| Condition { field: FIELDS[c.field as usize], op: TESTS[c.test as usize], value: string(c.value), value2: string(c.value2), months: c.months })
            .collect(),
        auto_update: r.auto_update,
    }
}

pub(crate) fn decode_rule(json: Text) -> Option<SmartRule> {
    // SAFETY: as for a grid.
    unsafe {
        let mut r: StoredRule = zeroed();
        let rule = stored_read_rule(json, &mut r).then(|| rule_of(&r));
        stored_free_rule(&mut r);
        rule
    }
}

/// The rule of an intelligent playlist of rekordbox; see `c/src/rekordbox_rule.h`. Gives the category and name of a tag by
/// its number, and the name of a key.
pub(crate) fn read_rekordbox_rule(xml: &str, tags: &HashMap<String, (String, String)>, keys: &HashMap<String, String>) -> Option<SmartRule> {
    let tags: Vec<_> = tags.iter().map(|(id, (category, name))| RuleTag { id: text(id), category: text(category), name: text(name) }).collect();
    let keys: Vec<_> = keys.iter().map(|(id, name)| RuleKey { id: text(id), name: text(name) }).collect();
    let names = RuleNames { tags: tags.as_ptr(), tag_count: tags.len(), keys: keys.as_ptr(), key_count: keys.len() };
    // SAFETY: as for a grid; the lists are there during the call.
    unsafe {
        let mut r: StoredRule = zeroed();
        let rule = rb_read_rule(text(xml), &names, &mut r).then(|| rule_of(&r));
        stored_free_rule(&mut r);
        rule
    }
}
