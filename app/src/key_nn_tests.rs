//! Tests of the Enhanced key detector. The ignored ones need the released checkpoint and, for
//! the equality check, the released Python code; each says what it reads.

use super::*;
use crate::c_key::steps;
use crate::key_nn_old::{pick, pitch, softmax, Conv, Ensemble, Net, N_KEYS};
use crate::key_nn_old_front as front;
use std::io::{BufRead, BufReader};

/// A network with fixed pseudo-random weights (no checkpoint needed).
fn toy_net() -> Net {
    let mut seed = 12345u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) as f32
    };
    let nf = 4;
    let shapes = [
        (1, nf, 5),
        (nf, nf, 3),
        (nf, 2 * nf, 3),
        (2 * nf, 2 * nf, 3),
        (2 * nf, 4 * nf, 3),
        (4 * nf, 4 * nf, 3),
        (4 * nf, 8 * nf, 3),
        (8 * nf, 8 * nf, 3),
        (8 * nf, N_KEYS, 1),
    ];
    let convs = shapes
        .iter()
        .map(|&(cin, cout, k)| {
            let n = cin * k * k;
            let s = 1.5 / (n as f32).sqrt();
            Conv {
                cin,
                cout,
                k,
                w: (0..cout * n).map(|_| rnd() * s).collect(),
                b: (0..cout).map(|_| rnd() * 0.1).collect(),
            }
        })
        .collect();
    Net { convs }
}

#[test]
fn chunks_give_the_whole_track_result() {
    let net = toy_net();
    for frames in [9usize, 100, 2047, 2048, 2049, 2112, 5001] {
        let spec: Vec<f32> = (0..front::N_BINS * frames)
            .map(|i| ((i * 7919 % 1000) as f32 / 1000.0).sin().abs())
            .collect();
        let chunked = net.logits(&spec, frames).unwrap();
        let (out, h, w) = net.forward(spec.clone(), front::N_BINS, frames);
        let mut whole = [0f64; N_KEYS];
        for c in 0..N_KEYS {
            whole[c] = out[c * h * w..(c + 1) * h * w].iter().map(|v| *v as f64).sum::<f64>() / (h * w) as f64;
        }
        let d = chunked.iter().zip(&whole).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(d < 1e-5, "{frames} frames: chunked and whole differ by {d}");
    }
    assert!(
        net.logits(&vec![0.0; front::N_BINS * 7], 7).is_none(),
        "under 8 frames there is no output"
    );
}

#[test]
fn short_sampler_loops_keep_the_compatible_result() {
    let net = toy_net();
    for (n, enough) in [(77_851, false), (79_379, false), (79_380, true)] {
        let (spec, frames) = front::spectrogram(&vec![0.0; n]).unwrap();
        let nn = net.logits(&spec, frames).map(|l| pick(&softmax(&l)));
        assert_eq!(nn.is_some(), enough, "{n} frames of audio");
        if !enough {
            assert_eq!(crate::key_nn_app::chosen_key(&crate::key_nn_app::KeyNnPrefs { mode: 1 }, 4, nn), 4);
        }
    }
}

#[test]
fn softmax_and_pick() {
    let mut l = [0f64; N_KEYS];
    l[7] = 3.0;
    let p = softmax(&l);
    assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    let k = pick(&p);
    assert_eq!(k.key, 7);
    assert!(k.conf > 0.4 && k.conf < 1.0);
}

