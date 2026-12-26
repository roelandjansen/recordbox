//! Drives as the app read and changed them in Rust before it used the C library: the journal, and
//! removing playlists, tracks and histories, cues changed on a player and unused files. The reference for tests/parity.sh, and for tests of the
//! app that need a drive with something special on it.

use super::device_library::*;
pub(crate) use super::files::*;
use super::old_anlz as anlz;
use super::names::{anlz_base, path_key};
use super::old_library::*;
use super::usb::{has_onelibrary, pdb_path, ANLZ_EXTS};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Drives written before the rename keep Recordbox's own data in `/.PrepDeck`: it moves to
/// `/.Recordbox` (journal, backups, sidecar and cue record included) the first time the drive
/// is read or written.
pub fn migrate_app_dir(root: &Path) {
    let (old, new) = (root.join(".PrepDeck"), root.join(".Recordbox"));
    if !new.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &new);
        sync_dir(root);
    }
}

/// Files this export created. Unless the export commits, they are removed again, so a
/// stopped or failed export leaves the drive as it was.
/// Export journal on the drive (`/.Recordbox/journal/journal.log`): every file this export
/// creates ("C" lines) and, before an existing file is overwritten, a durable copy of its old
/// bytes ("R" lines). "P" is written once both new databases are fully on the drive. An
/// export that fails is undone from it at once; one cut short by a crash, power loss or the
/// drive being pulled is undone (before "P") or finished (after "P") by [`recover_device`]
/// the next time the drive is seen.
pub(crate) struct Created {
    root: PathBuf,
    dir: PathBuf,
    log: Option<std::fs::File>,
    files: Vec<PathBuf>,
    /// Existing files this export overwrote, with the journal copy of their previous bytes.
    replaced: Vec<(PathBuf, PathBuf)>,
    publishing: bool,
    committed: bool,
    /// Files to delete after publication ("D" lines).
    doomed: Vec<PathBuf>,
}

