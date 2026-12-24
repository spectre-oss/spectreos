// SPDX-License-Identifier: GPL-3.0-only
// QEMU guest only. Drive gpio-sim pulls, never a hardware GPIO.
#include <fcntl.h>
#include <linux/input.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/reboot.h>
#include <unistd.h>
#define SLIDER_CONTACTS
#include "screen_switch.h"

#define CHECK(x) do { if (!(x)) { printf("switch-fail line=%d %s\n",__LINE__,#x); stop(); } } while (0)
static void stop(void)
{
    reboot(RB_POWER_OFF);
    _exit(1);
}

#include "sim-pull.h"

static void event(int fd, int type, int code, int expected)
{
    struct input_event e;
    int count=0;
    while (read(fd,&e,sizeof(e))==sizeof(e)) {
        CHECK(e.type!=EV_SYN || e.code!=SYN_DROPPED);
        if (e.type!=type || e.code!=code) continue;
        CHECK(e.value==expected);
        count++;
    }
    CHECK(count==(expected>=0));
}

static void sample(int fd,int step,int mask,int value)
{
    FILE *f=fopen("/sys/bus/platform/devices/alert-slider/lab_contacts","r");
    int observed;
    CHECK(f && fscanf(f,"%d",&observed)==1 && observed==mask);
    fclose(f);
    struct input_absinfo a;
    CHECK(ioctl(fd,EVIOCGABS(ABS_SND_PROFILE),&a)==0 && a.value==value);
    static unsigned long base[4];
    static const unsigned offsets[][4]={
        {0,0,0,0},{1,0,0,0},{1,1,0,0},{1,2,0,0},{1,2,1,0},
        {1,2,2,0},{1,3,2,0},{1,4,2,0},{2,4,2,0},{2,4,2,2}
    };
    unsigned long counts[4];
    FILE *irq=fopen("/proc/interrupts","r");
    CHECK(irq && !slider_counts(irq,counts));
    fclose(irq);
    if (!step) memcpy(base,counts,sizeof(base));
    for (int j=0;j<4;j++) CHECK(counts[j]==base[j]+offsets[step][j]);
    char expected[112];
    snprintf(expected,sizeof(expected),"SWITCH %d %d 0 %lu %lu %lu %lu",mask,value,
             counts[0],counts[1],counts[2],counts[3]);
    CHECK(!strcmp(switch_snapshot(),expected));
    slider_sample(step,fd);
}

int main(void)
{
    if (getpid()!=1) return 1;
    setbuf(stdout,NULL);
    CHECK(!mount("devtmpfs","/dev","devtmpfs",0,NULL));
    CHECK(!mount("sysfs","/sys","sysfs",0,NULL));
    CHECK(!mount("proc","/proc","proc",0,NULL));
    pull(52,0); pull(24,0); pull(124,0);
    int slider=switch_device("Alert slider"), hall=switch_device("Hall effect sensor");
    CHECK(slider>=0 && hall>=0);
    usleep(50000);
    sample(slider,0,1,0);
    int pins[]={126,52,24};
    int route[]={0,1,2,1,0};
    for (int i=1;i<=4;i++) {
        pull(pins[route[i-1]],0);
        // On the return from vibrate leave all contacts open past debounce.
        if (i==4) usleep(500000);
        event(slider,EV_ABS,ABS_SND_PROFILE,-1);
        sample(slider,2*i-1,0,route[i-1]);
        pull(pins[route[i]],1);
        event(slider,EV_ABS,ABS_SND_PROFILE,route[i]);
        sample(slider,2*i,1<<route[i],route[i]);
    }
    pull(124,1);
    event(hall,EV_SW,SW_LID,1);
    CHECK(!strncmp(switch_snapshot(),"SWITCH 1 0 1 ",13));
    pull(124,0);
    event(hall,EV_SW,SW_LID,0);
    sample(slider,9,1,0);
    puts("switch-test PASS");
    stop();
}
