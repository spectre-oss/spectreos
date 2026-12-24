// SPDX-License-Identifier: GPL-2.0-only
/* Direct QRTR service 400 (Qualcomm SSC) proximity & ambient light reader
 * for Xiaomi Pocophone F1 (beryllium). Zero external dependencies.
 *
 * Protocol constants verified against:
 *  - libssc (ssc-common.proto, ssc-sensor-suid.proto, ssc-sensor-proximity.proto,
 *            ssc-sensor-light.proto, src/libssc-common-private.h, src/libssc-client-private.h)
 *  - libqmi (data/qmi-service-ssc.json, src/libqmi-glib/qmi-enums-ssc.h)
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/qrtr.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#ifndef AF_QIPCRTR
#define AF_QIPCRTR 42
#endif

#define SSC_SERVICE_ID              400
#define SSC_UID_SUID                0xABABABABABABABABULL

#define QMI_FLAG_REQUEST            0x00
#define QMI_FLAG_RESPONSE           0x02
#define QMI_FLAG_INDICATION         0x04

#define QMI_MSG_SSC_CONTROL         0x0020
#define QMI_IND_SSC_REPORT_SMALL    0x0021
#define QMI_IND_SSC_REPORT_LARGE    0x0022
#define QMI_SSC_REPORT_TYPE_LARGE   0x01

#define SSC_MSG_REQ_DISABLE_REPORT  10
#define SSC_MSG_REQ_SUID            512
#define SSC_MSG_REQ_ENABLE_ONCHANGE 514
#define SSC_MSG_RSP_SUID            768
#define SSC_MSG_RSP_ENABLE_REPORT   768
#define SSC_MSG_IND_PROXIMITY       769
#define SSC_MSG_IND_MEASUREMENT     1025

static int64_t mono_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000LL + ts.tv_nsec / 1000000LL;
}

static void put_le16(uint8_t *p, uint16_t v)
{
    p[0] = (uint8_t)(v & 0xff);
    p[1] = (uint8_t)((v >> 8) & 0xff);
}

static void put_le32(uint8_t *p, uint32_t v)
{
    p[0] = (uint8_t)(v & 0xff);
    p[1] = (uint8_t)((v >> 8) & 0xff);
    p[2] = (uint8_t)((v >> 16) & 0xff);
    p[3] = (uint8_t)((v >> 24) & 0xff);
}

static void put_le64(uint8_t *p, uint64_t v)
{
    for (int i = 0; i < 8; i++)
        p[i] = (uint8_t)((v >> (8 * i)) & 0xff);
}

static uint16_t get_le16(const uint8_t *p)
{
    return (uint16_t)p[0] | ((uint16_t)p[1] << 8);
}

static uint32_t get_le32(const uint8_t *p)
{
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
           ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static uint64_t get_le64(const uint8_t *p)
{
    uint64_t v = 0;
    for (int i = 0; i < 8; i++)
        v |= (uint64_t)p[i] << (8 * i);
    return v;
}

/* Minimal protobuf writer */
struct pb_buf {
    uint8_t *data;
    size_t cap;
    size_t len;
    int err;
};

static void pb_init(struct pb_buf *b, uint8_t *data, size_t cap)
{
    b->data = data;
    b->cap = cap;
    b->len = 0;
    b->err = 0;
}

static void pb_put_byte(struct pb_buf *b, uint8_t v)
{
    if (b->len < b->cap) b->data[b->len++] = v;
    else b->err = 1;
}

static void pb_put_bytes(struct pb_buf *b, const void *src, size_t n)
{
    if (b->len + n <= b->cap) {
        if (n) memcpy(b->data + b->len, src, n);
        b->len += n;
    } else {
        b->err = 1;
    }
}

static void pb_put_varint(struct pb_buf *b, uint64_t v)
{
    do {
        uint8_t byte = (uint8_t)(v & 0x7f);
        v >>= 7;
        if (v) byte |= 0x80;
        pb_put_byte(b, byte);
    } while (v);
}

static void pb_put_fixed32(struct pb_buf *b, uint32_t v)
{
    uint8_t tmp[4];
    put_le32(tmp, v);
    pb_put_bytes(b, tmp, 4);
}

