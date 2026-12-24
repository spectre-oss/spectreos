// SPDX-License-Identifier: GPL-3.0-only
/* Static ARM64 camera streaming & focus verification helper for Beryllium Lab. */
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
#include <unistd.h>

struct ent_info {
    uint32_t id;
    uint32_t pads;
    uint32_t links;
    uint32_t major;
    uint32_t minor;
    char name[32];
    char devnode[64];
};

static int find_devnode_by_major_minor(uint32_t major, uint32_t minor, char *out, size_t sz)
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
            (void)find_devnode_by_major_minor(desc.v4l.major, desc.v4l.minor,
                                              ents[count].devnode, sizeof ents[count].devnode);
        count++;
    }
    return count;
}

static const struct ent_info *find_ent(const struct ent_info *ents, int n, const char *name)
{
    for (int i = 0; i < n; i++) {
        if (!strcmp(ents[i].name, name))
            return &ents[i];
    }
    return NULL;
}

static const struct ent_info *find_ent_by_id(const struct ent_info *ents, int n, uint32_t id)
{
    for (int i = 0; i < n; i++) {
        if (ents[i].id == id)
            return &ents[i];
    }
    return NULL;
}

static int setup_link_auto(int mfd, const struct ent_info *ents, int nents,
                           const struct ent_info *src, const struct ent_info *sink,
                           uint32_t flags, uint16_t *out_src_pad, uint16_t *out_sink_pad)
{
    if (src->links == 0) return -ENOENT;
    struct media_link_desc *links = calloc(src->links, sizeof(*links));
    struct media_pad_desc *pads = src->pads ? calloc(src->pads, sizeof(*pads)) : NULL;
    if (!links) { free(pads); return -ENOMEM; }
    struct media_links_enum le = {
        .entity = src->id,
        .pads = pads,
        .links = links,
    };
    int rc = ioctl(mfd, MEDIA_IOC_ENUM_LINKS, &le);
    if (rc < 0) {
        int err = -errno;
        free(links);
        free(pads);
        return err;
    }
    int found = -ENOENT;
    for (uint32_t i = 0; i < src->links; i++) {
        if (links[i].source.entity == src->id && links[i].sink.entity == sink->id) {
            struct media_link_desc req = links[i];
            if (req.flags & MEDIA_LNK_FL_IMMUTABLE) {
                found = 0;
            } else {
                req.flags = flags;
                found = ioctl(mfd, MEDIA_IOC_SETUP_LINK, &req) < 0 ? -errno : 0;
            }
            if (out_src_pad) *out_src_pad = links[i].source.index;
            if (out_sink_pad) *out_sink_pad = links[i].sink.index;
            break;
        }
    }
    if (found == -ENOENT) {
        for (uint32_t i = 0; i < src->links; i++) {
            const struct ent_info *peer = find_ent_by_id(ents, nents, links[i].sink.entity);
            if (peer && links[i].source.entity == src->id)
                printf("cam_avail_link=%s:%u->%s:%u flags=0x%x\n",
                       src->name, links[i].source.index, peer->name, links[i].sink.index, links[i].flags);
        }
    }
    free(links);
    free(pads);
    return found;
}

static int set_subdev_fmt(const char *devnode, uint32_t pad, uint32_t w, uint32_t h, uint32_t code)
{
    int fd = open(devnode, O_RDWR | O_CLOEXEC);
    if (fd < 0) return -errno;
    struct v4l2_subdev_format fmt = {
        .which = V4L2_SUBDEV_FORMAT_ACTIVE,
        .pad = pad,
    };
    fmt.format.width = w;
    fmt.format.height = h;
    fmt.format.code = code;
    fmt.format.field = V4L2_FIELD_NONE;
    int rc = ioctl(fd, VIDIOC_SUBDEV_S_FMT, &fmt);
    int err = rc < 0 ? -errno : 0;
    close(fd);
    return err;
}

static uint32_t pixfmt_for_mbus(uint32_t mbus)
{
    switch (mbus) {
    case MEDIA_BUS_FMT_SRGGB10_1X10: return V4L2_PIX_FMT_SRGGB10P;
    case MEDIA_BUS_FMT_SGRBG10_1X10: return V4L2_PIX_FMT_SGRBG10P;
    case MEDIA_BUS_FMT_SGBRG10_1X10: return V4L2_PIX_FMT_SGBRG10P;
    case MEDIA_BUS_FMT_SBGGR10_1X10: return V4L2_PIX_FMT_SBGGR10P;
    case MEDIA_BUS_FMT_Y10_1X10:     return V4L2_PIX_FMT_Y10P;
    default:                         return V4L2_PIX_FMT_SRGGB10P;
    }
}

