// SPDX-License-Identifier: GPL-3.0-only
// Sunfish only. Reuse the active DSI mode and leave storage untouched.
#include <drm/drm.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/fb.h>
#include <linux/input.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

enum { W=1080, H=2340, ROW=W*4 };
static uint32_t base[H][W];
static uint8_t *pixels;
static unsigned pitch;
static int card=-1, fb=-1;
static struct drm_mode_crtc old;
static uint32_t connector;
static struct drm_mode_crtc scanout;
static unsigned commits;
static int refresh(void)
{
    // Command-mode DSI needs an explicit commit even when the FB ID is unchanged.
    if (card>=0) {
        if (ioctl(card, DRM_IOCTL_MODE_SETCRTC, &scanout)) return -1;
    } else if (pwrite(fb,pixels,H*pitch,0)!=(ssize_t)(H*pitch)) return -1;
    commits++;
    return 0;
}

static int valid(unsigned stride, uint64_t size)
{
    return stride >= ROW && stride <= 16384 && !(stride%4) &&
           size >= (uint64_t)stride*H && size <= 64*1024*1024;
}

#include "torch.h"
static int torch_visible(void);
static uint32_t menu_frame[H][W];
static int menu=-1;

static void clear_frame(void)
{
    for (int y=0; y<H; y++) memcpy(pixels+y*pitch, menu<0?base[y]:menu_frame[y], ROW);
    if (menu<0 && torch_visible()) {
        uint32_t color=torch_error?0xffff6666:torch_pid?0xffffc171:0xff577081;
        for (int j=-18;j<=18;j++) for (int i=-18;i<=18;i++)
            if (i*i+j*j<=324) ((uint32_t *)(pixels+(1170+j)*pitch))[113+i]=color;
    }
    if (menu>=0) {
        for (int j=858+234*menu;j<954+234*menu;j++)
            for (int i=120;i<132;i++) ((uint32_t *)(pixels+j*pitch))[i]=0xff6ce9c4;
    }
}

static int kms(void)
{
    card=open("/dev/dri/card0",O_RDWR);
    uint32_t ids[16];
    struct drm_mode_card_res r={.count_connectors=16,.connector_id_ptr=(uintptr_t)ids};
    if (card<0 || ioctl(card,DRM_IOCTL_MODE_GETRESOURCES,&r) || r.count_connectors>16) return -1;
    for (unsigned i=0;i<r.count_connectors;i++) {
        struct drm_mode_modeinfo mode;
        struct drm_mode_get_connector c={.connector_id=ids[i],.count_modes=1,.modes_ptr=(uintptr_t)&mode};
        if (ioctl(card,DRM_IOCTL_MODE_GETCONNECTOR,&c) || c.connection!=1 ||
            c.connector_type!=DRM_MODE_CONNECTOR_DSI || !c.encoder_id) continue;
        struct drm_mode_get_encoder e={.encoder_id=c.encoder_id};
        if (ioctl(card,DRM_IOCTL_MODE_GETENCODER,&e)) return -1;
        old.crtc_id=e.crtc_id;
        if (ioctl(card,DRM_IOCTL_MODE_GETCRTC,&old) || !old.mode_valid ||
            !old.fb_id || old.mode.hdisplay!=W || old.mode.vdisplay!=H) return -1;
        connector=ids[i];
        old.set_connectors_ptr=(uintptr_t)&connector;
        old.count_connectors=1;
        break;
    }
    if (!connector) return -1;
    struct drm_mode_create_dumb b={.width=W,.height=H,.bpp=32};
    if (ioctl(card,DRM_IOCTL_MODE_CREATE_DUMB,&b) || !valid(b.pitch,b.size)) return -1;
    struct drm_mode_fb_cmd f={.width=W,.height=H,.bpp=32,.depth=24,.pitch=b.pitch,.handle=b.handle};
    struct drm_mode_map_dumb m={.handle=b.handle};
    if (ioctl(card,DRM_IOCTL_MODE_ADDFB,&f) || ioctl(card,DRM_IOCTL_MODE_MAP_DUMB,&m)) return -1;
    pixels=mmap(NULL,b.size,PROT_READ|PROT_WRITE,MAP_SHARED,card,m.offset);
    if (pixels==MAP_FAILED) return -1;
    pitch=b.pitch;
    clear_frame();
    scanout=old;
    scanout.fb_id=f.fb_id;
    scanout.x=scanout.y=0;
    if (!refresh()) return 0;
    munmap(pixels,b.size);
    return -1;
}

