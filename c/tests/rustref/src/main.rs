//! The app's code for the files of a drive, most of it from before it used the C library, run on a file:
//! the reference for tests/parity.c. And what the app does now, for the comparisons of whole drives.

#[allow(dead_code)]
mod pdb;

#[allow(dead_code)]
mod old_library;

#[allow(dead_code)]
mod old_drive;

#[allow(dead_code)]
#[path = "../../../../app/src/export/device_library.rs"]
mod device_library;

#[allow(dead_code)]
#[path = "../../../../app/src/export/anlz.rs"]
mod anlz;

#[allow(dead_code)]
#[path = "../../../../app/src/export/c_anlz.rs"]
mod c_anlz;

#[allow(dead_code)]
mod old_anlz;

#[allow(dead_code)]
#[path = "../../../../app/src/export/files.rs"]
mod files;

#[allow(dead_code)]
#[path = "../../../../app/src/export/names.rs"]
mod names;

#[allow(dead_code)]
#[path = "../../../../app/src/export"]
mod export {
    pub mod settings;
    pub mod settings_fields;
    pub(crate) use crate::c_api;
}

#[path = "../../../../app/src/phrase_mask.rs"]
mod phrase_mask;

#[allow(dead_code)]
#[path = "../../../../app/src/export/usb.rs"]
mod usb;

// What the app does now: the C library, by way of these three files.
#[path = "../../../../app/src/export/c_api.rs"]
mod c_api;

#[allow(dead_code)]
#[path = "../../../../app/src/export/c_drive.rs"]
mod c_drive;

#[allow(dead_code)]
#[path = "../../../../app/src/c_picture.rs"]
mod c_picture;

// What these need of the rest of the app.
mod gui {
    pub struct Color([u8; 4]);

    impl Color {
        pub fn to_srgba_unmultiplied(&self) -> [u8; 4] {
            self.0
        }
    }

    pub struct ColorImage {
        pub size: [usize; 2],
        pub pixels: Vec<Color>,
    }

    impl ColorImage {
        pub fn from_rgba_unmultiplied(size: [usize; 2], rgba: &[u8]) -> ColorImage {
            ColorImage { size, pixels: rgba.chunks_exact(4).map(|p| Color([p[0], p[1], p[2], p[3]])).collect() }
        }
    }
}

mod c_rule {
    extern "C" {
        fn key_from_name(name: crate::c_api::Text) -> i32;
    }

    pub fn key_number(name: &str) -> i32 {
        // SAFETY: the text is there during the call.
        unsafe { key_from_name(crate::c_api::text(name)) }
    }
}

#[path = "../../../../app/src/export/c_notes.rs"]
mod c_notes;

#[path = "../../../../app/src/export/c_tags.rs"]
mod c_tags;

#[path = "../../../../app/src/export/c_export.rs"]
mod c_export;

#[allow(dead_code)]
mod old_export;

mod old_notes;

mod old_tags;

mod phrase {
    pub use crate::list::stand_ins::phrase_analysis::*;
    pub use crate::phrase_mask::*;
}

mod list;
use export::settings;
use list::stand_ins::{analysis, app, audio, key_nn, key_nn_app, rbimport};

// What the files above take from the rest of the app. model.rs is a link, because it has a
// module of its own.
#[allow(dead_code, unused_imports)]
mod model;

#[allow(dead_code)]
// Stand-ins: neither has a part in writing files.
mod smart {
    #[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
    pub struct SmartRule;

    pub fn fold(_: &str) -> String {
        unimplemented!()
    }
}

mod prefs_bridge {
    pub static SHOW_ORIGINAL_KEY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
}

use old_anlz::{build_with, parse_cues, pqtz_entries, read_sections, read_valid_section_list, section_list, Overrides};
use model::{Beat, Cue, CueKind, MeasuredWave, Waveform};
use device_library::{DeviceLibrary, UsbBrowse};
use old_library::{build_export_ext, build_export_pdb, parse_pdb, read_ext_tags};
use pdb::{Database, TableSpec};

