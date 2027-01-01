// Packs of samples: their XML, unpacking them, and packs that are wrong.

#define _GNU_SOURCE

#include <dirent.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "../src/pack.h"
#include "../src/zip.h"

static int failures;
static struct buf error;
static char root[] = "/tmp/recordbox-pack-XXXXXX";

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static const char *in(const char *name)
{
	static char path[64][300];
	static int next;

	next = (next + 1) % 64;
	snprintf(path[next], sizeof(path[next]), "%s/%s", root, name);
	return path[next];
}

static bool there(const char *name)
{
	struct stat s;

	return lstat(in(name), &s) == 0;
}

static bool has(const char *name, const char *what)
{
	char s[200] = "";
	FILE *f = fopen(in(name), "r");
	const size_t n = f ? fread(s, 1, sizeof(s) - 1, f) : 0;

	if (f)
		fclose(f);
	return f && n == strlen(what) && strcmp(s, what) == 0;
}

static bool put(const char *name, const char *what)
{
	FILE *f = fopen(in(name), "w");

	return f && fputs(what, f) >= 0 && fclose(f) == 0;
}

static bool says(const char *part)
{
	bool found;

	buf_add(&error, "", 1);
	found = error.data && strstr((const char *)error.data, part);
	if (!found)
		printf("it says: %s\n", (const char *)error.data);
	error.len = 0;
	return found;
}

static void test_xml(void)
{
	static const char xml[] = "<?xml version='1.0'?>\n<!-- <TRACKS><TRACK id=\"9\" location=\"no.wav\"/> --><SAMPLER_PACK>\n <TRACKS num=\"5\">"
		"<TRACK id=\"1\" location=\"A/one &amp;lt; &#233;&#xE9; &nope; &#0;.wav\" mode=\"0\"/><TRACK location='A/a > b \"c\".wav'\n id = \"+007\" mode=\"1\" bpm=\"0127.50\" />"
		"<TRACK id=\"x\" location=\"no\"/><TRACK id=\"3\"/><TRACK id=\"-4\" location=\"\" mode=\"z\" bpm=\"fast\" id=\"5\"/></TRACKS>"
		"<LISTS><LIST name=\"P id='8'\" attr=\"3\" seq=\"2\"><LIST name=\"A\" ><TRACK key=\"2\"/><TRACK/><LIST name=\"empty\"/><TRACK key=\"1\"/></LIST ><TRACK key=\"7\"/></LIST></LIST>"
		"<LIST/><TRACK key=\"7\"/></LISTS></SAMPLE_PACK> <TRACK key=\"7";
	struct pack p = { 0 };

	CHECK(pack_read_list(TEXT(xml), &p) && p.track_count == 3 && p.list_count == 4 && p.member_count == 3);
	CHECK(text_equal(p.tracks[0].location, TEXT("A/one &lt; \xc3\xa9\xc3\xa9 &nope; &#0;.wav")) && p.tracks[0].id == 1 && !p.tracks[0].has_bpm);
	CHECK(text_equal(p.tracks[1].location, TEXT("A/a > b \"c\".wav")) && p.tracks[1].id == 7 && p.tracks[1].mode == 1 && p.tracks[1].has_bpm && p.tracks[1].bpm == 127.5);
	CHECK(p.tracks[2].id == -4 && p.tracks[2].location.len == 0 && p.tracks[2].mode == 0 && !p.tracks[2].has_bpm);
	CHECK(text_equal(p.lists[0].name, TEXT("P id='8'")) && p.lists[0].attr == 3 && p.lists[0].seq == 2 && p.lists[0].parent == -1);
	CHECK(text_equal(p.lists[1].name, TEXT("A")) && p.lists[1].attr == 2 && p.lists[1].parent == 0 && p.lists[2].parent == 1 && p.lists[3].parent == -1);
	CHECK(p.members[0].list == 1 && p.members[0].track == 2 && p.members[1].list == 1 && p.members[1].track == 1 && p.members[2].list == 0);
	pack_free(&p);
	CHECK(pack_read_list(TEXT(""), &p) && p.track_count == 0);
	pack_free(&p);
	// Cut off anywhere, and with other characters in it: no fault. (The sanitizers look.)
	for (size_t i = 0; i < sizeof(xml); i++) {
		static const char with[] = "<>\"'/&;= \xff";
		char *copy = malloc(i + 1);

		memcpy(copy, xml, i);
		CHECK(pack_read_list((struct text){ copy, i }, &p));
		pack_free(&p);
		for (size_t w = 0; i && w < sizeof(with); w++) {
			char whole[sizeof(xml)];

			memcpy(whole, xml, sizeof(xml));
			whole[i - 1] = with[w];
			CHECK(pack_read_list((struct text){ whole, sizeof(xml) - 1 }, &p));
			pack_free(&p);
		}
		free(copy);
	}
}

