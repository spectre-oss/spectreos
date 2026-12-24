// SPDX-License-Identifier: GPL-2.0-only
// Reload the signed database for the current domain in the isolated Lab.
#include <linux/genetlink.h>
#include <linux/nl80211.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <stdint.h>
#include <string.h>
#include <stdio.h>
#include <errno.h>

static int request(int fd, int family, int seq)
{
    struct {
        struct nlmsghdr h;
        struct genlmsghdr g;
        struct nlattr a;
        char name[8];
    } msg = {
        .h = {.nlmsg_len = NLMSG_LENGTH(GENL_HDRLEN), .nlmsg_type = family,
              .nlmsg_flags = NLM_F_REQUEST, .nlmsg_seq = seq},
        .g = {.cmd = NL80211_CMD_RELOAD_REGDB, .version = 1},
        .a = {.nla_type = CTRL_ATTR_FAMILY_NAME, .nla_len = NLA_HDRLEN + 8},
        .name = "nl80211"
    };
    if (family == GENL_ID_CTRL) {
        msg.g.cmd = CTRL_CMD_GETFAMILY;
        msg.h.nlmsg_len = sizeof(msg);
    } else {
        msg.h.nlmsg_flags |= NLM_F_ACK;
    }
    struct sockaddr_nl kernel = {.nl_family = AF_NETLINK};
    if (sendto(fd, &msg, msg.h.nlmsg_len, 0, (void *)&kernel, sizeof(kernel)) < 0)
        return -errno;
    _Alignas(struct nlmsghdr) char buf[65536];
    socklen_t len = sizeof(kernel);
    int size = recvfrom(fd, buf, sizeof(buf), MSG_TRUNC, (void *)&kernel, &len);
    if (size < 0) return -errno;
    struct nlmsghdr *h = (void *)buf;
    if (size > (int)sizeof(buf) || kernel.nl_pid || !NLMSG_OK(h, size) ||
        h->nlmsg_seq != (unsigned)seq) return -EPROTO;
    if (h->nlmsg_type == NLMSG_ERROR && h->nlmsg_len >= NLMSG_LENGTH(sizeof(struct nlmsgerr)))
        return ((struct nlmsgerr *)NLMSG_DATA(h))->error;
    if (family != GENL_ID_CTRL || h->nlmsg_type != GENL_ID_CTRL ||
        h->nlmsg_len < NLMSG_LENGTH(GENL_HDRLEN)) return -EPROTO;
    int left = h->nlmsg_len - NLMSG_LENGTH(GENL_HDRLEN);
    char *p = buf + NLMSG_LENGTH(GENL_HDRLEN);
    while (left >= (int)NLA_HDRLEN) {
        struct nlattr *a = (void *)p;
        if (a->nla_len < NLA_HDRLEN || a->nla_len > left) return -EPROTO;
        if (a->nla_type == CTRL_ATTR_FAMILY_ID && a->nla_len == NLA_HDRLEN + 2) {
            uint16_t id;
            memcpy(&id, p + NLA_HDRLEN, sizeof(id));
            return id;
        }
        left -= NLA_ALIGN(a->nla_len);
        p += NLA_ALIGN(a->nla_len);
    }
    return -ENOENT;
}

int main(void)
{
    int fd = socket(AF_NETLINK, SOCK_RAW, NETLINK_GENERIC);
    struct timeval limit = {.tv_sec = 2};
    if (fd < 0 || setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof(limit)))
        return 1;
    int id = request(fd, GENL_ID_CTRL, 1);
    int ret = id > GENL_ID_CTRL ? request(fd, id, 2) : -ENOENT;
    printf("lab-regdb family=%d reload=%d\n", id, ret);
    return ret != 0;
}
