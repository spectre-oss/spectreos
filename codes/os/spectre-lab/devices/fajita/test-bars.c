// SPDX-License-Identifier: GPL-2.0-only
#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include "bars.h"
static void check(unsigned w, unsigned h)
{
    unsigned stride = (w*5/4+63)&~63u;
    size_t len = (size_t)stride*h;
    uint8_t *p = calloc(1,len);
    assert(p && !bars(p,len,w,h,stride));
    for (unsigned y=0;y<h;y++)
        for (unsigned x=0;x<w;x++) {
            unsigned mask = (y&1) ? (x&1 ? 1:2) : (x&1 ? 2:4);
            p[y*stride+x/4*5+x%4] = ((7-x*8/w)&mask) ? 255:0;
        }
    assert(bars(p,len,w,h,stride));
    assert(eight_colours(p,len,w,h,stride)==1);
    assert(mosaic(p,len,w,h,stride)==1);
    assert(!mosaic(p,len-1,w,h,stride));
    assert(!eight_colours(p,len-1,w,h,stride));
    assert(!eight_colours(p,len,w,h,w));
    for (unsigned y=0;y<h;y++) {
        uint8_t *row=p+y*stride;
        for (unsigned x=0;x<w/2;x+=4) {
            uint8_t tmp[5]; unsigned a=x/4*5, b=a+w/8*5;
            memcpy(tmp,row+a,5); memcpy(row+a,row+b,5); memcpy(row+b,tmp,5);
        }
    }
    assert(!bars(p,len,w,h,stride) && eight_colours(p,len,w,h,stride)==1);
    assert(!bars(p,len-1,w,h,stride));
    assert(!bars(p,len,w,h,w));
    memset(p,0,len/2);
    assert(!eight_colours(p,len,w,h,stride));
    assert(mosaic(p,len,w,h,stride)<=0);
    assert(!bars(p,len,w,h,stride));
    for (unsigned y=0;y<h;y++)
        for (unsigned x=0;x<w;x++) {
            unsigned mask = (y&2) ? (x&2 ? 1:2) : (x&2 ? 2:4);
            p[y*stride+x/4*5+x%4] = ((7-x*8/w)&mask) ? 255:0;
        }
    assert(!eight_colours(p,len,w,h,stride));
    assert(mosaic(p,len,w,h,stride)==1);
    if (w==2592) {
        assert(!native_window(p,len,w,h,stride));
        for (unsigned y=0;y<h;y++)
            for (unsigned x=0;x<w;x++) {
                unsigned mask=(y&1)? (x&1?1:2):(x&1?2:4);
                p[y*stride+x/4*5+x%4]=((7-x/648)&mask)?255:0;
            }
        assert(native_window(p,len,w,h,stride));
        assert(!eight_colours(p,len,w,h,stride));
        memset(p,0,len/2);
        assert(!native_window(p,len,w,h,stride));
    }
    free(p);
}
int main(void) { check(2592,1940); check(4656,3496); check(4656,3456); }
