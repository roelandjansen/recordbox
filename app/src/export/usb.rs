//! USB export: keeps a device library (tracks + playlists) on the drive, merging with what is
//! already there, copies audio into /Contents, writes analysis files and rewrites
//! /PIONEER/rekordbox/export.pdb and exportExt.pdb.

use super::anlz;
pub use super::device_library::*;
use super::pdb;
use crate::model::*;
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub fn file_type_code(ext: &str) -> u16 {
    match ext.to_ascii_lowercase().as_str() {
        "mp3" => 1,
        "m4a" | "aac" | "mp4" | "alac" => 4,
        "flac" => 5,
        "wav" => 11,
        "aif" | "aiff" => 12,
        _ => 0,
    }
}

pub fn player_supported(ext: &str) -> bool {
    file_type_code(ext) != 0
}

// ------------------------------------------------------------------------------------------
// Reading an existing device library
// ------------------------------------------------------------------------------------------

/// The drive carries rekordbox's newer OneLibrary catalogue (exportLibrary.db).
pub fn has_onelibrary(root: &Path) -> bool {
    root.join("PIONEER").join("rekordbox").join("exportLibrary.db").exists()
}

pub fn pdb_path(root: &Path) -> PathBuf {
    root.join("PIONEER").join("rekordbox").join("export.pdb")
}

fn sidecar_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("device.json")
}

fn cue_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("cues.json")
}

