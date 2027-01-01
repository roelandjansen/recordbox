// Numbers in JSON, and the beat grids and rules that the library keeps as JSON.

#define _GNU_SOURCE

#include <float.h>
#include <locale.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "../src/json.h"
#include "../src/stored.h"

static int failures;
static struct buf out;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static struct json from(const char *s)
{
	return (struct json){ (const uint8_t *)s, (const uint8_t *)s + strlen(s) };
}

// What was written since the last time.
static bool wrote(const char *s)
{
	const bool same = out.len == strlen(s) && memcmp(out.data, s, out.len) == 0;

	if (!same)
		printf("written: %.*s\n", (int)out.len, (const char *)out.data);
	out.len = 0;
	return same;
}

static bool number(double n, const char *s)
{
	json_write_number(&out, n);
	return wrote(s);
}

static bool single(float n, const char *s)
{
	json_write_float(&out, n);
	return wrote(s);
}

static uint64_t next(void)
{
	static uint64_t n = 88172645463325252;

	n ^= n << 13;
	n ^= n >> 7;
	n ^= n << 17;
	return n;
}

static void test_numbers(void)
{
	static const char *const bad[] = { "", "-", ".5", "1.", "1e", "1e+", "01", "+1", "nan", "1e999", "-1e99999999999", "null" };
	struct json in;
	double n;
	float f;

	CHECK(number(0, "0.0") && number(-0.0, "-0.0") && number(120, "120.0") && number(127.53, "127.53") && number(0.1, "0.1"));
	CHECK(number(1e15, "1000000000000000.0") && number(1e16, "1e+16") && number(1.5e300, "1.5e+300") && number(0.00001, "0.00001"));
	CHECK(number(0.000001, "1e-6") && number(1.25e-7, "1.25e-7") && number(DBL_TRUE_MIN, "5e-324") && number(DBL_MAX, "1.7976931348623157e+308"));
	CHECK(number(0.1 + 0.2, "0.30000000000000004") && number(-12345.678, "-12345.678") && number(DBL_MIN, "2.2250738585072014e-308"));
	CHECK(number((double)NAN, "null") && number((double)INFINITY, "null"));
	CHECK(single(0.1f, "0.1") && single(-3.3f, "-3.3") && single(1e12f, "1000000000000.0") && single(1e13f, "1e+13") && single(0.000001f, "0.000001"));
	CHECK(single(1e-7f, "1e-7") && single(FLT_TRUE_MIN, "1e-45") && single(FLT_MAX, "3.4028235e+38") && single(16777216, "16777216.0") && single(NAN, "null"));

	for (size_t i = 0; i < sizeof(bad) / sizeof(bad[0]); i++) {
		in = from(bad[i]);
		CHECK(!json_number(&in, &n) || !json_end(&in));
	}
	in = from(" 1.5e3 ,-2E-2,12,0.0000000000000000000000000000000000000000012e+42");
	CHECK(json_number(&in, &n) && n == 1500 && json_take(&in, ',') && json_number(&in, &n) && n == -0.02 && json_take(&in, ','));
	CHECK(json_number(&in, &n) && n == 12 && json_take(&in, ',') && json_number(&in, &n) && n == 1.2 && json_end(&in));
	in = from("1e0000000000001");
	CHECK(json_number(&in, &n) && n == 10);
	// Rounded once: by way of a double this is the one below.
	in = from("1.00000017881393432617187499");
	CHECK(json_float(&in, &f) && f == 1.00000011920928955078125f);
	in = from("1e39");
	CHECK(!json_float(&in, &f));
	in = from("null");
	CHECK(json_null(&in) && json_end(&in));

	// Any number comes back the same.
	for (int i = 0; i < 200000; i++) {
		const uint64_t bits = next();
		const uint32_t half = (uint32_t)(bits >> 7);
		double m;
		float g;

		memcpy(&n, &bits, sizeof(n));
		memcpy(&f, &half, sizeof(f));
		if (isfinite(n)) {
			out.len = 0;
			json_write_number(&out, n);
			in = (struct json){ out.data, out.data + out.len };
			if (!json_number(&in, &m) || memcmp(&n, &m, sizeof(n)) != 0 || !json_end(&in)) {
				printf("%a is not the same\n", n);
				failures++;
			}
		}
		if (isfinite(f)) {
			out.len = 0;
			json_write_float(&out, f);
			in = (struct json){ out.data, out.data + out.len };
			if (!json_float(&in, &g) || memcmp(&f, &g, sizeof(f)) != 0 || !json_end(&in)) {
				printf("%a is not the same\n", (double)f);
				failures++;
			}
		}
	}
	out.len = 0;
}

