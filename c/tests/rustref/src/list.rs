//! The app's own export, run on the list files of `rbtool export`. What the export takes from the
//! rest of the app are stand-ins: every track of a list has its analysis already.

use crate::model::*;
use crate::usb::{ExportNode, ExportRequest, ExportTrack};
use std::path::{Path, PathBuf};

fn grid(base: &Path, bpm100: f64) -> BeatGrid {
    let sections = crate::anlz::read_sections(&base.with_extension("DAT"));
    let listed: Vec<(f64, f64, u8)> = crate::old_anlz::pqtz_entries(&sections["PQTZ"]).iter().map(|e| (e.2 as f64 / 1e3, e.1 as f64 / 100.0, e.0 as u8)).collect();
    let first = listed[0];
    let mut g = BeatGrid { anchors: vec![GridAnchor { time: first.0, bpm: bpm100 / 100.0, beat: first.2 }], listed, listed_for: 0, bar_origin: None };
    g.listed_for = g.anchors_key();
    g
}

/// Puts a node into the folder with this id.
fn insert(nodes: &mut [ExportNode], parent: i64, node: &ExportNode) {
    for n in nodes {
        if n.id == parent {
            n.children.push(node.clone());
        } else {
            insert(&mut n.children, parent, node);
        }
    }
}

pub fn read_list(root: &Path, text: &str) -> ExportRequest {
    let mut req = ExportRequest { root: root.to_path_buf(), ..Default::default() };
    let mut order: Vec<i64> = vec![];
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = line.split('\t').collect();
        let id = |i: usize| p[i].parse::<i64>().unwrap();
        match p[0] {
            "fat32" => req.fs = "msdos".into(),
            "copy-changed" => req.recopy_changed = true,
            "keep-cues" => req.keep_device_cues = true,
            "remove-unused" => req.delete_unreferenced = true,
            "remove-list" => req.remove_nodes.push(id(1) as u32),
            "device-name" => req.device_name = Some(p[1].into()),
            "category" => req.tag_categories.push((p[1].into(), p[2..].iter().map(|s| s.to_string()).collect())),
            "track" => {
                let track = Track { id: id(1), path: p[2].into(), key: -1, ..Default::default() };
                order.push(track.id);
                req.tracks.insert(track.id, ExportTrack { track, cues: vec![], grid: None, wave: None, tags: vec![], rb_anlz: None, grid_same: false, vocal: None, phrases: None });
            }
            "folder" | "playlist" => {
                let node = ExportNode { id: id(1), name: p[3].into(), folder: p[0] == "folder", children: vec![], tracks: p[4..].iter().map(|s| s.parse().unwrap()).collect() };
                if id(2) == 0 {
                    req.nodes.push(node);
                } else {
                    insert(&mut req.nodes, id(2), &node);
                }
            }
            field => {
                let et = req.tracks.get_mut(order.last().unwrap()).unwrap();
                let t = &mut et.track;
                let s = p[1].to_string();
                let n = p[1].parse::<u32>().unwrap_or(0);
                match field {
                    "title" => t.title = s,
                    "artist" => t.artist = s,
                    "album" => t.album = s,
                    "album-artist" => t.album_artist = s,
                    "genre" => t.genre = s,
                    "label" => t.label = s,
                    "remixer" => t.remixer = s,
                    "original-artist" => t.original_artist = s,
                    "composer" => t.composer = s,
                    "key" => t.key_text = s,
                    "mix-name" => t.mix_name = s,
                    "comment" => t.comment = s,
                    "message" => t.message = s,
                    "lyricist" => t.lyricist = s,
                    "date-added" => t.date_added = s,
                    "release-date" => t.release_date = s,
                    "samples" => t.raw_samples = n as u64,
                    "bpm100" => t.bpm = n as f64 / 100.0,
                    "bitrate" => t.bitrate = n,
                    "sample-rate" => t.sample_rate = n,
                    "track-no" => t.track_no = n as i32,
                    "disc-no" => t.disc_no = n as i32,
                    "year" => t.year = n as i32,
                    "duration" => t.duration = n as f64,
                    "sample-depth" => t.bit_depth = n,
                    "rating" => t.rating = n as u8,
                    "color" => t.color = n as u8,
                    "autoload" => t.autoload_hotcue = n != 0,
                    // The picture both sizes were made from is beside them.
                    "picture" => t.artwork = p[2].replace("_small.jpg", ".png"),
                    "tag" => et.tags.push((p[1].into(), p[2].into())),
                    "analysis" => et.rb_anlz = Some(PathBuf::from(p[1])),
                    "embedding" => assert!(et.rb_anlz.as_ref().unwrap().with_extension("3EX") == Path::new(p[1])),
                    "cue" => {
                        let hot = p[1] != "memory";
                        let (start, end) = (id(2), id(3));
                        et.cues.push(Cue {
                            id: 0,
                            track_id: 0,
                            kind: if hot { CueKind::Hot } else { CueKind::Memory },
                            slot: if hot { (p[1].as_bytes()[0] - b'A') as i32 } else { -1 },
                            start: start as f64 / 1e3,
                            end: (end > start).then_some(end as f64 / 1e3),
                            color: p[4].parse().unwrap(),
                            comment: p[5].into(),
                            active_loop: false,
                        });
                    }
                    other => panic!("unknown field {other}"),
                }
            }
        }
    }
    for et in req.tracks.values_mut() {
        et.grid = et.rb_anlz.as_ref().map(|b| grid(b, et.track.bpm * 100.0));
    }
    req
}

