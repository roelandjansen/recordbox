//! How well tracks go with another one: connecting code for `c/src/related.h`.

use crate::export::c_api::{text, Buf, Text};
use crate::model::Track;
use std::marker::PhantomData;
use std::mem::zeroed;

#[repr(C)]
pub(crate) struct RelatedTrack {
    pub title: Text,
    pub artist: Text,
    pub remixer: Text,
    pub original_artist: Text,
    pub label: Text,
    pub album: Text,
    pub genre: Text,
    pub release_date: Text,
    pub bpm: f64,
    pub key: i32,
    pub year: i32,
    pub tags: *const i64,
    pub tag_count: usize,
    pub sound: [f64; 4],
    pub has_sound: bool,
    pub matched: bool,
}

#[repr(C)]
pub(crate) struct RelatedNames {
    pub text: Buf,
    pub list: Buf,
}

#[repr(C)]
pub(crate) struct CRelated {
    pub names: RelatedNames,
    pub other: RelatedNames,
    pub texts: [Text; 4],
    pub memory: Buf,
    pub scratch: Buf,
    pub bpm: f64,
    pub key: i32,
    pub year: i32,
    pub tags: *const i64,
    pub tag_count: usize,
    pub sound: [f64; 4],
    pub has_sound: bool,
}

#[repr(C)]
pub(crate) struct RelatedScores {
    pub rank: f64,
    pub era: f64,
    pub mood: f64,
    pub association: f64,
}

extern "C" {
    fn related_start(r: *mut CRelated, source: *const RelatedTrack) -> bool;
    fn related_compare(r: *mut CRelated, t: *const RelatedTrack) -> RelatedScores;
    fn related_free(r: *mut CRelated);
    fn related_sound(levels: *const u8, columns: usize, sound: *mut f64) -> bool;
}

/// What a track sounds like (`related_sound`).
pub type Sound = Option<[f64; 4]>;

fn given(t: &Track, sound: Sound, tags: &[i64], matched: bool) -> RelatedTrack {
    RelatedTrack {
        title: text(&t.title),
        artist: text(&t.artist),
        remixer: text(&t.remixer),
        original_artist: text(&t.original_artist),
        label: text(&t.label),
        album: text(&t.album),
        genre: text(&t.genre),
        release_date: text(&t.release_date),
        bpm: t.bpm,
        key: t.key,
        year: t.year,
        tags: tags.as_ptr(),
        tag_count: tags.len(),
        sound: sound.unwrap_or_default(),
        has_sound: sound.is_some(),
        matched,
    }
}

/// The track that others are compared with.
pub struct Source<'a>(CRelated, PhantomData<&'a [i64]>);

impl<'a> Source<'a> {
    pub fn new(t: &Track, sound: Sound, tags: &'a [i64]) -> Source<'a> {
        // SAFETY: one of zeros is empty. The texts are copied; the tags stay for as long as this does.
        unsafe {
            let mut s = Source(zeroed(), PhantomData);
            related_start(&mut s.0, &given(t, sound, tags, false));
            s
        }
    }
    /// The scores of a track: rank, era, mood and association, each 0..1. Rank is 1 more for a pair the user registered as
    /// a good match, so that it is always above the rest.
    pub fn compare(&mut self, t: &Track, sound: Sound, tags: &[i64], matched: bool) -> [f64; 4] {
        // SAFETY: the texts and tags are there during the call.
        let s = unsafe { related_compare(&mut self.0, &given(t, sound, tags, matched)) };
        [s.rank, s.era, s.mood, s.association]
    }
}

impl Drop for Source<'_> {
    fn drop(&mut self) {
        // SAFETY: it is not used after this.
        unsafe { related_free(&mut self.0) }
    }
}

/// Spectral balance and dynamics of a track from its stored preview waveform (400 columns of
/// peak and RMS levels: full, low, mid, high).
pub fn sound(preview: &[u8]) -> Sound {
    let wave;
    let levels: &[u8] = match preview.len() {
        // Old previews stored display levels only. Use the same linear
        // approximation as the full waveform, including every column.
        1600 => {
            wave = crate::model::Waveform::from_bytes(preview);
            wave.frames.as_flattened()
        }
        3200 => preview,
        _ => return None,
    };
    let mut sound = [0.0; 4];
    // SAFETY: the levels are there during the call, and there is room for four numbers.
    unsafe { related_sound(levels.as_ptr(), levels.len() / 8, sound.as_mut_ptr()) }.then_some(sound)
}
