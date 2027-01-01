// XML: elements and attributes, and the file of a whole collection, read and written.

#define _GNU_SOURCE

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/collection.h"
#include "../src/xml.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool is(struct text t, const char *s)
{
	return text_equal(t, (struct text){ s, strlen(s) });
}

// What the reader gives, as one text: +open[name=value;] !empty[] -close, and ? where it is wrong.
static void tell(const char *s, size_t len, struct buf *out)
{
	struct xml x = { 0 };
	enum xml_event e;

	out->len = 0;
	CHECK(xml_start(&x, (struct text){ s, len }));
	while ((e = xml_next(&x)) != XML_END && e != XML_WRONG) {
		buf_add_u8(out, (uint8_t)" +!-"[e]);
		buf_add(out, x.name.s, x.name.len);
		if (e == XML_CLOSE)
			continue;
		xml_read_attributes(&x);
		for (size_t i = 0; i < x.attribute_count; i++) {
			buf_add(out, i ? ";" : "[", 1);
			buf_add(out, x.attributes[i].name.s, x.attributes[i].name.len);
			buf_add_u8(out, '=');
			buf_add(out, x.attributes[i].value.s, x.attributes[i].value.len);
		}
		if (x.attribute_count)
			buf_add_u8(out, ']');
	}
	for (size_t i = 0; i < x.wrong; i++)
		buf_add_u8(out, '*');
	if (e == XML_WRONG) {
		buf_add_u8(out, '?');
		buf_add(out, x.error.data, x.error.len);
		CHECK(xml_next(&x) == XML_WRONG);
	}
	buf_add_u8(out, 0);
	xml_free(&x);
}

static void test_reading(void)
{
	static const struct { const char *xml; const char *told; } cases[] = {
		{ "", "" }, { "text", "" }, { "\xef\xbb\xbf<?xml version=\"1.0\"?><a/>", "!a" },
		{ "<a x=\"1\"  y = '\"2>'><b\n/>t</a >", "+a[x=1;y=\"2>]!b-a" },
		{ "<!DOCTYPE a [ <!ELEMENT b \"]>\"> <!-- ]> --> ]><!-- <b> --><![CDATA[<c>]]><a></a>", "+a-a" },
		{ "<a x=\"&lt;&amp;lt;&#233;&#xE9;&#x1F600;&quot;&apos;&gt;\"/>", "!a[x=<&lt;\xc3\xa9\xc3\xa9\xf0\x9f\x98\x80\"'>]" },
		{ "<a x=\"&no; & &#0; &#xD800; &#1114112; &amp;\"/>", "!a[x=&no; & &#0; &#xD800; &#1114112; &]*" },
		{ "<!DOCTYPE a [ <?x ]> ?> ]><a/>", "!a" },
		{ "<a b c=\"1\" d=2 c=\"3\" e=\"4\" f=/>", "!a[c=1;e=4]****" },
		{ "<a>\n</b>", "+a?</a> is missing (line 2)" }, { "</a>", "?</a> closes nothing (line 1)" },
		{ "<?>x?><a/>", "?this has no end: <?>x?><a/> (line 1)" }, { "<? x?>", "?this has no end: <? x?> (line 1)" },
		{ "<a x=\"1>", "?this has no end: <a x=\"1> (line 1)" }, { "<a/>\n\n<!-- x", "!a?this has no end: <!-- x (line 3)" }, { "<", "?this has no end: < (line 1)" }, { "<!x>", "?this has no end: <!x> (line 1)" },
	};
	struct buf out = { 0 };

	for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
		tell(cases[i].xml, strlen(cases[i].xml), &out);
		if (strcmp((const char *)out.data, cases[i].told) != 0) {
			printf("%s\n  gives %s\n", cases[i].xml, (const char *)out.data);
			failures++;
		}
		// Cut off anywhere, in memory of just that size. (The sanitizers look.)
		for (size_t n = 0; n < strlen(cases[i].xml); n++) {
			char *const copy = malloc(n + 1);

			memcpy(copy, cases[i].xml, n);
			tell(copy, n, &out);
			free(copy);
		}
	}
	tell("<a\0b>", 5, &out);
	buf_free(&out);
}

