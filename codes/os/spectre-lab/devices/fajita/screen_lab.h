// SPDX-License-Identifier: GPL-3.0-only
#ifdef SCREEN_SWITCH
#include "screen_switch.h"
#endif
#include <poll.h>
#include <termios.h>
#include <time.h>

static int screen_off(void)
{
    struct drm_mode_crtc off={.crtc_id=original.crtc_id};
    struct drm_mode_crtc actual=off;
    return ioctl(card,DRM_IOCTL_MODE_SETCRTC,&off) ||
           ioctl(card,DRM_IOCTL_MODE_GETCRTC,&actual) ||
           actual.mode_valid || actual.fb_id;
}

static int screen_state(const uint32_t frames[2])
{
    struct drm_mode_crtc actual={.crtc_id=original.crtc_id};
    if (ioctl(card,DRM_IOCTL_MODE_GETCRTC,&actual)) return -1;
    if (!actual.mode_valid && !actual.fb_id) return 0;
    for (int i=0;i<2;i++)
        if (actual.mode_valid && actual.fb_id==frames[i]) return i+1;
    return -1;
}

static const char *request(const char *cmd, const uint32_t frames[2], long now, long *deadline)
{
#ifdef SCREEN_SWITCH
    if (!strcmp(cmd,"SWITCH"))
        return screen_state(frames)==0 ? switch_snapshot() : "UNAVAILABLE";
#endif
    int frame=0;
    if (!strcmp(cmd,"OFF")) {
        if (screen_state(frames)!=0 && screen_off()) return "ERROR";
        *deadline=0;
    } else if (!strcmp(cmd,"ON") || !strcmp(cmd,"B")) {
        frame=!strcmp(cmd,"B")?2:1;
        struct drm_mode_crtc target=original;
        target.x=target.y=0;
        target.fb_id=frames[frame-1];
        if (commit(target)) return "ERROR";
        *deadline=now+15;
    } else if (!strcmp(cmd,"FASTBOOT")) {
        return "FASTBOOT";
    } else if (strcmp(cmd,"STATUS")) {
        return "INVALID";
    }
    int state=screen_state(frames);
    if (state<0 || (frame && state!=frame)) return "ERROR";
    return state==0?"OFF":state==1?"ON":"B";
}

static int configured(void)
{
    char path[192],state[32];
    FILE *f=fopen("/sys/kernel/config/usb_gadget/lab/UDC","r");
    char name[96];
    if (!f) return 0;
    int ok=fscanf(f,"%95s",name)==1;
    fclose(f);
    if (!ok) return 0;
    snprintf(path,sizeof(path),"/sys/class/udc/%s/state",name);
    f=fopen(path,"r");
    if (!f) return 0;
    ok=fgets(state,sizeof(state),f) && !strcmp(state,"configured\n");
    fclose(f);
    return ok;
}

static long seconds(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC,&t);
    return t.tv_sec;
}

static int display(const uint32_t frames[2])
{
    if (screen_off()) return 1;
    long deadline=0, last=-1;
    int fd=-1, linked=0;
    char cmd[24];
    unsigned used=0;
    for (;;) {
        long now=seconds();
        if (deadline && now>=deadline && strcmp(request("OFF",frames,now,&deadline),"OFF")) return 1;
        if (!configured()) {
            if (deadline && strcmp(request("OFF",frames,now,&deadline),"OFF")) return 1;
            if (fd>=0) close(fd);
            fd=-1;
            used=0;
            usleep(250000);
            continue;
        }
        if (fd<0) {
            fd=open("/dev/ttyGS0",O_RDWR|O_NONBLOCK|O_NOCTTY);
            if (fd<0) { usleep(250000); continue; }
            struct termios t;
            if (tcgetattr(fd,&t)) return 1;
            cfmakeraw(&t);
            if (tcsetattr(fd,TCSANOW,&t)) return 1;
        }
        if (linked && now!=last) {
            if (!deadline && screen_state(frames)!=0 && screen_off()) return 1;
            int beat=open("/run/display-alive",O_WRONLY|O_CREAT,0600);
            if (beat<0) return 1;
            close(beat);
            last=now;
        }
        struct pollfd p={fd,POLLIN,0};
        int n=poll(&p,1,250);
        if (!n || (n<0 && errno==EINTR)) continue;
        char c;
        if (n<0 || !(p.revents&POLLIN) || read(fd,&c,1)!=1) {
            close(fd); fd=-1; used=0; usleep(250000); continue;
        }
        if (c!='\n') {
            if (used<sizeof(cmd)-1 && c>='A' && c<='Z') cmd[used++]=c;
            else used=sizeof(cmd);
            continue;
        }
        if (used>=sizeof(cmd)) { used=0; continue; }
        cmd[used]=0;
        used=0;
        const char *reply=request(cmd,frames,now,&deadline);
#ifdef SCREEN_SWITCH
        char line[144];
#else
        char line[48];
#endif
        int len=snprintf(line,sizeof(line),"FAJITA-SCREEN %s\n",reply);
        if (write(fd,line,len)!=len) { close(fd); fd=-1; }
        else if (!strcmp(cmd,"OFF") && !strcmp(reply,"OFF")) linked=1;
        if (!strcmp(reply,"FASTBOOT")) { usleep(250000); return 0; }
        if (!strcmp(reply,"ERROR")) return 1;
    }
}
