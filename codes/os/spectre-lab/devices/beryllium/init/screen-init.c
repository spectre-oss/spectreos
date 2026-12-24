// SPDX-License-Identifier: GPL-3.0-only
/* Self-contained static ARM64 PID 1 for Xiaomi Pocophone F1 (beryllium)
 * RAM-only display-OFF parking session (burn-in / image-retention protection).
 * Zero shell, zero network, zero internal storage access.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/reboot.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>

#define HEARTBEAT_PATH "/run/screen-alive"
#define INITIAL_GRACE_S 45
#define HEARTBEAT_TIMEOUT_S 35

static void recover(void)
{
    sync();
    syscall(SYS_reboot, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2,
            LINUX_REBOOT_CMD_RESTART2, "bootloader");
    for (;;) pause();
}

static int write_str(const char *path, const char *val)
{
    int fd = open(path, O_WRONLY | O_CLOEXEC);
    if (fd < 0) return -1;
    ssize_t n = write(fd, val, strlen(val));
    int err = errno;
    close(fd);
    errno = err;
    return n < 0 ? -1 : 0;
}

static int read_first_line(const char *path, char *buf, size_t sz)
{
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return -1;
    ssize_t n = read(fd, buf, sz - 1);
    close(fd);
    if (n <= 0) return -1;
    buf[n] = '\0';
    for (ssize_t i = 0; i < n; i++) {
        if (buf[i] == '\n' || buf[i] == '\r') {
            buf[i] = '\0';
            break;
        }
    }
    return 0;
}

static long mono_seconds(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long)ts.tv_sec;
}

static int storage_is_isolated(void)
{
    DIR *d = opendir("/dev");
    if (!d) return 0;
    int bad = 0;
    struct dirent *de;
    while ((de = readdir(d)) != NULL) {
        if (!strncmp(de->d_name, "sd", 2) || !strncmp(de->d_name, "mmcblk", 6)) {
            bad = 1;
            break;
        }
    }
    closedir(d);
    return !bad;
}

static void silence_leds_and_backlight(void)
{
    (void)write_str("/sys/class/backlight/backlight/brightness", "0\n");
    (void)write_str("/sys/class/leds/white:status/brightness", "0\n");
    (void)write_str("/sys/class/leds/white:flash/brightness", "0\n");
    (void)write_str("/sys/class/leds/yellow:flash/brightness", "0\n");
    (void)write_str("/sys/class/graphics/fb0/blank", "1\n");
}

static int query_crtc_active(int drm_fd, uint32_t crtc_id)
{
    uint32_t ids[64];
    uint64_t values[64];
    struct drm_mode_obj_get_properties props = {
        .obj_id = crtc_id,
        .obj_type = DRM_MODE_OBJECT_CRTC,
        .props_ptr = (uintptr_t)ids,
        .prop_values_ptr = (uintptr_t)values,
        .count_props = 64,
    };
    if (ioctl(drm_fd, DRM_IOCTL_MODE_OBJ_GETPROPERTIES, &props) || props.count_props > 64)
        return -1;
    for (unsigned i = 0; i < props.count_props; i++) {
        struct drm_mode_get_property p = { .prop_id = ids[i] };
        if (!ioctl(drm_fd, DRM_IOCTL_MODE_GETPROPERTY, &p) &&
            !strncmp(p.name, "ACTIVE", sizeof p.name))
            return values[i] <= 1 ? (int)values[i] : -1;
    }
    return -1;
}

static int find_dsi_crtc(int drm_fd, uint32_t *out_crtc)
{
    uint32_t conn_ids[16] = {0}, crtc_ids[16] = {0};
    struct drm_mode_card_res res = {
        .connector_id_ptr = (uintptr_t)conn_ids,
        .count_connectors = 16,
        .crtc_id_ptr = (uintptr_t)crtc_ids,
        .count_crtcs = 16,
    };
    if (ioctl(drm_fd, DRM_IOCTL_MODE_GETRESOURCES, &res) < 0 || res.count_crtcs == 0)
        return -1;

    uint32_t crtc_id = crtc_ids[0];
    for (uint32_t i = 0; i < res.count_connectors && i < 16; i++) {
        struct drm_mode_get_connector c = { .connector_id = conn_ids[i] };
        if (ioctl(drm_fd, DRM_IOCTL_MODE_GETCONNECTOR, &c) == 0 &&
            c.connector_type == DRM_MODE_CONNECTOR_DSI && c.encoder_id) {
            struct drm_mode_get_encoder enc = { .encoder_id = c.encoder_id };
            if (ioctl(drm_fd, DRM_IOCTL_MODE_GETENCODER, &enc) == 0 && enc.crtc_id) {
                crtc_id = enc.crtc_id;
                break;
            }
        }
    }
    *out_crtc = crtc_id;
    return 0;
}

static int backlight_is_zero(void)
{
    char buf[32];
    if (read_first_line("/sys/class/backlight/backlight/actual_brightness", buf, sizeof buf) != 0)
        return 1; /* No backlight node readable; rely on CRTC state */
    return strcmp(buf, "0") == 0;
}

