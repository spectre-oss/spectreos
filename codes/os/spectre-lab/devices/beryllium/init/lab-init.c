// SPDX-License-Identifier: GPL-3.0-only
/* Self-contained static ARM64 PID 1 for Xiaomi Pocophone F1 (beryllium) Lab. */
#define _GNU_SOURCE
#include <dirent.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <linux/reboot.h>
#include <linux/tee.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/klog.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>

int drm_inventory(void);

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

static long long now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long long)ts.tv_sec * 1000LL + ts.tv_nsec / 1000000LL;
}

static int query_crtc_active(int fd, uint32_t crtc)
{
    struct drm_set_client_cap cap = { .capability = DRM_CLIENT_CAP_ATOMIC, .value = 1 };
    if (ioctl(fd, DRM_IOCTL_SET_CLIENT_CAP, &cap)) return -1;
    uint32_t ids[64];
    uint64_t values[64];
    struct drm_mode_obj_get_properties props = {
        .obj_id = crtc, .obj_type = DRM_MODE_OBJECT_CRTC,
        .props_ptr = (uintptr_t)ids, .prop_values_ptr = (uintptr_t)values,
        .count_props = 64,
    };
    if (ioctl(fd, DRM_IOCTL_MODE_OBJ_GETPROPERTIES, &props) || props.count_props > 64)
        return -1;
    for (unsigned i = 0; i < props.count_props; i++) {
        struct drm_mode_get_property p = { .prop_id = ids[i] };
        if (!ioctl(fd, DRM_IOCTL_MODE_GETPROPERTY, &p) &&
            !strncmp(p.name, "ACTIVE", sizeof p.name))
            return values[i] <= 1 ? (int)values[i] : -1;
    }
    return -1;
}

