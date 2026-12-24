// SPDX-License-Identifier: GPL-2.0-only
#include "hfi.h"
#include <stdio.h>
#include <string.h>
#include "linux_fixture.h"

#define CHECK(x) do { if (!(x)) { printf("hfi-test fail line=%d\n",__LINE__); return 1; } } while (0)
static struct ring in,out;
static struct startup state;

static void put(const void *src,unsigned bytes,unsigned id,unsigned seq)
{
    uint32_t words[160];
    memcpy(words,src,bytes);
    words[0]=(seq<<20)|((bytes/4)<<8)|id;
    for (unsigned i=0;i<bytes/4;i++) {
        in.data[in.write]=words[i];
        in.write=(in.write+1)%WORDS;
    }
}

static int receive(unsigned seq,unsigned stage)
{
    unsigned start=out.write, h=in.data[in.read], len=stage==1?4:3;
    CHECK(a630_step(&state,&in,&out)==ACCEPT);
    CHECK(state.stage==stage+1 && in.read==in.write);
    CHECK(out.write==(start+len)%WORDS);
    CHECK(out.data[start]==((seq<<20)|(2u<<16)|(len<<8)|126));
    CHECK(out.data[(start+1)%WORDS]==h && !out.data[(start+2)%WORDS]);
    if (len==4) CHECK(out.data[(start+3)%WORDS]==0x100a0000);
    out.read=out.write;
    return 0;
}

int main(void)
{
    struct a6xx_hfi_msg_gmu_init_cmd init={.dbg_buffer_addr=4096,.dbg_buffer_size=4096};
    struct a6xx_hfi_msg_fw_version ver={.supported_version=(1u<<28)|(1u<<19)|(1u<<17)};
    struct a6xx_hfi_msg_perf_table_v1 perf={.num_gpu_levels=2,.num_gmu_levels=2,
        .gx_votes={{0,0},{1,100000}},.cx_votes={{0,0},{1,200000}}};
    struct a6xx_hfi_msg_bw_table bw={0};
    struct a6xx_hfi_msg_test test={0};
    _Static_assert(sizeof(bw)==640 && sizeof(perf)==172,"unexpected ABI");
    a6xx_build_bw_table(&bw);
    for (unsigned at=0;at<WORDS;at++) {
        state=(struct startup){0};
        in.read=in.write=at;
        out.read=out.write=WORDS-1-at;
        init.boot_state=at%2;
        unsigned seq=(4093+at)%4095;
#define SEND(obj,id,stage) do { put(&obj,sizeof(obj),HFI_H2F_MSG_##id,seq); \
        CHECK(!receive(seq,stage)); seq=(seq+1)%4095; } while (0)
        SEND(init,INIT,0);
        CHECK(state.boot==init.boot_state && state.debug_size==4096);
        SEND(ver,FW_VERSION,1);
        SEND(perf,PERF_TABLE,2);
        CHECK(state.perf[5]==100000 && state.perf[37]==200000);
        SEND(bw,BW_TABLE,3);
        SEND(test,TEST,4);
        CHECK(a630_step(&state,&in,&out)==WAIT);
    }
    in=(struct ring){0}; out=(struct ring){0}; state=(struct startup){0};
    put(&init,sizeof(init),0,1);
    in.write--;
    CHECK(a630_step(&state,&in,&out)==WAIT && !in.read && !out.write);
    in.write++;
    out.read=3;
    CHECK(a630_step(&state,&in,&out)==NO_SPACE && !in.read && !out.write);
    out.read=WORDS;
    CHECK(a630_step(&state,&in,&out)==BAD_INDEX && !in.read);
    out.read=0;
    in.data[0]=0;
    CHECK(a630_step(&state,&in,&out)==BAD_LENGTH && !state.stage);
    in.read=in.write;
    put(&test,sizeof(test),5,7);
    CHECK(a630_step(&state,&in,&out)==REJECT && !state.stage && out.data[2]);
    init.dbg_buffer_addr=UINT32_MAX;
    put(&init,sizeof(init),0,8);
    CHECK(a630_step(&state,&in,&out)==REJECT && !state.stage);
    state.stage=2;
    perf.num_gpu_levels=17;
    put(&perf,sizeof(perf),4,9);
    CHECK(a630_step(&state,&in,&out)==REJECT && state.stage==2);
    state.stage=3;
    for (unsigned i=1;i<BW_WORDS;i++) {
        put(&bw,sizeof(bw),3,10+i);
        in.data[(in.read+i)%WORDS]^=1;
        CHECK(a630_step(&state,&in,&out)==REJECT && state.stage==3);
        out.read=out.write;
    }
    puts("hfi-test pass cpu-only cold=512 warm=512 commands=5120 bw-rejected=159");
    return 0;
}
