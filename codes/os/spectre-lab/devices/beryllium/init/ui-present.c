// SPDX-License-Identifier: GPL-3.0-only
/* Interactive DRM/KMS + evdev presenter for Xiaomi Pocophone F1 (beryllium, 1080x2246).
 * Matches pixel coordinates in devices/beryllium/ui/src/launcher.rs (SCALE=3.0).
 * Zero shell, zero BusyBox, includes 120s idle auto-blank and USB CDC-ACM control.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>

enum {
    W = 1080,
    H = 2246,
    ROW = W * 4,
    TORCH = 10,
    IR_PAGE = 11,
    BT_PAGE = 12,
    PROX_PAGE = 14,
    FP_PAGE = 15,
    TEST_COUNT = 17,
    LIST_H = 1100 * 3,
    GRID_H = 1720 * 3,
    HEADER = 116 * 3,
    LIST_LIMIT = LIST_H - H,
    GRID_LIMIT = GRID_H - H,
    IDLE_BLANK_S = 120,
    BL_ON = 2047,
};

#define BL_PATH "/sys/class/backlight/backlight/brightness"
#define TORCH_PATH "/sys/class/leds/white:flash/brightness"

static uint32_t list_buf[GRID_H][W];
static uint32_t grid_buf[GRID_H][W];
static uint32_t menu_buf[H][W];
static uint32_t base[H][W];

static uint8_t *pixels;
static unsigned pitch;
static uint64_t fb_size;
static int card = -1;
static struct drm_mode_crtc scanout;
static struct drm_mode_crtc orig_crtc;
static uint32_t connector_id;
static unsigned commits;

static int list_mode = 1, other_scroll = 0;
static int page = -1, scroll_y = 0, sample_idx = -1;
static int anchor_x, anchor_y, anchor_scroll, dragged;
static int selected = 0, tracing = 0, menu = -1;
static unsigned volume_up, volume_down;
static int slot, cur_x, cur_y, down, last_x, last_y, drawn;
static unsigned starts, moves, ends;
static int screen_off = 0, held = 0;
static unsigned toggles, failures;
static int64_t pressed_at = 0;
static time_t last_activity = 0;
static char touch_name[64] = "missing";

static pid_t torch_pid;
static int torch_pipe = -1, torch_error;

static struct input_absinfo ax, ay;

static int write_str(const char *path, const char *val)
{
    int fd = open(path, O_WRONLY | O_CLOEXEC);
    if (fd < 0) return -1;
    ssize_t n = write(fd, val, strlen(val));
    close(fd);
    return n == (ssize_t)strlen(val) ? 0 : -1;
}

static int torch_finish(int block)
{
    if (!torch_pid) return 0;
    if (block && torch_pipe >= 0) {
        close(torch_pipe);
        torch_pipe = -1;
    }
    int status = 0;
    pid_t r;
    do r = waitpid(torch_pid, &status, block ? 0 : WNOHANG);
    while (r < 0 && errno == EINTR);
    if (!r) return 0;
    if (torch_pipe >= 0) {
        close(torch_pipe);
        torch_pipe = -1;
    }
    torch_pid = 0;
    torch_error = (r < 0 || !WIFEXITED(status) || WEXITSTATUS(status));
    if (torch_error) (void)write_str(TORCH_PATH, "0\n");
    return 1;
}

static void torch_toggle(void)
{
    if (torch_finish(1)) return;
    int p[2];
    torch_error = 1;
    if (pipe(p)) return;
    pid_t pid = fork();
    if (!pid) {
        close(p[1]);
        struct pollfd cancel = { .fd = p[0], .events = POLLIN };
        int failed = write_str(TORCH_PATH, "51\n");
        if (!failed) (void)poll(&cancel, 1, 3000);
        if (write_str(TORCH_PATH, "0\n")) failed = 1;
        _exit(!!failed);
    }
    close(p[0]);
    if (pid < 0) { close(p[1]); return; }
    torch_pipe = p[1];
    torch_pid = pid;
    torch_error = 0;
}

static void set_backlight(int level)
{
    char buf[16];
    snprintf(buf, sizeof buf, "%d\n", level);
    (void)write_str(BL_PATH, buf);
}

static int refresh(void)
{
    if (card < 0) return -1;
    if (ioctl(card, DRM_IOCTL_MODE_SETCRTC, &scanout) != 0) return -1;
    commits++;
    return 0;
}

static void clear_frame(void)
{
    for (int y = 0; y < H; y++)
        memcpy(pixels + (size_t)y * pitch, menu < 0 ? base[y] : menu_buf[y], ROW);
    if (menu < 0 && page == TORCH) {
        uint32_t color = torch_error ? 0xffff6666u : torch_pid ? 0xffffc171u : 0xff577081u;
        for (int j = -18; j <= 18; j++) {
            for (int i = -18; i <= 18; i++) {
                if (i * i + j * j <= 324)
                    ((uint32_t *)(pixels + (size_t)(1200 + j) * pitch))[113 + i] = color;
            }
        }
    }
    if (menu >= 0) {
        for (int j = 858 + 234 * menu; j < 954 + 234 * menu; j++) {
            for (int i = 120; i < 132; i++)
                ((uint32_t *)(pixels + (size_t)j * pitch))[i] = 0xff6ce9c4u;
        }
    }
}

static int kms_init(void)
{
    for (int i = 0; i < 40 && card < 0; i++) {
        card = open("/dev/dri/card0", O_RDWR | O_CLOEXEC);
        if (card < 0) usleep(100000);
    }
    if (card < 0) return -1;

    uint32_t conn_ids[16] = {0}, crtc_ids[16] = {0};
    struct drm_mode_card_res res = {
        .connector_id_ptr = (uintptr_t)conn_ids, .count_connectors = 16,
        .crtc_id_ptr = (uintptr_t)crtc_ids, .count_crtcs = 16,
    };
    if (ioctl(card, DRM_IOCTL_MODE_GETRESOURCES, &res) || res.count_crtcs == 0)
        return -1;

    struct drm_mode_modeinfo mode = {0};
    uint32_t crtc_id = crtc_ids[0];
    int found = 0;
    for (uint32_t i = 0; i < res.count_connectors && i < 16; i++) {
        struct drm_mode_modeinfo modes[16];
        struct drm_mode_get_connector c = {
            .connector_id = conn_ids[i],
            .count_modes = 16,
            .modes_ptr = (uintptr_t)modes,
        };
        if (ioctl(card, DRM_IOCTL_MODE_GETCONNECTOR, &c) == 0 &&
            c.connector_type == DRM_MODE_CONNECTOR_DSI && c.count_modes > 0) {
            connector_id = conn_ids[i];
            mode = modes[0];
            if (c.encoder_id) {
                struct drm_mode_get_encoder e = { .encoder_id = c.encoder_id };
                if (ioctl(card, DRM_IOCTL_MODE_GETENCODER, &e) == 0 && e.crtc_id)
                    crtc_id = e.crtc_id;
            }
            found = 1;
            break;
        }
    }
    if (!found || mode.hdisplay != W || mode.vdisplay != H) return -1;

    orig_crtc.crtc_id = crtc_id;
    (void)ioctl(card, DRM_IOCTL_MODE_GETCRTC, &orig_crtc);

    struct drm_mode_create_dumb b = { .width = W, .height = H, .bpp = 32 };
    if (ioctl(card, DRM_IOCTL_MODE_CREATE_DUMB, &b) || b.pitch < ROW) return -1;
    struct drm_mode_fb_cmd f = {
        .width = W, .height = H, .bpp = 32, .depth = 24, .pitch = b.pitch, .handle = b.handle,
    };
    struct drm_mode_map_dumb m = { .handle = b.handle };
    if (ioctl(card, DRM_IOCTL_MODE_ADDFB, &f) || ioctl(card, DRM_IOCTL_MODE_MAP_DUMB, &m))
        return -1;
    pixels = mmap(NULL, b.size, PROT_READ | PROT_WRITE, MAP_SHARED, card, m.offset);
    if (pixels == MAP_FAILED) return -1;
    pitch = b.pitch;
    fb_size = b.size;

    memset(&scanout, 0, sizeof scanout);
    scanout.set_connectors_ptr = (uintptr_t)&connector_id;
    scanout.count_connectors = 1;
    scanout.crtc_id = crtc_id;
    scanout.fb_id = f.fb_id;
    scanout.mode_valid = 1;
    scanout.mode = mode;

    clear_frame();
    if (refresh() != 0) return -1;
    set_backlight(BL_ON);
    return 0;
}

static int cur_limit(void)
{
    return list_mode ? LIST_LIMIT : GRID_LIMIT;
}

static void reveal_selection(void)
{
    if (selected < 0) return;
    int lim = cur_limit();
    if (list_mode) {
        int top = 366 + 168 * selected;
        if (top - scroll_y < HEADER + 20) scroll_y = top - HEADER - 20;
        if (top + 150 - scroll_y > H - 120) scroll_y = top + 150 - H + 120;
    } else {
        int top = 366 + 528 * (selected / 2);
        if (top - scroll_y < HEADER + 30) scroll_y = top - HEADER - 30;
        if (top + 492 - scroll_y > H - 225) scroll_y = top + 492 - H + 225;
    }
    if (scroll_y > lim) scroll_y = lim;
    if (scroll_y < 0) scroll_y = 0;
}

static void highlight(void)
{
    if (selected < 0) return;
    int left = 48 + (list_mode ? 0 : 510 * (selected % 2));
    int top = 366 + (list_mode ? 168 * selected : 528 * (selected / 2)) - scroll_y;
    int w = list_mode ? 984 : 474, h = list_mode ? 150 : 492, r = list_mode ? 39 : 60;
    for (int j = 0; j < h; j++) {
        if (top + j < HEADER || top + j >= H) continue;
        int dy = j < r ? r - j : j >= h - r ? j - h + r + 1 : 0;
        for (int i = 0; i < w; i++) {
            int dx = i < r ? r - i : i >= w - r ? i - w + r + 1 : 0;
            int d = dx * dx + dy * dy;
            if (d > r * r) continue;
            uint32_t *c = &base[top + j][left + i];
            if (d >= (r - 6) * (r - 6)) *c = 0xff6ce9c4u;
            else if (*c == 0xff18202cu) *c = 0xff183c3cu;
        }
    }
}

static void viewport(void)
{
    int lim = cur_limit();
    if (scroll_y > lim) scroll_y = lim;
    if (scroll_y < 0) scroll_y = 0;
    uint32_t (*surface)[W] = list_mode ? list_buf : grid_buf;
    memcpy(base, surface, (size_t)HEADER * ROW);
    memcpy(base[HEADER], surface[HEADER + scroll_y], (size_t)(H - HEADER) * ROW);
    highlight();
    int fade = lim - scroll_y;
    if (fade > 225) fade = 225;
    if (fade > 0) {
        for (int j = H - fade; j < H; j++) {
            unsigned a = (unsigned)(H - j) * 255 / (unsigned)fade;
            for (int i = 0; i < W; i++) {
                uint32_t c = base[j][i], bg = 0xff0b1017u;
                unsigned rb = (((c & 0xff00ffu) * a + (bg & 0xff00ffu) * (256 - a)) >> 8) & 0xff00ffu;
                unsigned g = (((c & 0xff00u) * a + (bg & 0xff00u) * (256 - a)) >> 8) & 0xff00u;
                base[j][i] = 0xff000000u | rb | g;
            }
        }
    }
    int top = HEADER + (lim > 0 ? scroll_y * (H - HEADER - 180) / lim : 0);
    for (int j = top; j < top + 180 && j < H; j++)
        for (int i = W - 16; i < W - 10; i++)
            base[j][i] = 0xff577081u;
}

static int layout_button(int px, int py)
{
    return px >= 900 && px < 1032 && py >= 78 && py < 210;
}

static int tile_at(int px, int py)
{
    if (py < HEADER || px < 48) return -1;
    int a = px - 48, b = py + scroll_y - 366;
    if (b < 0) return -1;
    if (list_mode) {
        if (a >= 984 || b % 168 >= 150 || b / 168 >= TEST_COUNT) return -1;
        return b / 168;
    }
    if (a % 510 >= 474 || b % 528 >= 492 || a / 510 >= 2) return -1;
    int idx = 2 * (b / 528) + a / 510;
    return idx < TEST_COUNT ? idx : -1;
}

static void start_trace(void)
{
    tracing = 1;
    for (int j = 0; j < H; j++)
        for (int i = 0; i < W; i++) base[j][i] = 0xff0b1017u;
    for (int n = 0; n <= 54; n++) {
        int py = 40 + n * (H - 81) / 54;
        int px = 40 + n * (W - 81) / 54;
        int centers[] = { 40, W - 41, px, W - 1 - px };
        for (int k = 0; k < 4; k++) {
            for (int j = -8; j <= 8; j++) {
                for (int i = -8; i <= 8; i++) {
                    if (i * i + j * j <= 64 &&
                        (unsigned)(py + j) < H && (unsigned)(centers[k] + i) < W)
                        base[py + j][centers[k] + i] = 0xff94a9c2u;
                }
            }
        }
    }
    for (int n = 1; n < 24; n++) {
        int px = 40 + n * (W - 81) / 24;
        for (int j = -8; j <= 8; j++) {
            for (int i = -8; i <= 8; i++) {
                if (i * i + j * j <= 64) {
                    base[40 + j][px + i] = 0xff94a9c2u;
                    base[H - 41 + j][px + i] = 0xff94a9c2u;
                }
            }
        }
    }
}

static void dot(int cx, int cy, int radius)
{
    for (int j = -radius; j <= radius; j++) {
        if ((unsigned)(cy + j) >= H) continue;
        uint32_t *row = (uint32_t *)(pixels + (size_t)(cy + j) * pitch);
        for (int i = -radius; i <= radius; i++) {
            if ((unsigned)(cx + i) < W && i * i + j * j <= radius * radius)
                base[cy + j][cx + i] = row[cx + i] = 0xff6ce9c4u;
        }
    }
}

static void append_file_contents(FILE *dst, const char *path)
{
    FILE *src = fopen(path, "r");
    if (!src) return;
    char ln[256];
    while (fgets(ln, sizeof ln, src))
        fputs(ln, dst);
    fclose(src);
}

static void build_merged_report(void)
{
    FILE *in = fopen("/tmp/report", "r");
    FILE *out = fopen("/tmp/report-merged", "w");
    if (!in || !out) {
        if (in) fclose(in);
        if (out) fclose(out);
        return;
    }
    char ln[512];
    while (fgets(ln, sizeof ln, in)) {
        if (!strcmp(ln, "SPECTRE_LAB_INVENTORY_END\n")) {
            append_file_contents(out, "/tmp/ir-result");
            append_file_contents(out, "/tmp/bt-result");
        }
        fputs(ln, out);
    }
    fclose(in);
    fclose(out);
}

static void blit_ir_preview(void)
{
    FILE *f = fopen("/tmp/ir-frame.gray", "r");
    if (!f) return;
    uint8_t *gray = malloc(640 * 480);
    if (!gray) { fclose(f); return; }
    size_t n = fread(gray, 1, 640 * 480, f);
    fclose(f);
    if (n == 640 * 480) {
        /* 1.5x nearest-neighbor scale: 640x480 -> 960x720 at (60, 1080) */
        for (int dy = 0; dy < 720; dy++) {
            int sy = (dy * 2) / 3;
            uint32_t *dst = &base[1080 + dy][60];
            const uint8_t *src = gray + (size_t)sy * 640;
            for (int dx = 0; dx < 960; dx++) {
                uint8_t v = src[(dx * 2) / 3];
                dst[dx] = 0xff000000u | ((uint32_t)v << 16) | ((uint32_t)v << 8) | v;
            }
        }
    }
    free(gray);
}