static void test_s2idle_rtc(char *report, size_t sz)
{
    char ebuf[64] = {0};
    long long epoch_before = -1, epoch_after = -1;
    if (read_first_line("/sys/class/rtc/rtc0/since_epoch", ebuf, sizeof ebuf) == 0)
        epoch_before = atoll(ebuf);
    if (epoch_before < 0) {
        snprintf(report, sz, "rtc_epoch=missing s2idle_rc=skipped\n");
        return;
    }
    /* Clear any stale wakealarm, arm +2s alarm, enter s2idle (freeze) before USB setup */
    (void)write_str("/sys/class/rtc/rtc0/wakealarm", "0\n");
    char alarm[64];
    snprintf(alarm, sizeof alarm, "%lld\n", epoch_before + 2);
    int arm_rc = write_str("/sys/class/rtc/rtc0/wakealarm", alarm);
    int arm_err = errno;
    long long t0 = now_ms();
    int s2_rc = -1, s2_err = 0;
    if (arm_rc == 0) {
        s2_rc = write_str("/sys/power/state", "freeze\n");
        s2_err = errno;
    }
    long long elapsed = now_ms() - t0;
    if (read_first_line("/sys/class/rtc/rtc0/since_epoch", ebuf, sizeof ebuf) == 0)
        epoch_after = atoll(ebuf);
    (void)write_str("/sys/class/rtc/rtc0/wakealarm", "0\n");
    snprintf(report, sz,
             "rtc_epoch=%lld wake_arm_rc=%d wake_arm_errno=%d s2idle_rc=%d s2idle_errno=%d s2idle_elapsed_ms=%lld wake_delta_s=%lld\n",
             epoch_before, arm_rc, arm_err, s2_rc, s2_err, elapsed,
             (epoch_after >= 0 ? epoch_after - epoch_before : -1));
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
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/serialnumber", "BERYLLIUM-LAB-01\n");
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/manufacturer", "SpectreOS Lab\n");
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/product", "Beryllium Lab ACM\n");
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

static int drm_show_and_dpms(FILE *out)
{
    int fd = -1;
    for (int i = 0; i < 40; i++) {
        fd = open("/dev/dri/card0", O_RDWR | O_CLOEXEC);
        if (fd >= 0) break;
        usleep(100000);
    }
    if (fd < 0) {
        fprintf(out, "kms_test=no_card0 errno=%d\n", errno);
        return -1;
    }

    uint32_t conn_ids[16] = {0}, crtc_ids[16] = {0};
    struct drm_mode_card_res res = {
        .connector_id_ptr = (uintptr_t)conn_ids, .count_connectors = 16,
        .crtc_id_ptr = (uintptr_t)crtc_ids, .count_crtcs = 16,
    };
    if (ioctl(fd, DRM_IOCTL_MODE_GETRESOURCES, &res) < 0) {
        fprintf(out, "kms_test=getresources_err errno=%d\n", errno);
        close(fd);
        return -1;
    }

    uint32_t conn_id = 0, crtc_id = res.count_crtcs ? crtc_ids[0] : 0;
    struct drm_mode_modeinfo mode = {0};
    int have_mode = 0;
    for (uint32_t i = 0; i < res.count_connectors && i < 16; i++) {
        struct drm_mode_modeinfo modes[16];
        struct drm_mode_get_connector c = {
            .connector_id = conn_ids[i],
            .count_modes = 16,
            .modes_ptr = (uintptr_t)modes,
        };
        if (ioctl(fd, DRM_IOCTL_MODE_GETCONNECTOR, &c) == 0 &&
            c.connector_type == DRM_MODE_CONNECTOR_DSI && c.count_modes > 0) {
            conn_id = conn_ids[i];
            mode = modes[0];
            have_mode = 1;
            if (c.encoder_id) {
                struct drm_mode_get_encoder enc = { .encoder_id = c.encoder_id };
                if (ioctl(fd, DRM_IOCTL_MODE_GETENCODER, &enc) == 0 && enc.crtc_id)
                    crtc_id = enc.crtc_id;
            }
            break;
        }
    }
    if (!have_mode || !crtc_id) {
        fprintf(out, "kms_test=no_dsi_mode conn=%u crtc=%u\n", conn_id, crtc_id);
        close(fd);
        return -1;
    }

    struct drm_mode_create_dumb creq = {
        .width = mode.hdisplay, .height = mode.vdisplay, .bpp = 32,
    };
    if (ioctl(fd, DRM_IOCTL_MODE_CREATE_DUMB, &creq) < 0) {
        fprintf(out, "kms_test=create_dumb_err errno=%d\n", errno);
        close(fd);
        return -1;
    }
    struct drm_mode_fb_cmd fb = {
        .width = creq.width, .height = creq.height,
        .pitch = creq.pitch, .bpp = 32, .depth = 24, .handle = creq.handle,
    };
    if (ioctl(fd, DRM_IOCTL_MODE_ADDFB, &fb) < 0) {
        fprintf(out, "kms_test=addfb_err errno=%d\n", errno);
        close(fd);
        return -1;
    }
    struct drm_mode_map_dumb mreq = { .handle = creq.handle };
    if (ioctl(fd, DRM_IOCTL_MODE_MAP_DUMB, &mreq) < 0) {
        fprintf(out, "kms_test=map_dumb_err errno=%d\n", errno);
        close(fd);
        return -1;
    }
    uint32_t *pix = mmap(NULL, creq.size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, mreq.offset);
    if (pix == MAP_FAILED) {
        fprintf(out, "kms_test=mmap_err errno=%d\n", errno);
        close(fd);
        return -1;
    }

    size_t total = creq.size / 4;
    /* Frame A: Cyan */
    for (size_t p = 0; p < total; p++) pix[p] = 0xFF00B4D8u;
    struct drm_mode_crtc set = {
        .set_connectors_ptr = (uintptr_t)&conn_id,
        .count_connectors = 1,
        .crtc_id = crtc_id,
        .fb_id = fb.fb_id,
        .mode_valid = 1,
        .mode = mode,
    };
    int rc = ioctl(fd, DRM_IOCTL_MODE_SETCRTC, &set);
    fprintf(out, "kms_frame_a_cyan=rc:%d mode:%ux%u@%u crtc:%u fb:%u\n",
            rc, mode.hdisplay, mode.vdisplay, mode.vrefresh, crtc_id, fb.fb_id);

    /* WLED backlight ramp test */
    const int steps[] = { 512, 2047, 3500, 2047 };
    for (int i = 0; i < 4; i++) {
        char req[16], act[32] = "err";
        snprintf(req, sizeof req, "%d\n", steps[i]);
        int wrc = write_str("/sys/class/backlight/backlight/brightness", req);
        usleep(120000);
        if (wrc == 0)
            (void)read_first_line("/sys/class/backlight/backlight/actual_brightness", act, sizeof act);
        fprintf(out, "wled_step=%d:%s rc=%d\n", steps[i], act, wrc);
    }

    /* DPMS blank check */
    struct drm_mode_crtc blank = { .crtc_id = crtc_id };
    int off_rc = ioctl(fd, DRM_IOCTL_MODE_SETCRTC, &blank);
    usleep(300000);
    int off_act = query_crtc_active(fd, crtc_id);
    fprintf(out, "dpms_off_rc=%d dpms_off_active=%d\n", off_rc, off_act);

    /* Frame B: Amber (restore display) */
    for (size_t p = 0; p < total; p++) pix[p] = 0xFFF77F00u;
    rc = ioctl(fd, DRM_IOCTL_MODE_SETCRTC, &set);
    usleep(200000);
    int on_act = query_crtc_active(fd, crtc_id);
    fprintf(out, "kms_frame_b_amber=rc:%d mode:%ux%u@%u crtc:%u fb:%u\n",
            rc, mode.hdisplay, mode.vdisplay, mode.vrefresh, crtc_id, fb.fb_id);
    fprintf(out, "dpms_on_rc=%d dpms_on_active=%d\n", rc, on_act);
    fflush(out);

    munmap(pix, creq.size);
    close(fd);
    return 0;
}

static void list_dir_attr(FILE *out, const char *label, const char *dir, const char *attr)
{
    DIR *d = opendir(dir);
    if (!d) {
        fprintf(out, "%s=none\n", label);
        return;
    }
    struct dirent *de;
    while ((de = readdir(d)) != NULL) {
        if (de->d_name[0] == '.') continue;
        char path[512], val[256];
        if (attr) {
            snprintf(path, sizeof path, "%.128s/%.255s/%.64s", dir, de->d_name, attr);
            if (read_first_line(path, val, sizeof val) == 0)
                fprintf(out, "%s=%s:%s\n", label, de->d_name, val);
        } else {
            fprintf(out, "%s=%s\n", label, de->d_name);
        }
    }
    closedir(d);
}

static void emit_cpufreq_details(FILE *out)
{
    const char *policies[] = { "policy0", "policy4" };
    const char *attrs[] = { "scaling_governor", "scaling_min_freq", "scaling_max_freq",
                            "cpuinfo_cur_freq", "scaling_cur_freq", "scaling_available_frequencies" };
    for (int i = 0; i < 2; i++) {
        for (int j = 0; j < 6; j++) {
            char path[256], val[512];
            snprintf(path, sizeof path, "/sys/devices/system/cpu/cpufreq/%s/%s", policies[i], attrs[j]);
            if (read_first_line(path, val, sizeof val) == 0)
                fprintf(out, "cpufreq_%s_%s=%s\n", policies[i], attrs[j], val);
        }
    }
}

static void emit_thermal_summary(FILE *out)
{
    DIR *d = opendir("/sys/class/thermal");
    if (!d) {
        fprintf(out, "thermal_count=0\n");
        return;
    }
    int count = 0;
    struct dirent *de;
    while ((de = readdir(d)) != NULL) {
        if (strncmp(de->d_name, "thermal_zone", 12)) continue;
        char ptype[128], ptemp[128], tname[64] = "", tval[32] = "";
        snprintf(ptype, sizeof ptype, "/sys/class/thermal/%.64s/type", de->d_name);
        snprintf(ptemp, sizeof ptemp, "/sys/class/thermal/%.64s/temp", de->d_name);
        if (read_first_line(ptype, tname, sizeof tname) == 0 &&
            read_first_line(ptemp, tval, sizeof tval) == 0) {
            count++;
            if (!strncmp(tname, "cpu0", 4) || !strncmp(tname, "cpu4", 4) ||
                !strncmp(tname, "cpu7", 4) || !strncmp(tname, "gpu-", 4) ||
                !strncmp(tname, "pm8998", 6))
                fprintf(out, "thermal_sample=%s:%s\n", tname, tval);
        }
    }
    closedir(d);
    fprintf(out, "thermal_zone_count=%d\n", count);
}

static void emit_hwrng_crypto_zram_wdt(FILE *out)
{
    /* HWRNG */
    int rfd = open("/dev/hwrng", O_RDONLY | O_CLOEXEC | O_NONBLOCK);
    if (rfd >= 0) {
        uint8_t rb[32] = {0};
        ssize_t n = read(rfd, rb, sizeof rb);
        close(rfd);
        int nz = 0;
        for (ssize_t i = 0; i < n; i++) if (rb[i]) nz++;
        fprintf(out, "hwrng_ok=%s bytes=%zd hex=%02x%02x%02x%02x%02x%02x%02x%02x\n",
                (n == 32 && nz > 0) ? "yes" : "no", n,
                rb[0], rb[1], rb[2], rb[3], rb[4], rb[5], rb[6], rb[7]);
    } else {
        fprintf(out, "hwrng_ok=missing errno=%d\n", errno);
    }

    /* /proc/crypto summary (arm64 CE + qce count) */
    FILE *cf = fopen("/proc/crypto", "r");
    int ce_cnt = 0, qce_cnt = 0, zstd_cnt = 0;
    if (cf) {
        char line[256];
        while (fgets(line, sizeof line, cf)) {
            if (strstr(line, "driver") && strstr(line, "ce")) ce_cnt++;
            if (strstr(line, "driver") && strstr(line, "qce")) qce_cnt++;
            if (strstr(line, "driver") && strstr(line, "zstd")) zstd_cnt++;
        }
        fclose(cf);
    }
    fprintf(out, "crypto_ce=%d crypto_qce=%d crypto_zstd=%d\n", ce_cnt, qce_cnt, zstd_cnt);

    /* ZRAM */
    struct stat st;
    char zalg[256] = "missing";
    int zdev = (stat("/dev/zram0", &st) == 0);
    if (zdev) (void)read_first_line("/sys/block/zram0/comp_algorithm", zalg, sizeof zalg);
    fprintf(out, "zram_dev=%d zram_alg=%s\n", zdev, zalg);

    /* Watchdog node check (stat only, never open so we don't arm HW WDT) */
    fprintf(out, "watchdog0_present=%d\n", stat("/dev/watchdog0", &st) == 0);
}

static void emit_iio(FILE *out)
{
    DIR *d = opendir("/sys/bus/iio/devices");
    if (!d) {
        fprintf(out, "iio=none\n");
        return;
    }
    struct dirent *de;
    while ((de = readdir(d)) != NULL) {
        if (strncmp(de->d_name, "iio:device", 10)) continue;
        char path[256], name[128] = "unknown";
        snprintf(path, sizeof path, "/sys/bus/iio/devices/%.64s/name", de->d_name);
        (void)read_first_line(path, name, sizeof name);
        fprintf(out, "iio=%s:%s\n", de->d_name, name);
        char sub[256];
        snprintf(sub, sizeof sub, "/sys/bus/iio/devices/%.64s", de->d_name);
        DIR *sd = opendir(sub);
        int samples = 0;
        if (sd) {
            struct dirent *sde;
            while ((sde = readdir(sd)) != NULL && samples < 3) {
                if (!strncmp(sde->d_name, "in_", 3) &&
                    (strstr(sde->d_name, "_input") || strstr(sde->d_name, "_raw"))) {
                    char sp[512], sv[64];
                    snprintf(sp, sizeof sp, "%.128s/%.255s", sub, sde->d_name);
                    if (read_first_line(sp, sv, sizeof sv) == 0) {
                        fprintf(out, "iio_sample=%s/%s:%s\n", de->d_name, sde->d_name, sv);
                        samples++;
                    }
                }
            }
            closedir(sd);
        }
    }
    closedir(d);
}

static void emit_input_caps(FILE *out)
{
    for (int i = 0; i < 16; i++) {
        char path[64], name[128] = "unknown";
        snprintf(path, sizeof path, "/dev/input/event%d", i);
        int fd = open(path, O_RDONLY | O_CLOEXEC | O_NONBLOCK);
        if (fd < 0) continue;
        ioctl(fd, EVIOCGNAME(sizeof name), name);
        unsigned long evbits = 0;
        ioctl(fd, EVIOCGBIT(0, sizeof evbits), &evbits);
        int has_key = !!(evbits & (1UL << EV_KEY));
        int has_abs = !!(evbits & (1UL << EV_ABS));
        int has_ff  = !!(evbits & (1UL << EV_FF));
        int mt_x = -1, mt_y = -1;
        if (has_abs) {
            struct input_absinfo ai;
            if (ioctl(fd, EVIOCGABS(ABS_MT_POSITION_X), &ai) == 0) mt_x = ai.maximum;
            if (ioctl(fd, EVIOCGABS(ABS_MT_POSITION_Y), &ai) == 0) mt_y = ai.maximum;
        }
        fprintf(out, "input_cap=event%d:%s key=%d abs=%d ff=%d mt_max=%dx%d\n",
                i, name, has_key, has_abs, has_ff, mt_x, mt_y);
        close(fd);
    }
}

static void run_helper_capture(FILE *out, const char *path)
{
    struct stat st;
    if (stat(path, &st) != 0) return;
    int pfd[2];
    if (pipe(pfd) != 0) return;
    pid_t pid = fork();
    if (pid == 0) {
        close(pfd[0]);
        dup2(pfd[1], 1);
        dup2(pfd[1], 2);
        close(pfd[1]);
        alarm(12);
        execl(path, path, (char *)NULL);
        _exit(127);
    }
    close(pfd[1]);
    char rbuf[4096];
    ssize_t n;
    while ((n = read(pfd[0], rbuf, sizeof rbuf)) > 0)
        fwrite(rbuf, 1, (size_t)n, out);
    close(pfd[0]);
    if (pid > 0) {
        int status = 0;
        (void)waitpid(pid, &status, 0);
        fprintf(out, "helper_exit=%s status=%d\n", path,
                WIFEXITED(status) ? WEXITSTATUS(status) : -WTERMSIG(status));
    }
}

static void emit_tee_version(FILE *out)
{
    int fd = open("/dev/tee0", O_RDWR | O_CLOEXEC);
    if (fd < 0) {
        fprintf(out, "tee_version=open_err errno=%d\n", errno);
        return;
    }
    struct tee_ioctl_version_data v = {0};
    int rc = ioctl(fd, TEE_IOC_VERSION, &v);
    if (rc == 0)
        fprintf(out, "tee_version=impl:%u impl_caps:0x%x gen_caps:0x%x\n",
                v.impl_id, v.impl_caps, v.gen_caps);
    else
        fprintf(out, "tee_version=ioctl_err rc=%d errno=%d\n", rc, errno);
    close(fd);
}

static void emit_storage_check(FILE *out)
{
    DIR *d = opendir("/dev");
    int blk_count = 0;
    if (d) {
        struct dirent *de;
        while ((de = readdir(d)) != NULL) {
            if (!strncmp(de->d_name, "sd", 2) || !strncmp(de->d_name, "mmcblk", 6)) {
                fprintf(out, "storage_unexpected=/dev/%s\n", de->d_name);
                blk_count++;
            }
        }
        closedir(d);
    }
    fprintf(out, "storage_isolated=%s count=%d\n", blk_count == 0 ? "yes" : "no", blk_count);
}

static void emit_kmsg(FILE *out)
{
    int sz = klogctl(10, NULL, 0);
    if (sz <= 0 || sz > 2 * 1024 * 1024) sz = 262144;
    char *buf = malloc((size_t)sz + 1);
    if (!buf) return;
    int n = klogctl(3, buf, sz);
    fprintf(out, "KMSG_BEGIN bytes=%d\n", n > 0 ? n : 0);
    if (n > 0) fwrite(buf, 1, (size_t)n, out);
    fprintf(out, "\nKMSG_END\n");
    free(buf);
}

static void emit_payload(FILE *out)
{
    fprintf(out, "PAYLOAD_BEGIN raw_bytes=65536\n");
    uint32_t state = 0x53504631u; /* "SPF1" */
    char line[130];
    static const char hex[] = "0123456789abcdef";
    for (int row = 0; row < 1024; row++) {
        for (int col = 0; col < 64; col++) {
            state = state * 1664525u + 1013904223u;
            uint8_t b = (uint8_t)(state >> 24);
            line[col * 2] = hex[b >> 4];
            line[col * 2 + 1] = hex[b & 0xf];
        }
        line[128] = '\n';
        fwrite(line, 1, 129, out);
    }
    fprintf(out, "PAYLOAD_END\n");
}

int main(void)
{
    if (getpid() != 1) return 1;
    mount("devtmpfs", "/dev", "devtmpfs", MS_NOSUID, NULL);
    mount("proc", "/proc", "proc", MS_NOSUID | MS_NODEV, NULL);
    mount("sysfs", "/sys", "sysfs", MS_NOSUID | MS_NODEV, NULL);

    /* Independent 45s watchdog guarantees return to Fastboot even on USB hang. */
    pid_t timer = fork();
    if (timer < 0) recover();
    if (timer == 0) {
        sleep(45);
        _exit(0);
    }

    pid_t worker = fork();
    if (worker < 0) recover();
    if (worker == 0) {
        /* Test RTC wakealarm + s2idle BEFORE bringing up USB CDC-ACM gadget. */
        char s2_report[256] = "s2idle=not_run\n";
        sleep(1);
        test_s2idle_rtc(s2_report, sizeof s2_report);

        char udc[64];
        int acm_rc = setup_usb_acm(udc, sizeof udc);

        int fd = -1;
        for (int i = 0; i < 120 && fd < 0; i++) {
            fd = open("/dev/ttyGS0", O_RDWR | O_NOCTTY | O_NONBLOCK);
            if (fd < 0) usleep(100000);
        }
        FILE *out = stdout;
        if (fd >= 0) {
            int flags = fcntl(fd, F_GETFL, 0);
            fcntl(fd, F_SETFL, flags & ~O_NONBLOCK);
            struct termios tio;
            if (tcgetattr(fd, &tio) == 0) {
                cfmakeraw(&tio);
                tcsetattr(fd, TCSANOW, &tio);
            }
            struct pollfd pfd = { .fd = fd, .events = POLLIN };
            int prc = poll(&pfd, 1, 12000);
            if (prc > 0) {
                char ch;
                (void)read(fd, &ch, 1);
            }
            out = fdopen(fd, "w");
            if (!out) out = stdout;
        }

        fprintf(out, "SPECTRE_BERYLLIUM_LAB_BEGIN\n");
        fprintf(out, "acm_setup_rc=%d udc=%s\n", acm_rc, udc);

        struct utsname u;
        if (uname(&u) == 0)
            fprintf(out, "uname=%s %s %s\n", u.sysname, u.release, u.machine);

        char buf[512];
        if (read_first_line("/proc/sys/kernel/tainted", buf, sizeof buf) == 0)
            fprintf(out, "kernel_tainted=%s\n", buf);
        if (read_first_line("/sys/firmware/devicetree/base/model", buf, sizeof buf) == 0)
            fprintf(out, "dt_model=%s\n", buf);
        if (read_first_line("/proc/cmdline", buf, sizeof buf) == 0)
            fprintf(out, "cmdline=%s\n", buf);
        if (read_first_line("/proc/meminfo", buf, sizeof buf) == 0)
            fprintf(out, "meminfo=%s\n", buf);

        fputs(s2_report, out);
        emit_storage_check(out);

        fflush(out);
        int saved_stdout = dup(1);
        if (out != stdout) dup2(fileno(out), 1);
        drm_inventory();
        fflush(stdout);
        if (out != stdout && saved_stdout >= 0) dup2(saved_stdout, 1);
        if (saved_stdout >= 0) close(saved_stdout);

        drm_show_and_dpms(out);

        list_dir_attr(out, "backlight", "/sys/class/backlight", "actual_brightness");
        list_dir_attr(out, "backlight_max", "/sys/class/backlight", "max_brightness");
        emit_cpufreq_details(out);
        emit_thermal_summary(out);
        emit_hwrng_crypto_zram_wdt(out);
        emit_iio(out);
        emit_input_caps(out);
        emit_tee_version(out);
        fflush(out);
        run_helper_capture(out, "/bin/cam-probe");
        run_helper_capture(out, "/bin/fw-probe");

        list_dir_attr(out, "i2c", "/sys/bus/i2c/devices", "name");
        list_dir_attr(out, "power_type", "/sys/class/power_supply", "type");
        list_dir_attr(out, "power_status", "/sys/class/power_supply", "status");
        list_dir_attr(out, "power_volt", "/sys/class/power_supply", "voltage_now");
        list_dir_attr(out, "power_cap", "/sys/class/power_supply", "capacity");
        list_dir_attr(out, "v4l2", "/sys/class/video4linux", "name");
        list_dir_attr(out, "media", "/sys/bus/media/devices", "model");
        list_dir_attr(out, "leds", "/sys/class/leds", "max_brightness");
        list_dir_attr(out, "sound", "/sys/class/sound", NULL);
        list_dir_attr(out, "bluetooth", "/sys/class/bluetooth", NULL);
        list_dir_attr(out, "tee", "/sys/class/tee", NULL);
        list_dir_attr(out, "soc", "/sys/bus/soc/devices", "machine");
        list_dir_attr(out, "soc_id", "/sys/bus/soc/devices", "soc_id");
        list_dir_attr(out, "ath10k_drv", "/sys/bus/platform/drivers/ath10k_snoc", NULL);
        list_dir_attr(out, "camss_drv", "/sys/bus/platform/drivers/qcom-camss", NULL);
        list_dir_attr(out, "venus_drv", "/sys/bus/platform/drivers/qcom-venus", NULL);

        emit_payload(out);
        emit_kmsg(out);

        fprintf(out, "SPECTRE_BERYLLIUM_LAB_END\n");
        fflush(out);
        if (fd >= 0) tcdrain(fd);
        sleep(1);
        _exit(0);
    }

    for (;;) {
        pid_t pid = wait(NULL);
        if (pid == timer || pid == worker || (pid < 0 && errno != EINTR))
            recover();
    }
}
