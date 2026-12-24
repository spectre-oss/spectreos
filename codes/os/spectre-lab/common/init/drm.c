// SPDX-License-Identifier: GPL-3.0-only
#include <drm/drm.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
typedef int (*query_fn)(int, unsigned long, void *);

static int query(int fd, unsigned long op, void *arg)
{
    int rc;
    do rc = ioctl(fd, op, arg); while (rc < 0 && errno == EINTR);
    return rc;
}

// GETCRTC.mode_valid only proves that a mode is configured. The CRTC can
// retain that mode while powered down. Query the atomic ACTIVE property too.
static int active(int fd, uint32_t crtc, query_fn get)
{
    struct drm_set_client_cap cap = { .capability = DRM_CLIENT_CAP_ATOMIC, .value = 1 };
    if (get(fd, DRM_IOCTL_SET_CLIENT_CAP, &cap)) return -1;
    uint32_t ids[64];
    uint64_t values[64];
    struct drm_mode_obj_get_properties props = {
        .obj_id = crtc, .obj_type = DRM_MODE_OBJECT_CRTC,
        .props_ptr = (uintptr_t)ids, .prop_values_ptr = (uintptr_t)values,
        .count_props = COUNT(ids)
    };
    if (get(fd, DRM_IOCTL_MODE_OBJ_GETPROPERTIES, &props) ||
        props.count_props > COUNT(ids)) return -1;
    for (unsigned i = 0; i < props.count_props; i++) {
        struct drm_mode_get_property p = { .prop_id = ids[i] };
        if (!get(fd, DRM_IOCTL_MODE_GETPROPERTY, &p) &&
            !strncmp(p.name, "ACTIVE", sizeof p.name))
            return values[i] <= 1 ? (int)values[i] : -1;
    }
    return -1;
}

static void mode(const char *key, const struct drm_mode_modeinfo *m)
{
    printf("%s=%ux%u,%uHz,%ukHz\n", key, m->hdisplay, m->vdisplay, m->vrefresh, m->clock);
}

static int inspect(int fd, unsigned card, query_fn get)
{
    uint32_t ids[32];
    struct drm_mode_card_res res = {
        .connector_id_ptr = (uintptr_t)ids, .count_connectors = COUNT(ids)
    };
    if (get(fd, DRM_IOCTL_MODE_GETRESOURCES, &res)) {
        printf("drm_card_error=%u,%d\n", card, errno);
        return 0;
    }
    if (res.count_connectors > COUNT(ids)) {
        puts("drm_connectors=overflow");
        return 0;
    }
    for (unsigned i = 0; i < res.count_connectors; i++) {
        // Nonzero capacity avoids requesting a forced probe.
        struct drm_mode_modeinfo modes[32];
        struct drm_mode_get_connector c = {
            .connector_id = ids[i], .count_modes = COUNT(modes), .modes_ptr = (uintptr_t)modes
        };
        if (get(fd, DRM_IOCTL_MODE_GETCONNECTOR, &c)) {
            printf("drm_connector_error=%u,%d\n", ids[i], errno);
            continue;
        }
        if (c.connector_type != DRM_MODE_CONNECTOR_DSI) continue;
        printf("drm_dsi=%u,%u,%u\ndrm_mode_count=%u\n", card, ids[i], c.connection, c.count_modes);
        if (c.count_modes > COUNT(modes)) puts("drm_modes=overflow");
        else for (unsigned j = 0; j < c.count_modes; j++) mode("drm_available", &modes[j]);
        struct drm_mode_get_encoder enc = { .encoder_id = c.encoder_id };
        printf("drm_encoder=%u\n", c.encoder_id);
        if (!c.encoder_id) return 1;
        if (get(fd, DRM_IOCTL_MODE_GETENCODER, &enc)) {
            printf("drm_encoder_error=%d\n", errno);
            return 1;
        }
        printf("drm_crtc=%u\n", enc.crtc_id);
        if (!enc.crtc_id) return 1;
        struct drm_mode_crtc crtc = { .crtc_id = enc.crtc_id };
        if (get(fd, DRM_IOCTL_MODE_GETCRTC, &crtc))
            printf("drm_crtc_error=%d\n", errno);
        else if (crtc.mode_valid) mode("drm_configured", &crtc.mode);
        else puts("drm_configured=none");
        printf("drm_active=%d\n", active(fd, enc.crtc_id, get));
        return 1;
    }
    return 0;
}

int drm_inventory(void)
{
    for (unsigned card = 0; card < 8; card++) {
        char path[32];
        snprintf(path, sizeof path, "/dev/dri/card%u", card);
        int fd = open(path, O_RDONLY | O_CLOEXEC);
        if (fd < 0) {
            if (errno != ENOENT) printf("drm_open_error=%u,%d\n", card, errno);
            continue;
        }
        int found = inspect(fd, card, query);
        close(fd);
        if (found) return 0;
    }
    puts("drm_dsi=unobserved");
    return 0;
}
