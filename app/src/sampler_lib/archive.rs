//! Packs of samples, through the C library (`c/src/pack.h`).

use super::{Pack, PackList, PackTrack};
use crate::db::c_write::{call, path_text};
use crate::export::c_api::{buf_free, given, Buf, Text};
use crate::export::anlz;
use std::ffi::OsStr;
use std::mem::zeroed;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

#[repr(C)]
pub(crate) struct CPackTrack {
    pub id: i64,
    pub mode: i64,
    pub bpm: f64,
    pub has_bpm: bool,
    pub location: Text,
    pub grid: Text,
}

#[repr(C)]
pub(crate) struct CPackList {
    pub name: Text,
    pub attr: i64,
    pub seq: i64,
    pub parent: i64,
}

#[repr(C)]
pub(crate) struct CPackMember {
    pub list: usize,
    pub track: i64,
}

#[repr(C)]
pub(crate) struct CPack {
    pub tracks: *const CPackTrack,
    pub track_count: usize,
    pub lists: *const CPackList,
    pub list_count: usize,
    pub members: *const CPackMember,
    pub member_count: usize,
    pub folder: Buf,
    pub texts: Buf,
    pub grids: Buf,
    pub memory: [Buf; 3],
}

extern "C" {
    fn pack_free(p: *mut CPack);
    #[cfg(test)]
    fn pack_read_list(xml: Text, p: *mut CPack) -> bool;
    fn pack_unpack(archive: Text, to: Text, own_folder: bool, p: *mut CPack, error: *mut Buf) -> bool;
    fn pack_sample_path(folder: Text, location: Text, path: *mut Buf) -> bool;
}

/// SAFETY: `count` of them have to be there as long as the list is used.
unsafe fn list<'a, T>(first: *const T, count: usize) -> &'a [T] {
    if count == 0 { &[] } else { std::slice::from_raw_parts(first, count) }
}

/// SAFETY: the pack is one that the C library read, and is not freed yet.
unsafe fn copy(p: &CPack) -> Pack {
    let mut pack = Pack::default();
    for t in list(p.tracks, p.track_count) {
        pack.tracks.push(PackTrack { id: t.id, location: given(t.location).into_owned(), mode: t.mode, bpm: t.has_bpm.then_some(t.bpm) });
        let grid = anlz::read_grid(&[], list(t.grid.s.cast(), t.grid.len));
        if let Some(json) = grid.and_then(|g| crate::db::c_stored::encode_grid(&g).ok()) {
            pack.grids.insert(t.id, json);
        }
    }
    for l in list(p.lists, p.list_count) {
        pack.lists.push(PackList { name: given(l.name).into_owned(), attr: l.attr, seq: l.seq, parent: usize::try_from(l.parent).ok(), keys: vec![] });
    }
    for m in list(p.members, p.member_count) {
        pack.lists[m.list].keys.push(m.track);
    }
    pack
}

/// Reads `sampler_pack.xml`.
#[cfg(test)]
pub(crate) fn read_list(xml: &str) -> Pack {
    // SAFETY: a pack of zeros is an empty one; it is copied before it is freed.
    unsafe {
        let mut p: CPack = zeroed();
        assert!(pack_read_list(crate::export::c_api::text(xml), &mut p));
        let pack = copy(&p);
        pack_free(&mut p);
        pack
    }
}

/// The folder with the samples, and what is in the pack. Without `factory` they get a folder of their own in
/// `destination`; else that is their folder, in which only the samples that are missing are added.
pub(super) fn unpack(path: &Path, destination: &Path, factory: bool) -> Result<(PathBuf, Pack), String> {
    // SAFETY: as above.
    unsafe {
        let mut p: CPack = zeroed();
        let done = call(null_mut(), |_, e| pack_unpack(path_text(path), path_text(destination), !factory, &mut p, e));
        let result = done.map(|()| (PathBuf::from(OsStr::from_bytes(list(p.folder.data, p.folder.len))), copy(&p)));
        pack_free(&mut p);
        result
    }
}

pub(crate) fn factory(pack: &Path, dir: &Path) -> Result<Pack, String> {
    unpack(pack, dir, true).map(|(_, p)| p)
}

/// The path of a sample of a pack. None when there is no file, or when there is a link on the way to it.
pub(super) fn sample_path(dir: &Path, name: &str) -> Option<PathBuf> {
    // SAFETY: a buffer of zeros is an empty one; its bytes are copied before it is freed.
    unsafe {
        let mut path: Buf = zeroed();
        let found = pack_sample_path(path_text(dir), crate::export::c_api::text(name), &mut path).then(|| PathBuf::from(OsStr::from_bytes(list(path.data, path.len))));
        buf_free(&mut path);
        found
    }
}