static int probe_sensor_mode(const char *label, const char *devnode,
                             uint32_t *out_code, uint32_t *out_w, uint32_t *out_h)
{
    int fd = open(devnode, O_RDWR | O_CLOEXEC);
    if (fd < 0) return -errno;
    struct v4l2_subdev_mbus_code_enum mce = {
        .pad = 0, .index = 0, .which = V4L2_SUBDEV_FORMAT_ACTIVE,
    };
    int mrc = ioctl(fd, VIDIOC_SUBDEV_ENUM_MBUS_CODE, &mce);
    if (mrc < 0) {
        struct v4l2_subdev_format fmt = { .which = V4L2_SUBDEV_FORMAT_ACTIVE, .pad = 0 };
        if (ioctl(fd, VIDIOC_SUBDEV_G_FMT, &fmt) == 0 && fmt.format.width && fmt.format.height) {
            printf("cam_%s_gfmt=0x%x %ux%u\n", label, fmt.format.code, fmt.format.width, fmt.format.height);
            *out_code = fmt.format.code;
            *out_w = fmt.format.width;
            *out_h = fmt.format.height;
            close(fd);
            return 0;
        }
        int err = -errno;
        close(fd);
        return err;
    }
    *out_code = mce.code;
    uint32_t best_w = 0, best_h = 0;
    for (uint32_t i = 0; i < 16; i++) {
        struct v4l2_subdev_frame_size_enum fse = {
            .index = i, .pad = 0, .code = mce.code, .which = V4L2_SUBDEV_FORMAT_ACTIVE,
        };
        if (ioctl(fd, VIDIOC_SUBDEV_ENUM_FRAME_SIZE, &fse) < 0) break;
        printf("cam_%s_mode=0x%x %ux%u\n", label, mce.code, fse.min_width, fse.min_height);
        if (!best_w || (fse.min_width * fse.min_height < best_w * best_h)) {
            best_w = fse.min_width;
            best_h = fse.min_height;
        }
    }
    if (!best_w) {
        struct v4l2_subdev_format fmt = { .which = V4L2_SUBDEV_FORMAT_ACTIVE, .pad = 0 };
        if (ioctl(fd, VIDIOC_SUBDEV_G_FMT, &fmt) == 0) {
            best_w = fmt.format.width;
            best_h = fmt.format.height;
        }
    }
    close(fd);
    if (!best_w || !best_h) return -ENOENT;
    *out_w = best_w;
    *out_h = best_h;
    return 0;
}

static uint32_t fnv1a_32(const uint8_t *buf, size_t len)
{
    uint32_t h = 2166136261u;
    size_t step = len > 65536 ? len / 65536 : 1;
    for (size_t i = 0; i < len; i += step) {
        h ^= buf[i];
        h *= 16777619u;
    }
    return h;
}