static void pb_put_fixed64(struct pb_buf *b, uint64_t v)
{
    uint8_t tmp[8];
    put_le64(tmp, v);
    pb_put_bytes(b, tmp, 8);
}

static void pb_put_len_field(struct pb_buf *b, uint32_t field, const void *src, size_t n)
{
    pb_put_varint(b, ((uint64_t)field << 3) | 2);
    pb_put_varint(b, n);
    pb_put_bytes(b, src, n);
}

/* Minimal protobuf reader */
static int pb_read_varint(const uint8_t *buf, size_t len, size_t *pos, uint64_t *out)
{
    uint64_t v = 0;
    int shift = 0;
    while (*pos < len && shift < 70) {
        uint8_t c = buf[(*pos)++];
        v |= (uint64_t)(c & 0x7f) << shift;
        if (!(c & 0x80)) {
            *out = v;
            return 0;
        }
        shift += 7;
    }
    return -1;
}

static int pb_skip_field(const uint8_t *buf, size_t len, size_t *pos, uint32_t wtype)
{
    uint64_t tmp;
    switch (wtype) {
    case 0:
        return pb_read_varint(buf, len, pos, &tmp);
    case 1:
        if (*pos + 8 > len) return -1;
        *pos += 8;
        return 0;
    case 2:
        if (pb_read_varint(buf, len, pos, &tmp) != 0) return -1;
        if (*pos + tmp > len) return -1;
        *pos += (size_t)tmp;
        return 0;
    case 5:
        if (*pos + 4 > len) return -1;
        *pos += 4;
        return 0;
    default:
        return -1;
    }
}

static size_t encode_ssc_client_req(uint8_t *out, size_t cap,
                                    uint64_t uid_low, uint64_t uid_high,
                                    uint32_t msg_id,
                                    const uint8_t *inner, size_t inner_len)
{
    uint8_t uid_buf[32], cfg_buf[16], body_buf[256];
    struct pb_buf u, c, bd, top;

    pb_init(&u, uid_buf, sizeof uid_buf);
    pb_put_byte(&u, 0x09); /* field 1, fixed64 */
    pb_put_fixed64(&u, uid_low);
    pb_put_byte(&u, 0x11); /* field 2, fixed64 */
    pb_put_fixed64(&u, uid_high);

    pb_init(&c, cfg_buf, sizeof cfg_buf);
    pb_put_byte(&c, 0x08); /* field 1: processor = 1 (APPS) */
    pb_put_varint(&c, 1);
    pb_put_byte(&c, 0x10); /* field 2: suspend_mode = 0 (WAKEUP) */
    pb_put_varint(&c, 0);

    pb_init(&bd, body_buf, sizeof body_buf);
    if (inner && inner_len > 0)
        pb_put_len_field(&bd, 2, inner, inner_len);
    pb_put_byte(&bd, 0x18); /* field 3: is_passive = false */
    pb_put_varint(&bd, 0);

    pb_init(&top, out, cap);
    pb_put_len_field(&top, 1, u.data, u.len);
    pb_put_byte(&top, 0x15); /* field 2: fixed32 msg_id */
    pb_put_fixed32(&top, msg_id);
    pb_put_len_field(&top, 3, c.data, c.len);
    pb_put_len_field(&top, 4, bd.data, bd.len);

    if (u.err || c.err || bd.err || top.err) return 0;
    return top.len;
}

