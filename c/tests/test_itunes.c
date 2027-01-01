// The library of iTunes

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/itunes.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool is(struct text t, const char *s)
{
	return text_equal(t, (struct text){ s, strlen(s) });
}

static bool read(const char *s, size_t len, struct itunes *l, struct buf *error)
{
	char *const copy = malloc(len + 1);
	bool done;

	// (In memory of just that size, for the sanitizers.)
	memcpy(copy, s, len);
	error->len = 0;
	done = itunes_read((struct text){ copy, len }, l, error);
	free(copy);
	return done;
}

static const char file[] =
	"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple Computer//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n"
	"<plist version=\"1.0\">\n<dict>\n<key>Major Version</key><integer>1</integer>\n<key>Features</key><dict><key>a</key><array><dict/><true/></array></dict>\n<key>Tracks</key>\n<dict>\n"
	"<key>101</key><dict><key>Track ID</key><integer>101</integer><key>Name</key><string>Tom &amp; <!-- x -->Jerry &#8211; <![CDATA[<Dub> &amp;]]></string><key>Artist</key><string>Ann</string>"
	"<key>Total Time</key><integer>321500</integer><key>BPM</key><integer>126</integer><key>Year</key><integer>2021</integer><key>Rating</key><integer>80</integer><key>Location</key><string>file:///M/Tom%20%26%20Jerry.mp3</string></dict>\n"
	"<key>102</key><dict><key>Track ID</key><integer>102</integer><key>Kind</key><string>MPEG-4 Video file</string><key>Location</key><string>file:///M/v.mp4</string></dict>\n"
	"<key>103</key><dict><key>Track ID</key><integer>103</integer><key>Track Type</key><string>URL</string><key>Location</key><string>file:///M/r</string></dict>\n"
	"<key>104</key><dict><key>Track ID</key><integer>104</integer><key>Podcast</key><true/><key>Location</key><string>file:///M/p</string></dict>\n"
	"<key>105</key><dict><key>Track ID</key><integer>105</integer><key>Name</key><string>Cloud</string></dict>\n"
	"<key>7</key><dict><key>Track ID</key><integer>7</integer><key>Name</key><string/><key>Rating</key><integer>999</integer><key>BPM</key><real>99.9</real><key>Location</key><string>file://localhost/M/b.mp3</string></dict>\n"
	"</dict>\n<key>Playlists</key>\n<array>\n"
	"<dict><key>Name</key><string>Library</string><key>Master</key><true/><key>Playlist Items</key><array><dict><key>Track ID</key><integer>7</integer></dict></array></dict>\n"
	"<dict><key>Name</key><string>Music</string><key>Distinguished Kind</key><integer>4</integer></dict>\n"
	"<dict><key>Name</key><string>Hidden</string><key>Visible</key><false/></dict>\n"
	"<dict><key>Name</key><string>In it</string><key>Playlist Persistent ID</key><string>A1</string><key>Parent Persistent ID</key><string>F1</string><key>Playlist Items</key><array>"
	"<dict><key>Track ID</key><integer>7</integer></dict><dict><key>Track ID</key><integer>102</integer></dict><dict><key>Track ID</key><integer>101</integer></dict><dict><key>Track ID</key><integer>7</integer></dict></array></dict>\n"
	"<dict><key>Name</key><string>Folder</string><key>Playlist Persistent ID</key><string>F1</string><key>Folder</key><true/><key>Playlist Items</key><array><dict><key>Track ID</key><integer>7</integer></dict></array></dict>\n"
	"<dict><key>Name</key><string>Lost</string><key>Parent Persistent ID</key><string>ZZ</string><key>Playlist Items</key><array/></dict>\n"
	"</array>\n</dict>\n</plist>\n";

int main(void)
{
	static const char *const wrong[] = {
		"", "x", "<a/>", "<plist/>", "<plist></plist>", "<plist><dict/></plist>", "<plist><array/></plist>", "<plist><dict><key>Tracks</key></dict></plist>", "<plist><dict><string>x</string></dict></plist>",
		"<plist><dict><key>Tracks</key><other/></dict></plist>", "<plist><dict><key>Tracks</key><dict><key>1</key><string>a<b/></string></dict></dict></plist>", "<plist><dict><key>Tracks</key><string>x</string></dict></plist>",
	};
	struct itunes l = { 0 };
	struct buf error = { 0 };
	size_t last;

	CHECK(read(file, sizeof(file) - 1, &l, &error) && l.track_count == 2 && l.list_count == 3);
	if (l.track_count == 2 && l.list_count == 3) {
		const struct itunes_track *const t = l.tracks;
		const struct itunes_list *const p = l.lists;

		CHECK(is(t[0].path, "/M/Tom & Jerry.mp3") && is(t[0].title, "Tom & Jerry \xe2\x80\x93 <Dub> &amp;") && is(t[0].artist, "Ann") && t[0].bpm == 126 && t[0].ms == 321500 && t[0].year == 2021 && t[0].rating == 4);
		CHECK(is(t[1].path, "/M/b.mp3") && is(t[1].title, "") && t[1].rating == 5 && t[1].bpm == 99);
		CHECK(is(p[0].name, "In it") && !p[0].folder && p[0].parent == 1 && p[0].count == 3 && p[0].tracks[0] == 1 && p[0].tracks[1] == 0 && p[0].tracks[2] == 1);
		CHECK(is(p[1].name, "Folder") && p[1].folder && p[1].parent == -1 && p[1].count == 0 && is(p[2].name, "Lost") && p[2].parent == -1 && p[2].count == 0);
	}
	itunes_free(&l);
	// One that is cut off is not taken in part. (What is behind the dictionary does not matter.)
	last = sizeof(file) - 1 - strlen("</dict>\n</plist>\n");
	for (size_t i = 0; i < last; i++) {
		if (read(file, i, &l, &error) || !error.len) {
			printf("cut off at %zu: taken\n", i);
			failures++;
		}
		itunes_free(&l);
	}
	for (size_t i = 0; i < sizeof(wrong) / sizeof(wrong[0]); i++) {
		if (read(wrong[i], strlen(wrong[i]), &l, &error) || !error.len) {
			printf("taken: %s\n", wrong[i]);
			failures++;
		}
		itunes_free(&l);
	}
	buf_free(&error);
	printf("%s (iTunes)\n", failures ? "failed" : "ok");
	return failures != 0;
}
