#define _GNU_SOURCE

#include "fake_seq.h"

#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

#include <sound/asequencer.h>

#define CLIENTS 192
#define PORTS 16
#define LINKS 256
#define QUEUES 32

struct client {
	bool used;
	int fd;						// that the program has; -1 for a card
	int feed;					// the other end of it
	struct snd_seq_client_info info;
	struct snd_seq_client_pool pool;
	struct snd_seq_port_info ports[PORTS];
	bool port_used[PORTS];
	size_t got;
	uint8_t last[4];
};

struct link {
	bool used;
	struct snd_seq_addr from;
	struct snd_seq_addr to;
};

static struct client clients[CLIENTS];
static struct link links[LINKS];
static bool queues[QUEUES];
static pthread_mutex_t lock = PTHREAD_RECURSIVE_MUTEX_INITIALIZER_NP;
static bool started;

static struct client *client_of(int fd)
{
	for (size_t i = 0; i < CLIENTS; i++) {
		if (clients[i].used && clients[i].fd == fd && fd >= 0)
			return &clients[i];
	}
	return NULL;
}

static struct client *new_client(int number, const char *name, int type)
{
	struct client *const c = &clients[number];

	*c = (struct client){ .used = true, .fd = -1, .feed = -1 };
	c->info.client = number;
	c->info.type = type;
	snprintf(c->info.name, sizeof(c->info.name), "%s", name);
	return c;
}

static struct snd_seq_port_info *port_at(struct snd_seq_addr a)
{
	return a.client < CLIENTS && a.port < PORTS && clients[a.client].used && clients[a.client].port_used[a.port] ? &clients[a.client].ports[a.port] : NULL;
}

static int new_port(struct client *c, const struct snd_seq_port_info *info)
{
	for (unsigned i = 0; i < PORTS; i++) {
		if (!c->port_used[i]) {
			c->port_used[i] = true;
			c->ports[i] = *info;
			c->ports[i].addr = (struct snd_seq_addr){ (unsigned char)c->info.client, (unsigned char)i };
			return (int)i;
		}
	}
	return -1;
}

static void add_card_port(struct client *c, const char *name, size_t len)
{
	struct snd_seq_port_info p = { .type = SNDRV_SEQ_PORT_TYPE_MIDI_GENERIC | SNDRV_SEQ_PORT_TYPE_HARDWARE | SNDRV_SEQ_PORT_TYPE_PORT };

	snprintf(p.name, sizeof(p.name), "%.*s", (int)len, name);
	p.capability = SNDRV_SEQ_PORT_CAP_READ | SNDRV_SEQ_PORT_CAP_SUBS_READ | SNDRV_SEQ_PORT_CAP_WRITE | SNDRV_SEQ_PORT_CAP_SUBS_WRITE | SNDRV_SEQ_PORT_CAP_DUPLEX;
	new_port(c, &p);
}

static int add_card(const char *name, const char *ports)
{
	for (int i = 16; i < 128; i += 4) {
		if (clients[i].used)
			continue;
		new_client(i, name, KERNEL_CLIENT);
		while (*ports) {
			const size_t len = strcspn(ports, "|");

			add_card_port(&clients[i], ports, len);
			ports += len + (ports[len] == '|');
		}
		return i;
	}
	return -1;
}

static void start(void)
{
	static const struct snd_seq_port_info announce = { .name = "Announce", .capability = SNDRV_SEQ_PORT_CAP_READ | SNDRV_SEQ_PORT_CAP_SUBS_READ };
	const char *cards = getenv("FAKE_SEQ_CARDS");

	if (started)
		return;
	started = true;
	new_port(new_client(0, "System", KERNEL_CLIENT), &announce);
	add_card_port(new_client(14, "Midi Through", KERNEL_CLIENT), "Midi Through Port-0", 19);
	while (cards && *cards) {
		char one[500];
		const size_t len = strcspn(cards, ";");
		char *ports;

		snprintf(one, sizeof(one), "%.*s", (int)len, cards);
		ports = strchr(one, '|');
		if (ports)
			*ports++ = 0;
		add_card(one, ports ? ports : "");
		cards += len + (cards[len] == ';');
	}
}

//
// Events
//

