// SPDX-License-Identifier: GPL-3.0-only
#include <linux/input.h>
#include <poll.h>
#include <time.h>

#ifdef SLIDER_TRACE
#include "slider_trace.h"
#endif
enum source { TOUCH, POWER, VOLUME, SLIDER, HALL, SOURCES };
static const char *names[SOURCES]={"Synaptics S3706B","pm8941_pwrkey",
    "Volume keys","Alert slider","Hall effect sensor"};
static struct input_absinfo axes[2];
static int slot, down, active, pos[2], dirty, changed;
static unsigned touches, moves, releases, presses, ups, profiles, lids, drops;

static int scale(int v, int axis)
{
    int64_t lo=axes[axis].minimum, hi=axes[axis].maximum;
    if (hi<=lo || v<lo || v>hi) return -1;
    return (v-lo)*((axis?H:W)-1)/(hi-lo);
}

static void paint(int x,int y,uint32_t color)
{
    for (int i=0;i<2;i++)
        *(uint32_t *)(mapping[i]+y*strides[i]+4*x)=color;
}

static void dot(int x,int y,int radius)
{
    for (int a=-radius;a<=radius;a++)
        for (int b=-radius;b<=radius;b++)
            if (a*a+b*b<=radius*radius) paint(x+a,y+b,0x68f5bd);
    dirty=1;
}

static void indicator(int cover, int value)
{
    const int centers[]={218,431,660};
    for (int i=0;i<3-cover;i++)
        for (int a=-12;a<=12;a++)
            for (int b=-12;b<=12;b++)
                if (a*a+b*b<=144)
                    paint(centers[i]+a,1918+70*cover+b,i==value?0x68f5bd:0x536076);
    dirty=1;
}

static void consume(enum source src, struct input_event e)
{
    static int lost[SOURCES];
    int v=e.value;
    if (e.type==EV_SYN && e.code==SYN_DROPPED) {
        drops++;
        lost[src]=1;
        if (src==TOUCH) { down=active=changed=0; slot=-1; }
        return;
    }
    if (lost[src]) {
        if (e.type==EV_SYN && e.code==SYN_REPORT) lost[src]=0;
        return;
    }
    if (src==TOUCH) {
        if (e.type==EV_ABS) {
            if (e.code==ABS_MT_SLOT) slot=v;
            if (slot) return;
            if (e.code==ABS_MT_TRACKING_ID) down=v>=0;
            if (e.code==ABS_MT_POSITION_X || e.code==ABS_MT_POSITION_Y) {
                int axis=e.code==ABS_MT_POSITION_Y;
                pos[axis]=scale(v,axis);
                changed=1;
            }
        }
        if (e.type!=EV_SYN || e.code!=SYN_REPORT) return;
        if (down && !active) { touches++; dirty=1; }
        else if (!down && active) releases++;
        else if (active && changed) moves++;
        if (down && (!active || changed) && pos[0]>=92 && pos[0]<988 &&
            pos[1]>=552 && pos[1]<1448) dot(pos[0],pos[1],12);
        active=down;
        changed=0;
        return;
    }
    int key=-1;
    if (e.type==EV_KEY && (v==1 || v==0)) {
        if (src==POWER && e.code==KEY_POWER) key=2;
        if (src==VOLUME && e.code==KEY_VOLUMEUP) key=0;
        if (src==VOLUME && e.code==KEY_VOLUMEDOWN) key=1;
        if (key<0) return;
        if (!v) { ups|=1u<<key; return; }
        presses|=1u<<key;
    } else if (src==SLIDER && e.type==EV_ABS && e.code==ABS_SND_PROFILE && (unsigned)v<3) {
        indicator(0,v);
#ifdef SLIDER_TRACE
        printf("slider-event profile=%d\n",v);
#endif
        profiles|=1u<<v;
        key=3;
    } else if (src==HALL && e.type==EV_SW && e.code==SW_LID && (unsigned)v<2) {
        indicator(1,v);
#ifdef SLIDER_TRACE
        printf("slider-event lid=%d\n",v);
#endif
        lids|=1u<<v;
    }
    if (key>=0) dot(127+key%2*470,1622+key/2*164,16);
}