static int send_qmi_ssc_control(int fd, const struct sockaddr_qrtr *dst,
                                uint16_t txn_id, const uint8_t *pb, size_t pb_len)
{
    uint8_t pkt[1024];
    size_t tlv1_val = 2 + pb_len; /* guint16 length prefix + bytes */
    size_t tlv_total = (3 + tlv1_val) + (3 + 1);
    if (7 + tlv_total > sizeof pkt || pb_len > 0xffff)
        return -1;

    pkt[0] = QMI_FLAG_REQUEST;
    put_le16(pkt + 1, txn_id);
    put_le16(pkt + 3, QMI_MSG_SSC_CONTROL);
    put_le16(pkt + 5, (uint16_t)tlv_total);

    size_t off = 7;
    /* TLV 0x01: Data (guint16 size prefix + protobuf bytes) */
    pkt[off++] = 0x01;
    put_le16(pkt + off, (uint16_t)tlv1_val); off += 2;
    put_le16(pkt + off, (uint16_t)pb_len);   off += 2;
    memcpy(pkt + off, pb, pb_len);           off += pb_len;

    /* TLV 0x10: Report Type = LARGE (0x01) */
    pkt[off++] = 0x10;
    put_le16(pkt + off, 1); off += 2;
    pkt[off++] = QMI_SSC_REPORT_TYPE_LARGE;

    ssize_t n = sendto(fd, pkt, off, 0, (const struct sockaddr *)dst, sizeof(*dst));
    return n == (ssize_t)off ? 0 : -1;
}

static int send_suid_req(int fd, const struct sockaddr_qrtr *dst,
                         uint16_t txn_id, const char *data_type)
{
    uint8_t suid_req[128], pb[256];
    struct pb_buf sb;
    pb_init(&sb, suid_req, sizeof suid_req);
    pb_put_len_field(&sb, 1, data_type, strlen(data_type));
    pb_put_byte(&sb, 0x18); /* field 3: only_default_values = true */
    pb_put_varint(&sb, 1);
    if (sb.err) return -1;

    size_t pb_len = encode_ssc_client_req(pb, sizeof pb,
                                          SSC_UID_SUID, SSC_UID_SUID,
                                          SSC_MSG_REQ_SUID,
                                          sb.data, sb.len);
    if (!pb_len) return -1;
    return send_qmi_ssc_control(fd, dst, txn_id, pb, pb_len);
}

static int send_simple_req(int fd, const struct sockaddr_qrtr *dst,
                           uint16_t txn_id, uint64_t uid_low, uint64_t uid_high,
                           uint32_t msg_id)
{
    uint8_t pb[128];
    size_t pb_len = encode_ssc_client_req(pb, sizeof pb,
                                          uid_low, uid_high,
                                          msg_id, NULL, 0);
    if (!pb_len) return -1;
    return send_qmi_ssc_control(fd, dst, txn_id, pb, pb_len);
}

struct sensor_uid {
    int found;
    uint64_t low;
    uint64_t high;
};

struct prox_state {
    struct sensor_uid prox_uid;
    struct sensor_uid light_uid;
    int prox_events;
    int has_prox;
    int near;
    int32_t distance;
    int32_t accuracy;
    int near_seen;
    int far_seen;
    int light_events;
    int has_light;
    float lux;
    int32_t light_acc;
    int qmi_resp_ok;
    int qmi_err;
};

static void parse_uid(const uint8_t *buf, size_t len, uint64_t *low, uint64_t *high)
{
    size_t pos = 0;
    uint64_t tag;
    while (pos < len && pb_read_varint(buf, len, &pos, &tag) == 0) {
        uint32_t fn = (uint32_t)(tag >> 3);
        uint32_t wt = (uint32_t)(tag & 7);
        if (fn == 1 && wt == 1 && pos + 8 <= len) {
            *low = get_le64(buf + pos);
            pos += 8;
        } else if (fn == 2 && wt == 1 && pos + 8 <= len) {
            *high = get_le64(buf + pos);
            pos += 8;
        } else if (pb_skip_field(buf, len, &pos, wt) != 0) {
            break;
        }
    }
}

