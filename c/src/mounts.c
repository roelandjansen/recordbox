#define _GNU_SOURCE

#include "mounts.h"

#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "run.h"

//
// Reading /proc/self/mountinfo
//

// Takes the kernel's "\040" out of a name, in place.
static struct text plain(char *s, size_t len)
{
	size_t to = 0;

	for (size_t i = 0; i < len; i++) {
		if (s[i] == '\\' && i + 3 < len && s[i + 1] >= '0' && s[i + 1] <= '3' && s[i + 2] >= '0' && s[i + 2] <= '7' && s[i + 3] >= '0' && s[i + 3] <= '7') {
			s[to++] = (char)((s[i + 1] - '0') * 64 + (s[i + 2] - '0') * 8 + (s[i + 3] - '0'));
			i += 3;
		} else {
			s[to++] = s[i];
		}
	}
	return (struct text){ s, to };
}

// Whether "ro" is in "rw,nosuid,..."
static bool has_ro(struct text options)
{
	for (size_t i = 0; i < options.len;) {
		size_t n = 0;

		while (i + n < options.len && options.s[i + n] != ',')
			n++;
		if (n == 2 && memcmp(options.s + i, "ro", 2) == 0)
			return true;
		i += n + 1;
	}
	return false;
}

// "36 25 8:17 / /media/dj/MY\040USB rw,nosuid shared:1 - vfat /dev/sdb1 rw,uid=1000". Between the options and the "-"
// there can be any number of words.
static bool read_line(char *s, size_t len, struct mount *m)
{
	enum { DEVICE = 2, POINT = 4, OPTIONS, FIRST, FS = 0, SOURCE, MORE_OPTIONS, LAST };
	struct text left[FIRST] = { { 0 } };
	struct text right[LAST] = { { 0 } };
	size_t words = 0;
	size_t behind = 0;
	bool split = false;

	for (size_t i = 0; i <= len;) {
		size_t n = 0;

		while (i + n < len && s[i + n] != ' ')
			n++;
		if (!split && words >= FIRST && n == 1 && s[i] == '-')
			split = true;
		else if (split && behind < LAST)
			right[behind++] = (struct text){ s + i, n };
		else if (!split && words < FIRST)
			left[words++] = (struct text){ s + i, n };
		else
			words++;
		i += n + 1;
	}
	if (behind < LAST)
		return false;
	m->device = left[DEVICE];
	m->point = plain(s + (left[POINT].s - s), left[POINT].len);
	m->fs = right[FS];
	m->source = plain(s + (right[SOURCE].s - s), right[SOURCE].len);
	// The second options are those of the file system: a damaged FAT drive that the kernel made read-only has it
	// only there.
	m->read_only = has_ro(left[OPTIONS]) || has_ro(right[MORE_OPTIONS]);
	return true;
}

bool mounts_read(struct mounts *m, struct text info)
{
	char *s;

	buf_add(&m->text, info.s, info.len);
	if (m->text.failed)
		return false;
	s = (char *)m->text.data;
	for (size_t i = 0; i < info.len;) {
		struct mount one;
		size_t n = 0;

		while (i + n < info.len && s[i + n] != '\n')
			n++;
		if (read_line(s + i, n, &one))
			buf_add(&m->memory, &one, sizeof(one));
		i += n + 1;
	}
	m->list = (const struct mount *)(const void *)m->memory.data;
	m->count = m->memory.len / sizeof(*m->list);
	return !m->memory.failed;
}

void mounts_free(struct mounts *m)
{
	buf_free(&m->memory);
	buf_free(&m->text);
	*m = (struct mounts){ 0 };
}

//
// Choosing
//

static bool below(struct text path, struct text folder)
{
	return path.len > folder.len && text_starts_with(path, folder) && path.s[folder.len] == '/';
}

static struct text export_name(struct text fs)
{
	static const struct { struct text fs; struct text name; } names[] = {
		{ { "vfat", 4 }, { "msdos", 5 } }, { { "msdos", 5 }, { "msdos", 5 } }, { { "exfat", 5 }, { "exfat", 5 } }, { { "hfsplus", 7 }, { "hfs", 3 } }, { { "apfs", 4 }, { "apfs", 4 } },
	};

	for (size_t i = 0; i < sizeof(names) / sizeof(names[0]); i++) {
		if (text_equal(fs, names[i].fs))
			return names[i].name;
	}
	return (struct text){ 0 };
}