/// The changes tests/parity.c makes to a library, by the same names.
fn change(lib: &mut DeviceLibrary, mode: &str) {
    match mode {
        "keep" | "repeat" => {}
        // As if every track were new.
        "new" => {
            for t in lib.tracks.values_mut() {
                t.raw_head.clear();
                t.raw_strings.clear();
            }
        }
        // Names, paths and texts at the limits.
        "odd" => {
            const PATHS: [&str; 6] = ["/Contents/a/b.mp3", "/Contents/a/.", "/Contents/a/..", "/", "", "/Contents//c.wav//"];
            for (id, t) in lib.tracks.iter_mut() {
                let k = *id as usize;
                t.album = format!("Album {}", k % 7);
                t.album_artist = ["", " \u{3000}\t", "Various", "Ünïcødé"][k % 4].into();
                t.genre = "\u{a0}".into();
                t.file_path = PATHS[k % 6].into();
                t.comment = "é".repeat(300);
                t.message = "𝄞".repeat(300);
                t.lyricist = "𝄞".repeat(k % 300);
                t.mix_name = "x".repeat(300);
                t.release_date = "é".repeat(255);
                t.title = "𝄞".repeat(255);
                t.autoload = k % 2 == 1;
            }
            lib.device_name = "é".repeat(70);
            lib.color_names = (1..=8).map(|i| format!("Colour {i}")).collect();
        }
        "browse" => lib.browse = Some(UsbBrowse { categories: vec![18, 1, 1, 2, 99, 1, 20], sorts: vec![3, 25, 8, 8, 99] }),
        other => panic!("unknown mode {other}"),
    }
}

/// Reads My Tags beside the library they belong to, gives the tracks other ones in mode "set",
/// and writes them; twice, so that what was written is read as well.
fn tags(main: Vec<u8>, mut bytes: Vec<u8>, mode: &str) -> Vec<u8> {
    for round in 0..2 {
        let mut lib = parse_pdb(main.clone()).unwrap();
        read_ext_tags(bytes, &mut lib).unwrap();
        if mode == "set" && round == 0 {
            let mut all: Vec<(u32, String)> = lib.tag_ids.iter().filter(|(k, _)| k.contains('\u{1f}')).map(|(k, i)| (*i, k.clone())).collect();
            all.sort();
            for (id, t) in lib.tracks.iter_mut() {
                let id = *id as usize;
                t.tags = (0..1 + id % 5).map(|k| all[(id * 3 + k * 7) % all.len()].1.clone()).collect();
            }
        }
        bytes = build_export_ext(&lib);
    }
    bytes
}

const CUES: usize = 60;

/// Cues with everything they can have.
fn made_cues() -> Vec<Cue> {
    (0..CUES as u64)
        .map(|i| {
            let slot = if i % 2 == 0 { -1 } else { (i % 10) as i32 };
            let start = 1_000_000 + i * 7919 % 200 * 468_750 + i * 13;
            Cue {
                id: 0,
                track_id: 0,
                kind: if slot < 0 { CueKind::Memory } else { CueKind::Hot },
                slot,
                start: start as f64 / 1e6,
                end: (i % 3 == 0).then_some((start + ((468_750 << (i % 17)) >> 7) + i % 4 * 300) as f64 / 1e6),
                color: if slot < 0 { i % 9 } else { i * 3 % 70 } as u8,
                comment: ["", "Drop", "é𝄞", " "][i as usize % 4].into(),
                active_loop: i % 6 == 0,
            }
        })
        .collect()
}

