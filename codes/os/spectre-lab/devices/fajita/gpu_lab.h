// SPDX-License-Identifier: GPL-3.0-only
#include <drm/msm_drm.h>
#include <inttypes.h>

static int gpu_param(int fd, uint32_t param, uint64_t *value)
{
    struct drm_msm_param p={.pipe=MSM_PIPE_3D0,.param=param};
    if (ioctl(fd,DRM_IOCTL_MSM_GET_PARAM,&p)) return errno;
    *value=p.value;
    return 0;
}

static void probe_gpu(int fd,const char *node)
{
    char name[32]={0};
    struct drm_version v={.name=name,.name_len=sizeof(name)-1};
    if (fd<0 || ioctl(fd,DRM_IOCTL_VERSION,&v)) {
        printf("gpu-lab node=%s unavailable=%d\n",node,errno);
        return;
    }
    if (strcmp(name,"msm")) {
        printf("gpu-lab node=%s unexpected-driver=%s\n",node,name);
        return;
    }
    uint64_t id=0, chip=0;
    int a=gpu_param(fd,MSM_PARAM_GPU_ID,&id);
    int b=gpu_param(fd,MSM_PARAM_CHIP_ID,&chip);
    printf("gpu-lab node=%s driver=msm gpu-errno=%d chip-errno=%d gpu=%" PRIu64 " chip=%" PRIx64 "\n",
           node,a,b,id,chip);
}
