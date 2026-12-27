//! Enhanced (beta) key analysis: recordbox's own option, not part of rekordbox.
//!
//! A small convolutional network (Korzeniowski & Widmer 2018, "Genre-agnostic key
//! classification with convolutional neural networks": nine convolutions, no dense layer,
//! global average) reads the constant-Q spectrogram of the whole track and
//! gives a probability for each of the 24 keys. The weights are MusicalKeyCNN's released
//! checkpoint (A. Sommer, MIT licence), downloaded on first use into the models folder and
//! checked against its SHA-256; no weights are kept in the app. On 599 human-labelled dance
//! tracks (GiantSteps Key) it found 67.1 % of keys exactly against 60.1 % for the
//! rekordbox-compatible detector (checks/key-benchmark-2026-11-28).
//!
//! rekordbox's own detector (`key.rs`) stays the default; with Enhanced on both run and both
//! keys are kept (`key_nn_app.rs`), so switching back needs no new analysis.
//!
//! The network runs in the C library (c/src/key.h, `c_key.rs`), from the samples to the answer. Here are the
//! download of the checkpoint, and the samples as the network should see them.

use anyhow::{bail, Context, Result};
use std::borrow::Cow;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::c_key::Detector;

/// One downloadable key model.
pub struct KeyModel {
    pub id: &'static str,
    pub name: &'static str,
    /// File name in the models folder.
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
    pub licence: &'static str,
    pub source: &'static str,
}

/// MusicalKeyCNN `checkpoints/keynet.pt` at commit 61d8fc1 (2025-06-17 checkpoint), pinned on
/// 2026-11-28.
pub const MODEL: KeyModel = KeyModel {
    id: "musicalkeycnn",
    name: "MusicalKeyCNN",
    file: "musicalkeycnn-keynet-fc92072f.pt",
    url: "https://raw.githubusercontent.com/a1ex90/MusicalKeyCNN/61d8fc170f262410f66a12057adffc5aceea0b2c/checkpoints/keynet.pt",
    sha256: "fc92072f1b9b19552ce3b74a9c8ce0cecb97633a12ae524ac0d93c05800e354e",
    size: 1_874_533,
    licence: "MIT",
    source: "github.com/a1ex90/MusicalKeyCNN (A. Sommer; a reimplementation of Korzeniowski & Widmer 2018)",
};

pub fn model_path() -> PathBuf {
    crate::stems::models_dir().join(MODEL.file)
}

// The app only uses the pinned, verified checkpoint. Check the existing
// file too, since a partial or corrupt copy can have the expected size.
// Cache the parsed network, never a failed attempt or an unverified path.
static NETWORK: OnceLock<Detector> = OnceLock::new();

pub fn model_ready() -> bool {
    NETWORK.get().is_some() || verified(&model_path())
}

fn verified(path: &Path) -> bool {
    if !path.metadata().is_ok_and(|m| m.is_file() && m.len() == MODEL.size) {
        return false;
    }
    sha_hex(path).is_ok_and(|sha| sha == MODEL.sha256)
}

fn sha_hex(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// Download the model into the models folder (to a temporary name, checked against its
/// SHA-256, then renamed into place), as the stem models are fetched.
pub fn download(progress: &mut dyn FnMut(u64, u64), cancel: &std::sync::atomic::AtomicBool) -> Result<()> {
    let dest = model_path();
    if model_ready() {
        return Ok(());
    }
    let resp = ureq::get(MODEL.url)
        .timeout(std::time::Duration::from_secs(60))
        .call()
        .with_context(|| format!("downloading {}", MODEL.name))?;
    install_checkpoint(&dest, resp.into_reader(), progress, cancel)
}

fn install_checkpoint(dest: &Path, mut reader: impl Read, progress: &mut dyn FnMut(u64, u64), cancel: &std::sync::atomic::AtomicBool) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().context("missing models folder")?)?;
    let mut buf = vec![0u8; 1 << 16];
    let mut done = 0u64;
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            bail!("download stopped");
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > MODEL.size {
            bail!("{} is larger than expected", MODEL.file);
        }
        tmp.write_all(&buf[..n])?;
        progress(done, MODEL.size);
    }
    tmp.as_file().sync_all()?;
    if done != MODEL.size || !verified(tmp.path()) {
        bail!("{} did not match its published checksum", MODEL.file);
    }
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        bail!("download stopped");
    }
    tmp.persist(dest)?;
    Ok(())
}

