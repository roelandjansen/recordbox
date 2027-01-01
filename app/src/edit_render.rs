//! "Render audio files" (spec: checks/re-7.2.19/edit-mode.md section 5): the whole score is
//! played offline through the same `Voice` that plays it live (loop off, from beat 0) and
//! written as WAV, AIFF, FLAC or M4A. The first three are written by the C library
//! (`c/src/sound_file.h`; FLAC without loss, checked against the decoder in the
//! tests); M4A by ffmpeg, when it is installed, since there is no AAC encoder
//! in Rust in the tree. All files are 16-bit stereo (rekordbox's bit depth was not traced).

use crate::wake::Again as _;
use crate::audio::Decoded;
use crate::c_sound_file::{bytes, Format};
use crate::edit_audio::Voice;
use crate::edit_model::{ScoreSet, RENDER_MAX_MS};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// rekordbox's format numbers and the order of its File Format list.
pub const FORMATS: [(&str, &str); 4] = [(".FLAC", "flac"), (".WAV", "wav"), (".AIFF", "aiff"), (".M4A", "m4a")];
pub const RATES: [u32; 2] = [48000, 44100];
pub const AAC_RATES: [u32; 3] = [128_000, 192_000, 256_000];

pub const MSG_TOO_LONG: &str = "The maximum length of tracks that can be rendered is 180 minutes.";
pub const MSG_NO_SPACE: &str = "Rendering will stop. There is not enough storage space.";
pub const MSG_NO_DEST: &str = "Rendering will stop. The save destination cannot be found.";

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// 0 .flac, 1 .wav, 2 .aiff, 3 .m4a
    pub format: u8,
    /// WAV / AIFF sample rate.
    pub rate: u32,
    pub aac_bps: u32,
    /// 0 (fastest, largest) ..= 8 (smallest).
    pub flac_level: u8,
}

impl Options {
    /// The sample rate the file gets: the chosen one for WAV and AIFF, the source file's for
    /// FLAC and M4A.
    pub fn out_rate(&self, source: u32) -> u32 {
        if matches!(self.format, 1 | 2) {
            self.rate
        } else {
            source
        }
    }
    pub fn extension(&self) -> &'static str {
        FORMATS[(self.format as usize).min(3)].1
    }
}

/// Play the whole score into memory at `rate` (interleaved stereo). None when cancelled.
pub fn bounce(audio: Arc<Decoded>, score: Arc<ScoreSet>, rate: u32, progress: &AtomicU32, cancel: &AtomicBool) -> Option<Vec<f32>> {
    let len = score.len();
    let want = (score.len_ms() * 0.001 * rate as f64).round() as usize;
    let mut v = Voice::new();
    v.keep_pitch = score.song_grid.is_dynamic();
    v.audio = Some(audio);
    v.score = Some(score);
    v.instant = true;
    v.playing = true;
    let mut out: Vec<f32> = Vec::with_capacity(want * 2 + 8192);
    let mut buf = vec![0.0f32; 8192];
    while v.playing && out.len() < (want + rate as usize) * 2 {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        buf.iter_mut().for_each(|x| *x = 0.0);
        v.render(&mut buf, 2, rate, 1.0);
        out.extend_from_slice(&buf);
        progress.store(((v.pos / len.max(1e-9)).clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
    }
    out.truncate(want * 2);
    Some(out)
}

pub fn to_i16(x: &[f32]) -> Vec<i16> {
    x.iter().map(|v| (v * 32767.0).round().clamp(-32768.0, 32767.0) as i16).collect()
}

pub fn wav_bytes(pcm: &[i16], rate: u32) -> Vec<u8> {
    wav_bytes_n(&widen(pcm), 2, 16, rate)
}

/// 16-bit samples as the integer samples the encoders below take.
pub fn widen(pcm: &[i16]) -> Vec<i32> {
    pcm.iter().map(|s| *s as i32).collect()
}

/// Interleaved integer samples of `ch` channels at `bits` (16 or 24) as a PCM WAV file.
pub fn wav_bytes_n(pcm: &[i32], ch: u16, bits: u16, rate: u32) -> Vec<u8> {
    bytes(Format::Wav, pcm, ch, bits, rate)
}

pub fn aiff_bytes(pcm: &[i16], rate: u32) -> Vec<u8> {
    aiff_bytes_n(&widen(pcm), 2, 16, rate)
}

/// Interleaved integer samples of `ch` channels at `bits` (16 or 24) as an AIFF file.
pub fn aiff_bytes_n(pcm: &[i32], ch: u16, bits: u16, rate: u32) -> Vec<u8> {
    bytes(Format::Aiff, pcm, ch, bits, rate)
}

/// 16-bit stereo FLAC. `level` 0..=8 sets how hard the encoder looks for the smallest form
/// of each block (predictor order, mid/side, Rice partitions); every level is lossless.
pub fn flac_bytes(pcm: &[i16], rate: u32, level: u8) -> Vec<u8> {
    flac_bytes_n(&widen(pcm), 2, 16, rate, level)
}

/// FLAC of interleaved integer samples: `ch` 1 or 2 channels, `bits` 16 or 24.
pub fn flac_bytes_n(pcm: &[i32], ch: u16, bits: u16, rate: u32, level: u8) -> Vec<u8> {
    bytes(Format::Flac(level), pcm, ch, bits, rate)
}

// ---------------------------------------------------------------------------- files

fn io_message(e: &std::io::Error) -> String {
    // ENOSPC = 28.
    if e.raw_os_error() == Some(28) {
        MSG_NO_SPACE.into()
    } else if e.kind() == std::io::ErrorKind::NotFound {
        MSG_NO_DEST.into()
    } else {
        format!("Rendering will stop. {e}")
    }
}

/// (A file that was there stays when this fails.)
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    crate::c_xml::save_file(path, bytes).map_err(|e| io_message(&e))
}

/// Whether the program that writes AAC is installed.
pub fn aac_encoder() -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("ffmpeg").is_file()))
}