static void deliver(const struct snd_seq_event *e, const uint8_t *data, struct snd_seq_addr to)
{
	// (An event has room for as many as fit in whole events.)
	uint8_t packet[sizeof(*e) * 101] = { 0 };
	struct snd_seq_event one = *e;
	const struct snd_seq_port_info *const port = port_at(to);
	struct client *const c = &clients[to.client];
	size_t len = sizeof(one);

	if (!port)
		return;
	one.dest = to;
	if (port->flags & SNDRV_SEQ_PORT_FLG_TIMESTAMP) {
		struct timespec now;

		clock_gettime(CLOCK_MONOTONIC, &now);
		one.flags = (unsigned char)((one.flags & ~SNDRV_SEQ_TIME_STAMP_MASK) | SNDRV_SEQ_TIME_STAMP_REAL);
		one.queue = port->time_queue;
		one.time.time = (struct snd_seq_real_time){ (unsigned)now.tv_sec, (unsigned)now.tv_nsec };
	}
	if ((one.flags & SNDRV_SEQ_EVENT_LENGTH_MASK) == SNDRV_SEQ_EVENT_LENGTH_VARIABLE && one.data.ext.len) {
		if (one.data.ext.len > sizeof(packet) - sizeof(one))
			return;
		memcpy(packet + len, data, one.data.ext.len);
		len += (one.data.ext.len + sizeof(one) - 1) / sizeof(one) * sizeof(one);
	}
	memcpy(packet, &one, sizeof(one));
	c->got++;
	c->last[0] = one.type;
	c->last[1] = one.data.note.channel;
	c->last[2] = one.data.note.note;
	c->last[3] = one.data.note.velocity;
	if (c->feed >= 0)
		send(c->feed, packet, len, MSG_DONTWAIT | MSG_NOSIGNAL);
}

static void send_out(struct snd_seq_event *e, const uint8_t *data, int client)
{
	e->source.client = (unsigned char)client;
	if (e->dest.client != SNDRV_SEQ_ADDRESS_SUBSCRIBERS) {
		deliver(e, data, e->dest);
		return;
	}
	for (size_t i = 0; i < LINKS; i++) {
		if (links[i].used && links[i].from.client == client && links[i].from.port == e->source.port)
			deliver(e, data, links[i].to);
	}
}

static void unlink_all(int client, int port)
{
	for (size_t i = 0; i < LINKS; i++) {
		struct link *const l = &links[i];
		struct snd_seq_event e = { .type = SNDRV_SEQ_EVENT_PORT_UNSUBSCRIBED };

		if (!l->used || !((l->from.client == client && (port < 0 || l->from.port == port)) || (l->to.client == client && (port < 0 || l->to.port == port))))
			continue;
		l->used = false;
		// (The system tells it to the programs at both ends.)
		e.data.connect.sender = l->from;
		e.data.connect.dest = l->to;
		if (clients[l->to.client].feed >= 0 && l->to.client != client)
			deliver(&e, NULL, l->to);
	}
}

static ssize_t take_events(struct client *c, const uint8_t *in, size_t len)
{
	size_t at = 0;

	while (len - at >= sizeof(struct snd_seq_event)) {
		struct snd_seq_event e;
		const uint8_t *data = NULL;

		memcpy(&e, in + at, sizeof(e));
		at += sizeof(e);
		if ((e.flags & SNDRV_SEQ_EVENT_LENGTH_MASK) == SNDRV_SEQ_EVENT_LENGTH_VARIABLE) {
			data = in + at;
			at += e.data.ext.len & 0x3fffffff;
			if (at > len)
				return -EINVAL;
		}
		send_out(&e, data, c->info.client);
	}
	return (ssize_t)at;
}

//
// What the library asks
//

static bool allowed(const struct snd_seq_port_info *p, unsigned use, unsigned open, bool own)
{
	return p && (p->capability & use) && (own || (p->capability & open));
}

static int subscribe(const struct client *c, const struct snd_seq_port_subscribe *s, bool on)
{
	const bool from_own = s->sender.client == c->info.client;
	const bool to_own = s->dest.client == c->info.client;
	struct link *room = NULL;

	if (!allowed(port_at(s->sender), SNDRV_SEQ_PORT_CAP_READ, SNDRV_SEQ_PORT_CAP_SUBS_READ, from_own)
		|| !allowed(port_at(s->dest), SNDRV_SEQ_PORT_CAP_WRITE, SNDRV_SEQ_PORT_CAP_SUBS_WRITE, to_own))
		return port_at(s->sender) && port_at(s->dest) ? -EPERM : -EINVAL;
	for (size_t i = 0; i < LINKS; i++) {
		if (!links[i].used) {
			room = room ? room : &links[i];
		} else if (memcmp(&links[i].from, &s->sender, sizeof(s->sender)) == 0 && memcmp(&links[i].to, &s->dest, sizeof(s->dest)) == 0) {
			links[i].used = on;
			return on ? -EBUSY : 0;
		}
	}
	if (!on || !room)
		return -ENOENT;
	*room = (struct link){ true, s->sender, s->dest };
	return 0;
}

