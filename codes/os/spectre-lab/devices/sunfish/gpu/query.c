// SPDX-License-Identifier: GPL-3.0-only
// Diagnostic only. Opening a render node can trigger driver initialization.
#define _GNU_SOURCE
#include <drm/msm_drm.h>
#include <errno.h>
#include <fcntl.h>
#include <glob.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

static int event(const char *step, int error)
{
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now)) {
        perror("clock_gettime");
        return 1;
    }
    printf("t=%lld.%09ld step=%s errno=%d\n",
           (long long)now.tv_sec, now.tv_nsec, step, error);
    return error != 0;
}

static int identify(int fd, int (*call)(int, unsigned long, void *))
{
    char name[32] = {0};
    struct drm_version version = {.name = name, .name_len = sizeof(name)-1};
    if (call(fd, DRM_IOCTL_VERSION, &version) < 0)
        return event("DRM_VERSION", errno);
    if (event("DRM_VERSION", 0))
        return 1;
    printf("driver=%s version=%d.%d.%d\n", name, version.version_major,
           version.version_minor, version.version_patchlevel);
    if (version.name_len != 3 || memcmp(name, "msm", 3)) {
        puts("result=unexpected_driver");
        return 1;
    }
    static const struct {
        unsigned int param, expected;
        const char *label;
    } checks[] = {
        {MSM_PARAM_GPU_ID, 618, "MSM_PARAM_GPU_ID"},
        {MSM_PARAM_CHIP_ID, 0x06010800, "MSM_PARAM_CHIP_ID"},
    };
    for (size_t i = 0; i < sizeof(checks)/sizeof(checks[0]); ++i) {
        struct drm_msm_param p = {.pipe = MSM_PIPE_3D0, .param = checks[i].param};
        if (call(fd, DRM_IOCTL_MSM_GET_PARAM, &p) < 0)
            return event(checks[i].label, errno);
        if (event(checks[i].label, 0))
            return 1;
        printf("value=%#llx\n", (unsigned long long)p.value);
        if (p.value != checks[i].expected) {
            puts("result=unexpected_device");
            return 1;
        }
    }
    puts("result=identity_only");
    return 0;
}

static int request(int fd, unsigned long op, void *arg)
{
    return ioctl(fd, op, arg);
}

#ifdef LAB_GLES
int render_frames(int fd);
#endif

static int probe(const char *pattern, int (*open_node)(const char *, int, ...))
{
    glob_t nodes = {0};
    setbuf(stdout, NULL);
    int rc = glob(pattern, GLOB_ERR, NULL, &nodes);
    if (rc || nodes.gl_pathc != 1) {
        printf("result=discovery_failed glob=%d count=%zu\n", rc, nodes.gl_pathc);
        globfree(&nodes);
        return 1;
    }
    printf("node=%s\n", nodes.gl_pathv[0]);
    int fd = open_node(nodes.gl_pathv[0], O_RDWR | O_CLOEXEC | O_NOFOLLOW);
    int failed = event("open", fd < 0 ? errno : 0);
    globfree(&nodes);
    if (fd < 0)
        return 1;
    failed = failed || identify(fd, request);
#ifdef LAB_GLES
    if (!failed)
        failed = render_frames(fd);
#endif
    close(fd);
    return failed;
}

int main(void)
{
    return probe("/dev/dri/renderD[0-9]*", open);
}