static bool same_grid(const struct stored_grid *a, const struct stored_grid *b)
{
	bool same = a->part_count == b->part_count && a->beat_count == b->beat_count && a->beats_for == b->beats_for && a->bar_start == b->bar_start;

	for (size_t i = 0; same && i < a->part_count; i++)
		same = a->parts[i].time == b->parts[i].time && a->parts[i].bpm == b->parts[i].bpm && a->parts[i].beat == b->parts[i].beat;
	for (size_t i = 0; same && i < a->beat_count; i++)
		same = a->beats[i].time == b->beats[i].time && a->beats[i].bpm == b->beats[i].bpm && a->beats[i].beat == b->beats[i].beat;
	return same;
}

// Writes it, looks at the text, and reads it.
static bool back(const struct stored_grid *g, bool plain, const char *text)
{
	struct stored_grid r = { 0 };
	bool same;

	out.len = 0;
	stored_write_grid(&out, g, plain);
	same = stored_read_grid((struct text){ (const char *)out.data, out.len }, &r) && same_grid(g, &r);
	stored_free_grid(&r);
	return same && (wrote(text));
}

static bool reads(const char *s)
{
	struct stored_grid g = { 0 };
	const bool ok = stored_read_grid(of(s), &g);

	stored_free_grid(&g);
	return ok;
}

static void test_grids(void)
{
	struct stored_beat parts[2] = { { 0.25, 120, 3 }, { 10, 90.5, 1 } };
	struct stored_beat beats[4] = { { 0.25, 120, 3 }, { 0.75, 120, 4 }, { 1.250001, 120, 1 }, { 1.749, 120, 2 } };
	struct stored_grid g = { .parts = parts, .part_count = 2, .bar_start = -1 };
	struct stored_grid r = { 0 };

	CHECK(back(&g, false, "{\"anchors\":[{\"time\":0.25,\"bpm\":120.0,\"beat\":3},{\"time\":10.0,\"bpm\":90.5,\"beat\":1}]}"));
	g = (struct stored_grid){ .bar_start = -1 };
	CHECK(back(&g, false, "{\"anchors\":[]}"));
	g = (struct stored_grid){ .parts = parts, .part_count = 1, .beats = beats, .beat_count = 4, .beats_for = stored_parts_key(parts, 1), .bar_start = 2 };
	CHECK(back(&g, false, "{\"anchors\":[{\"time\":0.25,\"bpm\":120.0,\"beat\":3}],\"bar_origin\":2,\"interval_delta_us\":[0,1,-1001]}"));

	// Each of these is not a list of one tempo, or not in whole microseconds.
	stored_write_grid(&out, &g, true);
	out.len = 0;
	beats[3].time = 1.7490000001;
	stored_write_grid(&out, &g, false);
	CHECK(!memmem(out.data, out.len, "interval", 8) && memmem(out.data, out.len, "\"listed\":[[0.25,120.0,3],", 24));
	CHECK(stored_read_grid((struct text){ (const char *)out.data, out.len }, &r) && same_grid(&g, &r));
	stored_free_grid(&r);
	beats[3].time = 1.749;
	beats[3].beat = 3;
	out.len = 0;
	stored_write_grid(&out, &g, false);
	CHECK(!memmem(out.data, out.len, "interval", 8));
	beats[3].beat = 2;
	g.beats_for = UINT64_MAX;
	CHECK(back(&g, false, "{\"anchors\":[{\"time\":0.25,\"bpm\":120.0,\"beat\":3}],\"listed\":[[0.25,120.0,3],[0.75,120.0,4],[1.250001,120.0,1],[1.749,120.0,2]],"
		"\"listed_for\":18446744073709551615,\"bar_origin\":2}"));

	CHECK(reads("{\"x\":[{}],\"anchors\":[],\"bar_origin\":null}") && !reads("") && !reads("{}") && !reads("null") && !reads("{\"anchors\":[]} x"));
	CHECK(!reads("{\"anchors\":[{\"time\":1,\"bpm\":2}]}") && !reads("{\"anchors\":[{\"time\":1,\"bpm\":2,\"beat\":256}]}"));
	CHECK(!reads("{\"anchors\":[],\"listed_for\":18446744073709551616}") && !reads("{\"anchors\":[],\"listed_for\":-1}"));
	CHECK(!reads("{\"anchors\":[],\"interval_delta_us\":[]}") && reads("{\"anchors\":[{\"time\":1,\"bpm\":60,\"beat\":1}],\"interval_delta_us\":[]}"));
	CHECK(!reads("{\"anchors\":[{\"time\":1,\"bpm\":60,\"beat\":1}],\"interval_delta_us\":[-1000000]}"));
	CHECK(!reads("{\"anchors\":[{\"time\":1,\"bpm\":60,\"beat\":5}],\"interval_delta_us\":[1]}"));
}

