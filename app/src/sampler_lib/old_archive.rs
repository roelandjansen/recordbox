//! How packs were read before the C library did it, and a comparison of the two.
//!
//! Sample packs contain a manifest, sample audio and optional analysis files.
//! Only take audio named in the manifest. Never overwrite an existing sample
//! or follow a link inside a kit, even when some of the kit is missing.
use super::{attr, Pack, PackList, PackTrack, ATTR_LIST};
use crate::export::anlz;
use anyhow::{ensure, Context, Result};
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

type Archive = ZipArchive<BufReader<File>>;

fn safe_location(name: &str) -> bool {
    !name.contains(['\0', '\\', ':'])
        && name.split('/').all(|p| !matches!(p, "" | "." | ".."))
        && !name.starts_with("Anlz/")
        && !name.starts_with("__MACOSX/")
        && crate::audio::has_audio_extension(Path::new(name))
}

fn directory(dir: &Path) -> Result<()> {
    match fs::create_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            ensure!(
                dir.symlink_metadata()?.is_dir(),
                "Expected a directory at {}",
                dir.display()
            );
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

/// Check each component when opening for registration as well as extraction.
/// The caller may be reusing an existing folder.
fn target(dir: &Path, name: &str, create: bool) -> Result<PathBuf> {
    ensure!(safe_location(name), "Invalid sample location");
    ensure!(dir.symlink_metadata()?.is_dir(), "Invalid sample folder");
    let mut path = dir.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        if parts.peek().is_some() {
            if create {
                directory(&path)?;
            } else {
                ensure!(
                    path.symlink_metadata()?.is_dir(),
                    "Invalid sample subfolder"
                );
            }
        }
    }
    Ok(path)
}