/// Delete a file and then any folders it leaves empty (never the drive's top-level ones).
pub(crate) fn remove_file_and_empty_dirs(root: &Path, f: &Path) {
    if !f.starts_with(root) || std::fs::remove_file(f).is_err() {
        return;
    }
    let keep = [root.to_path_buf(), root.join("Contents"), root.join("PIONEER"), root.join(".PIONEER"), root.join("PIONEER").join("USBANLZ"), root.join("PIONEER").join("Artwork"), root.join(".Recordbox")];
    let mut dir = f.parent().map(Path::to_path_buf);
    while let Some(d) = dir {
        if keep.contains(&d) || !d.starts_with(root) || std::fs::remove_dir(&d).is_err() {
            break;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
}

impl Created {
    pub(crate) fn begin(root: &Path) -> Result<Created> {
        let dir = journal_dir(root);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let log = std::fs::File::create(dir.join("journal.log"))?;
        let mut c = Created { root: root.to_path_buf(), dir, log: Some(log), files: vec![], replaced: vec![], publishing: false, committed: false, doomed: vec![] };
        c.line("B", true)?;
        Ok(c)
    }
    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.root).unwrap_or(p).to_string_lossy().to_string()
    }
    /// Paths come from the databases on the drive too, which anyone can have written.
    fn on_drive(&self, p: &Path) -> bool {
        p.strip_prefix(&self.root).ok().and_then(Path::to_str).and_then(|rel| listed_file(&self.root, rel)).is_some()
    }
    fn line(&mut self, l: &str, sync: bool) -> Result<()> {
        use std::io::Write;

        if let Some(f) = self.log.as_mut() {
            writeln!(f, "{l}")?;
            if sync {
                f.sync_all()?;
            }
        }
        Ok(())
    }
    /// A new file this export is about to write.
    pub(crate) fn note_created(&mut self, p: &Path) -> Result<()> {
        if !self.on_drive(p) {
            return Err(anyhow!("{} is not a file on the device", p.display()));
        }
        self.files.push(p.to_path_buf());
        let l = format!("C\t{}", self.rel(p));
        // Durable before the file exists, so a crash can't leave an unlisted file.
        self.line(&l, true)
    }
    /// About to write `p`: keep a durable copy of what is there now, or note it as new.
    pub(crate) fn will_replace(&mut self, p: &Path) -> Result<()> {
        if !self.on_drive(p) {
            return Err(anyhow!("{} is not a file on the device", p.display()));
        }
        if !p.is_file() {
            return self.note_created(p);
        }
        let backup = self.dir.join(format!("r{}", self.replaced.len()));
        std::fs::copy(p, &backup)?;
        std::fs::File::options().write(true).open(&backup)?.sync_all()?;
        let l = format!("R\t{}\t{}", self.rel(p), backup.file_name().unwrap_or_default().to_string_lossy());
        self.line(&l, true)?;
        self.replaced.push((p.to_path_buf(), backup));
        Ok(())
    }
    /// A file to delete once the new databases are published (a removed track's audio,
    /// analysis and artwork). Listed durably first, so the deletion is finished after a crash.
    pub(crate) fn will_delete(&mut self, p: &Path) -> Result<()> {
        if !self.on_drive(p) {
            return Ok(());
        }
        let l = format!("D\t{}", self.rel(p));
        self.doomed.push(p.to_path_buf());
        self.line(&l, true)
    }
    /// Both new databases are on the drive: from here on the export is finished, not undone.
    pub(crate) fn publishing(&mut self) -> Result<()> {
        self.line("P", true)?;
        self.publishing = true;
        Ok(())
    }
    pub(crate) fn finish(&mut self) {
        for f in std::mem::take(&mut self.doomed) {
            remove_file_and_empty_dirs(&self.root, &f);
        }
        self.committed = true;
        self.log = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Drop for Created {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        self.log = None;
        let _ = recover_device(&self.root);
    }
}

/// The file a journal line names, when it is on the drive. The journal comes from whoever wrote
/// the drive: a line must not reach the computer's own files, by an absolute path, by ".." or
/// through a link on the drive.
fn listed_file(root: &Path, rel: &str) -> Option<PathBuf> {
    use std::path::Component;
    let p = Path::new(rel);
    if p.file_name().is_none() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    let full = root.join(p);
    let folder = full.ancestors().skip(1).find(|d| d.symlink_metadata().is_ok())?;
    let real = folder.canonicalize().ok()?;
    real.starts_with(root.canonicalize().ok()?).then_some(full)
}

/// Finish or undo an export that did not complete, from the drive's journal. Returns what was
/// done, or None when there was nothing to recover.
pub fn recover_device(root: &Path) -> Option<String> {
    migrate_app_dir(root);
    let dir = journal_dir(root);
    listed_file(root, ".Recordbox/journal/journal.log")?;
    let text = std::fs::read_to_string(dir.join("journal.log")).ok()?;
    // A last line without its end was cut off: its step was not made, and its name could be the
    // one of another file.
    let text = &text[..text.rfind('\n').map_or(0, |n| n + 1)];
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    let rb = root.join("PIONEER").join("rekordbox");
    let msg = if lines.iter().any(|l| l[0] == "P") {
        for f in ["export.pdb", "exportExt.pdb"] {
            if tmp_for(&rb.join(f)).exists() {
                let _ = publish_tmp(&rb.join(f));
            }
        }
        // Deletions the change had listed (files of removed tracks) are carried out.
        for l in &lines {
            if let ["D", path] = l.as_slice() {
                if let Some(p) = listed_file(root, path) {
                    remove_file_and_empty_dirs(root, &p);
                }
            }
        }
        "An export to this device that was interrupted has been completed."
    } else {
        for l in lines.iter().rev() {
            match l.as_slice() {
                ["R", path, backup] => {
                    let saved = dir.join(Path::new(backup).file_name().unwrap_or_default());
                    let is_file = saved.symlink_metadata().is_ok_and(|m| m.is_file());
                    if let (Some(p), true, Ok(b)) = (listed_file(root, path), is_file, std::fs::read(&saved)) {
                        let _ = write_atomic(&p, &b);
                    }
                }
                ["C", path] => {
                    let Some(p) = listed_file(root, path) else { continue };
                    let _ = std::fs::remove_file(&p);
                    // Folders this export created and left empty go too (never the top ones).
                    let mut dir = p.parent().map(Path::to_path_buf);
                    while let Some(d) = dir {
                        if d == root || d == root.join("Contents") || d == root.join("PIONEER") || d == root.join(".Recordbox") || !d.starts_with(root) || std::fs::remove_dir(&d).is_err() {
                            break;
                        }
                        dir = d.parent().map(Path::to_path_buf);
                    }
                }
                _ => {}
            }
            // Half-written replacements of any listed file.
            if let Some(p) = l.get(1).and_then(|path| listed_file(root, path)) {
                let _ = std::fs::remove_file(tmp_for(&p));
            }
        }
        for f in ["export.pdb", "exportExt.pdb"] {
            let _ = std::fs::remove_file(tmp_for(&rb.join(f)));
        }
        "An export to this device that was interrupted has been undone; the device is as it was before."
    };
    let _ = std::fs::remove_dir_all(&dir);
    Some(msg.to_string())
}

/// Copy the drive's current databases to /.Recordbox/backup before they are replaced,
/// keeping the five most recent copies.
pub(crate) fn backup_device_db(root: &Path) {
    let src = root.join("PIONEER").join("rekordbox");
    if !src.join("export.pdb").exists() {
        return;
    }
    let dir = root.join(".Recordbox").join("backup");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    for f in ["export.pdb", "exportExt.pdb"] {
        if src.join(f).exists() {
            let _ = std::fs::copy(src.join(f), dir.join(format!("{stamp}-{f}")));
        }
    }
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut stamps: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_string_lossy().split('-').take(2).collect::<Vec<_>>().join("-").into()).collect();
        stamps.sort();
        stamps.dedup();
        while stamps.len() > 5 {
            let old = stamps.remove(0);
            for f in ["export.pdb", "exportExt.pdb"] {
                let _ = std::fs::remove_file(dir.join(format!("{old}-{f}")));
            }
        }
    }
}

