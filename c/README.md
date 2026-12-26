# C format library

Reads, checks and writes the files a Pioneer CDJ/XDJ player uses on a USB drive. The Rust app
does not use it; it is a separate first step towards C, checked against the app's own code.

| File | Contents |
|---|---|
| `src/pdb.[ch]` | page database: `export.pdb`, `exportExt.pdb` |
| `src/library*.[ch]`, `src/rows.[ch]` | tracks, playlists, histories and My Tags, read from the databases and written to them |
| `src/anlz.[ch]` | analysis files: `ANLZ0000.DAT`, `.EXT`, `.2EX` (sections, path, beat grid) |
| `src/analysis.[ch]` | the three analysis files of a track, made from its beats, cues, waveforms and phrases; reading cues |
| `src/settings.[ch]` | the player settings on a drive: `MYSETTING.DAT` and the other three |
| `src/drive.[ch]` | changing a drive: copying music, writing files and databases, undoing or finishing a change that was cut short |
| `src/buf.[ch]`, `src/text.[ch]`, `src/bytes.h` | byte buffer, UTF-8/UTF-16 text, byte order |
| `src/rbtool.c` | command-line tool |

## Building

C11 and libc only.

```bash
make
```

This gives `build/libcrecordbox.a` and `build/rbtool`:

```
rbtool check FILE...          check databases and analysis files
rbtool info FILE              tables of a database, or sections of an analysis file
rbtool tracks FILE            tracks of export.pdb: id, artist, title, path
rbtool playlists FILE         folders and playlists of export.pdb, with their number of tracks
rbtool beats FILE             beats of an ANLZ0000.DAT: ms, beat in bar, BPM
rbtool cues FILE              cues of an ANLZ0000.EXT or .DAT: hot cue, start ms, end ms, name
rbtool rewrite FILE NEWFILE   read a file and write it again; never overwrites
rbtool recover DRIVE          undo or finish a change of a drive that was cut short
```

A rewritten database holds the same rows, but not the deleted ones, and its pages are laid out
again. A rewritten analysis file is identical to the original.

## Changing a drive

```c
struct drive d;
bool ok = drive_begin(&d, "/media/usb") && drive_read(&d, &lib);
/* drive_copy(), drive_write(), drive_delete(), and changes to lib */
ok = ok && drive_commit(&d, &lib, TEXT("2024-12-31"));
drive_end(&d);          /* without a commit, puts everything back */
```

Every step is written to a journal on the drive first (`/.Recordbox/journal`). If the program
stops or the drive is pulled out, the next `drive_begin()` or `drive_recover()` undoes the change,
or finishes it when the new databases were already complete. The app keeps the same journal, so
each can recover what the other one left.

## Tests

`make test` needs no files. It stops a change of a drive at every step, and the recovery as well,
and checks that the drive is as before or complete. The other two need a checkout of
[rekordcrate](https://github.com/Holzhaus/rekordcrate), which has real rekordbox exports:

```bash
make test-files REKORDCRATE=/path/to/rekordcrate
```

```bash
make parity REKORDCRATE=/path/to/rekordcrate
```

- `test-files` rebuilds every file and feeds damaged copies to the readers, with the address and
  undefined-behaviour sanitizers on.
- `parity` runs the app's own code (`pdb.rs`, `device_library.rs`, `anlz.rs`) and the C code on
  the same files and compares rows, strings and complete databases byte for byte: rewritten, and
  built from the library that was read, also with every track as a new one, with texts at the
  limits, and after 120 exports. The same goes
  for My Tags, the analysis files, the settings and the names of files. It also lets each program
  recover a drive the other one left at every step of a change. It needs cargo.

## Not done yet

- Measuring waveforms, and finding beats, phrases and vocals: they have to be given. The C code
  does not scramble vocal levels, and does not estimate waveforms for tracks analysed by old
  versions of the app; it reports an error when a waveform is missing.
- Artwork: pictures have to be made smaller first, which needs an image library
- A complete export: choosing which files are new or changed, and putting the parts above together

## Licence

GNU General Public License, version 3: see [LICENSE](../LICENSE). Most of this code is a port of
Adam Sardo's Rust code, whose MIT notice is in [LICENSE-MIT](../LICENSE-MIT).