static void test_rules(void)
{
	static const char both[] = "{\"match_all\":false,\"conditions\":[{\"field\":\"Title\",\"op\":\"Is\",\"value\":\"a\\\"\xc3\xa9\",\"value2\":\"\",\"months\":false},"
		"{\"field\":\"FileType\",\"op\":\"NotInLast\",\"value\":\"3\",\"value2\":\"x\",\"months\":true}],\"auto_update\":false}";
	static const char *const bad[] = {
		"", "[]", "{\"match_all\":true}", "{\"conditions\":[]}", "{\"match_all\":1,\"conditions\":[]}",
		"{\"match_all\":true,\"conditions\":[{\"field\":\"Nothing\",\"op\":\"Is\",\"value\":\"\",\"value2\":\"\"}]}",
		"{\"match_all\":true,\"conditions\":[{\"field\":\"Title\",\"op\":\"is\",\"value\":\"\",\"value2\":\"\"}]}",
		"{\"match_all\":true,\"conditions\":[{\"field\":\"Title\",\"op\":\"Is\",\"value\":\"\"}]}",
	};
	struct stored_rule r = { 0 };

	CHECK(stored_read_rule(of(both), &r) && r.count == 2 && !r.all && !r.auto_update);
	CHECK(text_equal(r.conditions[0].value, TEXT("a\"\xc3\xa9")) && r.conditions[1].field == 25 && r.conditions[1].test == 10 && r.conditions[1].months);
	out.len = 0;
	stored_write_rule(&out, &r);
	CHECK(wrote(both));
	stored_free_rule(&r);
	// Those of older versions have no "months" and no "auto_update".
	CHECK(stored_read_rule(TEXT("{\"match_all\":true,\"conditions\":[{\"field\":\"Bpm\",\"op\":\"Less\",\"value\":\"9\",\"value2\":\"\"}]}"), &r));
	CHECK(r.auto_update && r.all && r.count == 1 && !r.conditions[0].months);
	stored_free_rule(&r);
	for (size_t i = 0; i < sizeof(bad) / sizeof(bad[0]); i++) {
		CHECK(!stored_read_rule(of(bad[i]), &r));
		stored_free_rule(&r);
	}
	// Cut off, or with another character somewhere: an error or a rule, but nothing else.
	for (size_t i = 0; i < sizeof(both); i++) {
		char copy[sizeof(both)];

		CHECK(i + 1 == sizeof(both) || !stored_read_rule((struct text){ both, i }, &r));
		stored_free_rule(&r);
		for (size_t c = 0; c < 4; c++) {
			memcpy(copy, both, sizeof(both));
			copy[i] = "]\"\\0"[c];
			stored_read_rule((struct text){ copy, sizeof(both) - 1 }, &r);
			stored_free_rule(&r);
		}
	}
}

int main(void)
{
	// (Where a number has a comma, if this computer has that.)
	static const char *const places[] = { "C", "nl_NL.UTF-8", "de_DE.UTF-8" };

	for (size_t i = 0; i < sizeof(places) / sizeof(places[0]); i++) {
		if (setlocale(LC_ALL, places[i]))
			test_numbers();
	}
	test_grids();
	test_rules();
	buf_free(&out);
	printf("%s (what the library keeps as JSON)\n", failures ? "failed" : "ok");
	return failures != 0;
}
