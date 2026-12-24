// SPDX-License-Identifier: GPL-3.0-only
/* Lightweight read-only Venus V4L2 M2M, ALSA, and remoteproc enumeration helper. */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/videodev2.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

static void dump_formats(int fd, const char *label, enum v4l2_buf_type type)
{
    printf("%s=", label);
    int n = 0;
    for (uint32_t i = 0; i < 32; i++) {
        struct v4l2_fmtdesc d = { .index = i, .type = type };
        if (ioctl(fd, VIDIOC_ENUM_FMT, &d) < 0) break;
        char fcc[5] = {
            (char)(d.pixelformat & 0xff),
            (char)((d.pixelformat >> 8) & 0xff),
            (char)((d.pixelformat >> 16) & 0xff),
            (char)((d.pixelformat >> 24) & 0xff),
            '\0',
        };
        printf("%s%s", n ? "," : "", fcc);
        n++;
    }
    if (!n) printf("none");
    printf("\n");
}

static void read_line_trim(const char *path, char *buf, size_t sz)
{
    buf[0] = '\0';
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return;
    ssize_t n = read(fd, buf, sz - 1);
    close(fd);
    if (n <= 0) return;
    buf[n] = '\0';
    for (ssize_t i = 0; i < n; i++)
        if (buf[i] == '\n' || buf[i] == '\r') { buf[i] = '\0'; break; }
}

static int venus_ready(void)
{
    for (int i = 0; i < 64; i++) {
        char dev[32];
        snprintf(dev, sizeof dev, "/dev/video%d", i);
        int fd = open(dev, O_RDWR | O_CLOEXEC | O_NONBLOCK);
        if (fd < 0) continue;
        struct v4l2_capability cap = {0};
        int ok = (ioctl(fd, VIDIOC_QUERYCAP, &cap) == 0 &&
                  !strcmp((const char *)cap.driver, "qcom-venus"));
        close(fd);
        if (ok) return 1;
    }
    return 0;
}

static int alsa_ready(void)
{
    FILE *af = fopen("/proc/asound/cards", "r");
    if (!af) return 0;
    char line[256];
    int ok = 0;
    while (fgets(line, sizeof line, af)) {
        if (strstr(line, "no soundcards")) { ok = 0; break; }
        if (line[0] && line[0] != '\n') ok = 1;
    }
    fclose(af);
    return ok;
}

int main(void)
{
    /* Wait up to 6 s in 250 ms steps for async remoteproc/venus/sound bring-up */
    for (int step = 0; step < 24; step++) {
        if (venus_ready() && alsa_ready()) break;
        usleep(250000);
    }

    /* Remoteproc states */
    DIR *rd = opendir("/sys/class/remoteproc");
    if (rd) {
        struct dirent *de;
        while ((de = readdir(rd)) != NULL) {
            if (strncmp(de->d_name, "remoteproc", 10)) continue;
            char pn[128], ps[128], name[64], state[64];
            snprintf(pn, sizeof pn, "/sys/class/remoteproc/%.64s/name", de->d_name);
            snprintf(ps, sizeof ps, "/sys/class/remoteproc/%.64s/state", de->d_name);
            read_line_trim(pn, name, sizeof name);
            read_line_trim(ps, state, sizeof state);
            printf("fw_rproc=%s:%s:%s\n", de->d_name, name, state);
        }
        closedir(rd);
    }

    /* Venus V4L2 M2M format enumeration */
    int venus_found = 0;
    for (int i = 0; i < 64; i++) {
        char dev[32];
        snprintf(dev, sizeof dev, "/dev/video%d", i);
        int fd = open(dev, O_RDWR | O_CLOEXEC | O_NONBLOCK);
        if (fd < 0) continue;
        struct v4l2_capability cap = {0};
        if (ioctl(fd, VIDIOC_QUERYCAP, &cap) == 0 &&
            !strcmp((const char *)cap.driver, "qcom-venus")) {
            venus_found++;
            printf("fw_venus_dev=%s card=%s caps=0x%x\n", dev, cap.card, cap.device_caps);
            char lbl[64];
            snprintf(lbl, sizeof lbl, "fw_venus_video%d_out", i);
            dump_formats(fd, lbl, V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE);
            snprintf(lbl, sizeof lbl, "fw_venus_video%d_cap", i);
            dump_formats(fd, lbl, V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE);
        }
        close(fd);
    }
    printf("fw_venus_count=%d\n", venus_found);

    /* ALSA cards & PCM */
    FILE *af = fopen("/proc/asound/cards", "r");
    if (af) {
        char line[256];
        while (fgets(line, sizeof line, af)) {
            line[strcspn(line, "\r\n")] = '\0';
            if (line[0]) printf("fw_alsa_card=%s\n", line);
        }
        fclose(af);
    }
    FILE *pf = fopen("/proc/asound/pcm", "r");
    if (pf) {
        char line[256];
        int pcnt = 0;
        while (fgets(line, sizeof line, pf)) {
            line[strcspn(line, "\r\n")] = '\0';
            if (line[0] && pcnt < 16) {
                printf("fw_alsa_pcm=%s\n", line);
                pcnt++;
            }
        }
        fclose(pf);
    }

    fflush(stdout);
    return 0;
}