/// Runs the old export in Rust, or the app's present one.
pub fn export(root: &Path, text: &str, app: bool) -> bool {
    let run_export = if app { crate::usb::run_export } else { crate::old_export::run_export };
    match run_export(read_list(root, text), &|_| {}, &std::sync::atomic::AtomicBool::new(false)) {
        Ok(m) => println!("{m}"),
        Err(e) => {
            eprintln!("{e}");
            return false;
        }
    }
    true
}

/// Pictures for the lists, in the two sizes the app makes of them, and the names it knows them by.
pub fn pictures(dir: &Path) {
    use image::imageops::FilterType::Triangle;
    for n in 0..4u8 {
        let path = dir.join(format!("p{n}.png"));
        image::RgbImage::from_fn(300, 260, |x, y| image::Rgb([x as u8, y as u8, n * 60])).save(&path).unwrap();
        let img = image::open(&path).unwrap();
        for (name, size) in [("small", 80), ("large", 240)] {
            img.resize_to_fill(size, size, Triangle).to_rgb8().save(dir.join(format!("p{n}_{name}.jpg"))).unwrap();
        }
        std::fs::write(dir.join(format!("p{n}.key")), crate::files::hex(crate::files::sha256_file(&path).unwrap())).unwrap();
    }
}

#[allow(dead_code)]
pub mod stand_ins {
    use crate::model::*;

    pub mod analysis {
        use super::*;

        #[derive(Default)]
        pub struct AnalysisSettings {
            pub do_key: bool,
            pub key_nn: bool,
            pub key_pitch: bool,
        }

        pub struct AnalysisResult {
            pub grid: Option<BeatGrid>,
            pub wave: Waveform,
            pub key: i32,
            pub key_nn: Option<super::key_nn::NnKey>,
            pub raw_samples: u64,
            pub sample_rate: u32,
            pub duration: f64,
            pub bpm: f64,
            pub vocal: Option<Vec<u8>>,
        }

        pub fn analyze_with_track_grid(_: &str, _: &AnalysisSettings, _: Option<(&BeatGrid, f64)>) -> anyhow::Result<AnalysisResult> {
            Err(anyhow::anyhow!("no analysis here"))
        }
    }

    pub mod key_nn {
        #[derive(Clone, Copy)]
        pub struct NnKey;
    }

    pub mod key_nn_app {
        pub struct KeyNnPrefs {
            pub mode: u8,
        }

        pub fn chosen_key(_: &KeyNnPrefs, key: i32, _: Option<super::key_nn::NnKey>) -> i32 {
            key
        }
    }

    pub mod rbimport {
        pub fn read_pqtz_grid(_: &std::path::Path) -> Option<super::BeatGrid> {
            Some(super::BeatGrid::default())
        }
    }

    pub mod app {
        pub fn grids_match(_: &super::BeatGrid, _: &super::BeatGrid) -> bool {
            true
        }
    }

    pub mod audio {
        pub struct Decoded;

        impl Decoded {
            pub fn duration(&self) -> f64 {
                0.0
            }
        }

        pub fn decode_for_analysis(_: &str) -> anyhow::Result<(Decoded, ())> {
            Err(anyhow::anyhow!("no audio here"))
        }
    }

    pub mod phrase_analysis {
        #[derive(Clone)]
        pub struct Structure;

        pub fn pssi(_: &Structure) -> Vec<u8> {
            unimplemented!()
        }

        pub fn key_input(_: &super::Track) {}

        pub fn analyze_audio(_: &super::audio::Decoded, _: &[super::Beat], _: f64, _: ()) -> Option<Structure> {
            None
        }
    }
}
