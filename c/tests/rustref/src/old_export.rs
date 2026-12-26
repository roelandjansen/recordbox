//! The export as the app did it in Rust before it used the C library: the reference for
//! tests/parity_export.sh. Nothing else uses it, so it stays as it is.

use crate::usb::*;
use crate::model::*;
use crate::{anlz, pdb};
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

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

/// Artwork files Recordbox wrote to this drive, by SHA-256 of the local picture.
fn read_artwork_record(root: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(artwork_record_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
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

/// The number in an artwork path ("/PIONEER/Artwork/00002/a21.jpg" -> 21).
fn artwork_number(rel: &str) -> Option<u32> {
    let name = rel.rsplit('/').next()?;
    name.strip_prefix('a')?.strip_suffix(".jpg")?.parse().ok()
}

/// Folder of artwork number `n`: 20 numbers per folder, `n / 20 + 1` in five digits, as real
/// exports number them (num_rows: /PIONEER/Artwork/00001 holds a1–a19, 00002 a20–a39, …,
/// 00111 a2200–a2210).
pub fn artwork_rel(n: u32) -> String {
    format!("/PIONEER/Artwork/{:05}/a{n}.jpg", n / 20 + 1)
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


fn sidecar_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("device.json")
}

fn cue_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("cues.json")
}

fn node_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("nodes.json")
}

fn artwork_record_path(root: &Path) -> PathBuf {
    root.join(".Recordbox").join("artwork.json")
}

fn short_list(items: &[String], n: usize) -> String {
    let mut s = items.iter().take(n).cloned().collect::<Vec<_>>().join("; ");
    if items.len() > n {
        s.push_str(&format!("; and {} more", items.len() - n));
    }
    s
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