/// Copy a media file to the drive via a temporary name, flush it to the device and check
/// that the full length arrived before giving it its final name.
pub(crate) fn copy_durable(src: &Path, dest: &Path, created: &mut Created) -> Result<()> {
    let tmp = dest.with_file_name(format!("{}.part", dest.file_name().unwrap_or_default().to_string_lossy()));
    created.note_created(&tmp)?;
    let n = std::fs::copy(src, &tmp)?;
    std::fs::File::options().write(true).open(&tmp)?.sync_all()?;
    let want = std::fs::metadata(src)?.len();
    if n != want || std::fs::metadata(&tmp)?.len() != want {
        return Err(anyhow!("copy of {} is incomplete ({n} of {want} bytes)", src.display()));
    }
    // Byte-for-byte check of what reached the drive.
    if sha256_file(src)? != sha256_file(&tmp)? {
        return Err(anyhow!("copy of {} does not match the original; the drive may be failing", src.display()));
    }
    // An existing file (a changed track copied again) is kept in the journal until the export
    // commits; a new one is listed so an undone export removes it.
    created.will_replace(dest)?;
    std::fs::rename(&tmp, dest)?;
    if let Some(p) = dest.parent() {
        sync_dir(p);
    }
    Ok(())
}

/// Write both databases under the export's journal: fully written and flushed, then "P",
/// then the two renames.
pub(crate) fn write_device_journaled(root: &Path, lib: &DeviceLibrary, created: &mut Created) -> Result<()> {
    let dir = root.join("PIONEER").join("rekordbox");
    std::fs::create_dir_all(&dir)?;
    let main = try_build_export_pdb(lib)?;
    let check = parse_pdb(main.clone())?;
    if check.tracks.len() != lib.tracks.len() {
        return Err(anyhow!("internal check failed: wrote {} tracks, read back {}", lib.tracks.len(), check.tracks.len()));
    }
    let ext = try_build_export_ext(lib)?;
    write_tmp(&dir.join("export.pdb"), &main)?;
    write_tmp(&dir.join("exportExt.pdb"), &ext)?;
    created.publishing()?;
    publish_tmp(&dir.join("export.pdb"))?;

    publish_tmp(&dir.join("exportExt.pdb"))?;
    Ok(())
}

fn sidecar_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("device.json")
}

pub fn read_device(root: &Path) -> Result<DeviceLibrary> {
    migrate_app_dir(root);
    let p = pdb_path(root);
    if !p.exists() {
        return Ok(DeviceLibrary::default());
    }
    let mut lib = parse_pdb(std::fs::read(&p)?)?;
    // Sources recorded by this app (so re-exports update instead of duplicating).
    if let Ok(s) = std::fs::read_to_string(sidecar_path(root)) {
        if let Ok(m) = serde_json::from_str::<HashMap<String, String>>(&s) {
            for t in lib.tracks.values_mut() {
                if let Some(src) = m.get(&t.file_path) {
                    t.source = src.clone();
                }
            }
        }
    }
    let ext = root.join("PIONEER").join("rekordbox").join("exportExt.pdb");
    if let Ok(b) = std::fs::read(ext) {
        read_ext_tags(b, &mut lib).map_err(|e| anyhow!("exportExt.pdb: {e}"))?;
    }
    Ok(lib)
}