static int fallback(void)
{
    struct fb_fix_screeninfo f;
    struct fb_var_screeninfo v;
    fb=open("/dev/fb0",O_RDWR);
    if (fb<0 || ioctl(fb,FBIOGET_FSCREENINFO,&f) || ioctl(fb,FBIOGET_VSCREENINFO,&v) ||
        v.xres!=W || v.yres!=H || v.xoffset || v.yoffset || v.bits_per_pixel!=32 ||
        v.red.offset!=16 || v.green.offset!=8 || v.blue.offset || !valid(f.line_length,f.smem_len)) return -1;
    pitch=f.line_length;
    pixels=calloc(H,pitch);
    if (!pixels) return -1;
    clear_frame();
    return pwrite(fb,pixels,H*pitch,0)==(ssize_t)(H*pitch)?0:-1;
}

static int axis(int v, struct input_absinfo a, int length)
{
    if (v<=a.minimum) return 0;
    if (v>=a.maximum) return length-1;
    return ((int64_t)v-a.minimum)*(length-1)/((int64_t)a.maximum-a.minimum);
}

static struct input_absinfo ax,ay;
static int touch_open(void)
{
    for (int i=0;i<32;i++) {
        char path[40],name[80]={0};
        snprintf(path,sizeof path,"/dev/input/event%d",i);
        int fd=open(path,O_RDONLY|O_NONBLOCK);
        if (fd<0) continue;
        if (ioctl(fd,EVIOCGNAME(sizeof name-1),name)>0 && !strcmp(name,"stmfts") &&
            !ioctl(fd,EVIOCGABS(ABS_MT_POSITION_X),&ax) && ax.maximum>ax.minimum &&
            !ioctl(fd,EVIOCGABS(ABS_MT_POSITION_Y),&ay) && ay.maximum>ay.minimum) return fd;
        close(fd);
    }
    return -1;
}

static int slot,x,y,down,lastx,lasty,drawn;
static unsigned starts,moves,ends;
#include "launcher.h"
static int torch_visible(void) { return page==TORCH; }
static void dot(int cx,int cy,int radius)
{
    for (int j=-radius;j<=radius;j++) {
        if ((unsigned)(cy+j)>=H) continue;
        uint32_t *row=(uint32_t *)(pixels+(cy+j)*pitch);
        for (int i=-radius;i<=radius;i++)
            if ((unsigned)(cx+i)<W && i*i+j*j<=radius*radius)
                base[cy+j][cx+i]=row[cx+i]=0xff6ce9c4;
    }
}

static int menu_choose(int choice)
{
    static const char *commands[]={NULL,"/bin/labctl reboot","/bin/labctl fastboot","/bin/labctl poweroff"};
    if (choice<0 || choice>3) return 0;
    if (choice && system(commands[choice])!=0) return 0;
    menu=-1;
    clear_frame();
    return 1;
}

static int menu_hit(int px,int py)
{
    int dy=py-810;
    if (px<96 || px>=984 || dy<0 || dy>=4*234 || dy%234>=192) return -1;
    return dy/234;
}

static int menu_release(void)
{
    int choice=menu_hit(x,y);
    return !dragged && choice==menu_hit(anchor_x,anchor_y) && menu_choose(choice);
}

