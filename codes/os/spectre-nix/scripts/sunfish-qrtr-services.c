// SPDX-License-Identifier: MIT
// Read a single local QRTR registry snapshot. Never send requests to a modem.
#include <endian.h>
#include <errno.h>
#include <linux/qrtr.h>
#include <poll.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

/* QmiService values from libqmi's qmi-enums.h. */
static struct {
    uint32_t id;
    const char *name;
    bool seen;
} services[] = {
    {0x01, "WDS", false}, {0x02, "DMS", false}, {0x03, "NAS", false},
    {0x05, "WMS", false}, {0x06, "PDS", false}, {0x09, "VOICE", false},
    {0x10, "LOC", false},
};

#define COUNT (sizeof(services) / sizeof(services[0]))

static bool record(const struct qrtr_ctrl_pkt *pkt, uint32_t local)
{
    uint32_t service = le32toh(pkt->server.service);

    if (le32toh(pkt->cmd) != QRTR_TYPE_NEW_SERVER)
        return false;
    if (!service && !pkt->server.instance && !pkt->server.node && !pkt->server.port)
        return true;
    if (le32toh(pkt->server.node) == local || !pkt->server.port)
        return false;
    for (size_t i = 0; i < COUNT; i++)
        if (service == services[i].id)
            services[i].seen = true;
    return false;
}

static int64_t now_ms(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) < 0) {
        perror("clock_gettime");
        exit(EXIT_FAILURE);
    }
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

static int snapshot(int fd)
{
    struct sockaddr_qrtr ns = {0};
    socklen_t len = sizeof(ns);
    struct qrtr_ctrl_pkt request = {.cmd = htole32(QRTR_TYPE_NEW_LOOKUP)};
    struct pollfd wait = {.fd = fd, .events = POLLIN};

    if (getsockname(fd, (struct sockaddr *)&ns, &len) ||
        bind(fd, (struct sockaddr *)&ns, len))
        return -1;
    ns.sq_port = QRTR_PORT_CTRL;
    if (sendto(fd, &request, sizeof(request), 0,
               (struct sockaddr *)&ns, sizeof(ns)) != sizeof(request))
        return -1;

    int64_t deadline = now_ms() + 2000;
    for (;;) {
        struct qrtr_ctrl_pkt pkt;
        struct sockaddr_qrtr from = {0};
        int64_t remaining = deadline - now_ms();
        int ready = remaining > 0 ? poll(&wait, 1, remaining) : 0;
        if (ready <= 0) {
            if (!ready)
                errno = ETIMEDOUT;
            if (errno == EINTR)
                continue;
            return -1;
        }
        len = sizeof(from);
        ssize_t size = recvfrom(fd, &pkt, sizeof(pkt), MSG_TRUNC | MSG_DONTWAIT,
                                (struct sockaddr *)&from, &len);
        if (size < 0)
            return -1;
        if (len != sizeof(from) || from.sq_family != AF_QIPCRTR ||
            from.sq_node != ns.sq_node || from.sq_port != QRTR_PORT_CTRL)
            continue;
        if (size != sizeof(pkt)) {
            errno = EPROTO;
            return -1;
        }
        if (record(&pkt, ns.sq_node))
            return 0;
    }
}

int main(void)
{
    int fd = socket(AF_QIPCRTR, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    if (fd < 0 || snapshot(fd)) {
        perror("QRTR snapshot incomplete");
        return EXIT_FAILURE;
    }
    close(fd);
    for (size_t i = 0; i < COUNT; i++)
        printf("remote %s %s\n", services[i].name,
               services[i].seen ? "advertised" : "unseen");
    return EXIT_SUCCESS;
}
