// SPDX-License-Identifier: GPL-3.0-only
// OnePlus 6T. Keep the existing DSI mode and restore the original CRTC.
#include <drm/drm.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <unistd.h>

enum { W=1080, H=2340, ROW=W*4 };
static int card;
static uint32_t connector;
static struct drm_mode_crtc original;

static int find_panel(void)
{
    uint32_t ids[16];
    struct drm_mode_card_res res={.count_connectors=16,.connector_id_ptr=(uintptr_t)ids};
    if (ioctl(card,DRM_IOCTL_MODE_GETRESOURCES,&res) || res.count_connectors>16) return -1;
    for (unsigned i=0;i<res.count_connectors;i++) {
        struct drm_mode_modeinfo mode;
        struct drm_mode_get_connector c={.connector_id=ids[i],.count_modes=1,.modes_ptr=(uintptr_t)&mode};
        if (ioctl(card,DRM_IOCTL_MODE_GETCONNECTOR,&c) || c.connection!=1 ||
            c.connector_type!=DRM_MODE_CONNECTOR_DSI || !c.encoder_id) continue;
        struct drm_mode_get_encoder e={.encoder_id=c.encoder_id};
        if (ioctl(card,DRM_IOCTL_MODE_GETENCODER,&e)) return -1;
        original.crtc_id=e.crtc_id;
        if (ioctl(card,DRM_IOCTL_MODE_GETCRTC,&original) || !original.mode_valid ||
            !original.fb_id || original.mode.hdisplay!=W || original.mode.vdisplay!=H)
            return -1;
        connector=ids[i];
        original.set_connectors_ptr=(uintptr_t)&connector;
        original.count_connectors=1;
        return 0;
    }
    return -1;
}

#ifdef INPUT_LAB
static uint8_t *mapping[2];
static unsigned strides[2];
#endif

#ifdef PRIME_LAB
#include "prime_lab.h"
#else
static int load_frame(const char *path, uint32_t *id)
{
    struct drm_mode_create_dumb b={.width=W,.height=H,.bpp=32};
    if (ioctl(card,DRM_IOCTL_MODE_CREATE_DUMB,&b) || b.pitch<ROW || b.pitch>16384 ||
        b.pitch%4 || b.size<(uint64_t)b.pitch*H || b.size>64*1024*1024) return -1;
    struct drm_mode_map_dumb m={.handle=b.handle};
    if (ioctl(card,DRM_IOCTL_MODE_MAP_DUMB,&m)) return -1;
    uint8_t *base=mmap(NULL,b.size,PROT_READ|PROT_WRITE,MAP_SHARED,card,m.offset);
    if (base==MAP_FAILED) return -1;
    FILE *f=fopen(path,"rb");
    int ok=f!=NULL;
    for (int y=0;ok && y<H;y++) ok=fread(base+y*b.pitch,1,ROW,f)==ROW;
    if (f) {
        ok=ok && fgetc(f)==EOF && !ferror(f);
        fclose(f);
    }
#ifdef INPUT_LAB
    int index=path[1]=='B';
    mapping[index]=base;
    strides[index]=b.pitch;
#else
    munmap(base,b.size);
#endif
    if (!ok) return -1;
    struct drm_mode_fb_cmd fb={.width=W,.height=H,.bpp=32,.depth=24,.pitch=b.pitch,.handle=b.handle};
    if (ioctl(card,DRM_IOCTL_MODE_ADDFB,&fb)) return -1;
    *id=fb.fb_id;
    return 0;
}

#endif
static int commit(struct drm_mode_crtc target)
{
    struct drm_mode_crtc actual={.crtc_id=target.crtc_id};
    if (ioctl(card,DRM_IOCTL_MODE_SETCRTC,&target) ||
        ioctl(card,DRM_IOCTL_MODE_GETCRTC,&actual)) return -1;
    return actual.mode_valid && actual.fb_id==target.fb_id &&
        actual.x==target.x && actual.y==target.y &&
        !memcmp(&actual.mode,&target.mode,sizeof(actual.mode)) ? 0 : -1;
}

#ifdef INPUT_LAB
#include "input_lab.h"
#elif defined(SCREEN_LAB)
#include "screen_lab.h"
#elif defined(POWER_LAB)
#include "power_lab.h"
#else
static int display(const uint32_t frames[2])
{
    struct drm_mode_crtc target=original;
    target.x=target.y=0;
    int i;
    for (i=0;i<4;i++) {
        target.fb_id=frames[i%2];
        if (commit(target)) {
            printf("frame-error step=%d errno=%d\n",i,errno);
            break;
        }
        printf("frame=%c fb=%u checked=1\n",'A'+i%2,target.fb_id);
        sleep(5);
    }
    int restored=commit(original)==0;
    printf("restored=%d fb=%u\n",restored,original.fb_id);
    return i==4 && restored ? 0 : 1;
}

#endif

#ifdef GPU_LAB
#include "gpu_lab.h"
#endif

int main(void)
{
    uint32_t frames[2];
    setvbuf(stdout,NULL,_IONBF,0);
    card=open("/dev/dri/card0",O_RDWR|O_CLOEXEC);
    if (card<0 || find_panel() || load_frame("/A.raw",&frames[0]) ||
        load_frame("/B.raw",&frames[1])) {
        printf("setup-failed errno=%d\n",errno);
        return 1;
    }
#ifdef GPU_LAB
    probe_gpu(card,"card0");
    int render=open("/dev/dri/renderD128",O_RDONLY|O_CLOEXEC);
    probe_gpu(render,"renderD128");
    if (render>=0) close(render);
#endif
    int rc=display(frames);
    close(card);
    return rc;
}
