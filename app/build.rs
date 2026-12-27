//! Builds the C library in `c/`, which reads and changes USB drives. Also used by c/tests/rustref.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let c = here.ancestors().map(|d| d.join("c")).find(|d| d.join("Makefile").is_file()).expect("the C library, c/, is not beside the app");
    // The list of files is in the Makefile only.
    let makefile = std::fs::read_to_string(c.join("Makefile")).unwrap();
    let sources = makefile.lines().find_map(|l| l.strip_prefix("LIB_SRC = ")).expect("no LIB_SRC in c/Makefile");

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

    if std::env::var_os("CARGO_FEATURE_SDL").is_some() {
        windows(&c, makefile.lines().find_map(|l| l.strip_prefix("UI_SRC = ")).expect("no UI_SRC in c/Makefile"));
    }

    for path in ["Makefile", "src", "tests/layout.c", "ui", "third_party"] {
        println!("cargo:rerun-if-changed={}", c.join(path).display());
    }
}

fn compiler(c: &Path) -> cc::Build {
    let mut b = cc::Build::new();
    b.std("c11").include(c.join("src")).warnings(true).extra_warnings(true);
    b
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
            panic!("The SDL in c/sdl was built by an older version of c/ui/get_sdl.sh. Run that script again.");
        }
        ask.env("PKG_CONFIG_PATH", &own).arg("--static");
    }
    println!("cargo:rerun-if-changed={}", own.display());
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    let out = ask.args(["--cflags", "--libs", "sdl3 >= 3.2"]).output().expect("pkg-config is needed for the feature sdl");
    if !out.status.success() {
        panic!("SDL 3 was not found. Install its development package, or run c/ui/get_sdl.sh.\n{}", String::from_utf8_lossy(&out.stderr));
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
