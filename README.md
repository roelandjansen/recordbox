# recordbox

A DJ library and set preparation program for Linux: organise a music collection, analyse tracks,
set cues and build playlists, then export them to a USB drive that Pioneer CDJ/XDJ players read.

It is a Linux-only port of [recordbox by Adam Sardo](https://github.com/adamsardo/recordbox),
which was written in Rust for macOS. The program is being moved to C step by step. rekordbox
itself exists for Windows and macOS, so those systems are out of scope here.

> **Not affiliated with AlphaTheta or Pioneer DJ.** rekordbox is a trademark of AlphaTheta
> Corporation. This is an independent project that uses rekordbox's workflow as its reference.

## Status

| Directory | Contents |
|---|---|
| `app/` | the program, in Rust |
| `c/` | the USB export and the USB drive's file formats, in C; the program uses it. See [c/README.md](c/README.md) |

Work in progress: keep a backup of anything that matters, and check an exported drive before a set.

## What it does

- **Library:** import, browse, search and organise tracks; iTunes and rekordbox xml import
- **Analysis:** tempo, beat grid, key and waveforms
- **Preparation:** cues, loops, playlists
- **USB export:** drives for CDJ/XDJ players, including eject
- **PERFORMANCE and EDIT modes:** mixing, effects, MIDI controllers and an editor

By design the program does not modify an existing rekordbox library or the original audio files.

Some features read files of an installed rekordbox (samples, skins, analysis models). Those files
do not exist on Linux, so these features are off or use the program's own replacement.

## Building

[Rust](https://rustup.rs), a C and C++ compiler, `pkg-config` and the development files of ALSA
and OpenSSL are needed. On Ubuntu these are the packages `build-essential`, `pkg-config`,
`libasound2-dev` and `libssl-dev`.

```bash
cd app
cargo run --release
```

`cargo` builds the C code in `c/` as well and puts it into the program; it needs nothing else for
that than the C compiler. The `make` in `c/` is for the command-line tool and the tests of the C code.

Used at run time when present:

| Program | For |
|---|---|
| `udisksctl` (udisks2) | ejecting USB drives |
| `xdg-open` (xdg-utils) | opening folders, links and the manual |
| `fc-match` (fontconfig) | finding the system fonts |
| `ffmpeg` | AAC (`.m4a`) export |
| an XDG desktop portal | the file dialogs |

Build output is removed with:

```bash
cargo clean
```

## Keyboard

rekordbox's shortcuts are kept, with Ctrl in place of the Mac's command key and Alt in place of
option. The keys are listed beside the menu items and in Preferences > Keyboard.

## Tests

```bash
cd app
cargo test
```

```bash
make -C c test
```

## Licence

GNU General Public License, version 3: see [LICENSE](LICENSE).

The original program is by Adam Sardo and was released under the MIT licence. This version, the C
library included, builds on it; his copyright and licence notice is in [LICENSE-MIT](LICENSE-MIT)
and has to stay with every copy. Third-party parts are listed in
[app/THIRD-PARTY-NOTICES.md](app/THIRD-PARTY-NOTICES.md).