/// Remove nodes and everything under them; returns the tracks their playlists held.
pub fn drop_nodes(lib: &mut DeviceLibrary, ids: &[u32]) -> Vec<u32> {
    let mut doomed: Vec<u32> = ids.to_vec();
    let mut i = 0;
    while i < doomed.len() {
        let p = doomed[i];
        let kids: Vec<u32> = lib.nodes.iter().filter(|n| n.parent == p && !doomed.contains(&n.id)).map(|n| n.id).collect();
        doomed.extend(kids);
        i += 1;
    }
    let mut tracks: Vec<u32> = lib.nodes.iter().filter(|n| doomed.contains(&n.id)).flat_map(|n| n.entries.clone()).collect();
    tracks.sort_unstable();
    tracks.dedup();
    lib.nodes.retain(|n| !doomed.contains(&n.id));
    // Sequence numbers of the remaining siblings close up.
    let parents: std::collections::BTreeSet<u32> = lib.nodes.iter().map(|n| n.parent).collect();
    for p in parents {
        let mut sibs: Vec<(u32, u32)> = lib.nodes.iter().filter(|n| n.parent == p).map(|n| (n.seq, n.id)).collect();
        sibs.sort();
        for (k, (_, id)) in sibs.into_iter().enumerate() {
            if let Some(n) = lib.nodes.iter_mut().find(|n| n.id == id) {
                n.seq = k as u32;
            }
        }
    }
    tracks
}

/// Take tracks out of the device library altogether: their rows, their places in playlists
/// and in play histories (rekordbox removes history memberships and renumbers the rest:
/// rekordbox-rea reports/usb-single-track-removal.md). Returns the files to delete once the
/// new databases are published: audio, analysis files, and artwork no remaining track shows.
/// Nothing is listed for a drive that also has a OneLibrary catalogue, which Recordbox can't
/// read and which may still use the files.
pub fn remove_tracks(lib: &mut DeviceLibrary, root: &Path, ids: &[u32]) -> Vec<PathBuf> {
    let mut gone: Vec<PathBuf> = vec![];
    let mut art: Vec<String> = vec![];
    for id in ids {
        let Some(dt) = lib.tracks.remove(id) else { continue };
        if !dt.file_path.is_empty() {
            gone.push(root.join(dt.file_path.trim_start_matches('/')));
        }
        if let Some(base) = anlz_base(&dt.analyze_path) {
            let b = root.join(base.trim_start_matches('/'));
            for e in ANLZ_EXTS {
                gone.push(b.with_extension(e));
            }
        }
        if !dt.artwork_path.is_empty() {
            art.push(dt.artwork_path);
        }
    }
    for n in lib.nodes.iter_mut() {
        n.entries.retain(|t| !ids.contains(t));
    }
    for h in lib.histories.iter_mut() {
        h.entries.retain(|t| !ids.contains(t));
    }
    art.sort();
    art.dedup();
    for a in art {
        if !lib.tracks.values().any(|t| t.artwork_path == a) && (a.starts_with("/PIONEER/Artwork/") || a.starts_with("/.PIONEER/Artwork/")) {
            let p = root.join(a.trim_start_matches('/'));
            if let (Some(stem), Some(ext)) = (p.file_stem().map(|x| x.to_string_lossy().to_string()), p.extension().map(|x| x.to_string_lossy().to_string())) {
                gone.push(p.with_file_name(format!("{stem}_m.{ext}")));
            }
            gone.push(p);
        }
    }
    // A file another remaining row still points at stays.
    let used: std::collections::HashSet<String> = lib.tracks.values().map(|t| path_key(&t.file_path)).collect();
    gone.retain(|f| !used.contains(&path_key(&format!("/{}", f.strip_prefix(root).unwrap_or(f).to_string_lossy()))));
    if has_onelibrary(root) {
        gone.clear();
    }
    gone
}

