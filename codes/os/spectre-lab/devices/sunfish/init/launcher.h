// SPDX-License-Identifier: GPL-3.0-only
// Pixel coordinates for the 3x layout in ui/src/launcher.rs.
enum { TORCH=10, TEST_COUNT=11, GRID_H=1178*3, HEADER=96*3, LIMIT=GRID_H-H };
static uint32_t grid[GRID_H][W], list[GRID_H][W];
static int list_mode=1, other_scroll;

static int layout_button(int px, int py)
{
    return px>=894 && px<1038 && py>=12 && py<156;
}
static int page=-1, scroll, sample=-1;
static int anchor_x, anchor_y, anchor_scroll, dragged;

static int selected=-1;
static unsigned volume_up, volume_down;

static void reveal_selection(void)
{
    if (list_mode || selected<0) return;
    int top=318+528*(selected/2);
    if (top-scroll<HEADER+30) scroll=top-HEADER-30;
    if (top+492-scroll>H-225) {
        scroll=top+492-H+225;
        if (scroll>LIMIT) scroll=LIMIT;
    }
}

static int navigate(struct input_event e, int code, int blank)
{
    if (blank || page>=0 || e.type!=EV_KEY || e.code!=code || e.value!=1) return 0;
    if (code==KEY_VOLUMEUP) {
        volume_up++;
        selected=selected<=0?TEST_COUNT-1:selected-1;
    } else if (code==KEY_VOLUMEDOWN) {
        volume_down++;
        selected=(selected+1)%TEST_COUNT;
    } else return 0;
    reveal_selection();
    return 1;
}

// Draw on the viewport copy so moving focus restores the original artwork.
static void highlight(void)
{
    if (selected<0) return;
    int left=48+(list_mode?0:510*(selected%2));
    int top=318+(list_mode?180*selected:528*(selected/2))-scroll;
    int w=list_mode?984:474, h=list_mode?162:492, r=list_mode?39:60;
    for (int j=0;j<h;j++) {
        if (top+j<HEADER || top+j>=H) continue;
        int dy=j<r?r-j:j>=h-r?j-h+r+1:0;
        for (int i=0;i<w;i++) {
            int dx=i<r?r-i:i>=w-r?i-w+r+1:0;
            int d=dx*dx+dy*dy;
            if (d>r*r) continue;
            uint32_t *c=&base[top+j][left+i];
            if (d>=(r-6)*(r-6)) *c=0xff6ce9c4;
            else if (*c==0xff18202c) *c=0xff183c3c;
        }
    }
}

static void viewport(void)
{
    uint32_t (*surface)[W]=list_mode?list:grid;
    memcpy(base,surface,HEADER*ROW);
    memcpy(base[HEADER],surface[HEADER+scroll],(H-HEADER)*ROW);
    highlight();
    // All eleven compact rows fit. Only the grid needs a fade and scrollbar.
    if (list_mode) return;
    int fade=LIMIT-scroll;
    if (fade>225) fade=225;
    for (int j=H-fade;j<H;j++) {
        unsigned a=(unsigned)(H-j)*255/fade;
        for (int i=0;i<W;i++) {
            uint32_t c=base[j][i],bg=0xff0b1017;
            unsigned rb=(((c&0xff00ff)*a+(bg&0xff00ff)*(256-a))>>8)&0xff00ff;
            unsigned g=(((c&0xff00)*a+(bg&0xff00)*(256-a))>>8)&0xff00;
            base[j][i]=0xff000000|rb|g;
        }
    }
    int top=HEADER+scroll*(H-HEADER-180)/LIMIT;
    for (int j=top;j<top+180;j++)
        for (int i=W-16;i<W-10;i++) base[j][i]=0xff577081;
}

static int tile(int px,int py)
{
    if (py<HEADER || px<48) return -1;
    int a=px-48,b=py+scroll-318;
    if (list_mode) {
        if (b<0 || a>=984 || b%180>=162 || b/180>=TEST_COUNT) return -1;
        return b/180;
    }
    if (b<0 || a%510>=474 || b%528>=492 || a/510>=2 || 2*(b/528)+a/510>=TEST_COUNT) return -1;
    return 2*(b/528)+a/510;
}

static int tracing;

static void start_trace(void)
{
    tracing=1;
    for (int j=0;j<H;j++)
        for (int i=0;i<W;i++) base[j][i]=0xff0b1017;
    // Inset the guides from the rounded corners. The full surface accepts input.
    for (int n=0;n<=54;n++) {
        int py=40+n*(H-81)/54;
        int px=40+n*(W-81)/54;
        int centers[]={40,W-41,px,W-1-px};
        for (int k=0;k<4;k++) {
            for (int j=-8;j<=8;j++) for (int i=-8;i<=8;i++)
                if (i*i+j*j<=64) base[py+j][centers[k]+i]=0xff94a9c2;
        }
    }
    for (int n=1;n<24;n++) {
        int px=40+n*(W-81)/24;
        for (int j=-8;j<=8;j++) for (int i=-8;i<=8;i++)
            if (i*i+j*j<=64) base[40+j][px+i]=base[H-41+j][px+i]=0xff94a9c2;
    }
}

static int start_button(int px,int py)
{
    return px>=60 && px<1020 && py>=1716 && py<1884;
}

static int open_test(int id)
{
    if (id<0 || id>=TEST_COUNT) return 0;
    char cmd[64];
    snprintf(cmd,sizeof cmd,"/bin/lab-view %d </tmp/report",id);
    FILE *f=popen(cmd,"r");
    if (!f) return 0;
    size_t n=fread(base,1,sizeof base,f);
    if (pclose(f) || n!=sizeof base) {
        viewport();
        return 0;
    }
    selected=id;
    page=id;
    return 1;
}

static int torch_button(int px,int py)
{
    return px>=60 && px<1020 && py>=1080 && py<1260;
}

static int release(void)
{
    if (dragged || tracing) return 0;
    if (page==0) {
        if (start_button(x,y) && start_button(anchor_x,anchor_y)) start_trace();
        else if (x>=768 && y<168 && anchor_x>=768 && anchor_y<168) {
            page=-1;
            viewport();
        } else return 0;
        clear_frame();
        return 1;
    }
    if (page<0 && layout_button(x,y) && layout_button(anchor_x,anchor_y)) {
        int previous=scroll;
        scroll=other_scroll;
        other_scroll=previous;
        list_mode=!list_mode;
        reveal_selection();
        viewport();
    } else if (page<0) {
        int id=tile(x,y);
        if (id!=tile(anchor_x,anchor_y) || !open_test(id)) return 0;
    } else if (page==TORCH && torch_button(x,y) && torch_button(anchor_x,anchor_y)) {
        torch_toggle();
    } else if (sample<0 && y<270 && x<540) {
        torch_finish(1);
        page=-1;
        viewport();
    } else if (page==2 || page==9) {
        static const uint32_t colors[]={0xffff0000,0xff00ff00,0xff0000ff,0xffffffff,0xff000000};
        static const uint32_t grays[]={0xff000000,0xff404040,0xff808080,0xffc0c0c0,0xffffffff};
        if (++sample==5) {
            sample=page=-1;
            viewport();
        } else {
            uint32_t c=page==2?colors[sample]:grays[sample];
            for (int j=0;j<H;j++) for(int i=0;i<W;i++) base[j][i]=c;
        }
    } else return 0;
    clear_frame();
    return 1;
}