static int run_helper_capture(char *const argv[], char *out, size_t out_sz)
{
    if (out && out_sz) out[0] = '\0';
    int pfd[2];
    if (pipe(pfd) != 0) return -1;
    pid_t pid = fork();
    if (pid == 0) {
        dup2(pfd[1], 1);
        dup2(pfd[1], 2);
        close(pfd[0]);
        close(pfd[1]);
        execv(argv[0], argv);
        _exit(127);
    }
    close(pfd[1]);
    if (pid < 0) { close(pfd[0]); return -1; }
    if (out && out_sz > 1) {
        size_t got = 0;
        while (got + 1 < out_sz) {
            ssize_t n = read(pfd[0], out + got, out_sz - 1 - got);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) break;
            got += (size_t)n;
        }
        out[got] = '\0';
        for (size_t i = 0; i < got; i++)
            if (out[i] == '\n' || out[i] == '\r') { out[i] = '\0'; break; }
    }
    close(pfd[0]);
    int st = 0;
    (void)waitpid(pid, &st, 0);
    return WIFEXITED(st) ? WEXITSTATUS(st) : -1;
}

static int open_test(int id)
{
    if (id < 0 || id >= TEST_COUNT) return 0;
    build_merged_report();
    int pfd[2];
    if (pipe(pfd) != 0) return 0;
    pid_t pid = fork();
    if (pid == 0) {
        int rep = open("/tmp/report-merged", O_RDONLY | O_CLOEXEC);
        if (rep < 0) rep = open("/tmp/report", O_RDONLY | O_CLOEXEC);
        if (rep < 0) _exit(126);
        dup2(rep, 0);
        close(rep);
        dup2(pfd[1], 1);
        close(pfd[0]);
        close(pfd[1]);
        char id_str[8];
        snprintf(id_str, sizeof id_str, "%d", id);
        char *args[] = { "/bin/lab-view", id_str, NULL };
        execv(args[0], args);
        _exit(127);
    }
    close(pfd[1]);
    if (pid < 0) { close(pfd[0]); return 0; }

    size_t got = 0, need = sizeof base;
    uint8_t *dst = (uint8_t *)base;
    while (got < need) {
        ssize_t n = read(pfd[0], dst + got, need - got);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        got += (size_t)n;
    }
    close(pfd[0]);
    int st = 0;
    (void)waitpid(pid, &st, 0);
    if (!WIFEXITED(st) || WEXITSTATUS(st) != 0 || got != need) {
        viewport();
        return 0;
    }
    selected = id;
    page = id;
    if (id == IR_PAGE) blit_ir_preview();
    return 1;
}

