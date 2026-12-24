// SPDX-License-Identifier: GPL-2.0-only
// Only the virtual ALSA Loopback card may be opened.
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>
#include <sound/asound.h>

#define CHECK(x) do { if (!(x)) { printf("pcm-error line=%d errno=%d\n", __LINE__, errno); exit(1); } } while (0)
#define PCM(k) SNDRV_PCM_HW_PARAM_##k

static void exact(struct snd_pcm_hw_params *p, unsigned key, unsigned value)
{
    if (key <= PCM(LAST_MASK)) {
        struct snd_mask *m=&p->masks[key-PCM(FIRST_MASK)];
        memset(m,0,sizeof(*m));
        m->bits[value/32]=1u<<(value%32);
    } else {
        struct snd_interval *v=&p->intervals[key-PCM(FIRST_INTERVAL)];
        v->min=v->max=value;
        v->integer=1;
    }
}

static int setup(int capture,unsigned rate,unsigned channels,unsigned format)
{
    int fd=open(capture?"/dev/snd/pcmC0D1c":"/dev/snd/pcmC0D0p",O_RDWR|O_CLOEXEC);
    CHECK(fd>=0);
    struct snd_pcm_info info={0};
    CHECK(ioctl(fd,SNDRV_PCM_IOCTL_INFO,&info)==0);
    CHECK(!strcmp((char *)info.id,"Loopback PCM") && info.card==0 &&
          info.device==(unsigned)capture && !info.subdevice && info.stream==capture);
    struct snd_pcm_hw_params p={.rmask=UINT_MAX};
    memset(p.masks,0xff,sizeof(p.masks));
    for (unsigned i=0;i<=PCM(LAST_INTERVAL)-PCM(FIRST_INTERVAL);i++)
        p.intervals[i].max=UINT_MAX;
    exact(&p,PCM(ACCESS),SNDRV_PCM_ACCESS_RW_INTERLEAVED);
    exact(&p,PCM(FORMAT),format);
    exact(&p,PCM(SUBFORMAT),SNDRV_PCM_SUBFORMAT_STD);
    exact(&p,PCM(CHANNELS),channels);
    exact(&p,PCM(RATE),rate);
    exact(&p,PCM(PERIOD_SIZE),256);
    exact(&p,PCM(BUFFER_SIZE),8192);
    CHECK(ioctl(fd,SNDRV_PCM_IOCTL_HW_PARAMS,&p)==0);
    CHECK(ioctl(fd,SNDRV_PCM_IOCTL_PREPARE)==0);
    return fd;
}

static void test(unsigned rate,unsigned channels,unsigned bits)
{
    unsigned format=bits==16?SNDRV_PCM_FORMAT_S16_LE:SNDRV_PCM_FORMAT_S24_LE;
    unsigned step=channels*(bits==16?2:4);
    int out=setup(0,rate,channels,format);
    int in=setup(1,rate,channels,format);
    uint8_t src[4096*16], dst[3072*16];
    uint32_t seed=rate+bits+channels;
    for (unsigned i=0;i<4096*step;i++) {
        seed=1664525u*seed+1013904223u;
        src[i]=(bits==24 && i%4==3)?0:seed>>24;
    }
    struct snd_xferi tx={.buf=src,.frames=4096},rx={.buf=dst,.frames=3072};
    CHECK(ioctl(in,SNDRV_PCM_IOCTL_START)==0);
    CHECK(ioctl(out,SNDRV_PCM_IOCTL_WRITEI_FRAMES,&tx)>=0 && tx.result==4096);
    CHECK(ioctl(in,SNDRV_PCM_IOCTL_READI_FRAMES,&rx)>=0 && rx.result==3072);
    CHECK(ioctl(out,SNDRV_PCM_IOCTL_DROP)==0);
    CHECK(ioctl(in,SNDRV_PCM_IOCTL_DROP)==0);
    close(in);
    close(out);
    unsigned offset=0;
    while (offset<=1024 && memcmp(dst+offset*step,src,2048*step)) offset++;
    CHECK(offset<=1024);
    printf("pcm-pass rate=%u channels=%u bits=%u frames=2048 offset=%u\n",rate,channels,bits,offset);
}

int main(void)
{
    setvbuf(stdout,NULL,_IOLBF,0);
    alarm(6);
    FILE *f=fopen("/proc/asound/card0/id","r");
    char id[64];
    CHECK(f && fgets(id,sizeof(id),f) && !strcmp(id,"Loopback\n"));
    fclose(f);
    test(48000,2,16);
    test(44100,2,16);
    test(16000,1,16);
    test(8000,1,16);
    test(48000,2,24);
    test(48000,4,24);
    puts("pcm-complete");
    return 0;
}
