// SPDX-License-Identifier: GPL-2.0-only
#include <errno.h>
#include <fcntl.h>
#include <linux/media.h>
#include <linux/v4l2-subdev.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/sysmacros.h>
#include <unistd.h>
#include "bars.h"

static int media, sensor;
static struct media_link_desc route[2];
static unsigned enabled;
static void cleanup(void)
{
    while (enabled) {
        struct media_link_desc *link = &route[--enabled];
        link->flags = 0;
        if (ioctl(media, MEDIA_IOC_SETUP_LINK, link))
            printf("bars %d unlink errno=%d\n", sensor, errno);
    }
}
#define REQUIRE(expr) do { if (!(expr)) { printf("bars %d fail line=%d errno=%d\n", sensor, __LINE__, errno); exit(1); } } while (0)
#define CALL(fd,op,arg) REQUIRE(ioctl(fd,op,arg) == 0)

static struct media_entity_desc entity(const char *name)
{
    struct media_entity_desc e = {0};
    do {
        e.id |= MEDIA_ENT_ID_FLAG_NEXT;
        CALL(media, MEDIA_IOC_ENUM_ENTITIES, &e);
    } while (strcmp(e.name, name));
    return e;
}

static int node(struct media_entity_desc e, const char *prefix)
{
    char path[64];
    struct stat st;
    for (unsigned i=0; i<64; i++) {
        snprintf(path,sizeof(path),"/dev/%s%u",prefix,i);
        if (!stat(path,&st) && S_ISCHR(st.st_mode) &&
            st.st_rdev == makedev(e.dev.major,e.dev.minor)) {
            int fd = open(path,O_RDWR|O_NONBLOCK|O_CLOEXEC);
            REQUIRE(fd >= 0);
            return fd;
        }
    }
    REQUIRE(0);
}

static void link_to(struct media_entity_desc a, struct media_entity_desc b)
{
    struct media_link_desc *l = &route[enabled];
    l->source = (struct media_pad_desc){.entity=a.id,.index=1,.flags=MEDIA_PAD_FL_SOURCE};
    l->sink = (struct media_pad_desc){.entity=b.id,.index=0,.flags=MEDIA_PAD_FL_SINK};
    l->flags = MEDIA_LNK_FL_ENABLED;
    CALL(media, MEDIA_IOC_SETUP_LINK, l);
    enabled++;
}

static void configure(struct media_entity_desc e, struct v4l2_mbus_framefmt raw)
{
    int fd = node(e,"v4l-subdev");
    for (unsigned i=0; i<2; i++) {
        struct v4l2_subdev_format f = {.which=V4L2_SUBDEV_FORMAT_ACTIVE,.pad=i,.format=raw};
        CALL(fd, VIDIOC_SUBDEV_S_FMT, &f);
        REQUIRE(f.format.width==raw.width && f.format.height==raw.height && f.format.code==raw.code);
    }
    close(fd);
}

/* Only count structural checks. Never log pixel values. */
static void diagnose(const uint8_t *p, size_t len, unsigned w, unsigned h, unsigned stride)
{
    if (stride < w*5/4 || stride > len/h) return;
    unsigned flat=0, binary=0, distinct=0, seen=0, stable=0;
    for (unsigned b=0;b<8;b++) {
        unsigned ref=0;
        for (unsigned i=0;i<64;i++) {
            size_t y=((i/8*2+1)*h/16)&~1u;
            size_t x=((32*b+9+2*(i%8))*w/256)&~3u;
            const uint8_t *q=p+y*stride+x/4*5;
            unsigned code=0;
            for (unsigned k=0;k<4;k++) {
                unsigned v=q[(k/2)*stride+k%2];
                binary += v<=63 || v>=192;
                code |= (v>=128)<<k;
            }
            flat += code==0 || code==15;
            if (!i) ref=code;
            stable += ref==code;
            seen |= 1u<<code;
        }
    }
    distinct=__builtin_popcount(seen);
    printf("bars shape stride=%u uniform=%u binary=%u distinct=%u stable=%u\n",
           stride,flat,binary,distinct,stable);
}