static int start_button(int px, int py) { return px >= 60 && px < 1020 && py >= 1770 && py < 1938; }
static int torch_button(int px, int py) { return px >= 60 && px < 1020 && py >= 1110 && py < 1290; }
static int ir_cap_button(int px, int py) { return px >= 60 && px < 522 && py >= 840 && py < 996; }
static int ir_pulse_button(int px, int py) { return px >= 558 && px < 1020 && py >= 840 && py < 996; }
static int bt_scan_button(int px, int py) { return px >= 60 && px < 1020 && py >= 840 && py < 1008; }
static int prox_probe_button(int px, int py) { return px >= 60 && px < 1020 && py >= 1020 && py < 1188; }
static int fp_probe_button(int px, int py) { return px >= 60 && px < 1020 && py >= 1020 && py < 1188; }
static int menu_hit(int px, int py)
{
    int dy = py - 810;
    if (px < 96 || px >= 984 || dy < 0 || dy >= 4 * 234 || dy % 234 >= 192) return -1;
    return dy / 234;
}

static int exit_code_pending = -1;

static int menu_choose(int choice)
{
    if (choice == 0) {
        menu = -1;
        clear_frame();
        return 1;
    }
    if (choice == 1) { exit_code_pending = 10; return 1; } /* Restart */
    if (choice == 2) { exit_code_pending = 0;  return 1; } /* Go to Fastboot */
    if (choice == 3) { exit_code_pending = 11; return 1; } /* Power off */
    return 0;
}

