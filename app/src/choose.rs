//! Choosing files and folders: connecting code for `c/ui/choose.h`. The app goes on while the
//! desktop's window for it is open; what is to be done with the choice is given along.

use crate::app::App;
use std::ffi::{c_char, CString};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

#[repr(C)]
struct CFilter {
    name: *const c_char,
    endings: *const c_char,
}

#[repr(C)]
struct COptions {
    kind: u32,
    title: *const c_char,
    folder: *const c_char,
    name: *const c_char,
    filters: *const CFilter,
    filter_count: usize,
}

extern "C" {
    fn choose_start(options: *const COptions) -> bool;
    fn choose_ready() -> bool;
    fn choose_result(text: *mut *mut c_char, len: *mut usize) -> u32;
    fn choose_free(text: *mut c_char);
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    File,
    Files,
    Folder,
    Save,
}

/// What is done with what was chosen.
type Then = Box<dyn FnOnce(&mut App, Vec<PathBuf>)>;

/// The choice that the app waits for.
pub struct Waiting {
    /// For a file to save: the endings it may have.
    endings: Option<Vec<String>>,
    then: Then,
}

/// A window to choose with.
pub struct Choose {
    title: String,
    folder: String,
    name: String,
    filters: Vec<(String, Vec<String>)>,
}

impl Choose {
    pub fn new(title: impl Into<String>) -> Choose {
        Choose { title: title.into(), folder: String::new(), name: String::new(), filters: vec![] }
    }

    /// Only files with these endings are shown.
    pub fn only(mut self, name: &str, endings: &[&str]) -> Choose {
        self.filters.push((name.to_string(), endings.iter().map(|e| e.to_string()).collect()));
        self
    }

    /// Where it starts, if that is a folder.
    pub fn at(mut self, folder: impl AsRef<Path>) -> Choose {
        if folder.as_ref().is_dir() {
            self.folder = folder.as_ref().to_string_lossy().into_owned();
        }
        self
    }

    /// The name that a file to save has at first.
    pub fn name(mut self, name: impl Into<String>) -> Choose {
        self.name = name.into();
        self
    }

    pub fn file(self, app: &mut App, then: impl FnOnce(&mut App, PathBuf) + 'static) {
        self.start(app, Kind::File, one(then));
    }

    pub fn files(self, app: &mut App, then: impl FnOnce(&mut App, Vec<PathBuf>) + 'static) {
        self.start(app, Kind::Files, Box::new(then));
    }

    pub fn folder(self, app: &mut App, then: impl FnOnce(&mut App, PathBuf) + 'static) {
        self.start(app, Kind::Folder, one(then));
    }

    /// A file to write. It has one of the endings of `only`; the first
    /// of them when the user gave none.
    pub fn save(mut self, app: &mut App, then: impl FnOnce(&mut App, PathBuf) + 'static) {
        // (Zenity would begin in "/".)
        if self.folder.is_empty() {
            self = self.at(app.saved_in.clone().or_else(crate::c_folders::home).unwrap_or_default());
        }
        self.start(app, Kind::Save, one(then));
    }

    fn start(self, app: &mut App, kind: Kind, then: Then) {
        if app.choosing.is_some() {
            app.toast_err("A window to choose a file is open already.");
        } else if self.open(kind) {
            let endings = (kind == Kind::Save).then(|| self.filters.into_iter().flat_map(|f| f.1).collect());
            app.choosing = Some(Waiting { endings, then });
        } else {
            app.toast_err("The window to choose a file could not be opened.");
        }
    }

    fn open(&self, kind: Kind) -> bool {
        let c = |s: &str| CString::new(s.replace('\0', "")).unwrap_or_default();
        let (title, folder, name) = (c(&self.title), c(&self.folder), c(&self.name));
        let texts: Vec<(CString, CString)> = self.filters.iter().map(|(name, endings)| (c(name), c(&endings.join(";")))).collect();
        let filters: Vec<CFilter> = texts.iter().map(|t| CFilter { name: t.0.as_ptr(), endings: t.1.as_ptr() }).collect();
        let options = COptions { kind: kind as u32, title: title.as_ptr(), folder: folder.as_ptr(), name: name.as_ptr(), filters: filters.as_ptr(), filter_count: filters.len() };
        // SAFETY: all texts are there during the call, which copies them.
        unsafe { choose_start(&options) }
    }
}

fn one(then: impl FnOnce(&mut App, PathBuf) + 'static) -> Then {
    Box::new(|app, files| {
        if let Some(f) = files.into_iter().next() {
            then(app, f);
        }
    })
}

/// Whether something has been chosen, for which a picture is needed.
pub fn ready() -> bool {
    // SAFETY: it only looks.
    unsafe { choose_ready() }
}

/// How a choice ended: the paths, none when it was given up, or why there was no window.
fn result() -> Option<Result<Vec<PathBuf>, String>> {
    let (mut text, mut len) = (null_mut(), 0);
    // SAFETY: the text has `len` bytes, and is copied before it is freed.
    let (state, bytes) = unsafe {
        let state = choose_result(&mut text, &mut len);
        let bytes = if text.is_null() { vec![] } else { std::slice::from_raw_parts(text.cast::<u8>(), len).to_vec() };
        choose_free(text);
        (state, bytes)
    };
    let paths = || {
        use std::os::unix::ffi::OsStrExt;
        bytes.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| PathBuf::from(std::ffi::OsStr::from_bytes(p))).collect()
    };
    match state {
        0 | 1 => None,
        2 => Some(Ok(vec![])),
        3 => Some(Ok(paths())),
        _ => Some(Err(String::from_utf8_lossy(&bytes).into_owned())),
    }
}

