// SPDX-License-Identifier: MIT
/* Read-only Sunfish RAM report. Never print raw trace or sysfs strings. */
#include <errno.h>
#include <glob.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define TRACE "kernel/tracing/"
#define LIMIT 48

static const struct { const char *name, *category; } inventory[] = {
#include "trace-inventory.h"
};

static const char *category(const char *name)
{
	for (size_t i = 0; i < sizeof(inventory) / sizeof(*inventory); i++)
		if (!strcmp(name, inventory[i].name))
			return inventory[i].category;
	return "unlisted";
}

static int enabled(const char *path)
{
	FILE *f = fopen(path, "r");
	int c;

	if (!f)
		return -1;
	c = fgetc(f);
	fclose(f);
	return c == '1' ? 1 : c == '0' ? 0 : -1;
}

/* Return -1 when any CPU is missing a counter. */
static int lost_events(void)
{
	glob_t cpus = {0};
	int lost = 0;

	if (glob(TRACE "per_cpu/cpu[0-9]*/stats", 0, NULL, &cpus))
		return -1;
	for (size_t i = 0; i < cpus.gl_pathc; i++) {
		FILE *f = fopen(cpus.gl_pathv[i], "r");
		char line[256];
		unsigned long n;
		int seen = 0;

		if (!f) {
			lost = -1;
			break;
		}
		while (fgets(line, sizeof(line), f)) {
			if (sscanf(line, "overrun: %lu", &n) == 1)
				seen |= 1;
			else if (sscanf(line, "commit overrun: %lu", &n) == 1)
				seen |= 2;
			else if (sscanf(line, "dropped events: %lu", &n) == 1)
				seen |= 4;
			else
				continue;
			if (n)
				lost = 1;
		}
		if (seen != 7 || ferror(f))
			lost = -1;
		fclose(f);
		if (lost < 0)
			break;
	}
	globfree(&cpus);
	return lost;
}

static void requests(void)
{
	int event = enabled(TRACE "events/firmware_request/result/enable");
	int active = enabled(TRACE "tracing_on");
	unsigned int count = 0, skipped = 0;
	char line[2048];
	FILE *f = fopen(TRACE "trace", "r");

	printf("fw_event=%d\nfw_active=%d\n", event, active);
	if (!f || event != 1 || active != 1) {
		if (f)
			fclose(f);
		puts("fw_trace=unavailable");
		return;
	}
	while (fgets(line, sizeof(line), f)) {
		char *payload, *name, *status, *end;
		long code;

		if (!strchr(line, '\n')) {
			int c;
			while ((c = fgetc(f)) != EOF && c != '\n')
				;
			skipped++;
			continue;
		}
		if (line[0] == '#' || line[0] == '\n')
			continue;
		payload = strstr(line, ": result: name=");
		if (!payload)
			payload = strstr(line, ": firmware_request:result: name=");
		if (!payload || !(status = strstr(payload, " status="))) {
			skipped++;
			continue;
		}
		name = strstr(payload, "name=") + 5;
		*status = 0;
		status += strlen(" status=");
		errno = 0;
		code = strtol(status, &end, 10);
		if (errno || end == status || strcmp(end, "\n") || code < -4095 || code > 0) {
			skipped++;
			continue;
		}
		if (count++ < LIMIT)
			printf("fw_result=%s,%ld\n", category(name), code);
	}
	int failed = ferror(f);
	fclose(f);
	int lost = lost_events();
	printf("fw_total=%u\nfw_skipped=%u\nfw_truncated=%d\nfw_loss=%d\n",
	       count, skipped, count > LIMIT, lost);
	printf("fw_trace=%s\n", failed || skipped || count > LIMIT || lost ?
	       "incomplete" : count ? "recorded" : "empty");
}

static void processors(void)
{
	static const char *states[] = {"offline", "suspended", "running", "crashed",
				       "attached", "detached", NULL};
	glob_t devices = {0};
	int rc = glob("class/remoteproc/remoteproc[0-9]*", 0, NULL, &devices);

	if (rc) {
		puts(rc == GLOB_NOMATCH && !access("class/remoteproc", F_OK) ?
		     "rproc=none" : "rproc=unavailable");
		return;
	}
	for (size_t i = 0; i < devices.gl_pathc && i < 16; i++) {
		char path[256], node[512], value[64];
		const char *id = "other", *state = "unknown";
		snprintf(path, sizeof(path), "%s/device/of_node", devices.gl_pathv[i]);
		ssize_t n = readlink(path, node, sizeof(node) - 1);
		if (n > 0 && n < (ssize_t)sizeof(node) - 1) {
			node[n] = 0;
			const char *base = strrchr(node, '/');
			if (base && !strcmp(base, "/remoteproc@62400000"))
				id = "adsp";
			if (base && !strcmp(base, "/remoteproc@8300000"))
				id = "cdsp";
			if (base && !strcmp(base, "/remoteproc@4080000"))
				id = "modem";
		}
		snprintf(path, sizeof(path), "%s/state", devices.gl_pathv[i]);
		FILE *f = fopen(path, "r");
		if (f) {
			if (fgets(value, sizeof(value), f)) {
				value[strcspn(value, "\n")] = 0;
				for (int j = 0; states[j]; j++)
					if (!strcmp(value, states[j]))
						state = states[j];
			}
			fclose(f);
		}
		printf("rproc=%s,%s\n", id, state);
	}
	if (devices.gl_pathc > 16)
		puts("rproc_truncated=1");
	globfree(&devices);
}

int main(int argc, char **argv)
{
	if (argc != 2 || chdir(argv[1]))
		return 1;
	requests();
	processors();
	return 0;
}
