// SPDX-License-Identifier: GPL-3.0-only
/* Static ARM64 WCN3990 Bluetooth/BLE 5s RF scanner via Linux BT MGMT socket.
 * Sets stable local public address 02:53:50:46:31:01 if controller reports 00:00:00:00:00:00.
 * Outputs /tmp/bt-result and stdout summary (BT_OK ... / BT_ERR ...).
 */
#define _GNU_SOURCE
#include <errno.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#define AF_BLUETOOTH_NUM 31
#define BTPROTO_HCI_NUM 1
#define HCI_DEV_NONE_NUM 0xffff
#define HCI_CHANNEL_CONTROL_NUM 3

#define MGMT_OP_READ_INFO 0x0004
#define MGMT_OP_SET_POWERED 0x0005
#define MGMT_OP_SET_LE 0x000D
#define MGMT_OP_START_DISCOVERY 0x0023
#define MGMT_OP_STOP_DISCOVERY 0x0024
#define MGMT_OP_SET_PUBLIC_ADDRESS 0x0039

#define MGMT_EV_CMD_COMPLETE 0x0001
#define MGMT_EV_CMD_STATUS 0x0002
#define MGMT_EV_DEVICE_FOUND 0x0012

struct sockaddr_hci_raw {
    sa_family_t hci_family;
    unsigned short hci_dev;
    unsigned short hci_channel;
};

struct mgmt_hdr {
    uint16_t opcode;
    uint16_t index;
    uint16_t len;
} __attribute__((packed));

struct bt_dev {
    uint8_t addr[6];
    int8_t rssi;
    char name[36];
};

static void write_result(const char *status_line, const struct bt_dev *devs, int n)
{
    FILE *f = fopen("/tmp/bt-result", "w");
    if (!f) return;
    fprintf(f, "%s\n", status_line);
    int limit = n < 6 ? n : 6;
    for (int i = 0; i < limit; i++) {
        const uint8_t *a = devs[i].addr;
        fprintf(f, "bt_dev=%02X:%02X:%02X:%02X:%02X:%02X %d dBm %s\n",
                a[5], a[4], a[3], a[2], a[1], a[0],
                (int)devs[i].rssi, devs[i].name[0] ? devs[i].name : "(unnamed)");
    }
    fclose(f);
}

static int send_mgmt(int fd, uint16_t opcode, uint16_t index, const void *data, uint16_t len)
{
    uint8_t buf[128];
    if (sizeof(struct mgmt_hdr) + len > sizeof buf) return -1;
    struct mgmt_hdr h = { .opcode = opcode, .index = index, .len = len };
    memcpy(buf, &h, sizeof h);
    if (len && data) memcpy(buf + sizeof h, data, len);
    ssize_t n = write(fd, buf, sizeof h + len);
    return n < 0 ? -errno : 0;
}

static int wait_cmd(int fd, uint16_t opcode, uint8_t *out_data, size_t out_sz, size_t *out_len)
{
    struct timespec end;
    clock_gettime(CLOCK_MONOTONIC, &end);
    end.tv_sec += 4;
    for (;;) {
        struct timespec now;
        clock_gettime(CLOCK_MONOTONIC, &now);
        long rem = (end.tv_sec - now.tv_sec) * 1000L + (end.tv_nsec - now.tv_nsec) / 1000000L;
        if (rem <= 0) return -ETIMEDOUT;
        struct pollfd p = { .fd = fd, .events = POLLIN };
        int pr = poll(&p, 1, (int)rem);
        if (pr <= 0) return -ETIMEDOUT;
        uint8_t buf[1024];
        ssize_t n = read(fd, buf, sizeof buf);
        if (n < (ssize_t)sizeof(struct mgmt_hdr)) continue;
        const struct mgmt_hdr *h = (const struct mgmt_hdr *)buf;
        const uint8_t *body = buf + sizeof(*h);
        size_t blen = (size_t)n - sizeof(*h);
        if (h->opcode == MGMT_EV_CMD_COMPLETE && blen >= 3) {
            uint16_t op;
            memcpy(&op, body, 2);
            uint8_t status = body[2];
            if (op == opcode) {
                if (out_data && out_len) {
                    size_t cpy = blen - 3;
                    if (cpy > out_sz) cpy = out_sz;
                    memcpy(out_data, body + 3, cpy);
                    *out_len = cpy;
                }
                return status;
            }
        } else if (h->opcode == MGMT_EV_CMD_STATUS && blen >= 3) {
            uint16_t op;
            memcpy(&op, body, 2);
            uint8_t status = body[2];
            if (op == opcode) return status;
        }
    }
}