/// A track's three analysis files, one after the other, made from `dat` and the files beside it
/// in the way `mode` says. Beats, cues and waveforms are the ones tests/parity.c makes.
fn analysis(dat: &std::path::Path, mode: &str) -> Vec<u8> {
    let mut beats: Vec<Beat> = (0..400u64)
        .map(|i| Beat { time: (120_123 + i * 468_750 + i % 5 * 7) as f64 / 1e6, bpm: 128.0 + (i / 100) as f64 * 0.333, beat: (i % 4 + 1) as u8, index: i as usize })
        .collect();
    let mut cues = made_cues();
    let bytes = |n: usize| (0..n).map(|i| (i * 7 + i / 251) as u8).collect::<Vec<u8>>();
    let wave = Waveform {
        frames: vec![],
        measured: Some(std::sync::Arc::new(MeasuredWave {
            blue: bytes(400).try_into().unwrap(),
            small: bytes(100).try_into().unwrap(),
            blue_detail: bytes(1230),
            rgb: bytes(7200).chunks_exact(6).map(|c| c.try_into().unwrap()).collect(),
            rgb_detail: bytes(2468).chunks_exact(2).map(|c| c.try_into().unwrap()).collect(),
            bands: std::sync::Arc::new((bytes(3702).chunks_exact(3).map(|c| c.try_into().unwrap()).collect(), bytes(3600).chunks_exact(3).map(|c| c.try_into().unwrap()).collect())),
            gain: [91, 138, 396],
        })),
    };
    let mut phrases = b"PSSI\0\0\0\x20\0\0\0\x50\0\0\0\x18\0\x02\0\x02".to_vec();
    phrases.extend(bytes(60));

    let mut ov = Overrides { sections: Default::default(), grid_same: mode == "library", bar_origin: Some(5), pssi: None, device: Default::default(), pvdi: None };
    match mode {
        "own" | "new cues" | "old cues" => ov.pssi = Some(phrases),
        "drive" => {
            for e in ["DAT", "EXT", "2EX"] {
                ov.device.insert(e, read_valid_section_list(&dat.with_extension(e)));
            }
        }
        "library" | "moved" => {
            for e in ["2EX", "EXT", "DAT"] {
                ov.sections.extend(read_sections(&dat.with_extension(e)));
            }
        }
        "read" => {
            let list = |e| read_valid_section_list(&dat.with_extension(e));
            cues = parse_cues(&list("EXT"), &list("DAT"));
            let grid = read_sections(dat).remove("PQTZ").unwrap();
            beats = pqtz_entries(&grid).iter().enumerate().map(|(i, e)| Beat { time: e.2 as f64 / 1e3, bpm: e.1 as f64 / 100.0, beat: e.0 as u8, index: i }).collect();
        }
        other => panic!("unknown mode {other}"),
    }
    let path = if mode == "own" { "/Contents/Ünï/𝄞.MP3" } else { "/Contents/a.wav" };
    let mut f = build_with(path, &beats, &wave, &cues, 12_345_678, 44_100, Some(&ov));
    if mode.ends_with("cues") {
        let ext = if mode == "new cues" { section_list(&f.ext) } else { vec![] };
        let cues = parse_cues(&ext, &section_list(&f.dat));
        assert!(cues.len() > 30);
        f = build_with(path, &beats, &wave, &cues, 12_345_678, 44_100, Some(&ov));
    }
    [f.dat, f.ext, f.ex2].concat()
}

