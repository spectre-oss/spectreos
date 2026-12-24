// SPDX-License-Identifier: GPL-2.0-only
/* Live read-only Fingerprint hardware + TrustZone probe for Poco F1 (beryllium).
 * Modeled on codes/os/spectre-nix/devices/poco-f1/hardware/fingerprint/gfber-identify.c
 * and diagnostics/gatekeeper-preflight.c.
 *
 * Performs:
 *  1. QSEECOM TEE version check (/dev/tee0, impl_id == 5)
 *  2. Read-only TrustZone keymaster64 KM_GET_VERSION (0x200) check
 *  3. Goodix TLMM GPIO check (PWR=94, RST=37, IRQ=121 on "3400000.pinctrl")
 *  4. Automatic gfdip TA DETECT_SENSOR (1000) + INIT (1001) if gfdip.mdt is available
 *     or already resident (never prints OTP contents; always drops PWR/RST on exit).
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/gpio.h>
#include <linux/tee.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

struct shared {
    int fd;
    int id;
    void *ptr;
};

static struct shared alloc_shm(int tee)
{
    struct tee_ioctl_shm_alloc_data a = { .size = 4096 };
    struct shared m = { .fd = -1, .id = 0, .ptr = MAP_FAILED };
    m.fd = ioctl(tee, TEE_IOC_SHM_ALLOC, &a);
    if (m.fd < 0) return m;
    m.id = a.id;
    m.ptr = mmap(NULL, 4096, PROT_READ | PROT_WRITE, MAP_SHARED, m.fd, 0);
    return m;
}

static void free_shm(struct shared *m)
{
    if (m->ptr != MAP_FAILED) munmap(m->ptr, 4096);
    if (m->fd >= 0) close(m->fd);
    m->fd = -1;
    m->ptr = MAP_FAILED;
}

static int open_ta_session(int fd, struct shared *m, const char *name, uint32_t *sid, uint32_t *ret_code)
{
    struct {
        struct tee_ioctl_open_session_arg a;
        struct tee_ioctl_param p;
    } r;
    memset(&r, 0, sizeof r);
    size_t nlen = strlen(name) + 1;
    if (nlen > 64) return -1;
    memset(m->ptr, 0, 64);
    memcpy(m->ptr, name, nlen);
    r.a.num_params = 1;
    r.p.attr = TEE_IOCTL_PARAM_ATTR_TYPE_MEMREF_INPUT;
    r.p.b = nlen;
    r.p.c = m->id;
    struct tee_ioctl_buf_data b = { .buf_ptr = (uintptr_t)&r, .buf_len = sizeof r };
    if (ioctl(fd, TEE_IOC_OPEN_SESSION, &b) < 0) return -1;
    if (ret_code) *ret_code = r.a.ret;
    if (r.a.ret) { errno = EPROTO; return -1; }
    *sid = r.a.session;
    return 0;
}

static void close_ta_session(int fd, uint32_t sid)
{
    struct tee_ioctl_close_session_arg a = { .session = sid };
    (void)ioctl(fd, TEE_IOC_CLOSE_SESSION, &a);
}

static int invoke_gf_class1(int tee, uint32_t ts, struct shared m, struct shared payload,
                            unsigned command, unsigned size, uint32_t *vendor_status_out)
{
    memset(m.ptr, 0, 4096);
    uint32_t *req = m.ptr;
    req[0] = command - 999;
    req[1] = 1;
    req[4] = command;
    req[6] = size;
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    uint64_t ms = ((uint64_t)now.tv_sec % 86400) * 1000 + (uint64_t)now.tv_nsec / 1000000;
    memcpy((char *)m.ptr + 8, &ms, sizeof ms);

    struct {
        struct tee_ioctl_invoke_arg a;
        struct tee_ioctl_param p[4];
    } call;
    memset(&call, 0, sizeof call);
    call.a.session = ts;
    call.a.num_params = 4;
    call.p[0].attr = TEE_IOCTL_PARAM_ATTR_TYPE_MEMREF_INPUT;
    call.p[0].b = 64;
    call.p[0].c = m.id;
    call.p[1].attr = TEE_IOCTL_PARAM_ATTR_TYPE_MEMREF_OUTPUT;
    call.p[1].a = 64;
    call.p[1].b = 64;
    call.p[1].c = m.id;
    call.p[2].attr = TEE_IOCTL_PARAM_ATTR_TYPE_VALUE_INPUT;
    call.p[2].a = 20;
    call.p[2].b = 4;
    call.p[3].attr = TEE_IOCTL_PARAM_ATTR_TYPE_MEMREF_INOUT;
    call.p[3].b = size;
    call.p[3].c = payload.id;

    struct tee_ioctl_buf_data b = { .buf_ptr = (uintptr_t)&call, .buf_len = sizeof call };
    if (ioctl(tee, TEE_IOC_INVOKE, &b) < 0) return -1;
    uint32_t vs = 0;
    memcpy(&vs, (char *)m.ptr + 64, sizeof vs);
    if (vendor_status_out) *vendor_status_out = vs;
    return (call.a.ret || vs) ? -1 : 0;
}

static int find_tlmm_gpiochip(char *out_path, size_t sz)
{
    for (int i = 0; i < 8; i++) {
        char p[40];
        snprintf(p, sizeof p, "/dev/gpiochip%d", i);
        int fd = open(p, O_RDONLY | O_CLOEXEC);
        if (fd < 0) continue;
        struct gpiochip_info ci;
        memset(&ci, 0, sizeof ci);
        if (ioctl(fd, GPIO_GET_CHIPINFO_IOCTL, &ci) == 0 &&
            strcmp(ci.label, "3400000.pinctrl") == 0) {
            if (out_path && sz) snprintf(out_path, sz, "%s", p);
            return fd;
        }
        close(fd);
    }
    return -1;
}

static int gpio_req_line(int chip, unsigned offset, int output)
{
    struct gpio_v2_line_request r;
    memset(&r, 0, sizeof r);
    r.offsets[0] = offset;
    r.num_lines = 1;
    strcpy(r.consumer, "fp-probe");
    r.config.flags = output ? GPIO_V2_LINE_FLAG_OUTPUT : GPIO_V2_LINE_FLAG_INPUT;
    if (ioctl(chip, GPIO_V2_GET_LINE_IOCTL, &r) < 0) return -1;
    return r.fd;
}

static int gpio_set(int fd, int val)
{
    struct gpio_v2_line_values v = { .mask = 1, .bits = val ? 1 : 0 };
    return ioctl(fd, GPIO_V2_LINE_SET_VALUES_IOCTL, &v);
}

static int gpio_get(int fd)
{
    struct gpio_v2_line_values v = { .mask = 1, .bits = 0 };
    if (ioctl(fd, GPIO_V2_LINE_GET_VALUES_IOCTL, &v) < 0) return -1;
    return (int)(v.bits & 1);
}

static void update_report_kv(const char *tee_s, const char *km_s,
                             const char *gpio_s, const char *sensor_s,
                             const char *last_s)
{
    FILE *in = fopen("/tmp/report", "r");
    FILE *out = fopen("/tmp/report.tmp", "w");
    if (!out) {
        if (in) fclose(in);
        return;
    }
    int inserted = 0;
    char ln[512];
    if (in) {
        while (fgets(ln, sizeof ln, in)) {
            if (!strncmp(ln, "fp_tee=", 7) ||
                !strncmp(ln, "fp_km=", 6) ||
                !strncmp(ln, "fp_gpio=", 8) ||
                !strncmp(ln, "fp_sensor=", 10) ||
                !strncmp(ln, "fp_last=", 8))
                continue;
            if (!strcmp(ln, "SPECTRE_LAB_INVENTORY_END\n") && !inserted) {
                fprintf(out, "fp_tee=%s\n", tee_s);
                fprintf(out, "fp_km=%s\n", km_s);
                fprintf(out, "fp_gpio=%s\n", gpio_s);
                fprintf(out, "fp_sensor=%s\n", sensor_s);
                fprintf(out, "fp_last=%s\n", last_s);
                inserted = 1;
            }
            fputs(ln, out);
        }
        fclose(in);
    }
    if (!inserted) {
        fprintf(out, "fp_tee=%s\n", tee_s);
        fprintf(out, "fp_km=%s\n", km_s);
        fprintf(out, "fp_gpio=%s\n", gpio_s);
        fprintf(out, "fp_sensor=%s\n", sensor_s);
        fprintf(out, "fp_last=%s\n", last_s);
    }
    fclose(out);
    (void)rename("/tmp/report.tmp", "/tmp/report");
}

static void save_fp_result(const char *tee_s, const char *km_s,
                           const char *gpio_s, const char *sensor_s,
                           const char *last_s)
{
    FILE *f = fopen("/tmp/fp-result", "w");
    if (f) {
        fprintf(f, "fp_tee=%s\n", tee_s);
        fprintf(f, "fp_km=%s\n", km_s);
        fprintf(f, "fp_gpio=%s\n", gpio_s);
        fprintf(f, "fp_sensor=%s\n", sensor_s);
        fprintf(f, "fp_last=%s\n", last_s);
        fclose(f);
    }
    update_report_kv(tee_s, km_s, gpio_s, sensor_s, last_s);
}

int main(void)
{
    int loader = -1, tee = -1, chip = -1, pwr = -1, rst = -1, irq = -1;
    int km_opened = 0, gf_loaded = 0, gf_opened = 0;
    uint32_t km_sid = 0, ls = 0, ts = 0;
    struct shared lm = { .fd = -1, .ptr = MAP_FAILED };
    struct shared m = { .fd = -1, .ptr = MAP_FAILED };
    struct shared payload = { .fd = -1, .ptr = MAP_FAILED };

    char tee_s[96] = "missing";
    char km_s[96] = "not checked";
    char gpio_s[96] = "missing";
    char sensor_s[96] = "gfdip.mdt absent";
    char summary[200] = "";
    int rc = 1;
    int km_ver = -1, gpio_ok = 0, irq_val = -1;

    tee = open("/dev/tee0", O_RDWR | O_CLOEXEC);
    loader = open("/dev/teepriv0", O_RDWR | O_CLOEXEC);
    if (tee < 0) {
        snprintf(tee_s, sizeof tee_s, "missing errno=%d", errno);
        snprintf(summary, sizeof summary, "FP_ERR tee_open errno=%d", errno);
        goto out;
    }

    struct tee_ioctl_version_data v;
    memset(&v, 0, sizeof v);
    if (ioctl(tee, TEE_IOC_VERSION, &v) < 0 || v.impl_id != 5) {
        snprintf(tee_s, sizeof tee_s, "unexpected impl=%u", v.impl_id);
        snprintf(summary, sizeof summary, "FP_ERR tee_version impl=%u", v.impl_id);
        goto out;
    }
    snprintf(tee_s, sizeof tee_s, "impl:%u caps:0x%x/0x%x (ok)",
             v.impl_id, v.impl_caps, v.gen_caps);

    m = alloc_shm(tee);
    payload = alloc_shm(tee);
    if (loader >= 0) lm = alloc_shm(loader);
    if (m.ptr == MAP_FAILED || payload.ptr == MAP_FAILED) {
        snprintf(summary, sizeof summary, "FP_ERR shm_alloc errno=%d", errno);
        goto out;
    }

    /* 1. Read-only TrustZone keymaster64 KM_GET_VERSION (0x200) check */
    uint32_t ret_code = 0;
    if (open_ta_session(tee, &m, "keymaster64", &km_sid, &ret_code) == 0) {
        km_opened = 1;
        memset(m.ptr, 0, 4096);
        uint32_t *q = m.ptr;
        uint32_t *a = (uint32_t *)((char *)m.ptr + 2048);
        q[0] = 0x200;
        struct {
            struct tee_ioctl_invoke_arg a;
            struct tee_ioctl_param p[2];
        } call;
        memset(&call, 0, sizeof call);
        call.a.session = km_sid;
        call.a.num_params = 2;
        call.p[0].attr = TEE_IOCTL_PARAM_ATTR_TYPE_MEMREF_INPUT;
        call.p[0].b = 4;
        call.p[0].c = m.id;
        call.p[1].attr = TEE_IOCTL_PARAM_ATTR_TYPE_MEMREF_OUTPUT;
        call.p[1].a = 2048;
        call.p[1].b = 256;
        call.p[1].c = m.id;
        struct tee_ioctl_buf_data b = { .buf_ptr = (uintptr_t)&call, .buf_len = sizeof call };
        if (ioctl(tee, TEE_IOC_INVOKE, &b) == 0 && call.a.ret == 0) {
            int32_t km_status = (int32_t)a[0];
            if (km_status == 0) {
                km_ver = (int)a[1];
                snprintf(km_s, sizeof km_s, "keymaster64 v%d (ok)", km_ver);
            } else {
                snprintf(km_s, sizeof km_s, "status=%d", km_status);
            }
        } else {
            snprintf(km_s, sizeof km_s, "invoke_err ret=%u errno=%d", call.a.ret, errno);
        }
        close_ta_session(tee, km_sid);
        km_opened = 0;
    } else {
        snprintf(km_s, sizeof km_s, "open_err ret=%u errno=%d", ret_code, errno);
    }

    /* 2. Live Goodix TLMM GPIO check (PWR=94, RST=37, IRQ=121 on 3400000.pinctrl) */
    char chip_path[40] = {0};
    chip = find_tlmm_gpiochip(chip_path, sizeof chip_path);
    if (chip >= 0) {
        irq = gpio_req_line(chip, 121, 0);
        rst = gpio_req_line(chip, 37, 1);
        pwr = gpio_req_line(chip, 94, 1);
        if (irq >= 0 && rst >= 0 && pwr >= 0) {
            if (gpio_set(pwr, 1) == 0) {
                usleep(10000);
                if (gpio_set(rst, 1) == 0) {
                    usleep(10000);
                    irq_val = gpio_get(irq);
                    gpio_ok = 1;
                    snprintf(gpio_s, sizeof gpio_s, "PWR94/RST37 ok IRQ121=%d", irq_val);
                } else {
                    snprintf(gpio_s, sizeof gpio_s, "RST37 set err=%d", errno);
                }
            } else {
                snprintf(gpio_s, sizeof gpio_s, "PWR94 set err=%d", errno);
            }
        } else {
            snprintf(gpio_s, sizeof gpio_s, "req err=%d (%s)", errno, chip_path);
        }
    } else {
        snprintf(gpio_s, sizeof gpio_s, "3400000.pinctrl missing");
    }

    /* 3. Automatic gfdip TA detect/init if blob is present or resident */
    if (loader >= 0 && lm.ptr != MAP_FAILED) {
        if (open_ta_session(loader, &lm, "gfdip", &ls, &ret_code) == 0) {
            gf_loaded = 1;
        } else if (errno == EINVAL) {
            usleep(50000);
            if (open_ta_session(loader, &lm, "gfdip", &ls, &ret_code) == 0)
                gf_loaded = 1;
        }
    }
    int load_errno = errno;

    if (open_ta_session(tee, &m, "gfdip", &ts, &ret_code) == 0) {
        gf_opened = 1;
        if (gpio_ok) {
            uint32_t vs = 0;
            memset(payload.ptr, 0, 4096);
            int d_rc = invoke_gf_class1(tee, ts, m, payload, 1000, 356, &vs);
            if (d_rc == 0) {
                memset(payload.ptr, 0, 4096);
                int i_rc = invoke_gf_class1(tee, ts, m, payload, 1001, 168, &vs);
                if (i_rc == 0) {
                    uint32_t rows = 0, cols = 0, otp_size = 0;
                    unsigned nonzero = 0;
                    memcpy(&rows, (char *)payload.ptr + 100, 4);
                    memcpy(&cols, (char *)payload.ptr + 104, 4);
                    memcpy(&otp_size, (char *)payload.ptr + 164, 4);
                    for (unsigned i = 132; i < 164; i++)
                        nonzero |= ((unsigned char *)payload.ptr)[i];
                    snprintf(sensor_s, sizeof sensor_s, "%ux%u OTP:%uB (%s)",
                             rows, cols, otp_size, nonzero ? "present" : "zero");
                    snprintf(summary, sizeof summary,
                             "FP_OK sensor=%ux%u otp=%uB km=v%d gpio=%s",
                             rows, cols, otp_size, km_ver, gpio_ok ? "ok" : "err");
                    rc = 0;
                } else {
                    snprintf(sensor_s, sizeof sensor_s, "gfdip init vendor=%u", vs);
                    snprintf(summary, sizeof summary,
                             "FP_ERR gfdip_init vendor=%u km=v%d", vs, km_ver);
                }
            } else {
                snprintf(sensor_s, sizeof sensor_s, "gfdip detect vendor=%u", vs);
                snprintf(summary, sizeof summary,
                         "FP_ERR gfdip_detect vendor=%u km=v%d", vs, km_ver);
            }
        } else {
            snprintf(sensor_s, sizeof sensor_s, "gfdip loaded (gpio err)");
            snprintf(summary, sizeof summary, "FP_ERR gfdip_gpio km=v%d", km_ver);
        }
    } else {
        if (load_errno == ENOENT || errno == ENOENT) {
            snprintf(sensor_s, sizeof sensor_s, "Needs gfdip.mdt (modem offline)");
            snprintf(summary, sizeof summary,
                     "FP_TEE_OK impl=5 km=%s%d gpio=%s irq=%d gfdip=no_blob",
                     km_ver >= 0 ? "v" : "err", km_ver >= 0 ? km_ver : 0,
                     gpio_ok ? "ok" : "err", irq_val);
            rc = 0;
        } else {
            snprintf(sensor_s, sizeof sensor_s, "gfdip load err=%d/%d", load_errno, errno);
            snprintf(summary, sizeof summary,
                     "FP_TEE_OK impl=5 km=%s%d gpio=%s irq=%d gfdip=err_%d",
                     km_ver >= 0 ? "v" : "err", km_ver >= 0 ? km_ver : 0,
                     gpio_ok ? "ok" : "err", irq_val, load_errno);
            rc = 0;
        }
    }

out:
    /* Always power down Goodix sensor GPIOs cleanly on exit */
    if (rst >= 0) {
        (void)gpio_set(rst, 0);
        close(rst);
    }
    if (pwr >= 0) {
        (void)gpio_set(pwr, 0);
        struct gpio_v2_line_config c;
        memset(&c, 0, sizeof c);
        c.flags = GPIO_V2_LINE_FLAG_INPUT;
        (void)ioctl(pwr, GPIO_V2_LINE_SET_CONFIG_IOCTL, &c);
        close(pwr);
    }
    if (irq >= 0) close(irq);
    if (chip >= 0) close(chip);
    if (gf_opened) close_ta_session(tee, ts);
    if (gf_loaded) close_ta_session(loader, ls);
    if (km_opened) close_ta_session(tee, km_sid);
    free_shm(&payload);
    free_shm(&m);
    free_shm(&lm);
    if (tee >= 0) close(tee);
    if (loader >= 0) close(loader);

    save_fp_result(tee_s, km_s, gpio_s, sensor_s, summary);
    puts(summary);
    return rc;
}