/// AAC in an .m4a file with ffmpeg's encoder.
fn write_m4a(path: &Path, pcm: &[i16], rate: u32, bps: u32) -> Result<(), String> {
    write_m4a_n(path, &widen(pcm), 2, 16, rate, bps)
}

fn write_m4a_n(path: &Path, pcm: &[i32], ch: u16, bits: u16, rate: u32, bps: u32) -> Result<(), String> {
    if !aac_encoder() {
        return Err("M4A cannot be written here: ffmpeg was not found (package ffmpeg).".into());
    }
    let tmp = path.with_extension(format!("render{}.wav", std::process::id()));
    write_file(&tmp, &wav_bytes_n(pcm, ch, bits, rate))?;
    // (`file:` keeps names with a colon or a leading dash from being read as something else.)
    let named = |p: &Path| {
        let mut s = std::ffi::OsString::from("file:");
        s.push(p);
        s
    };
    let run = std::process::Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(named(&tmp))
        .args(["-map_metadata", "-1", "-c:a", "aac", "-b:a", &bps.to_string(), "-f", "ipod"])
        .arg(named(path))
        .output();
    let _ = std::fs::remove_file(&tmp);
    match run {
        Ok(o) if o.status.success() && path.is_file() => Ok(()),
        Ok(o) => {
            let _ = std::fs::remove_file(path);
            Err(format!("Rendering will stop. The AAC encoder failed: {}", String::from_utf8_lossy(&o.stderr).trim()))
        }
        Err(e) => Err(format!("Rendering will stop. The AAC encoder could not be started: {e}")),
    }
}

pub fn write(path: &Path, pcm: &[i16], rate: u32, opt: &Options) -> Result<(), String> {
    match path.parent() {
        Some(d) if d.is_dir() => {}
        _ => return Err(MSG_NO_DEST.into()),
    }
    match opt.format {
        0 => write_file(path, &flac_bytes(pcm, rate, opt.flac_level)),
        2 => write_file(path, &aiff_bytes(pcm, rate)),
        3 => write_m4a(path, pcm, rate, opt.aac_bps),
        _ => write_file(path, &wav_bytes(pcm, rate)),
    }
}

// ---------------------------------------------------------------------------- MP3

/// MP3 bitrate: constant (kbps) or VBR quality (LAME's -V 0..=9, 0 best).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mp3Rate {
    Cbr(u32),
    Vbr(u8),
}

/// The MP3 bitrates LAME can write for MPEG-1 (32 / 44.1 / 48 kHz).
pub const MP3_RATES: [u32; 14] = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];

