#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "buf.h"
#include "text.h"

//
// The drives that are mounted, and taking them out
//

struct mount {
	struct text device;			// its numbers, as in "8:17"
	struct text point;
	struct text fs;
	struct text source;			// as in "/dev/sdb1"
	bool read_only;
};

// A drive that can be used in a player. The export knows file systems as "msdos" (FAT32), "exfat", "hfs" and "apfs".
struct usb_drive {
	struct text root;
	struct text name;
	struct text fs;
};

// What is known about the disk a device is on. The system tells it, or a test.
struct disks {
	bool (*path)(void *context, struct text device, struct buf *out);	// of the whole disk; false when it has none
	bool (*external)(void *context, struct text device);
	void *context;
};

struct mounts {
	const struct mount *list;
	size_t count;
	struct buf memory;
	struct buf text;
};

// Reads the text of /proc/self/mountinfo. False without memory. `m` must be zeroed, and freed in any case.
bool mounts_read(struct mounts *m, struct text info);
void mounts_free(struct mounts *m);

// Adds a struct usb_drive for each that can be used: its texts are those of the mounts.
void mounts_drives(const struct mounts *m, const struct disks *disks, struct buf *drives);

// Adds a struct text for each folder where something is mounted for the user, sorted, each once.
void mounts_folders(const struct mounts *m, struct buf *folders);

// Adds a struct text for each device to unmount before the disk with `root` can be pulled out: first its own.
void mounts_to_unmount(const struct mounts *m, struct text root, const struct disks *disks, struct buf *devices);

//
// The same for this computer
//

struct usb_drives {
	struct mounts mounts;
	struct buf drives;			// of struct usb_drive
	struct buf folders;			// of struct text
};

bool drives_find(struct usb_drives *d);
void drives_free(struct usb_drives *d);

// Unmounts the disk with `root` as the user, and never asks for a password. False with the reason in `error`.
bool drives_eject(struct text root, struct buf *error);