static bool add(struct zip_writer *w, const char *name, const char *what)
{
	return zip_begin(w, of(name)) && zip_add(w, what, strlen(what)) && zip_end(w);
}

#define LISTS "</TRACKS><LISTS><LIST name=\"P\" attr=\"3\"><LIST name=\"K\"><TRACK key=\"2\"/></LIST></LIST></LISTS>"

// A pack with these tracks in its XML.
static bool pack(const char *name, const char *tracks, const char *b)
{
	struct zip_writer w;
	char xml[2000];
	bool done;

	snprintf(xml, sizeof(xml), "<TRACKS>%s" LISTS, tracks);
	done = zip_create(&w, in(name)) && add(&w, "sampler_pack.xml", xml) && add(&w, "Kit/a.wav", "sample a") && add(&w, "Kit\\deep\\b.wav", b) && add(&w, "Kit/c.mp3", "sample c")
		&& add(&w, "Kit/extra.wav", "not in the list") && add(&w, "Anlz/00002.DAT", "grid of 2") && add(&w, "Anlz/00001.DAT", "grid of 1") && zip_finish(&w);
	zip_close_writer(&w);
	return done;
}

#define A "<TRACK id=\"1\" location=\"Kit/a.wav\"/>"
#define B2 "<TRACK id=\"2\" location=\"Kit\\deep\\b.wav\"/>"
#define C3 "<TRACK id=\"3\" location=\"Kit/c.mp3\"/>"
#define GONE "<TRACK id=\"4\" location=\"Kit/gone.wav\"/>"

static void test_own_folder(void)
{
	struct pack p = { 0 };
	struct buf path = { 0 };

	CHECK(pack("My pack.v2.spp", A B2 GONE C3 "<TRACK id=\"5\" location=\"Kit/a.wav\"/>", "sample b"));
	CHECK(pack_unpack(of(in("My pack.v2.spp")), of(in("new/Packs")), true, &p, &error) && error.len == 0);
	CHECK(p.track_count == 4 && p.tracks[2].id == 3 && p.tracks[3].id == 5 && p.list_count == 2 && p.member_count == 1);
	CHECK(text_equal(p.tracks[0].grid, TEXT("grid of 1")) && text_equal(p.tracks[1].grid, TEXT("grid of 2")) && p.tracks[2].grid.len == 0 && p.tracks[3].grid.len == 0);
	CHECK(strcmp((const char *)p.folder.data, in("new/Packs/My pack.v2")) == 0 && text_equal(p.tracks[1].location, TEXT("Kit/deep/b.wav")));
	CHECK(has("new/Packs/My pack.v2/Kit/a.wav", "sample a") && has("new/Packs/My pack.v2/Kit/deep/b.wav", "sample b") && has("new/Packs/My pack.v2/Kit/c.mp3", "sample c"));
	CHECK(!there("new/Packs/My pack.v2/Kit/extra.wav") && !there("new/Packs/My pack.v2/Anlz") && !there("new/Packs/My pack.v2/sampler_pack.xml"));
	pack_free(&p);
	CHECK(pack_unpack(of(in("My pack.v2.spp")), of(in("new/Packs")), true, &p, &error) && there("new/Packs/My pack.v2(1)/Kit/a.wav"));
	pack_free(&p);

	CHECK(pack_sample_path(of(in("new/Packs/My pack.v2")), TEXT("Kit/a.wav"), &path) && strcmp((const char *)path.data, in("new/Packs/My pack.v2/Kit/a.wav")) == 0);
	CHECK(!pack_sample_path(of(in("new/Packs/My pack.v2")), TEXT("Kit/gone.wav"), &path) && !pack_sample_path(of(in("new/Packs/My pack.v2")), TEXT("Kit/deep"), &path));
	CHECK(!pack_sample_path(of(in("new/Packs/My pack.v2")), TEXT("Kit/../Kit/a.wav"), &path) && !pack_sample_path(of(in("new/Packs/My pack.v2")), TEXT("/Kit/a.wav"), &path));
	CHECK(symlink(in("new/Packs/My pack.v2/Kit"), in("new/Packs/My pack.v2/Link")) == 0 && !pack_sample_path(of(in("new/Packs/My pack.v2")), TEXT("Link/a.wav"), &path));
	buf_free(&path);
}

