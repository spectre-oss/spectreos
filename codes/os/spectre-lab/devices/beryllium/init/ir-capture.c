// SPDX-License-Identifier: GPL-3.0-only
/* Static ARM64 OV7251 IR capture + optional bounded LM3644 200 ms IR LED pulse.
 * Outputs:
 *   /tmp/ir-frame.gray  (640x480 8-bit contrast-stretched grayscale preview)
 *   /tmp/ir-result      (ir_last=... line for lab-view)
 *   stdout              (IR_OK ... or IR_ERR ...)
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/media-bus-format.h>
#include <linux/media.h>
#include <linux/v4l2-mediabus.h>
#include <linux/v4l2-subdev.h>
#include <linux/videodev2.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

enum { IR_W = 640, IR_H = 480 };

struct ent_info {
    uint32_t id;
    uint32_t pads;
    uint32_t links;
    uint32_t major;
    uint32_t minor;
    char name[32];
    char devnode[64];
};

static void write_result(const char *line)
{
    FILE *f = fopen("/tmp/ir-result", "w");
    if (f) {
        fprintf(f, "%s\n", line);
        fclose(f);
    }
}

static int find_devnode_by_mm(uint32_t major, uint32_t minor, char *out, size_t sz)
{
    const char *prefixes[] = { "video", "v4l-subdev" };
    for (int p = 0; p < 2; p++) {
        for (int i = 0; i < 64; i++) {
            char uevent[96];
            snprintf(uevent, sizeof uevent, "/sys/class/video4linux/%s%d/uevent", prefixes[p], i);
            FILE *f = fopen(uevent, "r");
            if (!f) continue;
            char line[128];
            uint32_t maj = 0, min = 0;
            while (fgets(line, sizeof line, f)) {
                sscanf(line, "MAJOR=%u", &maj);
                sscanf(line, "MINOR=%u", &min);
            }
            fclose(f);
            if (maj == major && min == minor) {
                snprintf(out, sz, "/dev/%s%d", prefixes[p], i);
                return 0;
            }
        }
    }
    return -1;
}

static int enum_entities(int mfd, struct ent_info *ents, int max_ents)
{
    int count = 0;
    uint32_t id = 0;
    while (count < max_ents) {
        struct media_entity_desc desc = { .id = id | MEDIA_ENT_ID_FLAG_NEXT };
        if (ioctl(mfd, MEDIA_IOC_ENUM_ENTITIES, &desc) < 0)
            break;
        id = desc.id;
        ents[count].id = desc.id;
        ents[count].pads = desc.pads;
        ents[count].links = desc.links;
        ents[count].major = desc.v4l.major;
        ents[count].minor = desc.v4l.minor;
        snprintf(ents[count].name, sizeof ents[count].name, "%.31s", desc.name);
        ents[count].devnode[0] = '\0';
        if (desc.v4l.major)
            (void)find_devnode_by_mm(desc.v4l.major, desc.v4l.minor,
                                     ents[count].devnode, sizeof ents[count].devnode);
        count++;
    }
    return count;
}

static const struct ent_info *find_ent(const struct ent_info *ents, int n, const char *name)
{
    for (int i = 0; i < n; i++)
        if (!strcmp(ents[i].name, name)) return &ents[i];
    return NULL;
}

static int setup_link(int mfd, const struct ent_info *src, const struct ent_info *sink,
                      uint32_t flags, uint16_t *out_sp, uint16_t *out_kp)
{
    if (!src || !sink || src->links == 0) return -ENOENT;
    struct media_link_desc *links = calloc(src->links, sizeof(*links));
    struct media_pad_desc *pads = src->pads ? calloc(src->pads, sizeof(*pads)) : NULL;
    if (!links) { free(pads); return -ENOMEM; }
    struct media_links_enum le = { .entity = src->id, .pads = pads, .links = links };
    if (ioctl(mfd, MEDIA_IOC_ENUM_LINKS, &le) < 0) {
        int err = -errno;
        free(links);
        free(pads);
        return err;
    }
    int rc = -ENOENT;
    for (uint32_t i = 0; i < src->links; i++) {
        if (links[i].source.entity == src->id && links[i].sink.entity == sink->id) {
            struct media_link_desc req = links[i];
            if (req.flags & MEDIA_LNK_FL_IMMUTABLE)
                rc = 0;
            else {
                req.flags = flags;
                rc = ioctl(mfd, MEDIA_IOC_SETUP_LINK, &req) < 0 ? -errno : 0;
            }
            if (out_sp) *out_sp = links[i].source.index;
            if (out_kp) *out_kp = links[i].sink.index;
            break;
        }
    }
    free(links);
    free(pads);
    return rc;
}

static int set_subdev_fmt(const char *devnode, uint32_t pad, uint32_t w, uint32_t h, uint32_t code)
{
    int fd = open(devnode, O_RDWR | O_CLOEXEC);
    if (fd < 0) return -errno;
    struct v4l2_subdev_format fmt = { .which = V4L2_SUBDEV_FORMAT_ACTIVE, .pad = pad };
    fmt.format.width = w;
    fmt.format.height = h;
    fmt.format.code = code;
    fmt.format.field = V4L2_FIELD_NONE;
    int rc = ioctl(fd, VIDIOC_SUBDEV_S_FMT, &fmt) < 0 ? -errno : 0;
    close(fd);
    return rc;
}

static pid_t start_ir_pulse(void)
{
    pid_t pid = fork();
    if (pid == 0) {
        int fd = open("/sys/bus/i2c/devices/10-0063/pulse_ms", O_WRONLY | O_CLOEXEC);
        if (fd < 0) _exit(1);
        ssize_t n = write(fd, "200", 3);
        close(fd);
        _exit(n == 3 ? 0 : 2);
    }
    return pid;
}

int main(int argc, char **argv)
{
    int do_pulse = (argc > 1 && !strcmp(argv[1], "--pulse"));
    int mfd = open("/dev/media0", O_RDWR | O_CLOEXEC);
    if (mfd < 0) {
        write_result("ir_last=ERR media0 unavailable");
        printf("IR_ERR media0 errno=%d\n", errno);
        return 1;
    }

    struct ent_info ents[64];
    int nents = enum_entities(mfd, ents, 64);
    const struct ent_info *sensor = find_ent(ents, nents, "ov7251 17-0060");
    const struct ent_info *phy = find_ent(ents, nents, "msm_csiphy1");
    const struct ent_info *csid = find_ent(ents, nents, "msm_csid1");
    const struct ent_info *vfe = find_ent(ents, nents, "msm_vfe1_rdi0");
    const struct ent_info *vid = find_ent(ents, nents, "msm_vfe1_video0");
    if (!sensor || !phy || !csid || !vfe || !vid ||
        !sensor->devnode[0] || !vid->devnode[0]) {
        close(mfd);
        write_result("ir_last=ERR ov7251 entity missing");
        printf("IR_ERR entity_missing\n");
        return 1;
    }

    uint16_t sp0 = 0, kp0 = 0, sp1 = 1, kp1 = 0, sp2 = 1, kp2 = 0, sp3 = 1, kp3 = 0;
    int rc = 0;
    if (setup_link(mfd, sensor, phy, MEDIA_LNK_FL_ENABLED, &sp0, &kp0) ||
        setup_link(mfd, phy, csid, MEDIA_LNK_FL_ENABLED, &sp1, &kp1) ||
        setup_link(mfd, csid, vfe, MEDIA_LNK_FL_ENABLED, &sp2, &kp2) ||
        setup_link(mfd, vfe, vid, MEDIA_LNK_FL_ENABLED, &sp3, &kp3)) {
        write_result("ir_last=ERR media link setup failed");
        printf("IR_ERR link_setup\n");
        rc = 1;
        goto cleanup_links;
    }

    uint32_t code = MEDIA_BUS_FMT_Y10_1X10;
    if (set_subdev_fmt(sensor->devnode, sp0, IR_W, IR_H, code) ||
        set_subdev_fmt(phy->devnode, kp0, IR_W, IR_H, code) ||
        set_subdev_fmt(phy->devnode, sp1, IR_W, IR_H, code) ||
        set_subdev_fmt(csid->devnode, kp1, IR_W, IR_H, code) ||
        set_subdev_fmt(csid->devnode, sp2, IR_W, IR_H, code) ||
        set_subdev_fmt(vfe->devnode, kp2, IR_W, IR_H, code) ||
        set_subdev_fmt(vfe->devnode, sp3, IR_W, IR_H, code)) {
        write_result("ir_last=ERR subdev format failed");
        printf("IR_ERR subdev_fmt\n");
        rc = 1;
        goto cleanup_links;
    }

    int vfd = open(vid->devnode, O_RDWR | O_CLOEXEC | O_NONBLOCK);
    if (vfd < 0) {
        write_result("ir_last=ERR video open failed");
        printf("IR_ERR video_open errno=%d\n", errno);
        rc = 1;
        goto cleanup_links;
    }

    struct v4l2_format vfmt = { .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE };
    vfmt.fmt.pix_mp.width = IR_W;
    vfmt.fmt.pix_mp.height = IR_H;
    vfmt.fmt.pix_mp.pixelformat = v4l2_fourcc('Y', '1', '0', 'P');
    vfmt.fmt.pix_mp.field = V4L2_FIELD_NONE;
    vfmt.fmt.pix_mp.num_planes = 1;
    if (ioctl(vfd, VIDIOC_S_FMT, &vfmt) < 0) {
        write_result("ir_last=ERR video format failed");
        printf("IR_ERR video_sfmt errno=%d\n", errno);
        close(vfd);
        rc = 1;
        goto cleanup_links;
    }

    struct v4l2_requestbuffers req = {
        .count = 4, .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE, .memory = V4L2_MEMORY_MMAP,
    };
    if (ioctl(vfd, VIDIOC_REQBUFS, &req) < 0 || req.count < 2) {
        write_result("ir_last=ERR reqbufs failed");
        printf("IR_ERR reqbufs errno=%d\n", errno);
        close(vfd);
        rc = 1;
        goto cleanup_links;
    }

    void *maps[4] = {0};
    size_t map_lens[4] = {0};
    for (uint32_t i = 0; i < req.count && i < 4; i++) {
        struct v4l2_plane pl = {0};
        struct v4l2_buffer buf = {
            .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE,
            .memory = V4L2_MEMORY_MMAP,
            .index = i,
            .m.planes = &pl,
            .length = 1,
        };
        if (ioctl(vfd, VIDIOC_QUERYBUF, &buf) < 0) { rc = 1; goto cleanup_vid; }
        map_lens[i] = pl.length;
        maps[i] = mmap(NULL, pl.length, PROT_READ | PROT_WRITE, MAP_SHARED, vfd, pl.m.mem_offset);
        if (maps[i] == MAP_FAILED) { maps[i] = NULL; rc = 1; goto cleanup_vid; }
        if (ioctl(vfd, VIDIOC_QBUF, &buf) < 0) { rc = 1; goto cleanup_vid; }
    }

    enum v4l2_buf_type type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE;
    if (ioctl(vfd, VIDIOC_STREAMON, &type) < 0) {
        write_result("ir_last=ERR streamon failed");
        printf("IR_ERR streamon errno=%d\n", errno);
        rc = 1;
        goto cleanup_vid;
    }

    pid_t pulse_pid = do_pulse ? start_ir_pulse() : -1;
    int got = 0;
    uint8_t *gray = malloc(IR_W * IR_H);
    uint8_t raw_min = 255, raw_max = 0;
    size_t nz = 0;
    uint64_t sum = 0;

    for (int f = 0; f < 3; f++) {
        struct pollfd pfd = { .fd = vfd, .events = POLLIN };
        if (poll(&pfd, 1, 2500) <= 0) break;
        struct v4l2_plane pl = {0};
        struct v4l2_buffer buf = {
            .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE,
            .memory = V4L2_MEMORY_MMAP,
            .m.planes = &pl,
            .length = 1,
        };
        if (ioctl(vfd, VIDIOC_DQBUF, &buf) < 0) break;
        if (f == 2 && gray && pl.bytesused >= (size_t)(IR_W * IR_H * 5 / 4)) {
            const uint8_t *src = maps[buf.index];
            raw_min = 255; raw_max = 0; nz = 0; sum = 0;
            size_t out_i = 0;
            size_t stride = pl.bytesused / IR_H;
            for (int y = 0; y < IR_H; y++) {
                const uint8_t *row = src + (size_t)y * stride;
                for (int x = 0; x < IR_W; x += 4) {
                    const uint8_t *g = row + (x / 4) * 5;
                    for (int k = 0; k < 4; k++) {
                        uint8_t v = g[k];
                        gray[out_i++] = v;
                        if (v < raw_min) raw_min = v;
                        if (v > raw_max) raw_max = v;
                        if (v) nz++;
                        sum += v;
                    }
                }
            }
            /* Mild contrast stretch for preview visibility */
            uint8_t span = (raw_max > raw_min) ? (uint8_t)(raw_max - raw_min) : 1;
            for (size_t i = 0; i < IR_W * IR_H; i++)
                gray[i] = (uint8_t)(((unsigned)(gray[i] - raw_min) * 255U) / span);
            FILE *gf = fopen("/tmp/ir-frame.gray", "w");
            if (gf) {
                (void)fwrite(gray, 1, IR_W * IR_H, gf);
                fclose(gf);
            }
        }
        got++;
        (void)ioctl(vfd, VIDIOC_QBUF, &buf);
    }

    (void)ioctl(vfd, VIDIOC_STREAMOFF, &type);
    int pulse_rc = -1;
    if (pulse_pid > 0) {
        int st = 0;
        (void)waitpid(pulse_pid, &st, 0);
        pulse_rc = WIFEXITED(st) ? WEXITSTATUS(st) : -1;
    }
    free(gray);

    if (got >= 3) {
        unsigned mean = (unsigned)(sum / (IR_W * IR_H));
        char line[128];
        snprintf(line, sizeof line,
                 "ir_last=OK %dx%d mean=%u max=%u pulse=%d%s",
                 IR_W, IR_H, mean, raw_max, do_pulse,
                 (do_pulse && pulse_rc != 0) ? "(led_err)" : "");
        write_result(line);
        printf("IR_OK w=%d h=%d nz=%zu min=%u max=%u mean=%u pulse=%d pulse_rc=%d\n",
               IR_W, IR_H, nz, raw_min, raw_max, mean, do_pulse, pulse_rc);
    } else {
        char line[96];
        snprintf(line, sizeof line, "ir_last=ERR timeout frames=%d", got);
        write_result(line);
        printf("IR_ERR frames=%d\n", got);
        rc = 1;
    }

cleanup_vid:
    for (int i = 0; i < 4; i++)
        if (maps[i]) munmap(maps[i], map_lens[i]);
    close(vfd);
cleanup_links:
    (void)setup_link(mfd, vfe, vid, 0, NULL, NULL);
    (void)setup_link(mfd, csid, vfe, 0, NULL, NULL);
    (void)setup_link(mfd, phy, csid, 0, NULL, NULL);
    (void)setup_link(mfd, sensor, phy, 0, NULL, NULL);
    close(mfd);
    fflush(stdout);
    return rc;
}
