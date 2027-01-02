//! Builds the C library in `c/`, which reads and changes USB drives. Also used by c/tests/rustref.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let c = here.ancestors().map(|d| d.join("c")).find(|d| d.join("Makefile").is_file()).expect("the C library, c/, is not beside the app");
    // The list of files is in the Makefile only.
    let makefile = std::fs::read_to_string(c.join("Makefile")).unwrap();
    let sources = makefile.lines().find_map(|l| l.strip_prefix("LIB_SRC = ")).expect("no LIB_SRC in c/Makefile");

    theme(&c);

    let mut lib = compiler(&c);
    lib.files(sources.split_whitespace().map(|f| c.join(f)));
    let paint = makefile.lines().find_map(|l| l.strip_prefix("PAINT_SRC = ")).expect("no PAINT_SRC in c/Makefile");
    lib.files(paint.split_whitespace().map(|f| c.join(f)));
    // This part needs sqlite3.h, which c/tests/rustref does not have.
    let database = makefile.lines().find_map(|l| l.strip_prefix("DB_SRC = ")).expect("no DB_SRC in c/Makefile");
    if let Some(include) = std::env::var_os("DEP_SQLITE3_INCLUDE") {
        lib.include(include);
        lib.files(database.split_whitespace().map(|f| c.join(f)));
    }
    // The app's tests stop an export at every step (see c_export::drive_fault).
    if std::env::var_os("CARGO_CFG_DEBUG_ASSERTIONS").is_some() {
        lib.define("DRIVE_FAULTS", None);
    }
    lib.compile("crecordbox");
    // Sizes and places of the fields, for the test of c_api.rs.
    compiler(&c).file(c.join("tests/layout.c")).compile("crecordbox_layout");

    // The tool c/tests/rustref has no windows and no sound.
    if std::env::var("CARGO_PKG_NAME").is_ok_and(|n| n == "recordbox") {
        sound(&c, makefile.lines().find_map(|l| l.strip_prefix("SOUND_SRC = ")).expect("no SOUND_SRC in c/Makefile"));
        downloads(&c, makefile.lines().find_map(|l| l.strip_prefix("NET_SRC = ")).expect("no NET_SRC in c/Makefile"));
        windows(&c, makefile.lines().find_map(|l| l.strip_prefix("UI_SRC = ")).expect("no UI_SRC in c/Makefile"));
    }

    for path in ["Makefile", "src", "tests/layout.c", "ui", "third_party"] {
        println!("cargo:rerun-if-changed={}", c.join(path).display());
    }
}

/// The names of c/ui/theme_list.h for src/theme.rs, with their comments. A colour that has only one value is a Color32.
fn theme(c: &Path) {
    let list = std::fs::read_to_string(c.join("ui/theme_list.h")).unwrap();
    let (mut out, mut greys, mut about) = (String::new(), String::new(), String::new());
    for line in list.lines() {
        if let Some(text) = line.strip_prefix("//") {
            about += &format!("///{text}\n");
            continue;
        }
        let entry = line.strip_suffix(')').and_then(|l| l.split_once('(')).map(|(kind, rest)| (kind, rest.split(", ").collect::<Vec<_>>()));
        match entry {
            Some(("COLOR", v)) if v.len() == 3 => out += &format!("{about}pub const {}: Tc = tc({}, {});\n", v[0], v[1], v[2]),
            Some(("FIXED", v)) if v.len() == 2 => out += &format!("{about}pub const {}: Color32 = hex({});\n", v[0], v[1]),
            Some(("SIZE", v)) if v.len() == 2 => out += &format!("{about}pub const {}: f32 = {};\n", v[0], v[1]),
            Some(("GRAYS", v)) if v.len() == 2 => greys += &format!("({}, {}), ", v[0], v[1]),
            _ => assert!(line.is_empty() || line.starts_with('#'), "c/ui/theme_list.h: {line}"),
        }
        about.clear();
    }
    out += &format!("/// Up to which dark grey, and what it turns into.\npub const GREYS: &[(u32, u32)] = &[{greys}];\n");
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("theme_list.rs"), out).unwrap();
}

