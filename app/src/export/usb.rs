//! USB export: gets the tracks and playlists ready and lets the C library put them on the drive
//! (see c_export.rs). Also reads a drive, and changes one in other ways.

use super::anlz;
pub use super::device_library::*;
pub use super::journal::*;
pub use super::names::*;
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
    pub(crate) fn has_rb_phrases(&self) -> bool {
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
    if let Err(e) = read_device(&root) {
        return Err(anyhow!("Device library is corrupted ({e}). Nothing was changed."));
    }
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

    let (mut report, onelibrary) = super::c_export::run(&req, &phrases, progress, cancel)?;
    skipped.append(&mut report.skipped);
    report.skipped = skipped.clone();
    let mut msg = format!("Export completed: {} tracks, {} playlists on the device", report.tracks_on_device, report.playlists_on_device);
    progress(Progress::Report(report));
    if onelibrary {
        msg.push_str(". Note: this drive also has a OneLibrary database (written by rekordbox 7.2.11 or later), which recordbox does not update yet. Players that read OneLibrary will not show these changes; players that read the standard device library will.");
    }
    if !skipped.is_empty() {
        msg.push_str(&format!(". {} track(s) were not exported: {}", skipped.len(), short_list(&skipped, 5)));
    }
    Ok(msg)
}

fn node_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("nodes.json")
}

/// Which device node each library playlist/folder became (library ID -> device node ID).
pub fn read_node_record(root: &Path) -> HashMap<i64, u32> {
    let m: HashMap<String, u32> = std::fs::read_to_string(node_record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    m.into_iter().filter_map(|(k, v)| k.parse::<i64>().ok().map(|k| (k, v))).collect()
}

pub(crate) fn hex(b: [u8; 32]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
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
