#include "key_model.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"

//
// The zip file. Its files are stored, not packed.
//

struct zip {
	const uint8_t *data;
	size_t len;
	size_t list;			// where the list of files begins and ends
	size_t end;
};

static bool zip_open(const uint8_t *data, size_t len, struct zip *z)
{
	// The end record is followed by a comment of at most 64 KB.
	for (size_t back = 22; back <= len && back <= 22 + 65535; back++) {
		const uint8_t *p = data + len - back;

		if (get_le32(p) != 0x06054b50)
			continue;
		*z = (struct zip){ data, len, get_le32(p + 16), len - back };
		return z->list <= z->end;
	}
	return false;
}

struct file {
	struct text name;
	const uint8_t *data;
	size_t len;
};

// Reads the entry at `*at` of the list and goes to the next. False at the end.
static bool zip_next(const struct zip *z, size_t *at, struct file *f)
{
	const uint8_t *p = z->data + *at;
	size_t name;
	size_t head;

	if (z->end - *at < 46 || get_le32(p) != 0x02014b50)
		return false;
	name = get_le16(p + 28);
	if (z->end - *at - 46 < name + get_le16(p + 30) + get_le16(p + 32))
		return false;
	*f = (struct file){ .name = { (const char *)p + 46, name }, .len = get_le32(p + 24) };
	*at += 46 + name + get_le16(p + 30) + get_le16(p + 32);
	head = get_le32(p + 42);
	if (get_le16(p + 10) != 0 || head > z->len || z->len - head < 30 || get_le32(z->data + head) != 0x04034b50)
		return true;
	head += 30 + (size_t)get_le16(z->data + head + 26) + get_le16(z->data + head + 28);
	if (head <= z->len && f->len <= z->len - head)
		f->data = z->data + head;
	return true;
}

// The file whose name is `folder` and `name`.
static bool zip_find(const struct zip *z, struct text folder, struct text name, struct file *f)
{
	size_t at = z->list;

	while (zip_next(z, &at, f)) {
		if (f->name.len == folder.len + name.len && text_starts_with(f->name, folder) && text_ends_with(f->name, name))
			return f->data != NULL;
	}
	return false;
}

//
// The pickle: a list of orders for a machine with a stack
//

enum kind {
	OTHER = 0,
	NUMBER,
	STRING,
	TUPLE,
	GLOBAL,					// the text is the module, a new line and the name
	STORAGE,				// a tuple that tells where numbers are
	TENSOR,
	MARK,
};

struct item {
	enum kind kind;
	int64_t number;			// or the first of a tuple's items, or a tensor in the list
	size_t count;			// of a tuple's items
	struct text text;
};

struct items {
	struct item *list;
	size_t count;
	size_t cap;
};

struct machine {
	const uint8_t *data;
	size_t len;
	size_t at;
	struct items stack;
	struct items memo;
	struct items parts;		// of the tuples
	struct zip zip;
	struct text folder;
	struct tensors made;	// without their names
	struct tensors *out;
	const char *why;
};

static bool fail(struct machine *m, const char *why)
{
	if (!m->why)
		m->why = why;
	return false;
}

static bool add_item(struct machine *m, struct items *to, struct item item)
{
	if (to->count == to->cap) {
		const size_t cap = to->cap ? 2 * to->cap : 64;
		struct item *list = realloc(to->list, cap * sizeof(*list));

		if (!list)
			return fail(m, "no memory");
		to->list = list;
		to->cap = cap;
	}
	to->list[to->count++] = item;
	return true;
}

static bool push(struct machine *m, enum kind kind)
{
	return add_item(m, &m->stack, (struct item){ .kind = kind });
}

static bool pop(struct machine *m, struct item *item)
{
	if (m->stack.count == 0)
		return fail(m, "damaged list of tensors");
	*item = m->stack.list[--m->stack.count];
	return true;
}

static bool take(struct machine *m, size_t count, const uint8_t **p)
{
	if (m->len - m->at < count)
		return fail(m, "the list of tensors is cut short");
	*p = m->data + m->at;
	m->at += count;
	return true;
}

static bool take_line(struct machine *m)
{
	while (m->at < m->len && m->data[m->at] != '\n')
		m->at++;
	if (m->at == m->len)
		return fail(m, "the list of tensors is cut short");
	m->at++;
	return true;
}

static bool add_tensor(struct machine *m, struct tensors *to, struct tensor t)
{
	struct tensor *list = realloc(to->list, (to->count + 1) * sizeof(*list));

	if (!list)
		return fail(m, "no memory");
	to->list = list;
	to->list[to->count++] = t;
	return true;
}