static void test_writing_text(void)
{
	struct buf out = { 0 };

	xml_write_attribute(&out, TEXT("n"), TEXT("a<b>&\"'\n\r\t\x01\x1f\xef\xbf\xbe\xef\xbf\xbd\xc3\xa9"));
	CHECK(is((struct text){ (const char *)out.data, out.len }, " n=\"a&lt;b&gt;&amp;&quot;'&#10;&#13;&#9;\xef\xbf\xbd\xc3\xa9\""));
	out.len = 0;
	xml_write_text(&out, TEXT("\x02"));
	xml_write_text(&out, TEXT(""));
	CHECK(out.len == 0);
	collection_write_location(&out, TEXT("/a b/\xc3\xa9~%.mp3"));
	CHECK(is((struct text){ (const char *)out.data, out.len }, "file://localhost/a%20b/%C3%A9~%25.mp3"));
	buf_free(&out);
}

static bool location(const char *s, const char *path)
{
	struct buf out = { 0 };
	bool same;

	collection_read_location(&out, (struct text){ s, strlen(s) });
	same = is((struct text){ (const char *)out.data, out.len }, path);
	buf_free(&out);
	return same;
}

static void test_locations(void)
{
	CHECK(location("file://localhost/a%20b/%C3%A9%e9.mp3", "/a b/\xc3\xa9\xef\xbf\xbd.mp3") && location("file:///x%41", "/xA") && location("/x%4", "/x%4") && location("", ""));
	CHECK(location("/%a\xc3\xa9%+5%zz%", "/%a\xc3\xa9%+5%zz%"));
}

static const char file[] =
	"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DJ_PLAYLISTS Version=\"1.0.0\">\n  <PRODUCT Name=\"recordbox\" Version=\"1.0\" Company=\"\"/>\n  <COLLECTION Entries=\"2\">\n"
	"    <TRACK TrackID=\"7\" Name=\"A &amp; B\" New=\"x\">\n"
	"      <TEMPO Inizio=\"0.025\" Bpm=\"127.99\" Metro=\"4/4\" Battito=\"3\"/>\n"
	"      <POSITION_MARK Name=\"Drop\" Type=\"0\" Start=\"32.025\" Num=\"2\" Red=\"230\" Green=\"40\" Blue=\"0\"/>\n"
	"      <POSITION_MARK Name=\"\" Type=\"4\" Start=\"1.000\" End=\"2.875\" Num=\"-1\"/>\n"
	"      <LOAD At=\"1\"/>\n"
	"      <G><H a=\"&amp;\"/> t</G>\n"
	"    </TRACK>\n"
	"    <TRACK TrackID=\"8\">\n    </TRACK>\n"
	"  </COLLECTION>\n  <PLAYLISTS>\n    <NODE Type=\"0\" Name=\"ROOT\" Count=\"2\">\n"
	"      <NODE Type=\"0\" Name=\"F\" Count=\"1\">\n"
	"        <NODE Name=\"L\" Type=\"1\" KeyType=\"0\" Entries=\"2\">\n          <TRACK Key=\"8\"/>\n          <TRACK Key=\"7\"/>\n        </NODE>\n"
	"      </NODE>\n"
	"      <NODE Name=\"M\" Type=\"1\" KeyType=\"0\" Entries=\"0\">\n      </NODE>\n"
	"    </NODE>\n  </PLAYLISTS>\n</DJ_PLAYLISTS>\n";

