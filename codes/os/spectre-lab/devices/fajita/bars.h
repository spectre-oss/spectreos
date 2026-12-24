// SPDX-License-Identifier: GPL-2.0-only
#include <stddef.h>
#include <stdint.h>

/* RAW10 packs four high bytes followed by a byte of low bits.
 * Check RGB at 64 interior Bayer quads per bar, ignoring edge padding. */
static int bars(const uint8_t *p, size_t len, unsigned w, unsigned h, unsigned stride)
{
    if (!p || w < 128 || w > 8192 || h < 64 || h > 8192 ||
        stride < (w+3)/4*5 || stride > len/h) return 0;
    for (unsigned b = 0; b < 8; b++) {
        unsigned expected = 7-b;
        for (unsigned i = 0; i < 64; i++) {
            size_t y = ((i/8*2+1)*h/16) & ~1u;
            size_t x = ((32*b+9+2*(i%8))*w/256) & ~3u;
            const uint8_t *q = p + y*stride + x/4*5;
            unsigned rgb[] = {q[0], q[1], q[stride], q[stride+1]};
            unsigned mask[] = {4,2,2,1};
            for (unsigned k = 0; k < 4; k++)
                if (expected & mask[k] ? rgb[k] < 192 : rgb[k] > 63)
                    return 0;
        }
    }
    return 1;
}

/* Test the eight distinct binary RGB combinations independent of colour
 * order. Each bar must have one stable 2x2 Bayer code at all sample sites.
 * The two green sites must match on the same diagonal across all bars. */
static int eight_colours(const uint8_t *p, size_t len, unsigned w, unsigned h, unsigned stride)
{
    if (!p || w < 128 || w > 8192 || h < 64 || h > 8192 ||
        stride < (w+3)/4*5 || stride > len/h) return 0;
    unsigned seen=0, diagonals=3;
    for (unsigned b=0;b<8;b++) {
        unsigned code=0;
        for (unsigned i=0;i<64;i++) {
            size_t y=((i/8*2+1)*h/16)&~1u;
            size_t x=((32*b+9+2*(i%8))*w/256)&~3u;
            const uint8_t *q=p+y*stride+x/4*5;
            unsigned quad=0;
            for (unsigned k=0;k<4;k++) {
                unsigned v=q[(k/2)*stride+k%2];
                if (v>63 && v<192) return 0;
                quad |= (v>=192)<<k;
            }
            if (i && code!=quad) return 0;
            code=quad;
        }
        if (seen & (1u<<code)) return 0;
        seen |= 1u<<code;
        if (((code>>1)^(code>>2))&1) diagonals &= ~1u;
        if ((code^(code>>3))&1) diagonals &= ~2u;
    }
    return diagonals;
}

/* Classify a repeated 4x4 mosaic without assuming the colour order.
 * Require three independent binary channels, all eight combinations
 * and a stable tile in every bar. */
static int mosaic(const uint8_t *p,size_t len,unsigned w,unsigned h,unsigned stride)
{
    if (!p || w<128 || w>8192 || h<64 || h>8192 ||
        stride<(w+3)/4*5 || stride>len/h) return 0;
    unsigned tile[8]={0}, channels[16]={0}, counts[256]={0};
    for (unsigned b=0;b<8;b++) {
        for (unsigned i=0;i<64;i++) {
            size_t y=((i/8*2+1)*h/16)&~3u;
            size_t x=((32*b+9+2*(i%8))*w/256)&~3u;
            const uint8_t *q=p+y*stride+x/4*5;
            unsigned code=0;
            for (unsigned k=0;k<16;k++) {
                unsigned v=q[(k/4)*stride+k%4];
                if (v>63 && v<192) return 0;
                code |= (v>=192)<<k;
            }
            if (i && code!=tile[b]) return 0;
            tile[b]=code;
        }
        for (unsigned k=0;k<16;k++)
            channels[k]|=((tile[b]>>k)&1)<<b;
    }
    unsigned distinct=0;
    for (unsigned b=0;b<8;b++) {
        unsigned i=0;
        while (i<b && tile[i]!=tile[b]) i++;
        distinct += i==b;
    }
    if (distinct!=8) return -(int)distinct;
    for (unsigned k=0;k<16;k++) counts[channels[k]]++;
    unsigned four=0,eight=0;
    for (unsigned i=0;i<256;i++) {
        if (counts[i] && __builtin_popcount(i)!=4) return -8;
        four += counts[i]==4;
        eight += counts[i]==8;
    }
    return four==2 && eight==1 ? 1 : -8;
}

/* Diagnostic for a 2592-wide window of a native 5184-wide generator.
 * Check every interior RAW10 group across 32 row pairs. Require exact
 * boundaries, four distinct tiles, a common green diagonal, and one
 * constant colour channel with the other two varying independently. */
static int native_window(const uint8_t *p,size_t len,unsigned w,unsigned h,unsigned stride)
{
    if (!p || w!=2592 || h!=1940 || stride<3240 || stride>len/h) return 0;
    unsigned tile[4]={0}, seen=0, diagonals=3, fixed=15;
    for (unsigned b=0;b<4;b++) {
        for (unsigned i=0;i<32;i++) {
            size_t y=((2*i+1)*h/64)&~1u;
            for (unsigned x=b*648+4;x<(b+1)*648-4;x+=4) {
                const uint8_t *q=p+y*stride+x/4*5;
                for (unsigned j=0;j<4;j+=2) {
                    unsigned code=0;
                    for (unsigned k=0;k<4;k++) {
                        unsigned v=q[(k/2)*stride+j+k%2];
                        if (v>63 && v<192) return 0;
                        code |= (v>=192)<<k;
                    }
                    if (!i && x==b*648+4 && !j) tile[b]=code;
                    if (code!=tile[b]) return 0;
                }
            }
        }
        if (seen & (1u<<tile[b])) return 0;
        seen |= 1u<<tile[b];
        fixed &= ~(tile[0]^tile[b]);
        if (((tile[b]>>1)^(tile[b]>>2))&1) diagonals &= ~1u;
        if ((tile[b]^(tile[b]>>3))&1) diagonals &= ~2u;
    }
    return diagonals && fixed && (seen & (1u | (1u<<15)));
}
