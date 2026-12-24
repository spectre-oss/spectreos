// SPDX-License-Identifier: GPL-3.0-only
// CPU-only control. Allocate via MSM on renderD128, import on card0.
#include <drm/msm_drm.h>
enum { PITCH=(ROW+127)&~127, BYTES=PITCH*H };

static void *map_object(int fd, uint32_t handle, int prot)
{
    struct drm_msm_gem_info info={.handle=handle,.info=MSM_INFO_GET_OFFSET};
    if (ioctl(fd,DRM_IOCTL_MSM_GEM_INFO,&info)) return MAP_FAILED;
    return mmap(NULL,BYTES,prot,MAP_SHARED,fd,info.value);
}

static int share_frame(int fd,FILE *src,uint32_t *id)
{
    struct drm_msm_gem_new bo={.size=BYTES,.flags=MSM_BO_WC};
    if (ioctl(fd,DRM_IOCTL_MSM_GEM_NEW,&bo)) return -1;
    uint8_t *dst=map_object(fd,bo.handle,PROT_WRITE|PROT_READ);
    if (dst==MAP_FAILED) return -1;
    int ok=1;
    for (int y=0;y<H && ok;y++) ok=fread(dst+y*PITCH,1,ROW,src)==ROW;
    munmap(dst,BYTES);
    if (!ok || fgetc(src)!=EOF || ferror(src) || fseek(src,0,SEEK_SET)) return -1;

    struct drm_prime_handle prime={.handle=bo.handle,.flags=DRM_CLOEXEC|DRM_RDWR};
    if (ioctl(fd,DRM_IOCTL_PRIME_HANDLE_TO_FD,&prime)) return -1;
    prime.handle=0;
    int rc=ioctl(card,DRM_IOCTL_PRIME_FD_TO_HANDLE,&prime);
    close(prime.fd);
    if (rc) return -1;
    uint8_t *readback=map_object(card,prime.handle,PROT_READ);
    if (readback==MAP_FAILED) return -1;
    uint8_t row[ROW];
    for (int y=0;y<H && ok;y++)
        ok=fread(row,1,ROW,src)==ROW && !memcmp(readback+y*PITCH,row,ROW);
    munmap(readback,BYTES);
    if (!ok) { errno=EIO; return -1; }
    struct drm_mode_fb_cmd fb={.width=W,.height=H,.bpp=32,.depth=24,
                               .pitch=PITCH,.handle=prime.handle};
    if (ioctl(card,DRM_IOCTL_MODE_ADDFB,&fb)) return -1;
    *id=fb.fb_id;
    return 0;
}

static int load_frame(const char *path,uint32_t *id)
{
    FILE *src=fopen(path,"rb");
    if (!src) return -1;
    int fd=open("/dev/dri/renderD128",O_RDWR|O_CLOEXEC);
    int rc=fd<0?-1:share_frame(fd,src,id);
    int saved=errno;
    if (fd>=0) close(fd);
    fclose(src);
    if (!rc) printf("prime-lab cpu=%c pixels=%d fb=%u\n",path[1],W*H,*id);
    errno=saved;
    return rc;
}