static long now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC,&t);
    return t.tv_sec*1000+t.tv_nsec/1000000;
}

static int display(const uint32_t frames[2])
{
    struct pollfd fds[SOURCES];
    for (int i=0;i<SOURCES;i++) fds[i]=(struct pollfd){.fd=-1,.events=POLLIN};
    unsigned devices=0;
    for (int n=0;n<32;n++) {
        char path[64], name[128]={0};
        snprintf(path,sizeof(path),"/dev/input/event%d",n);
        int fd=open(path,O_RDONLY|O_NONBLOCK|O_CLOEXEC);
        if (fd<0) continue;
        if (ioctl(fd,EVIOCGNAME(sizeof(name)-1),name)>=0)
            for (int i=0;i<SOURCES;i++) {
                if (strcmp(name,names[i]) || fds[i].fd>=0) continue;
                if (i==TOUCH && (ioctl(fd,EVIOCGABS(ABS_MT_POSITION_X),axes)<0 ||
                    ioctl(fd,EVIOCGABS(ABS_MT_POSITION_Y),axes+1)<0)) break;
                fds[i].fd=fd;
                devices|=1u<<i;
                fd=-1;
                break;
            }
        if (fd>=0) close(fd);
    }
    struct input_absinfo profile;
    unsigned long sw=0;
    int initial_profile=ioctl(fds[SLIDER].fd,EVIOCGABS(ABS_SND_PROFILE),&profile)<0?-1:profile.value;
    int initial_lid=ioctl(fds[HALL].fd,EVIOCGSW(sizeof(sw)),&sw)<0?-1:(int)(sw&1);
    indicator(0,initial_profile);
    indicator(1,initial_lid);
    printf("input-lab initial-profile=%d initial-lid=%d\n",initial_profile,initial_lid);
    printf("input-lab devices=%u\n",devices);
    struct drm_mode_crtc target=original;
    target.x=target.y=0;
    long start=now_ms(), next=start;
    int second=-1, failed=0;
    unsigned commits=0;
    for (;;) {
        long elapsed=now_ms()-start;
        if (elapsed>=28000) break;
        if (elapsed/1000!=second) {
            second=elapsed/1000;
#ifdef SLIDER_TRACE
            slider_sample(second,fds[SLIDER].fd);
#endif
            for (int y=2180;y<2192;y++)
                for (int x=0;x<920;x++)
                    paint(80+x,y,x<920*(28-second)/28?0x68f5bd:0x364355);
            dirty=1;
        }
        if (dirty && now_ms()>=next) {
            target.fb_id=frames[touches%2];
            if (commit(target)) { failed=1; break; }
            commits++;
            dirty=0;
            next=now_ms()+20;
        }
        if (poll(fds,SOURCES,20)<0 && errno!=EINTR) { failed=1; break; }
        for (int i=0;i<SOURCES;i++) {
            if (!fds[i].revents) continue;
            struct input_event batch[64];
            ssize_t len=read(fds[i].fd,batch,sizeof(batch));
            if (len<0 && (errno==EAGAIN || errno==EINTR)) continue;
            if (len<=0) { close(fds[i].fd); fds[i].fd=-1; drops++; continue; }
            for (int j=0;j<len/(int)sizeof(*batch);j++) consume(i,batch[j]);
        }
    }
    int restored=commit(original)==0;
    printf("input-lab touches=%u moves=%u releases=%u presses=%u ups=%u profiles=%u lids=%u drops=%u commits=%u failed=%d\n",
           touches,moves,releases,presses,ups,profiles,lids,drops,commits,failed);
    printf("restored=%d fb=%u\n",restored,original.fb_id);
    return failed || !restored || drops || devices!=31;
}
