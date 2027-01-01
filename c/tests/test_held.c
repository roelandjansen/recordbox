// Which keys are held.

#include <stdio.h>
#include <stdlib.h>

#include "../ui/held.h"

#define CHECK(x) do { if (!(x)) { fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #x); exit(1); } } while (0)

int main(void)
{
	struct held k = { 0 };
	struct key_event e[] = { { 3, true, false }, { 200, true, true }, { 3, true, false }, { 3, false, true }, { 3, true, true }, { 999, true, true } };

	held_begin(&k, e, 6);
	CHECK(!e[0].again && !e[1].again && e[2].again && !e[3].again && !e[4].again && !e[5].again);
	CHECK(held_now(&k, 3) && held_now(&k, 200) && !held_now(&k, 67) && !held_now(&k, 999));
	e[0] = (struct key_event){ 200, true, false };
	e[1] = (struct key_event){ 3, false, false };
	e[2] = (struct key_event){ 999, false, false };
	held_begin(&k, e, 3);
	CHECK(e[0].again && !e[1].again && !held_now(&k, 3) && held_now(&k, 200));
	held_begin(&k, NULL, 0);
	CHECK(held_now(&k, 200));

	CHECK(held_match(0, 0) && held_match(HELD_SHIFT | HELD_ALT, 0) && !held_match(HELD_CTRL, 0));
	CHECK(held_match(HELD_CTRL, HELD_CTRL) && held_match(HELD_CTRL | HELD_SHIFT, HELD_CTRL) && !held_match(0, HELD_CTRL));
	CHECK(!held_match(HELD_CTRL, HELD_CTRL | HELD_SHIFT) && !held_match(0, HELD_ALT) && !held_match(HELD_CTRL | HELD_ALT, HELD_ALT));
	printf("ok (which keys are held)\n");
	return 0;
}