/// MP3 with LAME (high quality, `-q 2`), joint stereo or mono, with the LAME / Info tag in the
/// first frame so players know the length and the encoder's delay and padding. The input
/// must be at a rate MP3 has (32, 44.1, 48 kHz or the MPEG-2 / 2.5 halves).
pub fn mp3_bytes(pcm: &[i16], ch: u16, rate: u32, r: Mp3Rate) -> Result<Vec<u8>, String> {
    use mp3lame_encoder::{Bitrate, Builder, FlushGap, InterleavedPcm, Mode, MonoPcm, Quality, VbrMode};
    let err = |e: &dyn std::fmt::Debug| format!("The MP3 encoder failed: {e:?}");
    let mut b = Builder::new().ok_or_else(|| "The MP3 encoder could not be started.".to_string())?;
    b.set_num_channels(ch as u8).map_err(|e| err(&e))?;
    b.set_sample_rate(rate).map_err(|e| err(&e))?;
    b.set_output_sample_rate(std::num::NonZeroU32::new(rate)).map_err(|e| err(&e))?;
    b.set_mode(if ch == 1 { Mode::Mono } else { Mode::JointStereo }).map_err(|e| err(&e))?;
    b.set_quality(Quality::NearBest).map_err(|e| err(&e))?;
    match r {
        Mp3Rate::Cbr(k) => {
            let k = MP3_RATES.iter().copied().filter(|v| *v <= k.max(32)).last().unwrap_or(128);
            let br = match k {
                32 => Bitrate::Kbps32,
                40 => Bitrate::Kbps40,
                48 | 56 => Bitrate::Kbps48,
                64 => Bitrate::Kbps64,
                80 => Bitrate::Kbps80,
                96 => Bitrate::Kbps96,
                112 => Bitrate::Kbps112,
                128 => Bitrate::Kbps128,
                160 => Bitrate::Kbps160,
                192 => Bitrate::Kbps192,
                224 => Bitrate::Kbps224,
                256 => Bitrate::Kbps256,
                _ => Bitrate::Kbps320,
            };
            b.set_vbr_mode(VbrMode::Off).map_err(|e| err(&e))?;
            b.set_brate(br).map_err(|e| err(&e))?;
        }
        Mp3Rate::Vbr(q) => {
            let q = match q.min(9) {
                0 => Quality::Best,
                1 => Quality::SecondBest,
                2 => Quality::NearBest,
                3 => Quality::VeryNice,
                4 => Quality::Nice,
                5 => Quality::Good,
                6 => Quality::Decent,
                7 => Quality::Ok,
                8 => Quality::SecondWorst,
                _ => Quality::Worst,
            };
            b.set_vbr_mode(VbrMode::Mtrh).map_err(|e| err(&e))?;
            b.set_vbr_quality(q).map_err(|e| err(&e))?;
        }
    }
    b.set_to_write_vbr_tag(true).map_err(|e| err(&e))?;
    let mut enc = b.build().map_err(|e| err(&e))?;
    let frames = pcm.len() / ch.max(1) as usize;
    let mut out: Vec<u8> = Vec::with_capacity(frames / 2 + 16384);
    let chunk = 1152 * 64;
    let mut at = 0;
    while at < frames {
        let n = chunk.min(frames - at);
        let part = &pcm[at * ch as usize..(at + n) * ch as usize];
        out.reserve(n * 5 / 4 + 7200);
        if ch == 1 {
            enc.encode_to_vec(MonoPcm(part), &mut out).map_err(|e| err(&e))?;
        } else {
            enc.encode_to_vec(InterleavedPcm(part), &mut out).map_err(|e| err(&e))?;
        }
        at += n;
    }
    out.reserve(7200);
    enc.flush_to_vec::<FlushGap>(&mut out).map_err(|e| err(&e))?;
    // The Info frame LAME left blank at the start, now with the length, delay and padding.
    let mut tag = Vec::with_capacity(enc.lame_tag_size().max(1));
    if enc.lame_tag_encode_to_vec(&mut tag).is_some() && tag.len() <= out.len() {
        out[..tag.len()].copy_from_slice(&tag);
    }
    Ok(out)
}