static void parse_suid_resp(struct prox_state *st, const uint8_t *buf, size_t len)
{
    char dtype[64] = {0};
    struct sensor_uid uid = {0};
    size_t pos = 0;
    uint64_t tag, slen;
    while (pos < len && pb_read_varint(buf, len, &pos, &tag) == 0) {
        uint32_t fn = (uint32_t)(tag >> 3);
        uint32_t wt = (uint32_t)(tag & 7);
        if (fn == 1 && wt == 2) {
            if (pb_read_varint(buf, len, &pos, &slen) != 0 || pos + slen > len) break;
            size_t cpy = slen < sizeof(dtype) - 1 ? (size_t)slen : sizeof(dtype) - 1;
            memcpy(dtype, buf + pos, cpy);
            dtype[cpy] = '\0';
            pos += (size_t)slen;
        } else if (fn == 2 && wt == 2) {
            if (pb_read_varint(buf, len, &pos, &slen) != 0 || pos + slen > len) break;
            if (!uid.found) {
                parse_uid(buf + pos, (size_t)slen, &uid.low, &uid.high);
                uid.found = 1;
            }
            pos += (size_t)slen;
        } else if (pb_skip_field(buf, len, &pos, wt) != 0) {
            break;
        }
    }
    if (!uid.found) return;
    if (!strcmp(dtype, "proximity") && !st->prox_uid.found)
        st->prox_uid = uid;
    else if (!strcmp(dtype, "ambient_light") && !st->light_uid.found)
        st->light_uid = uid;
}

static void parse_prox_resp(struct prox_state *st, const uint8_t *buf, size_t len)
{
    uint64_t tag, val;
    size_t pos = 0;
    int got_near = 0, near = 0;
    int32_t dist = 0, acc = 0;
    while (pos < len && pb_read_varint(buf, len, &pos, &tag) == 0) {
        uint32_t fn = (uint32_t)(tag >> 3);
        uint32_t wt = (uint32_t)(tag & 7);
        if (wt == 0) {
            if (pb_read_varint(buf, len, &pos, &val) != 0) break;
            if (fn == 1) { near = val ? 1 : 0; got_near = 1; }
            else if (fn == 2) dist = (int32_t)val;
            else if (fn == 3) acc = (int32_t)val;
        } else if (pb_skip_field(buf, len, &pos, wt) != 0) {
            break;
        }
    }
    if (got_near) {
        st->has_prox = 1;
        st->near = near;
        st->distance = dist;
        st->accuracy = acc;
        st->prox_events++;
        if (near) st->near_seen++; else st->far_seen++;
    }
}

static void parse_light_resp(struct prox_state *st, const uint8_t *buf, size_t len)
{
    uint64_t tag, val;
    size_t pos = 0;
    int got_lux = 0;
    float lux = 0.0f;
    int32_t acc = 0;
    while (pos < len && pb_read_varint(buf, len, &pos, &tag) == 0) {
        uint32_t fn = (uint32_t)(tag >> 3);
        uint32_t wt = (uint32_t)(tag & 7);
        if (fn == 1 && wt == 5 && pos + 4 <= len) {
            uint32_t bits = get_le32(buf + pos);
            pos += 4;
            if (!got_lux) {
                memcpy(&lux, &bits, sizeof lux);
                got_lux = 1;
            }
        } else if (fn == 1 && wt == 2) {
            if (pb_read_varint(buf, len, &pos, &val) != 0 || pos + val > len) break;
            if (!got_lux && val >= 4) {
                uint32_t bits = get_le32(buf + pos);
                memcpy(&lux, &bits, sizeof lux);
                got_lux = 1;
            }
            pos += (size_t)val;
        } else if (fn == 2 && wt == 0) {
            if (pb_read_varint(buf, len, &pos, &val) != 0) break;
            acc = (int32_t)val;
        } else if (pb_skip_field(buf, len, &pos, wt) != 0) {
            break;
        }
    }
    if (got_lux) {
        st->has_light = 1;
        st->lux = lux;
        st->light_acc = acc;
        st->light_events++;
    }
}