static int event(struct input_event e)
{
    if (e.type==EV_ABS) {
        if (e.code==ABS_MT_SLOT) slot=e.value;
        if (slot) return 0;
        if (e.code==ABS_MT_TRACKING_ID) {
            if (e.value<0 && down) {
                ends++;
                down=0;
                int tap=drawn && (menu>=0?menu_release():release());
                drawn=0;
                return tap;
            }
            down=e.value>=0;
            drawn=0;
        }
        if (e.code==ABS_MT_POSITION_X) x=axis(e.value,ax,W);
        if (e.code==ABS_MT_POSITION_Y) y=axis(e.value,ay,H);
    }
    if (e.type==EV_SYN && e.code==SYN_DROPPED) down=drawn=0;
    if (e.type!=EV_SYN || e.code!=SYN_REPORT || !down) return 0;
    if (!drawn) {
        starts++;
        anchor_x=x; anchor_y=y; anchor_scroll=scroll; dragged=0;
        if (menu<0 && tracing) dot(x,y,36);
    } else {
        int dx=x-lastx,dy=y-lasty,n=(abs(dx)+abs(dy))/6+1;
        if (!dx && !dy) return 0;
        moves++;
        if (abs(x-anchor_x)>24 || abs(y-anchor_y)>24) dragged=1;
        if (menu<0 && page<0 && !list_mode && dragged && anchor_y>=HEADER) {
            int target=anchor_scroll+anchor_y-y;
            scroll=target<0?0:target>LIMIT?LIMIT:target;
            if (selected>=0) {
                int top=318+528*(selected/2)-scroll;
                if (top<HEADER || top+492>H) selected=-1;
            }
        }
        if (menu<0 && tracing) {
            // A large jump must leave a visible gap in the diagnostic trail.
            if (dx*dx+dy*dy>90*90) dot(x,y,12);
            else for (int i=1;i<=n;i++) dot(lastx+dx*i/n,lasty+dy*i/n,12);
        }
    }
    lastx=x; lasty=y; drawn=1;
    return menu<0 && (tracing || (page<0 && !list_mode && dragged));
}

static int off, held;
static unsigned toggles, failures;

static int key_open(int code)
{
    for (int i=0; i<32; i++) {
        char path[40], name[80]={0};
        unsigned char keys[KEY_MAX/8+1]={0};
        snprintf(path,sizeof path,"/dev/input/event%d",i);
        int fd=open(path,O_RDONLY|O_NONBLOCK|O_CLOEXEC);
        if (fd<0) continue;
        if (ioctl(fd,EVIOCGNAME(sizeof name-1),name)>0 &&
            (code!=KEY_POWER || !strcmp(name,"pm8941_pwrkey")) &&
            ioctl(fd,EVIOCGBIT(EV_KEY,sizeof keys),keys)>0 &&
            (keys[code/8] & (1u<<(code%8)))) return fd;
        close(fd);
    }
    return -1;
}

enum power_action { NONE, SELECT, BLANK, WAKE, MENU };
enum { SELECT_MS=500, HOLD_MS=1500 };
static int64_t pressed_at;

static int64_t monotonic_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC,&t);
    return (int64_t)t.tv_sec*1000+t.tv_nsec/1000000;
}

static enum power_action hold_action(int64_t now)
{
    if (held!=1 || now-pressed_at<HOLD_MS) return NONE;
    held=2; // Consume the release, so the menu cannot immediately activate.
    return MENU;
}

static enum power_action power_event(struct input_event e, int64_t now)
{
    if (e.type==EV_SYN && e.code==SYN_DROPPED) held=0;
    if (e.type!=EV_KEY || e.code!=KEY_POWER) return NONE;
    if (e.value==1 && !held) {
        pressed_at=now;
        held=off?2:1;
        return off?WAKE:NONE;
    }
    if (e.value!=0) return NONE;
    int pending=held==1;
    held=0;
    if (!pending) return NONE;
    if (now-pressed_at>=HOLD_MS) return MENU;
    return now-pressed_at>=SELECT_MS?SELECT:BLANK;
}