/// How a file is written: format (0 FLAC, 1 WAV, 2 AIFF, 3 M4A, 4 MP3), bit depth of the
/// lossless ones (16 or 24), FLAC level, AAC bitrate (bits per second) and MP3 bitrate.
#[derive(Clone, Debug, PartialEq)]
pub struct Encode {
    pub format: u8,
    pub bits: u16,
    pub flac_level: u8,
    pub aac_bps: u32,
    pub mp3: Mp3Rate,
}

/// Write interleaved integer samples (`ch` channels, full scale of `bits`) in `enc`'s format.
/// Lossy formats take 16-bit input (24-bit samples are rounded to it).
pub fn write_n(path: &Path, pcm: &[i32], ch: u16, rate: u32, enc: &Encode) -> Result<(), String> {
    match path.parent() {
        Some(d) if d.is_dir() => {}
        _ => return Err(MSG_NO_DEST.into()),
    }
    let bits = if enc.bits == 24 { 24 } else { 16 };
    let to16 = || -> Vec<i16> { if bits == 16 { pcm.iter().map(|s| *s as i16).collect() } else { pcm.iter().map(|s| ((*s + 128) >> 8).clamp(-32768, 32767) as i16).collect() } };
    match enc.format {
        0 => write_file(path, &flac_bytes_n(pcm, ch, bits, rate, enc.flac_level)),
        2 => write_file(path, &aiff_bytes_n(pcm, ch, bits, rate)),
        3 => write_m4a_n(path, &widen(&to16()), ch, 16, rate, enc.aac_bps),
        4 => write_file(path, &mp3_bytes(&to16(), ch, rate, enc.mp3)?),
        _ => write_file(path, &wav_bytes_n(pcm, ch, bits, rate)),
    }
}

/// A render running on its own thread.
pub struct Job {
    pub rx: crossbeam_channel::Receiver<Result<PathBuf, String>>,
    /// 0..=1000
    pub progress: Arc<AtomicU32>,
    pub cancel: Arc<AtomicBool>,
    pub path: PathBuf,
}

