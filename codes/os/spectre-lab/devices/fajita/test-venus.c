// SPDX-License-Identifier: GPL-2.0-only
#include <linux/videodev2.h>
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <errno.h>
#include <string.h>
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
typedef uint32_t u32;
struct hfi_plat_caps {
    u32 codec, domain, num_fmts;
    struct {u32 buftype, fmt;} fmts[16];
};
struct venus_core {u32 enc_codecs,dec_codecs,codecs_count; struct hfi_plat_caps *caps;};
struct venus_inst {struct venus_core *core; u32 session_type,hfi_codec,bit_depth;};
#define ARRAY_SIZE(a) (sizeof(a)/sizeof((a)[0]))
#define get_capabilities(core,n) (*(n)=ARRAY_SIZE(ar50_caps),(core)->caps)
#include "venus-fixture.inc"
static struct venus_core core = {.caps=ar50_caps};
static int fault;
static int query(int enc, unsigned long op, void *arg)
{
    if (op==VIDIOC_QUERYCAP) {
        struct v4l2_capability *cap=arg;
        strcpy((char *)cap->driver, fault==1?"other":"qcom-venus");
        strcpy((char *)cap->card, enc?"Qualcomm Venus video encoder":"Qualcomm Venus video decoder");
        cap->capabilities=V4L2_CAP_DEVICE_CAPS;
        cap->device_caps=V4L2_CAP_VIDEO_M2M_MPLANE;
        if (fault!=2) cap->device_caps |= V4L2_CAP_STREAMING;
        return 0;
    }
    assert(op==VIDIOC_ENUM_FMT);
    struct v4l2_fmtdesc *f=arg;
    struct venus_inst inst={&core,enc?VIDC_SESSION_TYPE_ENC:VIDC_SESSION_TYPE_DEC,HFI_VIDEO_CODEC_H264,0};
    if (fault==3 && f->index==1) return -EIO;
    if (fault==4 && f->type==V4L2_BUF_TYPE_VIDEO_CAPTURE_MPLANE) return -EINVAL;
    unsigned idx=fault==5?0:f->index;
    const struct venus_format *fmt=(enc?venc_by_index:vdec_by_index)(&inst,idx,f->type);
    if (!fmt) return -EINVAL;
    f->pixelformat=fmt->pixfmt;
    f->flags=fmt->flags;
    return 0;
}
static int scenario, opened, closed;
static FILE *node_name(const char *path, const char *mode)
{
    int id=-1;
    assert(sscanf(path, "/sys/class/video4linux/video%d/name", &id)==1);
    assert(!strcmp(mode,"r"));
    static char other[]="other-video-device\n";
    static char dec[]="qcom-venus-decoder\n";
    static char enc[]="qcom-venus-encoder\n";
    if (id==0) return fmemopen(other,sizeof(other)-1,"r");
    if (id==9 && scenario==4) { errno=EACCES; return NULL; }
    if (id==9 || (id==14 && scenario==2)) return fmemopen(dec,sizeof(dec)-1,"r");
    if (id==61 && scenario!=1) return fmemopen(enc,sizeof(enc)-1,"r");
    errno=ENOENT;
    return NULL;
}
static int node_open(const char *path, int flags)
{
    assert(flags==(O_RDONLY|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW));
    assert(!strcmp(path,"/dev/video9") || !strcmp(path,"/dev/video61"));
    if (scenario==3) { errno=ENODEV; return -1; }
    opened++;
    return !strcmp(path,"/dev/video61");
}
static int node_close(int fd)
{
    assert(fd==0 || fd==1);
    closed++;
    return 0;
}
#define main probe_main
#define fopen node_name
#define open node_open
#define close node_close
#define VENUS_FIXTURE
#include "venus-enum.c"
#undef main
int main(void)
{
    get_codecs(&core,&core.enc_codecs,&core.dec_codecs,&core.codecs_count);
    assert(core.codecs_count==8);
    for(int enc=0;enc<=1;enc++) {
        fault=0;
        assert(inspect(enc,enc)==0);
        u32 *mask=enc?&core.enc_codecs:&core.dec_codecs;
        u32 saved=*mask;
        for(u32 bit=1;bit;bit<<=1) {
            if (!(saved&bit)) continue;
            *mask=saved&~bit;
            assert(inspect(enc,enc)==-ENODATA);
        }
        *mask=saved;
        int expected[]={0,-ENODEV,-ENODEV,-EIO,-ENODATA,-EEXIST};
        for(fault=1;fault<=5;fault++) assert(inspect(enc,enc)==expected[fault]);
    }
    fault=0;
    int codes[]={0,5,3,4,2};
    for (scenario=0;scenario<=4;scenario++) {
        opened=closed=0;
        assert(probe_main()==codes[scenario]);
        assert(opened==closed);
        if (!scenario) assert(opened==2);
    }
    puts("PASS ARM64 Venus filters, eight codec omissions, ten endpoint errors and five discovery cases");
}