static int power_select(void)
{
    down=drawn=0;
    if (menu>=0) return menu_choose(menu);
    if (page==0 && !tracing) {
        start_trace();
    } else if (page>=0) {
        tracing=0;
        sample=page=-1;
        reveal_selection();
        viewport();
    } else if (selected<0) {
        selected=list_mode?0:2*((scroll+527)/528);
        reveal_selection();
        viewport();
    } else if (!open_test(selected)) {
        return 0;
    }
    clear_frame();
    return 1;
}

static int display_power(int blank)
{
    if (card<0)
        return ioctl(fb,FBIOBLANK,blank ? FB_BLANK_POWERDOWN : FB_BLANK_UNBLANK);
    // Keep the original connector and mode in scanout for the next press.
    struct drm_mode_crtc disabled={.crtc_id=scanout.crtc_id};
    if (blank) return ioctl(card,DRM_IOCTL_MODE_SETCRTC,&disabled);
    return refresh();
}

static void toggle(int (*set_power)(int))
{
    if (set_power(!off)) {
        failures++;
        return;
    }
    off=!off;
    toggles++;
    down=drawn=0;
    if (off) clear_frame();
}

static int power_dispatch(enum power_action action)
{
    if (action!=NONE && torch_finish(1)) clear_frame();
    if (action==SELECT) return power_select();
    if (action==MENU) {
        down=drawn=0;
        menu=menu<0?0:-1;
        clear_frame();
        return 1;
    }
    if (action==BLANK || action==WAKE) toggle(display_power);
    return 0;
}

static int scanout_enabled(void)
{
    struct drm_mode_crtc current={.crtc_id=scanout.crtc_id};
    if (card<0 || ioctl(card,DRM_IOCTL_MODE_GETCRTC,&current)) return -1;
    return !!current.mode_valid;
}

static int backlight_power(void)
{
    int value=-1;
    FILE *f=fopen("/sys/class/backlight/ae94000.dsi.0/bl_power","r");
    if (f) {
        if (fscanf(f,"%d",&value)!=1) value=-1;
        fclose(f);
    }
    return value;
}

// Gadget open and last close can both sleep with no host reader. Only
// this worker touches the USB tty. The input loop writes atomic samples
// to a nonblocking pipe and keeps /run/touch available independently.
static int telemetry=-1;
static void start_telemetry(void)
{
    int p[2];
    if (pipe(p)) return;
    if (fcntl(p[1],F_SETFL,O_NONBLOCK)<0 || fcntl(p[1],F_SETFD,FD_CLOEXEC)<0) {
        close(p[0]); close(p[1]); return;
    }
    pid_t pid=fork();
    if (!pid) {
        close(p[1]);
        char line[384];
        int fd=-1;
        ssize_t n;
        while ((n=read(p[0],line,sizeof line))>0) {
            if (fd<0) fd=open("/dev/ttyGS0",O_WRONLY|O_NONBLOCK|O_NOCTTY);
            if (fd>=0 && write(fd,line,n)<0 && errno!=EAGAIN) {
                close(fd);
                fd=-1;
            }
        }
        _exit(0);
    }
    close(p[0]);
    if (pid<0) { close(p[1]); return; }
    signal(SIGPIPE,SIG_IGN);
    telemetry=p[1];
}

static void status(int power_fd)
{
    char line[384];
    int len=snprintf(line,sizeof line,"LAB_TOUCH display=%s input=%s contacts=%u moves=%u lifts=%u frames=%u key=%d off=%d crtc=%d bl=%d toggles=%u errors=%u page=%d scroll=%d layout=%s selected=%d up=%u down=%u trace=%d menu=%d torch=%d\n",
                     card>=0?"kms":"fb0",ax.maximum>ax.minimum?"stmfts":"missing",starts,moves,ends,commits,
                     power_fd>=0,off,scanout_enabled(),backlight_power(),toggles,failures,page,scroll,list_mode?"list":"grid",
                     selected,volume_up,volume_down,tracing,menu,torch_error?-1:!!torch_pid);
    FILE *f=fopen("/run/touch","w");
    if (f) { fputs(line,f); fclose(f); }
    if (telemetry>=0) {
        ssize_t sent=write(telemetry,line,len);
        (void)sent; // Drop a sample if the pipe is full.
    }
}

