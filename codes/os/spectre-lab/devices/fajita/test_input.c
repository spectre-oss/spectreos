// SPDX-License-Identifier: GPL-3.0-only
#define INPUT_LAB
#define main lab_main
#include "display.c"
#undef main
#include <assert.h>

#define SEND(src,t,c,v) consume(src,(struct input_event){.type=t,.code=c,.value=v})
int main(void)
{
    static uint32_t pixels[2][H][W];
    for (int i=0;i<2;i++) {
        mapping[i]=(void*)pixels[i];
        strides[i]=ROW;
        axes[i].maximum=1000;
    }
    assert(scale(-1,0)==-1 && scale(1000,1)==H-1);
    SEND(TOUCH,EV_ABS,ABS_MT_TRACKING_ID,1);
    SEND(TOUCH,EV_ABS,ABS_MT_POSITION_X,500);
    SEND(TOUCH,EV_ABS,ABS_MT_POSITION_Y,500);
    SEND(TOUCH,EV_SYN,SYN_REPORT,0);
    assert(touches==1 && pixels[1][1169][539]);
    SEND(TOUCH,EV_ABS,ABS_MT_POSITION_X,0);
    SEND(TOUCH,EV_SYN,SYN_REPORT,0);
    SEND(TOUCH,EV_ABS,ABS_MT_TRACKING_ID,-1);
    SEND(TOUCH,EV_SYN,SYN_REPORT,0);
    assert(moves==1 && releases==1 && !pixels[0][1169][0]);
    SEND(VOLUME,EV_KEY,KEY_VOLUMEUP,2);
    SEND(POWER,EV_KEY,KEY_VOLUMEUP,1);
    assert(!presses);
    SEND(POWER,EV_KEY,KEY_POWER,1);
    SEND(POWER,EV_KEY,KEY_POWER,0);
    SEND(SLIDER,EV_ABS,ABS_SND_PROFILE,2);
    SEND(HALL,EV_SW,SW_LID,1);
    assert(presses==4 && ups==4 && profiles==4 && lids==2);
    assert(pixels[0][1918][660]==0x68f5bd && pixels[1][1988][431]==0x68f5bd);
    SEND(SLIDER,EV_ABS,ABS_SND_PROFILE,0);
    SEND(SLIDER,EV_ABS,ABS_SND_PROFILE,1);
    SEND(HALL,EV_SW,SW_LID,0);
    assert(profiles==7 && lids==3 && pixels[1][1918][660]==0x536076);
    SEND(TOUCH,EV_SYN,SYN_DROPPED,0);
    SEND(TOUCH,EV_ABS,ABS_MT_TRACKING_ID,2);
    SEND(TOUCH,EV_SYN,SYN_REPORT,0);
    assert(drops==1 && touches==1);
}
