// SPDX-License-Identifier: GPL-3.0-only
#include <stdlib.h>
#include <assert.h>
#include "../init/drm.c"

static const char *scenario;
#define IS(name) (!strcmp(scenario, name))

static int fake(int fd, unsigned long op, void *arg)
{
    assert(fd == 42);
    struct drm_mode_modeinfo mode = {
        .hdisplay = 1080, .vdisplay = 2340, .vrefresh = 60,
        .clock = 1283 * 2357 * 60 / 1000
    };
    switch (op) {
    case DRM_IOCTL_MODE_GETRESOURCES: {
        struct drm_mode_card_res *r = arg;
        assert(r->count_connectors >= 2);
        uint32_t *ids = (void *)(uintptr_t)r->connector_id_ptr;
        ids[0] = 4;
        ids[1] = 6;
        r->count_connectors = IS("too_many") ? 100 : 2;
        break;
    }
    case DRM_IOCTL_MODE_GETCONNECTOR: {
        struct drm_mode_get_connector *c = arg;
        assert(c->count_modes > 0);
        if (c->connector_id == 4) {
            c->connector_type = DRM_MODE_CONNECTOR_HDMIA;
            break;
        }
        assert(c->connector_id == 6);
        c->connector_type = DRM_MODE_CONNECTOR_DSI;
        c->connection = 1;
        c->encoder_id = IS("detached") ? 0 : 7;
        if (IS("overflow")) c->count_modes++;
        else {
            *(struct drm_mode_modeinfo *)(uintptr_t)c->modes_ptr = mode;
            c->count_modes = 1;
        }
        break;
    }
    case DRM_IOCTL_MODE_GETENCODER: {
        struct drm_mode_get_encoder *e = arg;
        assert(e->encoder_id == 7);
        e->crtc_id = 12;
        break;
    }
    case DRM_IOCTL_MODE_GETCRTC: {
        struct drm_mode_crtc *c = arg;
        assert(c->crtc_id == 12);
        c->mode_valid = 1;
        c->mode = mode;
        break;
    }
    case DRM_IOCTL_SET_CLIENT_CAP:
        assert(((struct drm_set_client_cap *)arg)->capability == DRM_CLIENT_CAP_ATOMIC);
        if (IS("legacy")) return -1;
        break;
    case DRM_IOCTL_MODE_OBJ_GETPROPERTIES: {
        struct drm_mode_obj_get_properties *p = arg;
        assert(p->obj_type == DRM_MODE_OBJECT_CRTC && p->obj_id == 12);
        p->count_props = 1;
        *(uint32_t *)(uintptr_t)p->props_ptr = 9;
        *(uint64_t *)(uintptr_t)p->prop_values_ptr = !IS("off");
        break;
    }
    case DRM_IOCTL_MODE_GETPROPERTY: {
        struct drm_mode_get_property *p = arg;
        assert(p->prop_id == 9);
        strcpy(p->name, IS("missing") ? "MODE_ID" : "ACTIVE");
        break;
    }
    default: abort();
    }
    return 0;
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    scenario = argv[1];
    assert(inspect(42, 2, fake) == !IS("too_many"));
    return 0;
}
