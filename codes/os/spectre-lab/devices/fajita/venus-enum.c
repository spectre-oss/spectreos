// SPDX-License-Identifier: GPL-2.0-only
// Only query capabilities and enumerate formats on named Venus endpoints.
#include <linux/videodev2.h>
#include <sys/ioctl.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static const unsigned codecs[] = {
    V4L2_PIX_FMT_H264, V4L2_PIX_FMT_HEVC, V4L2_PIX_FMT_VP8,
    V4L2_PIX_FMT_VP9, V4L2_PIX_FMT_MPEG2
};

#ifndef VENUS_FIXTURE
static int query(int fd, unsigned long op, void *arg)
{
    int rc;
    do rc = ioctl(fd, op, arg); while (rc < 0 && errno == EINTR);
    return rc < 0 ? -errno : 0;
}
#endif

static int inspect(int fd, int enc)
{
    struct v4l2_capability cap = {0};
    const char *role = enc ? "enc" : "dec";
    unsigned needed = V4L2_CAP_VIDEO_M2M_MPLANE | V4L2_CAP_STREAMING;
    int rc = query(fd, VIDIOC_QUERYCAP, &cap);
    if (rc) return rc;
    if (strncmp((char *)cap.driver, "qcom-venus", sizeof(cap.driver)) ||
        strncmp((char *)cap.card, enc ? "Qualcomm Venus video encoder" :
                "Qualcomm Venus video decoder", sizeof(cap.card)) ||
        !(cap.capabilities & V4L2_CAP_DEVICE_CAPS) ||
        (cap.device_caps & needed) != needed) return -ENODEV;

    for (int capture=0; capture<=1; capture++) {
        const unsigned type = capture ? V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE :
                                        V4L2_BUF_TYPE_VIDEO_OUTPUT_MPLANE;
        unsigned seen[32], mask=0, nv12=0, i;
        for (i=0; i<32; i++) {
            struct v4l2_fmtdesc f = {.index=i, .type=type};
            rc = query(fd, VIDIOC_ENUM_FMT, &f);
            if (rc == -EINVAL) break;
            if (rc) return rc;
            if (f.index != i || f.type != type || !f.pixelformat) return -EPROTO;
            for (unsigned j=0; j<i; j++)
                if (seen[j]==f.pixelformat) return -EEXIST;
            seen[i] = f.pixelformat;
            printf("venus role=%s queue=%s index=%u fourcc=%08x flags=%08x\n",
                   role, capture ? "capture" : "output", i, f.pixelformat, f.flags);
            for (unsigned j=0; j<sizeof(codecs)/sizeof(*codecs); j++)
                if (f.pixelformat == codecs[j]) mask |= 1U << j;
            nv12 |= f.pixelformat == V4L2_PIX_FMT_NV12;
        }
        if (i==32) return -EOVERFLOW;
        if (capture==enc) {
            unsigned expected = enc ? 7 : 31;
            if (mask != expected || nv12 || i != (enc ? 3U : 5U)) return -ENODATA;
        } else if (!nv12 || mask) return -ENODATA;
    }
    return 0;
}

int main(void)
{
    int seen[2]={0};
    for (int i=0; i<256; i++) {
        char path[96], name[64];
        snprintf(path,sizeof(path),"/sys/class/video4linux/video%d/name",i);
        FILE *file = fopen(path,"r");
        if (!file) {
            if (errno==ENOENT) continue;
            return 2;
        }
        int ok = fgets(name,sizeof(name),file)!=NULL;
        fclose(file);
        if (!ok) return 2;
        name[strcspn(name,"\n")]=0;
        int enc = !strcmp(name,"qcom-venus-encoder");
        if (!enc && strcmp(name,"qcom-venus-decoder")) continue;
        if (seen[enc]++) return 3;
        snprintf(path,sizeof(path),"/dev/video%d",i);
        int fd=open(path,O_RDONLY|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW);
        int rc = fd<0 ? -errno : inspect(fd,enc);
        if (fd>=0) close(fd);
        printf("venus node=%d role=%s status=%d\n",i,enc?"enc":"dec",rc);
        if (rc) return 4;
    }
    if (!seen[0] || !seen[1]) return 5;
    puts("venus enumeration complete");
    return 0;
}