// Desktops mount what can be pulled out below /media or /run/media. Anywhere else the disk itself must be external. The
// partitions of the system never count (the one for EFI is FAT32 too): the app writes to a device as soon as it finds
// one where an export was cut short.
static bool is_usable(const struct mount *m, const struct disks *disks)
{
	static const struct text system[] = { { "/boot", 5 }, { "/efi", 4 } };

	for (size_t i = 0; i < 2; i++) {
		if (text_equal(m->point, system[i]) || below(m->point, system[i]))
			return false;
	}
	if (text_equal(m->point, TEXT("/")))
		return false;
	return below(m->point, TEXT("/media")) || below(m->point, TEXT("/run/media")) || disks->external(disks->context, m->device);
}

void mounts_drives(const struct mounts *m, const struct disks *disks, struct buf *drives)
{
	for (size_t i = 0; i < m->count; i++) {
		const struct text fs = export_name(m->list[i].fs);
		struct usb_drive d = { .root = m->list[i].point, .fs = fs };
		bool seen = false;

		if (!fs.len || m->list[i].read_only)
			continue;
		for (size_t k = 0; k < i && !seen; k++)
			seen = text_equal(m->list[k].device, m->list[i].device) && export_name(m->list[k].fs).len && !m->list[k].read_only && is_usable(&m->list[k], disks);
		if (seen || !is_usable(&m->list[i], disks))
			continue;
		d.name = text_file_name(d.root);
		buf_add(drives, &d, sizeof(d));
	}
}

static int compare_texts(const void *a, const void *b)
{
	const struct text *const x = a;
	const struct text *const y = b;
	const int c = memcmp(x->s, y->s, x->len < y->len ? x->len : y->len);

	return c ? c : x->len < y->len ? -1 : x->len > y->len;
}

void mounts_folders(const struct mounts *m, struct buf *folders)
{
	const size_t start = folders->len;
	struct text *list;
	size_t count;
	size_t to = 0;

	for (size_t i = 0; i < m->count; i++) {
		const struct text p = m->list[i].point;

		if (below(p, TEXT("/media")) || below(p, TEXT("/run/media")) || below(p, TEXT("/mnt")))
			buf_add(folders, &p, sizeof(p));
	}
	if (folders->failed || folders->len == start)
		return;
	list = (struct text *)(void *)(folders->data + start);
	count = (folders->len - start) / sizeof(*list);
	qsort(list, count, sizeof(*list), compare_texts);
	for (size_t i = 0; i < count; i++) {
		if (!to || !text_equal(list[to - 1], list[i]))
			list[to++] = list[i];
	}
	folders->len = start + to * sizeof(*list);
}

void mounts_to_unmount(const struct mounts *m, struct text root, const struct disks *disks, struct buf *devices)
{
	const size_t start = devices->len;
	const struct mount *own = NULL;
	struct buf disk = { 0 };
	struct buf other = { 0 };

	// The last one on a path is the one that is seen.
	for (size_t i = 0; i < m->count; i++) {
		if (text_equal(m->list[i].point, root))
			own = &m->list[i];
	}
	if (!own)
		return;
	buf_add(devices, &own->source, sizeof(own->source));
	if (disks->path(disks->context, own->device, &disk)) {
		for (size_t i = 0; i < m->count; i++) {
			const struct text *const list = (const struct text *)(const void *)(devices->data + start);
			bool seen = devices->failed;

			for (size_t k = 0; !devices->failed && k < (devices->len - start) / sizeof(*list); k++)
				seen = seen || text_equal(list[k], m->list[i].source);
			other.len = 0;
			if (!seen && disks->path(disks->context, m->list[i].device, &other) && other.len == disk.len && memcmp(other.data, disk.data, disk.len) == 0)
				buf_add(devices, &m->list[i].source, sizeof(struct text));
		}
	}
	buf_free(&disk);
	buf_free(&other);
}

//
// This computer
//

// Reads a small file of the kernel; its text is cut off when it does not fit.
static struct text read_small(const char *path, char *out, size_t size)
{
	const int fd = open(path, O_RDONLY | O_CLOEXEC);
	ssize_t n;

	if (fd < 0)
		return (struct text){ 0 };
	n = read(fd, out, size);
	close(fd);
	return text_trim((struct text){ out, n > 0 ? (size_t)n : 0 });
}

