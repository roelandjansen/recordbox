//! Only synthetic files in private temporary directories are used here.
use super::*;
use std::io::Write;

fn archive(dir: &Path, xml: &str, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join("Pack.spp");
    let mut zip = zip::ZipWriter::new(std::fs::File::create_new(&path).unwrap());
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("sampler_pack.xml", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    for (name, bytes) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
    path
}

const KIT: &str = r#"<SAMPLER_PACK><TRACKS>
    <TRACK id="1" location="Kit/One.wav" mode="1" bpm="123.00"/>
    <TRACK id="2" location="Kit/Two.wav" mode="1" bpm="125.00"/>
    </TRACKS><LISTS><LIST name="Samples" attr="3"><LIST name="Kit" attr="2">
    <TRACK key="2"/><TRACK key="1"/></LIST></LIST></LISTS></SAMPLER_PACK>"#;

#[test]
fn repairing_a_partial_kit_never_replaces_existing_audio() {
    let base = tempfile::tempdir().unwrap();
    let archive = archive(
        base.path(),
        KIT,
        &[
            ("Kit/One.wav", b"old version"),
            ("Kit/Two.wav", b"second"),
            ("Kit/NotInTheList.wav", b"not part of the kit"),
        ],
    );
    let dest = base.path().join("PRESET");
    std::fs::create_dir_all(dest.join("Kit")).unwrap();
    std::fs::write(dest.join("Kit/One.wav"), b"my edit").unwrap();
    let got = super::archive::factory(&archive, &dest).unwrap();
    assert_eq!(std::fs::read(dest.join("Kit/One.wav")).unwrap(), b"my edit");
    assert_eq!(std::fs::read(dest.join("Kit/Two.wav")).unwrap(), b"second");
    assert!(!dest.join("Kit/NotInTheList.wav").exists());
    assert_eq!(got.tracks.len(), 2);
}

#[test]
#[cfg(unix)]
fn a_link_cannot_redirect_sample_writes() {
    let base = tempfile::tempdir().unwrap();
    let archive = archive(
        base.path(),
        KIT,
        &[("Kit/One.wav", b"first"), ("Kit/Two.wav", b"second")],
    );
    let dest = base.path().join("PRESET");
    let neighbour = base.path().join("Neighbour");
    std::fs::create_dir(&dest).unwrap();
    std::fs::create_dir(&neighbour).unwrap();
    std::os::unix::fs::symlink(&neighbour, dest.join("Kit")).unwrap();
    let result = super::archive::factory(&archive, &dest);
    assert!(std::fs::read_dir(&neighbour).unwrap().next().is_none());
    assert!(result.is_err());
}

#[test]
fn a_track_reference_is_confined_to_its_own_pack() {
    let base = tempfile::tempdir().unwrap();
    std::fs::write(base.path().join("original.wav"), b"original").unwrap();
    let xml = KIT.replace("Kit/One.wav", "../original.wav");
    let archive = archive(base.path(), &xml, &[("Kit/Two.wav", b"two")]);
    let db = Db::open(Path::new(":memory:")).unwrap();
    if let Ok((dir, pack)) = unpack(&archive, base.path()) {
        register_pack(&db, &dir, &pack).unwrap();
        let rows = db.samples().unwrap();
        assert!(rows.iter().all(|r| r.name == "Two"));
    }
    assert_eq!(
        std::fs::read(base.path().join("original.wav")).unwrap(),
        b"original"
    );
}

#[test]
fn reference_grid_follows_the_right_sample_into_the_collection() {
    use crate::groove::kits;
    use crate::model::{Beat, Waveform};
    let base = tempfile::tempdir().unwrap();
    let a = base.path().join("fake.wav");
    crate::demo::write_wav(&a, 44_100, &vec![0.; 2 * 44_100 * 2]).unwrap();
    let wav = std::fs::read(&a).unwrap();
    let beats = [0.037, 0.518, 0.998, 1.478, 1.959]
        .into_iter()
        .enumerate()
        .map(|(index, time)| Beat {
            index,
            time,
            bpm: 125.0,
            beat: (index % 4) as u8 + 1,
        })
        .collect::<Vec<_>>();
    let files = crate::export::old_anlz::build(
        "/Contents/fake.wav",
        &beats,
        &Waveform::default(),
        &[],
        88200,
        44100,
    );
    let xml = KIT
        .replace(
            "name=\"Samples\"",
            "name=\"GROOVE CIRCUIT FACTORY SAMPLES PACK\"",
        )
        .replace("name=\"Kit\"", "name=\"Bass Music Kit\"");
    let packfile = archive(
        base.path(),
        &xml,
        &[
            ("Kit/One.wav", &wav),
            ("Kit/Two.wav", &wav),
            ("Anlz/00002.DAT", &files.dat),
        ],
    );
    let dir = base.path().join("Preset");
    let pack = super::archive::factory(&packfile, &dir).unwrap();
    assert!(!dir.join("Anlz").exists());
    assert!(!dir.join("sampler_pack.xml").exists());
    let library = base.path().join("library.db");
    let db = crate::db::Db::open(&library).unwrap();
    let id = register_pack(&db, &dir, &pack).unwrap();
    let same = super::archive::factory(&packfile, &dir).unwrap();
    assert_eq!(register_pack(&db, &dir, &same).unwrap(), id);
    assert_eq!(db.sampler_lists().unwrap().len(), 2);
    drop(db);
    let db = crate::db::Db::open(&library).unwrap();
    let lid = kits::downloaded_id(&db, "Bass Music Kit").unwrap();
    assert!(kits::downloaded_id(&db, "Hard Groove Kit").is_none());
    let slots = kits::list_slots(&db, lid).unwrap();
    let first = slots[0].as_ref().unwrap();
    assert_eq!(
        (first.name.as_str(), first.bpm, first.first_beat),
        ("Two", 125.0, 0.037)
    );
    let second = slots[1].as_ref().unwrap();
    assert_eq!((second.name.as_str(), second.first_beat), ("One", 0.));
    assert!(slots[2].is_none());
    let path = Path::new(&first.url);
    let t = crate::importer::read_track(path);
    let id = pack_grid::insert_imported(&db, t).unwrap();
    let grid = db.grid(id).unwrap();
    assert_eq!(db.track(id).unwrap().bpm, 125.);
    assert_eq!(grid.listed.len(), beats.len());
    for (i, b) in beats.iter().enumerate() {
        assert_eq!(grid.listed[i], (b.time, b.bpm, b.beat));
    }
    assert!(pack_grid::for_analysis(&db, id, &first.url).is_some());
    let mut edit = grid.clone();
    edit.anchors[0].time += 0.050;
    db.save_grid(id, &edit).unwrap();
    assert!(pack_grid::for_analysis(&db, id, &first.url).is_none());
    db.save_grid(id, &grid).unwrap();
    // An edit of this test-only WAV must not inherit the previous grid.
    std::fs::write(path, b"replacement").unwrap();
    assert!(db.pack_grid(&first.url).unwrap().is_none());
    let replacement = super::archive::factory(&packfile, &dir).unwrap();
    assert!(!replacement.grids.contains_key(&2));
    assert_eq!(std::fs::read(path).unwrap(), b"replacement");
    assert_eq!(db.grid(id).unwrap().listed, grid.listed);
}

#[test]
fn registration_rolls_back_on_a_database_error() {
    let base = tempfile::tempdir().unwrap();
    let zip = archive(
        base.path(),
        KIT,
        &[("Kit/One.wav", b"first"), ("Kit/Two.wav", b"second")],
    );
    let (dir, pack) = unpack(&zip, base.path()).unwrap();
    let db = Db::open(Path::new(":memory:")).unwrap();
    db.conn.execute_batch("CREATE TRIGGER reject_list BEFORE INSERT ON sampler_list_tracks BEGIN SELECT RAISE(ABORT, 'test'); END;").unwrap();
    assert!(register_pack(&db, &dir, &pack).is_err());
    assert!(db.sampler_lists().unwrap().is_empty());
    assert!(db.samples().unwrap().is_empty());
}

#[test]
fn a_bad_archive_checksum_never_publishes_a_partial_wav() {
    let base = tempfile::tempdir().unwrap();
    let file = archive(base.path(), KIT, &[("Kit/One.wav", b"one sample")]);
    let mut bytes = std::fs::read(&file).unwrap();
    let i = bytes.windows(10).position(|w| w == b"one sample").unwrap();
    bytes[i] ^= 0xff;
    std::fs::write(&file, bytes).unwrap();
    let dir = base.path().join("PRESET");
    assert!(super::archive::factory(&file, &dir).is_err());
    assert!(!dir.join("Kit/One.wav").exists());
}