static int release_touch(void)
{
    if (menu >= 0) {
        int c = menu_hit(cur_x, cur_y);
        return !dragged && c == menu_hit(anchor_x, anchor_y) && menu_choose(c);
    }
    if (dragged || tracing) return 0;
    if (page == 0) {
        if (start_button(cur_x, cur_y) && start_button(anchor_x, anchor_y)) start_trace();
        else if (cur_x >= 768 && cur_y < 210 && anchor_x >= 768 && anchor_y < 210) {
            page = -1;
            viewport();
        } else return 0;
        clear_frame();
        return 1;
    }
    if (page < 0 && layout_button(cur_x, cur_y) && layout_button(anchor_x, anchor_y)) {
        int prev = scroll_y;
        scroll_y = other_scroll;
        other_scroll = prev;
        list_mode = !list_mode;
        reveal_selection();
        viewport();
    } else if (page < 0) {
        int id = tile_at(cur_x, cur_y);
        if (id != tile_at(anchor_x, anchor_y) || !open_test(id)) return 0;
    } else if (page == TORCH && torch_button(cur_x, cur_y) && torch_button(anchor_x, anchor_y)) {
        torch_toggle();
    } else if (page == IR_PAGE && ir_cap_button(cur_x, cur_y) && ir_cap_button(anchor_x, anchor_y)) {
        char *args[] = { "/bin/ir-capture", NULL };
        char summary[160];
        (void)run_helper_capture(args, summary, sizeof summary);
        (void)open_test(IR_PAGE);
    } else if (page == IR_PAGE && ir_pulse_button(cur_x, cur_y) && ir_pulse_button(anchor_x, anchor_y)) {
        char *args[] = { "/bin/ir-capture", "--pulse", NULL };
        char summary[160];
        (void)run_helper_capture(args, summary, sizeof summary);
        (void)open_test(IR_PAGE);
    } else if (page == BT_PAGE && bt_scan_button(cur_x, cur_y) && bt_scan_button(anchor_x, anchor_y)) {
        char *args[] = { "/bin/bt-scan", NULL };
        char summary[160];
        (void)run_helper_capture(args, summary, sizeof summary);
        (void)open_test(BT_PAGE);
    } else if (page == PROX_PAGE && prox_probe_button(cur_x, cur_y) && prox_probe_button(anchor_x, anchor_y)) {
        char *args[] = { "/bin/prox-probe", "--duration", "5", NULL };
        char summary[180];
        (void)run_helper_capture(args, summary, sizeof summary);
        (void)open_test(PROX_PAGE);
    } else if (page == FP_PAGE && fp_probe_button(cur_x, cur_y) && fp_probe_button(anchor_x, anchor_y)) {
        char *args[] = { "/bin/fp-probe", NULL };
        char summary[200];
        (void)run_helper_capture(args, summary, sizeof summary);
        (void)open_test(FP_PAGE);
    } else if (sample_idx < 0 && cur_y < 240 && cur_x < 540) {
        (void)torch_finish(1);
        page = -1;
        viewport();
    } else if (page == 2 || page == 9) {
        static const uint32_t colors[] = { 0xffff0000u, 0xff00ff00u, 0xff0000ffu, 0xffffffffu, 0xff000000u };
        static const uint32_t grays[]  = { 0xff000000u, 0xff404040u, 0xff808080u, 0xffc0c0c0u, 0xffffffffu };
        if (++sample_idx == 5) {
            sample_idx = page = -1;
            viewport();
        } else {
            uint32_t c = page == 2 ? colors[sample_idx] : grays[sample_idx];
            for (int j = 0; j < H; j++) for (int i = 0; i < W; i++) base[j][i] = c;
        }
    } else return 0;
    clear_frame();
    return 1;
}

