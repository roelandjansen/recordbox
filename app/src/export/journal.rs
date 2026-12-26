//! The journal that keeps a drive whole when an export is stopped, fails or is cut short, and
//! the ways files get onto a drive.

use super::device_library::{parse_pdb, try_build_export_ext, try_build_export_pdb, DeviceLibrary};
use anyhow::{anyhow, Result};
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

pub(crate) fn journal_dir(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("journal")
}

#[cfg(test)]
thread_local! {
    /// Fault injection: fail at this journal step (1-based); with `CRASH`, skip the in-process
    /// rollback as if the program had died there.
    pub(crate) static FAIL_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static STEP: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static CRASH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn fault_point() -> Result<()> {
    #[cfg(test)]
    {
        let n = STEP.with(|s| {
            s.set(s.get() + 1);
            s.get()
        });
        if FAIL_AT.with(|f| f.get()) == n {
            return Err(anyhow!("injected fault at step {n}"));
        }
    }
    Ok(())
}

/// The same for the C library: true lets the step fail. After a crash nothing more is done, so
/// then all later steps fail as well.
#[cfg(debug_assertions)]
pub(crate) fn c_fault_point() -> bool {
    #[cfg(test)]
    {
        let crashed = CRASH.with(|c| c.get()) && (1..=STEP.with(|s| s.get())).contains(&FAIL_AT.with(|f| f.get()));
        crashed || fault_point().is_err()
    }
    #[cfg(not(test))]
    false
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
        fault_point()?;
        if let Some(f) = self.log.as_mut() {
            writeln!(f, "{l}")?;
            if sync {
                f.sync_all()?;
            }
        }
        fault_point()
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
        #[cfg(test)]
        if CRASH.with(|c| c.get()) {
            return;
        }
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

pub(crate) fn sha256_file(p: &Path) -> Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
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

pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(f) = std::fs::File::open(dir) {
        let _ = f.sync_all();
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
    fault_point()?;
    publish_tmp(&dir.join("exportExt.pdb"))?;
    fault_point()
}
