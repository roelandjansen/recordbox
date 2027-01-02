//! What C reads from sound files, against symphonia, which read them before.

use crate::audio::{decode_file, decode_other};
use crate::edit_render::{aiff_bytes_n, flac_bytes_n, wav_bytes_n};

/// Waves with some noise
fn sound(frames: usize, channels: usize, bits: u16) -> Vec<i32> {
    let mut seed = 1u32;
    let top = ((1i64 << (bits - 1)) - 1) as f64;
    let mut next = |i: usize| {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let wave = ((i / channels) as f64 * 0.03 * (i % channels + 1) as f64).sin() * 0.7;
        ((wave + ((seed >> 16) % 200) as f64 * 0.001) * top) as i32
    };
    (0..frames * channels).map(&mut next).collect()
}

/// A WAV file with the parts given. `mask` makes it one of the kind that says where the channels belong.
fn wav(tag: u16, channels: u16, bits: u16, mask: Option<u32>, data: &[u8]) -> Vec<u8> {
    let frame = channels * bits / 8;
    let mut form = vec![];
    form.extend(mask.map_or(tag, |_| 0xfffe).to_le_bytes());
    form.extend(channels.to_le_bytes());
    form.extend(44100u32.to_le_bytes());
    form.extend((44100 * frame as u32).to_le_bytes());
    form.extend(frame.to_le_bytes());
    form.extend(bits.to_le_bytes());
    if let Some(mask) = mask {
        form.extend(22u16.to_le_bytes());
        form.extend(bits.to_le_bytes());
        form.extend(mask.to_le_bytes());
        form.extend(tag.to_le_bytes());
        form.extend([0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
    }
    let mut out = b"RIFF".to_vec();
    out.extend((20 + form.len() as u32 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend((form.len() as u32).to_le_bytes());
    out.extend(form);
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

fn compare(name: &str, file: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, file).unwrap();
    let path = path.to_str().unwrap();
    assert!(crate::c_sound_read::probe(path.as_ref()).unwrap().is_some(), "{name}: not read in C");
    let (new, (old, _)) = (decode_file(path).unwrap(), decode_other(path, false).unwrap());
    assert_eq!((new.sr, new.raw_frames, new.damaged, new.truncated), (old.sr, old.raw_frames, old.damaged, old.truncated), "{name}");
    let same = new.samples.iter().zip(&old.samples).all(|(a, b)| a == b);
    assert!(same && new.samples.len() == old.samples.len(), "{name}: other samples");
}

#[test]
fn files_give_the_same_sound_as_before() {
    for (channels, bits) in [(1, 16), (2, 16), (1, 24), (2, 24)] {
        // (Whole blocks of FLAC: the old way loses a short last one when something follows it.)
        let pcm = sound(4096 * 9, channels as usize, bits);
        compare(&format!("{channels} {bits}.wav"), &wav_bytes_n(&pcm, channels, bits, 48000));
        compare(&format!("{channels} {bits}.aiff"), &aiff_bytes_n(&pcm, channels, bits, 96000));
        for level in [0, 5, 8] {
            compare(&format!("{channels} {bits} {level}.flac"), &flac_bytes_n(&pcm, channels, bits, 44100, level));
        }
    }
}

#[test]
fn channels_are_mixed_as_before() {
    for channels in 1..=8u16 {
        let pcm = sound(3000, channels as usize, 16);
        let data: Vec<u8> = pcm.iter().flat_map(|v| (*v as i16).to_le_bytes()).collect();
        compare(&format!("{channels}.wav"), &wav(1, channels, 16, None, &data));
        for mask in [0, 0x3, 0x33, 0x3f, 0x60f, 0x63f, 0x70f, 0xff, 0x30104] {
            compare(&format!("{channels} {mask}.wav"), &wav(1, channels, 16, Some(mask), &data));
        }
    }
}

#[test]
fn numbers_of_all_kinds_are_read_as_before() {
    let x: Vec<f64> = sound(5000, 2, 24).iter().map(|v| *v as f64 / 7e6).collect();
    compare("f32.wav", &wav(3, 2, 32, None, &x.iter().flat_map(|v| (*v as f32).to_le_bytes()).collect::<Vec<_>>()));
    compare("f64.wav", &wav(3, 2, 64, None, &x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()));
    compare("s32.wav", &wav(1, 2, 32, None, &x.iter().flat_map(|v| ((v * 1.7e9) as i32).to_le_bytes()).collect::<Vec<_>>()));
    compare("u8.wav", &wav(1, 2, 8, None, &(0..5000).map(|i| (i * 7 % 256) as u8).collect::<Vec<_>>()));
}

/// The old way did not open a file with a length that is too long, or said it was cut off when the program that wrote it
/// did not know the length.
#[test]
fn a_wrong_length_does_not_matter() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.wav");
    let data: Vec<u8> = sound(100_000, 2, 16).iter().flat_map(|v| (*v as i16).to_le_bytes()).collect();
    for (length, truncated) in [(u32::MAX, false), (800_000, true)] {
        let mut file = wav(1, 2, 16, None, &data);
        file[40..44].copy_from_slice(&length.to_le_bytes());
        std::fs::write(&path, file).unwrap();
        let d = decode_file(path.to_str().unwrap()).unwrap();
        assert_eq!((d.raw_frames, d.truncated, d.damaged), (100_000, truncated, 0));
    }
}

/// Files of one's own, for a look at many real ones: PREPDECK_SOUNDS names a folder.
#[test]
#[ignore = "needs a folder with sound files"]
fn real_files_give_the_same_sound_as_before() {
    let folder = std::env::var("PREPDECK_SOUNDS").unwrap();
    for e in walkdir::WalkDir::new(folder).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let Ok(Some(_)) = crate::c_sound_read::probe(e.path()) else { continue };
        let path = e.path().to_str().unwrap();
        let (new, old) = (decode_file(path).unwrap(), decode_other(path, false).unwrap().0);
        let n = new.samples.len().min(old.samples.len());
        let same = new.samples[..n] == old.samples[..n];
        println!("{path}: {} frames, before {}, same {same}", new.raw_frames, old.raw_frames);
        assert!(same);
    }
}

/// A file made by ffmpeg, as it is in the C test (`alac_files.h`).
fn apple_file(name: &str) -> Vec<u8> {
    let all = include_str!("../../c/tests/alac_files.h");
    let text = all.split(&format!("{name}[] = {{")).nth(1).unwrap().split('}').next().unwrap();
    text.split(',').filter_map(|v| v.trim().parse().ok()).collect()
}

#[test]
fn apple_lossless_is_read_as_before() {
    for (name, channels, bits) in [("alac_16", 2, 16), ("alac_24", 2, 24), ("alac_noise", 1, 16)] {
        let file = apple_file(name);
        compare(&format!("{name}.m4a"), &file);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.m4a");
        std::fs::write(&path, file).unwrap();
        let s = crate::stem_export::probe_source(path.to_str().unwrap(), 0).unwrap();
        assert_eq!((s.ch, s.bits), (channels, bits));
    }
}

/// MP3 files of all rates, made with the encoder of this app
#[test]
fn mp3_is_read_as_before() {
    use mp3lame_encoder::{max_required_buffer_size, Bitrate, Builder, FlushNoGap, InterleavedPcm, MonoPcm};
    for (rate, channels, bitrate) in [(44100, 2, Bitrate::Kbps320), (48000, 2, Bitrate::Kbps128), (32000, 2, Bitrate::Kbps96), (44100, 1, Bitrate::Kbps64), (22050, 2, Bitrate::Kbps64), (24000, 1, Bitrate::Kbps32), (16000, 2, Bitrate::Kbps48), (11025, 1, Bitrate::Kbps16), (8000, 1, Bitrate::Kbps16)] {
        // With silence and sudden loud places, for all kinds of blocks
        let pcm: Vec<i16> = sound(60_000, channels, 16).iter().enumerate().map(|(i, v)| if i / 7000 % 3 == 1 { 0 } else { *v as i16 }).collect();
        let mut b = Builder::new().unwrap();
        b.set_num_channels(channels as u8).unwrap();
        b.set_sample_rate(rate).unwrap();
        b.set_brate(bitrate).unwrap();
        let mut e = b.build().unwrap();
        let mut file = Vec::with_capacity(max_required_buffer_size(pcm.len()) + 7200);
        if channels == 1 { e.encode_to_vec(MonoPcm(&pcm), &mut file) } else { e.encode_to_vec(InterleavedPcm(&pcm), &mut file) }.unwrap();
        e.flush_to_vec::<FlushNoGap>(&mut file).unwrap();
        compare(&format!("{rate} {channels}.mp3"), &file);
        // Damaged, and without its start
        for k in 0..20 {
            let at = 2000 + k * 311;
            if at < file.len() {
                file[at] ^= 0x55;
            }
        }
        compare(&format!("{rate} {channels} damaged.mp3"), &file[700..]);
    }
}

/// A file made by ffmpeg, as it is in the C test (`aac_files.h`, `vorbis_files.h`)
#[test]
fn aac_and_vorbis_are_read_as_before() {
    use crate::c_sound_read::{AAC, VORBIS};
    let all = concat!(include_str!("../../c/tests/aac_files.h"), include_str!("../../c/tests/vorbis_files.h"));
    for (name, ext, kind) in [("aac_1", "m4a", AAC), ("aac_2", "aac", AAC), ("vorbis_1", "ogg", VORBIS), ("vorbis_2", "ogg", VORBIS)] {
        let text = all.split(&format!("{name}[] = {{")).nth(1).unwrap().split('}').next().unwrap();
        let file: Vec<u8> = text.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(format!("x.{ext}"));
        std::fs::write(&path, &file).unwrap();
        let path = path.to_str().unwrap();
        assert_eq!(crate::c_sound_read::probe(path.as_ref()).unwrap().unwrap().kind, kind);
        let (new, (old, _)) = (decode_file(path).unwrap(), decode_other(path, false).unwrap());
        assert_eq!((new.sr, new.raw_frames, new.damaged, new.truncated), (old.sr, old.raw_frames, 0, false));
        assert!(new.samples == old.samples);
        assert!(crate::stem_export::probe_source(path, 0).is_some());
    }
}