/// What the app reads from a track's analysis files, for the files and for damaged copies.
fn reads(dat: &std::path::Path) {
    let files = [std::fs::read(dat).unwrap(), std::fs::read(dat.with_extension("EXT")).unwrap()];
    // Where the sections with beats and cues are: file, start, length.
    let mut places = vec![];
    for (i, f) in files.iter().enumerate() {
        let mut at = 28;
        for (tag, s) in section_list(f) {
            if ["PQTZ", "PQT2", "PCOB", "PCO2"].contains(&tag.as_str()) {
                places.push((i, at, s.len()));
            }
            at += s.len();
        }
    }
    let mut r = 1u32;
    let mut next = |n: usize| {
        r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (r >> 8) as usize % n
    };
    for round in 0..3000 {
        let mut f = files.clone();
        if round > 0 {
            let (i, at, len) = places[next(places.len())];
            let n = if next(2) == 0 { len } else { len.min(80) };
            let to = at + next(n);
            let values = [0, 1, 0xff, next(256) as u8];
            f[i][to] = values[next(4)];
        }
        let list = |b: &[u8]| if old_anlz::validate(b).is_ok() { section_list(b) } else { vec![] };
        match old_anlz::from_sections(&list(&f[0]), &list(&f[1])) {
            None => print!("no grid"),
            Some(g) => {
                let sum = g.listed.iter().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add((b.0 * 1e6).round() as u64).wrapping_mul(31).wrapping_add((b.1 * 100.0).round() as u64 * 8 + b.2 as u64));
                print!("{} {} {sum:x}", g.listed.len(), g.bar_origin.map_or(0, |i| i + 1));
            }
        }
        // The C library stops at a section with a header that is too long, where the old code goes on.
        let code = |ext: &[u8], dat: &[u8]| {
            let mut cues = parse_cues(&list(ext), &list(dat));
            // A loop that ends before it starts is a point to the C library.
            cues.iter_mut().filter(|c| !c.is_loop()).for_each(|c| c.end = None);
            // It has a largest number for hot cues; the old code went on below zero.
            cues.iter_mut().filter(|c| c.kind == CueKind::Hot && c.slot < 0).for_each(|c| c.slot = i32::MAX);
            old_anlz::cue_fingerprint(&cues)
        };
        println!(" {} {}", code(&f[1], &f[0]), code(&[], &f[0]));
    }
    for n in [0, 1, 8, CUES] {
        println!("{}", old_anlz::local_cue_fingerprint(&made_cues()[..n]));
    }
}

/// Reads and writes each line of a file as the notes on a drive, and thousands of changed ones.
fn notes(text: &str) {
    let mut r = 1u32;
    let mut next = |n: usize| {
        r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (r >> 8) as usize % n
    };
    for line in text.lines() {
        for round in 0..3000 {
            let mut b = line.as_bytes().to_vec();
            for _ in 0..if round > 0 { 1 + next(2) } else { 0 } {
                let at = next(b.len());
                match next(3) {
                    0 => b[at] = NOTE_BYTES[next(NOTE_BYTES.len())],
                    1 => b.insert(at, NOTE_BYTES[next(NOTE_BYTES.len())]),
                    _ => drop(b.remove(at)),
                }
            }
            let note = std::str::from_utf8(&b).unwrap_or("");
            println!("{}", serde_json::to_string_pretty(&old_notes::props(note)).unwrap());
            match old_notes::sync(note) {
                None => println!("no sync"),
                Some(s) => println!("{}", serde_json::to_string_pretty(&s).unwrap()),
            }
            let mut links: Vec<(i64, u32)> = old_notes::links(note).into_iter().collect();
            links.sort();
            links.iter().for_each(|l| println!("{} {}", l.0, l.1));
        }
    }
}

const NOTE_BYTES: &[u8] = b"{}[]\",:\\/ \n\x01\xc3u0123-.eEtfnlx";

/// The settings files, as tests/parity.c makes them.
fn settings(path: &std::path::Path) -> Vec<u8> {
    use export::settings::UsbSettings;
    let changed = |v: &Vec<u8>| v.iter().map(|b| !b).collect::<Vec<u8>>();
    let d = UsbSettings::default();
    let mine = UsbSettings { my: changed(&d.my), my2: changed(&d.my2), dev: changed(&d.dev), djm: changed(&d.djm) };
    let merged = mine.merged_onto_drive(path.parent().unwrap());
    let mut out = vec![];
    for ((plain, new), own) in d.files().into_iter().zip(merged.files()).zip(mine.files()) {
        out.extend(plain.1);
        if path.file_name().unwrap() == new.0 && new != own {
            out.extend(new.1);
        }
    }
    out
}

