// SPDX-License-Identifier: GPL-3.0-only
#include <sys/timerfd.h>
#include <poll.h>

#ifndef POWER_MOCK
static void temperatures(const char *phase)
{
    char line[512]={0};
    for (int i=0;i<64;i++) {
        char path[96], name[48];
        snprintf(path,sizeof(path),"/sys/class/thermal/thermal_zone%d/type",i);
        FILE *f=fopen(path,"r");
        if (!f) continue;
        int ok=fscanf(f,"%47s",name);
        fclose(f);
        if (ok!=1 || (strcmp(name,"cpu0-thermal") && strcmp(name,"gpu-top-thermal") &&
                     strcmp(name,"gpu-bottom-thermal") && strcmp(name,"mem-thermal"))) continue;
        snprintf(path,sizeof(path),"/sys/class/thermal/thermal_zone%d/temp",i);
        f=fopen(path,"r");
        int temp;
        if (f && fscanf(f,"%d",&temp)==1)
            snprintf(line+strlen(line),sizeof(line)-strlen(line)," %s=%d",name,temp);
        if (f) fclose(f);
    }
    printf("power-lab %s mC%s\n",phase,line);
}

#endif
static int blank(void)
{
    struct drm_mode_crtc off={.crtc_id=original.crtc_id};
    struct drm_mode_crtc actual=off;
    return ioctl(card,DRM_IOCTL_MODE_SETCRTC,&off) ||
           ioctl(card,DRM_IOCTL_MODE_GETCRTC,&actual) ||
           actual.mode_valid || actual.fb_id;
}

#ifndef POWER_MOCK
#ifdef SLEEP_LAB
static long clock_ms(clockid_t id)
{
    struct timespec t;
    clock_gettime(id,&t);
    return t.tv_sec*1000+t.tv_nsec/1000000;
}
static long sleep_ms(void)
{
    return clock_ms(CLOCK_BOOTTIME)-clock_ms(CLOCK_MONOTONIC);
}
#endif

static int wait_blank(void)
{
    temperatures("blank");
    int fd=timerfd_create(CLOCK_BOOTTIME_ALARM,TFD_CLOEXEC|TFD_NONBLOCK);
    struct itimerspec timer={.it_value.tv_sec=4};
    int ready=fd>=0 && !timerfd_settime(fd,0,&timer,NULL);
    printf("power-lab alarm-armed=%d\n",ready);
    int failed=0;
#ifdef SLEEP_LAB
    if (ready) {
        long start=sleep_ms();
        int state=open("/sys/power/state",O_WRONLY|O_CLOEXEC);
        int rc=state<0?-1:(int)write(state,"freeze",6);
        int err=rc<0?errno:0;
        if (state>=0) close(state);
        long elapsed=sleep_ms()-start;
        printf("power-lab freeze=%d errno=%d suspended-ms=%ld\n",rc,err,elapsed);
        failed=rc!=6 || elapsed<2500 || elapsed>5500;
    }
#endif
    struct pollfd p={.fd=fd,.events=POLLIN};
    uint64_t count=0;
    if (ready && poll(&p,1,5000)>0 && read(fd,&count,sizeof(count))!=sizeof(count))
        count=0;
    if (fd>=0) close(fd);
    if (!ready) sleep(4);
    printf("power-lab alarm-fired=%d\n",count==1);
    return failed || count!=1;
}
#else
#define temperatures(phase) ((void)0)
static int wait_blank(void) { return 0; }
#endif

#ifdef BRIGHTNESS_LAB
#include "brightness_lab.h"
#endif

static int display(const uint32_t frames[2])
{
    struct drm_mode_crtc target=original;
    target.x=target.y=0;
    target.fb_id=frames[0];
    int failed=commit(target)!=0;
#ifdef BRIGHTNESS_LAB
    int saved=-1, level_failed=1;
#endif
    if (!failed) {
#ifdef BRIGHTNESS_LAB
        printf("frame=A fb=%u checked=1 original=%u\n",target.fb_id,original.fb_id);
        sleep(4);
        level_failed=brightness_trial(&saved);
        sleep(3);
#else
        sleep(7);
#endif
        temperatures("before");
        failed=blank();
        printf("power-lab blank=%d\n",!failed);
        if (!failed) {
            failed=wait_blank();
            target.fb_id=frames[1];
            int resumed=commit(target)==0;
            printf("power-lab wake=%d\n",resumed);
            failed|=!resumed;
            if (resumed) {
#ifdef BRIGHTNESS_LAB
                printf("frame=B fb=%u checked=1\n",target.fb_id);
#endif
                sleep(7);
                temperatures("after");
            }
        }
    }
    int restored=commit(original)==0;
    printf("restored=%d fb=%u\n",restored,original.fb_id);
#ifdef BRIGHTNESS_LAB
    failed|=brightness_final(saved) || level_failed;
#endif
    return failed || !restored;
}
