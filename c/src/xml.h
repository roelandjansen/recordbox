#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// Reading XML: one element after the other. Text between elements, comments and the like are skipped.
//

struct xml_attribute {
	struct text name;
	struct text value;			// with the characters that "&amp;" and such stand for
};

enum xml_event {
	XML_END = 0,				// of the text
	XML_OPEN,					// <name>
	XML_EMPTY,					// <name/>
	XML_CLOSE,					// </name>
	XML_WRONG,					// it is not right XML here; the same again after this
};

struct xml {
	struct text name;
	struct text written;		// the whole "<...>"
	size_t depth;				// how many elements are open
	const struct xml_attribute *attributes;	// of xml_read_attributes(), until the next call of that
	size_t attribute_count;
	size_t wrong;				// how many attributes were wrong so far
	struct buf error;			// what is wrong, and in which line
	struct buf memory;			// a copy of the text. All texts are in there
	struct buf list;
	struct buf names;
	char *at;
	char *rest;
	char *rest_end;
};

// Starts to read. `x` must be zeroed, and freed in any case. False without memory.
bool xml_start(struct xml *x, struct text text);
void xml_free(struct xml *x);

enum xml_event xml_next(struct xml *x);

// Reads the attributes of an element that was opened, in their order; to be called once. Those without a value or with
// a name that was there already count as wrong, and are left out. So do those with an "&" that is no right name of a
// character, but that stays as it is written.
void xml_read_attributes(struct xml *x);

// Reads the text in an element that was opened, up to its end. False when there is another element in it.
bool xml_read_text(struct xml *x, struct text *out);

// The character that "amp" or "#233" stands for; 0 when it is none.
uint32_t xml_character(struct text name);

// Puts the characters in the place of their names: the text only gets shorter. `wrong`, which can be NULL, becomes true
// when there is an "&" that is something else; it stays.
struct text xml_plain(char *s, size_t len, bool *wrong);

//
// Writing
//

// Appends a text for between quotes. Characters that no XML file can have are left out.
void xml_write_text(struct buf *out, struct text t);

// name="value", with a space before it.
void xml_write_attribute(struct buf *out, struct text name, struct text value);