// Makes a tuple of the last `count` items.
static bool make_tuple(struct machine *m, size_t count)
{
	const size_t first = m->parts.count;

	if (m->stack.count < count)
		return fail(m, "damaged list of tensors");
	for (size_t i = m->stack.count - count; i < m->stack.count; i++) {
		if (!add_item(m, &m->parts, m->stack.list[i]))
			return false;
	}
	m->stack.count -= count;
	return add_item(m, &m->stack, (struct item){ .kind = TUPLE, .number = (int64_t)first, .count = count });
}

// Number of items after the last mark.
static bool since_mark(struct machine *m, size_t *count)
{
	for (*count = 0; *count < m->stack.count; (*count)++) {
		if (m->stack.list[m->stack.count - 1 - *count].kind == MARK)
			return true;
	}
	return fail(m, "damaged list of tensors");
}

static const struct item *part(const struct machine *m, const struct item *tuple, size_t i)
{
	return &m->parts.list[(size_t)tuple->number + i];
}

// A call of _rebuild_tensor_v2(storage, first number, shape, strides, ...). The storage is a tuple: "storage",
// type, name, device, count.
static bool make_tensor(struct machine *m, const struct item *args)
{
	const struct item *storage;
	const struct item *shape;
	const struct item *strides;
	struct tensor t = { .count = 1 };
	struct file f;
	int64_t first;

	if (args->kind != TUPLE || args->count < 4 || part(m, args, 0)->kind != STORAGE || part(m, args, 1)->kind != NUMBER
		|| part(m, args, 2)->kind != TUPLE || part(m, args, 3)->kind != TUPLE)
		return fail(m, "a tensor of an unknown form");
	storage = part(m, args, 0);
	first = part(m, args, 1)->number;
	shape = part(m, args, 2);
	strides = part(m, args, 3);
	if (storage->count < 3 || part(m, storage, 1)->kind != GLOBAL || part(m, storage, 2)->kind != STRING)
		return fail(m, "a tensor of an unknown form");
	if (!text_equal(part(m, storage, 1)->text, TEXT("torch\nFloatStorage")))
		return push(m, OTHER);
	if (shape->count > 4 || strides->count != shape->count || first < 0)
		return fail(m, "a tensor of an unknown form");
	t.rank = shape->count;
	for (size_t i = t.rank; i-- > 0;) {
		const struct item *n = part(m, shape, i);
		const struct item *stride = part(m, strides, i);

		if (n->kind != NUMBER || stride->kind != NUMBER || n->number < 1 || n->number > INT32_MAX || (size_t)n->number > SIZE_MAX / 8 / t.count)
			return fail(m, "a tensor of an unknown form");
		if (n->number > 1 && stride->number != (int64_t)t.count)
			return fail(m, "a tensor that is not in one piece");
		t.shape[i] = (size_t)n->number;
		t.count *= t.shape[i];
	}
	if (!zip_find(&m->zip, m->folder, part(m, storage, 2)->text, &f))
		return fail(m, "the numbers of a tensor are not there");
	if ((uint64_t)first > f.len / 4 || t.count > f.len / 4 - (size_t)first)
		return fail(m, "the numbers of a tensor are cut short");
	t.data = f.data + 4 * (size_t)first;
	return add_tensor(m, &m->made, t) && add_item(m, &m->stack, (struct item){ .kind = TENSOR, .number = (int64_t)m->made.count - 1 });
}

static bool call(struct machine *m)
{
	struct item args;
	struct item function;

	if (!pop(m, &args) || !pop(m, &function))
		return false;
	if (function.kind == GLOBAL && text_equal(function.text, TEXT("torch._utils\n_rebuild_tensor_v2")))
		return make_tensor(m, &args);
	return push(m, OTHER);
}

// Puts pairs of names and values in the dictionary before them.
static bool set_items(struct machine *m, size_t count)
{
	const struct item *list = m->stack.list + (m->stack.count - count);

	if (count % 2 != 0)
		return fail(m, "damaged list of tensors");
	for (size_t i = 0; i < count; i += 2) {
		struct tensor t;

		if (list[i].kind != STRING || list[i + 1].kind != TENSOR)
			continue;
		t = m->made.list[list[i + 1].number];
		t.name = list[i].text;
		if (!add_tensor(m, m->out, t))
			return false;
	}
	m->stack.count -= count;
	return true;
}

static bool remember(struct machine *m, size_t at)
{
	if (m->stack.count == 0 || at > m->memo.count + 256)
		return fail(m, "damaged list of tensors");
	while (m->memo.count <= at) {
		if (!add_item(m, &m->memo, (struct item){ 0 }))
			return false;
	}
	m->memo.list[at] = m->stack.list[m->stack.count - 1];
	return true;
}

