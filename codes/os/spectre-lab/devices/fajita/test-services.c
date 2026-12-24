// SPDX-License-Identifier: GPL-2.0-only
// Compile against services.c with no kernel or radio access.
#include <assert.h>
#include <string.h>
#include <sys/socket.h>
#include <linux/qrtr.h>
#include <errno.h>
#include <endian.h>

static int idx, mode;
static int fake_socket(int family, int type, int protocol)
{
    assert(family == AF_QIPCRTR && type == SOCK_DGRAM && protocol == 0);
    return 17;
}
static int fake_name(int fd, struct sockaddr *addr, socklen_t *len)
{
    assert(fd == 17 && *len == sizeof(struct sockaddr_qrtr));
    *(struct sockaddr_qrtr *)addr = (struct sockaddr_qrtr){.sq_node = 5, .sq_family = AF_QIPCRTR};
    return 0;
}
static ssize_t fake_send(int fd, const void *buf, size_t size, int flags,
                         const struct sockaddr *dst, socklen_t len)
{
    const struct sockaddr_qrtr *ns = (const void *)dst;
    const struct qrtr_ctrl_pkt expected = {.cmd = htole32(QRTR_TYPE_NEW_LOOKUP)};
    assert(fd == 17 && !flags && len == sizeof(*ns));
    assert(ns->sq_port == QRTR_PORT_CTRL && ns->sq_node == 5);
    assert(size == sizeof(expected) && !memcmp(buf, &expected, size));
    return size;
}
static ssize_t fake_recv(int fd, void *buf, size_t size, int flags,
                         struct sockaddr *src, socklen_t *len)
{
    static const unsigned services[] = {1, 2, 3, 6, 11, 16, 16, 69, 69, 100, 0};
    struct qrtr_ctrl_pkt *pkt = buf;
    assert(size == sizeof(*pkt) && flags == MSG_TRUNC);
    fake_name(fd, src, len);
    ((struct sockaddr_qrtr *)src)->sq_port = QRTR_PORT_CTRL;
    *pkt = (struct qrtr_ctrl_pkt){.cmd = htole32(QRTR_TYPE_NEW_SERVER)};
    if (mode == 1) return size;
    if (mode == 2) { errno = EAGAIN; return -1; }
    if (mode == 3) return size - 1;
    if (mode == 4) ((struct sockaddr_qrtr *)src)->sq_node++;
    if (mode == 5) pkt->cmd = htole32(QRTR_TYPE_DEL_SERVER);
    if (mode == 6) { pkt->server.service = htole32(99); return size; }
    assert(idx < 11);
    if (services[idx]) {
        pkt->server.service = htole32(services[idx]);
        pkt->server.instance = htole32(idx == 7 ? 0x101 : 2);
    }
    idx++;
    return size;
}
#define main probe_main
#define socket fake_socket
#define getsockname fake_name
#define setsockopt(fd,level,opt,value,len) ((void)(value), 0)
#define sendto fake_send
#define recvfrom fake_recv
#include "services.c"
#undef main
int main(void)
{
    assert(lookup() == 1);
    assert(pds == 1 && loc == 2 && uim == 1 && dms == 1 && nas == 1 && wds == 1);
    int expected[] = {0, 0, -EAGAIN, -EPROTO, -EPROTO, -EPROTO, -EOVERFLOW};
    for (mode = 1; mode <= 6; mode++) {
        idx = 0;
        assert(lookup() == expected[mode]);
    }
    puts("PASS local QRTR request, service counts and six boundary cases");
}
