// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include <stdlib.h>
// Count only labelled gpio-keys IRQs. Never export the interrupt table.
static int slider_counts(FILE *fp, unsigned long counts[4])
{
    const char *labels[]={"Silent","Vibrate","Ring","Hall Effect Sensor"};
    char line[1024];
    unsigned cpus=0, seen=0;
    if (!fgets(line,sizeof(line),fp)) return -1;
    for (char *p=line;(p=strstr(p,"CPU"));p+=3) cpus++;
    if (!cpus || cpus>8) return -1;
    while (fgets(line,sizeof(line),fp)) {
        char *p=strchr(line,':');
        if (!p) continue;
        p++;
        line[strcspn(line,"\n")]=0;
        for (int i=0;i<4;i++) {
            size_t n=strlen(line), k=strlen(labels[i]);
            if (n<=k || line[n-k-1]!=' ' || strcmp(line+n-k,labels[i])) continue;
            if (seen&(1u<<i)) return -1;
            seen|=1u<<i;
            counts[i]=0;
            for (unsigned j=0;j<cpus;j++) {
                char *end;
                unsigned long v=strtoul(p,&end,10);
                if (end==p) return -1;
                counts[i]+=v;
                p=end;
            }
        }
    }
    return seen==15 && !ferror(fp) ? 0 : -1;
}

static inline void slider_sample(int second, int fd)
{
#ifdef SLIDER_CONTACTS
    FILE *pins=fopen("/sys/bus/platform/devices/alert-slider/lab_contacts","r");
    int mask=-1;
    if (pins) {
        int c=fgetc(pins);
        if (c>='0' && c<='7' && fgetc(pins)=='\n') mask=c-'0';
        fclose(pins);
    }
    printf("slider-contacts second=%d mask=%d\n",second,mask);
#endif
    FILE *fp=fopen("/proc/interrupts","r");
    unsigned long counts[4];
    int ok=fp && !slider_counts(fp,counts);
    if (fp) fclose(fp);
    struct input_absinfo a;
    int value=ioctl(fd,EVIOCGABS(ABS_SND_PROFILE),&a)<0?-1:a.value;
    if (ok)
        printf("slider-irq second=%d profile=%d silent=%lu vibrate=%lu ring=%lu hall=%lu\n",
               second,value,counts[0],counts[1],counts[2],counts[3]);
    else printf("slider-irq second=%d profile=%d unavailable\n",second,value);
}
