//! What a music file says about itself, read by the C library (`c/src/tags.h`).

use super::c_api::{self as c, given};
use super::c_drive::c_path;
use std::mem::zeroed;
use std::path::Path;

/// `enum tag_text`: the place of each text in `Tags`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TagText {
    Title,
    Artist,
    Album,
    Genre,
    Comment,
    AlbumArtist,
    Label,
    Remixer,
    OriginalArtist,
    Composer,
    Lyricist,
    Grouping,
    MixName,
    Date,
    Bpm,
    Key,
}

pub const TAG_TEXTS: usize = TagText::Key as usize + 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    /// Empty where the file has none.
    pub texts: [String; TAG_TEXTS],
    /// 0 when unknown, as all numbers here.
    pub year: u32,
    pub track: u32,
    pub disc: u32,
    /// The first picture, and whether it is a PNG file.
    pub picture: Option<(Vec<u8>, bool)>,
    pub duration_ms: u64,
    pub sample_rate: u32,
    /// kbit/s
    pub bitrate: u32,
    pub bit_depth: u32,
}

impl Tags {
    pub fn text(&self, kind: TagText) -> &str {
        &self.texts[kind as usize]
    }
}

/// None when it is not a music file of a kind the library knows, or it cannot be read.
pub fn read_tags(path: &Path) -> Option<Tags> {
    let path = c_path(path).ok()?;
    // SAFETY: a struct of zeros is a valid one, and is used only until it is freed.
    unsafe {
        let mut t: c::SongTags = zeroed();
        let tags = c::tags_load(&mut t, path.as_ptr()).then(|| Tags {
            texts: std::array::from_fn(|i| given(c::Text { s: t.texts[i].data.cast(), len: t.texts[i].len }).into_owned()),
            year: t.year,
            track: t.track,
            disc: t.disc,
            picture: (t.picture.len > 0).then(|| (std::slice::from_raw_parts(t.picture.data, t.picture.len).to_vec(), t.png)),
            duration_ms: t.duration_ms,
            sample_rate: t.sample_rate,
            bitrate: t.bitrate,
            bit_depth: t.bit_depth,
        });
        c::tags_free(&mut t);
        tags
    }
}