/// A file as torch.save() makes it from a network. The numbers of batch norm are such that it changes the weights.
fn checkpoint(net: &Net) -> Vec<u8> {
    fn string(p: &mut Vec<u8>, s: &str) {
        p.push(b'X');
        p.extend((s.len() as u32).to_le_bytes());
        p.extend(s.as_bytes());
    }
    fn int(p: &mut Vec<u8>, n: usize) {
        p.push(b'J');
        p.extend((n as i32).to_le_bytes());
    }
    let mut p = b"\x80\x02ccollections\nOrderedDict\n)R(".to_vec();
    let mut files: Vec<Vec<f32>> = Vec::new();
    let mut add = |p: &mut Vec<u8>, name: &str, shape: &[usize], v: Vec<f32>| {
        string(p, name);
        p.extend(b"ctorch._utils\n_rebuild_tensor_v2\n((");
        string(p, "storage");
        p.extend(b"ctorch\nFloatStorage\n");
        string(p, &files.len().to_string());
        string(p, "cpu");
        int(p, v.len());
        p.extend(b"tQK\0(");
        shape.iter().for_each(|n| int(p, *n));
        p.extend(b"t(");
        (0..shape.len()).for_each(|i| int(p, shape[i + 1..].iter().product()));
        p.extend(b"t\x89ccollections\nOrderedDict\n)RtR");
        files.push(v);
    };
    for (i, c) in net.convs.iter().enumerate() {
        let name = |s: &str| format!("conv{}.{s}", i + 1);
        add(&mut p, &name("conv.weight"), &[c.cout, c.cin, c.k, c.k], c.w.clone());
        for (s, v) in [("bn.weight", 1.5), ("bn.bias", 0.05), ("bn.running_mean", -0.1), ("bn.running_var", 2.0)] {
            add(&mut p, &name(s), &[c.cout], (0..c.cout).map(|o| v + c.b[o]).collect());
        }
    }
    p.extend(b"u.");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("net/data.pkl", stored).unwrap();
    zip.write_all(&p).unwrap();
    for (i, v) in files.iter().enumerate() {
        zip.start_file(format!("net/data/{i}"), stored).unwrap();
        zip.write_all(&v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Both versions from the same bytes.
fn both(checkpoint: &[u8]) -> (Detector, Ensemble) {
    let mut f = tempfile::Builder::new().suffix(".pt").tempfile().unwrap();
    f.write_all(checkpoint).unwrap();
    (Detector::new(checkpoint).unwrap(), Ensemble::load(f.path()).unwrap())
}

fn furthest<T: Copy + Into<f64>>(a: &[T], b: &[T]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| ((*a).into() - (*b).into()).abs()).fold(0.0, f64::max)
}

/// Notes with overtones and some noise, in two different channels.
fn made_up_music(rate: u32, seconds: f64, seed: u64) -> Vec<f32> {
    let mut x = seed;
    let mut rnd = move || {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (x >> 33) as f64 / (1u64 << 31) as f64
    };
    let notes: Vec<(f64, f64)> = (0..(seconds * 2.0) as usize + 1).map(|_| (55.0 * 2f64.powf((rnd() * 48.0).floor() / 12.0), rnd())).collect();
    (0..(seconds * rate as f64) as usize)
        .flat_map(|i| {
            let t = i as f64 / rate as f64;
            let (f, side) = notes[(t * 2.0) as usize];
            let v: f64 = (1..6).map(|h| (std::f64::consts::TAU * f * h as f64 * t).sin() / h as f64).sum::<f64>() * 0.3;
            [(v * side + (rnd() - 0.5) * 0.05) as f32, (v * (1.0 - side) + (rnd() - 0.5) * 0.05) as f32]
        })
        .collect()
}

/// Every step and the answer of the C library, compared with the old code. Returns the largest differences of the samples,
/// the spectrum and the likelihoods.
fn compare(c: &Detector, old: &Ensemble, samples: &[f32], channels: u32, rate: u32) -> (f64, f64, f64) {
    let mono = front::mono_44k(samples, channels as usize, rate);
    let d_mono = furthest(&steps::mono(samples, channels, rate), &mono);
    let mut d_spec = 0.0;
    let mut d_like = 0.0;
    for wide in [false, true] {
        let a = steps::spectrum(c, &mono, wide);
        let b = if wide { front::pitch_spectrogram(&mono) } else { front::spectrogram(&mono) };
        assert_eq!(a.is_some(), b.is_some());
        let (Some((a, frames)), Some((b, old_frames))) = (a, b) else { continue };
        assert_eq!(frames, old_frames);
        d_spec = furthest(&a, &b).max(d_spec);
        if !wide {
            let (a, b) = (steps::likelihoods(c, &b, frames), old.probabilities(&b, frames));
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                d_like = furthest(&a, &b);
            }
        }
    }
    let b = front::spectrogram(&mono).and_then(|(s, f)| old.probabilities(&s, f)).map(|p| pick(&p));
    let checked = pitch::detect(old, mono);
    for (a, b) in [(c.detect(samples, channels, rate, false), b), (c.detect(samples, channels, rate, true), checked)] {
        assert_eq!(a.map(|a| (a.key, a.pitch.map(|p| p.0))), b.map(|b| (b.key, b.pitch.map(|p| p.0))));
        if let (Some(a), Some(b)) = (a, b) {
            d_like = d_like.max((a.conf - b.conf).abs() as f64).max((a.pitch.map_or(0.0, |p| p.1) - b.pitch.map_or(0.0, |p| p.1)).abs() as f64);
        }
    }
    (d_mono, d_spec, d_like)
}

#[test]
fn the_c_library_gives_the_answers_of_the_old_code() {
    let (c, old) = both(&checkpoint(&toy_net()));
    let mut most = (0f64, 0f64, 0f64);
    for (channels, rate, seconds) in [
        (2, 44100, 20.0), (1, 44100, 9.7), (2, 48000, 12.3), (2, 96000, 5.0), (1, 22050, 7.0), (2, 32000, 6.1), (2, 44099, 3.0), (3, 8000, 4.0), (2, 0, 3.0),
        (2, 44100, 1.79), (2, 44100, 1.81), (1, 44100, 0.3), (1, 44100, 0.41), (1, 48000, 0.0), (1, 44100, 0.0),
    ] {
        let mut x = made_up_music(if rate == 0 { 44100 } else { rate }, seconds, 7 + rate as u64);
        if channels == 1 {
            x = x.chunks_exact(2).map(|v| v[0]).collect();
        } else if channels == 3 {
            x = x.chunks_exact(2).flat_map(|v| [v[0], v[1], v[0] * 0.3]).collect();
        }
        let d = compare(&c, &old, &x, channels, rate);
        println!("{channels} channels, {rate} Hz, {seconds} s: {d:?}");
        most = (most.0.max(d.0), most.1.max(d.1), most.2.max(d.2));
    }
    assert!(most.0 < 1e-6 && most.1 < 1e-5 && most.2 < 1e-6, "{most:?}");
}

#[test]
fn a_long_track_is_the_same_as_in_the_old_code() {
    let (c, old) = both(&checkpoint(&toy_net()));
    for frames in [7usize, 8, 9, 100, 2047, 2048, 2049, 2112, 5001] {
        let spec: Vec<f32> = (0..front::N_BINS * frames).map(|i| ((i * 7919 % 1000) as f32 / 1000.0).sin().abs()).collect();
        let (a, b) = (steps::likelihoods(&c, &spec, frames), old.probabilities(&spec, frames));
        assert_eq!(a.is_some(), frames >= 8);
        if let (Some(a), Some(b)) = (a, b) {
            assert!(furthest(&a, &b) < 1e-6, "{frames} frames: {}", furthest(&a, &b));
        }
    }
}

/// The same with the released checkpoint, PREPDECK_KEYNN_MODEL, on made-up music and the files of PREPDECK_KEYNN_LIST, and
/// what each version takes.
#[test]
#[ignore]
fn key_nn_c_and_old() {
    let model = std::env::var("PREPDECK_KEYNN_MODEL").map(PathBuf::from).unwrap_or_else(|_| model_path());
    assert!(verified(&model));
    let (c, old) = both(&std::fs::read(model).unwrap());
    let mut tracks: Vec<(String, Vec<f32>, u32)> = (0..8).map(|i| {
        let rate = if i % 3 == 2 { 48000 } else { 44100 };
        (format!("made up {i}"), made_up_music(rate, 10.0 + 40.0 * i as f64, i), rate)
    }).collect();
    if std::env::var("PREPDECK_KEYNN_LIST").is_ok() {
        for (id, path) in read_list() {
            let d = crate::audio::decode_file(&path).unwrap();
            let (samples, channels, rate) = enhanced_samples(&path, &d);
            let samples = if channels == 1 { samples.iter().flat_map(|v| [*v, *v]).collect() } else { samples.into_owned() };
            tracks.push((id, samples, rate));
        }
    }
    let time = |f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        t.elapsed().as_secs_f64()
    };
    for (name, x, rate) in &tracks {
        let d = compare(&c, &old, x, 2, *rate);
        let mut key = None;
        let new = time(&mut || key = c.detect(x, 2, *rate, false));
        let mono = front::mono_44k(x, 2, *rate);
        let c_front = time(&mut || drop(steps::spectrum(&c, &mono, false)));
        let old_front = time(&mut || drop(front::spectrogram(&mono)));
        let was = time(&mut || assert!(front::spectrogram(front::mono_44k(x, 2, *rate)).and_then(|(s, f)| old.probabilities(&s, f)).is_some()));
        println!("{name}: {:.0} s of audio, key {:?}, differences {:.1e} {:.1e} {:.1e}; C {new:.3} s ({c_front:.3} spectrum), old {was:.3} s ({old_front:.3} spectrum)",
            x.len() as f64 / 2.0 / *rate as f64, key.map(|k| (k.key, k.conf)), d.0, d.1, d.2);
        assert!(d.2 < 1e-4, "{name}");
    }
}