/// Changes a drive that tests/test_drive.c made, and stops, as if the program had died, before
/// step `at`, when there are that many.
fn change_drive(root: &std::path::Path, at: usize) {
    use old_drive::*;
    let db = root.join("PIONEER/rekordbox");
    let old = std::fs::read(db.join("export.pdb")).unwrap();
    let mut j = Created::begin(root).unwrap();
    let mut n = 0;
    let mut step = || {
        n += 1;
        if n == at {
            std::process::exit(3);
        }
    };
    step();
    let new = root.join("Contents/n/x.mp3");
    std::fs::create_dir_all(new.parent().unwrap()).unwrap();
    copy_durable(&root.join("source"), &new, &mut j).unwrap();
    step();
    let own = root.join("PIONEER/MYSETTING.DAT");
    for text in ["first", "second"] {
        j.will_replace(&own).unwrap();
        step();
        write_tmp(&own, text.as_bytes()).unwrap();
        step();
        publish_tmp(&own).unwrap();
        step();
    }
    let created = root.join("PIONEER/deep/er/file");
    j.will_replace(&created).unwrap();
    step();
    std::fs::create_dir_all(created.parent().unwrap()).unwrap();
    write_atomic(&created, b"new").unwrap();
    step();
    j.will_delete(&root.join("Contents/old/album/gone.mp3")).unwrap();
    step();
    write_tmp(&db.join("export.pdb"), &[old, vec![0; 4096]].concat()).unwrap();
    step();
    write_tmp(&db.join("exportExt.pdb"), b"tags").unwrap();
    step();
    j.publishing().unwrap();
    step();
    publish_tmp(&db.join("export.pdb")).unwrap();
    step();
    publish_tmp(&db.join("exportExt.pdb")).unwrap();
    step();
    j.finish();
}

/// The present rows of a page, each with the bytes the page allots it.
fn page_rows(pg: &[u8]) -> Vec<Vec<u8>> {
    pdb::page_rows(pg).into_iter().filter(|r| r.2).map(|(at, len, _)| pg[0x28 + at..0x28 + at + len].to_vec()).collect()
}