static void parse_ssc_response(struct prox_state *st, const uint8_t *buf, size_t len)
{
    uint64_t uid_low = 0, uid_high = 0;
    size_t pos = 0;
    uint64_t tag, slen;

    /* Pass 1: find UID */
    while (pos < len && pb_read_varint(buf, len, &pos, &tag) == 0) {
        uint32_t fn = (uint32_t)(tag >> 3);
        uint32_t wt = (uint32_t)(tag & 7);
        if (fn == 1 && wt == 2) {
            if (pb_read_varint(buf, len, &pos, &slen) != 0 || pos + slen > len) break;
            parse_uid(buf + pos, (size_t)slen, &uid_low, &uid_high);
            pos += (size_t)slen;
        } else if (pb_skip_field(buf, len, &pos, wt) != 0) {
            break;
        }
    }

    /* Pass 2: process repeated response bodies */
    pos = 0;
    while (pos < len && pb_read_varint(buf, len, &pos, &tag) == 0) {
        uint32_t fn = (uint32_t)(tag >> 3);
        uint32_t wt = (uint32_t)(tag & 7);
        if (fn == 2 && wt == 2) {
            if (pb_read_varint(buf, len, &pos, &slen) != 0 || pos + slen > len) break;
            const uint8_t *body = buf + pos;
            size_t blen = (size_t)slen;
            pos += blen;

            uint32_t msg_id = 0;
            const uint8_t *msg = NULL;
            size_t msg_len = 0;
            size_t bp = 0;
            uint64_t btag, bslen;
            while (bp < blen && pb_read_varint(body, blen, &bp, &btag) == 0) {
                uint32_t bfn = (uint32_t)(btag >> 3);
                uint32_t bwt = (uint32_t)(btag & 7);
                if (bfn == 1 && bwt == 5 && bp + 4 <= blen) {
                    msg_id = get_le32(body + bp);
                    bp += 4;
                } else if (bfn == 3 && bwt == 2) {
                    if (pb_read_varint(body, blen, &bp, &bslen) != 0 || bp + bslen > blen) break;
                    msg = body + bp;
                    msg_len = (size_t)bslen;
                    bp += msg_len;
                } else if (pb_skip_field(body, blen, &bp, bwt) != 0) {
                    break;
                }
            }
            if (!msg) continue;
            if (uid_low == SSC_UID_SUID && uid_high == SSC_UID_SUID && msg_id == SSC_MSG_RSP_SUID) {
                parse_suid_resp(st, msg, msg_len);
            } else if (st->prox_uid.found && uid_low == st->prox_uid.low && uid_high == st->prox_uid.high) {
                if (msg_id == SSC_MSG_IND_PROXIMITY)
                    parse_prox_resp(st, msg, msg_len);
                else if (msg_id == SSC_MSG_IND_MEASUREMENT && msg_len >= 4) {
                    /* Fallback for sensors emitting float measurement */
                    uint64_t mtag;
                    size_t mp = 0;
                    if (pb_read_varint(msg, msg_len, &mp, &mtag) == 0 && (mtag >> 3) == 1) {
                        uint32_t wt2 = (uint32_t)(mtag & 7);
                        float d = 0.0f;
                        if (wt2 == 5 && mp + 4 <= msg_len) {
                            uint32_t bits = get_le32(msg + mp);
                            memcpy(&d, &bits, 4);
                        } else if (wt2 == 2) {
                            uint64_t plen;
                            if (pb_read_varint(msg, msg_len, &mp, &plen) == 0 && plen >= 4 && mp + plen <= msg_len) {
                                uint32_t bits = get_le32(msg + mp);
                                memcpy(&d, &bits, 4);
                            }
                        }
                        st->has_prox = 1;
                        st->near = (d < 5.0f && d >= 0.0f) ? 1 : 0;
                        st->distance = (int32_t)d;
                        st->prox_events++;
                        if (st->near) st->near_seen++; else st->far_seen++;
                    }
                }
            } else if (st->light_uid.found && uid_low == st->light_uid.low && uid_high == st->light_uid.high) {
                if (msg_id == SSC_MSG_IND_MEASUREMENT)
                    parse_light_resp(st, msg, msg_len);
            }
        } else if (pb_skip_field(buf, len, &pos, wt) != 0) {
            break;
        }
    }
}