/// The pinned checkpoint for the ignored tests: PREPDECK_KEYNN_MODEL, else the one in the models folder.
fn test_net() -> Detector {
    let p = std::env::var("PREPDECK_KEYNN_MODEL").map(PathBuf::from).unwrap_or_else(|_| model_path());
    assert_eq!(sha_hex(&p).unwrap(), MODEL.sha256, "{} is not the pinned checkpoint", p.display());
    Detector::new(&std::fs::read(p).unwrap()).expect("checkpoint")
}

/// One channel at 44.1 kHz of what the network sees.
fn enhanced_mono(path: &str, dec: &crate::audio::Decoded) -> Vec<f32> {
    let (samples, channels, rate) = enhanced_samples(path, dec);
    steps::mono(&samples, channels, rate)
}

fn read_list() -> Vec<(String, String)> {
    let f = std::env::var("PREPDECK_KEYNN_LIST").expect("PREPDECK_KEYNN_LIST=<file: id TAB audio path per line>");
    std::fs::read_to_string(f)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut it = l.splitn(2, '\t');
            let a = it.next().unwrap().to_string();
            match it.next() {
                Some(p) => (a, p.to_string()),
                None => (std::path::Path::new(&a).file_stem().unwrap().to_string_lossy().to_string(), a),
            }
        })
        .collect()
}