static int display_is_off(int drm_fd, uint32_t crtc_id)
{
    struct drm_mode_crtc actual = { .crtc_id = crtc_id };
    if (ioctl(drm_fd, DRM_IOCTL_MODE_GETCRTC, &actual) != 0)
        return 0;
    if (actual.mode_valid || actual.fb_id)
        return 0;
    int act = query_crtc_active(drm_fd, crtc_id);
    if (act > 0)
        return 0;
    if (!backlight_is_zero())
        return 0;
    return 1;
}

static int enforce_display_off(int drm_fd, uint32_t crtc_id)
{
    silence_leds_and_backlight();
    struct drm_mode_crtc off = { .crtc_id = crtc_id };
    if (ioctl(drm_fd, DRM_IOCTL_MODE_SETCRTC, &off) != 0)
        return -1;
    (void)write_str("/sys/class/backlight/backlight/brightness", "0\n");
    (void)write_str("/sys/class/graphics/fb0/blank", "1\n");
    return display_is_off(drm_fd, crtc_id) ? 0 : -1;
}

static int setup_usb_acm(char *udc_name, size_t udc_sz)
{
    if (mount("configfs", "/sys/kernel/config", "configfs", 0, NULL) && errno != EBUSY)
        return -1;
    mkdir("/sys/kernel/config/usb_gadget/g1", 0755);
    write_str("/sys/kernel/config/usb_gadget/g1/idVendor", "0x1d6b\n");
    write_str("/sys/kernel/config/usb_gadget/g1/idProduct", "0x0104\n");
    write_str("/sys/kernel/config/usb_gadget/g1/bcdDevice", "0x0100\n");
    write_str("/sys/kernel/config/usb_gadget/g1/bcdUSB", "0x0200\n");
    mkdir("/sys/kernel/config/usb_gadget/g1/strings/0x409", 0755);
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/serialnumber", "BERYLLIUM-SCREEN-01\n");
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/manufacturer", "SpectreOS Lab\n");
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/product", "Beryllium Screen Park\n");
    mkdir("/sys/kernel/config/usb_gadget/g1/configs/c.1", 0755);
    mkdir("/sys/kernel/config/usb_gadget/g1/configs/c.1/strings/0x409", 0755);
    write_str("/sys/kernel/config/usb_gadget/g1/configs/c.1/strings/0x409/configuration", "ACM\n");
    mkdir("/sys/kernel/config/usb_gadget/g1/functions/acm.usb0", 0755);
    symlink("/sys/kernel/config/usb_gadget/g1/functions/acm.usb0",
            "/sys/kernel/config/usb_gadget/g1/configs/c.1/acm.usb0");

    udc_name[0] = '\0';
    for (int attempt = 0; attempt < 50 && !udc_name[0]; attempt++) {
        DIR *d = opendir("/sys/class/udc");
        if (d) {
            struct dirent *de;
            while ((de = readdir(d)) != NULL) {
                if (de->d_name[0] != '.') {
                    snprintf(udc_name, udc_sz, "%.63s", de->d_name);
                    break;
                }
            }
            closedir(d);
        }
        if (!udc_name[0]) usleep(100000);
    }
    if (!udc_name[0]) return -1;
    char line[300];
    snprintf(line, sizeof line, "%.256s\n", udc_name);
    return write_str("/sys/kernel/config/usb_gadget/g1/UDC", line);
}

static int udc_configured(const char *udc)
{
    if (!udc[0]) return 0;
    char path[192], state[32];
    snprintf(path, sizeof path, "/sys/class/udc/%.63s/state", udc);
    if (read_first_line(path, state, sizeof state) != 0)
        return 0;
    return strcmp(state, "configured") == 0;
}