static bool recall(struct machine *m, size_t at)
{
	if (at >= m->memo.count)
		return fail(m, "damaged list of tensors");
	return add_item(m, &m->stack, m->memo.list[at]);
}

static bool number(struct machine *m, int64_t n)
{
	return add_item(m, &m->stack, (struct item){ .kind = NUMBER, .number = n });
}

// Does the next order.
static bool step(struct machine *m, bool *end)
{
	const uint8_t *p;
	struct item item;
	size_t n;

	if (!take(m, 1, &p))
		return false;
	switch (*p) {
	case 0x80:				// version
		return take(m, 1, &p);
	case '.':
		*end = true;
		return true;
	case 'c':
		n = m->at;
		return take_line(m) && take_line(m)
			&& add_item(m, &m->stack, (struct item){ .kind = GLOBAL, .text = { (const char *)m->data + n, m->at - 1 - n } });
	case 'X':
		if (!take(m, 4, &p))
			return false;
		n = get_le32(p);
		return take(m, n, &p) && add_item(m, &m->stack, (struct item){ .kind = STRING, .text = { (const char *)p, n } });
	case 'K':
		return take(m, 1, &p) && number(m, *p);
	case 'M':
		return take(m, 2, &p) && number(m, get_le16(p));
	case 'J':
		return take(m, 4, &p) && number(m, (int32_t)get_le32(p));
	case 'N':
	case 0x88:				// true and false
	case 0x89:
	case '}':
	case ']':
		return push(m, OTHER);
	case '(':
		return push(m, MARK);
	case ')':
		return make_tuple(m, 0);
	case 0x85:				// of 1 to 3
	case 0x86:
	case 0x87:
		return make_tuple(m, (size_t)(*p - 0x84));
	case 't':
		if (!since_mark(m, &n) || !make_tuple(m, n))
			return false;
		// The mark goes from under it.
		item = m->stack.list[--m->stack.count];
		m->stack.list[m->stack.count - 1] = item;
		return true;
	case 'q':
		return take(m, 1, &p) && remember(m, *p);
	case 'r':
		return take(m, 4, &p) && remember(m, get_le32(p));
	case 'h':
		return take(m, 1, &p) && recall(m, *p);
	case 'j':
		return take(m, 4, &p) && recall(m, get_le32(p));
	case 'Q':
		if (!pop(m, &item))
			return false;
		item.kind = item.kind == TUPLE ? STORAGE : OTHER;
		return add_item(m, &m->stack, item);
	case 'R':
		return call(m);
	case 's':
		return m->stack.count < 2 ? fail(m, "damaged list of tensors") : set_items(m, 2);
	case 'u':
		return since_mark(m, &n) && set_items(m, n) && pop(m, &item);
	case 'b':				// more about the object before it
		return pop(m, &item);
	default:
		return fail(m, "something unknown in the list of tensors");
	}
}

bool tensors_read(const uint8_t *file, size_t len, struct tensors *out, const char **why)
{
	struct machine m = { .out = out };
	struct file f;
	size_t at;
	bool end = false;

	*out = (struct tensors){ 0 };
	if (!zip_open(file, len, &m.zip)) {
		*why = "not a file of PyTorch";
		return false;
	}
	for (at = m.zip.list; !m.data && zip_next(&m.zip, &at, &f);) {
		if (f.data && text_ends_with(f.name, TEXT("/data.pkl"))) {
			m.data = f.data;
			m.len = f.len;
			// The numbers are in data/0, data/1, and so on.
			m.folder = (struct text){ f.name.s, f.name.len - 8 };
		}
	}
	for (at = m.zip.list; m.data && zip_next(&m.zip, &at, &f);) {
		if (f.name.len > m.folder.len + 5 && text_starts_with(f.name, m.folder) && memcmp(f.name.s + m.folder.len, "data/", 5) == 0) {
			m.folder = (struct text){ f.name.s, m.folder.len + 5 };
			break;
		}
	}
	if (!m.data)
		fail(&m, "not a file of PyTorch");
	while (!m.why && !end)
		step(&m, &end);
	free(m.stack.list);
	free(m.memo.list);
	free(m.parts.list);
	free(m.made.list);
	*why = m.why;
	return !m.why;
}

void tensors_free(struct tensors *t)
{
	free(t->list);
	*t = (struct tensors){ 0 };
}

const struct tensor *tensors_find(const struct tensors *t, struct text name)
{
	for (size_t i = 0; i < t->count; i++) {
		if (text_equal(t->list[i].name, name))
			return &t->list[i];
	}
	return NULL;
}