static void parse_eir_name(const uint8_t *eir, size_t len, char *out, size_t sz)
{
    out[0] = '\0';
    size_t pos = 0;
    while (pos + 2 <= len) {
        uint8_t flen = eir[pos];
        if (!flen || pos + 1 + flen > len) break;
        uint8_t type = eir[pos + 1];
        if (type == 0x09 || (type == 0x08 && !out[0])) {
            size_t nlen = flen - 1;
            if (nlen >= sz) nlen = sz - 1;
            for (size_t i = 0; i < nlen; i++) {
                uint8_t c = eir[pos + 2 + i];
                out[i] = (c >= 0x20 && c <= 0x7e) ? (char)c : '?';
            }
            out[nlen] = '\0';
            if (type == 0x09) return;
        }
        pos += 1 + flen;
    }
}

int main(void)
{
    /* Wait briefly for hci0 setup after boot */
    struct stat st;
    for (int i = 0; i < 40; i++) {
        if (stat("/sys/class/bluetooth/hci0", &st) == 0) break;
        usleep(100000);
    }
    if (stat("/sys/class/bluetooth/hci0", &st) != 0) {
        write_result("bt_scan=ERR hci0 not present", NULL, 0);
        printf("BT_ERR no_hci0\n");
        return 1;
    }

    int fd = socket(AF_BLUETOOTH_NUM, SOCK_RAW | SOCK_CLOEXEC, BTPROTO_HCI_NUM);
    if (fd < 0) {
        char msg[96];
        snprintf(msg, sizeof msg, "bt_scan=ERR socket errno=%d", errno);
        write_result(msg, NULL, 0);
        printf("BT_ERR socket errno=%d\n", errno);
        return 1;
    }
    struct sockaddr_hci_raw sa = {
        .hci_family = AF_BLUETOOTH_NUM,
        .hci_dev = HCI_DEV_NONE_NUM,
        .hci_channel = HCI_CHANNEL_CONTROL_NUM,
    };
    if (bind(fd, (struct sockaddr *)&sa, sizeof sa) < 0) {
        char msg[96];
        snprintf(msg, sizeof msg, "bt_scan=ERR bind errno=%d", errno);
        write_result(msg, NULL, 0);
        printf("BT_ERR bind errno=%d\n", errno);
        close(fd);
        return 1;
    }

    uint8_t info[320];
    size_t ilen = 0;
    const uint8_t pub[6] = { 0x01, 0x31, 0x46, 0x50, 0x53, 0x02 }; /* 02:53:50:46:31:01 */
    int r = -1;
    for (int attempt = 0; attempt < 15; attempt++) {
        int sr = send_mgmt(fd, MGMT_OP_READ_INFO, 0, NULL, 0);
        if (sr < 0) {
            char msg[96];
            snprintf(msg, sizeof msg, "bt_scan=ERR send_read_info errno=%d", -sr);
            write_result(msg, NULL, 0);
            printf("BT_ERR send_read_info errno=%d\n", -sr);
            close(fd);
            return 1;
        }
        r = wait_cmd(fd, MGMT_OP_READ_INFO, info, sizeof info, &ilen);
        if (r == 0 && ilen >= 6)
            break;
        /* WCN3990 starts HCI_UNCONFIGURED (status 0x11) until public-addr is assigned. */
        if (r == 0x11) {
            (void)send_mgmt(fd, MGMT_OP_SET_PUBLIC_ADDRESS, 0, pub, 6);
            (void)wait_cmd(fd, MGMT_OP_SET_PUBLIC_ADDRESS, NULL, 0, NULL);
        }
        usleep(200000);
    }
    if (r != 0 || ilen < 6) {
        char msg[96];
        snprintf(msg, sizeof msg, "bt_scan=ERR read_info status=%d", r);
        write_result(msg, NULL, 0);
        printf("BT_ERR read_info status=%d\n", r);
        close(fd);
        return 1;
    }

    uint8_t bdaddr[6];
    memcpy(bdaddr, info, 6);
    int all_zero = !(bdaddr[0] | bdaddr[1] | bdaddr[2] | bdaddr[3] | bdaddr[4] | bdaddr[5]);
    if (all_zero) {
        (void)send_mgmt(fd, MGMT_OP_SET_PUBLIC_ADDRESS, 0, pub, 6);
        int sr = wait_cmd(fd, MGMT_OP_SET_PUBLIC_ADDRESS, NULL, 0, NULL);
        if (sr == 0) memcpy(bdaddr, pub, 6);
    }

    char addr_str[24];
    snprintf(addr_str, sizeof addr_str, "%02X:%02X:%02X:%02X:%02X:%02X",
             bdaddr[5], bdaddr[4], bdaddr[3], bdaddr[2], bdaddr[1], bdaddr[0]);

    uint8_t one = 1;
    (void)send_mgmt(fd, MGMT_OP_SET_LE, 0, &one, 1);
    (void)wait_cmd(fd, MGMT_OP_SET_LE, NULL, 0, NULL);

    (void)send_mgmt(fd, MGMT_OP_SET_POWERED, 0, &one, 1);
    int pr = wait_cmd(fd, MGMT_OP_SET_POWERED, NULL, 0, NULL);
    if (pr != 0) {
        char msg[128];
        snprintf(msg, sizeof msg, "bt_scan=ERR power_on status=%d addr=%s", pr, addr_str);
        write_result(msg, NULL, 0);
        printf("BT_ERR power_on status=%d addr=%s\n", pr, addr_str);
        close(fd);
        return 1;
    }

    /* Dual BR/EDR + LE discovery (0x07) */
    uint8_t dtype = 0x07;
    (void)send_mgmt(fd, MGMT_OP_START_DISCOVERY, 0, &dtype, 1);
    int dr = wait_cmd(fd, MGMT_OP_START_DISCOVERY, NULL, 0, NULL);
    if (dr != 0 && dr != 0x0a /* already busy */) {
        /* Fallback to LE-only (0x06) if BR/EDR discovery isn't ready */
        dtype = 0x06;
        (void)send_mgmt(fd, MGMT_OP_START_DISCOVERY, 0, &dtype, 1);
        dr = wait_cmd(fd, MGMT_OP_START_DISCOVERY, NULL, 0, NULL);
    }
    if (dr != 0 && dr != 0x0a) {
        char msg[128];
        snprintf(msg, sizeof msg, "bt_scan=ERR discovery status=%d addr=%s", dr, addr_str);
        write_result(msg, NULL, 0);
        printf("BT_ERR discovery status=%d addr=%s\n", dr, addr_str);
        close(fd);
        return 1;
    }

    struct bt_dev devs[16];
    int ndevs = 0;
    struct timespec end;
    clock_gettime(CLOCK_MONOTONIC, &end);
    end.tv_sec += 5;

    for (;;) {
        struct timespec now;
        clock_gettime(CLOCK_MONOTONIC, &now);
        long rem = (end.tv_sec - now.tv_sec) * 1000L + (end.tv_nsec - now.tv_nsec) / 1000000L;
        if (rem <= 0) break;
        struct pollfd p = { .fd = fd, .events = POLLIN };
        int rv = poll(&p, 1, (int)rem);
        if (rv <= 0) continue;
        uint8_t buf[1024];
        ssize_t n = read(fd, buf, sizeof buf);
        if (n < (ssize_t)(sizeof(struct mgmt_hdr) + 14)) continue;
        const struct mgmt_hdr *h = (const struct mgmt_hdr *)buf;
        if (h->opcode != MGMT_EV_DEVICE_FOUND) continue;
        const uint8_t *body = buf + sizeof(*h);
        size_t blen = (size_t)n - sizeof(*h);
        uint16_t eir_len = 0;
        memcpy(&eir_len, body + 12, 2);
        if ((size_t)14 + eir_len > blen) eir_len = (uint16_t)(blen - 14);
        int8_t rssi = (int8_t)body[7];
        char name[36];
        parse_eir_name(body + 14, eir_len, name, sizeof name);

        int idx = -1;
        for (int i = 0; i < ndevs; i++) {
            if (!memcmp(devs[i].addr, body, 6)) { idx = i; break; }
        }
        if (idx < 0 && ndevs < 16) {
            idx = ndevs++;
            memcpy(devs[idx].addr, body, 6);
            devs[idx].rssi = rssi;
            snprintf(devs[idx].name, sizeof devs[idx].name, "%s", name);
        } else if (idx >= 0) {
            if (rssi > devs[idx].rssi) devs[idx].rssi = rssi;
            if (!devs[idx].name[0] && name[0])
                snprintf(devs[idx].name, sizeof devs[idx].name, "%s", name);
        }
    }

    (void)send_mgmt(fd, MGMT_OP_STOP_DISCOVERY, 0, &dtype, 1);
    (void)wait_cmd(fd, MGMT_OP_STOP_DISCOVERY, NULL, 0, NULL);
    close(fd);

    char msg[128];
    snprintf(msg, sizeof msg, "bt_scan=OK found=%d addr=%s", ndevs, addr_str);
    write_result(msg, devs, ndevs);
    printf("BT_OK found=%d addr=%s\n", ndevs, addr_str);
    fflush(stdout);
    return 0;
}
