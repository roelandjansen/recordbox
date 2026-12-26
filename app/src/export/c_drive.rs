//! What the app does with a drive apart from exporting, by the C library (`c/src/contents.h`,
//! `c/src/change.h`): reads its library, recovers an interrupted change, removes playlists,
//! tracks and histories, and writes its settings.

use super::c_api::{self as c, given, same_path, Texts};
use super::device_library::*;
use super::settings::UsbSettings;
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashMap};
use std::ffi::{c_char, CStr, CString};
use std::mem::MaybeUninit;
use std::path::Path;
use std::ptr::{null, null_mut};

fn c_path(root: &Path) -> Result<CString> {
    use std::os::unix::ffi::OsStrExt;
    Ok(CString::new(root.as_os_str().as_bytes())?)
}

fn error_text(error: &[c_char]) -> String {
    // SAFETY: the library ends its messages with a NUL.
    unsafe { CStr::from_ptr(error.as_ptr()) }.to_string_lossy().into_owned()
}

/// SAFETY: `list` must have `len` items, or be NULL with none.
unsafe fn items<'a, T>(list: *const T, len: usize) -> &'a [T] {
    if len == 0 {
        return &[];
    }
    std::slice::from_raw_parts(list, len)
}

/// SAFETY: as for [`given`].
unsafe fn string(t: c::Text) -> String {
    given(t).into_owned()
}

// ------------------------------------------------------------------------------------------
// Reading
// ------------------------------------------------------------------------------------------

/// The My Tags of a library, and the key of each tag (not of the categories) by its id.
///
/// SAFETY: the library must be one that was read.
unsafe fn read_tags(from: &c::Library, lib: &mut DeviceLibrary) -> HashMap<u32, String> {
    let tags = items(from.tags, from.tag_count);
    let categories: HashMap<u32, String> = tags.iter().filter(|t| t.category).map(|t| (t.id, string(t.name))).collect();
    let keys: HashMap<u32, String> = tags.iter().filter(|t| !t.category).map(|t| (t.id, tag_key(categories.get(&t.parent).map_or("", String::as_str), &given(t.name)))).collect();
    for t in tags {
        let key = if t.category { string(t.name) } else { keys[&t.id].clone() };
        lib.tag_ids.insert(key, t.id);
    }
    let in_order = |category: Option<u32>| {
        let mut list: Vec<&c::LibTag> = tags.iter().filter(|t| if let Some(id) = category { !t.category && t.parent == id } else { t.category }).collect();
        list.sort_by_key(|t| t.pos);
        list
    };
    lib.tag_categories = in_order(None).iter().map(|t| (string(t.name), in_order(Some(t.id)).iter().map(|t| string(t.name)).collect())).collect();
    keys
}

/// SAFETY: the library must be one that was read.
unsafe fn track(t: &c::LibTrack, source: c::Text, tags: &HashMap<u32, String>) -> DevTrack {
    DevTrack {
        id: t.id,
        title: string(t.title),
        artist: string(t.artist),
        album: string(t.album),
        album_artist: string(t.album_artist),
        genre: string(t.genre),
        label: string(t.label),
        remixer: string(t.remixer),
        original_artist: string(t.original_artist),
        composer: string(t.composer),
        key_name: string(t.key),
        comment: string(t.comment),
        mix_name: string(t.mix_name),
        message: string(t.message),
        lyricist: string(t.lyricist),
        year: t.year,
        track_no: t.track_no,
        disc_no: t.disc_no,
        duration: t.duration,
        bpm100: t.bpm100,
        rating: t.rating,
        color: t.color,
        bitrate: t.bitrate,
        sample_rate: t.sample_rate,
        sample_depth: t.sample_depth,
        file_size: t.file_size,
        file_type: t.file_type,
        file_path: string(t.file_path),
        analyze_path: string(t.analyze_path),
        date_added: string(t.date_added),
        release_date: string(t.release_date),
        analyze_date: string(t.analyze_date),
        artwork_path: string(t.artwork_path),
        play_count: t.play_count,
        autoload: t.autoload,
        source: string(source),
        tags: items(t.tags, t.tag_count).iter().filter_map(|id| tags.get(id).cloned()).collect(),
        raw_head: vec![],
        raw_strings: vec![],
    }
}

/// SAFETY: the contents must be ones that were read.
unsafe fn library(contents: &c::Contents) -> DeviceLibrary {
    let from = &contents.lib;
    let mut lib = DeviceLibrary::default();
    let tags = read_tags(from, &mut lib);
    let sources = items(contents.sources, from.track_count);
    lib.tracks = items(from.tracks, from.track_count).iter().zip(sources).map(|(t, source)| (t.id, track(t, *source, &tags))).collect::<BTreeMap<_, _>>();
    lib.nodes = items(from.nodes, from.node_count).iter().map(|n| DevNode { id: n.id, parent: n.parent, name: string(n.name), folder: n.folder, seq: n.seq, entries: items(n.entries, n.entry_count).to_vec() }).collect();
    lib.histories = items(from.histories, from.history_count).iter().map(|h| DevHistory { id: h.id, name: string(h.name), entries: items(h.entries, h.entry_count).to_vec() }).collect();
    lib.device_name = string(from.device_name);
    if from.has_color_names {
        lib.color_names = from.color_names.iter().map(|n| string(*n)).collect();
    }
    if from.has_browse {
        let b = &from.browse;
        lib.browse = Some(UsbBrowse { categories: items(b.categories, b.category_count).to_vec(), sorts: items(b.sorts, b.sort_count).to_vec() }.normalized());
    }
    lib
}

