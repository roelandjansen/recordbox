//! How files were found in folders before the C library did it, and a comparison of the two.

use std::collections::HashMap;
use std::path::PathBuf;

fn collect_audio(paths: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for p in paths {
        if p.is_dir() {
            for e in walkdir::WalkDir::new(p).follow_links(true).into_iter().flatten() {
                let ep = e.path();
                let hidden = ep.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with('.')).unwrap_or(false);
                if e.file_type().is_file() && !hidden && crate::audio::has_audio_extension(ep) {
                    out.push(ep.to_path_buf());
                }
            }
        } else if crate::audio::has_audio_extension(p) {
            out.push(p.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn scan_file_names(folders: &[PathBuf]) -> HashMap<String, Vec<PathBuf>> {
    let mut by_name: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for folder in folders {
        for e in walkdir::WalkDir::new(folder).into_iter().flatten() {
            if e.file_type().is_file() {
                if let Some(n) = e.file_name().to_str() {
                    let v = by_name.entry(crate::smart::fold(n)).or_default();
                    if !v.iter().any(|p| p == e.path()) {
                        v.push(e.path().to_path_buf());
                    }
                }
            }
        }
    }
    by_name
}

fn pick_relocation(cands: &[(PathBuf, u64)], size: u64) -> Option<PathBuf> {
    match cands {
        [] => None,
        [(p, l)] => (size == 0 || *l == size).then(|| p.clone()),
        _ => {
            let same: Vec<_> = cands.iter().filter(|(_, l)| size > 0 && *l == size).collect();
            if same.len() == 1 { Some(same[0].0.clone()) } else { None }
        }
    }
}

#[test]
fn files_are_found_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut r = StdRng::seed_from_u64(44);
    const FOLDERS: [&str; 5] = ["Sets", "Älter", "a b", "B", "日本"];
    const FILES: [&str; 12] = ["One.mp3", "ONE.MP3", "one.mp3", "É.flac", "e\u{301}.flac", "two.wav", "notes.txt", ".one.mp3", "._two.wav", "x.aiff", "no end", "y.m4a"];
    let base = std::env::temp_dir().join(format!("recordbox_found_{}", std::process::id()));
    for i in 0..150 {
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut folders = vec![base.clone()];
        for _ in 0..r.gen_range(0..8) {
            let p = folders[r.gen_range(0..folders.len())].join(FOLDERS[r.gen_range(0..5)]);
            if std::fs::create_dir(&p).is_ok() {
                folders.push(p);
            }
        }
        for _ in 0..r.gen_range(0..25) {
            let p = folders[r.gen_range(0..folders.len())].join(FILES[r.gen_range(0..12)]);
            std::fs::write(&p, vec![b'x'; r.gen_range(0..3)]).unwrap();
        }
        let mut places: Vec<PathBuf> = (0..r.gen_range(0..4)).map(|_| folders[r.gen_range(0..folders.len())].clone()).collect();
        let found = crate::c_found::Found::names(&places);
        let old = scan_file_names(&places);
        for name in FILES {
            let mut want = old.get(&crate::smart::fold(name)).cloned().unwrap_or_default();
            want.sort();
            let got = found.named(name);
            assert_eq!(got, want, "{i} {name}");
            for size in 0..3 {
                let sized: Vec<(PathBuf, u64)> = want.iter().map(|p| (p.clone(), std::fs::metadata(p).unwrap().len())).collect();
                assert_eq!(crate::c_found::lost(&got, size), pick_relocation(&sized, size), "{i} {name} {size} {sized:?}");
            }
        }
        places.push(base.join("gone.mp3"));
        places.push(base.join("gone.txt"));
        places.push(base.join("One.mp3"));
        let want = collect_audio(&places);
        assert_eq!(crate::c_found::music(&places), want, "{i} {places:?}");
    }
    let _ = std::fs::remove_dir_all(&base);
}