fn table_rows(db: &Database, page_type: u32) -> Vec<Vec<u8>> {
    db.data_pages(page_type).iter().flat_map(|p| page_rows(p)).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // These work on a drive, not on a file.
    match args[1].as_str() {
        "export" | "export-app" => {
            let text = std::fs::read_to_string(&args[3]).unwrap();
            std::process::exit(!list::export(std::path::Path::new(&args[2]), &text, args[1] == "export-app") as i32);
        }
        // Takes something off a drive, by ids: "list", "list-only", "tracks" or "history".
        "remove" | "remove-app" => {
            let root = std::path::Path::new(&args[2]);
            let ids: Vec<u32> = args[4..].iter().map(|a| a.parse().unwrap()).collect();
            let app = args[1] == "remove-app";
            let done = match (args[3].as_str(), app) {
                ("list" | "list-only", true) => c_drive::remove_node(root, ids[0], args[3] == "list").map(|_| 0),
                ("list" | "list-only", false) => old_drive::remove_node(root, ids[0], args[3] == "list").map(|_| 0),
                ("tracks", true) => c_drive::delete_tracks(root, &ids),
                ("tracks", false) => old_drive::delete_tracks(root, &ids),
                ("history", true) => c_drive::delete_history(root, ids[0]).map(|_| 0),
                ("history", false) => old_drive::delete_history(root, ids[0]).map(|_| 0),
                (other, _) => panic!("unknown removal {other}"),
            };
            println!("{done:?}");
            return;
        }
        // Reads a drive both ways.
        "read-drive" => {
            let root = std::path::Path::new(&args[2]);
            let [app, old] = [c_drive::read_device(root), old_drive::read_device(root)].map(|lib| serde_json::to_value(lib.unwrap()).unwrap());
            println!("{} tracks, {} playlists", old["tracks"].as_object().unwrap().len(), old["nodes"].as_array().unwrap().len());
            std::process::exit((app != old) as i32);
        }
        // Looks for unused files and changed cues both ways.
        "look" => {
            let root = std::path::Path::new(&args[2]);
            let lib = old_drive::read_device(root).unwrap();
            let edits = |list: Vec<c_drive::PlayerCueEdit>| list.into_iter().map(|e| (e.file_path, e.source, e.title, e.artist, e.exported, e.now, e.cues.len())).collect::<Vec<_>>();
            let app = (c_drive::unused_files(root).unwrap(), edits(c_drive::player_cue_edits(root).unwrap()));
            let old = (old_drive::unused_files(root, &lib), edits(old_drive::player_cue_edits(root, &lib)));
            println!("{} unused, {} edited", old.0.len(), old.1.len());
            std::process::exit((app != old) as i32);
        }
        "pictures" => {
            list::pictures(std::path::Path::new(&args[2]));
            return;
        }
        "songs" => std::process::exit(!songs(args[2].parse().unwrap(), &args[3..]) as i32),
        "recover" => {
            old_drive::recover_device(std::path::Path::new(&args[2]));
            return;
        }
        "change" => {
            change_drive(std::path::Path::new(&args[2]), args[3].parse().unwrap());
            return;
        }
        _ => {}
    }
    let bytes = std::fs::read(&args[2]).unwrap();
    match args[1].as_str() {
        "rows" => {
            let db = Database::parse(bytes).unwrap();
            for t in &db.tables {
                for r in table_rows(&db, t.0) {
                    println!("{} {}", t.0, hex(&r));
                }
            }
        }
        "decode" => {
            for at in 0..bytes.len() {
                let s = pdb::read_dstr(&bytes, at);
                let h = s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
                println!("{at} {} {h:016x}", s.len());
            }
        }
        "encode" => {
            for line in String::from_utf8(bytes).unwrap().split_terminator('\n') {
                println!("{} {}", hex(&pdb::dstr(line)), hex(&pdb::dstr_isrc(line)));
            }
        }
        "settings" => println!("{}", hex(&settings(std::path::Path::new(&args[2])))),
        "names" => {
            let text = String::from_utf8(bytes).unwrap();
            let mut at = 0;
            for line in text.split_terminator('\n') {
                at += line.len() + 1;
                let p: Vec<&str> = line.split('\t').collect();
                let name = std::path::Path::new(p[2]);
                let part = |s: Option<&std::ffi::OsStr>| s.unwrap_or_default().to_str().unwrap().to_string();
                let n = (at % 3 * 7) as u32;
                let file = names::file_candidate(&names::sanitize(&part(name.file_stem())), &part(name.extension()), (n > 0).then_some(n));
                let path = format!("{}/{file}", names::media_dir(p[0], p[1]));
                println!("{path} {} {}", old_anlz::anlz_folder(&path), path.len());
            }
        }
        "rewrite" => {
            let (unknown, sequence) = (pdb::rd_u32(&bytes, 16), pdb::rd_u32(&bytes, 20));
            let db = Database::parse(bytes).unwrap();
            let specs: Vec<TableSpec> = db
                .tables
                .iter()
                .map(|t| {
                    let raw = t.0 >= 16;
                    TableSpec {
                        page_type: t.0,
                        rows: if raw { vec![] } else { table_rows(&db, t.0) },
                        raw_pages: if raw { db.data_pages(t.0) } else { vec![] },
                        index_entries: t.0 == 0,
                        index_shift: false,
                    }
                })
                .collect();
            std::fs::write(&args[3], pdb::write_database(&specs, unknown, sequence).unwrap()).unwrap();
        }
        // Reads a library, changes it (`args[4]`) and writes it again.
        "library" => {
            let mut bytes = bytes;
            for _ in 0..if args[4] == "repeat" { 120 } else { 1 } {
                let mut lib = parse_pdb(bytes).unwrap();
                change(&mut lib, &args[4]);
                bytes = build_export_pdb(&lib);
            }
            std::fs::write(&args[3], bytes).unwrap();
        }
        "tags" => {
            let main = std::fs::read(std::path::Path::new(&args[2]).with_file_name("export.pdb")).unwrap();
            std::fs::write(&args[3], tags(main, bytes, &args[4])).unwrap();
        }
        "analysis" => std::fs::write(&args[3], analysis(std::path::Path::new(&args[2]), &args[4])).unwrap(),
        "notes" => notes(&std::fs::read_to_string(&args[2]).unwrap()),
        "reads" => reads(std::path::Path::new(&args[2])),
        // Reads all rows the way the app reads a drive.
        "read" => {
            let db = Database::parse(bytes).unwrap();
            println!("{} rows", db.tables.iter().map(|t| db.rows(t.0).len()).sum::<usize>());
        }
        // A track table of `args[3]` pages with one row of `args[4]` bytes each.
        "pages" => {
            let n: usize = args[3].parse().unwrap();
            let spec = TableSpec { page_type: 0, rows: vec![vec![0; args[4].parse().unwrap()]; n], index_entries: true, ..Default::default() };
            println!("{} bytes", pdb::write_database(&[spec], 0, 0).unwrap().len());
        }
        other => panic!("unknown command {other}"),
    }
}