fn compiler(c: &Path) -> cc::Build {
    let mut b = cc::Build::new();
    b.std("c11").include(c.join("src")).warnings(true).extra_warnings(true);
    b
}

/// Ends the build with what the user can do about it.
fn stop(why: &str) -> ! {
    eprintln!("\n{why}\n");
    std::process::exit(1);
}

/// Playing sound, which needs ALSA.
fn sound(c: &Path, sources: &str) {
    let found = Command::new(std::env::var_os("PKG_CONFIG").unwrap_or("pkg-config".into())).args(["--cflags-only-I", "alsa"]).output();
    let Some(out) = found.ok().filter(|o| o.status.success()) else { stop("ALSA was not found. It plays the sound. Install its development package (Ubuntu: libasound2-dev) and build again.") };
    let mut lib = compiler(c);
    for f in String::from_utf8(out.stdout).unwrap().split_whitespace().filter_map(|f| f.strip_prefix("-I")) {
        lib.include(f);
    }
    lib.files(sources.split_whitespace().map(|f| c.join(f)));
    lib.compile("crecordbox_sound");
    println!("cargo:rustc-link-lib=asound");
}

/// Downloads, which need OpenSSL. The database has its other library already.
fn downloads(c: &Path, sources: &str) {
    let found = Command::new(std::env::var_os("PKG_CONFIG").unwrap_or("pkg-config".into())).args(["--cflags-only-I", "openssl >= 3.0"]).output();
    let Some(out) = found.ok().filter(|o| o.status.success()) else { stop("OpenSSL 3 was not found. It is for downloads. Install its development package (Ubuntu: libssl-dev) and build again.") };
    let mut lib = compiler(c);
    for f in String::from_utf8(out.stdout).unwrap().split_whitespace().filter_map(|f| f.strip_prefix("-I")) {
        lib.include(f);
    }
    lib.files(sources.split_whitespace().map(|f| c.join(f)));
    lib.compile("crecordbox_net");
    println!("cargo:rustc-link-lib=ssl");
    println!("cargo:rustc-link-lib=crypto");
}

/// The app's windows, which need SDL 3: the one that c/ui/get_sdl.sh made, or the one of the system.
fn windows(c: &Path, sources: &str) {
    let own = c.join("sdl/lib/pkgconfig");
    let mut ask = Command::new(std::env::var_os("PKG_CONFIG").unwrap_or("pkg-config".into()));
    // The own one is a static library: the program then needs nothing beside it.
    if own.join("sdl3.pc").is_file() {
        let (script, used) = (c.join("ui/get_sdl.sh"), c.join("sdl/built_by.sh"));
        println!("cargo:rerun-if-changed={}", script.display());
        println!("cargo:rerun-if-changed={}", used.display());
        if std::fs::read(&script).ok() != std::fs::read(&used).ok() {
            stop("The SDL in c/sdl was built by an older version of c/ui/get_sdl.sh. Run that script again.");
        }
        ask.env("PKG_CONFIG_PATH", &own).arg("--static");
    }
    println!("cargo:rerun-if-changed={}", own.display());
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    let Ok(out) = ask.args(["--cflags", "--libs", "sdl3 >= 3.2"]).output() else { stop("pkg-config is needed to find SDL 3.") };
    if !out.status.success() {
        stop("SDL 3 was not found. It opens the program's windows. Do one of these and build again:\n\
              - install its development package, if your system has one (Ubuntu 26.04: libsdl3-dev)\n\
              - run c/ui/get_sdl.sh, once: it builds SDL into c/sdl in a few minutes, see README.md");
    }
    let flags = String::from_utf8(out.stdout).unwrap();

    let mut lib = compiler(c);
    for f in flags.split_whitespace().filter_map(|f| f.strip_prefix("-I")) {
        lib.include(f);
    }
    lib.files(sources.split_whitespace().map(|f| c.join(f)));
    lib.compile("crecordbox_ui");
    for f in flags.split_whitespace() {
        if let Some(dir) = f.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(name) = f.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={name}");
        } else if f.starts_with("-Wl,-rpath") {
            println!("cargo:rustc-link-arg={f}");
        }
    }
}
