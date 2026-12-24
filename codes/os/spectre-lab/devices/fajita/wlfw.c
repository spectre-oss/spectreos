// SPDX-License-Identifier: GPL-2.0-only
// Ask the local QRTR name service for WLFW. Never contact an endpoint.
#include <sys/socket.h>
#include <sys/time.h>
#include <linux/qrtr.h>
#include <endian.h>
#include <stdio.h>
#include <errno.h>

static int lookup(void)
{
    struct sockaddr_qrtr ns, from;
    socklen_t len = sizeof(ns);
    struct timeval limit = {.tv_sec = 1};
    struct qrtr_ctrl_pkt pkt = {.cmd = htole32(QRTR_TYPE_NEW_LOOKUP),
                                .server.service = htole32(0x45)};
    int fd = socket(AF_QIPCRTR, SOCK_DGRAM, 0);
    if (fd < 0 || setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof(limit)) ||
        getsockname(fd, (void *)&ns, &len)) return -errno;
    ns.sq_port = QRTR_PORT_CTRL;
    if (sendto(fd, &pkt, sizeof(pkt), 0, (void *)&ns, sizeof(ns)) < 0)
        return -errno;
    int count = 0;
    for (int i = 0; i < 64; i++) {
        len = sizeof(from);
        ssize_t size = recvfrom(fd, &pkt, sizeof(pkt), MSG_TRUNC, (void *)&from, &len);
        if (size < 0) return -errno;
        if (size != sizeof(pkt) || len != sizeof(from) || from.sq_node != ns.sq_node ||
            from.sq_port != QRTR_PORT_CTRL || le32toh(pkt.cmd) != QRTR_TYPE_NEW_SERVER)
            return -EPROTO;
        if (!pkt.server.service && !pkt.server.instance && !pkt.server.node &&
            !pkt.server.port) return count;
        if (le32toh(pkt.server.service) != 0x45) return -EPROTO;
        if ((le32toh(pkt.server.instance) & 255) == 1) count++;
    }
    return -EOVERFLOW;
}

int main(int argc, char **argv)
{
    if (argc != 2) return 1;
    int n = lookup();
    printf("lab-wlfw sample=%s v1=%d\n", argv[1], n);
    return n < 0;
}