static int axis_map(int v, struct input_absinfo a, int len)
{
    if (v <= a.minimum) return 0;
    if (v >= a.maximum) return len - 1;
    return (int)(((int64_t)v - a.minimum) * (len - 1) / ((int64_t)a.maximum - a.minimum));
}

static int handle_touch_event(struct input_event e)
{
    if (e.type == EV_ABS) {
        if (e.code == ABS_MT_SLOT) slot = e.value;
        if (slot) return 0;
        if (e.code == ABS_MT_TRACKING_ID) {
            if (e.value < 0 && down) {
                ends++;
                down = 0;
                int tap = drawn && release_touch();
                drawn = 0;
                return tap;
            }
            down = e.value >= 0;
            drawn = 0;
        }
        if (e.code == ABS_MT_POSITION_X) cur_x = axis_map(e.value, ax, W);
        if (e.code == ABS_MT_POSITION_Y) cur_y = axis_map(e.value, ay, H);
    }
    if (e.type == EV_SYN && e.code == SYN_DROPPED) down = drawn = 0;
    if (e.type != EV_SYN || e.code != SYN_REPORT || !down) return 0;
    if (!drawn) {
        starts++;
        anchor_x = cur_x; anchor_y = cur_y; anchor_scroll = scroll_y; dragged = 0;
        if (menu < 0 && tracing) dot(cur_x, cur_y, 36);
    } else {
        int dx = cur_x - last_x, dy = cur_y - last_y;
        int n = (abs(dx) + abs(dy)) / 6 + 1;
        if (!dx && !dy) return 0;
        moves++;
        if (abs(cur_x - anchor_x) > 24 || abs(cur_y - anchor_y) > 24) dragged = 1;
        if (menu < 0 && page < 0 && dragged && anchor_y >= HEADER) {
            int lim = cur_limit();
            int target = anchor_scroll + anchor_y - cur_y;
            scroll_y = target < 0 ? 0 : target > lim ? lim : target;
            if (selected >= 0) {
                int top = 366 + (list_mode ? 168 * selected : 528 * (selected / 2)) - scroll_y;
                int h = list_mode ? 150 : 492;
                if (top < HEADER || top + h > H) selected = -1;
            }
        }
        if (menu < 0 && tracing) {
            if (dx * dx + dy * dy > 90 * 90) dot(cur_x, cur_y, 12);
            else for (int i = 1; i <= n; i++) dot(last_x + dx * i / n, last_y + dy * i / n, 12);
        }
    }
    last_x = cur_x; last_y = cur_y; drawn = 1;
    return menu < 0 && (tracing || (page < 0 && dragged));
}

static int set_display_power(int blank)
{
    if (blank) {
        set_backlight(0);
        struct drm_mode_crtc off = { .crtc_id = scanout.crtc_id };
        if (ioctl(card, DRM_IOCTL_MODE_SETCRTC, &off) != 0) {
            failures++;
            return -1;
        }
        screen_off = 1;
        toggles++;
        down = drawn = 0;
    } else {
        clear_frame();
        if (refresh() != 0) {
            failures++;
            return -1;
        }
        set_backlight(BL_ON);
        screen_off = 0;
        toggles++;
        down = drawn = 0;
    }
    return 0;
}

static int64_t mono_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000LL + t.tv_nsec / 1000000LL;
}

static int open_touch(void)
{
    for (int i = 0; i < 32; i++) {
        char path[40], name[80] = {0};
        snprintf(path, sizeof path, "/dev/input/event%d", i);
        int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0) continue;
        if (ioctl(fd, EVIOCGNAME(sizeof name - 1), name) > 0 &&
            (!strcmp(name, "nt36672a-ts") ||
             (!ioctl(fd, EVIOCGABS(ABS_MT_POSITION_X), &ax) && ax.maximum > ax.minimum))) {
            if (!ioctl(fd, EVIOCGABS(ABS_MT_POSITION_X), &ax) && ax.maximum > ax.minimum &&
                !ioctl(fd, EVIOCGABS(ABS_MT_POSITION_Y), &ay) && ay.maximum > ay.minimum) {
                snprintf(touch_name, sizeof touch_name, "%.63s", name);
                return fd;
            }
        }
        close(fd);
    }
    return -1;
}