/// The name of a file to save with an ending, and whether that was added: then the desktop has not
/// asked whether a file of that name may be replaced.
fn with_ending(path: PathBuf, endings: &[String]) -> (PathBuf, bool) {
    let has = path.extension().is_some_and(|e| endings.iter().any(|x| e.eq_ignore_ascii_case(x)));
    match endings.first() {
        Some(first) if !has => {
            let mut s = path.into_os_string();
            s.push(".");
            s.push(first);
            (s.into(), true)
        }
        _ => (path, false),
    }
}

/// For each picture: does what was to be done when something has been chosen.
pub fn poll(app: &mut App) {
    if app.choosing.is_none() {
        return;
    }
    let Some(r) = result() else { return };
    let Some(Waiting { endings, then }) = app.choosing.take() else { return };
    match r {
        Ok(mut files) => {
            if let Some(endings) = endings {
                let (path, added) = match files.pop() {
                    Some(f) => with_ending(f, &endings),
                    None => return,
                };
                if added && path.exists() {
                    app.toast_err(format!("{} is there already. Choose another name.", path.display()));
                    return;
                }
                app.saved_in = path.parent().map(Path::to_path_buf);
                files = vec![path];
            }
            if !files.is_empty() {
                then(app, files);
            }
        }
        Err(why) => {
            eprintln!("recordbox: no window to choose a file: {why}");
            app.toast_err("There is no window to choose a file. Install the package xdg-desktop-portal-gtk, or zenity.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_to_save_gets_an_ending() {
        let e = ["txt".to_string(), "m3u8".to_string()];
        let of = |s: &str| {
            let (p, added) = with_ending(s.into(), &e);
            (p.to_string_lossy().into_owned(), added)
        };
        assert_eq!(of("/a/b.TXT"), ("/a/b.TXT".into(), false));
        assert_eq!(of("/a/b.m3u8"), ("/a/b.m3u8".into(), false));
        assert_eq!(of("/a.txt/b"), ("/a.txt/b.txt".into(), true));
        assert_eq!(of("/a/Set 1.5"), ("/a/Set 1.5.txt".into(), true));
        assert_eq!(with_ending("/a/b".into(), &[]), ("/a/b".into(), false));
    }

    /// With a zenity of our own, in a process of its own, as this changes the environment.
    #[test]
    fn files_are_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("zenity");
        std::fs::write(&program, "#!/bin/sh\n[ \"$1\" = --version ] && { echo 4.0.1; exit 0; }\nprintf '%s\\n' \"$@\" > \"$CHOOSE_TEST/asked\"\ncat \"$CHOOSE_TEST/answer\"\nexit \"$(cat \"$CHOOSE_TEST/code\")\"\n").unwrap();
        std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        for part in ["with", "without"] {
            let path = if part == "with" { format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap()) } else { "/nowhere".into() };
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "choose::tests::child", "--ignored", "--nocapture"])
                .env("CHOOSE_TEST", dir.path())
                .env("CHOOSE_PART", part)
                .env("PATH", path)
                .env("SDL_FILE_DIALOG_DRIVER", "zenity")
                .output()
                .unwrap();
            assert!(out.status.success(), "{part}: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        }
    }

    #[test]
    #[ignore = "run by files_are_chosen"]
    fn child() {
        let Some(dir) = std::env::var_os("CHOOSE_TEST").map(PathBuf::from) else { return };
        let wait = || loop {
            if let Some(r) = result() {
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        let choose = |c: Choose, kind, answer: &str, code: &str| {
            std::fs::write(dir.join("answer"), answer).unwrap();
            std::fs::write(dir.join("code"), code).unwrap();
            assert!(c.open(kind));
            // One at a time
            assert!(!Choose::new("x").open(Kind::File));
            let r = wait();
            assert!(result().is_none());
            (r, std::fs::read_to_string(dir.join("asked")).unwrap_or_default())
        };
        let ok = |v: &[&str]| Ok(v.iter().map(PathBuf::from).collect::<Vec<_>>());
        if std::env::var("CHOOSE_PART").is_ok_and(|p| p == "without") {
            assert!(Choose::new("x").open(Kind::File));
            assert!(wait().is_err());
            return;
        }
        let (r, asked) = choose(Choose::new("One").only("Audio", &["mp3", "m4a"]).at("/usr").at("/nowhere"), Kind::File, "/a b/ü.mp3\n", "0");
        assert_eq!(r, ok(&["/a b/ü.mp3"]));
        assert!(asked.contains("--filename\n/usr/\n--title\nOne\n--file-filter=Audio | *.[mM][pP]3 *.[mM]4[aA]\n"), "{asked}");
        assert!(!asked.contains("--multiple") && !asked.contains("--save"), "{asked}");
        let (r, asked) = choose(Choose::new("Some"), Kind::Files, "/1\n/2\n/3\n", "0");
        assert_eq!(r, ok(&["/1", "/2", "/3"]));
        assert!(asked.contains("--multiple") && !asked.contains("--filename"), "{asked}");
        let (r, asked) = choose(Choose::new("Folder").at("/usr/"), Kind::Folder, "", "1");
        assert_eq!(r, ok(&[]));
        assert!(asked.contains("--directory\n--filename\n/usr/\n"), "{asked}");
        let save = Choose::new("Save").at("/usr").name("AC/DC.txt");
        let (r, asked) = choose(save, Kind::Save, "/x/AC_DC.txt\n", "0");
        assert_eq!(r, ok(&["/x/AC_DC.txt"]));
        assert!(asked.contains("--save") && asked.contains("--filename\n/usr/AC_DC.txt\n"), "{asked}");
        // (Something else went wrong.)
        assert!(choose(Choose::new("x"), Kind::File, "", "2").0.is_err());
    }
}