fn reserve(parent: &Path, stem: &str) -> Result<PathBuf> {
    ensure!(!matches!(stem, "" | "." | ".."), "Invalid pack name");
    fs::create_dir_all(parent)?;
    ensure!(parent.symlink_metadata()?.is_dir(), "Invalid pack folder");
    // An import running concurrently may also be looking for this name.
    for i in 0u64.. {
        let path = if i == 0 {
            parent.join(stem)
        } else {
            parent.join(format!("{stem}({i})"))
        };
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

fn metadata(zip: &mut Archive, name: &str) -> Result<Vec<u8>> {
    let entry = zip.by_name(name)?;
    let len = entry.size();
    ensure!(
        entry.is_file() && !entry.is_symlink() && len <= 16 * 1024 * 1024,
        "Invalid {name}"
    );
    let mut bytes = Vec::new();
    entry.take(len + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == len, "Incomplete {name}");
    Ok(bytes)
}

fn grid(zip: &mut Archive, id: i64) -> Option<String> {
    // importSamplerPackBeatInfo uses the TRACK id, not its index in the list.
    let dat = metadata(zip, &format!("Anlz/{id:05}.DAT")).ok()?;
    let grid = anlz::read_grid(&[], &dat)?;
    crate::db::c_stored::encode_grid(&grid).ok()
}

/// True if this path now contains the pack's actual audio. An existing
/// user edit takes priority and must not inherit the factory beat grid.
fn install(zip: &mut Archive, index: usize, path: &Path, reuse: bool) -> Result<bool> {
    let entry = zip.by_index(index)?;
    ensure!(
        entry.is_file() && !entry.is_symlink(),
        "Expected a sample file"
    );
    let size = entry.size();
    let mut source = entry.take(size.checked_add(1).context("Invalid sample length")?);
    match path.symlink_metadata() {
        Ok(meta) => {
            ensure!(
                reuse && meta.is_file(),
                "Refusing to replace {}",
                path.display()
            );
            if meta.len() != size {
                return Ok(false);
            }
            use sha2::{Digest, Sha256};
            let mut expected = Sha256::new();
            let mut existing = Sha256::new();
            ensure!(
                io::copy(&mut source, &mut expected)? == size,
                "Incomplete sample"
            );
            io::copy(&mut File::open(path)?, &mut existing)?;
            return Ok(expected.finalize() == existing.finalize());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    // Read to EOF to verify the archive CRC before publishing the file.
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("No sample folder")?)?;
    ensure!(
        io::copy(&mut source, tmp.as_file_mut())? == size,
        "Incomplete sample"
    );
    tmp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(true)
}

pub(super) fn unpack(path: &Path, destination: &Path, factory: bool) -> Result<(PathBuf, Pack)> {
    let mut zip = Archive::new(BufReader::new(File::open(path)?))?;
    let xml =
        metadata(&mut zip, "sampler_pack.xml").context("Missing or damaged sampler_pack.xml")?;
    let mut pack = parse_pack_xml(&String::from_utf8_lossy(&xml));
    for track in &mut pack.tracks {
        track.location = track.location.replace('\\', "/");
        ensure!(
            safe_location(&track.location),
            "Invalid sample location in sampler_pack.xml"
        );
    }
    if factory {
        pack.tracks
            .retain(|t| t.location.to_ascii_lowercase().ends_with(".wav"));
    }
    ensure!(!pack.tracks.is_empty(), "The pack holds no samples.");
    let dir = if factory {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        directory(destination)?;
        destination.to_owned()
    } else {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("pack");
        reserve(destination, stem)?
    };
    let mut installed = std::collections::HashMap::new();
    for t in &pack.tracks {
        let name = &t.location;
        // A TRACK may appear in more than one list or share its file.
        let matches = if let Some(&same) = installed.get(name) {
            same
        } else {
            let Some(index) = zip
                .index_for_name(name)
                .or_else(|| zip.index_for_name(&name.replace('/', "\\")))
            else {
                // Packs can include references to missing samples.
                continue;
            };
            let file = target(&dir, name, true)?;
            let same = install(&mut zip, index, &file, factory)
                .with_context(|| format!("Importing {name}"))?;
            installed.insert(name.clone(), same);
            same
        };
        if matches {
            if let Some(json) = grid(&mut zip, t.id) {
                pack.grids.insert(t.id, json);
            }
        }
    }
    pack.tracks.retain(|t| installed.contains_key(&t.location));
    ensure!(
        !pack.tracks.is_empty(),
        "No listed sample audio in the pack."
    );
    Ok((dir, pack))
}

pub fn parse_pack_xml(xml: &str) -> Pack {
    let mut pack = Pack::default();
    let mut stack: Vec<usize> = vec![];
    let mut in_tracks = false;
    for el in xml.split('<').skip(1) {
        let Some(end) = el.find('>') else { continue };
        let body = el[..end].trim();
        let self_closed = body.ends_with('/');
        let body = body.trim_end_matches('/').trim();
        let name = body.split(|c: char| c.is_whitespace()).next().unwrap_or("");
        match name {
            "TRACKS" => in_tracks = !self_closed,
            "/TRACKS" => in_tracks = false,
            "TRACK" if in_tracks => {
                if let (Some(id), Some(location)) = (attr(body, "id").and_then(|v| v.parse().ok()), attr(body, "location")) {
                    pack.tracks.push(PackTrack { id, location, mode: attr(body, "mode").and_then(|v| v.parse().ok()).unwrap_or(0), bpm: attr(body, "bpm").and_then(|v| v.parse().ok()) });
                }
            }
            "TRACK" => {
                if let (Some(l), Some(key)) = (stack.last(), attr(body, "key").and_then(|v| v.parse().ok())) {
                    pack.lists[*l].keys.push(key);
                }
            }
            "LIST" => {
                pack.lists.push(PackList { name: attr(body, "name").unwrap_or_default(), attr: attr(body, "attr").and_then(|v| v.parse().ok()).unwrap_or(ATTR_LIST), seq: attr(body, "seq").and_then(|v| v.parse().ok()).unwrap_or(0), parent: stack.last().copied(), keys: vec![] });
                if !self_closed {
                    stack.push(pack.lists.len() - 1);
                }
            }
            "/LIST" => {
                stack.pop();
            }
            _ => {}
        }
    }
    pack
}

mod tests {
    use super::*;
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use std::io::Write;

    fn random_xml(r: &mut StdRng, tidy: bool) -> String {
        const PARTS: [&str; 22] = [
            "<TRACKS>", "</TRACKS>", "<TRACKS num=\"2\" >", "<LISTS>", "<LIST name=\"A &gt; é\" attr=\"3\" seq=\"4\">", "<LIST attr='2' name='it&apos;s'>", "<LIST />", "</LIST>", "</LIST >", "<TRACK key=\"1\"/>",
            "<TRACK key = \"-22\" />", "<TRACK key=\"x\"/>", "<TRACK id=\"12\" location=\"Kit/a b.wav\" mode=\"1\" bpm=\"127.53\"/>", "<TRACK id=\"3\" location='K\\d\\c.mp3' bpm='1e2'></TRACK>",
            "<TRACK id=\"99999999999999999999\" location=\"a.wav\"/>", "<TRACK id=\"5\" location=\"\" mode=\"?\" bpm=\"\"/>", "<TRACK track_id=\"5\" location=\"a.wav\"/>", "<TRACK location=\"q&quot;.ogg\" id=\"007\"/>", " text ", "<?xml version=\"1.0\"?>",
            "<TRACK\nid=\"6\"\tlocation=\"x.wav\"\n/>", "<OTHER id=\"1\"/>",
        ];
        let mut xml = String::from(if tidy { "<SAMPLER_PACK>" } else { "" });
        for _ in 0..r.gen_range(0..40) {
            xml.push_str(PARTS[r.gen_range(0..PARTS.len())]);
        }
        if !tidy && !xml.is_empty() {
            let cut = xml.floor_char_boundary(r.gen_range(0..xml.len()));
            xml.truncate(cut);
        }
        xml
    }

    #[test]
    fn lists_are_read_as_before() {
        let mut r = StdRng::seed_from_u64(4);
        for i in 0..20_000 {
            let xml = random_xml(&mut r, i % 2 == 0);
            assert_eq!(crate::sampler_lib::archive::read_list(&xml), parse_pack_xml(&xml), "{xml}");
        }
    }

    fn files(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        fn walk(dir: &Path, base: &Path, all: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                all.push((e.path().strip_prefix(base).unwrap().into(), fs::read(e.path()).ok()));
                walk(&e.path(), base, all);
            }
        }
        let mut all = vec![];
        walk(dir, dir, &mut all);
        all.sort();
        all
    }

    /// Random packs, of which some are wrong, unpacked by both into folders that have some of the files already.
    #[test]
    fn packs_are_unpacked_as_before() {
        const NAMES: [&str; 9] = ["Kit/a.wav", "Kit/b.WAV", "Kit/deep/é 日本.wav", "c.mp3", "Kit\\d.wav", "Two/e.flac", "Kit/note.txt", "../f.wav", "Kit/a.wav/g.wav"];
        let beats = [0.037, 0.518, 0.998].into_iter().enumerate().map(|(index, time)| crate::model::Beat { index, time, bpm: 125.0, beat: index as u8 + 1 }).collect::<Vec<_>>();
        let grid = crate::export::old_anlz::build("/x.wav", &beats, &crate::model::Waveform::default(), &[], 88200, 44100).dat;
        let mut r = StdRng::seed_from_u64(11);
        let (mut good, mut bad) = (0, 0);
        for round in 0..400 {
            let base = tempfile::tempdir().unwrap();
            let archive = base.path().join("Pack é.v1.spp");
            let count = if r.gen_bool(0.85) { 6 } else { NAMES.len() };
            let mut xml = String::from("<TRACKS>");
            let mut w = zip::ZipWriter::new(File::create(&archive).unwrap());
            for id in 0..r.gen_range(1..6) {
                xml += &format!("<TRACK id=\"{id}\" location=\"{}\" bpm=\"99\"/>", NAMES[r.gen_range(0..count)]);
            }
            let how = [zip::CompressionMethod::Stored, zip::CompressionMethod::Deflated];
            let put = |w: &mut zip::ZipWriter<File>, r: &mut StdRng, name: &str, data: &[u8]| {
                w.start_file(name, zip::write::SimpleFileOptions::default().compression_method(how[r.gen_range(0..2)])).unwrap();
                w.write_all(data).unwrap();
            };
            put(&mut w, &mut r, "sampler_pack.xml", (xml + "</TRACKS><LISTS><LIST name=\"L\"><TRACK key=\"1\"/></LIST></LISTS>").as_bytes());
            for (i, name) in NAMES.iter().enumerate() {
                if r.gen_bool(0.8) {
                    put(&mut w, &mut r, name, &vec![i as u8; 1000 * i]);
                }
            }
            put(&mut w, &mut r, "Anlz/00001.DAT", &grid);
            put(&mut w, &mut r, "Anlz/00002.DAT", b"no grid");
            w.finish().unwrap();

            let there = r.gen_range(0..4);
            let own_folder = r.gen_bool(0.5);
            let mut results = vec![];
            for which in ["old", "new"] {
                let to = base.path().join(which);
                if there > 0 && !own_folder {
                    fs::create_dir_all(to.join("Kit")).unwrap();
                    fs::write(to.join("Kit/a.wav"), if there == 1 { "" } else { "edited" }).unwrap();
                    fs::write(to.join("Kit/b.WAV"), vec![there; 1000]).unwrap();
                }
                let got = if which == "old" { unpack(&archive, &to, !own_folder).map_err(|e| format!("{e:#}")) } else { crate::sampler_lib::archive::unpack(&archive, &to, !own_folder) };
                results.push((got.map(|(dir, pack)| (dir.strip_prefix(&to).unwrap().to_path_buf(), pack)).ok(), files(&to)));
            }
            assert_eq!(results[0].0, results[1].0, "{round}");
            if results[0].0.is_some() || !own_folder {
                assert!(results[0].1 == results[1].1, "{round}");
            } else {
                assert!(results[1].1.is_empty(), "{round}");
            }
            if results[0].0.is_some() { good += 1 } else { bad += 1 }
        }
        assert!(good > 200 && bad > 20, "{good} {bad}");
    }
}
