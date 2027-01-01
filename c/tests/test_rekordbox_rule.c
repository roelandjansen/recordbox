// Rules of the intelligent playlists of rekordbox

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/rekordbox_rule.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static const struct rb_rule_tag tags[] = { { { "7", 1 }, { "Mood", 4 }, { "Light", 5 } }, { { "3937219461", 10 }, { "Mood", 4 }, { "Dark", 4 } } };
static const struct rb_rule_key keys[] = { { { "5", 1 }, { "Am", 2 } }, { { "6", 1 }, { "?", 1 } } };
static const struct rb_rule_names names = { tags, 2, keys, 2 };

// The rule as JSON; empty when there is none.
static const char *read(const char *xml, size_t len)
{
	static char text[4096];
	struct stored_rule r = { 0 };
	struct buf out = { 0 };
	char *const copy = malloc(len + 1);

	memcpy(copy, xml, len);
	if (rb_read_rule((struct text){ copy, len }, &names, &r))
		stored_write_rule(&out, &r);
	free(copy);
	snprintf(text, sizeof(text), "%.*s", (int)out.len, out.data ? (const char *)out.data : "");
	buf_free(&out);
	stored_free_rule(&r);
	return text;
}

// One condition: its part of the JSON.
static bool gives(const char *property, const char *test, const char *left, const char *right, const char *unit, const char *wanted)
{
	char xml[600];
	char json[600] = "";

	snprintf(xml, sizeof(xml), "<NODE Id=\"1\" LogicalOperator=\"1\" AutomaticUpdate=\"1\"><CONDITION PropertyName=\"%s\" Operator=\"%s\" ValueUnit=\"%s\" ValueLeft=\"%s\" ValueRight=\"%s\"/></NODE>", property, test, unit, left, right);
	if (wanted)
		snprintf(json, sizeof(json), "{\"match_all\":true,\"conditions\":[{%s}],\"auto_update\":true}", wanted);
	if (strcmp(read(xml, strlen(xml)), json) == 0)
		return true;
	printf("%s\n  gives %s\n", xml, read(xml, strlen(xml)));
	return false;
}

#define VALUES(field, op, value, value2, months) "\"field\":\"" field "\",\"op\":\"" op "\",\"value\":\"" value "\",\"value2\":\"" value2 "\",\"months\":" months

int main(void)
{
	static const char whole[] =
		"<NODE Id=\"-1\" LogicalOperator=\"2\" AutomaticUpdate=\"0\"><CONDITION PropertyName=\"genre\" Operator=\"8\" ValueLeft=\"A &amp; B\"/>"
		"<CONDITION PropertyName=\"year\" Operator=\"5\" ValueLeft=\"1999\" ValueRight=\"2001\"></CONDITION></NODE>";
	static const char two[] = "<NODE><CONDITION PropertyName=\"genre\" Operator=\"8\" ValueLeft=\"A\"/><NODE LogicalOperator=\"2\"><CONDITION PropertyName=\"genre\" Operator=\"8\" ValueLeft=\"B\"/></NODE></NODE>";

	CHECK(strcmp(read(whole, sizeof(whole) - 1), "{\"match_all\":false,\"conditions\":[{" VALUES("Genre", "Contains", "A & B", "", "false") "},{" VALUES("Year", "InRange", "1999", "2001", "false") "}],\"auto_update\":false}") == 0);
	// One that is cut off would give other tracks.
	for (size_t i = 0; i < sizeof(whole) - 1; i++)
		CHECK(read(whole, i)[0] == 0);
	// So would conditions within conditions, when they are all taken as one list.
	CHECK(read(two, sizeof(two) - 1)[0] == 0);
	CHECK(read("<NODE/>", 7)[0] == 0);

	CHECK(gives("bpm", "5", "12000", " 128.5 ", "", VALUES("Bpm", "InRange", "120", " 128.5 ", "false")) && gives("bpm", "3", "12345", "x", "", VALUES("Bpm", "Greater", "123.45", "x", "false")));
	CHECK(gives("myTag", "8", "-357747835", "", "", VALUES("MyTag", "Contains", "\\u0001Mood\\u001fDark", "", "false")) && gives("myTag", "9", "7", "", "", VALUES("MyTag", "NotContains", "\\u0001Mood\\u001fLight", "", "false")));
	CHECK(gives("myTag", "8", "8", "", "", NULL) && gives("myTag", "8", "", "", "", NULL) && gives("myTag", "1", "7", "", "", NULL));
	CHECK(gives("key", "1", "5", "", "", VALUES("Key", "Is", "Am", "", "false")) && gives("key", "2", "08a", "", "", VALUES("Key", "IsNot", "08a", "", "false")));
	CHECK(gives("key", "1", "6", "", "", NULL) && gives("key", "1", "13A", "", "", NULL) && gives("key", "1", "", "", "", NULL));
	CHECK(gives("stockDate", "6", "3", "", "month", VALUES("DateAdded", "InLast", "3", "", "true")) && gives("dateReleased", "7", "3", "", "day", VALUES("ReleaseDate", "NotInLast", "3", "", "false")));
	CHECK(gives("grouping", "1", "2", "", "", VALUES("Color", "Is", "2", "", "false")) && gives("name", "11", "x", "", "", VALUES("Title", "EndsWith", "x", "", "false")) && gives("fileName", "10", "x", "", "", VALUES("FileName", "StartsWith", "x", "", "false")));
	CHECK(gives("dateCreated", "6", "7", "", "day", NULL) && gives("genre", "0", "x", "", "", NULL) && gives("genre", "12", "x", "", "", NULL) && gives("genre", "3", "x", "", "", NULL) && gives("genre", "", "x", "", "", NULL));
	printf("%s (rules of rekordbox)\n", failures ? "failed" : "ok");
	return failures != 0;
}
