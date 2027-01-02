//! How tracks were compared for Track Suggestion before the C library did it, and a comparison of the two.

use crate::app::key_distance;
use crate::model::Track;
use std::collections::HashSet;

fn year_of(t: &Track) -> Option<i32> {
    if t.year > 1900 {
        return Some(t.year);
    }
    t.release_date.get(..4).and_then(|y| y.parse::<i32>().ok()).filter(|y| *y > 1900)
}

/// Era: 1 for the same year, falling to 0 ten years apart. None when a year is unknown.
fn era_score(a: &Track, b: &Track) -> Option<f64> {
    let d = (year_of(a)? - year_of(b)?).abs() as f64;
    Some((1.0 - d / 10.0).max(0.0))
}

fn people(s: &str) -> HashSet<String> {
    let folded = crate::smart::fold(s);
    let mut cut = folded.clone();
    for sep in [" feat. ", " feat ", " ft. ", " ft ", " featuring ", " vs. ", " vs ", " x ", " & ", " and ", ";", "/"] {
        cut = cut.replace(sep, ",");
    }
    cut.split(',').map(|p| p.trim().trim_matches(|c| c == '(' || c == ')').to_string()).filter(|p| !p.is_empty()).collect()
}

/// Association: shared artists (title "feat." names count), remixer, label, album and genre.
/// 0 when nothing is shared.
fn association_score(a: &Track, b: &Track) -> f64 {
    let same = |x: &str, y: &str| !x.trim().is_empty() && crate::smart::fold(x.trim()) == crate::smart::fold(y.trim());
    let pa: HashSet<String> = people(&a.artist).union(&people(&a.remixer)).cloned().chain(people(&a.original_artist)).collect();
    let pb: HashSet<String> = people(&b.artist).union(&people(&b.remixer)).cloned().chain(people(&b.original_artist)).collect();
    let mut s = 0.0;
    let shared = pa.intersection(&pb).count();
    if shared > 0 {
        s += 0.5 + 0.1 * (shared.min(3) - 1) as f64;
    } else {
        // "Including when the title contains artist name (e.g. feat..)"
        let (ta, tb) = (crate::smart::fold(&a.title), crate::smart::fold(&b.title));
        if pa.iter().any(|p| p.len() > 2 && tb.contains(p.as_str())) || pb.iter().any(|p| p.len() > 2 && ta.contains(p.as_str())) {
            s += 0.35;
        }
    }
    if same(&a.label, &b.label) {
        s += 0.3;
    }
    if same(&a.album, &b.album) {
        s += 0.15;
    }
    if same(&a.genre, &b.genre) {
        s += 0.1;
    }
    f64::min(s, 1.0)
}

/// Spectral balance and dynamics of a track from its stored preview waveform (400 columns of
/// peak and RMS levels: full, low, mid, high): low, mid and high share of the level, and how
/// much the level varies along the track.
fn mood_features(preview: &[u8]) -> Option<[f64; 4]> {
    let wave;
    let cols: &[[u8; 8]] = match preview.len() {
        // Old previews stored display levels only. Use the same linear
        // approximation as the full waveform, including every column.
        1600 => { wave = crate::model::Waveform::from_bytes(preview); &wave.frames },
        3200 => preview.as_chunks::<8>().0,
        _ => return None,
    };
    let mut total = [0u32; 4];
    let mut squares = 0u32;
    for col in cols {
        for i in 0..4 {
            total[i] += u32::from(col[i + 4]);
        }
        squares += u32::from(col[4]).pow(2);
    }
    let count = cols.len() as f64;
    let [full, low, mid, high] = total.map(|v| f64::from(v) / count);
    let sum = low + mid + high;
    if full <= 0.5 || sum <= 0.5 {
        return None;
    }
    let var = (f64::from(squares) / count - full * full).max(0.0);
    Some([low / sum, mid / sum, high / sum, (var.sqrt() / full).min(1.0)])
}

