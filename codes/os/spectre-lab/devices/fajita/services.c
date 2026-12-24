// SPDX-License-Identifier: GPL-2.0-only
// Ask the local QRTR name service for service counts. Never contact an endpoint.
#include <sys/socket.h>
#include <sys/time.h>
#include <linux/qrtr.h>
#include <endian.h>
#include <stdio.h>
#include <errno.h>

// Service identifiers from libqmi 1.36 qmi-enums.h.
static unsigned int pds, loc, uim, dms, nas, wds;

static int lookup(void)
{
    struct sockaddr_qrtr ns, from;
    socklen_t len = sizeof(ns);
    struct timeval limit = {.tv_sec = 1};
    struct qrtr_ctrl_pkt pkt = {.cmd = htole32(QRTR_TYPE_NEW_LOOKUP),
                                .server.service = 0};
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
        switch (le32toh(pkt.server.service)) {
        case 0x01: wds++; continue;
        case 0x02: dms++; continue;
        case 0x03: nas++; continue;
        case 0x06: pds++; continue;
        case 0x0b: uim++; continue;
        case 0x10: loc++; continue;
        case 0x45: break;
        case 0: return -EPROTO;
        default: continue;
        }
        if ((le32toh(pkt.server.instance) & 255) == 1) count++;
    }
    return -EOVERFLOW;
}

int main(int argc, char **argv)
{
    if (argc != 2) return 1;
    int n = lookup();
    printf("lab-wlfw sample=%s v1=%d\n", argv[1], n);
    if (n >= 0)
        printf("lab-services sample=%s pds=%u loc=%u uim=%u dms=%u nas=%u wds=%u\n",
               argv[1], pds, loc, uim, dms, nas, wds);
    return n < 0;
}