static int open_key(int code, const char *prefer)
{
    for (int i = 0; i < 32; i++) {
        char path[40], name[80] = {0};
        unsigned char keys[KEY_MAX / 8 + 1] = {0};
        snprintf(path, sizeof path, "/dev/input/event%d", i);
        int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0) continue;
        if (ioctl(fd, EVIOCGNAME(sizeof name - 1), name) > 0 &&
            (!prefer || !strcmp(name, prefer)) &&
            ioctl(fd, EVIOCGBIT(EV_KEY, sizeof keys), keys) > 0 &&
            (keys[code / 8] & (1u << (code % 8))))
            return fd;
        close(fd);
    }
    return -1;
}

static int scanout_enabled(void)
{
    struct drm_mode_crtc cur = { .crtc_id = scanout.crtc_id };
    if (card < 0 || ioctl(card, DRM_IOCTL_MODE_GETCRTC, &cur)) return -1;
    return !!cur.mode_valid;
}

static int read_bl_actual(void)
{
    int v = -1;
    FILE *f = fopen("/sys/class/backlight/backlight/actual_brightness", "r");
    if (f) {
        if (fscanf(f, "%d", &v) != 1) v = -1;
        fclose(f);
    }
    return v;
}

static int format_status(char *line, size_t sz, int has_key)
{
    return snprintf(
        line, sz,
        "LAB_TOUCH display=%s input=%s contacts=%u moves=%u lifts=%u frames=%u "
        "key=%d off=%d crtc=%d bl=%d toggles=%u errors=%u page=%d scroll=%d "
        "layout=%s selected=%d up=%u down=%u trace=%d menu=%d torch=%d\n",
        card >= 0 ? "kms" : "fb0",
        ax.maximum > ax.minimum ? touch_name : "missing",
        starts, moves, ends, commits,
        has_key, screen_off, scanout_enabled(), read_bl_actual(),
        toggles, failures, page, scroll_y, list_mode ? "list" : "grid",
        selected, volume_up, volume_down, tracing, menu,
        torch_error ? -1 : !!torch_pid);
}

static void save_status(const char *line)
{
    FILE *f = fopen("/run/touch", "w");
    if (f) { fputs(line, f); fclose(f); }
}

static int acm_fd = -1;
static char acm_cmd[32];
static unsigned acm_used;

static void write_acm(const char *msg, size_t len)
{
    if (acm_fd < 0) return;
    size_t sent = 0;
    int retries = 0;
    while (sent < len) {
        ssize_t n = write(acm_fd, msg + sent, len - sent);
        if (n > 0) { sent += (size_t)n; retries = 0; continue; }
        if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR) && retries++ < 40) {
            usleep(2000);
            continue;
        }
        if (n < 0 && errno != EAGAIN && errno != EWOULDBLOCK) {
            close(acm_fd);
            acm_fd = -1;
            acm_used = 0;
        }
        break;
    }
}

static int power_select(void)
{
    down = drawn = 0;
    if (menu >= 0) return menu_choose(menu);
    if (page == 0 && !tracing) start_trace();
    else if (page >= 0) {
        tracing = 0;
        sample_idx = page = -1;
        reveal_selection();
        viewport();
    } else if (selected < 0) {
        selected = list_mode ? 0 : 2 * ((scroll_y + 527) / 528);
        reveal_selection();
        viewport();
    } else if (!open_test(selected)) {
        return 0;
    }
    clear_frame();
    return 1;
}

