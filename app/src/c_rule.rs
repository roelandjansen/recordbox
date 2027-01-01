//! Which tracks are in an intelligent playlist, texts as they are compared, and names of keys, through the C library
//! (`c/src/rule.h`, `c/src/fold.h`, `c/src/key_name.h`).

use crate::db::c_stored::{with_rule, StoredRule};
use crate::export::c_api::{buf_free, text, Buf, Text};
use crate::model::Track;
use crate::smart::{Field, SmartRule};
use std::collections::HashSet;
use std::mem::zeroed;

#[repr(C)]
pub(crate) struct RuleTrack {
    pub title: Text,
    pub path: Text,
    pub artist: Text,
    pub album: Text,
    pub album_artist: Text,
    pub genre: Text,
    pub label: Text,
    pub remixer: Text,
    pub original_artist: Text,
    pub composer: Text,
    pub comments: Text,
    pub mix_name: Text,
    pub grouping: Text,
    pub file_type: Text,
    pub date_added: Text,
    pub release_date: Text,
    pub bpm: f64,
    pub duration: f64,
    pub year: i32,
    pub key: i32,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub play_count: u32,
    pub rating: u8,
    pub color: u8,
    pub tags: *const i64,
    pub tag_count: usize,
}

#[repr(C)]
pub(crate) struct CRule {
    pub all: bool,
    pub conditions: Buf,
    pub texts: Buf,
    pub scratch: Buf,
}

extern "C" {
    fn fold_text(out: *mut Buf, t: Text);
    fn key_from_name(name: Text) -> i32;
    fn rule_start(r: *mut CRule, s: *const StoredRule, today: i64) -> bool;
    fn rule_free(r: *mut CRule);
    fn rule_has(r: *mut CRule, t: *const RuleTrack) -> bool;
}

pub fn fold(s: &str) -> String {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed, and the text is there
    // during the call.
    unsafe {
        let mut b: Buf = zeroed();
        fold_text(&mut b, text(s));
        let bytes = if b.len == 0 { &[] } else { std::slice::from_raw_parts(b.data, b.len) };
        let folded = String::from_utf8_lossy(bytes).into_owned();
        buf_free(&mut b);
        folded
    }
}

pub fn key_number(name: &str) -> i32 {
    // SAFETY: as above.
    unsafe { key_from_name(text(name)) }
}

/// A rule that is ready to be compared with many tracks.
pub struct Matcher {
    rule: CRule,
    with_tags: bool,
}

impl Matcher {
    pub fn new(rule: &SmartRule, today: i64) -> Matcher {
        // SAFETY: a rule of zeros is an empty one; it keeps nothing of what it is made from.
        unsafe {
            let mut m = Matcher { rule: zeroed(), with_tags: rule.conditions.iter().any(|c| c.field == Field::MyTag) };
            // (Without memory it has no tracks.)
            if !with_rule(rule, |r| rule_start(&mut m.rule, r, today)) {
                rule_free(&mut m.rule);
            }
            m
        }
    }

    pub fn has(&mut self, t: &Track, tags: Option<&HashSet<i64>>) -> bool {
        let tags: Vec<i64> = tags.filter(|_| self.with_tags).map(|s| s.iter().copied().collect()).unwrap_or_default();
        let track = RuleTrack {
            title: text(&t.title),
            path: text(&t.path),
            artist: text(&t.artist),
            album: text(&t.album),
            album_artist: text(&t.album_artist),
            genre: text(&t.genre),
            label: text(&t.label),
            remixer: text(&t.remixer),
            original_artist: text(&t.original_artist),
            composer: text(&t.composer),
            comments: text(&t.comment),
            mix_name: text(&t.mix_name),
            grouping: text(&t.grouping),
            file_type: text(&t.file_type),
            date_added: text(&t.date_added),
            release_date: text(&t.release_date),
            bpm: t.bpm,
            duration: t.duration,
            year: t.year,
            key: t.key,
            bitrate: t.bitrate,
            sample_rate: t.sample_rate,
            play_count: t.play_count,
            rating: t.rating,
            color: t.color,
            tags: tags.as_ptr(),
            tag_count: tags.len(),
        };
        // SAFETY: the texts and tags are there during the call.
        unsafe { rule_has(&mut self.rule, &track) }
    }
}

impl Drop for Matcher {
    fn drop(&mut self) {
        // SAFETY: it is not used any more.
        unsafe { rule_free(&mut self.rule) }
    }
}