/// Cue fingerprints of the tracks Recordbox last wrote to this drive, by media path.
pub fn read_cue_record(root: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(cue_record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Update the drive's cue record (Recordbox's own folder; players never read it).
pub fn write_cue_record(root: &Path, record: &HashMap<String, String>) -> Result<()> {
    std::fs::create_dir_all(root.join(".Recordbox"))?;
    write_atomic(&cue_record_path(root), &serde_json::to_vec_pretty(&record.iter().collect::<BTreeMap<_, _>>())?)
}

/// A track whose cues on the drive differ from what Recordbox last wrote there: edited on a
/// player (or by another program).
#[derive(Clone, Debug)]
pub struct PlayerCueEdit {
    pub file_path: String,
    pub source: String,
    pub title: String,
    pub artist: String,
    pub cues: Vec<Cue>,
    /// Fingerprint Recordbox recorded at export.
    pub exported: String,
    /// Fingerprint of the cues now on the drive.
    pub now: String,
}

/// Tracks on the drive whose cues changed since Recordbox exported them.
pub fn player_cue_edits(root: &Path, lib: &DeviceLibrary) -> Vec<PlayerCueEdit> {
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
            out.push(PlayerCueEdit { file_path: t.file_path.clone(), source: t.source.clone(), title: t.title.clone(), artist: t.artist.clone(), cues, exported: exported.clone(), now });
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

/// Delete the given unused files (re-checked against the drive's current library) and then
/// any folders left empty. Returns how many files were deleted.
pub fn delete_unused(root: &Path, files: &[PathBuf]) -> Result<usize> {
    let lib = read_device(root)?;
    let still: std::collections::HashSet<PathBuf> = unused_files(root, &lib).into_iter().map(|f| f.0).collect();
    let mut n = 0;
    for f in files.iter().filter(|f| still.contains(*f)) {
        if std::fs::remove_file(f).is_ok() {
            n += 1;
            let mut dir = f.parent().map(Path::to_path_buf);
            while let Some(d) = dir {
                if d == root.join("Contents") || d == root.join("PIONEER").join("USBANLZ") || d == root.join("PIONEER").join("Artwork") || !d.starts_with(root) {
                    break;
                }
                if std::fs::remove_dir(&d).is_err() {
                    break;
                }
                dir = d.parent().map(Path::to_path_buf);
            }
        }
    }
    Ok(n)
}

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

// ------------------------------------------------------------------------------------------
// Paths on the drive (rules recovered from the original, see MECHANICS.md)
// ------------------------------------------------------------------------------------------

/// How names are spelled on a drive's filesystem, which is how its players read them back:
/// HFS+ stores every name decomposed (and hands it back that way), FAT32 and exFAT store the
/// characters as given, for which rekordbox asks for the precomposed form
/// (rekordbox-rea reports/usb-export-paths.md).
pub fn fs_decomposes(fs: &str) -> bool {
    fs == "hfs"
}

fn sanitize(s: &str) -> String {
    sanitize_fs(s, false)
}

fn sanitize_fs(s: &str, decomposed: bool) -> String {
    use unicode_normalization::UnicodeNormalization;
    // The inhibited-character and length rules are applied to the precomposed text, so a
    // name is cut at the same place whatever the drive; only the final spelling differs.
    let s: String = s.nfc().collect();
    let out = sanitize_nfc(&s);
    if decomposed {
        // HFS+ uses Apple's variant of NFD, which leaves U+2000–2FFF, U+F900–FAFF and
        // U+2F800–2FAFF composed.
        out.chars().flat_map(|c| if matches!(c as u32, 0x2000..=0x2fff | 0xf900..=0xfaff | 0x2f800..=0x2faff) { vec![c] } else { c.to_string().nfd().collect() }).collect()
    } else {
        out
    }
}

fn sanitize_nfc(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if "/\\:?*\"<>|~".contains(c) || c.is_control() { '_' } else { c }).collect();
    out = out.trim().to_string();
    if out.ends_with('.') {
        out.pop();
        out.push('_');
    }
    out
}

fn cap(s: &str, n: usize) -> String {
    let mut v: String = s.chars().take(n).collect();
    while v.ends_with('.') || v.ends_with(' ') {
        v.pop();
    }
    v
}

pub fn media_dir(artist: &str, album: &str) -> String {
    media_dir_fs(artist, album, false)
}

/// The media folder with names spelled for the drive's filesystem. The 48-character limit is
/// counted on the precomposed text.
pub fn media_dir_fs(artist: &str, album: &str, decomposed: bool) -> String {
    let mut a = cap(&sanitize(artist), 48);
    let mut b = cap(&sanitize(album), 48);
    if a.is_empty() {
        a = "UnknownArtist".into();
    }
    if b.is_empty() {
        b = "UnknownAlbum".into();
    }
    if decomposed {
        a = sanitize_fs(&a, true);
        b = sanitize_fs(&b, true);
    }
    format!("/Contents/{a}/{b}")
}

/// Case- and normalisation-insensitive form of a device path, for comparing a path in the
/// database with one built here (FAT names ignore case; HFS+ hands back decomposed accents).
pub fn path_key(p: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    p.nfc().collect::<String>().to_lowercase()
}

fn file_candidate(stem: &str, ext: &str, suffix: Option<u32>) -> String {
    let tail = match suffix {
        Some(n) => format!("-{n}"),
        None => String::new(),
    };
    let dot_ext = if ext.is_empty() { String::new() } else { format!(".{ext}") };
    let room = 48usize.saturating_sub(tail.chars().count() + dot_ext.chars().count()).max(1);
    let st = cap(stem, room);
    format!("{st}{tail}{dot_ext}")
}

// ------------------------------------------------------------------------------------------
// Export job
// ------------------------------------------------------------------------------------------

/// One local track ready to go to the device.
#[derive(Clone)]
pub struct ExportTrack {
    pub track: Track,
    pub cues: Vec<Cue>,
    pub grid: Option<BeatGrid>,
    pub wave: Option<Waveform>,
    pub tags: Vec<(String, String)>, // (category, tag)
    /// rekordbox's own analysis files for this audio file (base path without extension).
    pub rb_anlz: Option<PathBuf>,
    /// The track's grid is still the one rekordbox analysed (phrases/extended grid stay valid).
    pub grid_same: bool,
    /// Recordbox's vocal detection (levels 0–4 per 46.4 ms), written as PVDI when rekordbox's
    /// own is not available.
    pub vocal: Option<Vec<u8>>,
    /// Phrases the user edited (PHRASE EDIT): written instead of any analysed ones.
    pub phrases: Option<crate::phrase::Structure>,
}

impl ExportTrack {
    /// rekordbox's own phrase section can be used (its grid is unchanged and it has one).
    fn has_rb_phrases(&self) -> bool {
        self.phrases.is_none() && self.grid_same && self.rb_anlz.as_ref().map(|b| anlz::read_sections(&b.with_extension("EXT")).contains_key("PSSI")).unwrap_or(false)
    }
}

/// A playlist (or folder) to create on the device, depth-first order.
#[derive(Clone, Default)]
pub struct ExportNode {
    /// The library's ID of this playlist or folder (0 = none). Recordbox records which device
    /// node each one became (`/.Recordbox/nodes.json`), so two playlists with the same name in
    /// one folder stay two playlists and a renamed playlist updates its device copy.
    pub id: i64,
    pub name: String,
    pub folder: bool,
    pub children: Vec<ExportNode>,
    pub tracks: Vec<i64>,
}

/// What an export did, for the result summary.
#[derive(Clone, Debug, Default)]
pub struct ExportReport {
    /// Tracks whose audio was copied to the drive by this export.
    pub copied: usize,
    /// Tracks already on the drive whose analysis, cues and details were updated.
    pub updated: usize,
    /// Playlists and folders removed from the drive (synchronisation).
    pub removed_lists: usize,
    /// Tracks removed from the drive because no playlist uses them any more.
    pub removed_tracks: usize,
    /// Tracks left out, each as "title (reason)".
    pub skipped: Vec<String>,
    pub tracks_on_device: usize,
    pub playlists_on_device: usize,
}

pub enum Progress {
    Step { done: usize, total: usize, text: String },
    /// Sent once, just before `Finished(Ok)`.
    Report(ExportReport),
    /// A track that had no analysis was analysed on the export thread; the app stores it.
    Analyzed(i64, Box<Result<crate::analysis::AnalysisResult, String>>),
    Finished(Result<String, String>),
}

#[derive(Default)]
pub struct ExportRequest {
    /// The drive's filesystem as drives.rs names it ("msdos" = FAT32, "exfat", "hfs", "apfs";
    /// "folder" or empty for a folder used as a device): decides how names are spelled
    /// (decomposed on HFS+) and whether FAT32's limits apply.
    pub fs: String,
    /// Names of the eight track colours for the drive's colour table (None keeps the drive's).
    pub color_names: Option<Vec<String>>,
    /// Copy a track's audio again when the local file's size differs from the drive's copy or
    /// it was modified after that copy was made (synchronisation).
    pub recopy_changed: bool,
    /// Device playlists/folders to remove in the same write (synchronisation: lists that were
    /// unticked or deleted in the library), by device node ID.
    pub remove_nodes: Vec<u32>,
    /// With `remove_nodes`: also remove their tracks that no remaining playlist uses.
    pub delete_unreferenced: bool,
    /// Tracks already on the drive keep the cues the drive has (Sync Manager without
    /// "including cue points"); new tracks always get the library's cues.
    pub keep_device_cues: bool,
    /// Text for table 19's device label (None keeps the drive's).
    pub device_name: Option<String>,
    pub root: PathBuf,
    pub nodes: Vec<ExportNode>,
    pub tracks: HashMap<i64, ExportTrack>,
    pub tag_categories: Vec<(String, Vec<String>)>,
    /// Tracks the app left out before the job started, with the reason (shown in the result).
    pub skipped: Vec<String>,
    /// Settings for analysing tracks that have no grid or waveform yet.
    pub analysis: crate::analysis::AnalysisSettings,
    /// Player settings files written to /PIONEER (MYSETTING.DAT etc.).
    pub settings: super::settings::UsbSettings,
    /// Browse categories / sort options for the players' menus.
    pub browse: UsbBrowse,
    /// Write phrase sections (PSSI) for tracks without rekordbox's own.
    pub phrases: bool,
}

/// Files this export created. Unless the export commits, they are removed again, so a
/// stopped or failed export leaves the drive as it was.
/// Export journal on the drive (`/.Recordbox/journal/journal.log`): every file this export
/// creates ("C" lines) and, before an existing file is overwritten, a durable copy of its old
/// bytes ("R" lines). "P" is written once both new databases are fully on the drive. An
/// export that fails is undone from it at once; one cut short by a crash, power loss or the
/// drive being pulled is undone (before "P") or finished (after "P") by [`recover_device`]
/// the next time the drive is seen.
struct Created {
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
fn remove_file_and_empty_dirs(root: &Path, f: &Path) {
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

fn journal_dir(root: &Path) -> PathBuf {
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

fn fault_point() -> Result<()> {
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

impl Created {
    fn begin(root: &Path) -> Result<Created> {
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
    fn note_created(&mut self, p: &Path) -> Result<()> {
        self.files.push(p.to_path_buf());
        let l = format!("C\t{}", self.rel(p));
        // Durable before the file exists, so a crash can't leave an unlisted file.
        self.line(&l, true)
    }
    /// About to write `p`: keep a durable copy of what is there now, or note it as new.
    fn will_replace(&mut self, p: &Path) -> Result<()> {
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
    fn will_delete(&mut self, p: &Path) -> Result<()> {
        let l = format!("D\t{}", self.rel(p));
        self.doomed.push(p.to_path_buf());
        self.line(&l, true)
    }
    /// Both new databases are on the drive: from here on the export is finished, not undone.
    fn publishing(&mut self) -> Result<()> {
        self.line("P", true)?;
        self.publishing = true;
        Ok(())
    }
    fn finish(&mut self) {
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

/// Finish or undo an export that did not complete, from the drive's journal. Returns what was
/// done, or None when there was nothing to recover.
pub fn recover_device(root: &Path) -> Option<String> {
    migrate_app_dir(root);
    let dir = journal_dir(root);
    let text = std::fs::read_to_string(dir.join("journal.log")).ok()?;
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
                remove_file_and_empty_dirs(root, &root.join(path));
            }
        }
        "An export to this device that was interrupted has been completed."
    } else {
        for l in lines.iter().rev() {
            match l.as_slice() {
                ["R", path, backup] => {
                    if let Ok(b) = std::fs::read(dir.join(backup)) {
                        let _ = write_atomic(&root.join(path), &b);
                    }
                }
                ["C", path] => {
                    let p = root.join(path);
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
            if let Some(path) = l.get(1) {
                let _ = std::fs::remove_file(tmp_for(&root.join(path)));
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

/// rekordbox's analysis-file numbering: list the folder's files whose name starts with
/// "ANLZ" (any case), parse the rest of the stem as hex (non-hex characters ignored, 32-bit
/// wrap), take the signed maximum (start -1) and add one, formatted with at least 4 digits.
/// See rekordbox-rea reports/usb-export-paths.md.
fn parse_anlz_suffix(stem_after_anlz: &str) -> i32 {
    let mut v: u32 = 0;
    for c in stem_after_anlz.chars() {
        if let Some(d) = c.to_digit(16) {
            v = v.wrapping_mul(16).wrapping_add(d);
        }
    }
    v as i32
}

fn next_anlz_name(dir: &Path, reserved: Option<&i32>) -> String {
    let mut max: i32 = -1;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.len() >= 4 && name[..4].eq_ignore_ascii_case("ANLZ") {
                let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let v = parse_anlz_suffix(stem.get(4..).unwrap_or(""));
                max = max.max(v);
            }
        }
    }
    if let Some(r) = reserved {
        max = max.max(*r);
    }
    format!("ANLZ{:04X}", max.wrapping_add(1) as u32)
}

/// "/PIONEER/USBANLZ/P016/0000875E/ANLZ0000.DAT" -> "/PIONEER/USBANLZ/P016/0000875E/ANLZ0000".
pub fn anlz_base(analyze_path: &str) -> Option<String> {
    let p = analyze_path.strip_suffix(".DAT").or_else(|| analyze_path.strip_suffix(".dat"))?;
    if p.starts_with("/PIONEER/USBANLZ/") || p.starts_with("/.PIONEER/USBANLZ/") {
        Some(p.to_string())
    } else {
        None
    }
}

/// Copy the drive's current databases to /.Recordbox/backup before they are replaced,
/// keeping the five most recent copies.
fn backup_device_db(root: &Path) {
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

fn sync_dir(dir: &Path) {
    if let Ok(f) = std::fs::File::open(dir) {
        let _ = f.sync_all();
    }
}

/// Copy a media file to the drive via a temporary name, flush it to the device and check
/// that the full length arrived before giving it its final name.
fn copy_durable(src: &Path, dest: &Path, created: &mut Created) -> Result<()> {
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

/// A rekordbox 7 `.3EX` file: a MessagePack map with the single key "embedding".
pub fn is_3ex(b: &[u8]) -> bool {
    b.len() > 11 && b[0] == 0x81 && b[1] == 0xa9 && &b[2..11] == b"embedding"
}

/// Run an export step so that a panic inside it becomes an error result instead of taking
/// the export thread down silently (which left the export window waiting for ever). The
/// journal's drop handler has already undone the unfinished export by the time this returns.
pub fn run_guarded(f: impl FnOnce() -> Result<String>) -> std::result::Result<String, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(p) => {
            let what = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown error".into());
            Err(format!("The export failed because of an internal error ({what}). The device library was not changed, and files copied by this export were removed."))
        }
    }
}

/// Whether the local file differs from the drive's copy: another size, or modified more than
/// FAT's two-second timestamp step after the copy was written.
fn source_changed(src: &Path, dest: &Path) -> bool {
    let (Ok(a), Ok(b)) = (std::fs::metadata(src), std::fs::metadata(dest)) else { return false };
    if a.len() != b.len() {
        return true;
    }
    match (a.modified(), b.modified()) {
        (Ok(sa), Ok(sb)) => sa > sb + std::time::Duration::from_secs(2),
        _ => false,
    }
}

/// Directory entries a FAT32 folder already uses: each file takes one short entry plus one
/// long-name entry per 13 UTF-16 units of its name; a folder holds 65,536 entries at most.
fn fat_dir_entries(dir: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else { return 2 };
    2 + rd.flatten().map(|e| fat_name_entries(&e.file_name().to_string_lossy())).sum::<usize>()
}

fn fat_name_entries(name: &str) -> usize {
    1 + name.encode_utf16().count().div_ceil(13)
}

pub const FAT_DIR_MAX_ENTRIES: usize = 65_536;

/// Why FAT32 cannot take this file at `usb_path` (None when it can): the 4 GB file size
/// limit, a name or path longer than 255 UTF-16 units, or a full folder.
pub fn fat32_reason(root: &Path, usb_path: &str, size: u64, dir_entries: &mut HashMap<PathBuf, usize>) -> Option<String> {
    if size > u32::MAX as u64 {
        return Some("larger than 4 GB, too big for a FAT32 drive".into());
    }
    let name = usb_path.rsplit('/').next().unwrap_or("");
    if name.encode_utf16().count() > 255 || usb_path.split('/').any(|c| c.encode_utf16().count() > 255) {
        return Some("file or folder name longer than 255 characters, too long for a FAT32 drive".into());
    }
    if usb_path.encode_utf16().count() > 255 {
        return Some("path longer than 255 characters, too long for players reading a FAT32 drive".into());
    }
    let dir = root.join(usb_path.trim_start_matches('/')).parent().map(Path::to_path_buf).unwrap_or_default();
    let used = *dir_entries.entry(dir.clone()).or_insert_with(|| fat_dir_entries(&dir));
    let need = fat_name_entries(name);
    if used + need > FAT_DIR_MAX_ENTRIES {
        return Some("its folder on the drive is full (a FAT32 folder holds 65,536 entries)".into());
    }
    dir_entries.insert(dir, used + need);
    None
}

/// "YYYY-MM-DD" from a date written with `-`, `/` or `.` separators or with a time after it;
/// empty for anything else (a bare year, free text), as real exports hold either a full date
/// or nothing (num_rows: 640 ten-character dates, 3,246 empty).
pub fn normalize_date(s: &str) -> String {
    let s = s.trim();
    let digits: Vec<String> = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).take(3).map(|p| p.to_string()).collect();
    if digits.len() < 3 {
        // "20240417"
        let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        if d.len() == 8 && s.len() == 8 {
            return normalize_date(&format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..8]));
        }
        return String::new();
    }
    let (y, m, d) = (digits[0].parse::<u32>().unwrap_or(0), digits[1].parse::<u32>().unwrap_or(0), digits[2].parse::<u32>().unwrap_or(0));
    if digits[0].len() != 4 || !(1..=12).contains(&m) || !(1..=31).contains(&d) || y == 0 {
        return String::new();
    }
    format!("{y:04}-{m:02}-{d:02}")
}

/// The tempo for the track row (BPM × 100): the grid's tempo, or for a grid with several
/// anchors (Dynamic analysis) the average over the whole grid, beats ÷ time, which is what the
/// players show as the track's BPM in lists.
pub fn row_tempo(grid: Option<&BeatGrid>, duration: f64, fallback: f64) -> u32 {
    let bpm = match grid {
        Some(g) if g.anchors.len() > 1 => {
            let beats = g.beats(duration.max(g.anchors.last().map(|a| a.time + 1.0).unwrap_or(0.0)));
            match (beats.first(), beats.last()) {
                (Some(a), Some(b)) if beats.len() > 1 && b.time > a.time => (beats.len() - 1) as f64 * 60.0 / (b.time - a.time),
                _ => g.first_bpm(),
            }
        }
        Some(g) => g.first_bpm(),
        None => 0.0,
    };
    let bpm = if bpm > 0.0 { bpm } else { fallback };
    (bpm.max(0.0) * 100.0).round() as u32
}

/// The key text for the device's key table: the key as the library or file spelled it
/// ("7A", "Fm") when the track still has that, else the classic name of the analysed key.
/// Real exports hold the stored spelling, mixed within one drive (num_rows: "Emin", "Fmaj",
/// "2d", "7m", "12m", "Bbm" …); the players' own key display setting does the converting.
pub fn row_key_name(t: &Track) -> String {
    let text = t.key_text.trim();
    if !text.is_empty() {
        return pdb::clip_chars(text, 31).to_string();
    }
    if t.key >= 0 {
        key_name(t.key, false)
    } else {
        String::new()
    }
}

/// An export owns a snapshot. The library receives its analysis separately,
/// so the first device write must use the new key here as well.
pub(super) fn fill_export_key(t: &mut Track, settings: &crate::analysis::AnalysisSettings, rb: i32, nn: Option<crate::key_nn::NnKey>) {
    if !settings.do_key || t.grid_locked || t.key_manual || t.key >= 0 || !t.key_text.trim().is_empty() {
        return;
    }
    let mode = if !settings.key_nn { 0 } else if settings.key_pitch { 2 } else { 1 };
    let prefs = crate::key_nn_app::KeyNnPrefs { mode };
    let key = crate::key_nn_app::chosen_key(&prefs, rb, nn);
    if (0..24).contains(&key) {
        t.set_key(key);
    }
}

/// A row rekordbox itself wrote for this local file: no recorded source, the same size, and
/// the content path rekordbox's rules give this track (artist/album folders, file name, with
/// or without a "-N" suffix), compared without regard to case or normalisation. Several
/// candidates are narrowed by title and artist.
fn foreign_row(lib: &DeviceLibrary, root: &Path, t: &Track, src: &Path, src_len: u64, taken: &std::collections::HashSet<u32>) -> Option<u32> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
    let stem = sanitize(src.file_stem().and_then(|s| s.to_str()).unwrap_or("track"));
    let dir = path_key(&media_dir(&t.artist, &t.album));
    let cands: Vec<&DevTrack> = lib
        .tracks
        .values()
        .filter(|d| d.source.is_empty() && !taken.contains(&d.id) && d.file_size as u64 == src_len.min(u32::MAX as u64))
        .filter(|d| {
            let key = path_key(&d.file_path);
            let Some((ddir, dname)) = key.rsplit_once('/') else { return false };
            ddir == dir && (std::iter::once(None).chain((1..=99).map(Some))).any(|n| path_key(&file_candidate(&stem, ext, n)) == dname)
        })
        .filter(|d| root.join(d.file_path.trim_start_matches('/')).is_file())
        .collect();
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    cands.iter().find(|d| same(&d.title, &t.display_title()) && same(&d.artist, &t.artist)).or_else(|| cands.iter().find(|d| same(&d.title, &t.display_title()))).or_else(|| (cands.len() == 1).then(|| &cands[0])).map(|d| d.id)
}

fn short_list(items: &[String], n: usize) -> String {
    let mut s = items.iter().take(n).cloned().collect::<Vec<_>>().join("; ");
    if items.len() > n {
        s.push_str(&format!("; and {} more", items.len() - n));
    }
    s
}

pub fn run_export(mut req: ExportRequest, progress: &dyn Fn(Progress), cancel: &std::sync::atomic::AtomicBool) -> Result<String> {
    use std::sync::atomic::Ordering::Relaxed;
    let root = req.root.clone();
    if !root.is_dir() {
        return Err(anyhow!("The device is not available"));
    }
    recover_device(&root);
    let mut lib = match read_device(&root) {
        Ok(l) => l,
        Err(e) => return Err(anyhow!("Device library is corrupted ({e}). Nothing was changed.")),
    };
    let mut skipped: Vec<String> = std::mem::take(&mut req.skipped);
    // Tracks whose grid is still the one rekordbox analysed can use its phrases/extended grid.
    for et in req.tracks.values_mut() {
        if let (Some(b), Some(g)) = (&et.rb_anlz, &et.grid) {
            et.grid_same = crate::rbimport::read_pqtz_grid(&b.with_extension("DAT")).map(|r| crate::app::grids_match(&r, g)).unwrap_or(false);
        }
    }

    // Tracks without analysis are analysed first (as the original does when exporting),
    // here on the export thread so the window stays responsive.
    // (Tracks whose file is missing are not analysed: they can only keep a copy already on the drive.)
    let needs: Vec<i64> = req.tracks.values().filter(|t| (t.wave.is_none() || t.grid.is_none()) && Path::new(&t.track.path).exists()).map(|t| t.track.id).collect();
    let n_needs = needs.len();
    for (i, id) in needs.into_iter().enumerate() {
        if cancel.load(Relaxed) {
            return Err(anyhow!("Export was stopped. The device library was not changed."));
        }
        let Some(et) = req.tracks.get_mut(&id) else { continue };
        progress(Progress::Step { done: i, total: n_needs, text: format!("Analyzing {}", et.track.display_title()) });
        // A grid already travelling with this track is authoritative. When
        // only the waveform is missing, analyse it in waveform-only mode.
        let saved = et.grid.as_ref().map(|g| (g, et.track.bpm));
        let r = crate::analysis::analyze_with_track_grid(&et.track.path, &req.analysis, saved).map_err(|e| e.to_string());
        if let Ok(res) = &r {
            if et.grid.is_none() {
                et.grid = res.grid.clone();
            }
            if et.wave.is_none() {
                et.wave = Some(res.wave.clone());
            }
            fill_export_key(&mut et.track, &req.analysis, res.key, res.key_nn);
            et.track.raw_samples = res.raw_samples;
            et.track.sample_rate = res.sample_rate;
            if et.track.duration <= 0.0 {
                et.track.duration = res.duration;
            }
            if et.track.bpm <= 0.0 {
                et.track.bpm = res.bpm;
            }
            if et.vocal.is_none() {
                et.vocal = res.vocal.clone();
            }
        }
        progress(Progress::Analyzed(id, Box::new(r)));
    }

    // Phrases for tracks without rekordbox's own (computed on the track's grid).
    // Phrases edited by the user are written as they are.
    let mut phrases: HashMap<i64, crate::phrase::Structure> = req.tracks.values().filter_map(|t| t.phrases.clone().map(|p| (t.track.id, p))).collect();
    let todo: Vec<i64> = if req.phrases { req.tracks.values().filter(|t| t.grid.is_some() && t.phrases.is_none() && !t.has_rb_phrases()).map(|t| t.track.id).collect() } else { vec![] };
    let n_todo = todo.len();
    for (i, id) in todo.into_iter().enumerate() {
        if cancel.load(Relaxed) {
            return Err(anyhow!("Export was stopped. The device library was not changed."));
        }
        let Some(et) = req.tracks.get(&id) else { continue };
        progress(Progress::Step { done: i, total: n_todo, text: format!("Analyzing phrases of {}", et.track.display_title()) });
        if let Ok((d, _)) = crate::audio::decode_for_analysis(&et.track.path) {
            let full = d.duration();
            let beats = et.grid.as_ref().map(|g| g.beats(full)).unwrap_or_default();
            if let Some(st) = crate::phrase::analyze_audio(&d, &beats, et.track.bpm, crate::phrase::key_input(&et.track)) {
                phrases.insert(id, st);
            }
        }
    }

    // Space check.
    let need: u64 = req
        .tracks
        .values()
        .filter(|t| !lib.tracks.values().any(|d| d.source == t.track.path))
        .map(|t| std::fs::metadata(&t.track.path).map(|m| m.len()).unwrap_or(0))
        .sum();
    if let Some(free) = free_space(&root) {
        if need + 50_000_000 > free {
            return Err(anyhow!("Not enough space available on the device"));
        }
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let total = req.tracks.len();
    let mut created = Created::begin(&root)?;
    let mut cue_record = read_cue_record(&root);
    let mut map: HashMap<i64, u32> = HashMap::new();
    let mut sources: HashMap<String, String> = HashMap::new();
    for t in lib.tracks.values() {
        if !t.source.is_empty() {
            sources.insert(t.file_path.clone(), t.source.clone());
        }
    }
    // Analysis numbers handed out during this export, per folder, so two new tracks that
    // share a folder get different numbers before either file exists.
    let mut reserved: HashMap<String, i32> = HashMap::new();
    let mut next_id = lib.tracks.keys().max().copied().unwrap_or(0) + 1;
    let fat32 = req.fs == "msdos";
    let decomposed = fs_decomposes(&req.fs);
    let mut dir_entries: HashMap<PathBuf, usize> = HashMap::new();
    let mut artwork_record = read_artwork_record(&root);
    let mut report = ExportReport::default();
    // Device rows already matched to a track of this export (so two local files can't both
    // claim one row rekordbox wrote).
    let mut taken: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut ordered: Vec<&ExportTrack> = req.tracks.values().collect();
    ordered.sort_by_key(|t| t.track.id);
    for (i, et) in ordered.iter().enumerate() {
        if cancel.load(Relaxed) {
            return Err(anyhow!("Export was stopped. The device library was not changed, and files copied by this export were removed."));
        }
        let t = &et.track;
        progress(Progress::Step { done: i, total, text: format!("Transferring {} ({} remaining)", t.display_title(), total - i) });
        let src = Path::new(&t.path);
        if !src.exists() {
            // Missing here, but the drive may still hold its copy: keep that in the playlists
            // (the drive's row, file and analysis stay as they are).
            let on_drive = lib.tracks.values().find(|d| d.source == t.path && root.join(d.file_path.trim_start_matches('/')).exists()).map(|d| d.id);
            match on_drive {
                Some(dev_id) => {
                    map.insert(t.id, dev_id);
                }
                None => skipped.push(format!("{} (file not found)", t.display_title())),
            }
            continue;
        }
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
        if !player_supported(&ext) {
            skipped.push(format!("{} (file type not supported by the players)", t.display_title()));
            continue;
        }
        let src_len = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
        // FAT32 cannot hold a file of 4 GB or more; exFAT and HFS+ can.
        if fat32 && src_len > u32::MAX as u64 {
            skipped.push(format!("{} (larger than 4 GB, too big for a FAT32 drive)", t.display_title()));
            continue;
        }
        // Already on the device?
        // A row whose file is still there wins over one whose file went missing.
        let on_drive = |d: &&DevTrack| root.join(d.file_path.trim_start_matches('/')).exists();
        let existing = lib
            .tracks
            .values()
            .filter(|d| d.source == t.path && !taken.contains(&d.id))
            .find(on_drive)
            .or_else(|| lib.tracks.values().find(|d| d.source == t.path && !taken.contains(&d.id)))
            .map(|d| (d.id, d.file_path.clone()))
            // A track rekordbox itself exported to this drive (no Recordbox record of it): the
            // row with this track's content path and file size is updated in place.
            .or_else(|| foreign_row(&lib, &root, t, src, src_len, &taken).map(|id| (id, lib.tracks[&id].file_path.clone())));
        let (dev_id, usb_path) = match existing {
            Some((id, p)) if root.join(p.trim_start_matches('/')).exists() => {
                let dest = root.join(p.trim_start_matches('/'));
                if req.recopy_changed && source_changed(src, &dest) {
                    // The local file changed since it was copied: copy it again to the same place.
                    copy_durable(src, &dest, &mut created)?;
                    report.copied += 1;
                } else {
                    report.updated += 1;
                }
                (id, p)
            }
            Some((id, p)) if !p.is_empty() => {
                // The file went missing from the drive: copy it back to the same place, keeping
                // the track's ID, playlists and analysis path.
                let dest = root.join(p.trim_start_matches('/'));
                std::fs::create_dir_all(dest.parent().unwrap())?;
                copy_durable(src, &dest, &mut created)?;
                report.copied += 1;
                (id, p)
            }
            _ => {
                let dir = media_dir_fs(&t.artist, &t.album, decomposed);
                let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("track");
                let stem = sanitize(stem);
                let mut suffix = None;
                let mut n = 0;
                let usb = loop {
                    let name = file_candidate(&stem, &ext, suffix);
                    let cand = format!("{dir}/{}", if decomposed { sanitize_fs(&name, true) } else { name });
                    if !root.join(cand.trim_start_matches('/')).exists() {
                        break cand;
                    }
                    n += 1;
                    suffix = Some(n);
                };
                if fat32 {
                    if let Some(why) = fat32_reason(&root, &usb, src_len, &mut dir_entries) {
                        skipped.push(format!("{} ({why})", t.display_title()));
                        continue;
                    }
                }
                let dest = root.join(usb.trim_start_matches('/'));
                std::fs::create_dir_all(dest.parent().unwrap())?;
                copy_durable(src, &dest, &mut created)?;
                report.copied += 1;
                let id = next_id;
                next_id += 1;
                (id, usb)
            }
        };
        taken.insert(dev_id);
        sources.insert(usb_path.clone(), t.path.clone());
        // Analysis files: a track already on the device keeps its analysis path; a new one
        // gets the next free number in its hashed folder.
        let full_len = if t.raw_samples > 0 && t.sample_rate > 0 { t.raw_samples as f64 / t.sample_rate as f64 } else { t.duration };
        let beats = et.grid.as_ref().map(|g| {
            let end = full_len.max(t.duration);
            // A supplied sampler loop can end at the next whole millisecond.
            // Keep that closing marker without extrapolating another beat.
            let limit = g.current_list().and_then(|list| list.last())
                .map(|b| b.0).filter(|&last| last > end && last <= end + 0.001).unwrap_or(end);
            g.beats(limit)
        }).unwrap_or_default();
        let wave = et.wave.clone().unwrap_or_default();
        let mut sections = std::collections::HashMap::new();
        if let Some(b) = &et.rb_anlz {
            for e in ["2EX", "EXT", "DAT"] {
                sections.extend(anlz::read_sections(&b.with_extension(e)));
            }
        }
        // The user's own phrases (PHRASE EDIT) are written, not rekordbox's for this file.
        if et.phrases.is_some() {
            sections.remove("PSSI");
        }
        let prev = lib.tracks.get(&dev_id).cloned().unwrap_or_default();
        let mut device = std::collections::HashMap::new();
        if let Some(b) = anlz_base(&prev.analyze_path) {
            let b = root.join(b.trim_start_matches('/'));
            for e in ["DAT", "EXT", "2EX"] {
                device.insert(e, anlz::read_valid_section_list(&b.with_extension(e)));
            }
        }
        // Without "including cue points" a track that is already on the drive keeps its cues.
        let device_cues: Option<Vec<Cue>> = (req.keep_device_cues && lib.tracks.contains_key(&dev_id)).then(|| anlz::parse_cues(device.get("EXT").map(Vec::as_slice).unwrap_or(&[]), device.get("DAT").map(Vec::as_slice).unwrap_or(&[]))).filter(|_| device.values().any(|l| !l.is_empty()));
        let cues: &[Cue] = device_cues.as_deref().unwrap_or(&et.cues);
        let ov = Some(anlz::Overrides { sections, grid_same: et.grid_same, bar_origin: et.grid.as_ref().and_then(|g| g.bar_origin), pssi: phrases.get(&t.id).map(crate::phrase::pssi), device, pvdi: et.vocal.as_deref().map(anlz::pvdi) });
        let files = anlz::build_with(&usb_path, &beats, &wave, cues, t.raw_samples, t.sample_rate, ov.as_ref());
        let base = match anlz_base(&prev.analyze_path) {
            Some(b) => b,
            None => {
                let folder = anlz::anlz_folder(&usb_path);
                let dir = root.join(folder.trim_start_matches('/'));
                let name = next_anlz_name(&dir, reserved.get(&folder));
                reserved.insert(folder.clone(), parse_anlz_suffix(&name[4..]));
                format!("{folder}/{name}")
            }
        };
        let base_fs = root.join(base.trim_start_matches('/'));
        std::fs::create_dir_all(base_fs.parent().unwrap())?;
        for (ext_name, data) in [("DAT", &files.dat), ("EXT", &files.ext), ("2EX", &files.ex2)] {
            let path = base_fs.with_extension(ext_name);
            created.will_replace(&path)?;
            write_atomic(&path, data)?;
        }
        // rekordbox 7's fourth analysis file (.3EX: not a tagged-section file but a MessagePack
        // map {"embedding": {...}} of floating-point vectors, see MECHANICS.md). Recordbox
        // cannot compute it; for a track synced from the rekordbox library its own file goes
        // along unchanged, next to the other three.
        if let Some(src3) = et.rb_anlz.as_ref().map(|b| b.with_extension("3EX")).filter(|p| p.is_file()) {
            if let Ok(bytes) = std::fs::read(&src3) {
                if is_3ex(&bytes) {
                    let path = base_fs.with_extension("3EX");
                    created.will_replace(&path)?;
                    write_atomic(&path, &bytes)?;
                }
            }
        }
        cue_record.insert(usb_path.clone(), anlz::cue_fingerprint(&anlz::parse_cues(&anlz::section_list(&files.ext), &anlz::section_list(&files.dat))));
        // Artwork: one file per distinct picture. Tracks showing the same picture (an album)
        // share one artwork row, as real exports do (num_rows: 2,178 artwork rows for 3,886
        // tracks); the picture is recognised by the hash of the local artwork file, recorded
        // per drive in /.Recordbox/artwork.json.
        let artwork_path = if !t.artwork.is_empty() && Path::new(&t.artwork).exists() {
            let hash = sha256_file(Path::new(&t.artwork)).map(hex).unwrap_or_default();
            let on_drive = |rel: &str| root.join(rel.trim_start_matches('/')).is_file();
            let known = artwork_record.get(&hash).filter(|rel| !hash.is_empty() && on_drive(rel)).cloned();
            match known {
                Some(rel) => rel,
                None => {
                    // This track's own file is reused only when no other track shows it, else
                    // the next number is taken.
                    let shared = |p: &str| lib.tracks.values().any(|o| o.id != dev_id && o.artwork_path == p);
                    let own = !prev.artwork_path.is_empty() && prev.artwork_path.starts_with("/PIONEER/Artwork/") && !shared(&prev.artwork_path);
                    let rel = if own { prev.artwork_path.clone() } else { free_artwork_name(&root, &lib) };
                    let written = write_artwork(&root, &rel, &t.artwork, &mut created).unwrap_or_default();
                    if !written.is_empty() && !hash.is_empty() {
                        artwork_record.retain(|_, v| *v != written);
                        artwork_record.insert(hash, written.clone());
                    }
                    written
                }
            }
        } else {
            String::new()
        };
        let row_duration = if t.raw_samples > 0 && t.sample_rate > 0 && t.duration <= 0.0 { full_len } else { t.duration };
        let dt = DevTrack {
            id: dev_id,
            title: t.display_title(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            album_artist: t.album_artist.clone(),
            genre: t.genre.clone(),
            label: t.label.clone(),
            remixer: t.remixer.clone(),
            original_artist: t.original_artist.clone(),
            composer: t.composer.clone(),
            key_name: row_key_name(t),
            comment: t.comment.clone(),
            mix_name: t.mix_name.clone(),
            message: t.message.clone(),
            lyricist: t.lyricist.clone(),
            year: t.year.clamp(0, 9999) as u16,
            track_no: t.track_no.max(0) as u32,
            disc_no: t.disc_no.max(0) as u16,
            // Whole seconds, cut not rounded (see MECHANICS.md: the two real exports with audio
            // lengths, 172.43 s -> 172 and 128.05 s -> 128, fit both; rekordbox's length is
            // the tag library's whole-second length, which truncates).
            duration: (row_duration + 1e-6).floor().clamp(0.0, 65535.0) as u16,
            bpm100: row_tempo(et.grid.as_ref(), full_len.max(t.duration), t.bpm),
            rating: t.rating.min(5),
            color: t.color.min(8),
            bitrate: t.bitrate,
            sample_rate: t.sample_rate,
            sample_depth: if t.bit_depth > 0 { t.bit_depth as u16 } else { 16 },
            file_size: std::fs::metadata(root.join(usb_path.trim_start_matches('/'))).map(|m| m.len()).unwrap_or(src_len).min(u32::MAX as u64) as u32,
            file_type: file_type_code(&ext),
            file_path: usb_path.clone(),
            analyze_path: format!("{base}.DAT"),
            date_added: Some(normalize_date(&t.date_added)).filter(|d| !d.is_empty()).unwrap_or_else(|| today.clone()),
            release_date: normalize_date(&t.release_date),
            analyze_date: today.clone(),
            artwork_path: if artwork_path.is_empty() { prev.artwork_path.clone() } else { artwork_path },
            play_count: prev.play_count,
            autoload: t.autoload_hotcue,
            source: t.path.clone(),
            tags: et.tags.iter().map(|(c, x)| tag_key(c, x)).collect(),
            raw_head: prev.raw_head.clone(),
            // Slot 2 counts exports/changes of the row ("1" on a new row, higher on rows
            // exported again: num_rows holds 1 … 6+): one more for a row that was on the drive.
            raw_strings: bump_export_count(prev.raw_strings.clone()),
        };
        lib.tracks.insert(dev_id, dt);
        map.insert(t.id, dev_id);
    }

    // Playlists: merge by path of names (same name under same parent is replaced).
    progress(Progress::Step { done: total, total, text: "Write to the device".into() });
    let mut node_ids = read_node_record(&root);
    let mut claimed: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for n in &req.nodes {
        merge_node(&mut lib, 0, n, &map, &mut node_ids, &mut claimed);
    }
    // Synchronisation: lists that left the library's selection go, with their tracks when
    // asked and no remaining playlist uses them.
    let mut doomed_files: Vec<PathBuf> = vec![];
    if !req.remove_nodes.is_empty() {
        let before = lib.nodes.len();
        let orphaned = drop_nodes(&mut lib, &req.remove_nodes);
        report.removed_lists = before - lib.nodes.len();
        if req.delete_unreferenced {
            let gone: Vec<u32> = orphaned.into_iter().filter(|t| !lib.nodes.iter().any(|n| n.entries.contains(t))).collect();
            report.removed_tracks = gone.iter().filter(|t| lib.tracks.contains_key(t)).count();
            doomed_files = remove_tracks(&mut lib, &root, &gone);
        }
    }
    node_ids.retain(|_, dev| lib.nodes.iter().any(|n| n.id == *dev));
    if let Some(name) = &req.device_name {
        lib.device_name = pdb::clip_chars(name.trim(), 63).to_string();
    }
    if let Some(names) = &req.color_names {
        if names.len() == 8 {
            lib.color_names = names.iter().map(|n| pdb::clip_chars(n.trim(), 63).to_string()).collect();
        }
    }
    if lib.nodes.len() > 1000 {
        return Err(anyhow!("The number of lists and folders cannot exceed 1000 on one USB device."));
    }
    // My Tag categories: the app's current configuration.
    if !req.tag_categories.is_empty() {
        lib.tag_categories = req.tag_categories.clone();
    }
    if cancel.load(Relaxed) {
        return Err(anyhow!("Export was stopped. The device library was not changed, and files copied by this export were removed."));
    }
    lib.browse = Some(req.browse.clone());
    // Sidecar with local sources and the cue record (Recordbox's own; never read by players).
    // Written first so a finished-after-interruption export has them too; entries for files
    // an undone export removed are simply never looked up.
    let _ = std::fs::create_dir_all(root.join(".Recordbox"));
    // Journaled, so an undone export also puts these back.
    created.will_replace(&sidecar_path(&root))?;
    // Sorted, so the same content always gives the same bytes.
    let _ = write_atomic(&sidecar_path(&root), &serde_json::to_vec_pretty(&sources.iter().collect::<BTreeMap<_, _>>()).unwrap_or_default());
    cue_record.retain(|path, _| lib.tracks.values().any(|t| &t.file_path == path));
    created.will_replace(&cue_record_path(&root))?;
    let _ = write_cue_record(&root, &cue_record);
    artwork_record.retain(|_, rel| lib.tracks.values().any(|t| &t.artwork_path == rel));
    created.will_replace(&artwork_record_path(&root))?;
    let _ = write_atomic(&artwork_record_path(&root), &serde_json::to_vec_pretty(&artwork_record).unwrap_or_default());
    created.will_replace(&node_record_path(&root))?;
    let _ = write_atomic(&node_record_path(&root), &serde_json::to_vec_pretty(&node_ids.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<String, u32>>()).unwrap_or_default());
    // Player settings, as rekordbox writes them with every export: part of the journaled
    // export, and a failure to write them fails it.
    std::fs::create_dir_all(root.join("PIONEER"))?;
    for (name, bytes) in req.settings.merged_onto_drive(&root.join("PIONEER")).files() {
        let p = root.join("PIONEER").join(name);
        created.will_replace(&p)?;
        write_atomic(&p, &bytes).map_err(|e| anyhow!("writing the player settings file {name}: {e}"))?;
    }
    backup_device_db(&root);
    for f in &doomed_files {
        created.will_delete(f)?;
    }
    write_device_journaled(&root, &lib, &mut created)?;
    created.finish();

    report.skipped = skipped.clone();
    report.tracks_on_device = lib.tracks.len();
    report.playlists_on_device = lib.nodes.iter().filter(|n| !n.folder).count();
    progress(Progress::Report(report));
    let mut msg = format!("Export completed: {} tracks, {} playlists on the device", lib.tracks.len(), lib.nodes.iter().filter(|n| !n.folder).count());
    if has_onelibrary(&root) {
        msg.push_str(". Note: this drive also has a OneLibrary database (written by rekordbox 7.2.11 or later), which recordbox does not update yet. Players that read OneLibrary will not show these changes; players that read the standard device library will.");
    }
    if !skipped.is_empty() {
        msg.push_str(&format!(". {} track(s) were not exported: {}", skipped.len(), short_list(&skipped, 5)));
    }
    Ok(msg)
}

fn merge_node(lib: &mut DeviceLibrary, parent: u32, n: &ExportNode, map: &HashMap<i64, u32>, node_ids: &mut HashMap<i64, u32>, claimed: &mut std::collections::HashSet<u32>) {
    // The device node this library playlist became last time (same parent, same kind), else a
    // node of the same name that no other playlist of this export or of the record owns. Two
    // playlists with one name in one folder therefore stay two device playlists.
    let free = |x: &DevNode, claimed: &std::collections::HashSet<u32>| x.parent == parent && x.folder == n.folder && !claimed.contains(&x.id);
    let by_identity = (n.id != 0).then(|| node_ids.get(&n.id).copied()).flatten().filter(|d| lib.nodes.iter().any(|x| x.id == *d && free(x, claimed)));
    let owned_by_other = |x: &DevNode| n.id != 0 && node_ids.iter().any(|(k, v)| *v == x.id && *k != n.id);
    let existing = by_identity.or_else(|| lib.nodes.iter().find(|x| free(x, claimed) && x.name == n.name && !owned_by_other(x)).map(|x| x.id));
    let id = match existing {
        Some(id) => id,
        None => {
            let id = lib.nodes.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            let seq = lib.nodes.iter().filter(|x| x.parent == parent).count() as u32;
            lib.nodes.push(DevNode { id, parent, name: n.name.clone(), folder: n.folder, seq, entries: vec![] });
            id
        }
    };
    claimed.insert(id);
    if n.id != 0 {
        node_ids.insert(n.id, id);
    }
    if let Some(node) = lib.nodes.iter_mut().find(|x| x.id == id) {
        // A playlist renamed in the library keeps its device copy, under the new name.
        node.name = n.name.clone();
        if !n.folder {
            node.entries = n.tracks.iter().filter_map(|t| map.get(t).copied()).collect();
        }
    }
    for c in &n.children {
        merge_node(lib, id, c, map, node_ids, claimed);
    }
}

fn node_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("nodes.json")
}

fn artwork_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("artwork.json")
}

/// Which device node each library playlist/folder became (library ID -> device node ID).
pub fn read_node_record(root: &Path) -> HashMap<i64, u32> {
    let m: HashMap<String, u32> = std::fs::read_to_string(node_record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    m.into_iter().filter_map(|(k, v)| k.parse::<i64>().ok().map(|k| (k, v))).collect()
}

/// Artwork files Recordbox wrote to this drive, by SHA-256 of the local picture.
fn read_artwork_record(root: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(artwork_record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn hex(b: [u8; 32]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One more in the row's export counter (string slot 2) for a row that was read from a drive.
fn bump_export_count(mut raw: Vec<String>) -> Vec<String> {
    if let Some(s) = raw.get_mut(2) {
        if let Ok(n) = s.trim().parse::<u32>() {
            *s = (n + 1).min(999_999).to_string();
        }
    }
    raw
}

/// Remove nodes and everything under them; returns the tracks their playlists held.
fn drop_nodes(lib: &mut DeviceLibrary, ids: &[u32]) -> Vec<u32> {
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

/// Extensions of a track's analysis files (.3EX is rekordbox 7's, carried over when present).
pub const ANLZ_EXTS: [&str; 4] = ["DAT", "EXT", "2EX", "3EX"];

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

/// Set the device label rekordbox keeps in its synchronisation history row.
pub fn set_device_name(root: &Path, name: &str) -> Result<()> {
    change_device(root, |lib| {
        lib.device_name = pdb::clip_chars(name.trim(), 63).to_string();
        Ok(vec![])
    })
    .map(|_| ())
}

/// Write via a temporary file that is flushed to the device before it replaces `path`.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    write_tmp(path, data)?;
    publish_tmp(path)
}

fn tmp_for(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.tmp_write", path.file_name().unwrap_or_default().to_string_lossy()))
}

fn write_tmp(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(tmp_for(path))?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}

fn publish_tmp(path: &Path) -> Result<()> {
    std::fs::rename(tmp_for(path), path)?;
    if let Some(p) = path.parent() {
        sync_dir(p);
    }
    Ok(())
}

/// Folder of artwork number `n`: 20 numbers per folder, `n / 20 + 1` in five digits, as real
/// exports number them (num_rows: /PIONEER/Artwork/00001 holds a1–a19, 00002 a20–a39, …,
/// 00111 a2200–a2210).
pub fn artwork_rel(n: u32) -> String {
    format!("/PIONEER/Artwork/{:05}/a{n}.jpg", n / 20 + 1)
}

/// The number in an artwork path ("/PIONEER/Artwork/00002/a21.jpg" -> 21).
fn artwork_number(rel: &str) -> Option<u32> {
    let name = rel.rsplit('/').next()?;
    name.strip_prefix('a')?.strip_suffix(".jpg")?.parse().ok()
}

/// The next artwork file name: one above the highest number the library uses (numbers are
/// not reused in real exports), skipping any file already on the drive.
fn free_artwork_name(root: &Path, lib: &DeviceLibrary) -> String {
    let top = lib.tracks.values().filter_map(|t| artwork_number(&t.artwork_path)).max().unwrap_or(0);
    (top + 1..)
        .map(artwork_rel)
        .find(|rel| {
            let p = root.join(rel.trim_start_matches('/'));
            let m = p.with_file_name(format!("{}_m.jpg", p.file_stem().unwrap_or_default().to_string_lossy()));
            !p.exists() && !m.exists()
        })
        .unwrap()
}

/// Write a track's artwork (80 px and the 240 px "_m" variant) at `rel`.
fn write_artwork(root: &Path, rel: &str, src: &str, created: &mut Created) -> Result<String> {
    let img = image::open(src)?;
    let small_p = root.join(rel.trim_start_matches('/'));
    let stem = small_p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let big_p = small_p.with_file_name(format!("{stem}_m.jpg"));
    std::fs::create_dir_all(small_p.parent().unwrap())?;
    created.will_replace(&small_p)?;
    created.will_replace(&big_p)?;
    let small = img.resize_to_fill(80, 80, image::imageops::FilterType::Triangle).to_rgb8();
    small.save(&small_p)?;
    let big = img.resize_to_fill(240, 240, image::imageops::FilterType::Triangle).to_rgb8();
    big.save(&big_p)?;
    Ok(rel.to_string())
}

pub fn free_space(root: &Path) -> Option<u64> {
    let out = std::process::Command::new("/bin/df").arg("-k").arg(root).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let line = s.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    cols.get(3)?.parse::<u64>().ok().map(|k| k * 1024)
}

pub fn total_space(root: &Path) -> Option<u64> {
    let out = std::process::Command::new("/bin/df").arg("-k").arg(root).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let line = s.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    cols.get(1)?.parse::<u64>().ok().map(|k| k * 1024)
}

/// Write both databases under the export's journal: fully written and flushed, then "P",
/// then the two renames.
fn write_device_journaled(root: &Path, lib: &DeviceLibrary, created: &mut Created) -> Result<()> {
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

#[cfg(test)]
mod tests {
    /// Rewriting a rekordbox-made export.pdb keeps every track's unmanaged bytes and strings.
    #[test]
    fn rewrite_keeps_unmanaged_track_fields() {
        use crate::export::fixtures;
        let Some(bytes) = fixtures::read(fixtures::DEMO_DB) else { return };
        let a = parse_pdb(bytes).unwrap();
        assert!(!a.tracks.is_empty());
        let b = parse_pdb(build_export_pdb(&a)).unwrap();
        assert_eq!(a.tracks.len(), b.tracks.len());
        for (id, ta) in &a.tracks {
            let tb = &b.tracks[id];
            assert_eq!(ta.raw_strings, tb.raw_strings, "strings of track {id}");
            for range in [0x04..0x08, 0x14..0x1c, 0x56..0x58] {
                assert_eq!(ta.raw_head[range.clone()], tb.raw_head[range.clone()], "header bytes {range:?} of track {id}");
            }
            let ids = [0x0c, 0x1c, 0x20, 0x24, 0x28, 0x2c, 0x3c, 0x40, 0x44, 0x48];
            let diff: Vec<usize> = (0..0x5c).filter(|&i| i != 2 && i != 3 && !ids.iter().any(|&o| i >= o && i < o + 4) && ta.raw_head[i] != tb.raw_head[i]).collect();
            assert!(diff.is_empty(), "track {id}: header bytes {diff:x?} changed");
            assert_eq!((ta.title.clone(), ta.artist.clone(), ta.album.clone(), ta.genre.clone(), ta.bpm100, ta.key_name.clone()), (tb.title.clone(), tb.artist.clone(), tb.album.clone(), tb.genre.clone(), tb.bpm100, tb.key_name.clone()));
        }
    }

    /// The fixed tables Recordbox writes (colours, columns, menu, sort, table 19) match a real
    /// rekordbox export row for row, byte for byte (rekordcrate's demo_tracks export).
    #[test]
    fn fixed_tables_match_a_real_rekordbox_export() {
        use crate::export::fixtures;
        let Some(bytes) = fixtures::read(fixtures::DEMO_DB) else { return };
        let real = pdb::Database::parse(bytes.clone()).unwrap();
        let ours = pdb::Database::parse(build_export_pdb(&parse_pdb(bytes).unwrap())).unwrap();
        for t in [6u32, 16, 17, 18, 19] {
            let a: Vec<Vec<u8>> = real.rows(t).into_iter().map(|(h, o)| real.row_bytes(h, o).to_vec()).collect();
            let b: Vec<Vec<u8>> = ours.rows(t).into_iter().map(|(h, o)| ours.row_bytes(h, o).to_vec()).collect();
            assert_eq!(a.len(), b.len(), "table {t} row count");
            for (i, (x, y)) in a.iter().zip(&b).enumerate() {
                // Rows are compared over the shorter length (row_bytes runs to the heap's end).
                let mut n = x.len().min(y.len());
                if t == 19 {
                    // The row itself (the rest of row_bytes is page padding and footer).
                    n = n.min(32);
                }
                let (mut x, mut y) = (x[..n].to_vec(), y[..n].to_vec());
                if t == 19 {
                    // The export date (a short string at 12..23) is the day of the export, and
                    // the u16 at 2..4 varies between real exports with no rule found yet (0,
                    // 0x160, 0x20 for 0, 2 and 3,886 tracks).
                    for v in [&mut x, &mut y] {
                        v[12..23].fill(0);
                        v[2..4].fill(0);
                    }
                }
                let diff: Vec<usize> = (0..n).filter(|&k| x[k] != y[k]).collect();
                assert!(diff.is_empty(), "table {t} row {i}: bytes {diff:?} differ (rekordbox {:?}, recordbox {:?})", diff.iter().map(|&k| x[k]).collect::<Vec<_>>(), diff.iter().map(|&k| y[k]).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn default_browse_matches_original_tables() {
        let d = UsbBrowse::default();
        // Category page defaults: ARTIST, ALBUM, TRACK, KEY, PLAYLIST, HISTORY, SEARCH,
        // MATCHING, FOLDER, DATE ADDED.
        assert_eq!(d.categories, vec![2, 3, 4, 11, 17, 19, 20, 27, 24, 22]);
        // Sort page defaults: DEFAULT, ALPHABET, ARTIST, ALBUM, BPM, RATING, KEY.
        assert_eq!(d.sorts, vec![0x19, 0x1a, 2, 3, 5, 6, 11]);
        // Writing the defaults reproduces the original rows byte for byte.
        let mut lib = DeviceLibrary::default();
        let plain = build_export_pdb(&lib);
        lib.browse = Some(d);
        assert_eq!(build_export_pdb(&lib), plain);
    }

    #[test]
    fn anlz_numbering_matches_original() {
        let base = std::env::temp_dir().join(format!("recordbox_anlz_num_{}", std::process::id()));
        let case = |files: &[&str]| -> String {
            let d = base.join(files.join("_").replace('.', "-"));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            for f in files {
                std::fs::write(d.join(f), b"x").unwrap();
            }
            next_anlz_name(&d, None)
        };
        assert_eq!(case(&[]), "ANLZ0000");
        assert_eq!(case(&["ANLZ0000.DAT", "ANLZ0000.EXT"]), "ANLZ0001");
        assert_eq!(case(&["ANLZFFFFFFFF.DAT"]), "ANLZ0000");
        assert_eq!(case(&["ANLZ7FFFFFFF.DAT"]), "ANLZ80000000");
        assert_eq!(case(&["anlz0003.anything"]), "ANLZ0004");
        assert_eq!(case(&["ANLZGGGG.DAT"]), "ANLZ0001");
        // A number reserved earlier in the same export counts even before its file exists.
        let d = base.join("reserved");
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(next_anlz_name(&d, Some(&0)), "ANLZ0001");
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(anlz_base("/PIONEER/USBANLZ/P016/0000875E/ANLZ0003.DAT").as_deref(), Some("/PIONEER/USBANLZ/P016/0000875E/ANLZ0003"));
        assert_eq!(anlz_base("/Contents/x.DAT"), None);
    }

    use super::*;
    #[test]
    fn media_paths_follow_rules() {
        assert_eq!(media_dir("", ""), "/Contents/UnknownArtist/UnknownAlbum");
        assert_eq!(media_dir("AC/DC", "Back: In ~ Black?"), "/Contents/AC_DC/Back_ In _ Black_");
        let f = file_candidate(&"x".repeat(80), "mp3", None);
        assert_eq!(f.chars().count(), 48);
        assert!(file_candidate("song", "mp3", Some(2)).ends_with("song-2.mp3"));
    }

    #[test]
    fn device_roundtrip() {
        let mut lib = DeviceLibrary::default();
        for i in 1..=60u32 {
            lib.tracks.insert(
                i,
                DevTrack {
                    id: i,
                    title: format!("Track {i} – ünïcode"),
                    artist: format!("Artist {}", i % 7),
                    album: format!("Album {}", i % 5),
                    genre: "House".into(),
                    key_name: "Am".into(),
                    bpm100: 12800,
                    file_path: format!("/Contents/A/B/t{i}.mp3"),
                    analyze_path: "/PIONEER/USBANLZ/P000/00000000/ANLZ0000.DAT".into(),
                    file_type: 1,
                    rating: 3,
                    tags: vec![tag_key("Genre", "Techno")],
                    ..Default::default()
                },
            );
        }
        lib.nodes.push(DevNode { id: 1, parent: 0, name: "Folder".into(), folder: true, seq: 0, entries: vec![] });
        lib.nodes.push(DevNode { id: 2, parent: 1, name: "Set".into(), folder: false, seq: 0, entries: vec![3, 1, 2] });
        lib.tag_categories = vec![("Genre".into(), vec!["Techno".into()])];
        let bytes = build_export_pdb(&lib);
        let _ = std::fs::write(std::env::temp_dir().join("recordbox_sample_export.pdb"), &bytes);
        let _ = std::fs::write(std::env::temp_dir().join("recordbox_sample_exportExt.pdb"), build_export_ext(&lib));
        let back = parse_pdb(bytes).unwrap();
        assert_eq!(back.tracks.len(), 60);
        assert_eq!(back.tracks[&5].title, "Track 5 – ünïcode");
        assert_eq!(back.tracks[&5].artist, "Artist 5");
        assert_eq!(back.tracks[&5].album, "Album 0");
        assert_eq!(back.tracks[&5].key_name, "Am");
        assert_eq!(back.nodes.len(), 2);
        assert_eq!(back.nodes.iter().find(|n| n.id == 2).unwrap().entries, vec![3, 1, 2]);
        let ext = build_export_ext(&lib);
        let mut l2 = back.clone();
        read_ext_tags(ext, &mut l2).unwrap();
        assert_eq!(l2.tag_categories[0].1, vec!["Techno".to_string()]);
        assert_eq!(l2.tracks[&1].tags, vec![tag_key("Genre", "Techno")]);
    }

    /// A cue moved on a player (the drive's analysis file rewritten) is found; an untouched one is not.
    #[test]
    fn finds_cues_changed_on_players() {
        let root = std::env::temp_dir().join(format!("recordbox_player_edits_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let base = "/PIONEER/USBANLZ/P000/00000001/ANLZ0000";
        let dir = root.join(base.trim_start_matches('/')).parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&dir).unwrap();
        let w = Waveform { frames: vec![[10; 8]; 50], ..Default::default() };
        let cue = |start: f64| Cue { id: 0, track_id: 0, kind: CueKind::Hot, slot: 0, start, end: None, color: 0, comment: String::new(), active_loop: false };
        let write = |cues: &[Cue]| {
            let f = anlz::build("/Contents/a.mp3", &[], &w, cues, 0, 44100);
            let b = root.join(base.trim_start_matches('/'));
            std::fs::write(b.with_extension("DAT"), &f.dat).unwrap();
            std::fs::write(b.with_extension("EXT"), &f.ext).unwrap();
            anlz::cue_fingerprint(&anlz::parse_cues(&anlz::section_list(&f.ext), &anlz::section_list(&f.dat)))
        };
        let fp = write(&[cue(1.0)]);
        let mut lib = DeviceLibrary::default();
        lib.tracks.insert(1, DevTrack { id: 1, title: "A".into(), file_path: "/Contents/a.mp3".into(), analyze_path: format!("{base}.DAT"), ..Default::default() });
        write_cue_record(&root, &HashMap::from([("/Contents/a.mp3".to_string(), fp.clone())])).unwrap();
        // As if the export had happened a minute ago.
        let backdate = |p: &Path| std::fs::File::options().write(true).open(p).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        backdate(&cue_record_path(&root));
        assert!(player_cue_edits(&root, &lib).is_empty());
        assert_eq!(fp, anlz::local_cue_fingerprint(&[cue(1.0)]));
        write(&[cue(2.0)]);
        let edits = player_cue_edits(&root, &lib);
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].exported, fp);
        assert_eq!(edits[0].cues[0].start, 2.0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn finds_and_deletes_only_unused_files() {
        let root = std::env::temp_dir().join(format!("recordbox_unused_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mk = |rel: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"x").unwrap();
            p
        };
        mk("Contents/A/kept.mp3");
        let orphan = mk("Contents/B/old.mp3");
        mk("PIONEER/USBANLZ/P001/0000AAAA/ANLZ0000.DAT");
        mk("PIONEER/USBANLZ/P001/0000AAAA/ANLZ0000.EXT");
        let orphan_anlz = mk("PIONEER/USBANLZ/P002/0000BBBB/ANLZ0000.DAT");
        mk("PIONEER/Artwork/00001/a1.jpg");
        mk("PIONEER/Artwork/00001/a1_m.jpg");
        mk("Contents/A/.DS_Store");
        // Spelled differently on the drive (decomposed accent, other case): still used.
        mk("Contents/A/Cafe\u{301}.mp3");
        let mut lib = DeviceLibrary::default();
        lib.tracks.insert(2, DevTrack { id: 2, file_path: "/Contents/A/CAFÉ.mp3".into(), ..Default::default() });
        lib.tracks.insert(1, DevTrack { id: 1, file_path: "/Contents/A/kept.mp3".into(), analyze_path: "/PIONEER/USBANLZ/P001/0000AAAA/ANLZ0000.DAT".into(), artwork_path: "/PIONEER/Artwork/00001/a1.jpg".into(), ..Default::default() });
        let found: Vec<PathBuf> = unused_files(&root, &lib).into_iter().map(|f| f.0).collect();
        assert_eq!(found, { let mut v = vec![orphan.clone(), orphan_anlz.clone()]; v.sort(); v });
        // Deletion re-reads the drive's library: with no export.pdb there, every file is
        // unused, so only the listed ones go.
        let n = delete_unused(&root, &found).unwrap();
        assert_eq!(n, 2);
        assert!(!root.join("Contents/B").exists() && !root.join("PIONEER/USBANLZ/P002").exists());
        assert!(root.join("Contents/A/kept.mp3").exists() && root.join("PIONEER/Artwork/00001/a1_m.jpg").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn drives_from_before_the_rename_keep_their_data() {
        let root = std::env::temp_dir().join(format!("recordbox_rename_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".PrepDeck/journal")).unwrap();
        std::fs::write(root.join(".PrepDeck/cues.json"), b"{\"/Contents/a.mp3\":\"x\"}").unwrap();
        // An unfinished export's journal must still be found after the move.
        std::fs::write(root.join(".PrepDeck/journal/journal.log"), b"B\n").unwrap();
        assert_eq!(read_cue_record(&root).len(), 0, "nothing read before the move");
        let undone = recover_device(&root);
        assert!(undone.is_some(), "the old folder's journal was recovered");
        assert!(!root.join(".PrepDeck").exists() && root.join(".Recordbox").is_dir());
        assert_eq!(read_cue_record(&root).get("/Contents/a.mp3").map(String::as_str), Some("x"));
        // A drive that already has the new folder is left alone.
        std::fs::create_dir_all(root.join(".PrepDeck")).unwrap();
        migrate_app_dir(&root);
        assert!(root.join(".PrepDeck").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn artwork_names_avoid_used_and_existing_files() {
        let root = std::env::temp_dir().join(format!("recordbox_art_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("PIONEER/Artwork/00001");
        std::fs::create_dir_all(&dir).unwrap();
        // a2_m.jpg exists on the drive (from rekordbox); a1 is used by a track in the library.
        std::fs::write(dir.join("a2_m.jpg"), b"x").unwrap();
        let mut lib = DeviceLibrary::default();
        lib.tracks.insert(9, DevTrack { id: 9, artwork_path: "/PIONEER/Artwork/00001/a1.jpg".into(), ..Default::default() });
        assert_eq!(free_artwork_name(&root, &lib), "/PIONEER/Artwork/00001/a3.jpg");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_real_rekordbox_export_if_available() {
        use crate::export::fixtures;
        let bytes = match std::env::var_os("PREPDECK_FIXTURE_PDB") {
            Some(p) => std::fs::read(p).expect("read PREPDECK_FIXTURE_PDB"),
            None => match fixtures::read(fixtures::OTHER_DB) {
                Some(data) => data,
                None => return,
            }
        };
        let lib = parse_pdb(bytes).unwrap();
        assert!(!lib.tracks.is_empty());
        for t in lib.tracks.values() {
            assert!(t.file_path.starts_with("/Contents"));
        }
    }
}
