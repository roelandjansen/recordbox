//! The demo loops, made by the C library (`c/src/demo.h`) on first start, so a fresh library has something to analyse,
//! prepare and export.

use std::ffi::{c_char, c_int, CStr, CString};
use std::path::{Path, PathBuf};

pub struct DemoSpec {
    pub name: String,
    pub bpm: f64,
    /// Root pitch class (C = 0) and minor flag.
    pub root: i32,
    pub minor: bool,
    /// With a kick in the quiet part too.
    pub breaks: bool,
    pub bars: usize,
}

#[repr(C)]
pub(crate) struct DemoLoop {
    pub name: *const c_char,
    pub tempo: f64,
    pub root: c_int,
    pub minor: bool,
    pub breaks: bool,
    pub bars: usize,
}

extern "C" {
    fn demo_loop(number: usize) -> *const DemoLoop;
    fn demo_frames(d: *const DemoLoop, rate: u32) -> usize;
    fn demo_make(d: *const DemoLoop, rate: u32, out: *mut f32);
}

pub fn demos() -> Vec<DemoSpec> {
    // SAFETY: they are always there, and there is none after the last.
    let all = (0..).map_while(|i| unsafe { demo_loop(i).as_ref() });
    all.map(|d| DemoSpec { name: unsafe { CStr::from_ptr(d.name) }.to_string_lossy().into_owned(), bpm: d.tempo, root: d.root, minor: d.minor, breaks: d.breaks, bars: d.bars }).collect()
}

pub fn write_wav(path: &Path, sr: u32, stereo: &[f32]) -> std::io::Result<()> {
    let samples: Vec<i32> = stereo.iter().map(|s| (s.clamp(-1.0, 1.0) * 32000.0) as i32).collect();
    crate::c_xml::save_file(path, &crate::c_sound_file::bytes(crate::c_sound_file::Format::Wav, &samples, 2, 16, sr))
}

/// Its sound, in stereo.
pub fn synth(spec: &DemoSpec, sr: u32) -> Vec<f32> {
    let name = CString::new(spec.name.as_str()).unwrap_or_default();
    let d = DemoLoop { name: name.as_ptr(), tempo: spec.bpm, root: spec.root, minor: spec.minor, breaks: spec.breaks, bars: spec.bars };
    // SAFETY: there is room for all its frames.
    let one = unsafe {
        let mut out = vec![0f32; demo_frames(&d, sr)];
        demo_make(&d, sr, out.as_mut_ptr());
        out
    };
    one.iter().flat_map(|s| [*s, *s]).collect()
}

/// Write the demo files into the app's data folder; returns their paths.
pub fn ensure_demo_files() -> Vec<PathBuf> {
    let dir = crate::db::data_dir().join("Demo Tracks");
    let _ = std::fs::create_dir_all(&dir);
    let mut out = vec![];
    for d in demos() {
        let p = dir.join(format!("{}.wav", d.name));
        if !p.exists() && write_wav(&p, 44100, &synth(&d, 44100)).is_err() {
            continue;
        }
        out.push(p);
    }
    out
}