static void handle_qmi_pkt(struct prox_state *st, const uint8_t *buf, size_t len)
{
    if (len < 7) return;
    uint8_t flags = buf[0];
    uint16_t msg_id = get_le16(buf + 3);
    uint16_t tlv_len = get_le16(buf + 5);
    if (7 + (size_t)tlv_len > len) return;

    const uint8_t *p = buf + 7;
    const uint8_t *end = p + tlv_len;

    if (flags == QMI_FLAG_RESPONSE && msg_id == QMI_MSG_SSC_CONTROL) {
        while (p + 3 <= end) {
            uint8_t type = p[0];
            uint16_t tl = get_le16(p + 1);
            p += 3;
            if (p + tl > end) break;
            if (type == 0x02 && tl == 4) {
                uint16_t res = get_le16(p);
                uint16_t err = get_le16(p + 2);
                if (res == 0) st->qmi_resp_ok++;
                else st->qmi_err = err;
            }
            p += tl;
        }
        return;
    }

    if (flags == QMI_FLAG_INDICATION &&
        (msg_id == QMI_IND_SSC_REPORT_SMALL || msg_id == QMI_IND_SSC_REPORT_LARGE)) {
        while (p + 3 <= end) {
            uint8_t type = p[0];
            uint16_t tl = get_le16(p + 1);
            p += 3;
            if (p + tl > end) break;
            if (type == 0x02 && tl >= 2) {
                uint16_t pb_len = get_le16(p);
                if (2 + (size_t)pb_len <= tl)
                    parse_ssc_response(st, p + 2, pb_len);
            }
            p += tl;
        }
    }
}

static void update_report_kv(const char *slpi_st, const char *state,
                             const char *raw, const char *lux, const char *last)
{
    FILE *in = fopen("/tmp/report", "r");
    FILE *out = fopen("/tmp/report.tmp", "w");
    if (!out) {
        if (in) fclose(in);
        return;
    }
    int inserted = 0;
    char ln[512];
    if (in) {
        while (fgets(ln, sizeof ln, in)) {
            if (!strncmp(ln, "prox_slpi=", 10) ||
                !strncmp(ln, "prox_state=", 11) ||
                !strncmp(ln, "prox_raw=", 9) ||
                !strncmp(ln, "prox_lux=", 9) ||
                !strncmp(ln, "prox_last=", 10))
                continue;
            if (!strcmp(ln, "SPECTRE_LAB_INVENTORY_END\n") && !inserted) {
                if (slpi_st) fprintf(out, "prox_slpi=%s\n", slpi_st);
                if (state)   fprintf(out, "prox_state=%s\n", state);
                if (raw)     fprintf(out, "prox_raw=%s\n", raw);
                if (lux)     fprintf(out, "prox_lux=%s\n", lux);
                if (last)    fprintf(out, "prox_last=%s\n", last);
                inserted = 1;
            }
            fputs(ln, out);
        }
        fclose(in);
    }
    if (!inserted) {
        if (slpi_st) fprintf(out, "prox_slpi=%s\n", slpi_st);
        if (state)   fprintf(out, "prox_state=%s\n", state);
        if (raw)     fprintf(out, "prox_raw=%s\n", raw);
        if (lux)     fprintf(out, "prox_lux=%s\n", lux);
        if (last)    fprintf(out, "prox_last=%s\n", last);
    }
    fclose(out);
    (void)rename("/tmp/report.tmp", "/tmp/report");
}

static void save_prox_result(const char *slpi_st, const char *state,
                             const char *raw, const char *lux, const char *last)
{
    FILE *f = fopen("/tmp/prox-result", "w");
    if (f) {
        if (slpi_st) fprintf(f, "prox_slpi=%s\n", slpi_st);
        if (state)   fprintf(f, "prox_state=%s\n", state);
        if (raw)     fprintf(f, "prox_raw=%s\n", raw);
        if (lux)     fprintf(f, "prox_lux=%s\n", lux);
        if (last)    fprintf(f, "prox_last=%s\n", last);
        fclose(f);
    }
    update_report_kv(slpi_st, state, raw, lux, last);
}