fn argmax(p: &[f64]) -> usize {
    (0..p.len()).max_by(|a, b| p[*a].partial_cmp(&p[*b]).unwrap()).unwrap()
}

/// Rust inference against the released Python code (MusicalKeyCNN at 61d8fc1, librosa,
/// torchaudio, torch) on the same files.
///
/// For every file of PREPDECK_KEYNN_LIST the app's decoder decodes it; that PCM is written to
/// PREPDECK_KEYNN_WORK (one file at a time, deleted after use) and given to the Python
/// reference, so both run the model on identical samples. The reference also decodes the file
/// the released way (torchaudio.load), which separates decoding from the model.
///
/// PREPDECK_KEYNN_PY=<python> PREPDECK_KEYNN_REF=<mkc_ref.py> PREPDECK_KEYNN_REPO=<MusicalKeyCNN
/// checkout> PREPDECK_KEYNN_MODEL=<keynet.pt> PREPDECK_KEYNN_OUT=<per-file tsv>
#[test]
#[ignore]
fn key_nn_equality() {
    let net = test_net();
    let list = read_list();
    let work = PathBuf::from(std::env::var("PREPDECK_KEYNN_WORK").expect("PREPDECK_KEYNN_WORK"));
    std::fs::create_dir_all(&work).unwrap();
    let py = std::env::var("PREPDECK_KEYNN_PY").expect("PREPDECK_KEYNN_PY");
    let script = std::env::var("PREPDECK_KEYNN_REF").expect("PREPDECK_KEYNN_REF");
    let repo = std::env::var("PREPDECK_KEYNN_REPO").expect("PREPDECK_KEYNN_REPO");
    let mut child = std::process::Command::new(py)
        .arg("-I")
        .arg(script)
        .arg(repo)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("python");
    let mut to_py = child.stdin.take().unwrap();
    let mut from_py = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    from_py.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "ready", "the reference did not start");
    let mut out = std::fs::File::create(std::env::var("PREPDECK_KEYNN_OUT").expect("PREPDECK_KEYNN_OUT")).unwrap();
    writeln!(
        out,
        "id\tsr\tframes_rust\tframes_py\tkey_rust\tkey_py_pcm\tkey_py_file\tmaxdiff_pcm\tmaxdiff_file\tp_rust\tp_py_pcm\tp_py_file"
    )
    .unwrap();
    let (mut n, mut same_pcm, mut same_file, mut n_file) = (0, 0, 0, 0);
    let (mut n_aligned, mut n_redecoded) = (0, 0);
    let (mut worst_pcm, mut worst_file) = ((0f64, String::new()), (0f64, String::new()));
    for (id, path) in &list {
        assert!(
            !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "invalid id"
        );
        // The decode the Enhanced analysis uses (`enhanced_samples`), or with
        // PREPDECK_KEYNN_DECODE=analysis the rekordbox-compatible analysis decode.
        let analysis_decode = std::env::var("PREPDECK_KEYNN_DECODE").map(|v| v == "analysis").unwrap_or(false);
        let Ok(d) = crate::audio::decode_file(path) else {
            eprintln!("{id}: the app could not decode {path}");
            continue;
        };
        let (samples, ch, sr) = if analysis_decode {
            (d.samples, 2, d.sr)
        } else {
            if path.to_ascii_lowercase().ends_with(".mp3") {
                if aligned_mono(path, &d).is_some() {
                    n_aligned += 1;
                } else {
                    n_redecoded += 1;
                }
            }
            (enhanced_mono(path, &d), 1, front::SR)
        };
        let pcm = work.join(format!("{id}.f32"));
        {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&pcm).unwrap());
            for v in &samples {
                f.write_all(&v.to_le_bytes()).unwrap();
            }
        }
        let mono = steps::mono(&samples, ch, sr);
        let Some((spec, frames)) = steps::spectrum(&net, &mono, false) else {
            let _ = std::fs::remove_file(&pcm);
            continue;
        };
        if let Ok(dir) = std::env::var("PREPDECK_KEYNN_DUMP") {
            let mut f = std::fs::File::create(PathBuf::from(dir).join(format!("{id}.rust.f32"))).unwrap();
            for v in &spec {
                f.write_all(&v.to_le_bytes()).unwrap();
            }
        }
        let Some(pr) = steps::likelihoods(&net, &spec, frames) else {
            eprintln!("{id}: too short for the network ({frames} frames, at least 8 needed); skipped");
            let _ = std::fs::remove_file(&pcm);
            continue;
        };
        writeln!(to_py, "{id}\t{}\t{sr}\t{ch}\t{path}", pcm.display()).unwrap();
        to_py.flush().unwrap();
        line.clear();
        from_py.read_line(&mut line).unwrap();
        if std::env::var("PREPDECK_KEYNN_KEEP").is_err() {
            let _ = std::fs::remove_file(&pcm);
        }
        let f: Vec<&str> = line.trim_end_matches('\n').split('\t').collect();
        assert_eq!(f[0], id);
        let parse = |s: &str| -> Option<Vec<f64>> { (!s.is_empty()).then(|| s.split(',').map(|v| v.parse().unwrap()).collect()) };
        let (pp, pf) = (parse(f[2]), parse(f.get(4).copied().unwrap_or("")));
        let Some(pp) = pp else {
            eprintln!("{id}: the reference failed on the PCM");
            continue;
        };
        n += 1;
        let dp = pr.iter().zip(&pp).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        if argmax(&pr) == argmax(&pp) {
            same_pcm += 1;
        }
        if dp > worst_pcm.0 {
            worst_pcm = (dp, id.clone());
        }
        let (kf, dfile) = match &pf {
            Some(pf) => {
                n_file += 1;
                if argmax(&pr) == argmax(pf) {
                    same_file += 1;
                }
                let d = pr.iter().zip(pf).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
                if d > worst_file.0 {
                    worst_file = (d, id.clone());
                }
                (argmax(pf) as i64, d)
            }
            None => (-1, f64::NAN),
        };
        let js = |p: &[f64]| p.iter().map(|v| format!("{v:.7}")).collect::<Vec<_>>().join(",");
        writeln!(
            out,
            "{id}\t{sr}\t{frames}\t{}\t{}\t{}\t{kf}\t{dp:.3e}\t{dfile:.3e}\t{}\t{}\t{}",
            f[1],
            argmax(&pr),
            argmax(&pp),
            js(&pr),
            js(&pp),
            pf.as_deref().map(js).unwrap_or_default()
        )
        .unwrap();
        out.flush().unwrap();
    }
    drop(to_py);
    let _ = child.wait();
    println!(
        "same PCM: {n} files, same key on {same_pcm}, largest probability difference {:.3e} ({})",
        worst_pcm.0, worst_pcm.1
    );
    println!(
        "{} decode vs the released decode (torchaudio.load):",
        if std::env::var("PREPDECK_KEYNN_DECODE").map(|v| v == "analysis").unwrap_or(false) {
            "analysis"
        } else {
            "Enhanced"
        }
    );
    println!(
        "   {n_file} files, same key on {same_file}, largest probability difference {:.3e} ({})",
        worst_file.0, worst_file.1
    );
    println!("   MP3s: {n_aligned} from the analysis decode moved onto the reference timeline, {n_redecoded} decoded again");
    assert!(!list.is_empty(), "empty equality corpus");
    assert_eq!(n, list.len(), "the reference did not analyse every PCM input");
    assert_eq!(n_file, n, "the reference did not decode every audio file");
    assert_eq!(same_pcm, n, "the key differs on {} files with identical PCM", n - same_pcm);
    assert_eq!(same_file, n, "the key differs on {} files with independent decodes", n - same_file);
}

