//! How backups were made and put back before the C library did it, and a comparison of the two.

use crate::db::c_file::{check, State};
use crate::db::Db;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};


pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub app: String,
    pub format: u32,
    pub created: String,
    pub schema: i64,
    pub tracks: usize,
    pub artwork_files: usize,
    /// (original path, entry in the archive).
    pub music: Vec<(String, String)>,
    /// Music files that could not be read when the backup was made.
    pub music_missing: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub tracks: usize,
    pub artwork: usize,
    pub music: usize,
    pub music_missing: usize,
    pub bytes: u64,
}

/// Progress: (done, total, what is being written).
pub type Progress<'a> = &'a dyn Fn(u64, u64, &str);

fn cancelled(c: &AtomicBool) -> Result<()> {
    if c.load(Ordering::Relaxed) {
        bail!("cancelled");
    }
    Ok(())
}

pub fn is_cancel(e: &anyhow::Error) -> bool {
    e.to_string() == "cancelled"
}

pub(super) fn stored() -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true)
}

fn add_file(zw: &mut zip::ZipWriter<std::fs::File>, name: &str, src: &Path, cancel: &AtomicBool) -> Result<u64> {
    let mut f = std::fs::File::open(src).with_context(|| format!("open {}", src.display()))?;
    zw.start_file(name, stored())?;
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0u64;
    loop {
        cancelled(cancel)?;
        let k = f.read(&mut buf)?;
        if k == 0 {
            break;
        }
        zw.write_all(&buf[..k])?;
        n += k as u64;
    }
    Ok(n)
}

