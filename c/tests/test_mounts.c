// The drives that are mounted, other programs, and the desktop

#define _GNU_SOURCE

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "../src/desktop.h"
#include "../src/mounts.h"
#include "../src/run.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static const char info[] =
	"28 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw\n"
	"30 28 259:1 / /boot/efi rw,relatime shared:2 - vfat /dev/nvme0n1p1 rw,fmask=0077\n"
	"36 28 8:17 / /media/dj/MY\\040USB rw,nosuid,nodev shared:3 master:4 - vfat /dev/sdb1 rw,uid=1000,errors=remount-ro\n"
	"37 28 8:18 / /run/media/dj/SECOND rw,nosuid - exfat /dev/sdb2 rw,uid=1000\n"
	"38 28 8:33 / /media/dj/DAMAGED rw,nosuid - vfat /dev/sdc1 ro,uid=1000,errors=remount-ro\n"
	"39 28 8:49 / /media/dj/Backup rw,nosuid - ext4 /dev/sdd1 rw\n"
	"not a mount\n\n"
	"40 28 8:65 / /mnt/stick rw - vfat /dev/sde1 rw\n"
	"41 28 259:3 / /mnt/data rw - vfat /dev/nvme0n1p3 rw\n"
	"42 28 8:17 / /home/dj/same rw - vfat /dev/sdb1 rw\n"
	"43 28 8:81 / /media/dj/Mac rw - hfsplus /dev/sdf1 rw\n"
	"44 28 8:81 / /media/dj/Mac rw - hfsplus /dev/sdf1 rw\n"
	"45 28 8:97 / /mediafiles rw - exfat /dev/sdg1 rw";

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static bool test_path(void *context, struct text device, struct buf *out)
{
	(void)context;
	if (text_equal(device, TEXT("8:17")) || text_equal(device, TEXT("8:18")))
		device = TEXT("sdb");
	buf_add(out, device.s, device.len);
	return !out->failed;
}

static bool test_external(void *context, struct text device)
{
	(void)context;
	return text_starts_with(device, TEXT("8:")) && !text_equal(device, TEXT("8:97"));
}

static const struct disks disks = { test_path, test_external, NULL };

static bool is(const struct buf *list, size_t size, const char *wanted)
{
	char got[1024] = "";
	size_t n = 0;

	for (size_t i = 0; i * size < list->len; i++) {
		const struct text *const t = (const struct text *)(const void *)(list->data + i * size);

		for (size_t k = 0; k < size / sizeof(*t); k++)
			n += (size_t)snprintf(got + n, sizeof(got) - n, "%.*s%s", (int)t[k].len, t[k].s, k + 1 < size / sizeof(*t) ? "|" : "\n");
	}
	if (strcmp(got, wanted) == 0)
		return true;
	printf("got\n%s", got);
	return false;
}

static void test_mounts(void)
{
	struct mounts m = { 0 };
	struct buf out = { 0 };

	CHECK(mounts_read(&m, of(info)) && m.count == 12);
	mounts_drives(&m, &disks, &out);
	CHECK(is(&out, sizeof(struct usb_drive), "/media/dj/MY USB|MY USB|msdos\n/run/media/dj/SECOND|SECOND|exfat\n/mnt/stick|stick|msdos\n/media/dj/Mac|Mac|hfs\n"));
	out.len = 0;
	mounts_folders(&m, &out);
	CHECK(is(&out, sizeof(struct text), "/media/dj/Backup\n/media/dj/DAMAGED\n/media/dj/MY USB\n/media/dj/Mac\n/mnt/data\n/mnt/stick\n/run/media/dj/SECOND\n"));
	out.len = 0;
	mounts_to_unmount(&m, of("/media/dj/MY USB"), &disks, &out);
	CHECK(is(&out, sizeof(struct text), "/dev/sdb1\n/dev/sdb2\n"));
	out.len = 0;
	mounts_to_unmount(&m, of("/mnt/stick"), &disks, &out);
	CHECK(is(&out, sizeof(struct text), "/dev/sde1\n"));
	out.len = 0;
	mounts_to_unmount(&m, of("/media/dj/GONE"), &disks, &out);
	CHECK(out.len == 0);
	mounts_free(&m);
	// Names with other signs, and one that ends within one
	CHECK(mounts_read(&m, of("1 2 8:1 / /media/a\\040b\\134c\\011 rw - vfat /dev/x\\04 rw\n1 2 8:2 / / rw - vfat")) && m.count == 1 && text_equal(m.list[0].point, of("/media/a b\\c\t")) && text_equal(m.list[0].source, of("/dev/x\\04")));
	mounts_free(&m);
	// Cut off anywhere, in memory of just that size
	for (size_t i = 0; i < sizeof(info); i++) {
		char *const copy = malloc(i + 1);

		memcpy(copy, info, i);
		CHECK(mounts_read(&m, (struct text){ copy, i }));
		free(copy);
		mounts_free(&m);
	}
	buf_free(&out);
}

static bool said(const struct buf *b, const char *wanted)
{
	return text_equal((struct text){ (const char *)b->data, b->len }, of(wanted));
}

