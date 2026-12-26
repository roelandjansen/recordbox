//! The app's own pdb.rs, device_library.rs and anlz.rs, run on a file: the reference for tests/parity.c.

#[allow(dead_code)]
#[path = "../../../../app/src/export/pdb.rs"]
mod pdb;

#[allow(dead_code)]
#[path = "../../../../app/src/export/device_library.rs"]
mod device_library;

#[allow(dead_code)]
#[path = "../../../../app/src/export/anlz.rs"]
mod anlz;

#[path = "../../../../app/src/phrase_mask.rs"]
mod phrase;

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

use anlz::{build_with, parse_cues, pqtz_entries, read_sections, read_valid_section_list, section_list, Overrides};
use model::{Beat, Cue, CueKind, MeasuredWave, Waveform};
use device_library::{build_export_ext, build_export_pdb, parse_pdb, read_ext_tags, DeviceLibrary, UsbBrowse};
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

/// A track's three analysis files, one after the other, made from `dat` and the files beside it
/// in the way `mode` says. Beats, cues and waveforms are the ones tests/parity.c makes.
fn analysis(dat: &std::path::Path, mode: &str) -> Vec<u8> {
    let mut beats: Vec<Beat> = (0..400u64)
        .map(|i| Beat { time: (120_123 + i * 468_750 + i % 5 * 7) as f64 / 1e6, bpm: 128.0 + (i / 100) as f64 * 0.333, beat: (i % 4 + 1) as u8, index: i as usize })
        .collect();
    let mut cues: Vec<Cue> = (0..60u64)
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
        .collect();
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