static void stream_camera(int mfd, const struct ent_info *ents, int nents,
                          const char *label, const char *sensor_name,
                          const char *phy_name, const char *csid_name,
                          const char *vfe_name, const char *video_name)
{
    const struct ent_info *sensor = find_ent(ents, nents, sensor_name);
    const struct ent_info *phy = find_ent(ents, nents, phy_name);
    const struct ent_info *csid = find_ent(ents, nents, csid_name);
    const struct ent_info *vfe = find_ent(ents, nents, vfe_name);
    const struct ent_info *vid = find_ent(ents, nents, video_name);
    if (!sensor || !phy || !csid || !vfe || !vid) {
        printf("cam_%s=missing_entities\n", label);
        return;
    }

    uint32_t mbus_code = 0, w = 0, h = 0;
    int prc = probe_sensor_mode(label, sensor->devnode, &mbus_code, &w, &h);
    if (prc < 0) {
        printf("cam_%s=mode_probe_err rc=%d\n", label, prc);
        return;
    }
    uint32_t pixfmt = pixfmt_for_mbus(mbus_code);

    uint16_t sp0 = 0, kp0 = 0, sp1 = 1, kp1 = 0, sp2 = 1, kp2 = 0, sp3 = 1, kp3 = 0;
    int l0 = setup_link_auto(mfd, ents, nents, sensor, phy, MEDIA_LNK_FL_ENABLED, &sp0, &kp0);
    int l1 = setup_link_auto(mfd, ents, nents, phy, csid, MEDIA_LNK_FL_ENABLED, &sp1, &kp1);
    int l2 = setup_link_auto(mfd, ents, nents, csid, vfe, MEDIA_LNK_FL_ENABLED, &sp2, &kp2);
    int l3 = setup_link_auto(mfd, ents, nents, vfe, vid, MEDIA_LNK_FL_ENABLED, &sp3, &kp3);
    printf("cam_%s_links=l0:%d(%u->%u) l1:%d(%u->%u) l2:%d(%u->%u) l3:%d(%u->%u)\n",
           label, l0, sp0, kp0, l1, sp1, kp1, l2, sp2, kp2, l3, sp3, kp3);
    if (l0 || l1 || l2 || l3)
        goto cleanup_links;

    int fs0 = set_subdev_fmt(sensor->devnode, sp0, w, h, mbus_code);
    int fs1 = set_subdev_fmt(phy->devnode, kp0, w, h, mbus_code);
    int fs2 = set_subdev_fmt(phy->devnode, sp1, w, h, mbus_code);
    int fs3 = set_subdev_fmt(csid->devnode, kp1, w, h, mbus_code);
    int fs4 = set_subdev_fmt(csid->devnode, sp2, w, h, mbus_code);
    int fs5 = set_subdev_fmt(vfe->devnode, kp2, w, h, mbus_code);
    int fs6 = set_subdev_fmt(vfe->devnode, sp3, w, h, mbus_code);
    if (fs0 || fs1 || fs2 || fs3 || fs4 || fs5 || fs6) {
        printf("cam_%s=sfmt_err mode=%ux%u code=0x%x rc=%d,%d,%d,%d,%d,%d,%d\n",
               label, w, h, mbus_code, fs0, fs1, fs2, fs3, fs4, fs5, fs6);
        goto cleanup_links;
    }

    int vfd = open(vid->devnode, O_RDWR | O_CLOEXEC | O_NONBLOCK);
    if (vfd < 0) {
        printf("cam_%s=open_video_err dev=%s errno=%d\n", label, vid->devnode, errno);
        goto cleanup_links;
    }

    struct v4l2_format vfmt = { .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE };
    vfmt.fmt.pix_mp.width = w;
    vfmt.fmt.pix_mp.height = h;
    vfmt.fmt.pix_mp.pixelformat = pixfmt;
    vfmt.fmt.pix_mp.field = V4L2_FIELD_NONE;
    vfmt.fmt.pix_mp.num_planes = 1;
    if (ioctl(vfd, VIDIOC_S_FMT, &vfmt) < 0) {
        printf("cam_%s=vid_sfmt_err errno=%d mode=%ux%u pix=0x%x\n", label, errno, w, h, pixfmt);
        close(vfd);
        goto cleanup_links;
    }

    struct v4l2_requestbuffers req = {
        .count = 4,
        .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE,
        .memory = V4L2_MEMORY_MMAP,
    };
    if (ioctl(vfd, VIDIOC_REQBUFS, &req) < 0 || req.count < 2) {
        printf("cam_%s=reqbufs_err errno=%d count=%u\n", label, errno, req.count);
        close(vfd);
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
        if (ioctl(vfd, VIDIOC_QUERYBUF, &buf) < 0) {
            printf("cam_%s=querybuf_err errno=%d\n", label, errno);
            goto cleanup_vid;
        }
        map_lens[i] = pl.length;
        maps[i] = mmap(NULL, pl.length, PROT_READ | PROT_WRITE, MAP_SHARED, vfd, pl.m.mem_offset);
        if (maps[i] == MAP_FAILED) {
            maps[i] = NULL;
            printf("cam_%s=mmap_err errno=%d\n", label, errno);
            goto cleanup_vid;
        }
        if (ioctl(vfd, VIDIOC_QBUF, &buf) < 0) {
            printf("cam_%s=qbuf_err errno=%d\n", label, errno);
            goto cleanup_vid;
        }
    }

    enum v4l2_buf_type type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE;
    if (ioctl(vfd, VIDIOC_STREAMON, &type) < 0) {
        printf("cam_%s=streamon_err errno=%d mode=%ux%u\n", label, errno, w, h);
        goto cleanup_vid;
    }

    int got = 0;
    for (int f = 0; f < 3; f++) {
        struct pollfd pfd = { .fd = vfd, .events = POLLIN };
        int pr = poll(&pfd, 1, 2500);
        if (pr <= 0) {
            printf("cam_%s=poll_timeout frame=%d prc=%d\n", label, f, pr);
            break;
        }
        struct v4l2_plane pl = {0};
        struct v4l2_buffer buf = {
            .type = V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE,
            .memory = V4L2_MEMORY_MMAP,
            .m.planes = &pl,
            .length = 1,
        };
        if (ioctl(vfd, VIDIOC_DQBUF, &buf) < 0) {
            printf("cam_%s=dqbuf_err frame=%d errno=%d\n", label, f, errno);
            break;
        }
        const uint8_t *ptr = maps[buf.index];
        uint32_t used = pl.bytesused;
        uint8_t mn = 255, mx = 0;
        uint64_t sum = 0;
        size_t nz = 0;
        for (uint32_t k = 0; k < used; k++) {
            uint8_t v = ptr[k];
            if (v < mn) mn = v;
            if (v > mx) mx = v;
            if (v) nz++;
            sum += v;
        }
        uint32_t hash = fnv1a_32(ptr, used);
        printf("cam_%s_frame=%d ok mode=%ux%u bytes=%u nz=%zu min=%u max=%u mean=%llu hash=0x%08x\n",
               label, f, w, h, used, nz, mn, mx,
               used ? (unsigned long long)(sum / used) : 0ULL, hash);
        got++;
        (void)ioctl(vfd, VIDIOC_QBUF, &buf);
    }
    (void)ioctl(vfd, VIDIOC_STREAMOFF, &type);
    printf("cam_%s_result=%s frames=%d mode=%ux%u\n", label, got >= 3 ? "PASS" : "FAIL", got, w, h);

cleanup_vid:
    for (int i = 0; i < 4; i++)
        if (maps[i]) munmap(maps[i], map_lens[i]);
    close(vfd);
cleanup_links:
    (void)setup_link_auto(mfd, ents, nents, vfe, vid, 0, NULL, NULL);
    (void)setup_link_auto(mfd, ents, nents, csid, vfe, 0, NULL, NULL);
    (void)setup_link_auto(mfd, ents, nents, phy, csid, 0, NULL, NULL);
    (void)setup_link_auto(mfd, ents, nents, sensor, phy, 0, NULL, NULL);
}