/// The library on a drive; an empty one when there is none.
pub fn read_device(root: &Path) -> Result<DeviceLibrary> {
    let path = c_path(root)?;
    let mut contents = Box::new(MaybeUninit::<c::Contents>::zeroed());
    // SAFETY: contents of zeros are valid, and are used only until they are freed.
    unsafe {
        let ok = c::contents_read(contents.as_mut_ptr(), path.as_ptr());
        let contents = contents.assume_init_mut();
        let result = if ok { Ok(library(contents)) } else { Err(anyhow!(error_text(&contents.error))) };
        c::contents_free(contents);
        result
    }
}

/// Finishes or undoes an export or another change that did not complete, from the journal on the
/// drive. Returns what was done, or None when there was nothing to recover. When it was not
/// possible the journal stays, so it is tried again; until then, a change says so.
pub fn recover_device(root: &Path) -> Option<String> {
    let path = c_path(root).ok()?;
    // SAFETY: the path ends with a NUL.
    let done = match unsafe { c::drive_recover(path.as_ptr()) } {
        c::DRIVE_FINISHED => "An export to this device that was interrupted has been completed.",
        c::DRIVE_UNDONE => "An export to this device that was interrupted has been undone; the device is as it was before.",
        _ => return None,
    };
    Some(done.to_string())
}

// ------------------------------------------------------------------------------------------
// Changing
// ------------------------------------------------------------------------------------------

/// What to change on a drive; what is not given stays as it is. Ids are the ones on the drive.
#[derive(Default)]
pub struct DriveChange<'a> {
    /// Playlists and folders to remove, with everything in them.
    pub remove_nodes: &'a [u32],
    /// Also their tracks, when these are in no other playlist.
    pub delete_unreferenced: bool,
    /// Tracks to remove, also from playlists and histories, with their files.
    pub remove_tracks: &'a [u32],
    pub remove_histories: &'a [u32],
    pub settings: Option<&'a UsbSettings>,
    pub browse: Option<&'a UsbBrowse>,
    pub device_name: Option<&'a str>,
    /// The names of all eight colours.
    pub color_names: Option<&'a [String; 8]>,
}

/// Changes a drive in one journaled step: all of it happens, or nothing. A step that is cut short
/// by a crash or a pulled drive is finished or undone the next time the drive is seen. Files are
/// not deleted on a drive that also has a OneLibrary catalogue, which may still use them. Returns
/// how many tracks were removed.
pub fn change_drive(root: &Path, change: &DriveChange) -> Result<usize> {
    if !root.is_dir() {
        return Err(anyhow!("The device is not available"));
    }
    let path = c_path(root)?;
    let mut texts = Texts::default();
    let settings = change.settings.map(c::settings);
    let browse = change.browse.map(|b| c::LibBrowse { categories: b.categories.as_ptr(), category_count: b.categories.len(), sorts: b.sorts.as_ptr(), sort_count: b.sorts.len() });
    let device_name = change.device_name.map(|n| texts.add(n));
    let color_names = change.color_names.map(|names| names.each_ref().map(|n| texts.add(n)));
    let request = c::ChangeRequest {
        root: path.as_ptr(),
        nodes: change.remove_nodes.as_ptr(),
        node_count: change.remove_nodes.len(),
        remove_unused: change.delete_unreferenced,
        tracks: change.remove_tracks.as_ptr(),
        track_count: change.remove_tracks.len(),
        histories: change.remove_histories.as_ptr(),
        history_count: change.remove_histories.len(),
        settings: settings.as_ref().map_or(null(), |s| s as *const _),
        browse: browse.as_ref().map_or(null(), |b| b as *const _),
        device_name: device_name.as_ref().map_or(null(), |t| t as *const _),
        color_names: color_names.as_ref().map_or(null(), |n| n.as_ptr()),
        paths: c::PathRule { same: Some(same_path), context: null_mut() },
    };
    let mut report = Box::new(MaybeUninit::<c::ChangeReport>::zeroed());
    // SAFETY: a report of zeros is a valid one. All the request points to lives until the end of
    // this function.
    let (ok, report) = unsafe { (c::change_run(report.as_mut_ptr(), &request), report.assume_init_ref()) };
    if ok {
        return Ok(report.removed_tracks);
    }
    let why = error_text(&report.error);
    Err(match report.problem {
        c::CHANGE_UNREADABLE => anyhow!("Device library is corrupted ({why}). Nothing was changed."),
        c::CHANGE_NO_HISTORY => anyhow!("That history is no longer on the device."),
        _ => anyhow!(why),
    })
}

/// Remove a playlist/folder from the device library (and optionally its tracks that no other
/// playlist uses, with their audio, analysis and artwork files and history entries).
pub fn remove_node(root: &Path, node_id: u32, delete_tracks: bool) -> Result<()> {
    change_drive(root, &DriveChange { remove_nodes: &[node_id], delete_unreferenced: delete_tracks, ..Default::default() }).map(|_| ())
}

/// Delete tracks from the device: rows, playlist and history entries, and their files.
pub fn delete_tracks(root: &Path, ids: &[u32]) -> Result<usize> {
    change_drive(root, &DriveChange { remove_tracks: ids, ..Default::default() })
}

/// Remove a play history and its entries from the device.
pub fn delete_history(root: &Path, history_id: u32) -> Result<()> {
    change_drive(root, &DriveChange { remove_histories: &[history_id], ..Default::default() }).map(|_| ())
}