static void test_same_folder(void)
{
	struct pack p = { 0 };

	CHECK(mkdir(in("kit"), 0777) == 0 && mkdir(in("kit/Kit"), 0777) == 0 && put("kit/Kit/a.wav", "edit by "));
	CHECK(pack_unpack(of(in("My pack.v2.spp")), of(in("kit")), false, &p, &error) && error.len == 0);
	// Only the .wav files. That of the user stays, and has no grid any more.
	CHECK(p.track_count == 3 && p.tracks[0].grid.len == 0 && text_equal(p.tracks[1].grid, TEXT("grid of 2")) && has("kit/Kit/a.wav", "edit by ") && has("kit/Kit/deep/b.wav", "sample b") && !there("kit/Kit/c.mp3"));
	pack_free(&p);
	CHECK(unlink(in("kit/Kit/a.wav")) == 0 && put("kit/Kit/deep/b.wav", "longer than it was"));
	CHECK(pack_unpack(of(in("My pack.v2.spp")), of(in("kit")), false, &p, &error) && p.track_count == 3 && p.tracks[0].grid.len == 9 && p.tracks[1].grid.len == 0);
	CHECK(has("kit/Kit/a.wav", "sample a") && has("kit/Kit/deep/b.wav", "longer than it was"));
	pack_free(&p);
}

static bool refused(const char *name, const char *why)
{
	struct pack p = { 0 };
	const bool failed = !pack_unpack(of(in(name)), of(in("bad")), true, &p, &error);
	const bool nothing = rmdir(in("bad")) == 0 || !there("bad");

	pack_free(&p);
	return says(why) && failed && nothing;
}

static void test_refused(void)
{
	struct pack p = { 0 };
	struct zip_writer w;
	FILE *f;
	char data[3000];
	size_t len;
	char *at;

	CHECK(refused("nothing.spp", "No such file") && put("x.spp", "no zip") && refused("x.spp", "not a pack"));
	CHECK(zip_create(&w, in("x.spp")) && add(&w, "a.wav", "a") && zip_finish(&w));
	zip_close_writer(&w);
	CHECK(refused("x.spp", "Missing or damaged sampler_pack.xml"));
	CHECK(pack("x.spp", "", "b") && refused("x.spp", "holds no samples"));
	CHECK(pack("x.spp", GONE, "b") && refused("x.spp", "No listed sample"));
	CHECK(pack("x.spp", A "<TRACK id=\"2\" location=\"../a.wav\"/>", "b") && refused("x.spp", "Invalid sample location"));
	CHECK(pack("x.spp", A "<TRACK id=\"2\" location=\"Kit/run.sh\"/>", "b") && refused("x.spp", "Invalid sample location"));
	// A damaged one: what was unpacked before it goes again, but not what was there.
	CHECK(pack("x.spp", A B2 C3, "sample b is this") && (f = fopen(in("x.spp"), "r+")) != NULL);
	len = fread(data, 1, sizeof(data), f);
	at = memmem(data, len, "sample b is this", 16);
	CHECK(at && fseek(f, (long)(at - data), SEEK_SET) == 0 && fputc('X', f) == 'X' && fclose(f) == 0);
	CHECK(refused("x.spp", "Importing Kit/deep/b.wav: it is damaged"));
	CHECK(!pack_unpack(of(in("x.spp")), of(in("other")), false, &p, &error) && has("other/Kit/a.wav", "sample a") && !there("other/Kit/deep/b.wav") && !there("other/Kit/deep/b.wav.partial0"));
	error.len = 0;
	pack_free(&p);
	// A link in the folder is not followed.
	CHECK(mkdir(in("linked"), 0777) == 0 && mkdir(in("aside"), 0777) == 0 && symlink(in("aside"), in("linked/Kit")) == 0);
	CHECK(!pack_unpack(of(in("My pack.v2.spp")), of(in("linked")), false, &p, &error) && !there("aside/a.wav") && says("Kit/a.wav"));
	pack_free(&p);
	// Nor is a file made a folder.
	CHECK(!pack_unpack(of(in("My pack.v2.spp")), of(in("x.spp")), true, &p, &error) && says("could not make") && there("x.spp"));
	pack_free(&p);
}

static void remove_all(const char *path)
{
	DIR *d = opendir(path);

	if (d) {
		for (const struct dirent *e; (e = readdir(d));) {
			char next[600];

			if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0)
				continue;
			snprintf(next, sizeof(next), "%s/%s", path, e->d_name);
			if (unlink(next) != 0)
				remove_all(next);
		}
		closedir(d);
		rmdir(path);
	}
}

int main(void)
{
	if (!mkdtemp(root))
		return 1;
	test_xml();
	test_own_folder();
	test_same_folder();
	test_refused();
	remove_all(root);
	buf_free(&error);
	printf("%s (packs of samples)\n", failures ? "failed" : "ok");
	return failures != 0;
}
