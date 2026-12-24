#pragma once
// SPDX-License-Identifier: GPL-3.0-only
#include <linux/input.h>
#include "slider_trace.h"

static int switch_device(const char *label)
{
    char path[64];
    for (int i=0;i<32;i++) {
        char name[128]={0};
        snprintf(path,sizeof(path),"/dev/input/event%d",i);
        int fd=open(path,O_RDONLY|O_NONBLOCK|O_CLOEXEC);
        if (fd<0) continue;
        if (ioctl(fd,EVIOCGNAME(sizeof(name)-1),name)>=0 && !strcmp(label,name)) return fd;
        close(fd);
    }
    return -1;
}

// Keep the descriptors open. Reopening gpio-keys can resample its state.
static const char *switch_snapshot(void)
{
    static int slider=-1, hall=-1;
    static char reply[112];
    if (slider<0) slider=switch_device("Alert slider");
    if (hall<0) hall=switch_device("Hall effect sensor");
    struct input_absinfo a;
    unsigned long sw=0, counts[4];
    if (slider<0 || hall<0 || ioctl(slider,EVIOCGABS(ABS_SND_PROFILE),&a)<0 ||
        a.value<0 || a.value>2 || ioctl(hall,EVIOCGSW(sizeof(sw)),&sw)<0)
        return "UNAVAILABLE";
    FILE *f=fopen("/sys/bus/platform/devices/alert-slider/lab_contacts","r");
    if (!f) return "UNAVAILABLE";
    int mask=fgetc(f)-'0';
    int valid=mask>=0 && mask<=7 && fgetc(f)=='\n';
    fclose(f);
    if (!valid) return "UNAVAILABLE";
    f=fopen("/proc/interrupts","r");
    if (!f) return "UNAVAILABLE";
    int error=slider_counts(f,counts);
    fclose(f);
    if (error) return "UNAVAILABLE";
    snprintf(reply,sizeof(reply),"SWITCH %d %d %lu %lu %lu %lu %lu",mask,a.value,
             sw&1,counts[0],counts[1],counts[2],counts[3]);
    return reply;
}
