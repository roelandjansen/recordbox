#define _GNU_SOURCE

#include "download.h"

#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <poll.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#include <openssl/err.h>
#include <openssl/evp.h>
#include <openssl/ssl.h>
#include <openssl/x509v3.h>

#include "text.h"

#define CONNECT_MS 15000
// How long the other side can be silent
#define SILENT_MS 30000
#define REDIRECTS 5
#define HEAD_MAX 65536
// Whoever wants it to stop waits no longer than this.
#define STEP_MS 100

enum length {
	LENGTH_KNOWN,
	LENGTH_CHUNKS,
	LENGTH_TO_END,
};

struct download {
	const atomic_bool *stop;
	struct buf *why;
	int fd;
	SSL_CTX *context;
	SSL *ssl;					// NULL while it is not there yet
	uint8_t in[16384];				// what came and was not used yet
	size_t at;
	size_t end;
	enum length length;
	uint64_t size;
	uint64_t left;					// of the file, or of this chunk
	bool begun;					// the first chunk
	bool done;
};

// The parts of an address
struct place {
	char host[256];
	char port[8];
	char login[256];				// "name:password", for a proxy
	const char *path;
};

static bool __attribute__((format(printf, 2, 3))) fail(struct download *d, const char *format, ...)
{
	char text[600];
	va_list args;

	va_start(args, format);
	vsnprintf(text, sizeof(text), format, args);
	va_end(args);
	d->why->len = 0;
	buf_add(d->why, text, strlen(text));
	return false;
}

//
// The connection
//