int main(void)
{
    if (fread(list,1,sizeof list,stdin)!=sizeof list ||
        fread(grid,1,sizeof grid,stdin)!=sizeof grid ||
        fread(menu_frame,1,sizeof menu_frame,stdin)!=sizeof menu_frame || getchar()!=EOF) return 1;
    start_telemetry();
    selected=0;
    viewport();
    if (kms()) {
        if (card>=0) close(card);
        card=-1;
        if (fallback()) return 2;
    }
    int fd=touch_open(), key=key_open(KEY_POWER);
    const int codes[]={KEY_VOLUMEUP,KEY_VOLUMEDOWN};
    int volume[]={key_open(codes[0]),key_open(codes[1])};
    time_t start=time(NULL),last=0;
    while (time(NULL)-start<900) {
        struct pollfd p[]={{.fd=fd,.events=POLLIN},{.fd=key,.events=POLLIN},
                           {.fd=volume[0],.events=POLLIN},{.fd=volume[1],.events=POLLIN}};
        int ready=poll(p,4,held==1?20:250);
        time_t now=time(NULL);
        int dirty=torch_finish(0);
        if (dirty) clear_frame();
        if (ready>0 && (p[1].revents&POLLIN)) {
            struct input_event keys[16];
            ssize_t n=read(key,keys,sizeof keys);
            for (int i=0;i<n/(ssize_t)sizeof *keys;i++) {
                enum power_action action=power_event(keys[i],monotonic_ms());
                if (action==NONE) continue;
                dirty|=power_dispatch(action);
                status(key);
            }
        }
        if (ready>0 && (p[1].revents&(POLLHUP|POLLERR|POLLNVAL))) {
            close(key);
            key=-1;
            held=0;
            if (off) toggle(display_power);
        }
        if (power_dispatch(hold_action(monotonic_ms()))) {
            dirty=1;
            status(key);
        }
        for (int k=0;ready>0 && k<2;k++) {
            if (p[2+k].revents&POLLIN) {
                struct input_event keys[16];
                ssize_t n=read(volume[k],keys,sizeof keys);
                for (int i=0;i<n/(ssize_t)sizeof *keys;i++) {
                    if (menu>=0) {
                        if (off || keys[i].type!=EV_KEY || keys[i].code!=codes[k] || keys[i].value!=1) continue;
                        menu=(menu+(k?1:3))%4;
                        clear_frame();
                    } else if (!navigate(keys[i],codes[k],off)) continue;
                    dirty=1;
                    if (down) dragged=1;
                    status(key);
                }
            }
            if (p[2+k].revents&(POLLHUP|POLLERR|POLLNVAL)) {
                close(volume[k]);
                volume[k]=-1;
            }
        }
        if (ready>0 && (p[0].revents&POLLIN)) {
            struct input_event events[128];
            ssize_t n=read(fd,events,sizeof events);
            for (int i=0;i<n/(ssize_t)sizeof *events;i++) {
                if (!off) dirty|=event(events[i]);
                else if (events[i].type==EV_ABS && events[i].code==ABS_MT_SLOT)
                    slot=events[i].value;
            }
        }
        if (ready>0 && (p[0].revents&(POLLHUP|POLLERR|POLLNVAL))) { close(fd); fd=-1; }
        if (now!=last) {
            if (fd<0) fd=touch_open();
            if (key<0) key=key_open(KEY_POWER);
            for (int k=0;k<2;k++) if (volume[k]<0) volume[k]=key_open(codes[k]);
            status(key);
            last=now;
        }
        if (off) continue;
        if (dirty && menu<0 && page<0) { viewport(); clear_frame(); }
        if (dirty && refresh()) { perror("display refresh"); break; }
    }
    torch_finish(1);
    if (off && card<0) display_power(0);
    if (card>=0 && ioctl(card,DRM_IOCTL_MODE_SETCRTC,&old)) return 4;
    return 0;
}