/// Mood: the same mode (major/minor), a similar sound (balance and dynamics of the waveform),
/// a similar tempo and shared My Tags. None when neither track gives anything to compare.
fn mood_score(a: &Track, b: &Track, fa: Option<[f64; 4]>, fb: Option<[f64; 4]>, tags_a: Option<&HashSet<i64>>, tags_b: Option<&HashSet<i64>>) -> Option<f64> {
    let mut parts: Vec<(f64, f64)> = vec![];
    if (0..24).contains(&a.key) && (0..24).contains(&b.key) {
        parts.push((if a.key / 12 == b.key / 12 { 1.0 } else { 0.0 }, 0.25));
    }
    if let (Some(x), Some(y)) = (fa, fb) {
        let d = ((x[0] - y[0]).powi(2) + (x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt() / 0.25 + (x[3] - y[3]).abs() / 0.5;
        parts.push(((1.0 - d).max(0.0), 0.45));
    }
    if let Some(d) = bpm_gap(a.bpm, b.bpm) {
        parts.push(((1.0 - d / 12.0).max(0.0), 0.15));
    }
    if let (Some(x), Some(y)) = (tags_a, tags_b) {
        if !x.is_empty() && !y.is_empty() {
            let inter = x.intersection(y).count() as f64;
            parts.push((inter / (x.len() + y.len()) as f64 * 2.0, 0.15));
        }
    }
    weighted(&parts)
}

/// Smallest tempo difference in percent, counting half and double tempo.
fn bpm_gap(a: f64, b: f64) -> Option<f64> {
    if a <= 0.0 || b <= 0.0 {
        return None;
    }
    Some([b, b * 2.0, b / 2.0].iter().map(|x| ((x - a) / a * 100.0).abs()).fold(f64::MAX, f64::min))
}

/// How well two tracks mix: tempo within 8 % and keys close on the key wheel.
fn mix_score(a: &Track, b: &Track) -> Option<f64> {
    let mut parts: Vec<(f64, f64)> = vec![];
    if let Some(d) = bpm_gap(a.bpm, b.bpm) {
        parts.push(((1.0 - d / 8.0).max(0.0), 0.55));
    }
    if let Some(d) = key_distance(a.key, b.key) {
        parts.push(((1.0 - d as f64 / 3.0).max(0.0), 0.45));
    }
    weighted(&parts)
}

fn weighted(parts: &[(f64, f64)]) -> Option<f64> {
    let w: f64 = parts.iter().map(|p| p.1).sum();
    if w <= 0.0 {
        return None;
    }
    Some(parts.iter().map(|p| p.0 * p.1).sum::<f64>() / w)
}

/// The four scores of a candidate against the source track: (rank, era, mood, association),
/// each 0..1. Rank blends the others with how well the two tracks mix; a part that cannot be
/// judged (no year, not analysed) is left out of the blend.
fn suggestion_scores(src: &Track, t: &Track, f_src: Option<[f64; 4]>, f_t: Option<[f64; 4]>, tags_src: Option<&HashSet<i64>>, tags_t: Option<&HashSet<i64>>, matched: bool) -> [f64; 4] {
    let era = era_score(src, t);
    let mood = mood_score(src, t, f_src, f_t, tags_src, tags_t);
    let assoc = association_score(src, t);
    let mut parts: Vec<(f64, f64)> = vec![(assoc, 0.2)];
    if let Some(m) = mix_score(src, t) {
        parts.push((m, 0.45));
    }
    if let Some(m) = mood {
        parts.push((m, 0.2));
    }
    if let Some(e) = era {
        parts.push((e, 0.15));
    }
    let mut rank = weighted(&parts).unwrap_or(0.0);
    // A pair the user registered as a good match always ranks above the rest.
    if matched {
        rank = 1.0 + rank;
    }
    [rank, era.unwrap_or(0.0), mood.unwrap_or(0.0), assoc]
}

#[test]
fn tracks_are_compared_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut r = StdRng::seed_from_u64(45);
    const PEOPLE: [&str; 8] = ["Ann", "ann", "Bob Dee", "Çelik", "çelik", "DJ 9", "Zed", "Al"];
    const SIGNS: [&str; 12] = [", ", " feat. ", " Feat ", " ft. ", " ft ", " featuring ", " vs. ", " vs ", " x ", " & ", " and ", ";"];
    const LABELS: [&str; 5] = ["", "Nervous", " nervous ", "Ünder", "  "];
    fn names(r: &mut StdRng) -> String {
        let mut s = String::new();
        for i in 0..r.gen_range(0..4) {
            if i > 0 {
                s += SIGNS[r.gen_range(0..12)];
            }
            s += PEOPLE[r.gen_range(0..8)];
        }
        s
    }
    let mut track = |r: &mut StdRng| -> (Track, Vec<u8>, HashSet<i64>) {
        let of = |r: &mut StdRng| LABELS[r.gen_range(0..5)].to_string();
        let t = Track {
            title: [format!("Night (feat. {})", PEOPLE[r.gen_range(0..8)]), format!("{} Song", PEOPLE[r.gen_range(0..8)]), "Other".into()][r.gen_range(0..3)].clone(),
            artist: names(r),
            remixer: names(r),
            original_artist: if r.gen() { names(r) } else { String::new() },
            label: of(r),
            album: of(r),
            genre: of(r),
            bpm: [0.0, 64.0, 126.0, 128.0, 133.5, 174.0][r.gen_range(0..6)],
            key: r.gen_range(-1..25),
            year: [0, 1900, 1995, 2014, 2020][r.gen_range(0..5)],
            release_date: ["", "2011-02-03", "1899", "x201", "20"][r.gen_range(0..5)].into(),
            ..Default::default()
        };
        let size = [0, 1600, 3200, 3200, 100][r.gen_range(0..5)];
        let most = [0u32, 1, 30, 256][r.gen_range(0..4)];
        let preview = (0..size).map(|_| if most == 0 { 0 } else { r.gen_range(0..most) as u8 }).collect();
        (t, preview, (0..r.gen_range(0..5)).map(|_| r.gen_range(1..8)).collect())
    };
    for i in 0..20_000 {
        let (a, pa, ta) = track(&mut r);
        let (b, pb, tb) = track(&mut r);
        let (fa, fb) = (mood_features(&pa), mood_features(&pb));
        let same = |x: Option<[f64; 4]>, y: Option<[f64; 4]>| match (x, y) {
            (Some(x), Some(y)) => x.iter().zip(&y).all(|(x, y)| (x - y).abs() < 1e-9),
            (x, y) => x.is_none() && y.is_none(),
        };
        assert!(same(fa, crate::c_related::sound(&pa)) && same(fb, crate::c_related::sound(&pb)), "{i}");
        let (list_a, list_b): (Vec<i64>, Vec<i64>) = (ta.iter().copied().collect(), tb.iter().copied().collect());
        let matched = r.gen();
        let old = suggestion_scores(&a, &b, fa, fb, Some(&ta), Some(&tb), matched);
        let new = crate::c_related::Source::new(&a, fa, &list_a).compare(&b, fb, &list_b, matched);
        assert!(old.iter().zip(&new).all(|(x, y)| (x - y).abs() < 1e-9), "{i} {old:?} {new:?} {a:?} {b:?}");
    }
}
