#include "places.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// No screen is this large; the sizes in the file must be below it.
#define LIMIT 100000

static bool number(const char *text, int min, int *out)
{
	char *end;
	const long n = strtol(text, &end, 10);

	if (end == text || *end != '\0' || n < min || n > LIMIT)
		return false;
	*out = (int)n;
	return true;
}

static bool parse(const char *line, struct place *p)
{
	char x[16];
	char y[16];
	char w[16];
	char h[16];
	char state[16];

	*p = (struct place){ 0 };
	if (sscanf(line, "%15[a-z] %15s %15s %15s %15s %15s", p->name, x, y, w, h, state) != 6)
		return false;
	p->positioned = strcmp(x, "-") != 0;
	if (p->positioned && (!number(x, -LIMIT, &p->x) || !number(y, -LIMIT, &p->y)))
		return false;
	p->maximized = strcmp(state, "maximized") == 0;
	return number(w, 1, &p->w) && number(h, 1, &p->h) && (p->maximized || strcmp(state, "normal") == 0);
}

bool places_load(struct places *p, const char *path)
{
	FILE *f = fopen(path, "r");
	char line[160];

	*p = (struct places){ 0 };
	if (!f)
		return false;
	while (fgets(line, sizeof(line), f)) {
		struct place place;

		if (parse(line, &place))
			places_set(p, &place);
	}
	fclose(f);
	return true;
}

bool places_save(const struct places *p, const char *path)
{
	const size_t room = strlen(path) + 5;
	char *next = malloc(room);
	bool ok = false;
	FILE *f;

	if (!next)
		return false;
	snprintf(next, room, "%s.new", path);
	f = fopen(next, "w");
	if (f) {
		for (size_t i = 0; i < p->count; i++) {
			const struct place *q = &p->list[i];
			const char *state = q->maximized ? "maximized" : "normal";

			if (q->positioned)
				fprintf(f, "%s %d %d %d %d %s\n", q->name, q->x, q->y, q->w, q->h, state);
			else
				fprintf(f, "%s - - %d %d %s\n", q->name, q->w, q->h, state);
		}
		ok = !ferror(f);
		if (fclose(f) != 0)
			ok = false;
		if (ok)
			ok = rename(next, path) == 0;
		if (!ok)
			remove(next);
	}
	free(next);
	return ok;
}

const struct place *places_find(const struct places *p, const char *name)
{
	for (size_t i = 0; i < p->count; i++) {
		if (strcmp(p->list[i].name, name) == 0)
			return &p->list[i];
	}
	return NULL;
}

void places_set(struct places *p, const struct place *place)
{
	size_t i = 0;

	while (i < p->count && strcmp(p->list[i].name, place->name) != 0)
		i++;
	if (i == PLACES_MAX)
		return;
	p->list[i] = *place;
	if (i == p->count)
		p->count++;
}

bool places_same(const struct place *a, const struct place *b)
{
	return strcmp(a->name, b->name) == 0 && a->positioned == b->positioned && a->x == b->x && a->y == b->y && a->w == b->w &&
		a->h == b->h && a->maximized == b->maximized;
}

static int overlap(int a, int a_len, int b, int b_len)
{
	const int from = a > b ? a : b;
	const int to = a + a_len < b + b_len ? a + a_len : b + b_len;

	return to - from;
}

bool places_reachable(const struct place *p, const struct screen *screens, size_t count)
{
	for (size_t i = 0; i < count; i++) {
		const struct screen *s = &screens[i];

		// The title bar is just above p->y, so the top must not be higher than the screen.
		if (p->y >= s->y && overlap(p->x, p->w, s->x, s->w) >= 100 && overlap(p->y, p->h, s->y, s->h) >= 40)
			return true;
	}
	return false;
}