static int64_t now_ms(void)
{
	struct timespec t;

	clock_gettime(CLOCK_MONOTONIC, &t);
	return (int64_t)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

static bool await(struct download *d, short events, int64_t until)
{
	for (;;) {
		struct pollfd p = { .fd = d->fd, .events = events };
		const int64_t left = until - now_ms();
		int n;

		if (d->stop && atomic_load(d->stop))
			return fail(d, "stopped");
		if (left <= 0)
			return fail(d, "no answer in time");
		n = poll(&p, 1, left < STEP_MS ? (int)left : STEP_MS);
		if (n > 0)
			return true;
		if (n < 0 && errno != EINTR)
			return fail(d, "%s", strerror(errno));
	}
}

static bool connect_to(struct download *d, const struct place *to)
{
	const struct addrinfo want = { .ai_socktype = SOCK_STREAM, .ai_flags = AI_ADDRCONFIG };
	struct addrinfo *list;
	const int error = getaddrinfo(to->host, to->port, &want, &list);

	if (error)
		return fail(d, "%s was not found (%s)", to->host, gai_strerror(error));
	fail(d, "%s has no address", to->host);
	for (const struct addrinfo *a = list; a; a = a->ai_next) {
		int result = 0;
		socklen_t len = sizeof(result);

		d->fd = socket(a->ai_family, a->ai_socktype | SOCK_CLOEXEC | SOCK_NONBLOCK, a->ai_protocol);
		if (d->fd < 0) {
			fail(d, "%s", strerror(errno));
			continue;
		}
		if (connect(d->fd, a->ai_addr, a->ai_addrlen) != 0)
			result = errno;
		if (result == EINPROGRESS) {
			if (!await(d, POLLOUT, now_ms() + CONNECT_MS))
				result = ETIMEDOUT;
			else if (getsockopt(d->fd, SOL_SOCKET, SO_ERROR, &result, &len) != 0)
				result = errno;
		}
		if (result == 0) {
			freeaddrinfo(list);
			return true;
		}
		close(d->fd);
		d->fd = -1;
		if (d->stop && atomic_load(d->stop))
			break;
		fail(d, "%s: %s", to->host, strerror(result));
	}
	freeaddrinfo(list);
	return false;
}

static bool fail_tls(struct download *d, const char *host)
{
	const long check = SSL_get_verify_result(d->ssl);
	const unsigned long error = ERR_get_error();
	const char *reason = error ? ERR_reason_error_string(error) : NULL;

	if (check != X509_V_OK)
		return fail(d, "the certificate of %s is not trusted: %s", host, X509_verify_cert_error_string(check));
	return fail(d, "no secure connection with %s: %s", host, reason ? reason : "it was closed");
}

// After a call that gave `result`: whether to do it again, when there is something to do.
static bool again(struct download *d, int result, int64_t until, bool *failed)
{
	const int error = SSL_get_error(d->ssl, result);

	*failed = false;
	if (error != SSL_ERROR_WANT_READ && error != SSL_ERROR_WANT_WRITE)
		return false;
	*failed = !await(d, error == SSL_ERROR_WANT_READ ? POLLIN : POLLOUT, until);
	return !*failed;
}

static bool begin_tls(struct download *d, const char *host)
{
	const int64_t until = now_ms() + SILENT_MS;

	ERR_clear_error();
	d->context = SSL_CTX_new(TLS_client_method());
	if (!d->context || !SSL_CTX_set_min_proto_version(d->context, TLS1_2_VERSION) || !SSL_CTX_set_default_verify_paths(d->context))
		return fail(d, "no secure connections are possible");
	SSL_CTX_set_verify(d->context, SSL_VERIFY_PEER, NULL);
	d->ssl = SSL_new(d->context);
	if (!d->ssl || !SSL_set_tlsext_host_name(d->ssl, host) || !SSL_set1_host(d->ssl, host) || !SSL_set_fd(d->ssl, d->fd))
		return fail(d, "no secure connections are possible");
	for (;;) {
		const int n = SSL_connect(d->ssl);
		bool failed;

		if (n == 1)
			return true;
		if (!again(d, n, until, &failed))
			return failed ? false : fail_tls(d, host);
	}
}

static bool send_all(struct download *d, const char *s, size_t len)
{
	const int64_t until = now_ms() + SILENT_MS;

	while (len) {
		size_t n = 0;

		if (d->ssl) {
			bool failed;
			int result;

			ERR_clear_error();
			result = SSL_write_ex(d->ssl, s, len, &n);
			if (!result && !again(d, result, until, &failed))
				return failed ? false : fail(d, "the connection broke");
		} else {
			const ssize_t sent = send(d->fd, s, len, MSG_NOSIGNAL);

			if (sent < 0 && errno != EAGAIN && errno != EINTR)
				return fail(d, "%s", strerror(errno));
			if (sent < 0 && !await(d, POLLOUT, until))
				return false;
			n = sent > 0 ? (size_t)sent : 0;
		}
		s += n;
		len -= n;
	}
	return true;
}

// Waits for more, when everything was used. `ended` when the other side says that there is no more.
static bool fill(struct download *d, bool *ended)
{
	const int64_t until = now_ms() + SILENT_MS;

	*ended = false;
	if (d->stop && atomic_load(d->stop))
		return fail(d, "stopped");
	if (d->at < d->end)
		return true;
	d->at = d->end = 0;
	for (;;) {
		if (d->ssl) {
			bool failed;
			int result;

			ERR_clear_error();
			result = SSL_read_ex(d->ssl, d->in, sizeof(d->in), &d->end);
			if (result)
				return true;
			if (SSL_get_error(d->ssl, result) == SSL_ERROR_ZERO_RETURN) {
				*ended = true;
				return true;
			}
			if (!again(d, result, until, &failed))
				return failed ? false : fail(d, "the connection broke");
		} else {
			const ssize_t n = recv(d->fd, d->in, sizeof(d->in), 0);

			if (n >= 0) {
				*ended = n == 0;
				d->end = (size_t)n;
				return true;
			}
			if (errno != EAGAIN && errno != EINTR)
				return fail(d, "%s", strerror(errno));
			if (!await(d, POLLIN, until))
				return false;
		}
	}
}

static void disconnect(struct download *d)
{
	SSL_free(d->ssl);
	SSL_CTX_free(d->context);
	if (d->fd >= 0)
		close(d->fd);
	d->ssl = NULL;
	d->context = NULL;
	d->fd = -1;
	d->at = d->end = 0;
}

//
// Asking
//

static bool copy(char *out, size_t room, struct text t)
{
	if (t.len >= room)
		return false;
	for (size_t i = 0; i < t.len; i++) {
		// (Nothing that would begin another line of the question)
		if ((unsigned char)t.s[i] <= ' ' || t.s[i] == 0x7f)
			return false;
	}
	memcpy(out, t.s, t.len);
	out[t.len] = 0;
	return true;
}

// Takes "host:port/path" apart.
static bool place_of(struct place *p, const char *url, const char *port)
{
	const size_t len = strcspn(url, "/?#");
	struct text host = { url, len };
	const char *at = memrchr(url, '@', len);
	const char *colon;

	p->path = url + len;
	p->login[0] = 0;
	if (at) {
		if (!copy(p->login, sizeof(p->login), (struct text){ url, (size_t)(at - url) }))
			return false;
		host = (struct text){ at + 1, len - (size_t)(at + 1 - url) };
	}
	colon = host.len ? memrchr(host.s, ':', host.len) : NULL;
	if (colon && !memchr(colon, ']', host.len - (size_t)(colon - host.s))) {
		const struct text number = { colon + 1, host.len - (size_t)(colon + 1 - host.s) };

		if (number.len == 0 || strspn(number.s, "0123456789") < number.len || !copy(p->port, sizeof(p->port), number))
			return false;
		host.len = (size_t)(colon - host.s);
	} else {
		snprintf(p->port, sizeof(p->port), "%s", port);
	}
	if (host.len > 2 && host.s[0] == '[' && host.s[host.len - 1] == ']')
		host = (struct text){ host.s + 1, host.len - 2 };
	return host.len && copy(p->host, sizeof(p->host), host);
}

// Reads the lines up to the empty one; each has a 0 behind it in `head`, and there is another at the end.
static bool read_head(struct download *d, struct buf *head)
{
	size_t line = 0;

	head->len = 0;
	for (;;) {
		bool ended;
		uint8_t c;

		if (!fill(d, &ended))
			return false;
		if (ended)
			return fail(d, "no answer");
		c = d->in[d->at++];
		if (c == '\n') {
			if (head->len > line && head->data[head->len - 1] == '\r')
				head->len--;
			buf_add_u8(head, 0);
			if (head->len - 1 == line)
				break;
			line = head->len;
		} else if (c) {
			buf_add_u8(head, c);
		}
		if (head->len > HEAD_MAX)
			return fail(d, "the answer makes no sense");
	}
	return !head->failed || fail(d, "out of memory");
}

// What a line of the answer says, or NULL
static const char *field(const struct buf *head, const char *name)
{
	const char *line = (const char *)head->data;
	const size_t len = strlen(name);

	for (line += strlen(line) + 1; *line; line += strlen(line) + 1) {
		if (strncasecmp(line, name, len) == 0 && line[len] == ':')
			return line + len + 1 + strspn(line + len + 1, " \t");
	}
	return NULL;
}

static int status_of(const struct buf *head)
{
	const char *const line = (const char *)head->data;

	if (strncmp(line, "HTTP/1.", 7) != 0 || strlen(line) < 12 || line[8] != ' ')
		return 0;
	return strspn(line + 9, "0123456789") == 3 ? atoi(line + 9) : 0;
}

static bool use_proxy(struct download *d, const struct place *proxy, const struct place *to)
{
	const bool v6 = strchr(to->host, ':') != NULL;
	struct buf head = { 0 };
	char login[400] = "";
	char ask[1600];
	int status;
	int n;

	if (proxy->login[0])
		EVP_EncodeBlock((unsigned char *)login, (const unsigned char *)proxy->login, (int)strlen(proxy->login));
	n = snprintf(ask, sizeof(ask), "CONNECT %s%s%s:%s HTTP/1.1\r\nHost: %s%s%s:%s\r\n%s%s%s\r\n", v6 ? "[" : "", to->host, v6 ? "]" : "", to->port,
		v6 ? "[" : "", to->host, v6 ? "]" : "", to->port, login[0] ? "Proxy-Authorization: Basic " : "", login, login[0] ? "\r\n" : "");
	if (!send_all(d, ask, (size_t)n) || !read_head(d, &head)) {
		buf_free(&head);
		return false;
	}
	status = status_of(&head);
	buf_free(&head);
	return status / 100 == 2 || fail(d, "the proxy does not connect to %s (%d)", to->host, status);
}

static bool ask_for(struct download *d, const struct place *to)
{
	const bool v6 = strchr(to->host, ':') != NULL;
	static const char rest[] = "User-Agent: recordbox\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n";
	const bool usual = strcmp(to->port, "443") == 0;
	const size_t len = strcspn(to->path, "#");
	struct buf ask = { 0 };
	char host[300];
	bool sent;
	int n;

	for (size_t i = 0; i < len; i++) {
		if ((unsigned char)to->path[i] <= ' ' || to->path[i] == 0x7f)
			return fail(d, "the address is not valid");
	}
	n = snprintf(host, sizeof(host), " HTTP/1.1\r\nHost: %s%s%s%s%s\r\n", v6 ? "[" : "", to->host, v6 ? "]" : "", usual ? "" : ":", usual ? "" : to->port);
	buf_add(&ask, "GET ", 4);
	if (to->path[0] != '/')
		buf_add_u8(&ask, '/');
	buf_add(&ask, to->path, len);
	buf_add(&ask, host, (size_t)n);
	buf_add(&ask, rest, sizeof(rest) - 1);
	sent = ask.failed ? fail(d, "out of memory") : send_all(d, (const char *)ask.data, ask.len);
	buf_free(&ask);
	return sent;
}

static bool connect_for(struct download *d, const struct place *to)
{
	const char *proxy = getenv("https_proxy");
	struct place p;

	if (!proxy || !*proxy)
		proxy = getenv("HTTPS_PROXY");
	if (!proxy || !*proxy)
		return connect_to(d, to) && begin_tls(d, to->host);
	if (strncasecmp(proxy, "http://", 7) == 0)
		proxy += 7;
	if (strstr(proxy, "://") || !place_of(&p, proxy, "8080"))
		return fail(d, "the proxy in https_proxy is not one that can be used");
	return connect_to(d, &p) && use_proxy(d, &p, to) && begin_tls(d, to->host);
}

static bool read_length(struct download *d, const struct buf *head)
{
	const char *const chunked = field(head, "Transfer-Encoding");
	const char *const size = field(head, "Content-Length");

	if (chunked) {
		d->length = LENGTH_CHUNKS;
		return strcasecmp(chunked, "chunked") == 0 || fail(d, "the answer makes no sense");
	}
	if (!size) {
		d->length = LENGTH_TO_END;
		return true;
	}
	d->length = LENGTH_KNOWN;
	if (!*size || strlen(size) > 18 || strspn(size, "0123456789") != strlen(size))
		return fail(d, "the answer makes no sense");
	d->size = d->left = strtoull(size, NULL, 10);
	d->done = d->size == 0;
	return true;
}

// Goes to the address in `url`, and puts the next one there when it sends us on: `further`
static bool visit(struct download *d, struct buf *url, bool *further)
{
	struct buf head = { 0 };
	const char *address = (const char *)url->data;
	const char *next;
	struct place to;
	int status = 0;
	bool done;

	*further = false;
	if (strncasecmp(address, "https://", 8) != 0 || !place_of(&to, address + 8, "443") || to.login[0])
		return fail(d, "the address is not valid");
	done = connect_for(d, &to) && ask_for(d, &to);
	// (The first ones with 1 only say that an answer comes.)
	while (done && (status == 0 || status / 100 == 1)) {
		done = read_head(d, &head);
		if (done) {
			status = status_of(&head);
			done = status != 0 || fail(d, "the answer makes no sense");
		}
	}
	next = done && (status == 301 || status == 302 || status == 303 || status == 307 || status == 308) ? field(&head, "Location") : NULL;
	if (next) {
		struct buf whole = { 0 };

		// (On the same server when it begins with "/")
		if (next[0] == '/' && next[1] == '/')
			buf_add(&whole, "https:", 6);
		else if (next[0] == '/')
			buf_add(&whole, address, (size_t)(to.path - address));
		buf_add(&whole, next, strlen(next) + 1);
		buf_free(url);
		*url = whole;
		*further = true;
		done = !whole.failed || fail(d, "out of memory");
	} else if (done) {
		done = status == 200 ? read_length(d, &head) : fail(d, "%s answers with error %d", to.host, status);
	}
	buf_free(&head);
	return done;
}

struct download *download_open(const char *address, const atomic_bool *stop, struct buf *why)
{
	struct download *const d = calloc(1, sizeof(*d));
	struct buf url = { 0 };
	bool further = true;
	bool done = true;

	if (!d)
		return NULL;
	d->stop = stop;
	d->why = why;
	d->fd = -1;
	buf_add(&url, address, strlen(address) + 1);
	if (url.failed)
		done = fail(d, "out of memory");
	for (int i = 0; done && further; i++) {
		disconnect(d);
		done = i <= REDIRECTS ? visit(d, &url, &further) : fail(d, "it is sent on too often");
	}
	buf_free(&url);
	if (!done) {
		download_close(d);
		return NULL;
	}
	return d;
}

uint64_t download_size(const struct download *d)
{
	return d->size;
}

//
// Reading
//

static bool read_line(struct download *d, char *out, size_t room)
{
	size_t len = 0;

	for (;;) {
		bool ended;
		uint8_t c;

		if (!fill(d, &ended))
			return false;
		if (ended)
			return fail(d, "the connection broke");
		c = d->in[d->at++];
		if (c == '\n')
			break;
		if (len + 1 >= room)
			return fail(d, "the answer makes no sense");
		out[len++] = (char)c;
	}
	if (len && out[len - 1] == '\r')
		len--;
	out[len] = 0;
	return true;
}

// How long the next part is. A part of 0 is the end, with lines behind it that do not matter.
static bool next_chunk(struct download *d)
{
	char line[1000];
	size_t digits;

	line[0] = 0;
	if (d->begun && !read_line(d, line, sizeof(line)))
		return false;
	if (line[0])
		return fail(d, "the answer makes no sense");
	d->begun = true;
	if (!read_line(d, line, sizeof(line)))
		return false;
	digits = strspn(line, "0123456789abcdefABCDEF");
	if (digits == 0 || digits > 15 || !strchr("; \t", line[digits]))
		return fail(d, "the answer makes no sense");
	d->left = strtoull(line, NULL, 16);
	if (d->left)
		return true;
	d->done = true;
	do {
		if (!read_line(d, line, sizeof(line)))
			return false;
	} while (line[0]);
	return true;
}

ssize_t download_read(struct download *d, void *out, size_t room, struct buf *why)
{
	bool ended;
	size_t n;

	d->why = why;
	if (!d->done && d->length == LENGTH_CHUNKS && d->left == 0 && !next_chunk(d))
		return -1;
	if (d->done || room == 0)
		return 0;
	if (!fill(d, &ended))
		return -1;
	if (ended) {
		d->done = d->length == LENGTH_TO_END;
		if (!d->done)
			fail(d, "the connection broke");
		return d->done ? 0 : -1;
	}
	n = d->end - d->at;
	if (n > room)
		n = room;
	if (d->length != LENGTH_TO_END) {
		if (n > d->left)
			n = (size_t)d->left;
		d->left -= n;
		d->done = d->length == LENGTH_KNOWN && d->left == 0;
	}
	memcpy(out, d->in + d->at, n);
	d->at += n;
	return (ssize_t)n;
}

void download_close(struct download *d)
{
	if (!d)
		return;
	disconnect(d);
	free(d);
}