static int touch_heartbeat(void)
{
    int fd = open(HEARTBEAT_PATH, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
    if (fd < 0) return -1;
    close(fd);
    return 0;
}

static void run_watchdog(void)
{
    time_t start = time(NULL);
    for (;;) {
        sleep(1);
        struct stat st;
        time_t now = time(NULL);
        if (stat(HEARTBEAT_PATH, &st) != 0) {
            if (now - start >= INITIAL_GRACE_S)
                _exit(0);
        } else {
            if (now - st.st_mtime >= HEARTBEAT_TIMEOUT_S)
                _exit(0);
        }
    }
}

static int run_session(void)
{
    if (!storage_is_isolated())
        return 1;

    silence_leds_and_backlight();

    /* Keep /dev/dri/card0 open as DRM master for the entire session so
     * lastclose()/fbcon cannot re-enable the panel.
     */
    int drm_fd = -1;
    for (int i = 0; i < 50; i++) {
        drm_fd = open("/dev/dri/card0", O_RDWR | O_CLOEXEC);
        if (drm_fd >= 0) break;
        usleep(100000);
    }
    if (drm_fd < 0)
        return 1;

    struct drm_set_client_cap cap = { .capability = DRM_CLIENT_CAP_ATOMIC, .value = 1 };
    (void)ioctl(drm_fd, DRM_IOCTL_SET_CLIENT_CAP, &cap);

    uint32_t crtc_id = 0;
    if (find_dsi_crtc(drm_fd, &crtc_id) != 0) {
        close(drm_fd);
        return 1;
    }
    if (enforce_display_off(drm_fd, crtc_id) != 0) {
        close(drm_fd);
        return 1;
    }

    char udc[64] = {0};
    if (setup_usb_acm(udc, sizeof udc) != 0) {
        close(drm_fd);
        return 1;
    }

    int fd = -1;
    int linked = 0;
    long last_beat = -1;
    char cmd[24];
    unsigned used = 0;

    for (;;) {
        if (!storage_is_isolated())
            break;

        long now = mono_seconds();
        if (!udc_configured(udc)) {
            if (!display_is_off(drm_fd, crtc_id))
                (void)enforce_display_off(drm_fd, crtc_id);
            if (fd >= 0) {
                close(fd);
                fd = -1;
            }
            used = 0;
            usleep(250000);
            continue;
        }

        if (fd < 0) {
            fd = open("/dev/ttyGS0", O_RDWR | O_NONBLOCK | O_NOCTTY | O_CLOEXEC);
            if (fd < 0) {
                usleep(250000);
                continue;
            }
            struct termios tio;
            if (tcgetattr(fd, &tio) == 0) {
                cfmakeraw(&tio);
                (void)tcsetattr(fd, TCSANOW, &tio);
            }
        }

        if (linked && now != last_beat) {
            if (!display_is_off(drm_fd, crtc_id) &&
                enforce_display_off(drm_fd, crtc_id) != 0)
                break;
            if (touch_heartbeat() != 0)
                break;
            last_beat = now;
        }

        struct pollfd p = { .fd = fd, .events = POLLIN, .revents = 0 };
        int pr = poll(&p, 1, 250);
        if (pr == 0 || (pr < 0 && errno == EINTR))
            continue;
        if (pr < 0 || !(p.revents & POLLIN)) {
            close(fd);
            fd = -1;
            used = 0;
            usleep(250000);
            continue;
        }

        char c = 0;
        ssize_t rn = read(fd, &c, 1);
        if (rn <= 0) {
            if (rn < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR))
                continue;
            close(fd);
            fd = -1;
            used = 0;
            usleep(100000);
            continue;
        }
        if (c == '\r')
            continue;
        if (c != '\n') {
            if (used < sizeof(cmd) - 1 && c >= 'A' && c <= 'Z')
                cmd[used++] = c;
            else
                used = sizeof(cmd);
            continue;
        }
        const char *reply = "INVALID";
        if (used < sizeof(cmd)) {
            cmd[used] = '\0';
            if (!strcmp(cmd, "OFF")) {
                if (enforce_display_off(drm_fd, crtc_id) == 0) {
                    reply = "OFF";
                    linked = 1;
                    (void)touch_heartbeat();
                    last_beat = mono_seconds();
                } else {
                    reply = "ERROR";
                }
            } else if (!strcmp(cmd, "STATUS")) {
                reply = display_is_off(drm_fd, crtc_id) ? "OFF" : "ON";
            } else if (!strcmp(cmd, "FASTBOOT")) {
                reply = "FASTBOOT";
            }
        }
        used = 0;

        char line[48];
        int len = snprintf(line, sizeof line, "BERYLLIUM-SCREEN %s\n", reply);
        if (len > 0 && write(fd, line, (size_t)len) != len) {
            close(fd);
            fd = -1;
        } else if (!strcmp(reply, "FASTBOOT")) {
            (void)tcdrain(fd);
            usleep(250000);
            close(fd);
            close(drm_fd);
            return 0;
        } else if (!strcmp(reply, "ERROR")) {
            close(fd);
            close(drm_fd);
            return 1;
        }
    }

    if (fd >= 0) close(fd);
    close(drm_fd);
    return 1;
}

int main(void)
{
    if (getpid() != 1) return 1;
    mount("devtmpfs", "/dev", "devtmpfs", MS_NOSUID, NULL);
    mount("proc", "/proc", "proc", MS_NOSUID | MS_NODEV, NULL);
    mount("sysfs", "/sys", "sysfs", MS_NOSUID | MS_NODEV, NULL);
    mkdir("/run", 0755);
    (void)mount("tmpfs", "/run", "tmpfs", MS_NOSUID | MS_NODEV, "mode=0755");

    /* Immediate early backlight kill before spawning workers */
    silence_leds_and_backlight();

    pid_t watchdog = fork();
    if (watchdog < 0) recover();
    if (watchdog == 0) run_watchdog();

    pid_t worker = fork();
    if (worker < 0) recover();
    if (worker == 0) _exit(run_session());

    for (;;) {
        pid_t pid = wait(NULL);
        if (pid == watchdog || pid == worker || (pid < 0 && errno != EINTR))
            recover();
    }
}
