// SPDX-License-Identifier: GPL-3.0-only
// Run the actual display loop on a pseudoterminal and a simulated CRTC.
#include <assert.h>
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <string.h>
#include <time.h>
#include <drm/drm.h>
#include <sys/ioctl.h>
static struct drm_mode_crtc current;
static int mock_ioctl(unsigned long op, void *arg)
{
    if (op==DRM_IOCTL_MODE_SETCRTC) current=*(struct drm_mode_crtc *)arg;
    else {
        assert(op==DRM_IOCTL_MODE_GETCRTC);
        *(struct drm_mode_crtc *)arg=current;
    }
    return 0;
}
#ifndef SCREEN_VIRT
static const char *port;
static const char *redirect(const char *path)
{
    if (!strcmp(path,"/dev/ttyGS0")) return port;
    if (!strcmp(path,"/run/display-alive")) return "alive";
    if (!strcmp(path,"/sys/kernel/config/usb_gadget/lab/UDC")) return "udc";
    if (!strcmp(path,"/sys/class/udc/mock/state")) return "state";
    return path;
}
static int mock_clock(clockid_t id,struct timespec *t)
{
    int rc=clock_gettime(id,t);
    if (!access("advance",F_OK)) t->tv_sec+=16;
    return rc;
}
#define clock_gettime(id,t) mock_clock(id,t)
#define open(path,...) open(redirect(path),__VA_ARGS__)
#define fopen(path,mode) fopen(redirect(path),mode)
#endif
#define ioctl(fd,op,arg) mock_ioctl(op,arg)
#define SCREEN_LAB
#define main screen_main
#include "display.c"
#undef main
#undef ioctl
#ifndef SCREEN_VIRT
int main(int argc,char **argv)
{
    assert(argc==2);
    port=argv[1];
    original=(struct drm_mode_crtc){.fb_id=77,.mode_valid=1,.crtc_id=42};
    current=original;
    const uint32_t ids[]={78,79};
    return display(ids);
}
#endif
