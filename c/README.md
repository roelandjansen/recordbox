# C format library

Reads, checks and writes the files a Pioneer CDJ/XDJ player uses on a USB drive. The Rust app
does not use it; it is a separate first step towards C, checked against the app's own code.

| File | Contents |
|---|---|
| `src/pdb.[ch]` | page database: `export.pdb`, `exportExt.pdb` |
| `src/library*.[ch]`, `src/rows.[ch]` | tracks, playlists, histories and My Tags, read from the databases and written to them |
| `src/anlz.[ch]` | analysis files: `ANLZ0000.DAT`, `.EXT`, `.2EX` (sections, path, beat grid) |
| `src/analysis.[ch]` | the three analysis files of a track, made from its beats, cues, waveforms and phrases; reading cues |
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
```

A rewritten database holds the same rows, but not the deleted ones, and its pages are laid out
again. A rewritten analysis file is identical to the original.

## Tests

`make test` needs no files. The other two need a checkout of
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
  for My Tags and for the analysis files. It needs cargo.

## Not done yet

- Measuring waveforms, and finding beats, phrases and vocals: they have to be given. The C code
  does not scramble vocal levels, and does not estimate waveforms for tracks analysed by old
  versions of the app; it reports an error when a waveform is missing.
- The analysis folder name, the player settings files, and writing to a drive