/// Write a backup of the library at `db_path` to `dest`. The archive appears under its final
/// name only once it is complete.
pub fn write_backup(db_path: &Path, artwork_dir: &Path, dest: &Path, with_music: bool, progress: Progress, cancel: &AtomicBool) -> Result<Summary> {
    let tmp = dest.with_extension("partial");
    let r = write_backup_to(db_path, artwork_dir, &tmp, with_music, progress, cancel);
    match r {
        Ok(mut s) => {
            std::fs::rename(&tmp, dest)?;
            s.bytes = dest.metadata().map(|m| m.len()).unwrap_or(0);
            Ok(s)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn write_backup_to(db_path: &Path, artwork_dir: &Path, tmp: &Path, with_music: bool, progress: Progress, cancel: &AtomicBool) -> Result<Summary> {
    progress(0, 1, "Preparing backup...");
    // A consistent snapshot, taken through a second connection (it includes the write-ahead log).
    let snap = tmp.with_extension("snapshot.db");
    let _ = std::fs::remove_file(&snap);
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(snap.clone());
    let (schema, tracks, prefs): (i64, Vec<String>, Option<String>) = {
        Db::open_copy(db_path)?.copy_to(&snap)?;
        let s = Db::open_copy(&snap)?;
        let tracks = s.all_tracks()?.into_iter().map(|t| t.path).collect();
        (s.version(), tracks, s.setting("prefs"))
    };
    cancelled(cancel)?;
    let art: Vec<PathBuf> = std::fs::read_dir(artwork_dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
    let music: Vec<&String> = if with_music { tracks.iter().collect() } else { vec![] };
    let size = |p: &Path| p.metadata().map(|m| m.len()).unwrap_or(0);
    let total: u64 = size(&snap) + art.iter().map(|p| size(p)).sum::<u64>() + music.iter().map(|p| size(Path::new(p))).sum::<u64>();
    let mut done = 0u64;

    let mut zw = zip::ZipWriter::new(std::fs::File::create(tmp).with_context(|| format!("create {}", tmp.display()))?);
    progress(done, total, "Database file");
    done += add_file(&mut zw, "library.db", &snap, cancel)?;
    if let Some(p) = &prefs {
        zw.start_file("preferences.json", stored())?;
        zw.write_all(p.as_bytes())?;
    }
    let mut artwork_files = 0;
    for a in &art {
        let Some(name) = a.file_name().and_then(|n| n.to_str()) else { continue };
        progress(done, total, "Analysis and image files");
        done += add_file(&mut zw, &format!("artwork/{name}"), a, cancel)?;
        artwork_files += 1;
    }
    let mut map = vec![];
    let mut missing = vec![];
    for (i, p) in music.iter().enumerate() {
        let src = Path::new(p.as_str());
        let name = src.file_name().and_then(|n| n.to_str()).unwrap_or("track");
        if !src.is_file() {
            missing.push(p.to_string());
            continue;
        }
        progress(done, total, name);
        let entry = format!("music/{i}/{name}");
        match add_file(&mut zw, &entry, src, cancel) {
            Ok(n) => {
                done += n;
                map.push((p.to_string(), entry));
            }
            Err(e) if is_cancel(&e) => return Err(e),
            // An unreadable music file does not stop the backup; it is listed in the manifest.
            Err(_) => {
                zw.abort_file()?;
                missing.push(p.to_string());
            }
        }
    }
    let m = Manifest { app: "recordbox".into(), format: FORMAT, created: chrono::Local::now().to_rfc3339(), schema, tracks: tracks.len(), artwork_files, music: map, music_missing: missing };
    zw.start_file("manifest.json", stored())?;
    zw.write_all(&serde_json::to_vec_pretty(&m)?)?;
    let f = zw.finish()?;
    f.sync_all()?;
    progress(total, total, "");
    Ok(Summary { tracks: m.tracks, artwork: m.artwork_files, music: m.music.len(), music_missing: m.music_missing.len(), bytes: 0 })
}

/// A validated backup, unpacked and ready to be put in place.
#[derive(Debug)]
#[allow(dead_code)]
pub struct Staged {
    pub manifest: Manifest,
    /// The snapshot, upgraded to the current schema and with artwork paths pointing at this
    /// computer's artwork folder.
    pub db: PathBuf,
    pub work_dir: PathBuf,
    pub music_restored: usize,
    /// Music files that could not be put back at their original place.
    pub music_failed: Vec<String>,
}

pub fn read_manifest(archive: &Path) -> Result<Manifest> {
    let mut za = zip::ZipArchive::new(std::fs::File::open(archive)?).map_err(|_| anyhow!("This file is not a recordbox library backup."))?;
    let mut s = String::new();
    za.by_name("manifest.json").map_err(|_| anyhow!("This file is not a recordbox library backup."))?.read_to_string(&mut s)?;
    let m: Manifest = serde_json::from_str(&s).map_err(|_| anyhow!("The backup's contents list cannot be read."))?;
    // Archives written before the name was lowercased say "Recordbox".
    if !m.app.eq_ignore_ascii_case("recordbox") {
        bail!("This file is not a recordbox library backup.");
    }
    if m.format > FORMAT {
        bail!("This backup was made by a newer version of recordbox.");
    }
    if za.by_name("library.db").is_err() {
        bail!("The backup has no database file.");
    }
    Ok(m)
}

fn extract(za: &mut zip::ZipArchive<std::fs::File>, entry: &str, dest: &Path, cancel: &AtomicBool) -> Result<u64> {
    let mut e = za.by_name(entry)?;
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = dest.with_extension("restoring");
    let mut out = std::fs::File::create(&tmp)?;
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(out);
            let _ = std::fs::remove_file(&tmp);
            bail!("cancelled");
        }
        let k = e.read(&mut buf)?;
        if k == 0 {
            break;
        }
        out.write_all(&buf[..k])?;
        n += k as u64;
    }
    out.sync_all()?;
    std::fs::rename(&tmp, dest)?;
    Ok(n)
}

/// Unpack and check a backup without touching the present library. Artwork and (when
/// `with_music`) music files that are absent on this computer are added; nothing that exists
/// is replaced.
pub fn stage_restore(archive: &Path, work_dir: &Path, artwork_dir: &Path, with_music: bool, progress: Progress, cancel: &AtomicBool) -> Result<Staged> {
    progress(0, 1, "Preparing restore...");
    let manifest = read_manifest(archive)?;
    let _ = std::fs::remove_dir_all(work_dir);
    std::fs::create_dir_all(work_dir)?;
    let mut za = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    let names: Vec<String> = za.file_names().map(|s| s.to_string()).collect();
    let total: u64 = (0..za.len()).filter_map(|i| za.by_index(i).ok().map(|f| f.size())).sum();
    let mut done = 0u64;
    let db = work_dir.join("library.db");
    progress(done, total, "Database file");
    done += extract(&mut za, "library.db", &db, cancel)?;
    // The snapshot must be a sound library; an older one is upgraded here, on the copy.
    match check(&db) {
        State::Sound => {}
        State::Damaged => bail!("The backup's database file is damaged."),
        State::Other => bail!("The backup's database file is not a recordbox library."),
    }
    {
        let d = Db::open(&db)?;
        // Artwork paths are absolute: point them at this computer's artwork folder.
        d.move_artwork(artwork_dir)?;
        d.make_single()?;
    }
    cancelled(cancel)?;
    for n in names.iter().filter(|n| n.starts_with("artwork/")) {
        let Some(file) = Path::new(n).file_name() else { continue };
        let dest = artwork_dir.join(file);
        progress(done, total, "Analysis and image files");
        if dest.exists() {
            continue;
        }
        done += extract(&mut za, n, &dest, cancel)?;
    }
    let mut music_restored = 0;
    let mut music_failed = vec![];
    if with_music {
        for (orig, entry) in &manifest.music {
            let dest = Path::new(orig);
            if dest.exists() || !dest.is_absolute() {
                continue;
            }
            progress(done, total, dest.file_name().and_then(|n| n.to_str()).unwrap_or(""));
            match extract(&mut za, entry, dest, cancel) {
                Ok(n) => {
                    done += n;
                    music_restored += 1;
                }
                Err(e) if is_cancel(&e) => return Err(e),
                Err(_) => music_failed.push(orig.clone()),
            }
        }
    }
    progress(total, total, "");
    Ok(Staged { manifest, db, work_dir: work_dir.to_path_buf(), music_restored, music_failed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track;

    fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut all: Vec<_> = walkdir(dir).into_iter().map(|p| (p.strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(&p).unwrap())).collect();
        all.sort();
        all
    }

    fn walkdir(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir).unwrap().flatten().flat_map(|e| if e.path().is_dir() { walkdir(&e.path()) } else { vec![e.path()] }).collect()
    }

    fn library(path: &Path) -> Vec<String> {
        let db = Db::open_copy(path).unwrap();
        let mut all: Vec<_> = db.all_tracks().unwrap().iter().map(|t| format!("{t:?}")).collect();
        all.push(format!("{:?} {:?}", db.setting("prefs"), db.playlists().unwrap()));
        all
    }

    /// A backup of either is the same to both, and comes back the same.
    #[test]
    fn backups_are_as_before() {
        let d = std::env::temp_dir().join(format!("recordbox_backup_old_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (art, music) = (d.join("artwork"), d.join("music"));
        std::fs::create_dir_all(&art).unwrap();
        std::fs::create_dir_all(music.join("é 日本")).unwrap();
        let db = Db::open(&d.join("library.db")).unwrap();
        for i in 0..9usize {
            std::fs::write(art.join(format!("ä{i}.png")), vec![i as u8; i * 700_000]).unwrap();
            let path = music.join("é 日本").join(format!("song \"{i}\".mp3"));
            if i != 4 {
                std::fs::write(&path, (0..i * 500_001).map(|n| (n * i >> 3) as u8).collect::<Vec<_>>()).unwrap();
            }
            db.insert_track(&Track { path: path.to_string_lossy().into(), title: format!("T{i}"), artwork: format!("/x/artwork/ä{i}.png"), ..Default::default() }).unwrap();
        }
        db.set_setting("prefs", "{\"ä\":1}");
        let never = AtomicBool::new(false);
        let quiet: Progress = &|_, _, _| {};
        let (new, old) = (d.join("new.zip"), d.join("old.zip"));
        let (c, _) = crate::backup::write_backup(&d.join("library.db"), &art, &new, true, quiet, &never).unwrap();
        let s = write_backup(&d.join("library.db"), &art, &old, true, quiet, &never).unwrap();
        assert_eq!((c.tracks, c.artwork, c.music, c.music_missing), (s.tracks as u64, s.artwork as u64, s.music as u64, s.music_missing as u64));
        let (mut a, mut b) = (read_manifest(&new).unwrap(), read_manifest(&old).unwrap());
        assert_eq!(a.created.len(), 25);
        assert!(chrono::DateTime::parse_from_rfc3339(&a.created).unwrap().signed_duration_since(chrono::DateTime::parse_from_rfc3339(&b.created).unwrap()).num_seconds().abs() < 60);
        a.created.clear();
        b.created.clear();
        assert_eq!(a, b);
        let of_old = crate::backup::read_contents(&old).unwrap();
        assert_eq!((of_old.tracks, of_old.artwork, of_old.music, of_old.music_missing), (c.tracks, c.artwork, c.music, c.music_missing));

        let (before, tracks) = (files(&music), library(&d.join("library.db")));
        let pictures = files(&art);
        for (i, archive) in [&new, &old, &new, &old].into_iter().enumerate() {
            std::fs::remove_dir_all(&music).unwrap();
            std::fs::remove_dir_all(&art).unwrap();
            let work = d.join("work");
            if i < 2 {
                let staged = crate::backup::stage_restore(archive, &work, &art, true, quiet, &never).unwrap();
                assert_eq!((staged.music_restored, staged.music_failed), (8, 0));
            } else {
                let staged = stage_restore(archive, &work, &art, true, quiet, &never).unwrap();
                assert_eq!((staged.music_restored, staged.music_failed.len()), (8, 0));
            }
            assert!(files(&music) == before && files(&art) == pictures, "{i}");
            let moved: Vec<_> = tracks.iter().map(|t| t.replace("/x/artwork", &art.to_string_lossy())).collect();
            assert_eq!(library(&work.join("library.db")), moved, "{i}");
        }
        drop(db);
        let _ = std::fs::remove_dir_all(&d);
    }
}