/// Change the device library in one journaled step: `change` edits the library read from the
/// drive and returns the files to delete afterwards. The databases are published first and
/// the files deleted only then; the deletions are listed in the journal ("D" lines), so one
/// cut short by a crash or a pulled drive is finished the next time the drive is seen, and an
/// interruption before publication changes nothing.
pub fn change_device(root: &Path, change: impl FnOnce(&mut DeviceLibrary) -> Result<Vec<PathBuf>>) -> Result<DeviceLibrary> {
    change_device_with(root, |lib| Ok((change(lib)?, vec![])))
}

/// [`change_device`] that also writes files (player settings) inside the same journal:
/// `change` returns (files to delete afterwards, files to write as (path, bytes)). The files
/// are written before the databases are published and restored if the change is undone.
pub fn change_device_with(root: &Path, change: impl FnOnce(&mut DeviceLibrary) -> Result<(Vec<PathBuf>, Vec<(PathBuf, Vec<u8>)>)>) -> Result<DeviceLibrary> {
    if !root.is_dir() {
        return Err(anyhow!("The device is not available"));
    }
    recover_device(root);
    let mut lib = read_device(root).map_err(|e| anyhow!("Device library is corrupted ({e}). Nothing was changed."))?;
    let (gone, write) = change(&mut lib)?;
    let mut created = Created::begin(root)?;
    backup_device_db(root);
    for (p, bytes) in &write {
        if !p.starts_with(root) {
            return Err(anyhow!("{} is not on the device", p.display()));
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        created.will_replace(p)?;
        write_atomic(p, bytes)?;
    }
    for f in &gone {
        created.will_delete(f)?;
    }
    write_device_journaled(root, &lib, &mut created)?;
    created.finish();
    Ok(lib)
}

/// Remove a playlist/folder from the device library (and optionally its tracks that no other
/// playlist uses, with their audio, analysis and artwork files and history entries).
pub fn remove_node(root: &Path, node_id: u32, delete_tracks: bool) -> Result<()> {
    change_device(root, |lib| {
        let removed = drop_nodes(lib, &[node_id]);
        if !delete_tracks {
            return Ok(vec![]);
        }
        let gone: Vec<u32> = removed.into_iter().filter(|t| !lib.nodes.iter().any(|n| n.entries.contains(t))).collect();
        Ok(remove_tracks(lib, root, &gone))
    })
    .map(|_| ())
}

/// Delete tracks from the device: rows, playlist and history entries, and their files.
pub fn delete_tracks(root: &Path, ids: &[u32]) -> Result<usize> {
    let mut n = 0;
    change_device(root, |lib| {
        n = ids.iter().filter(|i| lib.tracks.contains_key(i)).count();
        Ok(remove_tracks(lib, root, ids))
    })?;
    Ok(n)
}

/// Remove a play history (table 11) and its entries (table 12) from the device.
pub fn delete_history(root: &Path, history_id: u32) -> Result<()> {
    change_device(root, |lib| {
        if !lib.histories.iter().any(|h| h.id == history_id) {
            return Err(anyhow!("That history is no longer on the device."));
        }
        lib.histories.retain(|h| h.id != history_id);
        Ok(vec![])
    })
    .map(|_| ())
}

// What the app did itself, before the C library had it: cues changed on a player, unused files.

/// Tracks on the drive whose cues changed since Recordbox exported them.
pub fn player_cue_edits(root: &Path, lib: &DeviceLibrary) -> Vec<super::c_drive::PlayerCueEdit> {
    let record = read_cue_record(root);
    // An edit made on a player rewrites the analysis file, so only files newer than the record
    // (with FAT's 2-second timestamp resolution as margin) need reading.
    let since = std::fs::metadata(cue_record_path(root)).and_then(|m| m.modified()).ok().map(|t| t + std::time::Duration::from_secs(2));
    let newer = |p: &Path| match (since, std::fs::metadata(p).and_then(|m| m.modified())) {
        (Some(s), Ok(m)) => m > s,
        _ => true,
    };
    let mut out = vec![];
    for t in lib.tracks.values() {
        let Some(exported) = record.get(&t.file_path) else { continue };
        let Some(base) = anlz_base(&t.analyze_path) else { continue };
        let b = root.join(base.trim_start_matches('/'));
        if !newer(&b.with_extension("EXT")) && !newer(&b.with_extension("DAT")) {
            continue;
        }
        let ext = anlz::read_section_list(&b.with_extension("EXT"));
        let dat = anlz::read_section_list(&b.with_extension("DAT"));
        if ext.is_empty() && dat.is_empty() {
            continue;
        }
        let cues = anlz::parse_cues(&ext, &dat);
        let now = anlz::cue_fingerprint(&cues);
        if &now != exported {
            out.push(super::c_drive::PlayerCueEdit { file_path: t.file_path.clone(), source: t.source.clone(), title: t.title.clone(), artist: t.artist.clone(), cues, exported: exported.clone(), now });
        }
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// Files in the drive's music, analysis and artwork folders that no track in its library uses
/// (left behind by deleted playlists, other programs or copies made by hand), with sizes.
/// Nothing is listed while an interrupted export's journal is still on the drive.
pub fn unused_files(root: &Path, lib: &DeviceLibrary) -> Vec<(PathBuf, u64)> {
    // A OneLibrary database (which Recordbox can't read) may use files export.pdb doesn't.
    if journal_dir(root).join("journal.log").exists() || has_onelibrary(root) {
        return vec![];
    }
    // Compared after Unicode normalisation and case folding: FAT/exFAT names are
    // case-insensitive and HFS+ may hand back decomposed accents, so a name spelled
    // differently in the database is still recognised as used.
    fn norm(p: &Path) -> String {
        use unicode_normalization::UnicodeNormalization;
        p.to_string_lossy().nfc().collect::<String>().to_lowercase()
    }
    let mut used: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for t in lib.tracks.values() {
        if !t.file_path.is_empty() {
            used.insert(root.join(t.file_path.trim_start_matches('/')));
        }
        if let Some(b) = anlz_base(&t.analyze_path) {
            let b = root.join(b.trim_start_matches('/'));
            for e in ANLZ_EXTS {
                used.insert(b.with_extension(e));
            }
        }
        if !t.artwork_path.is_empty() {
            let a = root.join(t.artwork_path.trim_start_matches('/'));
            if let (Some(stem), Some(ext)) = (a.file_stem().map(|x| x.to_string_lossy().to_string()), a.extension().map(|x| x.to_string_lossy().to_string())) {
                used.insert(a.with_file_name(format!("{stem}_m.{ext}")));
            }
            used.insert(a);
        }
    }
    let used_norm: std::collections::HashSet<String> = used.iter().map(|p| norm(p)).collect();
    let mut out = vec![];
    let mut stack: Vec<PathBuf> = [root.join("Contents"), root.join("PIONEER").join("USBANLZ"), root.join("PIONEER").join("Artwork")].into_iter().filter(|d| d.is_dir()).collect();
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() && !used_norm.contains(&norm(&p)) {
                let name = e.file_name().to_string_lossy().to_string();
                // macOS bookkeeping files are not the library's concern.
                if name == ".DS_Store" || name.starts_with("._") {
                    continue;
                }
                out.push((p, e.metadata().map(|m| m.len()).unwrap_or(0)));
            }
        }
    }
    out.sort();
    out
}

pub fn cue_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("cues.json")
}