int main(int argc, char **argv)
{
    setvbuf(stdout,NULL,_IOLBF,0);
    if (argc!=2 || (strcmp(argv[1],"376") && strcmp(argv[1],"371"))) return 2;
    sensor = atoi(argv[1]);
    int aux = sensor==376;
    alarm(9);
    media = open("/dev/media0",O_RDWR|O_CLOEXEC);
    REQUIRE(media>=0);
    atexit(cleanup);
    struct media_entity_desc src = entity(aux?"imx376 17-0010":"imx371 16-0010");
    struct media_entity_desc phy = entity(aux?"msm_csiphy1":"msm_csiphy2");
    struct media_entity_desc csid = entity("msm_csid0");
    struct media_entity_desc vfe = entity("msm_vfe0_rdi0");
    struct media_entity_desc out = entity("msm_vfe0_video0");
    link_to(phy,csid);
    link_to(csid,vfe);
    int sd = node(src,"v4l-subdev");
    struct v4l2_control flip = {.id=V4L2_CID_HFLIP,.value=0};
    CALL(sd, VIDIOC_S_CTRL, &flip);
    flip.id=V4L2_CID_VFLIP;
    CALL(sd, VIDIOC_S_CTRL, &flip);
    struct v4l2_control ctrl = {.id=V4L2_CID_TEST_PATTERN,.value=2};
    CALL(sd, VIDIOC_S_CTRL, &ctrl);
    ctrl.value=0;
    CALL(sd, VIDIOC_G_CTRL, &ctrl);
    REQUIRE(ctrl.value==2);
    struct v4l2_subdev_format f = {.which=V4L2_SUBDEV_FORMAT_ACTIVE};
    CALL(sd, VIDIOC_SUBDEV_G_FMT, &f);
    unsigned w=f.format.width, h=f.format.height;
    printf("bars %d format=%ux%u code=%x\n",sensor,w,h,f.format.code);
    REQUIRE(f.format.code==MEDIA_BUS_FMT_SRGGB10_1X10);
    REQUIRE(w==(aux?2592u:4656u) && h==(aux?1940u:3456u));
    configure(phy,f.format);
    configure(csid,f.format);
    configure(vfe,f.format);
    int video = node(out,"video");
    enum v4l2_buf_type type=V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE;
    struct v4l2_format fmt = {.type=type};
    struct v4l2_pix_format_mplane *mp = &fmt.fmt.pix_mp;
    mp->width=w; mp->height=h; mp->pixelformat=V4L2_PIX_FMT_SRGGB10P;
    mp->field=V4L2_FIELD_NONE; mp->num_planes=1;
    CALL(video,VIDIOC_S_FMT,&fmt);
    REQUIRE(mp->width==w && mp->height==h && mp->num_planes==1 &&
            mp->pixelformat==V4L2_PIX_FMT_SRGGB10P);
    struct v4l2_requestbuffers req = {.type=type,.memory=V4L2_MEMORY_MMAP,.count=3};
    CALL(video,VIDIOC_REQBUFS,&req);
    REQUIRE(req.count==3);
    void *buf[3];
    size_t len[3];
    struct v4l2_plane plane={0};
    struct v4l2_buffer b = {.type=type,.memory=V4L2_MEMORY_MMAP,.length=1,.m.planes=&plane};
    for (unsigned i=0;i<3;i++) {
        b.index=i;
        CALL(video,VIDIOC_QUERYBUF,&b);
        len[i]=plane.length;
        buf[i]=mmap(NULL,len[i],PROT_READ,MAP_SHARED,video,plane.m.mem_offset);
        REQUIRE(buf[i]!=MAP_FAILED);
        CALL(video,VIDIOC_QBUF,&b);
    }
    CALL(video,VIDIOC_STREAMON,&type);
    struct pollfd poller={.fd=video,.events=POLLIN};
    int ok=0, ready=0;
    for (unsigned attempt=0;attempt<3 && !ok;attempt++) {
        ready=poll(&poller,1,1600);
        if (ready<=0) break;
        CALL(video,VIDIOC_DQBUF,&b);
        REQUIRE(b.index<3 && !plane.data_offset && plane.bytesused<=len[b.index]);
        unsigned pitch=mp->plane_fmt[0].bytesperline;
        unsigned packed=w/4*5;
        int padded=eight_colours(buf[b.index],plane.bytesused,w,h,pitch);
        int tight=eight_colours(buf[b.index],plane.bytesused,w,h,packed);
        int tiles=mosaic(buf[b.index],plane.bytesused,w,h,pitch);
        if (aux && !attempt) printf("bars window=%d\n",native_window(buf[b.index],plane.bytesused,w,h,pitch));
        printf("bars %d mosaic=%d\n",sensor,tiles);
        if (bars(buf[b.index],plane.bytesused,w,h,packed)) printf("bars %d standard order\n",sensor);
        printf("bars %d seq=%u error=%d pitch=%u bytes=%u padded=%d tight=%d\n",
               sensor,b.sequence,!!(b.flags&V4L2_BUF_FLAG_ERROR),pitch,plane.bytesused,padded,tight);
        if (!attempt && !padded && !tight && !aux) diagnose(buf[b.index],plane.bytesused,w,h,pitch);
        ok=!(b.flags&V4L2_BUF_FLAG_ERROR) && (padded || tight || tiles==1);
        if (!ok) CALL(video,VIDIOC_QBUF,&b);
    }
    CALL(video,VIDIOC_STREAMOFF,&type);
    for (unsigned i=0;i<3;i++) munmap(buf[i],len[i]);
    close(video);
    close(sd);
    cleanup();
    printf("bars %d ready=%d validated=%d stopped=1\n",sensor,ready,ok);
    return !ok;
}
