//! The app's own notes on a drive about the drive itself (`c/src/notes.h`): its colour in the app,
//! the playlists it is kept in sync with, and what the playlists on it were made from.

use super::c_anlz::items;
use super::c_api::{self as c, given, text};
use super::c_drive::c_path;
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::mem::zeroed;
use std::path::Path;

/// Recordbox's own per-device properties (`/.Recordbox/props.json`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceProps {
    /// Background Color: 0 Default Color, 1–8 Pink … Purple. The standard device library
    /// (export.pdb, DEVSETTING.DAT) has no field for it; rekordbox keeps it in OneLibrary's
    /// `property.backGroundColorType`, which Recordbox does not write. Kept here so the
    /// choice travels with the drive and colours its row in Recordbox.
    pub bg_color: u8,
}

/// Which library playlists a device is kept in sync with (`/.Recordbox/sync.json`).
#[derive(Clone, Debug, PartialEq)]
pub struct SyncConfig {
    /// "All playlists" (true) or "Selected playlists".
    pub all: bool,
    /// Library IDs of the ticked playlists and folders.
    pub playlists: Vec<i64>,
    /// "Automatic synchronization": offered each time the device is connected.
    pub auto: bool,
    /// "including cue points": tracks already on the device get the library's cues again.
    pub cues: bool,
    /// The library (computer) this device is synchronised with.
    pub library: String,
}

impl Default for SyncConfig {
    fn default() -> Self {
        SyncConfig { all: false, playlists: vec![], auto: false, cues: true, library: String::new() }
    }
}

fn written(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(anyhow!("the notes on the device could not be written"))
    }
}

pub fn read_props(root: &Path) -> DeviceProps {
    // SAFETY: the path ends with a NUL.
    DeviceProps { bg_color: c_path(root).map_or(0, |root| unsafe { c::notes_background(root.as_ptr()) }) }
}

pub fn write_props(root: &Path, p: &DeviceProps) -> Result<()> {
    let root = c_path(root)?;
    // SAFETY: the path ends with a NUL.
    written(unsafe { c::notes_set_background(root.as_ptr(), p.bg_color) })
}

/// The selection on the drive; None without a note, or with a damaged one.
pub fn read_sync(root: &Path) -> Option<SyncConfig> {
    let root = c_path(root).ok()?;
    // SAFETY: a note of zeros is a valid one, and is used only until it is freed.
    unsafe {
        let mut note: c::SyncNote = zeroed();
        let config = c::notes_sync(&mut note, root.as_ptr()).then(|| SyncConfig {
            all: note.all,
            playlists: items(note.playlists, note.playlist_count).to_vec(),
            auto: note.automatic,
            cues: note.cues,
            library: given(note.library).into_owned(),
        });
        c::notes_free_sync(&mut note);
        config
    }
}

pub fn write_sync(root: &Path, config: &SyncConfig) -> Result<()> {
    let root = c_path(root)?;
    let note = c::SyncNote {
        all: config.all,
        playlists: config.playlists.as_ptr(),
        playlist_count: config.playlists.len(),
        cues: config.cues,
        automatic: config.auto,
        library: text(&config.library),
    };
    // SAFETY: the note is only read, and what it points to lives until the end of this function.
    written(unsafe { c::notes_set_sync(root.as_ptr(), &note) })
}

/// Which device node each library playlist/folder became (library ID -> device node ID).
pub fn read_node_record(root: &Path) -> HashMap<i64, u32> {
    let Ok(root) = c_path(root) else { return HashMap::new() };
    let mut count = 0;
    // SAFETY: the list has `count` items, and is used only until it is freed.
    unsafe {
        let list = c::notes_links(root.as_ptr(), &mut count);
        let links = items(list, count).iter().map(|l| (l.id, l.node)).collect();
        c::free(list.cast());
        links
    }
}

/// Whether the drive has any of the files "Delete My Settings" removes.
pub fn has_my_settings(root: &Path) -> bool {
    // SAFETY: the path ends with a NUL.
    c_path(root).is_ok_and(|root| unsafe { c::contents_has_settings(root.as_ptr()) })
}
