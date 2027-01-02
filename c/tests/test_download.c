// Downloads from a server in this program, with a certificate that it makes itself

#define _GNU_SOURCE

#include <arpa/inet.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#include <openssl/evp.h>
#include <openssl/pem.h>
#include <openssl/ssl.h>
#include <openssl/x509v3.h>

#include "../src/download.h"
#include "../src/text.h"

#define BIG 300000

static int failures;
static SSL_CTX *server;
static char asked[4000];				// what the server was asked last
static char of_proxy[4000];				// and the proxy
static uint8_t big[BIG];

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

//
// The server, which is its own proxy
//

static X509 *certificate(EVP_PKEY *key, const char *name)
{
	X509 *const c = X509_new();
	X509_NAME *const n = X509_get_subject_name(c);
	X509_EXTENSION *const names = X509V3_EXT_conf_nid(NULL, NULL, NID_subject_alt_name, name);

	X509_set_version(c, 2);
	ASN1_INTEGER_set(X509_get_serialNumber(c), 1);
	X509_gmtime_adj(X509_getm_notBefore(c), -1000);
	X509_gmtime_adj(X509_getm_notAfter(c), 100000);
	X509_NAME_add_entry_by_txt(n, "CN", MBSTRING_ASC, (const unsigned char *)"test", -1, -1, 0);
	X509_set_issuer_name(c, n);
	X509_set_pubkey(c, key);
	X509_add_ext(c, names, -1);
	X509_EXTENSION_free(names);
	X509_sign(c, key, EVP_sha256());
	return c;
}

static void say(SSL *s, const char *text)
{
	SSL_write(s, text, (int)strlen(text));
}