/// The downloaded network, loaded once (None when it is missing or unusable).
pub fn net() -> Option<&'static Detector> {
    if let Some(n) = NETWORK.get() {
        return Some(n);
    }
    static LOADING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOADING.lock().ok()?;
    if NETWORK.get().is_none() {
        let path = model_path();
        if !verified(&path) {
            return None;
        }
        match std::fs::read(&path).map_err(Into::into).and_then(|b| Detector::new(&b)) {
            Ok(n) => {
                let _ = NETWORK.set(n);
            }
            Err(e) => eprintln!("enhanced key analysis could not load {} ({e})", MODEL.file),
        }
    }
    NETWORK.get()
}

// ------------------------------------------------------------------------------------------
// Analysis
// ------------------------------------------------------------------------------------------

/// The network's answer for one track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NnKey {
    /// Camelot-ordered key index (`model::KEY_CLASSIC`): the network's class order is the same.
    pub key: i32,
    /// Probability of that key (softmax of the mean logits).
    pub conf: f32,
    /// Optional second opinion from 12 transpositions. Preserve the original
    /// estimate too, so changing the preference is reversible without a scan.
    pub pitch: Option<(i32, f32)>,
}

fn is_mp3(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".mp3")
}

/// An MP3 decoded the way the released code reads it (torchaudio.load, i.e. FFmpeg): the
/// encoder and decoder delay trimmed from the LAME tag, the Info frame not played (symphonia
/// with gapless decoding; it clamps samples to +-1, FFmpeg does not). The analysis decode
/// follows rekordbox instead (its mpg123: 16-bit, an Info frame of silence and the decoder
/// delay kept, 1,681 samples later on the benchmark's files), and that offset alone moved the
/// network's probabilities by up to 0.22.
/// Returns the mono samples (the channels' mean), the channel count of what is returned (1)
/// and the rate.
#[cfg(test)]
pub fn decode_like_reference(path: &str) -> Option<(Vec<f32>, usize, u32)> {
    decode_reference(path, None).map(|(m, sr, _)| (m, 1, sr))
}

/// Read the reference MP3 timeline, stopping after `limit` frames if given. Also returns the
/// length the container declares for the trimmed audio, when it does.
fn decode_reference(path: &str, limit: Option<usize>) -> Option<(Vec<f32>, u32, Option<u64>)> {
    use symphonia::core::{
        audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
    };
    let file = std::fs::File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .ok()?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)?
        .clone();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .ok()?;
    let (mut out, mut ch, mut sr) = (Vec::<f32>::new(), 0usize, track.codec_params.sample_rate.unwrap_or(0));
    let declared = track.codec_params.n_frames;
    let mut sbuf: Option<SampleBuffer<f32>> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(_)) | Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(_) => return None,
        };
        if packet.track_id() != track.id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(_) => return None,
        };
        let spec = *decoded.spec();
        sr = spec.rate;
        ch = spec.channels.count();
        if sbuf.as_ref().map(|b| b.capacity() < decoded.capacity() * ch).unwrap_or(true) {
            sbuf = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
        }
        let b = sbuf.as_mut().unwrap();
        b.copy_interleaved_ref(decoded);
        // Mono at once (the channels' mean, as torch's mean(dim=0)): a third of the memory.
        match ch {
            1 => out.extend_from_slice(b.samples()),
            2 => out.extend(b.samples().chunks_exact(2).map(|c| (c[0] + c[1]) / 2.0)),
            _ => out.extend(b.samples().chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32)),
        }
        if limit.map(|l| out.len() >= l).unwrap_or(false) {
            break;
        }
    }
    (ch > 0 && !out.is_empty()).then_some((out, sr, declared))
}

