//! The folders of the user, as the desktop has them: connecting code for `c/src/folders.h`.

use crate::export::c_api::{buf_free, Buf};
use std::ffi::{c_char, CStr, OsString};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

extern "C" {
    fn folders_home(out: *mut Buf) -> bool;
    fn folders_data(out: *mut Buf) -> bool;
    fn folders_user(out: *mut Buf, which: *const c_char) -> bool;
}

fn path(f: impl FnOnce(*mut Buf) -> bool) -> Option<PathBuf> {
    // SAFETY: zeros are an empty buffer; its bytes are copied before it is freed.
    unsafe {
        let mut b: Buf = std::mem::zeroed();
        let found = f(&mut b) && b.len > 0;
        let path = found.then(|| PathBuf::from(OsString::from_vec(std::slice::from_raw_parts(b.data, b.len).to_vec())));
        buf_free(&mut b);
        path
    }
}

fn user(which: &CStr) -> Option<PathBuf> {
    path(|b| unsafe { folders_user(b, which.as_ptr()) })
}

pub fn home() -> Option<PathBuf> {
    path(|b| unsafe { folders_home(b) })
}

/// Where programs keep their data.
pub fn data() -> Option<PathBuf> {
    path(|b| unsafe { folders_data(b) })
}

pub fn music() -> Option<PathBuf> {
    user(c"MUSIC")
}

pub fn videos() -> Option<PathBuf> {
    user(c"VIDEOS")
}

pub fn desktop() -> Option<PathBuf> {
    user(c"DESKTOP")
}

pub fn documents() -> Option<PathBuf> {
    user(c"DOCUMENTS")
}

/// How the app did this before, with the crate `dirs`, to compare with.
#[cfg(test)]
mod tests {
    use super::*;

    /// With other settings, in a process of its own.
    #[test]
    fn folders_are_as_before() {
        let home = tempfile::tempdir().unwrap();
        let run = |settings: Option<&str>, set: &[(&str, &str)]| {
            let config = home.path().join(".config");
            let _ = std::fs::remove_dir_all(&config);
            if let Some(s) = settings {
                std::fs::create_dir_all(&config).unwrap();
                std::fs::write(config.join("user-dirs.dirs"), s).unwrap();
            }
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["--exact", "c_folders::tests::child", "--ignored"]).env("HOME", home.path()).env("FOLDERS_CHILD", "1").env_remove("XDG_CONFIG_HOME").env_remove("XDG_DATA_HOME");
            let out = c.envs(set.iter().copied()).output().unwrap();
            assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{settings:?} {set:?}: {}", String::from_utf8_lossy(&out.stdout));
        };
        run(None, &[]);
        run(None, &[("HOME", "")]);
        run(None, &[("XDG_DATA_HOME", "/somewhere"), ("XDG_CONFIG_HOME", "/nowhere")]);
        run(None, &[("XDG_DATA_HOME", "some/where"), ("XDG_CONFIG_HOME", "")]);
        run(Some("# One\nXDG_MUSIC_DIR=\"$HOME/Muziek\"\nXDG_VIDEOS_DIR=\"/data/film \\\"s\\\"\"\n\tXDG_DESKTOP_DIR = \"$HOME/\" \nXDG_DOCUMENTS_DIR=\"$HOME\"\n"), &[]);
        run(Some("XDG_MUSIC_DIR=\"$HOME/\"\nXDG_MUSIC_DIR=\"$HOME/a\"\nXDG_MUSIC_DIR=\"$HOME/b\"\nXDG_VIDEOS_DIR=$HOME/c\nXDG_DESKTOP_DIR=\"d\"\nXDG_DOCUMENTS_DIR=\"/e\""), &[]);
    }

    #[test]
    #[ignore = "run by folders_are_as_before"]
    fn child() {
        if std::env::var_os("FOLDERS_CHILD").is_none() {
            return;
        }
        assert_eq!(
            [home(), data(), music(), videos(), desktop(), documents()],
            [dirs::home_dir(), dirs::data_dir(), dirs::audio_dir(), dirs::video_dir(), dirs::desktop_dir(), dirs::document_dir()]
        );
    }
}