static int lookup_ssc(int fd, uint32_t local_node, struct sockaddr_qrtr *out_srv, int timeout_ms)
{
    struct sockaddr_qrtr ctrl = {
        .sq_family = AF_QIPCRTR,
        .sq_node = local_node,
        .sq_port = QRTR_PORT_CTRL,
    };
    struct qrtr_ctrl_pkt req = {0};
    req.cmd = QRTR_TYPE_NEW_LOOKUP;
    req.server.service = SSC_SERVICE_ID;
    req.server.instance = 0;

    int64_t deadline = mono_ms() + timeout_ms;
    int64_t next_send = 0;
    while (mono_ms() < deadline) {
        int64_t now = mono_ms();
        if (now >= next_send) {
            (void)sendto(fd, &req, sizeof(req), 0, (const struct sockaddr *)&ctrl, sizeof(ctrl));
            next_send = now + 500;
        }
        struct pollfd pfd = { .fd = fd, .events = POLLIN };
        int wait = (int)(next_send - mono_ms());
        if (wait < 10) wait = 10;
        if (wait > 250) wait = 250;
        int r = poll(&pfd, 1, wait);
        if (r > 0 && (pfd.revents & POLLIN)) {
            struct qrtr_ctrl_pkt pkt = {0};
            struct sockaddr_qrtr src = {0};
            socklen_t slen = sizeof(src);
            ssize_t n = recvfrom(fd, &pkt, sizeof(pkt), 0, (struct sockaddr *)&src, &slen);
            if (n >= (ssize_t)sizeof(pkt) &&
                pkt.cmd == QRTR_TYPE_NEW_SERVER &&
                pkt.server.service == SSC_SERVICE_ID &&
                pkt.server.node != 0 &&
                pkt.server.port != 0) {
                memset(out_srv, 0, sizeof(*out_srv));
                out_srv->sq_family = AF_QIPCRTR;
                out_srv->sq_node = pkt.server.node;
                out_srv->sq_port = pkt.server.port;
                return 0;
            }
        }
    }
    return -1;
}