static void test_actuator(const struct ent_info *ents, int nents)
{
    const struct ent_info *act = find_ent(ents, nents, "ak7375 16-000c");
    if (!act || !act->devnode[0]) {
        printf("cam_ak7375=missing\n");
        return;
    }
    int fd = open(act->devnode, O_RDWR | O_CLOEXEC);
    if (fd < 0) {
        printf("cam_ak7375=open_err errno=%d\n", errno);
        return;
    }
    struct v4l2_queryctrl qc = { .id = V4L2_CID_FOCUS_ABSOLUTE };
    if (ioctl(fd, VIDIOC_QUERYCTRL, &qc) < 0) {
        printf("cam_ak7375=queryctrl_err errno=%d\n", errno);
        close(fd);
        return;
    }
    struct v4l2_control c0 = { .id = V4L2_CID_FOCUS_ABSOLUTE };
    (void)ioctl(fd, VIDIOC_G_CTRL, &c0);
    int mid = (qc.minimum + qc.maximum) / 2;
    struct v4l2_control cset = { .id = V4L2_CID_FOCUS_ABSOLUTE, .value = mid };
    int src = ioctl(fd, VIDIOC_S_CTRL, &cset);
    struct v4l2_control cget = { .id = V4L2_CID_FOCUS_ABSOLUTE };
    int grc = ioctl(fd, VIDIOC_G_CTRL, &cget);
    (void)ioctl(fd, VIDIOC_S_CTRL, &c0);
    printf("cam_ak7375_focus=min:%d max:%d init:%d mid:%d set_rc:%d get_rc:%d readback:%d\n",
           qc.minimum, qc.maximum, c0.value, mid, src, grc, cget.value);
    close(fd);
}

int main(void)
{
    int mfd = open("/dev/media0", O_RDWR | O_CLOEXEC);
    if (mfd < 0) {
        printf("cam_media0=open_err errno=%d\n", errno);
        return 1;
    }
    struct ent_info ents[64];
    int nents = enum_entities(mfd, ents, 64);
    printf("cam_entities=%d\n", nents);

    stream_camera(mfd, ents, nents, "imx363",
                  "imx363 16-0010", "msm_csiphy0", "msm_csid0",
                  "msm_vfe0_rdi0", "msm_vfe0_video0");

    test_actuator(ents, nents);

    stream_camera(mfd, ents, nents, "ov7251",
                  "ov7251 17-0060", "msm_csiphy1", "msm_csid1",
                  "msm_vfe1_rdi0", "msm_vfe1_video0");

    close(mfd);
    fflush(stdout);
    return 0;
}