/// What is not the same in two results.
fn unlike(a: &c_tags::Tags, b: &c_tags::Tags) -> Vec<String> {
    let mut out = vec![];
    let mut check = |name: String, x: String, y: String| {
        if x != y {
            out.push(format!("{name}: {x:.60} / {y:.60}"));
        }
    };
    for (i, (x, y)) in a.texts.iter().zip(&b.texts).enumerate() {
        check(format!("text {i}"), format!("{x:?}"), format!("{y:?}"));
    }
    let picture = |t: &c_tags::Tags| t.picture.as_ref().map(|(data, png)| (data.len(), *png)).unwrap_or_default();
    for (name, x, y) in [
        ("year", a.year, b.year),
        ("track", a.track, b.track),
        ("disc", a.disc, b.disc),
        ("sample rate", a.sample_rate, b.sample_rate),
        ("bitrate", a.bitrate, b.bitrate),
        ("bit depth", a.bit_depth, b.bit_depth),
        ("duration", a.duration_ms as u32, b.duration_ms as u32),
    ] {
        check(name.into(), x.to_string(), y.to_string());
    }
    check("picture".into(), format!("{:?}", picture(a)), format!("{:?}", picture(b)));
    if a.picture != b.picture && picture(a) == picture(b) {
        check("picture bytes".into(), "one".into(), "other".into());
    }
    out
}

/// Numbers that look random, and are the same each time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }
}

/// Changes a few bytes, takes some out, puts some in, or cuts the end off; mostly where the tags are.
fn damage(b: &mut Vec<u8>, dice: &mut Dice) {
    for _ in 0..=dice.below(3) {
        let near = [64, 512, 4096, b.len()][dice.below(4)].min(b.len());
        let at = if dice.below(4) == 0 { b.len() - near + dice.below(near) } else { dice.below(near) };
        if at >= b.len() {
            continue;
        }
        match dice.below(12) {
            0..=3 => b[at] = dice.below(256) as u8,
            4..=6 => b[at] ^= 1 << dice.below(8),
            7 => b[at] = [0, 0xff, 1, 0x7f, b'/', b' '][dice.below(6)],
            8 => drop(b.drain(at..(at + 1 + dice.below(8)).min(b.len()))),
            9 => drop(b.splice(at..at, (0..=dice.below(8)).map(|i| i as u8))),
            10 => b[at] = b[at].wrapping_add(1),
            _ => b.truncate(at),
        }
    }
}