int main(void)
{
    signal(SIGPIPE, SIG_IGN);
    if (fread(list_buf, 1, sizeof list_buf, stdin) != sizeof list_buf ||
        fread(grid_buf, 1, sizeof grid_buf, stdin) != sizeof grid_buf ||
        fread(menu_buf, 1, sizeof menu_buf, stdin) != sizeof menu_buf ||
        getchar() != EOF)
        return 1;

    selected = 0;
    viewport();
    if (kms_init() != 0)
        return 2;

    int touch_fd = open_touch();
    int pwr_fd = open_key(KEY_POWER, "pm8941_pwrkey");
    if (pwr_fd < 0) pwr_fd = open_key(KEY_POWER, NULL);
    int vol_up_fd = open_key(KEY_VOLUMEUP, "gpio-keys");
    if (vol_up_fd < 0) vol_up_fd = open_key(KEY_VOLUMEUP, NULL);
    int vol_dn_fd = open_key(KEY_VOLUMEDOWN, "pm8941_resin");
    if (vol_dn_fd < 0) vol_dn_fd = open_key(KEY_VOLUMEDOWN, NULL);

    last_activity = time(NULL);
    time_t last_emit = 0;
    char status_line[512];
    int slen = format_status(status_line, sizeof status_line, pwr_fd >= 0);
    if (slen > 0) save_status(status_line);

    while (exit_code_pending < 0) {
        if (acm_fd < 0) {
            acm_fd = open("/dev/ttyGS0", O_RDWR | O_NONBLOCK | O_NOCTTY | O_CLOEXEC);
            if (acm_fd >= 0) {
                struct termios tio;
                if (tcgetattr(acm_fd, &tio) == 0) {
                    cfmakeraw(&tio);
                    (void)tcsetattr(acm_fd, TCSANOW, &tio);
                }
            }
        }

        struct pollfd p[5] = {
            { .fd = touch_fd, .events = POLLIN },
            { .fd = pwr_fd, .events = POLLIN },
            { .fd = vol_up_fd, .events = POLLIN },
            { .fd = vol_dn_fd, .events = POLLIN },
            { .fd = acm_fd, .events = POLLIN },
        };
        int ready = poll(p, 5, held == 1 ? 20 : 250);
        time_t now = time(NULL);
        int dirty = torch_finish(0);
        if (dirty) clear_frame();

        /* Idle burn-in guard: auto-blank after 120s without user interaction */
        if (!screen_off && now - last_activity >= IDLE_BLANK_S) {
            (void)torch_finish(1);
            (void)set_display_power(1);
            slen = format_status(status_line, sizeof status_line, pwr_fd >= 0);
            if (slen > 0) { save_status(status_line); write_acm(status_line, (size_t)slen); }
        }

        /* Power key handling */
        if (ready > 0 && (p[1].revents & POLLIN)) {
            struct input_event evs[16];
            ssize_t n = read(pwr_fd, evs, sizeof evs);
            for (int i = 0; i < n / (ssize_t)sizeof *evs; i++) {
                struct input_event e = evs[i];
                if (e.type == EV_SYN && e.code == SYN_DROPPED) held = 0;
                if (e.type != EV_KEY || e.code != KEY_POWER) continue;
                last_activity = now;
                if (e.value == 1 && !held) {
                    pressed_at = mono_ms();
                    held = screen_off ? 2 : 1;
                    if (screen_off) {
                        (void)torch_finish(1);
                        (void)set_display_power(0);
                    }
                } else if (e.value == 0 && held == 1) {
                    held = 0;
                    int64_t dt = mono_ms() - pressed_at;
                    (void)torch_finish(1);
                    if (dt >= 1500) {
                        down = drawn = 0;
                        menu = menu < 0 ? 0 : -1;
                        clear_frame();
                        dirty = 1;
                    } else if (dt >= 500) {
                        dirty |= power_select();
                    } else {
                        (void)set_display_power(!screen_off);
                    }
                } else if (e.value == 0) {
                    held = 0;
                }
                slen = format_status(status_line, sizeof status_line, pwr_fd >= 0);
                if (slen > 0) { save_status(status_line); write_acm(status_line, (size_t)slen); }
            }
        }
        if (held == 1 && mono_ms() - pressed_at >= 1500) {
            held = 2;
            (void)torch_finish(1);
            down = drawn = 0;
            menu = menu < 0 ? 0 : -1;
            clear_frame();
            dirty = 1;
        }

        /* Volume keys */
        int vf[2] = { vol_up_fd, vol_dn_fd };
        int vc[2] = { KEY_VOLUMEUP, KEY_VOLUMEDOWN };
        for (int k = 0; k < 2; k++) {
            if (ready > 0 && (p[2 + k].revents & POLLIN)) {
                struct input_event evs[16];
                ssize_t n = read(vf[k], evs, sizeof evs);
                for (int i = 0; i < n / (ssize_t)sizeof *evs; i++) {
                    if (screen_off || evs[i].type != EV_KEY || evs[i].code != vc[k] || evs[i].value != 1)
                        continue;
                    last_activity = now;
                    if (menu >= 0) {
                        menu = (menu + (k ? 1 : 3)) % 4;
                        clear_frame();
                        dirty = 1;
                    } else if (page < 0) {
                        if (k == 0) {
                            volume_up++;
                            selected = selected <= 0 ? TEST_COUNT - 1 : selected - 1;
                        } else {
                            volume_down++;
                            selected = (selected + 1) % TEST_COUNT;
                        }
                        reveal_selection();
                        dirty = 1;
                    }
                }
            }
        }

        /* Touchscreen events */
        if (ready > 0 && (p[0].revents & POLLIN)) {
            struct input_event evs[128];
            ssize_t n = read(touch_fd, evs, sizeof evs);
            for (int i = 0; i < n / (ssize_t)sizeof *evs; i++) {
                if (!screen_off) {
                    last_activity = now;
                    dirty |= handle_touch_event(evs[i]);
                } else if (evs[i].type == EV_ABS && evs[i].code == ABS_MT_SLOT) {
                    slot = evs[i].value;
                }
            }
        }

        /* USB CDC-ACM control commands (STATUS, OFF, FASTBOOT) */
        if (ready > 0 && (p[4].revents & POLLIN)) {
            char ch = 0;
            ssize_t n = read(acm_fd, &ch, 1);
            if (n <= 0) {
                if (!(n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR))) {
                    close(acm_fd);
                    acm_fd = -1;
                    acm_used = 0;
                }
            } else if (ch != '\r') {
                if (ch != '\n') {
                    if (acm_used < sizeof(acm_cmd) - 1 && ch >= 'A' && ch <= 'Z')
                        acm_cmd[acm_used++] = ch;
                    else
                        acm_used = sizeof(acm_cmd);
                } else {
                    if (acm_used < sizeof(acm_cmd)) {
                        acm_cmd[acm_used] = '\0';
                        if (!strcmp(acm_cmd, "STATUS")) {
                            slen = format_status(status_line, sizeof status_line, pwr_fd >= 0);
                            if (slen > 0) { save_status(status_line); write_acm(status_line, (size_t)slen); }
                        } else if (!strcmp(acm_cmd, "OFF")) {
                            (void)torch_finish(1);
                            (void)set_display_power(1);
                            const char *rep = "BERYLLIUM-UI OFF\n";
                            write_acm(rep, strlen(rep));
                        } else if (!strcmp(acm_cmd, "TESTIR")) {
                            char *args[] = { "/bin/ir-capture", "--pulse", NULL };
                            char summary[160], reply[220];
                            (void)run_helper_capture(args, summary, sizeof summary);
                            (void)open_test(IR_PAGE);
                            clear_frame();
                            if (!screen_off) (void)refresh();
                            int rlen = snprintf(reply, sizeof reply, "BERYLLIUM-UI IR %s\n", summary);
                            if (rlen > 0) write_acm(reply, (size_t)rlen);
                        } else if (!strcmp(acm_cmd, "TESTBT")) {
                            char *args[] = { "/bin/bt-scan", NULL };
                            char summary[160], reply[220];
                            (void)run_helper_capture(args, summary, sizeof summary);
                            (void)open_test(BT_PAGE);
                            clear_frame();
                            if (!screen_off) (void)refresh();
                            int rlen = snprintf(reply, sizeof reply, "BERYLLIUM-UI BT %s\n", summary);
                            if (rlen > 0) write_acm(reply, (size_t)rlen);
                        } else if (!strcmp(acm_cmd, "TESTPROX")) {
                            char *args[] = { "/bin/prox-probe", "--duration", "3", NULL };
                            char summary[180], reply[240];
                            (void)run_helper_capture(args, summary, sizeof summary);
                            (void)open_test(PROX_PAGE);
                            clear_frame();
                            if (!screen_off) (void)refresh();
                            int rlen = snprintf(reply, sizeof reply, "BERYLLIUM-UI PROX %s\n", summary);
                            if (rlen > 0) write_acm(reply, (size_t)rlen);
                        } else if (!strcmp(acm_cmd, "TESTFP")) {
                            char *args[] = { "/bin/fp-probe", NULL };
                            char summary[200], reply[260];
                            (void)run_helper_capture(args, summary, sizeof summary);
                            (void)open_test(FP_PAGE);
                            clear_frame();
                            if (!screen_off) (void)refresh();
                            int rlen = snprintf(reply, sizeof reply, "BERYLLIUM-UI FP %s\n", summary);
                            if (rlen > 0) write_acm(reply, (size_t)rlen);
                        } else if (!strcmp(acm_cmd, "SLPILOG")) {
                            DIR *rd = opendir("/sys/class/remoteproc");
                            if (rd) {
                                struct dirent *de;
                                while ((de = readdir(rd)) != NULL) {
                                    if (de->d_name[0] == '.') continue;
                                    char np[128], sp[128], nm[64] = {0}, st[64] = {0}, outl[160];
                                    snprintf(np, sizeof np, "/sys/class/remoteproc/%.32s/name", de->d_name);
                                    snprintf(sp, sizeof sp, "/sys/class/remoteproc/%.32s/state", de->d_name);
                                    FILE *nf = fopen(np, "r");
                                    if (nf) { (void)fgets(nm, sizeof nm, nf); fclose(nf); nm[strcspn(nm, "\r\n")] = 0; }
                                    FILE *sf = fopen(sp, "r");
                                    if (sf) { (void)fgets(st, sizeof st, sf); fclose(sf); st[strcspn(st, "\r\n")] = 0; }
                                    int ol = snprintf(outl, sizeof outl, "rproc %s name=%s state=%s\n", de->d_name, nm, st);
                                    if (ol > 0) write_acm(outl, (size_t)ol);
                                }
                                closedir(rd);
                            }
                            const char *fr = access("/dev/fastrpc-sdsp", F_OK) == 0 ? "fastrpc-sdsp=present\n" : "fastrpc-sdsp=absent\n";
                            write_acm(fr, strlen(fr));
                            FILE *lf = fopen("/run/hexagonrpcd.log", "r");
                            if (lf) {
                                char ln[256];
                                while (fgets(ln, sizeof ln, lf))
                                    write_acm(ln, strlen(ln));
                                fclose(lf);
                            }
                            const char *end = "BERYLLIUM-UI SLPILOG_END\n";
                            write_acm(end, strlen(end));
                        } else if (!strcmp(acm_cmd, "REPORT")) {
                            FILE *rf = fopen("/tmp/report", "r");
                            if (rf) {
                                char ln[256];
                                while (fgets(ln, sizeof ln, rf))
                                    write_acm(ln, strlen(ln));
                                fclose(rf);
                            }
                            const char *end = "BERYLLIUM-UI REPORT_END\n";
                            write_acm(end, strlen(end));
                        } else if (!strcmp(acm_cmd, "HOME")) {
                            (void)torch_finish(1);
                            page = -1;
                            tracing = 0;
                            sample_idx = -1;
                            viewport();
                            clear_frame();
                            if (!screen_off) (void)refresh();
                            const char *rep = "BERYLLIUM-UI HOME\n";
                            write_acm(rep, strlen(rep));
                        } else if (!strcmp(acm_cmd, "FASTBOOT")) {
                            const char *rep = "BERYLLIUM-UI FASTBOOT\n";
                            write_acm(rep, strlen(rep));
                            if (acm_fd >= 0) (void)tcdrain(acm_fd);
                            usleep(250000);
                            exit_code_pending = 0;
                        } else {
                            const char *rep = "BERYLLIUM-UI INVALID\n";
                            write_acm(rep, strlen(rep));
                        }
                    }
                    acm_used = 0;
                }
            }
        }

        if (now != last_emit) {
            if (touch_fd < 0) touch_fd = open_touch();
            if (pwr_fd < 0) {
                pwr_fd = open_key(KEY_POWER, "pm8941_pwrkey");
                if (pwr_fd < 0) pwr_fd = open_key(KEY_POWER, NULL);
            }
            slen = format_status(status_line, sizeof status_line, pwr_fd >= 0);
            if (slen > 0) save_status(status_line);
            last_emit = now;
        }

        if (!screen_off && exit_code_pending < 0) {
            if (dirty && menu < 0 && page < 0) { viewport(); clear_frame(); }
            if (dirty && refresh() != 0) break;
        }
    }

    (void)torch_finish(1);
    set_backlight(0);
    if (acm_fd >= 0) close(acm_fd);
    if (card >= 0 && orig_crtc.crtc_id)
        (void)ioctl(card, DRM_IOCTL_MODE_SETCRTC, &orig_crtc);
    if (pixels && fb_size) munmap(pixels, fb_size);
    if (card >= 0) close(card);
    return exit_code_pending >= 0 ? exit_code_pending : 0;
}