static int next_client(struct snd_seq_client_info *info)
{
	for (int i = info->client + 1; i < CLIENTS; i++) {
		if (clients[i].used) {
			*info = clients[i].info;
			return 0;
		}
	}
	return -ENOENT;
}

static int next_port(struct snd_seq_port_info *info)
{
	// (Its number is -1, in a byte, to begin with the first one.)
	for (unsigned i = (info->addr.port + 1u) & 0xff; info->addr.client < CLIENTS && i < PORTS; i++) {
		if (clients[info->addr.client].port_used[i]) {
			*info = clients[info->addr.client].ports[i];
			return 0;
		}
	}
	return -ENOENT;
}

static int answer(struct client *c, unsigned long request, void *arg)
{
	struct snd_seq_port_info *const port = arg;
	struct snd_seq_queue_info *const queue = arg;
	struct snd_seq_port_info *known;
	int n;

	switch (request) {
	case SNDRV_SEQ_IOCTL_PVERSION:
		*(int *)arg = SNDRV_PROTOCOL_VERSION(1, 0, 2);
		return 0;
	case SNDRV_SEQ_IOCTL_CLIENT_ID:
		*(int *)arg = c->info.client;
		return 0;
	case SNDRV_SEQ_IOCTL_GET_CLIENT_INFO:
		n = ((struct snd_seq_client_info *)arg)->client;
		if (n < 0 || n >= CLIENTS || !clients[n].used)
			return -ENOENT;
		*(struct snd_seq_client_info *)arg = clients[n].info;
		return 0;
	case SNDRV_SEQ_IOCTL_SET_CLIENT_INFO:
		memcpy(c->info.name, ((struct snd_seq_client_info *)arg)->name, sizeof(c->info.name));
		return 0;
	case SNDRV_SEQ_IOCTL_GET_CLIENT_POOL:
		*(struct snd_seq_client_pool *)arg = c->pool;
		return 0;
	case SNDRV_SEQ_IOCTL_SET_CLIENT_POOL:
		c->pool = *(struct snd_seq_client_pool *)arg;
		return 0;
	case SNDRV_SEQ_IOCTL_CREATE_PORT:
		n = new_port(c, port);
		if (n < 0)
			return -ENOMEM;
		port->addr = c->ports[n].addr;
		return 0;
	case SNDRV_SEQ_IOCTL_DELETE_PORT:
		if (!port_at(port->addr))
			return -EINVAL;
		unlink_all(c->info.client, port->addr.port);
		c->port_used[port->addr.port] = false;
		return 0;
	case SNDRV_SEQ_IOCTL_GET_PORT_INFO:
		known = port_at(port->addr);
		if (!known)
			return -ENOENT;
		*port = *known;
		return 0;
	case SNDRV_SEQ_IOCTL_SUBSCRIBE_PORT:
		return subscribe(c, arg, true);
	case SNDRV_SEQ_IOCTL_UNSUBSCRIBE_PORT:
		return subscribe(c, arg, false);
	case SNDRV_SEQ_IOCTL_QUERY_NEXT_CLIENT:
		return next_client(arg);
	case SNDRV_SEQ_IOCTL_QUERY_NEXT_PORT:
		return next_port(port);
	case SNDRV_SEQ_IOCTL_CREATE_QUEUE:
		for (n = 0; n < QUEUES && queues[n]; n++)
			;
		if (n == QUEUES)
			return -ENOMEM;
		queues[n] = true;
		queue->queue = n;
		queue->owner = c->info.client;
		return 0;
	case SNDRV_SEQ_IOCTL_DELETE_QUEUE:
		queues[queue->queue % QUEUES] = false;
		return 0;
	case SNDRV_SEQ_IOCTL_SET_QUEUE_TEMPO:
		return 0;
	default:
		return -ENOTTY;
	}
}

//
// In the place of the functions of the system
//

static int open_it(const char *path, int flags, mode_t mode)
{
	int pair[2];

	if (strcmp(path, "/dev/snd/seq") != 0)
		return (int)syscall(SYS_openat, AT_FDCWD, path, flags, mode);
	pthread_mutex_lock(&lock);
	start();
	for (int i = 128; i < CLIENTS; i++) {
		if (clients[i].used)
			continue;
		if (socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_NONBLOCK | SOCK_CLOEXEC, 0, pair) != 0)
			break;
		new_client(i, "Client", USER_CLIENT);
		clients[i].fd = pair[0];
		clients[i].feed = pair[1];
		pthread_mutex_unlock(&lock);
		return pair[0];
	}
	pthread_mutex_unlock(&lock);
	errno = ENOMEM;
	return -1;
}

