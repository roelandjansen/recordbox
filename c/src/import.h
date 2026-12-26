#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "drive.h"
#include "text.h"

//
// Copying tracks from a drive to the computer. Nothing on the drive is changed.
//

struct import_report {
	char file[DRIVE_PATH];		// the copy on the computer
	bool reused;			// it was there already, with the same size
	bool missing;			// the track is not on the drive
	char error[sizeof(((struct drive *)0)->error)];
};

// Copies the music file at `path` to `folder`/Artist/Album, in the way an export names folders. A
// different file with that name stays: the copy is then "Name (2).mp3". Artist and album must be
// in Unicode's composed form.
bool import_music(struct import_report *report, const char *root, struct text path, struct text artist, struct text album, const char *folder);

// Copies the analysis files of a track, by the path in the database, to `folder` as ANLZ0000.DAT
// and so on.
bool import_analysis(struct import_report *report, const char *root, struct text path, const char *folder);

// Copies one file to a path on the computer.
bool import_file(struct import_report *report, const char *root, struct text path, const char *to);
