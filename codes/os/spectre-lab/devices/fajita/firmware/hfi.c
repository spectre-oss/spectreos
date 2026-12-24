// SPDX-License-Identifier: GPL-2.0-only
// Original firmware-side startup protocol for the Linux A630 HFI v1 interface.
// Wire definitions and SDM845 table from Linux msm/adreno/a6xx_hfi.{c,h}.
#include "hfi.h"

static const uint32_t bw[BW_WORDS] = {
    [1]=1, [2]=3, [3]=3, [4]=5, [5]=7,
    [6]=0x50034, [7]=0x5007c, [8]=0x5004c,
    [12]=0x40000000, [14]=0x40000000,
    [18]=0x60000001, [19]=0x20000001, [20]=0x60000001,
    [24]=0x50000, [25]=0x5005c, [26]=0x5000c,
    [32]=0x40000000, [33]=0x40000000, [34]=0x40000000
};

static uint32_t word(const struct ring *q,unsigned i)
{
    return q->data[(q->read+i)%WORDS];
}

static int validate(const struct ring *q,unsigned stage)
{
    static const unsigned ids[]={0,1,4,3,5};
    static const unsigned lengths[]={5,2,PERF_WORDS,BW_WORDS,1};
    uint32_t h=word(q,0);
    if (stage>=5 || (h&0xfffff)!=(ids[stage]|(lengths[stage]<<8))) return 0;
    switch (stage) {
    case 0:
        // Addresses are opaque. Reject empty and overflowing regions.
        return !word(q,1) && word(q,3) && word(q,2)<=UINT32_MAX-(word(q,3)-1)
            && word(q,4)<=1;
    case 1:
        return word(q,1)==0x100a0000;
    case 2:
        for (unsigned group=0;group<2;group++) {
            unsigned count=word(q,1+group), first=group?36:4;
            if (!count || count>(group?4u:16u)) return 0;
            for (unsigned i=1;i<count;i++)
                if (word(q,first+2*i)<=word(q,first+2*i-2)) return 0;
        }
        return 1;
    case 3:
        for (unsigned i=1;i<BW_WORDS;i++) if (word(q,i)!=bw[i]) return 0;
        return 1;
    default:
        return 1;
    }
}

enum result a630_step(struct startup *s,struct ring *in,struct ring *out)
{
    if (in->read>=WORDS || in->write>=WORDS || out->read>=WORDS ||
        out->write>=WORDS) return BAD_INDEX;
    unsigned available=(in->write+WORDS-in->read)%WORDS;
    if (!available) return WAIT;
    uint32_t h=word(in,0);
    unsigned n=(h>>8)&255;
    if (!n) return BAD_LENGTH;
    if (available<n) return WAIT;
    int ok=validate(in,s->stage);
    unsigned size=(ok && s->stage==1)?4:3;
    if ((out->read+WORDS-1-out->write)%WORDS<size) return NO_SPACE;
    if (ok) {
        if (s->stage==0) {
            s->debug_addr=word(in,2);
            s->debug_size=word(in,3);
            s->boot=word(in,4);
        } else if (s->stage==2) {
            for (unsigned i=1;i<PERF_WORDS;i++) s->perf[i-1]=word(in,i);
        }
        s->stage++;
    }
    // Acknowledge protocol receipt only. No power or memory operations.
    uint32_t reply[4]={(h&0xfff00000)|(2u<<16)|(size<<8)|126u,h,!ok,0x100a0000};
    for (unsigned i=0;i<size;i++) out->data[(out->write+i)%WORDS]=reply[i];
    out->write=(out->write+size)%WORDS;
    in->read=(in->read+n)%WORDS;
    return ok?ACCEPT:REJECT;
}
