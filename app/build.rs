//! Builds the C library in `c/`, which reads and changes USB drives. Also used by c/tests/rustref.

use std::path::{Path, PathBuf};

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let c = here.ancestors().map(|d| d.join("c")).find(|d| d.join("Makefile").is_file()).expect("the C library, c/, is not beside the app");
    // The list of files is in the Makefile only.
    let makefile = std::fs::read_to_string(c.join("Makefile")).unwrap();
    let sources = makefile.lines().find_map(|l| l.strip_prefix("LIB_SRC = ")).expect("no LIB_SRC in c/Makefile");

    let mut lib = compiler(&c);
    lib.files(sources.split_whitespace().map(|f| c.join(f)));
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

    for path in ["Makefile", "src", "tests/layout.c"] {
        println!("cargo:rerun-if-changed={}", c.join(path).display());
    }
}

fn compiler(c: &Path) -> cc::Build {
    let mut b = cc::Build::new();
    b.std("c11").include(c.join("src")).warnings(true).extra_warnings(true);
    b
}