/// The analysis decode of an MP3 moved onto the released decoder's timeline, without decoding
/// the whole file again: the first 12 s are decoded the reference way, the exact lag between
/// the two decodes is found on a stretch of music (all 1,024 samples within 1e-3, and checked
/// again 4 s later), and the analysis samples are shifted by it and cut to the reference
/// length. None when no single lag fits (then the whole file is decoded again).
fn aligned_mono(path: &str, dec: &crate::audio::Decoded) -> Option<Vec<f32>> {
    let (head, sr, declared) = decode_reference(path, Some(12 * dec.sr.max(1) as usize))?;
    if sr != dec.sr || head.len() < 6 * sr as usize {
        return None;
    }
    let a = dec.mono();
    const W: usize = 1024;
    const MAX_LAG: isize = 8192;
    const TOL: f32 = 1e-3;
    // A stretch of music: not silent, no sample near full scale (both decoders clamp there).
    let good = |p: usize| -> bool {
        let w = &head[p..p + W];
        let peak = w.iter().fold(0f32, |m, v| m.max(v.abs()));
        let energy = w.iter().map(|v| v * v).sum::<f32>() / W as f32;
        peak < 0.95 && energy > 1e-6
    };
    let fits = |p: usize, lag: isize| -> bool {
        let s = p as isize + lag;
        if s < 0 || s as usize + W > a.len() {
            return false;
        }
        let s = s as usize;
        (0..W).all(|i| (a[s + i] - head[p + i]).abs() <= TOL)
    };
    let p = (sr as usize / 2..head.len() - 5 * sr as usize).step_by(W).find(|&p| good(p))?;
    let lags: Vec<isize> = (-MAX_LAG..=MAX_LAG).filter(|&lag| fits(p, lag)).collect();
    let [lag] = lags[..] else { return None };
    let p2 = (p + 4 * sr as usize..head.len() - W).step_by(W).find(|&q| good(q))?;
    if !fits(p2, lag) {
        return None;
    }
    let len = match declared {
        Some(n) if n > 0 => n as usize,
        _ => (a.len() as isize - lag).max(0) as usize,
    };
    let mut out = vec![0f32; len];
    for (i, o) in out.iter_mut().enumerate() {
        let j = i as isize + lag;
        if j >= 0 && (j as usize) < a.len() {
            *o = a[j as usize];
        }
    }
    Some(out)
}

/// The samples as the network should see the file at `path` (its analysis decode `dec`), interleaved, with their
/// channels and rate: for an MP3 on the released decoder's timeline (`aligned_mono`, else decoded again),
/// otherwise the analysis decode itself.
fn enhanced_samples<'a>(path: &str, dec: &'a crate::audio::Decoded) -> (Cow<'a, [f32]>, u32, u32) {
    if is_mp3(path) {
        if let Some(m) = aligned_mono(path, dec) {
            return (m.into(), 1, dec.sr);
        }
        if let Some((m, sr, _)) = decode_reference(path, None) {
            return (m.into(), 1, sr);
        }
    }
    ((&dec.samples[..]).into(), 2, dec.sr)
}

/// The Enhanced key for a file; with `check` also the one from 12 transpositions. Audio under 1.8 seconds
/// leaves fewer than eight frames after trimming, so the compatible estimate stands.
pub fn detect_with_pitch(path: &str, dec: &crate::audio::Decoded, check: bool) -> Option<NnKey> {
    let n = net()?;
    let (samples, channels, rate) = enhanced_samples(path, dec);
    n.detect(&samples, channels, rate, check)
}

#[cfg(test)]
#[path = "key_nn_tests.rs"]
mod tests;