/// Start rendering `score` to `path`. Err at once when it cannot be rendered at all.
pub fn start(audio: Arc<Decoded>, score: Arc<ScoreSet>, path: PathBuf, opt: Options, ctx: Option<crate::context::Context>) -> Result<Job, String> {
    if score.len_ms() >= RENDER_MAX_MS {
        return Err(MSG_TOO_LONG.into());
    }
    let (tx, rx) = crossbeam_channel::bounded(1);
    let progress = Arc::new(AtomicU32::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let (p2, c2, path2) = (progress.clone(), cancel.clone(), path.clone());
    std::thread::spawn(move || {
        let rate = opt.out_rate(audio.sr);
        let r = match bounce(audio, score, rate, &p2, &c2) {
            None => Err(String::new()),
            Some(pcm) => write(&path2, &to_i16(&pcm), rate, &opt).map(|_| path2.clone()),
        };
        if c2.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&path2);
        }
        let _ = tx.send(r);
        if let Some(c) = ctx {
            c.again();
        }
    });
    Ok(Job { rx, progress, cancel, path })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit_audio::tests::{beat_tones, score, SR};

    fn pcm_of(path: &Path) -> (u32, Vec<i16>) {
        let d = crate::audio::decode_file(&path.to_string_lossy()).unwrap();
        (d.sr, d.samples.iter().map(|v| (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16).collect())
    }

    fn noise_music(frames: usize) -> Vec<i16> {
        // Two detuned tones per side plus a little noise: something a predictor can work on.
        let mut seed = 12345u32;
        (0..frames)
            .flat_map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let nz = ((seed >> 16) as i32 % 200 - 100) as f64;
                let t = i as f64 / 44100.0;
                let a = 9000.0 * (t * 220.0 * 6.283).sin() + 4000.0 * (t * 3300.0 * 6.283).sin() + nz;
                let b = 8000.0 * (t * 221.0 * 6.283).sin() + 3000.0 * (t * 5100.0 * 6.283).sin() - nz;
                [a as i16, b as i16]
            })
            .collect()
    }

    #[test]
    fn wav_aiff_and_flac_decode_to_the_samples_written() {
        let dir = std::env::temp_dir().join(format!("recordbox_render_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Not a multiple of a block, with full-scale and silent stretches.
        let mut pcm = noise_music(20000);
        pcm.extend(std::iter::repeat([32767i16, -32768]).take(300).flatten());
        pcm.extend(std::iter::repeat(0i16).take(1234));
        for (name, bytes) in [("a.wav", wav_bytes(&pcm, 44100)), ("a.aiff", aiff_bytes(&pcm, 48000))] {
            let f = dir.join(name);
            std::fs::write(&f, bytes).unwrap();
            let (sr, back) = pcm_of(&f);
            assert_eq!(sr, if name == "a.wav" { 44100 } else { 48000 });
            assert_eq!(back, pcm, "{name}");
        }
        let mut sizes = vec![];
        for level in [0u8, 2, 3, 5, 8] {
            let f = dir.join(format!("l{level}.flac"));
            let bytes = flac_bytes(&pcm, 44100, level);
            sizes.push(bytes.len());
            std::fs::write(&f, bytes).unwrap();
            let (sr, back) = pcm_of(&f);
            assert_eq!(sr, 44100);
            assert_eq!(back.len(), pcm.len(), "level {level}");
            assert!(back == pcm, "FLAC level {level} is not lossless");
        }
        // Compressed, and a higher level is never larger than the fastest.
        assert!(sizes[0] < pcm.len() * 2, "{sizes:?}");
        assert!(sizes[4] <= sizes[0] && sizes[3] <= sizes[0], "{sizes:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_render_is_the_score_played_through_at_the_chosen_rate() {
        const BEAT: usize = 22050;
        let a = beat_tones(8, &[BEAT]);
        let mut s = score(8, &[BEAT], 120.0);
        assert!(s.delete_range(2.0, 4.0));
        assert!(s.mute_range(4.0, 5.0, true));
        let s = Arc::new(s);
        let (p, c) = (AtomicU32::new(0), AtomicBool::new(false));
        let out = bounce(a.clone(), s.clone(), SR, &p, &c).unwrap();
        // 6 beats at 120 BPM = 3 s, to the frame.
        assert_eq!(out.len(), 3 * SR as usize * 2);
        assert_eq!(p.load(Ordering::Relaxed), 1000);
        // Starts on the file's first sample (no fade-in), beat 2 is song beat 4, beat 4 is
        // muted.
        assert!((out[2 * 100] - a.samples[2 * 100]).abs() < 1e-4);
        let seg = |b: usize| &out[(b * BEAT + 2000) * 2..((b + 1) * BEAT - 2000) * 2];
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!(rms(seg(2)) > 0.3 && rms(seg(4)) < 1e-6 && rms(seg(5)) > 0.3);
        // At 48 kHz the same 3 s are 144000 frames.
        let out48 = bounce(a.clone(), s.clone(), 48000, &p, &c).unwrap();
        assert_eq!(out48.len(), 3 * 48000 * 2);
        // Cancelled: nothing.
        c.store(true, Ordering::Relaxed);
        assert!(bounce(a.clone(), s.clone(), SR, &p, &c).is_none());
        // The whole job, to a WAV file.
        let dir = std::env::temp_dir().join(format!("recordbox_job_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let opt = Options { format: 1, rate: 44100, aac_bps: 192_000, flac_level: 5 };
        let job = start(a.clone(), s.clone(), dir.join("out.wav"), opt.clone(), None).unwrap();
        let path = job.rx.recv().unwrap().unwrap();
        let (sr, back) = pcm_of(&path);
        assert_eq!((sr, back.len()), (44100, 3 * 44100 * 2));
        assert_eq!(back, to_i16(&out));
        // A folder that is not there is reported with rekordbox's message.
        let job = start(a, s, dir.join("missing").join("out.wav"), opt, None).unwrap();
        assert_eq!(job.rx.recv().unwrap(), Err(MSG_NO_DEST.to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn m4a_is_written_when_ffmpeg_is_there() {
        if !aac_encoder() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("recordbox_m4a_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pcm = noise_music(44100);
        let f = dir.join("a.m4a");
        write(&f, &pcm, 44100, &Options { format: 3, rate: 44100, aac_bps: 192_000, flac_level: 5 }).unwrap();
        let d = crate::audio::decode_file(&f.to_string_lossy()).unwrap();
        assert_eq!(d.sr, 44100);
        assert!((d.duration() - 1.0).abs() < 0.1, "{}", d.duration());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "the temporary WAV is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