/// Compares the C reader of tags with the crate the app used before, for each file, and for `count`
/// damaged copies of each. Where Rust reads a file, C has to give the same.
fn songs(count: usize, files: &[String]) -> bool {
    std::panic::set_hook(Box::new(|_| {}));
    let results: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = files.iter().map(|f| scope.spawn(move || song(count, f))).collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut sum = [0; 5];
    for (f, (counts, messages)) in files.iter().zip(&results) {
        for (a, b) in sum.iter_mut().zip(counts) {
            *a += b;
        }
        for m in messages {
            println!("{f} {m}");
        }
    }
    let [same, different, only_c, neither, more] = sum;
    println!("tags of {} files and {} damaged copies: {same} the same, {different} different, {only_c} only read in C, {neither} not at all, {more} with more in C", files.len(), files.len() * count);
    // Of the files as they are, none may differ. Of the badly damaged ones a few do, where a length is wrong
    // and each program guesses in its own way what belongs to what.
    let whole = results.iter().flat_map(|r| &r.1).filter(|m| m.starts_with("copy 0:")).count();
    whole == 0 && different * 500 <= files.len() * count
}

/// Takes over what Rust has not got at all. True if there is anything.
fn fill(old: &mut c_tags::Tags, new: &c_tags::Tags) -> bool {
    let before = old.clone();
    let date = old.texts[c_tags::TagText::Date as usize].is_empty();
    for (a, b) in old.texts.iter_mut().zip(&new.texts) {
        if a.is_empty() {
            a.clone_from(b);
        }
    }
    if old.year == 0 || date {
        old.year = new.year;
    }
    for (a, b) in [(&mut old.track, new.track), (&mut old.disc, new.disc), (&mut old.sample_rate, new.sample_rate), (&mut old.bitrate, new.bitrate), (&mut old.bit_depth, new.bit_depth)] {
        if *a == 0 {
            *a = b;
        }
    }
    if old.duration_ms == 0 {
        old.duration_ms = new.duration_ms;
    }
    if old.picture.is_none() {
        old.picture.clone_from(&new.picture);
    }
    *old != before
}

fn song(count: usize, file: &str) -> ([usize; 5], Vec<String>) {
    let path = std::path::Path::new(file);
    let whole = std::fs::read(path).unwrap();
    let (mut counts, mut messages) = ([0; 5], vec![]);
    let copy = std::env::temp_dir().join(format!("songs-{}-{}", std::process::id(), path.file_name().unwrap().to_string_lossy()));
    let mut dice = Dice(whole.iter().fold(88172645463325252, |h, b| (h ^ *b as u64).wrapping_mul(1099511628211)) | 1);
    for i in 0..=count {
        let mut b = whole.clone();
        if i > 0 {
            damage(&mut b, &mut dice);
        }
        std::fs::write(&copy, &b).unwrap();
        let place = match (c_tags::read_tags(&copy), old_tags::read_tags(&copy)) {
            (Some(new), Some(mut old)) => {
                let lost = fill(&mut old, &new);
                let unlike = unlike(&new, &old);
                // It puts four bits of the length of FLAC in the wrong place; more than a day needs them.
                let day = file.ends_with(".flac") && new.duration_ms > 86_400_000;
                if !unlike.is_empty() && !day {
                    messages.push(format!("copy {i}: {}", unlike.join(", ")));
                    1
                } else if lost {
                    4
                } else {
                    0
                }
            }
            (None, Some(_)) => {
                messages.push(format!("copy {i}: not read in C"));
                1
            }
            (Some(_), None) => 2,
            (None, None) => 3,
        };
        counts[place] += 1;
        if place == 1 {
            if let Ok(dir) = std::env::var("KEEP") {
                std::fs::copy(&copy, std::path::Path::new(&dir).join(format!("{i}-{}", path.file_name().unwrap().to_string_lossy()))).unwrap();
            }
        }
    }
    std::fs::remove_file(&copy).unwrap();
    (counts, messages)
}