int main(int argc, char **argv)
{
    int duration_s = 3;
    int quiet = 0;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "--duration") && i + 1 < argc) {
            duration_s = atoi(argv[++i]);
            if (duration_s < 1) duration_s = 1;
            if (duration_s > 15) duration_s = 15;
        } else if (!strcmp(argv[i], "--quiet")) {
            quiet = 1;
        }
    }

    int fd = socket(AF_QIPCRTR, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    if (fd < 0) {
        char msg[128];
        snprintf(msg, sizeof msg, "PROX_ERR socket errno=%d", errno);
        save_prox_result("error", "unavailable", "n/a", "n/a", msg);
        if (!quiet) puts(msg);
        return 1;
    }

    struct sockaddr_qrtr local = {0};
    socklen_t llen = sizeof(local);
    if (getsockname(fd, (struct sockaddr *)&local, &llen) < 0) {
        char msg[128];
        snprintf(msg, sizeof msg, "PROX_ERR getsockname errno=%d", errno);
        save_prox_result("error", "unavailable", "n/a", "n/a", msg);
        if (!quiet) puts(msg);
        close(fd);
        return 1;
    }
    local.sq_family = AF_QIPCRTR;
    local.sq_port = 0;
    if (bind(fd, (struct sockaddr *)&local, sizeof(local)) < 0) {
        char msg[128];
        snprintf(msg, sizeof msg, "PROX_ERR bind node=%u errno=%d", local.sq_node, errno);
        save_prox_result("error", "unavailable", "n/a", "n/a", msg);
        if (!quiet) puts(msg);
        close(fd);
        return 1;
    }
    llen = sizeof(local);
    (void)getsockname(fd, (struct sockaddr *)&local, &llen);

    struct sockaddr_qrtr ssc = {0};
    if (lookup_ssc(fd, local.sq_node, &ssc, 10000) != 0) {
        const char *msg = "PROX_ERR qrtr_lookup service_400_missing";
        save_prox_result("no_ssc_400", "waiting", "n/a", "n/a", msg);
        if (!quiet) puts(msg);
        close(fd);
        return 1;
    }

    struct prox_state st = {0};
    uint16_t txn = 1;

    /* Discover proximity and ambient_light SUIDs */
    if (send_suid_req(fd, &ssc, txn++, "proximity") != 0 ||
        send_suid_req(fd, &ssc, txn++, "ambient_light") != 0) {
        const char *msg = "PROX_ERR send_suid failed";
        save_prox_result("ssc_up", "error", "n/a", "n/a", msg);
        if (!quiet) puts(msg);
        close(fd);
        return 1;
    }

    uint8_t rx[8192];
    int64_t suid_deadline = mono_ms() + 3000;
    while (mono_ms() < suid_deadline && (!st.prox_uid.found || !st.light_uid.found)) {
        struct pollfd pfd = { .fd = fd, .events = POLLIN };
        if (poll(&pfd, 1, 200) > 0 && (pfd.revents & POLLIN)) {
            ssize_t n = recv(fd, rx, sizeof(rx), 0);
            if (n > 0) handle_qmi_pkt(&st, rx, (size_t)n);
        }
    }

    if (!st.prox_uid.found) {
        char msg[128];
        snprintf(msg, sizeof msg, "PROX_ERR no_prox_suid qmi_ok=%d qmi_err=%d",
                 st.qmi_resp_ok, st.qmi_err);
        save_prox_result("ssc_up", "no_suid", "n/a", "n/a", msg);
        if (!quiet) puts(msg);
        close(fd);
        return 1;
    }

    /* Enable ON_CHANGE streaming for proximity (and ambient_light if found) */
    (void)send_simple_req(fd, &ssc, txn++, st.prox_uid.low, st.prox_uid.high,
                          SSC_MSG_REQ_ENABLE_ONCHANGE);
    if (st.light_uid.found) {
        (void)send_simple_req(fd, &ssc, txn++, st.light_uid.low, st.light_uid.high,
                              SSC_MSG_REQ_ENABLE_ONCHANGE);
    }

    int64_t end_ms = mono_ms() + (int64_t)duration_s * 1000LL;
    while (mono_ms() < end_ms) {
        int wait = (int)(end_ms - mono_ms());
        if (wait < 10) wait = 10;
        if (wait > 250) wait = 250;
        struct pollfd pfd = { .fd = fd, .events = POLLIN };
        if (poll(&pfd, 1, wait) > 0 && (pfd.revents & POLLIN)) {
            ssize_t n = recv(fd, rx, sizeof(rx), 0);
            if (n > 0) handle_qmi_pkt(&st, rx, (size_t)n);
        }
    }

    /* Disable reports cleanly */
    (void)send_simple_req(fd, &ssc, txn++, st.prox_uid.low, st.prox_uid.high,
                          SSC_MSG_REQ_DISABLE_REPORT);
    if (st.light_uid.found) {
        (void)send_simple_req(fd, &ssc, txn++, st.light_uid.low, st.light_uid.high,
                              SSC_MSG_REQ_DISABLE_REPORT);
    }
    close(fd);

    char slpi_s[64], state_s[32], raw_s[48], lux_s[48], summary[180];
    snprintf(slpi_s, sizeof slpi_s, "running (QRTR 400 %u:%u)", ssc.sq_node, ssc.sq_port);
    if (st.has_light)
        snprintf(lux_s, sizeof lux_s, "%.1f lux", (double)st.lux);
    else
        snprintf(lux_s, sizeof lux_s, "n/a");

    if (!st.has_prox) {
        snprintf(summary, sizeof summary,
                 "PROX_ERR no_events qmi_ok=%d qmi_err=%d lux=%s",
                 st.qmi_resp_ok, st.qmi_err, st.has_light ? lux_s : "n/a");
        save_prox_result(slpi_s, "no_event", "n/a", lux_s, summary);
        if (!quiet) puts(summary);
        return 1;
    }

    snprintf(state_s, sizeof state_s, "%s", st.near ? "NEAR" : "FAR");
    snprintf(raw_s, sizeof raw_s, "%d (acc %d)", st.distance, st.accuracy);
    if (st.has_light) {
        snprintf(summary, sizeof summary,
                 "PROX_OK state=%s raw=%d acc=%d events=%d near=%d far=%d lux=%.1f",
                 state_s, st.distance, st.accuracy, st.prox_events,
                 st.near_seen, st.far_seen, (double)st.lux);
    } else {
        snprintf(summary, sizeof summary,
                 "PROX_OK state=%s raw=%d acc=%d events=%d near=%d far=%d lux=n/a",
                 state_s, st.distance, st.accuracy, st.prox_events,
                 st.near_seen, st.far_seen);
    }
    save_prox_result(slpi_s, state_s, raw_s, lux_s, summary);
    if (!quiet) puts(summary);
    return 0;
}