static bool disk_path(void *context, struct text device, struct buf *out)
{
	char link[64];
	char *path;
	size_t len;

	(void)context;
	snprintf(link, sizeof(link), "/sys/dev/block/%.*s", (int)(device.len < 40 ? device.len : 40), device.s);
	path = realpath(link, NULL);
	if (!path)
		return false;
	len = strlen(path);
	buf_add(out, path, len);
	buf_add(out, "/partition", 11);
	// A partition is in the folder of its disk.
	if (!out->failed && access((const char *)out->data + out->len - len - 11, F_OK) == 0)
		len = (size_t)(strrchr(path, '/') - path);
	out->len = 0;
	buf_add(out, path, len);
	free(path);
	return !out->failed;
}

static bool is_external(void *context, struct text device)
{
	struct buf path = { 0 };
	bool external = false;

	if (disk_path(context, device, &path)) {
		const struct text disk = { (const char *)path.data, path.len };
		char file[PATH_MAX];
		char s[16];

		for (size_t i = 0; i + 4 <= disk.len; i++)
			external = external || memcmp(disk.s + i, "/usb", 4) == 0;
		snprintf(file, sizeof(file), "%.*s/removable", (int)disk.len, disk.s);
		external = external || text_equal(read_small(file, s, sizeof(s)), TEXT("1"));
		// A card in the reader of a laptop does not count as removable, but tells what it is. (A built-in one is "MMC".)
		snprintf(file, sizeof(file), "%.*s/device/type", (int)disk.len, disk.s);
		external = external || text_equal(read_small(file, s, sizeof(s)), TEXT("SD"));
	}
	buf_free(&path);
	return external;
}

static const struct disks this_computer = { disk_path, is_external, NULL };

static bool read_mounts(struct mounts *m)
{
	const int fd = open("/proc/self/mountinfo", O_RDONLY | O_CLOEXEC);
	struct buf info = { 0 };
	ssize_t n = 1;
	bool done;

	while (fd >= 0 && n > 0 && !info.failed) {
		char part[4096];

		n = read(fd, part, sizeof(part));
		if (n > 0)
			buf_add(&info, part, (size_t)n);
		else if (n < 0 && errno == EINTR)
			n = 1;
	}
	if (fd >= 0)
		close(fd);
	done = !info.failed && mounts_read(m, (struct text){ (const char *)info.data, info.len });
	buf_free(&info);
	return done;
}

bool drives_find(struct usb_drives *d)
{
	if (!read_mounts(&d->mounts))
		return false;
	mounts_drives(&d->mounts, &this_computer, &d->drives);
	mounts_folders(&d->mounts, &d->folders);
	return !d->drives.failed && !d->folders.failed;
}

void drives_free(struct usb_drives *d)
{
	mounts_free(&d->mounts);
	buf_free(&d->drives);
	buf_free(&d->folders);
}

static void say(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

static bool unmount(struct text device, struct buf *error)
{
	struct buf name = { 0 };
	struct buf said = { 0 };
	int status;

	buf_add(&name, device.s, device.len);
	buf_add_u8(&name, 0);
	if (name.failed) {
		buf_free(&name);
		say(error, "out of memory");
		return false;
	}
	status = run_program((const char *const[]){ "udisksctl", "unmount", "--no-user-interaction", "-b", (const char *)name.data, NULL }, NULL, &said);
	if (status < 0) {
		say(error, errno == ENOENT ? "udisksctl was not found (package udisks2)" : strerror(errno));
	} else if (status) {
		const struct text why = text_trim((struct text){ (const char *)said.data, said.len });

		buf_add(error, device.s, device.len);
		say(error, ": ");
		buf_add_utf8_lossy(error, (const uint8_t *)why.s, why.len);
	}
	buf_free(&name);
	buf_free(&said);
	return status == 0;
}

bool drives_eject(struct text root, struct buf *error)
{
	struct mounts m = { 0 };
	struct buf devices = { 0 };
	bool done = read_mounts(&m);

	if (done)
		mounts_to_unmount(&m, root, &this_computer, &devices);
	if (!done || devices.failed) {
		say(error, "out of memory");
		done = false;
	} else if (!devices.len) {
		say(error, "it is no longer mounted");
		done = false;
	}
	for (size_t i = 0; done && i < devices.len / sizeof(struct text); i++)
		done = unmount(((const struct text *)(const void *)devices.data)[i], error);
	buf_free(&devices);
	mounts_free(&m);
	return done;
}
