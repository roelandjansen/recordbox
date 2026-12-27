//! How the app read the tags of music files before it used the C library: with the crate lofty.

use crate::c_tags::Tags;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::prelude::{Accessor, ItemKey};
use std::path::Path;

/// None when lofty gives up, which it does for the whole file.
pub fn read_tags(path: &Path) -> Option<Tags> {
    std::panic::catch_unwind(|| read(path)).ok()?
}

fn read(path: &Path) -> Option<Tags> {
    let tagged = lofty::read_from_path(path).ok()?;
    let props = tagged.properties();
    let mut t = Tags {
        duration_ms: props.duration().as_millis() as u64,
        sample_rate: props.sample_rate().unwrap_or(0),
        bitrate: props.audio_bitrate().unwrap_or(0),
        bit_depth: props.bit_depth().unwrap_or(0) as u32,
        ..Default::default()
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else { return Some(t) };
    let g = |k: ItemKey| tag.get_string(&k).unwrap_or_default().to_string();
    // In the order of `TagText`.
    t.texts = [
        ItemKey::TrackTitle,
        ItemKey::TrackArtist,
        ItemKey::AlbumTitle,
        ItemKey::Genre,
        ItemKey::Comment,
        ItemKey::AlbumArtist,
        ItemKey::Label,
        ItemKey::Remixer,
        ItemKey::OriginalArtist,
        ItemKey::Composer,
        ItemKey::Lyricist,
        ItemKey::ContentGroup,
        ItemKey::TrackSubtitle,
        ItemKey::RecordingDate,
        ItemKey::Bpm,
        ItemKey::InitialKey,
    ]
    .map(g);
    t.year = tag.year().unwrap_or(0);
    t.track = tag.track().unwrap_or(0);
    t.disc = tag.disk().unwrap_or(0);
    t.picture = tag.pictures().first().filter(|p| !p.data().is_empty()).map(|p| (p.data().to_vec(), matches!(p.mime_type(), Some(lofty::picture::MimeType::Png))));
    Some(t)
}
