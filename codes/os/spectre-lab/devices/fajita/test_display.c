// SPDX-License-Identifier: GPL-3.0-only
#include <sys/ioctl.h>
#include <unistd.h>
#include <assert.h>
#include <drm/drm.h>
static int calls, fail, wrong;
static struct drm_mode_crtc current;
static int mock_ioctl(unsigned long op, void *arg)
{
    if (op==DRM_IOCTL_MODE_SETCRTC) {
        calls++;
        if (calls==fail) return -1;
        current=*(struct drm_mode_crtc *)arg;
    } else {
        assert(op==DRM_IOCTL_MODE_GETCRTC);
        *(struct drm_mode_crtc *)arg=current;
        if (calls==wrong) ((struct drm_mode_crtc *)arg)->fb_id++;
    }
    return 0;
}
#define ioctl(fd,op,arg) mock_ioctl(op,arg)
#define sleep(t) ((void)0)
#define main display_main
#include "display.c"
#undef main
int main(void)
{
    original=(struct drm_mode_crtc){.fb_id=77,.mode_valid=1,.crtc_id=42,.x=1};
    const uint32_t ids[]={78,79};
#ifdef POWER_LAB
    const int steps=4;
#else
    const int steps=5;
#endif
    for (int i=0;i<=steps;i++) {
        calls=0; fail=i; wrong=0;
        assert(display(ids)==(i!=0));
        if (i<steps) assert(current.fb_id==77 && current.x==1);
        calls=0; fail=0; wrong=i;
        assert(display(ids)==(i!=0));
        assert(current.fb_id==77 && current.x==1);
    }
}