// ------------------------------------------------------------------------------------------
// The app's own analysis path, speed, throughput and stability (ignored; need the checkpoint in
// the models folder of PREPDECK_DATA).
// ------------------------------------------------------------------------------------------

use crate::analysis::process_usage as usage;

fn workers() -> usize {
    std::env::var("PREPDECK_KEYNN_WORKERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(4)
}

fn enhanced_settings() -> crate::analysis::AnalysisSettings {
    crate::analysis::AnalysisSettings {
        key_nn: true,
        vocal: false,
        ..Default::default()
    }
}

/// The app's analysis (`analysis::analyze_file`, Enhanced on) over PREPDECK_KEYNN_LIST:
/// writes id, rekordbox-compatible key, Enhanced key, confidence (keys as Camelot codes) to
/// PREPDECK_KEYNN_OUT, PREPDECK_KEYNN_WORKERS at a time (default 4).
#[test]
#[ignore]
fn key_nn_analyse_list() {
    assert!(model_ready(), "no {} in {}", MODEL.file, crate::stems::models_dir().display());
    let list = read_list();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows = std::sync::Mutex::new(vec![]);
    let s = enhanced_settings();
    std::thread::scope(|sc| {
        for _ in 0..workers() {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((id, path)) = list.get(i) else { break };
                let t = std::time::Instant::now();
                match crate::analysis::analyze_file(path, &s) {
                    Ok(r) => {
                        let (k, c) = r.key_nn.map(|n| (crate::model::key_alnum(n.key), n.conf)).unwrap_or_default();
                        rows.lock().unwrap().push((
                            i,
                            format!("{id}\t{}\t{k}\t{c:.4}\t{:.2}", crate::model::key_alnum(r.key), t.elapsed().as_secs_f64()),
                        ));
                    }
                    Err(e) => rows
                        .lock()
                        .unwrap()
                        .push((i, format!("{id}\t\t\t\t{:.2}\terror: {e}", t.elapsed().as_secs_f64()))),
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort();
    let mut text = String::from("id\trb_key\tnn_key\tnn_conf\tsecs\n");
    for (_, r) in &rows {
        text.push_str(r);
        text.push('\n');
    }
    std::fs::write(std::env::var("PREPDECK_KEYNN_OUT").expect("PREPDECK_KEYNN_OUT"), text).unwrap();
    let missing = rows
        .iter()
        .filter(|(_, r)| r.split('\t').nth(2).map(|k| k.is_empty()).unwrap_or(true))
        .count();
    println!("analysed {} files, {} without an Enhanced key", rows.len(), missing);
}

/// Cost of the added step (`key_nn::detect_with_pitch` after the analysis decode), one track at a
/// time over PREPDECK_KEYNN_LIST: wall and process CPU time, split into the MP3 re-decode, the
/// front end and the network; and the rekordbox-compatible analysis of the same decode for
/// scale. Peak memory: the largest growth of the peak resident size during the step.
#[test]
#[ignore]
fn key_nn_speed() {
    let net = net().expect("model in the models folder");
    let list = read_list();
    let (mut n, mut wall, mut cpu, mut t_dec, mut t_front, mut t_net, mut t_rb, mut cpu_rb, mut audio_s) =
        (0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut worst = (0.0f64, String::new());
    let mut grow = 0i64;
    for (id, path) in &list {
        let d = crate::audio::decode_file(path).expect("speed test could not decode input");
        // The rekordbox-compatible analysis as the app runs it (no vocal detection).
        let (c0, _) = usage();
        let w0 = std::time::Instant::now();
        let _ = crate::analysis::analyze_decoded(
            &d,
            &crate::analysis::AnalysisSettings {
                vocal: false,
                ..Default::default()
            },
        );
        t_rb += w0.elapsed().as_secs_f64();
        cpu_rb += usage().0 - c0;
        let (c0, m0) = usage();
        let w0 = std::time::Instant::now();
        let mono = enhanced_mono(path, &d);
        let w1 = std::time::Instant::now();
        let spec = steps::spectrum(net, &mono, false);
        drop(mono);
        let w2 = std::time::Instant::now();
        let k = spec.and_then(|(s, f)| steps::likelihoods(net, &s, f)).map(|p| pick(&p));
        let w3 = std::time::Instant::now();
        let (c1, m1) = usage();
        assert!(k.is_some(), "{id}: no key");
        n += 1;
        let w = (w3 - w0).as_secs_f64();
        wall += w;
        cpu += c1 - c0;
        t_dec += (w1 - w0).as_secs_f64();
        t_front += (w2 - w1).as_secs_f64();
        t_net += (w3 - w2).as_secs_f64();
        audio_s += d.duration();
        grow = grow.max(m1 - m0);
        if w > worst.0 {
            worst = (w, format!("{id}, {:.0} s of audio", d.duration()));
        }
    }
    let nf = n as f64;
    println!("{n} tracks, {:.0} s of audio on average", audio_s / nf);
    println!(
        "Enhanced step per track: wall {:.3} s (MP3 timeline / mono {:.3}, spectrogram {:.3}, network {:.3}), CPU {:.3} s; slowest {:.3} s ({})",
        wall / nf,
        t_dec / nf,
        t_front / nf,
        t_net / nf,
        cpu / nf,
        worst.0,
        worst.1
    );
    println!(
        "rekordbox-compatible analysis of the same decode (no vocal): wall {:.3} s, CPU {:.3} s per track",
        t_rb / nf,
        cpu_rb / nf
    );
    println!("largest growth of the peak resident size during the step: {:.1} MB", grow as f64 / 1e6);
}

/// Throughput of the analysis queue: PREPDECK_KEYNN_WORKERS workers (default 4) analyse
/// PREPDECK_KEYNN_LIST with the app's default settings (vocal detection on), Enhanced off and
/// on, alternating (off, on, off, on).
#[test]
#[ignore]
fn key_nn_throughput() {
    assert!(model_ready());
    let list = read_list();
    let run = |nn: bool| -> f64 {
        let s = crate::analysis::AnalysisSettings {
            key_nn: nn,
            ..Default::default()
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let t = std::time::Instant::now();
        std::thread::scope(|sc| {
            for _ in 0..workers() {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((_, p)) = list.get(i) else { break };
                    let r = crate::analysis::analyze_file(p, &s).expect("analysis failed");
                    assert_eq!(r.key_nn.is_some(), nn, "unexpected state on track {i}");
                });
            }
        });
        t.elapsed().as_secs_f64()
    };
    let mut off = vec![];
    let mut on = vec![];
    for _ in 0..2 {
        off.push(run(false));
        on.push(run(true));
    }
    println!(
        "{} files, {} workers: Enhanced off {:.1} s / {:.1} s, on {:.1} s / {:.1} s; on/off = {:.3}",
        list.len(),
        workers(),
        off[0],
        off[1],
        on[0],
        on[1],
        (on[0] + on[1]) / (off[0] + off[1])
    );
}

/// Stability over PREPDECK_KEYNN_LIST: the Enhanced key of the whole track against the same
/// audio started 10 ms, 117 ms later or 200 ms earlier (silence in front), and against
/// excerpts (the first, middle and last two minutes, each half); and, on the same tracks, the
/// rekordbox-compatible detector with its beat grid shifted by 10 ms, 117 ms and -200 ms.
#[test]
#[ignore]
fn key_nn_stability() {
    let net = net().expect("model");
    let list = read_list();
    let names = [
        "shift +10 ms",
        "shift +117 ms",
        "shift -200 ms",
        "first 2 min",
        "middle 2 min",
        "last 2 min",
        "first half",
        "second half",
    ];
    let rb_names = ["rb grid +10 ms", "rb grid +117 ms", "rb grid -200 ms"];
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows = std::sync::Mutex::new(vec![]);
    std::thread::scope(|sc| {
        for _ in 0..workers() {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((id, path)) = list.get(i) else { break };
                let Ok(d) = crate::audio::decode_file(path) else { continue };
                let mono = enhanced_mono(path, &d);
                let key = |x: &[f32]| -> i32 {
                    steps::spectrum(net, x, false)
                        .and_then(|(s, f)| steps::likelihoods(net, &s, f))
                        .map(|p| pick(&p).key)
                        .unwrap_or(-1)
                };
                let base = key(&mono);
                let sr = front::SR as usize;
                let n = mono.len();
                let two = 120 * sr;
                let mut pre = vec![0f32; sr / 5];
                pre.extend_from_slice(&mono);
                let mid = n.saturating_sub(two) / 2;
                let vars: Vec<i32> = vec![
                    key(&mono[441.min(n)..]),
                    key(&mono[(117 * sr / 1000).min(n)..]),
                    key(&pre),
                    key(&mono[..two.min(n)]),
                    key(&mono[mid..(mid + two).min(n)]),
                    key(&mono[n.saturating_sub(two)..]),
                    key(&mono[..n / 2]),
                    key(&mono[n / 2..]),
                ];
                drop(mono);
                // The rekordbox-compatible detector, its grid shifted (as checks/key-detector-trace.md).
                let m = d.mono();
                let (bpm, grid) = crate::analysis::tempo_and_grid_for(&d, &m, &crate::analysis::AnalysisSettings::default());
                let rb0 = crate::key::detect_key_stereo(&d.samples, d.sr, bpm, grid.as_ref());
                let rbv: Vec<i32> = [0.010, 0.117, -0.200]
                    .iter()
                    .map(|s| crate::key::detect_key_stereo(&d.samples, d.sr, bpm, grid.as_ref().map(|g| crate::analysis::shift_grid(g, *s)).as_ref()))
                    .collect();
                rows.lock().unwrap().push((id.clone(), base, vars, rb0, rbv, d.duration()));
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    assert_eq!(rows.len(), list.len(), "not all stability inputs were measured");
    println!("{} tracks", rows.len());
    for (k, name) in names.iter().enumerate() {
        let eligible: Vec<_> = rows.iter().filter(|r| k < 3 || r.5 > 240.0).collect();
        let same = eligible.iter().filter(|r| r.2[k] == r.1).count();
        println!("Enhanced, {name}: same key on {same} of {}", eligible.len());
    }
    for (k, name) in rb_names.iter().enumerate() {
        let same = rows.iter().filter(|r| r.4[k] == r.3).count();
        println!("rekordbox-compatible, {name}: same key on {same} of {}", rows.len());
    }
    if let Ok(out) = std::env::var("PREPDECK_KEYNN_OUT") {
        let mut t = String::from("id\tduration\tnn\tnn_variants\trb\trb_variants\n");
        for r in &rows {
            t.push_str(&format!("{}\t{:.1}\t{}\t{:?}\t{}\t{:?}\n", r.0, r.5, r.1, r.2, r.3, r.4));
        }
        std::fs::write(out, t).unwrap();
    }
}

/// Where the analysis decode of an MP3 starts against the released decoder's timeline
/// (`decode_like_reference`): the lag between the two over PREPDECK_KEYNN_LIST, with the
/// file's rekordbox lead frames, Info/LAME tags and LAME encoder delay.
#[test]
#[ignore]
fn key_nn_mp3_offsets() {
    for (id, path) in read_list() {
        if !path.to_ascii_lowercase().ends_with(".mp3") {
            continue;
        }
        let (Ok(d), Some((r, ch, _))) = (crate::audio::decode_file(&path), decode_like_reference(&path)) else {
            continue;
        };
        let a = d.mono();
        let b = front::mono_44k(&r, ch, d.sr);
        let mid = b.len() / 2;
        let w = 4096;
        let mut best = (f32::MAX, 0i64);
        for off in -6000i64..6000 {
            let s = mid as i64 + off;
            if s < 0 || s as usize + w > a.len() {
                continue;
            }
            let e = (0..w).map(|i| (a[s as usize + i] - b[mid + i]).abs()).fold(0f32, f32::max);
            if e < best.0 {
                best = (e, off);
            }
        }
        let head = std::fs::read(&path).map(|v| v[..v.len().min(200_000)].to_vec()).unwrap_or_default();
        let find = |p: &[u8]| head.windows(p.len()).position(|x| x == p);
        let lame = find(b"LAME").and_then(|i| head.get(i + 21..i + 24).map(|b| ((b[0] as u32) << 4) | (b[1] as u32 >> 4)));
        println!(
            "{id}\toffset {}\tmaxerr {:.2e}\tlead {}\tclass {:?}\tinfo {}\txing {}\tlame_delay {:?}\tlen app {} ref {}",
            best.1,
            best.0,
            crate::analysis::mp3_timebase::lead_frames(&path),
            crate::audio::mp3_timing_class(&path),
            find(b"Info").is_some(),
            find(b"Xing").is_some(),
            lame,
            a.len(),
            b.len()
        );
    }
}

#[test]
fn a_bad_download_leaves_the_previous_model_intact() {
    use std::sync::atomic::AtomicBool;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join(MODEL.file);
    std::fs::write(&dest, b"previous").unwrap();
    for (size, cancelled) in [(10, false), (MODEL.size, false), (MODEL.size + 1, false), (MODEL.size, true)] {
        let cancel = AtomicBool::new(cancelled);
        let bytes = std::io::repeat(0).take(size);
        let res = install_checkpoint(&dest, bytes, &mut |n, total| assert!(n <= total), &cancel);
        assert!(res.is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), b"previous");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
    std::fs::write(&dest, vec![0; MODEL.size as usize]).unwrap();
    assert!(!verified(&dest), "size alone must not pass verification");
}

#[test]
#[ignore]
fn pinned_checkpoint_installs_from_a_local_copy() {
    let source = std::env::var("PREPDECK_KEYNN_MODEL").expect("local copy of the published checkpoint");
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join(MODEL.file);
    let mut bytes = 0;
    install_checkpoint(
        &dest,
        std::fs::File::open(source).unwrap(),
        &mut |n, _| bytes = n,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(bytes, MODEL.size);
    assert!(verified(&dest));
    Ensemble::load(&dest).expect("fresh checkpoint loads");
}