/// Cue fingerprints of the tracks Recordbox last wrote to this drive, by media path.
pub fn read_cue_record(root: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(cue_record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn write_cue_record(root: &Path, record: &HashMap<String, String>) -> Result<()> {
    std::fs::create_dir_all(root.join(".Recordbox"))?;
    write_atomic(&cue_record_path(root), &serde_json::to_vec_pretty(&record.iter().collect::<std::collections::BTreeMap<_, _>>())?)
}

// ------------------------------------------------------------------------------------------
// Files that are written so that a crash or a pulled drive leaves the old one or the new one
// ------------------------------------------------------------------------------------------

pub(crate) fn journal_dir(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("journal")
}

pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(f) = std::fs::File::open(dir) {
        let _ = f.sync_all();
    }
}

/// Write via a temporary file that is flushed to the device before it replaces `path`.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    write_tmp(path, data)?;
    publish_tmp(path)
}

pub(crate) fn tmp_for(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.tmp_write", path.file_name().unwrap_or_default().to_string_lossy()))
}

pub(crate) fn write_tmp(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    // A new file: one left from before may be a link to somewhere else.
    let tmp = tmp_for(path);
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::File::create_new(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}

pub(crate) fn publish_tmp(path: &Path) -> Result<()> {
    std::fs::rename(tmp_for(path), path)?;
    if let Some(p) = path.parent() {
        sync_dir(p);
    }
    Ok(())
}
