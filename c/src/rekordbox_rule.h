#pragma once

#include <stdbool.h>
#include <stddef.h>

#include "stored.h"
#include "text.h"

//
// The rule of an intelligent playlist of rekordbox, which its library keeps as XML
//

struct rb_rule_tag {
	struct text id;
	struct text category;
	struct text name;
};

struct rb_rule_key {
	struct text id;
	struct text name;
};

// What the numbers in a rule stand for
struct rb_rule_names {
	const struct rb_rule_tag *tags;
	size_t tag_count;
	const struct rb_rule_key *keys;
	size_t key_count;
};

// Makes a rule as our own library has them. False when it has a condition that ours can not have, as the playlist would
// get other tracks without it, or when it is no right rule. `r` must be zeroed, and freed with stored_free_rule() in
// any case. The value of a condition for a My Tag becomes "\x01category\x1ftag".
bool rb_read_rule(struct text xml, const struct rb_rule_names *names, struct stored_rule *r);
