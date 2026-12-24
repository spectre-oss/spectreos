// SPDX-License-Identifier: GPL-3.0-only
#define main probe_main
#include "../query.c"
#undef main
#include <assert.h>

static int calls, fault, mismatch;

static int fixture(int fd, unsigned long op, void *arg)
{
    assert(fd == 42);
    ++calls;
    if (op == DRM_IOCTL_VERSION) {
        struct drm_version *v = arg;
        assert(calls == 1 && v->name_len >= 3);
        memcpy(v->name, mismatch == 1 ? "kms" : "msm", 3);
        v->name_len = 3;
    } else {
        struct drm_msm_param *p = arg;
        assert(op == DRM_IOCTL_MSM_GET_PARAM && p->pipe == MSM_PIPE_3D0);
        assert(!p->pad && !p->len && !p->value);
        assert(p->param == (calls == 2 ? MSM_PARAM_GPU_ID : MSM_PARAM_CHIP_ID));
        p->value = calls == mismatch ? 0 : calls == 2 ? 618 : 0x06010800;
    }
    if (fault == calls) {
        errno = calls == 1 ? ENOTTY : ENXIO;
        return -1;
    }
    return 0;
}

static int denied(const char *path, int flags, ...)
{
    assert(!strcmp(path, "/dev/null") && (flags & O_NOFOLLOW));
    errno = EACCES;
    return -1;
}

int main(void)
{
    assert(probe("/dev/null/nonexistent", denied) == 1);
    assert(probe("/dev/null", denied) == 1);
    assert(!identify(42, fixture) && calls == 3);
    for (int i = 1; i <= 3; ++i) {
        calls = 0;
        fault = i;
        assert(identify(42, fixture) && calls == i);
        fault = calls = 0;
        mismatch = i;
        assert(identify(42, fixture) && calls == i);
        mismatch = 0;
    }
}