static void test_run(void)
{
	struct buf out = { 0 };
	struct buf error = { 0 };

	CHECK(run_program((const char *const[]){ "sh", "-c", "printf 'a b'; printf 'c' >&2; exit 3", NULL }, &out, &error) == 3 && said(&out, "a b") && said(&error, "c"));
	CHECK(run_program((const char *const[]){ "sh", "-c", "printf x; printf y >&2; read A; exit $?", NULL }, NULL, NULL) == 1);
	CHECK(run_program((const char *const[]){ "sh", "-c", "kill -9 $$", NULL }, NULL, NULL) == 128 + 9);
	CHECK(run_program((const char *const[]){ "there-is-no-such-program", NULL }, &out, NULL) == -1 && errno == ENOENT);
	// More than fits in a pipe, to both of them at once
	out.len = 0;
	error.len = 0;
	CHECK(run_program((const char *const[]){ "sh", "-c", "head -c 300000 /dev/zero >&2; head -c 300000 /dev/zero", NULL }, &out, &error) == 0 && out.len == 300000 && error.len == 300000);
	buf_free(&out);
	buf_free(&error);
}

// A program that is found before the real one
static void program(const char *folder, const char *name, const char *text)
{
	char path[512];
	FILE *f;

	snprintf(path, sizeof(path), "%s/%s", folder, name);
	f = fopen(path, "w");
	CHECK(f != NULL);
	if (!f)
		return;
	fprintf(f, "#!/bin/sh\n%s\n", text);
	fclose(f);
	CHECK(chmod(path, 0700) == 0);
}

static void test_desktop(void)
{
	static const char *const names[] = { "xdg-open", "gdbus", "gsettings", "fc-match", "said" };
	char folder[] = "/tmp/rbx_desktop_XXXXXX";
	char path[1024];
	struct buf out = { 0 };
	unsigned number = 9;

	CHECK(mkdtemp(folder) != NULL);
	snprintf(path, sizeof(path), "%s:/usr/bin:/bin", folder);
	setenv("PATH", path, 1);
	setenv("SAID", folder, 1);
	program(folder, "xdg-open", "printf '%s' \"$1\" > \"$SAID/said\"");
	program(folder, "gdbus", "exit 1");
	program(folder, "gsettings", "if [ \"$3\" = a ]; then printf \"'prefer-dark'\\n\"; else exit 1; fi");
	program(folder, "fc-match", "printf '/fonts/A b.ttc\\n65538\\nOther,Arimo'");
	CHECK(desktop_show("/a b/c.mp3"));
	CHECK(run_program((const char *const[]){ "sh", "-c", "cat \"$SAID/said\"", NULL }, &out, NULL) == 0 && said(&out, "/a b"));
	out.len = 0;
	CHECK(desktop_show("/c.mp3") && run_program((const char *const[]){ "sh", "-c", "cat \"$SAID/said\"", NULL }, &out, NULL) == 0 && said(&out, "/"));
	program(folder, "gdbus", "for A; do printf '%s|' \"$A\"; done > \"$SAID/said\"");
	out.len = 0;
	CHECK(desktop_show("/It's \xc3\xbc.mp3") && run_program((const char *const[]){ "sh", "-c", "cat \"$SAID/said\"", NULL }, &out, NULL) == 0);
	CHECK(said(&out, "call|--session|--timeout|5|--dest|org.freedesktop.FileManager1|--object-path|/org/freedesktop/FileManager1|--method|org.freedesktop.FileManager1.ShowItems|['file:///It%27s%20%C3%BC.mp3']||"));
	out.len = 0;
	CHECK(desktop_setting(&out, "a") && said(&out, "prefer-dark") && !desktop_setting(&out, "b"));
	out.len = 0;
	CHECK(desktop_font(&out, "x", "", &number) && number == 2 && strcmp((const char *)out.data, "/fonts/A b.ttc") == 0);
	CHECK(desktop_font(&out, "x", "Arial,Arimo", &number) && !desktop_font(&out, "x", "Arial,Ari", &number));
	out.len = 0;
	desktop_address(&out, of("/music/a-b_c~50%.mp3"));
	CHECK(said(&out, "file:///music/a-b_c~50%25.mp3"));
	out.len = 0;
	CHECK(desktop_computer(&out) && out.len);
	for (size_t i = 0; i < sizeof(names) / sizeof(names[0]); i++) {
		snprintf(path, sizeof(path), "%s/%s", folder, names[i]);
		unlink(path);
	}
	CHECK(rmdir(folder) == 0);
	buf_free(&out);
}

int main(void)
{
	struct usb_drives d = { 0 };
	struct buf error = { 0 };

	test_mounts();
	test_run();
	test_desktop();
	// Those of this computer, whatever they are
	CHECK(drives_find(&d) && d.mounts.count);
	drives_free(&d);
	CHECK(!drives_eject(of("/no/such/folder"), &error) && said(&error, "it is no longer mounted"));
	buf_free(&error);
	printf("%s (drives and the desktop)\n", failures ? "failed" : "ok");
	return failures != 0;
}
