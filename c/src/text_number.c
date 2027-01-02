#include "text_number.h"

#include <stddef.h>

#include "json.h"

bool text_whole(struct text t, int64_t *out)
{
	bool minus;
	uint64_t n = 0;

	t = text_trim(t);
	minus = t.len && t.s[0] == '-';
	if (t.len && (minus || t.s[0] == '+'))
		t = (struct text){ t.s + 1, t.len - 1 };
	if (!t.len)
		return false;
	for (size_t i = 0; i < t.len; i++) {
		if (t.s[i] < '0' || t.s[i] > '9' || n > (uint64_t)INT64_MAX / 10)
			return false;
		n = n * 10 + (uint64_t)(t.s[i] - '0');
	}
	if (n > (uint64_t)INT64_MAX)
		return false;
	*out = minus ? -(int64_t)n : (int64_t)n;
	return true;
}

bool text_read_number(struct text t, double *out)
{
	char s[64];
	size_t len = 0;
	struct json in = { (const uint8_t *)s, NULL };

	t = text_trim(t);
	if (t.len && t.s[0] == '+')
		t = (struct text){ t.s + 1, t.len - 1 };
	if (!t.len || t.len > sizeof(s) - 2)
		return false;
	if (t.s[0] == '.' || t.s[0] == ',')
		s[len++] = '0';
	for (size_t i = 0; i < t.len; i++) {
		// (JSON knows no zeros before a number.)
		if (len == 1 && s[0] == '0' && t.s[i] >= '0' && t.s[i] <= '9')
			len = 0;
		s[len++] = t.s[i] == ',' ? '.' : t.s[i];
	}
	if (s[len - 1] == '.')
		len--;
	in.end = (const uint8_t *)s + len;
	return json_number(&in, out) && json_end(&in);
}

double text_number(struct text t)
{
	double n;

	return text_read_number(t, &n) ? n : 0;
}

double text_time(struct text t)
{
	double s = 0;

	for (size_t i = 0; i < t.len; i++) {
		if (t.s[i] != ':')
			continue;
		s = (s + text_number((struct text){ t.s, i })) * 60;
		t = (struct text){ t.s + i + 1, t.len - i - 1 };
		i = (size_t)-1;
	}
	return s + text_number(t);
}