static void answer(SSL *s, const char *path)
{
	if (strcmp(path, "/known") == 0) {
		say(s, "HTTP/1.1 200 OK\r\ncontent-length: 300000\r\n\r\n");
		SSL_write(s, big, BIG);
	} else if (strcmp(path, "/to_end") == 0) {
		say(s, "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.0 200 OK\n\nhello");
	} else if (strcmp(path, "/empty") == 0) {
		say(s, "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
	} else if (strcmp(path, "/chunks") == 0) {
		say(s, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5;x=y\r\nhello\r\nB\r\n wide");
		say(s, " world\r\n0\r\nMore: x\r\n\r\n");
	} else if (strcmp(path, "/bad_chunks") == 0) {
		say(s, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello!\r\n0\r\n\r\n");
	} else if (strcmp(path, "/short_chunks") == 0) {
		say(s, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n");
	} else if (strcmp(path, "/short") == 0) {
		say(s, "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhello");
	} else if (strcmp(path, "/cut") == 0) {
		say(s, "HTTP/1.1 200 OK\r\n\r\nhello");
		SSL_set_quiet_shutdown(s, 1);
	} else if (strcmp(path, "/onward?a=b") == 0) {
		say(s, "HTTP/1.1 302 Found\r\nLocation: /to_end#there\r\n\r\n");
	} else if (strcmp(path, "/away") == 0) {
		say(s, "HTTP/1.1 301 Moved\r\nLocation: http://localhost/\r\n\r\n");
	} else if (strcmp(path, "/round") == 0) {
		say(s, "HTTP/1.1 302 Found\r\nLocation: /round\r\n\r\n");
	} else if (strcmp(path, "/nonsense") == 0) {
		say(s, "What?\r\n\r\n");
	} else if (strcmp(path, "/wait") == 0) {
		say(s, "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhello");
		usleep(600000);
	} else {
		say(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\n\r\nnone");
	}
}

static void *serve_one(void *arg)
{
	const int fd = *(int *)arg;
	SSL *const s = SSL_new(server);
	char first = 0;
	size_t len = 0;
	char path[200];

	free(arg);
	recv(fd, &first, 1, MSG_PEEK);
	if (first == 'C') {
		while (!strstr(of_proxy, "\r\n\r\n") && recv(fd, of_proxy + len, 1, 0) == 1)
			of_proxy[++len] = 0;
		send(fd, "HTTP/1.1 200 Connected\r\n\r\n", 26, MSG_NOSIGNAL);
		len = 0;
	}
	SSL_set_fd(s, fd);
	if (SSL_accept(s) == 1) {
		memset(asked, 0, sizeof(asked));
		while (!strstr(asked, "\r\n\r\n")) {
			const int n = SSL_read(s, asked + len, (int)(sizeof(asked) - 1 - len));

			if (n <= 0)
				break;
			len += (size_t)n;
		}
		if (sscanf(asked, "GET %199s", path) == 1)
			answer(s, path);
		SSL_shutdown(s);
	}
	SSL_free(s);
	close(fd);
	return NULL;
}

static void *serve(void *arg)
{
	const int listener = *(int *)arg;

	for (;;) {
		int *const fd = malloc(sizeof(*fd));
		pthread_t t;

		*fd = accept(listener, NULL, NULL);
		if (*fd < 0) {
			free(fd);
			return NULL;
		}
		if (pthread_create(&t, NULL, serve_one, fd) == 0)
			pthread_detach(t);
	}
}

//
// The checks
//

static unsigned port;

// What comes from there, or the reason why it does not with "!" before it
static struct buf get(const char *host, const char *path, uint64_t *size)
{
	struct buf why = { 0 };
	struct buf out = { 0 };
	char url[300];
	struct download *d;
	ssize_t n = -1;

	snprintf(url, sizeof(url), "https://%s:%u%s", host, port, path);
	d = download_open(url, NULL, &why);
	if (d) {
		uint8_t part[7000];

		*size = download_size(d);
		while ((n = download_read(d, part, sizeof(part), &why)) > 0)
			buf_add(&out, part, (size_t)n);
		CHECK(n < 0 || download_read(d, part, sizeof(part), &why) == 0);
	}
	download_close(d);
	if (n < 0) {
		out.len = 0;
		buf_add_u8(&out, '!');
		buf_add(&out, why.data, why.len);
	}
	buf_free(&why);
	return out;
}

static bool gives(const char *host, const char *path, const char *want)
{
	uint64_t size = 0;
	struct buf out = get(host, path, &size);
	const bool same = want[0] == '!' ? text_starts_with(buf_text(&out), (struct text){ want, strlen(want) }) : text_equal(buf_text(&out), (struct text){ want, strlen(want) });

	if (!same)
		printf("%s: %.*s\n", path, (int)(out.len < 300 ? out.len : 300), (const char *)out.data);
	buf_free(&out);
	return same;
}

static void check_answers(void)
{
	uint64_t size = 0;
	struct buf out = get("localhost", "/known", &size);

	CHECK(size == BIG && out.len == BIG && memcmp(out.data, big, BIG) == 0);
	CHECK(strstr(asked, "\r\nUser-Agent: recordbox\r\n") && strstr(asked, "\r\nHost: localhost:"));
	buf_free(&out);
	CHECK(gives("localhost", "/to_end", "hello"));
	CHECK(gives("localhost", "/empty", ""));
	CHECK(gives("localhost", "/chunks", "hello wide world"));
	CHECK(gives("localhost", "/onward?a=b", "hello"));
	CHECK(gives("127.0.0.1", "/to_end", "!the certificate of 127.0.0.1 is not trusted: "));
}

static void check_errors(void)
{
	struct buf why = { 0 };

	CHECK(gives("localhost", "/nothing", "!localhost answers with error 404"));
	CHECK(gives("localhost", "/bad_chunks", "!the answer makes no sense"));
	CHECK(gives("localhost", "/short_chunks", "!the connection broke"));
	CHECK(gives("localhost", "/short", "!the connection broke"));
	CHECK(gives("localhost", "/cut", "!the connection broke"));
	CHECK(gives("localhost", "/away", "!the address is not valid"));
	CHECK(gives("localhost", "/round", "!it is sent on too often"));
	CHECK(gives("localhost", "/nonsense", "!the answer makes no sense"));
	CHECK(gives("localhost", "/a b", "!the address is not valid"));
	CHECK(!download_open("http://localhost/", NULL, &why) && !download_open("https://", NULL, &why) && !download_open("https://a:x/", NULL, &why));
	CHECK(!download_open("https://localhost:1/", NULL, &why) && text_equal(buf_text(&why), TEXT("localhost: Connection refused")));
	buf_free(&why);
}

static void *stop_soon(void *arg)
{
	usleep(150000);
	atomic_store((atomic_bool *)arg, true);
	return NULL;
}

static void check_stop(void)
{
	atomic_bool stop = false;
	struct buf why = { 0 };
	struct download *d;
	uint8_t part[10];
	char url[100];
	pthread_t t;

	snprintf(url, sizeof(url), "https://localhost:%u/wait", port);
	d = download_open(url, &stop, &why);
	CHECK(d);
	if (d && pthread_create(&t, NULL, stop_soon, &stop) == 0) {
		CHECK(download_read(d, part, 10, &why) == 5);
		CHECK(download_read(d, part, 10, &why) == -1 && text_equal(buf_text(&why), TEXT("stopped")));
		pthread_join(t, NULL);
	}
	download_close(d);
	CHECK(!download_open(url, &stop, &why) && text_equal(buf_text(&why), TEXT("stopped")));
	buf_free(&why);
}

static void check_proxy(void)
{
	char proxy[100];

	snprintf(proxy, sizeof(proxy), "http://me:word@localhost:%u/", port);
	setenv("https_proxy", proxy, 1);
	CHECK(gives("localhost", "/to_end", "hello"));
	CHECK(strncmp(of_proxy, "CONNECT localhost:", 18) == 0 && strstr(of_proxy, "\r\nProxy-Authorization: Basic bWU6d29yZA==\r\n"));
	setenv("https_proxy", "socks5://localhost:1", 1);
	CHECK(gives("localhost", "/to_end", "!the proxy in https_proxy is not one that can be used"));
	unsetenv("https_proxy");
}

int main(void)
{
	struct sockaddr_in address = { .sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
	const int listener = socket(AF_INET, SOCK_STREAM, 0);
	socklen_t len = sizeof(address);
	char file[] = "/tmp/test_download_XXXXXX";
	EVP_PKEY *const key = EVP_EC_gen("P-256");
	X509 *const cert = certificate(key, "DNS:localhost");
	FILE *f;
	pthread_t t;

	signal(SIGPIPE, SIG_IGN);
	unsetenv("https_proxy");
	unsetenv("HTTPS_PROXY");
	for (size_t i = 0; i < BIG; i++)
		big[i] = (uint8_t)(i * 7 + i / 251);
	f = fdopen(mkstemp(file), "w");
	PEM_write_X509(f, cert);
	fclose(f);
	setenv("SSL_CERT_FILE", file, 1);
	server = SSL_CTX_new(TLS_server_method());
	SSL_CTX_use_certificate(server, cert);
	SSL_CTX_use_PrivateKey(server, key);
	if (bind(listener, (struct sockaddr *)&address, sizeof(address)) != 0 || listen(listener, 10) != 0 || getsockname(listener, (struct sockaddr *)&address, &len) != 0)
		return 1;
	port = ntohs(address.sin_port);
	pthread_create(&t, NULL, serve, (void *)&listener);

	check_answers();
	check_errors();
	check_stop();
	check_proxy();

	shutdown(listener, SHUT_RDWR);
	pthread_join(t, NULL);
	close(listener);
	usleep(700000);
	SSL_CTX_free(server);
	X509_free(cert);
	EVP_PKEY_free(key);
	unlink(file);
	printf("%s (downloads)\n", failures ? "failed" : "ok");
	return failures != 0;
}
