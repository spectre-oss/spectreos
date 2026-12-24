// SPDX-License-Identifier: GPL-2.0-only
// Read only the media controller graph. No capture or subdevice opens.
#include <fcntl.h>
#include <linux/media.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

static struct media_v2_entity entities[128];
static struct media_v2_pad pads[512];
static struct media_v2_link links[1024];

static const char *owner(struct media_v2_topology *t, unsigned pad)
{
    for (unsigned i = 0; i < t->num_pads; i++)
        if (pads[i].id == pad)
            for (unsigned j = 0; j < t->num_entities; j++)
                if (entities[j].id == pads[i].entity_id)
                    return entities[j].name;
    return NULL;
}

int main(int argc, char **argv)
{
    if (argc != 2) return 1;
    setvbuf(stdout, NULL, _IOLBF, 0);
    int fd = open("/dev/media0", O_RDONLY | O_CLOEXEC);
    struct media_v2_topology t = {0};
    if (fd < 0 || ioctl(fd, MEDIA_IOC_G_TOPOLOGY, &t) ||
        t.num_entities > 128 || t.num_pads > 512 || t.num_links > 1024)
        return 2;
    t.ptr_entities = (uintptr_t)entities;
    t.ptr_pads = (uintptr_t)pads;
    t.ptr_links = (uintptr_t)links;
    if (ioctl(fd, MEDIA_IOC_G_TOPOLOGY, &t)) return 3;
    close(fd);
    printf("graph %s entities=%u pads=%u links=%u\n", argv[1],
           t.num_entities, t.num_pads, t.num_links);
    for (unsigned i = 0; i < t.num_links; i++) {
        if ((links[i].flags & MEDIA_LNK_FL_LINK_TYPE) != MEDIA_LNK_FL_DATA_LINK ||
            !(links[i].flags & MEDIA_LNK_FL_ENABLED)) continue;
        const char *src = owner(&t, links[i].source_id);
        const char *dst = owner(&t, links[i].sink_id);
        if (!src || !dst) return 4;
        if (strncmp(src, "imx", 3)) continue;
        printf("route %s %.63s -> %.63s flags=%u\n", argv[1], src, dst, links[i].flags);
    }
    return 0;
}
