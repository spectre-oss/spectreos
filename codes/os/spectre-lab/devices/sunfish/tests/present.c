#define main lab_main
#include "../init/present.c"
#undef main
#include <assert.h>
static void send_event(int type,int code,int value)
{
    event((struct input_event){.type=type,.code=code,.value=value});
}
static int power_ok(int blank) { assert(blank==!off); return 0; }
static int power_fail(int blank) { (void)blank; return -1; }
int main(void)
{
    pitch=4352;
    assert(valid(pitch,pitch*H));
    assert(!valid(ROW-4,pitch*H) && !valid(pitch,pitch*H-1));
    pixels=malloc(pitch*H);
    memset(pixels,0xaa,pitch*H);
    clear_frame();
    assert(list_mode && tile(50,322)==0 && tile(850,322)==0);
    assert(tile(100,492)==-1 && tile(100,516)==1);
    for (int i=0;i<TEST_COUNT;i++) {
        int top=318+i*180;
        assert(tile(900,top)==i && tile(900,top+161)==i);
        assert(tile(900,top+162)==-1);
    }
    assert(tile(900,H-90)==TORCH && tile(900,H-1)==-1);
    x=anchor_x=958; y=anchor_y=72;
    dragged=1;
    assert(!release() && list_mode);
    dragged=0;
    assert(release() && !list_mode && scroll==0);
    scroll=240;
    assert(release() && list_mode && scroll==0);
    assert(release() && !list_mode && scroll==240);
    scroll=0;
    assert(tile(50,322)==0 && tile(565,322)==1 && tile(540,322)==-1);
    assert(tile(55,317)==-1 && tile(55,318)==0);
    scroll=LIMIT;
    assert(tile(600,H-130)==-1 && tile(100,H-130)==TORCH);
    viewport();
    scroll=0;
    page=0;
    x=anchor_x=100; y=anchor_y=700;
    assert(!release() && !tracing);
    x=anchor_x=540; y=anchor_y=1800;
    assert(release() && tracing && base[40][40]==0xff94a9c2);
    x=anchor_x=900; y=anchor_y=90;
    assert(!release() && tracing && page==0);
    assert(power_select() && page==-1 && !tracing);
    page=0;
    assert(power_select() && tracing);
    x=0;
    ax.maximum=1079; ay.maximum=2339;
    send_event(EV_ABS,ABS_MT_TRACKING_ID,1);
    send_event(EV_ABS,ABS_MT_POSITION_Y,0);
    send_event(EV_SYN,SYN_REPORT,0);
    assert(starts==1 && *(uint32_t *)(pixels+0*pitch)==0xff6ce9c4);
    send_event(EV_ABS,ABS_MT_POSITION_X,1080);
    send_event(EV_ABS,ABS_MT_POSITION_Y,2340);
    send_event(EV_SYN,SYN_REPORT,0);
    assert(moves==1 && x==W-1 && y==H-1);
    assert(base[H/2][W/2]!=0xff6ce9c4);
    send_event(EV_ABS,ABS_MT_TRACKING_ID,-1);
    assert(ends==1 && !down && tracing && base[H-1][W-1]==0xff6ce9c4);
    send_event(EV_ABS,ABS_MT_SLOT,1);
    send_event(EV_ABS,ABS_MT_TRACKING_ID,2);
    send_event(EV_SYN,SYN_REPORT,0);
    assert(starts==1);
    for (int j=0;j<H;j++) for (unsigned i=ROW;i<pitch;i++) assert(pixels[j*pitch+i]==0xaa);
    struct input_event key={.type=EV_KEY,.code=KEY_POWER,.value=1};
    assert(power_event(key,0)==NONE);
    assert(power_event(key,100)==NONE);
    key.value=2;
    assert(power_event(key,200)==NONE);
    key.value=0;
    assert(power_event(key,499)==BLANK);
    key.value=1;
    assert(power_event(key,500)==NONE);
    key.value=0;
    assert(power_event(key,1000)==SELECT);
    assert(power_select() && page==-1);
    key.value=1;
    assert(power_event(key,1100)==NONE);
    assert(hold_action(2599)==NONE && hold_action(2600)==MENU);
    assert(power_dispatch(MENU) && menu==0);
    assert(menu_hit(540,810)==0 && menu_hit(540,1002)==-1 && menu_hit(540,1512)==3);
    assert(power_select() && menu==-1);
    toggle(power_ok);
    assert(off && !down && !drawn);
    assert(hold_action(1300)==NONE);
    key.value=0;
    assert(power_event(key,1400)==NONE);
    key.code=KEY_VOLUMEDOWN;
    key.value=1;
    assert(power_event(key,1500)==NONE);
    key.code=KEY_POWER;
    assert(power_event(key,1600)==WAKE);
    key.value=0;
    assert(power_event(key,1700)==NONE);
    toggle(power_fail);
    assert(off && failures==1);
    toggle(power_ok);
    assert(!off && toggles==2);
    puts("power toggle, repeat, release, unrelated key and failure checks passed");
    slot=0; page=-1;
    send_event(EV_ABS,ABS_MT_TRACKING_ID,3);
    send_event(EV_ABS,ABS_MT_POSITION_X,220);
    send_event(EV_ABS,ABS_MT_POSITION_Y,1820);
    send_event(EV_SYN,SYN_REPORT,0);
    send_event(EV_ABS,ABS_MT_POSITION_Y,420);
    send_event(EV_SYN,SYN_REPORT,0);
    send_event(EV_ABS,ABS_MT_TRACKING_ID,-1);
    assert(page==-1 && scroll==LIMIT);
    page=2; dragged=0; y=1100;
    for (int i=0;i<5;i++) { assert(release()); assert(sample==i); }
    assert(release() && page==-1 && sample==-1 && scroll==LIMIT);
    page=3; x=100; y=150;
    assert(release() && page==-1 && scroll==LIMIT);
    puts("grid gaps, lower boundary, scroll, samples and return checks passed");
    struct input_event up={.type=EV_KEY,.code=KEY_VOLUMEUP,.value=1};
    struct input_event next={.type=EV_KEY,.code=KEY_VOLUMEDOWN,.value=1};
    assert(!navigate(up,KEY_VOLUMEUP,1));
    assert(!navigate(up,KEY_VOLUMEDOWN,0));
    assert(navigate(next,KEY_VOLUMEDOWN,0) && selected==0 && scroll==0);
    viewport();
    assert(base[320][200]==0xff6ce9c4);
    assert(navigate(up,KEY_VOLUMEUP,0) && selected==TORCH && scroll==LIMIT);
    viewport();
    assert(base[320][200]!=0xff6ce9c4);
    for (int i=0;i<TEST_COUNT;i++) {
        assert(navigate(next,KEY_VOLUMEDOWN,0) && selected==i);
        int top=318+528*(i/2)-scroll;
        assert(top>=HEADER && top+492<=H);
    }
    list_mode=1; scroll=0;
    assert(navigate(next,KEY_VOLUMEDOWN,0) && selected==0);
    viewport();
    assert(base[320][900]==0xff6ce9c4);
    up.value=2;
    assert(!navigate(up,KEY_VOLUMEUP,0));
    up.value=0;
    assert(!navigate(up,KEY_VOLUMEUP,0));
    page=1;
    assert(!navigate(next,KEY_VOLUMEDOWN,0));
    puts("Volume navigation, wrap, highlight and auto-scroll passed");
    assert(torch_button(540,1170) && !torch_button(540,1260));
    free(pixels);
    puts("geometry, padding, contact, drag, lift and slot checks passed");
}