static void test_collection(void)
{
	static const struct { enum collection_kind kind; int64_t parent; const char *text; size_t count; } wanted[] = {
		{ COLLECTION_TRACK, -1, "TRACK", 3 }, { COLLECTION_TEMPO, 0, "TEMPO", 4 }, { COLLECTION_MARK, 0, "POSITION_MARK", 7 }, { COLLECTION_MARK, 0, "POSITION_MARK", 5 },
		{ COLLECTION_OTHER, 0, "LOAD", 1 }, { COLLECTION_RAW, 0, "<G><H a=\"&amp;\"/> t</G>", 0 }, { COLLECTION_TRACK, -1, "TRACK", 1 },
		{ COLLECTION_NODE, -1, "NODE", 3 }, { COLLECTION_NODE, 7, "NODE", 3 }, { COLLECTION_NODE, 8, "NODE", 4 }, { COLLECTION_KEY, 9, "8", 0 }, { COLLECTION_KEY, 9, "7", 0 }, { COLLECTION_NODE, 7, "NODE", 4 },
	};
	const struct xml_attribute track[] = { { TEXT("Name"), TEXT("A & B") }, { TEXT("New"), TEXT("x") } };
	const struct xml_attribute load = { TEXT("At"), TEXT("1") };
	const struct collection_mark cue = { .name = TEXT("Drop"), .start = 32.025, .number = 2, .colored = true, .color = { 230, 40, 0 } };
	const struct collection_mark loop = { .start = 1, .end = 2.875, .number = -1, .loop = true };
	struct collection c = { 0 };
	struct buf out = { 0 };

	collection_write_start(&out, 2);
	collection_write_track(&out, TEXT("7"), track, 2);
	collection_write_tempo(&out, 25, 12799, 3);
	collection_write_mark(&out, &cue);
	collection_write_mark(&out, &loop);
	collection_write_element(&out, TEXT("LOAD"), &load, 1);
	collection_write_raw(&out, TEXT("<G><H a=\"&amp;\"/> t</G>"));
	collection_write_track_end(&out);
	collection_write_track(&out, TEXT("8"), NULL, 0);
	collection_write_track_end(&out);
	collection_write_playlists(&out, 2);
	collection_write_folder(&out, 0, TEXT("F"), 1);
	collection_write_list(&out, 1, TEXT("L"), 2);
	collection_write_key(&out, 1, TEXT("8"));
	collection_write_key(&out, 1, TEXT("7"));
	collection_write_node_end(&out, 1);
	collection_write_node_end(&out, 0);
	collection_write_list(&out, 0, TEXT("M"), 0);
	collection_write_node_end(&out, 0);
	collection_write_end(&out);
	CHECK(is((struct text){ (const char *)out.data, out.len }, file));
	out.len = 0;

	CHECK(collection_read(TEXT(file), &c, &out) && out.len == 0 && c.item_count == sizeof(wanted) / sizeof(wanted[0]) && c.wrong == 0 && is(c.entries, "2"));
	for (size_t i = 0; i < c.item_count; i++)
		CHECK(c.items[i].kind == wanted[i].kind && c.items[i].parent == wanted[i].parent && is(c.items[i].text, wanted[i].text) && c.items[i].count == wanted[i].count);
	CHECK(is(c.attributes[c.items[0].first + 1].name, "Name") && is(c.attributes[c.items[0].first + 1].value, "A & B") && is(c.attributes[c.items[9].first].value, "L"));
	collection_free(&c);

	// One that is cut off is refused, wherever that is. (Behind the last ">" is a line end.)
	for (size_t i = 0; i < sizeof(file) - 2; i++) {
		char *const copy = malloc(i + 1);

		memcpy(copy, file, i);
		CHECK(!collection_read((struct text){ copy, i }, &c, &out) && out.len > 0);
		collection_free(&c);
		out.len = 0;
		free(copy);
	}
	buf_free(&out);
}

static void test_depth(void)
{
	struct collection c = { 0 };
	struct buf xml = { 0 };
	struct buf error = { 0 };

	for (size_t depth = 256; depth <= 257; depth++) {
		xml.len = 0;
		for (size_t i = 0; i < depth; i++)
			buf_add(&xml, "<NODE>", 6);
		for (size_t i = 0; i < depth; i++)
			buf_add(&xml, "</NODE>", 7);
		CHECK(collection_read((struct text){ (const char *)xml.data, xml.len }, &c, &error) == (depth == 256));
		collection_free(&c);
	}
	CHECK(is((struct text){ (const char *)error.data, error.len }, "playlists are nested more than 256 levels deep"));
	buf_free(&xml);
	buf_free(&error);
}

int main(void)
{
	test_reading();
	test_writing_text();
	test_locations();
	test_collection();
	test_depth();
	printf("%s (XML)\n", failures ? "failed" : "ok");
	return failures != 0;
}