static mode_t mode_of(int flags, va_list args)
{
	return flags & (O_CREAT | O_TMPFILE) ? (mode_t)va_arg(args, unsigned) : 0;
}

int open(const char *path, int flags, ...)
{
	va_list args;
	mode_t mode;

	va_start(args, flags);
	mode = mode_of(flags, args);
	va_end(args);
	return open_it(path, flags, mode);
}

int open64(const char *path, int flags, ...)
{
	va_list args;
	mode_t mode;

	va_start(args, flags);
	mode = mode_of(flags, args);
	va_end(args);
	return open_it(path, flags, mode);
}

// What the hardened builds of programs call
int __open_2(const char *path, int flags);

int __open_2(const char *path, int flags)
{
	return open_it(path, flags, 0);
}

int ioctl(int fd, unsigned long request, ...)
{
	struct client *c;
	va_list args;
	void *arg;
	int result;

	va_start(args, request);
	arg = va_arg(args, void *);
	va_end(args);
	pthread_mutex_lock(&lock);
	c = client_of(fd);
	result = c ? answer(c, request, arg) : 0;
	pthread_mutex_unlock(&lock);
	if (!c)
		return (int)syscall(SYS_ioctl, fd, request, arg);
	if (result < 0) {
		errno = -result;
		return -1;
	}
	return result;
}

ssize_t write(int fd, const void *data, size_t len)
{
	struct client *c;
	ssize_t result = 0;

	pthread_mutex_lock(&lock);
	c = client_of(fd);
	if (c)
		result = take_events(c, data, len);
	pthread_mutex_unlock(&lock);
	if (!c)
		return syscall(SYS_write, fd, data, len);
	if (result < 0) {
		errno = (int)-result;
		return -1;
	}
	return result;
}

int close(int fd)
{
	struct client *c;

	pthread_mutex_lock(&lock);
	c = client_of(fd);
	if (c) {
		unlink_all(c->info.client, -1);
		syscall(SYS_close, c->feed);
		c->used = false;
	}
	pthread_mutex_unlock(&lock);
	return (int)syscall(SYS_close, fd);
}

//
// For the tests
//

int fake_seq_card(const char *name, const char *ports)
{
	int client;

	pthread_mutex_lock(&lock);
	start();
	client = add_card(name, ports);
	pthread_mutex_unlock(&lock);
	return client;
}

void fake_seq_unplug(int client)
{
	pthread_mutex_lock(&lock);
	unlink_all(client, -1);
	clients[client].used = false;
	pthread_mutex_unlock(&lock);
}

void fake_seq_note(int client, int port, uint8_t channel, uint8_t note, uint8_t velocity)
{
	struct snd_seq_event e = { .type = SNDRV_SEQ_EVENT_NOTEON, .source.port = (unsigned char)port, .dest.client = SNDRV_SEQ_ADDRESS_SUBSCRIBERS };

	e.data.note = (struct snd_seq_ev_note){ .channel = channel, .note = note, .velocity = velocity };
	pthread_mutex_lock(&lock);
	send_out(&e, NULL, client);
	pthread_mutex_unlock(&lock);
}

void fake_seq_long(int client, int port, const void *data, size_t len)
{
	struct snd_seq_event e = { .type = SNDRV_SEQ_EVENT_SYSEX, .flags = SNDRV_SEQ_EVENT_LENGTH_VARIABLE, .source.port = (unsigned char)port, .dest.client = SNDRV_SEQ_ADDRESS_SUBSCRIBERS };

	e.data.ext.len = (unsigned)len;
	pthread_mutex_lock(&lock);
	send_out(&e, data, client);
	pthread_mutex_unlock(&lock);
}

size_t fake_seq_got(int client, uint8_t last[4])
{
	size_t got;

	pthread_mutex_lock(&lock);
	got = clients[client].got;
	memcpy(last, clients[client].last, sizeof(clients[client].last));
	pthread_mutex_unlock(&lock);
	return got;
}

size_t fake_seq_clients(void)
{
	size_t n = 0;

	pthread_mutex_lock(&lock);
	for (size_t i = 128; i < CLIENTS; i++)
		n += clients[i].used;
	pthread_mutex_unlock(&lock);
	return n;
}

size_t fake_seq_connections(void)
{
	size_t n = 0;

	pthread_mutex_lock(&lock);
	for (size_t i = 0; i < LINKS; i++)
		n += links[i].used;
	pthread_mutex_unlock(&lock);
	return n;
}

size_t fake_seq_queues(void)
{
	size_t n = 0;

	pthread_mutex_lock(&lock);
	for (size_t i = 0; i < QUEUES; i++)
		n += queues[i];
	pthread_mutex_unlock(&lock);
	return n;
}
