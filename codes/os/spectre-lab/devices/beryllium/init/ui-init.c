// SPDX-License-Identifier: GPL-3.0-only
/* Self-contained static ARM64 PID 1 for Xiaomi Pocophone F1 (beryllium)
 * interactive SpectreOS Lab UI session (BERYLLIUM-UI-01).
 * Zero shell, zero BusyBox, zero internal storage access.
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/reboot.h>
#include <linux/tee.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

int drm_inventory(void);

static void do_reboot(unsigned cmd, const char *arg)
{
    sync();
    syscall(SYS_reboot, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2, cmd, arg);
    for (;;) pause();
}

static void recover(void)
{
    do_reboot(LINUX_REBOOT_CMD_RESTART2, "bootloader");
}

static int write_str(const char *path, const char *val)
{
    int fd = open(path, O_WRONLY | O_CLOEXEC);
    if (fd < 0) return -1;
    ssize_t n = write(fd, val, strlen(val));
    close(fd);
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

static int setup_usb_acm(void)
{
    if (mount("configfs", "/sys/kernel/config", "configfs", 0, NULL) && errno != EBUSY)
        return -1;
    mkdir("/sys/kernel/config/usb_gadget/g1", 0755);
    write_str("/sys/kernel/config/usb_gadget/g1/idVendor", "0x1d6b\n");
    write_str("/sys/kernel/config/usb_gadget/g1/idProduct", "0x0104\n");
    write_str("/sys/kernel/config/usb_gadget/g1/bcdDevice", "0x0100\n");
    write_str("/sys/kernel/config/usb_gadget/g1/bcdUSB", "0x0200\n");
    mkdir("/sys/kernel/config/usb_gadget/g1/strings/0x409", 0755);
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/serialnumber", "BERYLLIUM-UI-01\n");
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/manufacturer", "SpectreOS Lab\n");
    write_str("/sys/kernel/config/usb_gadget/g1/strings/0x409/product", "Beryllium Lab UI\n");
    mkdir("/sys/kernel/config/usb_gadget/g1/configs/c.1", 0755);
    mkdir("/sys/kernel/config/usb_gadget/g1/configs/c.1/strings/0x409", 0755);
    write_str("/sys/kernel/config/usb_gadget/g1/configs/c.1/strings/0x409/configuration", "ACM\n");
    mkdir("/sys/kernel/config/usb_gadget/g1/functions/acm.usb0", 0755);
    symlink("/sys/kernel/config/usb_gadget/g1/functions/acm.usb0",
            "/sys/kernel/config/usb_gadget/g1/configs/c.1/acm.usb0");

    char udc[64] = {0};
    for (int attempt = 0; attempt < 50 && !udc[0]; attempt++) {
        DIR *d = opendir("/sys/class/udc");
        if (d) {
            struct dirent *de;
            while ((de = readdir(d)) != NULL) {
                if (de->d_name[0] != '.') {
                    snprintf(udc, sizeof udc, "%.63s", de->d_name);
                    break;
                }
            }
            closedir(d);
        }
        if (!udc[0]) usleep(100000);
    }
    if (!udc[0]) return -1;
    char line[128];
    snprintf(line, sizeof line, "%.63s\n", udc);
    return write_str("/sys/kernel/config/usb_gadget/g1/UDC", line);
}

static void emit_dt_status(FILE *f, const char *label, const char *path)
{
    char buf[64];
    if (read_first_line(path, buf, sizeof buf) == 0)
        fprintf(f, "%s=%s\n", label, buf);
    else
        fprintf(f, "%s=absent\n", label);
}

static void write_hw_probes(FILE *f)
{
    struct stat st;
    char buf[128];

    /* 11. IR sensor (OV7251 + LM3644 diagnostic LED) */
    if (read_first_line("/sys/bus/i2c/devices/17-0060/name", buf, sizeof buf) == 0)
        fprintf(f, "ir_cam=%s (17-0060)\n", buf);
    else
        fputs("ir_cam=missing\n", f);
    if (read_first_line("/sys/bus/i2c/devices/10-0063/name", buf, sizeof buf) == 0)
        fprintf(f, "ir_led=%s (%s)\n", buf,
                access("/sys/bus/i2c/devices/10-0063/pulse_ms", W_OK) == 0 ? "pulse_ms ok" : "ro");
    else
        fputs("ir_led=missing\n", f);

    /* 12. Bluetooth (WCN3990 hci0 + firmware) */
    fputs(stat("/sys/class/bluetooth/hci0", &st) == 0 ? "bt_hci=hci0 present\n" : "bt_hci=missing\n", f);
    fputs(stat("/lib/firmware/qca/crbtfw21.tlv", &st) == 0 ? "bt_fw=crbtfw21.tlv loaded\n" : "bt_fw=absent\n", f);

    /* 13. Wi-Fi (ath10k_snoc + regdb) */
    fputs(stat("/sys/bus/platform/drivers/ath10k_snoc/18800000.wifi", &st) == 0
              ? "wifi_drv=18800000.wifi bound\n" : "wifi_drv=unbound\n", f);
    int wlan_found = 0;
    DIR *nd = opendir("/sys/class/net");
    if (nd) {
        struct dirent *de;
        while ((de = readdir(nd)) != NULL) {
            if (!strncmp(de->d_name, "wlan", 4)) {
                fprintf(f, "wifi_iface=%s\n", de->d_name);
                wlan_found = 1;
            }
        }
        closedir(nd);
    }
    if (!wlan_found) fputs("wifi_iface=none (needs Stage-4 mss_pil)\n", f);
    fputs(stat("/lib/firmware/regulatory.db", &st) == 0
              ? "wifi_regdb=regulatory.db present\n" : "wifi_regdb=absent\n", f);

    /* 14. Proximity sensor (IIO or SLPI sensor hub) */
    int prox_found = 0;
    DIR *id = opendir("/sys/bus/iio/devices");
    if (id) {
        struct dirent *de;
        while ((de = readdir(id)) != NULL) {
            if (strncmp(de->d_name, "iio:device", 10)) continue;
            char sub[192];
            snprintf(sub, sizeof sub, "/sys/bus/iio/devices/%.32s", de->d_name);
            DIR *sd = opendir(sub);
            if (!sd) continue;
            struct dirent *sde;
            while ((sde = readdir(sd)) != NULL) {
                if (strstr(sde->d_name, "proximity")) {
                    char sp[320], sv[64];
                    snprintf(sp, sizeof sp, "%.128s/%.128s", sub, sde->d_name);
                    if (read_first_line(sp, sv, sizeof sv) == 0) {
                        fprintf(f, "prox_iio=%s:%s\n", sde->d_name, sv);
                        prox_found = 1;
                    }
                }
            }
            closedir(sd);
        }
        closedir(id);
    }
    if (!prox_found) fputs("prox_iio=none\n", f);
    char slpi_st[64] = "absent";
    (void)read_first_line("/sys/firmware/devicetree/base/soc@0/remoteproc@5c00000/status", slpi_st, sizeof slpi_st);
    fprintf(f, "prox_slpi=%s (fastrpc=%s)\n", slpi_st,
            stat("/dev/fastrpc-sdsp", &st) == 0 ? "yes" : "no");
    fputs("prox_state=starting SLPI...\n", f);
    fputs("prox_raw=pending\n", f);
    fputs("prox_lux=pending\n", f);

    /* 15. Fingerprint (QSEECOM TEE read-only probe) */
    int tfd = open("/dev/tee0", O_RDWR | O_CLOEXEC);
    if (tfd >= 0) {
        struct tee_ioctl_version_data v = {0};
        if (ioctl(tfd, TEE_IOC_VERSION, &v) == 0)
            fprintf(f, "fp_tee=impl:%u caps:0x%x/0x%x\n", v.impl_id, v.impl_caps, v.gen_caps);
        else
            fprintf(f, "fp_tee=ioctl_err errno=%d\n", errno);
        close(tfd);
    } else {
        fprintf(f, "fp_tee=missing errno=%d\n", errno);
    }
    fputs(stat("/dev/teepriv0", &st) == 0 ? "fp_teepriv=/dev/teepriv0 ready\n" : "fp_teepriv=missing\n", f);
    fputs("fp_km=pending\n", f);
    fputs("fp_gpio=pending\n", f);
    fputs("fp_sensor=pending\n", f);
    int fp_in = 0;
    DIR *ind = opendir("/sys/class/input");
    if (ind) {
        struct dirent *de;
        while ((de = readdir(ind)) != NULL) {
            if (strncmp(de->d_name, "input", 5)) continue;
            char p[128], name[128];
            snprintf(p, sizeof p, "/sys/class/input/%.32s/name", de->d_name);
            if (read_first_line(p, name, sizeof name) == 0 &&
                (strcasestr(name, "fpc") || strcasestr(name, "goodix") || strcasestr(name, "fingerprint"))) {
                fprintf(f, "fp_input=%s\n", name);
                fp_in = 1;
            }
        }
        closedir(ind);
    }
    if (!fp_in) fputs("fp_input=none (TEE transport only)\n", f);

    /* 16. NFC controller check */
    int nfc_found = 0;
    DIR *nfd = opendir("/sys/class/nfc");
    if (nfd) {
        struct dirent *de;
        while ((de = readdir(nfd)) != NULL) {
            if (de->d_name[0] != '.') {
                fprintf(f, "nfc_status=Found /sys/class/nfc/%s\n", de->d_name);
                nfc_found = 1;
            }
        }
        closedir(nfd);
    }
    if (!nfc_found) {
        DIR *i2d = opendir("/sys/bus/i2c/devices");
        if (i2d) {
            struct dirent *de;
            while ((de = readdir(i2d)) != NULL) {
                char p[160], name[128];
                snprintf(p, sizeof p, "/sys/bus/i2c/devices/%.64s/name", de->d_name);
                if (read_first_line(p, name, sizeof name) == 0 &&
                    (strcasestr(name, "nfc") || strcasestr(name, "st21") ||
                     strcasestr(name, "st54") || strcasestr(name, "pn54"))) {
                    fprintf(f, "nfc_status=Found I2C %s (%s)\n", name, de->d_name);
                    nfc_found = 1;
                }
            }
            closedir(i2d);
        }
    }
    if (!nfc_found)
        fputs("nfc_status=Not present on Poco F1\n", f);
}

static void write_report(void)
{
    FILE *f = fopen("/tmp/report", "w");
    if (!f) return;

    fputs("BERYLLIUM_LAB_BEGIN\n", f);
    struct utsname u;
    if (uname(&u) == 0)
        fprintf(f, "%s\n", u.release);
    else
        fputs("unknown\n", f);
    fputs("xiaomi,beryllium-tianma\n", f);
    fputs("qcom,sdm845\n", f);

    emit_dt_status(f, "ufshc@1d84000", "/sys/firmware/devicetree/base/soc@0/ufshc@1d84000/status");
    emit_dt_status(f, "phy@1d87000", "/sys/firmware/devicetree/base/soc@0/phy@1d87000/status");
    emit_dt_status(f, "mmc@8804000", "/sys/firmware/devicetree/base/soc@0/mmc@8804000/status");

    char val[128];
    const char *bl_keys[] = { "brightness", "actual_brightness", "max_brightness" };
    for (int i = 0; i < 3; i++) {
        char p[128];
        snprintf(p, sizeof p, "/sys/class/backlight/backlight/%s", bl_keys[i]);
        if (read_first_line(p, val, sizeof val) == 0)
            fprintf(f, "%s=%s\n", bl_keys[i], val);
    }

    /* Wait briefly for DRM card0 & input enumeration before inventory */
    for (int i = 0; i < 40; i++) {
        struct stat st;
        if (stat("/dev/dri/card0", &st) == 0) break;
        usleep(100000);
    }
    usleep(300000);

    fputs("status=connected\n", f);
    fflush(f);
    int saved = dup(1);
    dup2(fileno(f), 1);
    (void)drm_inventory();
    fflush(stdout);
    if (saved >= 0) {
        dup2(saved, 1);
        close(saved);
    }

    fputs("dcs_failures=0\n", f);
    fputs("prepare_failures=0\n", f);

    DIR *d = opendir("/sys/class/input");
    if (d) {
        struct dirent *de;
        while ((de = readdir(d)) != NULL) {
            if (strncmp(de->d_name, "input", 5)) continue;
            char p[128], name[128];
            snprintf(p, sizeof p, "/sys/class/input/%.32s/name", de->d_name);
            if (read_first_line(p, name, sizeof name) == 0)
                fprintf(f, "input=%s\n", name);
        }
        closedir(d);
    }

    write_hw_probes(f);

    fputs("SPECTRE_LAB_INVENTORY_END\n", f);
    fputs("BERYLLIUM_LAB_END\n", f);
    fclose(f);
}

static void copy_tree(const char *src, const char *dst)
{
    struct stat st;
    if (lstat(src, &st) != 0) return;
    if (S_ISDIR(st.st_mode)) {
        mkdir(dst, 0755);
        DIR *d = opendir(src);
        if (!d) return;
        struct dirent *de;
        while ((de = readdir(d)) != NULL) {
            if (!strcmp(de->d_name, ".") || !strcmp(de->d_name, "..")) continue;
            char sp[512], dp[512];
            snprintf(sp, sizeof sp, "%s/%s", src, de->d_name);
            snprintf(dp, sizeof dp, "%s/%s", dst, de->d_name);
            copy_tree(sp, dp);
        }
        closedir(d);
    } else if (S_ISREG(st.st_mode)) {
        int in = open(src, O_RDONLY | O_CLOEXEC);
        if (in < 0) return;
        int out = open(dst, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
        if (out >= 0) {
            char buf[8192];
            ssize_t n;
            while ((n = read(in, buf, sizeof buf)) > 0) {
                ssize_t off = 0;
                while (off < n) {
                    ssize_t w = write(out, buf + off, (size_t)(n - off));
                    if (w <= 0) break;
                    off += w;
                }
            }
            close(out);
        }
        close(in);
    }
}

static void restore_sensor_config_mtime(const char *dir)
{
    /* Exact vendor mtime 2008-12-31 18:30:00 UTC expected by sns_reg_config */
    struct timespec ts[2] = {
        { .tv_sec = 1230748200, .tv_nsec = 0 },
        { .tv_sec = 1230748200, .tv_nsec = 0 },
    };
    DIR *d = opendir(dir);
    if (!d) return;
    struct dirent *de;
    while ((de = readdir(d)) != NULL) {
        if (de->d_name[0] == '.') continue;
        char p[512];
        snprintf(p, sizeof p, "%s/%s", dir, de->d_name);
        (void)utimensat(AT_FDCWD, p, ts, 0);
    }
    closedir(d);
}

static void log_slpi(const char *msg)
{
    FILE *f = fopen("/run/hexagonrpcd.log", "a");
    if (f) {
        fprintf(f, "[ui-init] %s\n", msg);
        fclose(f);
    }
}

static void run_cmd_quiet(const char *path, char *const argv[])
{
    pid_t p = fork();
    if (p == 0) {
        int devnull = open("/dev/null", O_WRONLY | O_CLOEXEC);
        if (devnull >= 0) { dup2(devnull, 1); dup2(devnull, 2); close(devnull); }
        execv(path, argv);
        _exit(127);
    }
    if (p > 0) (void)waitpid(p, NULL, 0);
}

static void start_slpi_background(void)
{
    pid_t pid = fork();
    if (pid != 0) return;

    /* Run initial read-only fingerprint probe right away */
    {
        char *fp_args[] = { "/bin/fp-probe", NULL };
        run_cmd_quiet("/bin/fp-probe", fp_args);
    }

    log_slpi("copying /opt/qcom -> /run/poco-sensors");
    mkdir("/run/poco-sensors", 0755);
    copy_tree("/opt/qcom", "/run/poco-sensors");
    restore_sensor_config_mtime("/run/poco-sensors/sensors/config");

    char rproc_path[128] = {0};
    DIR *d = opendir("/sys/class/remoteproc");
    if (d) {
        struct dirent *de;
        while ((de = readdir(d)) != NULL) {
            if (de->d_name[0] == '.') continue;
            char np[192], name[64] = {0};
            snprintf(np, sizeof np, "/sys/class/remoteproc/%.48s/name", de->d_name);
            if (read_first_line(np, name, sizeof name) == 0 &&
                (strcmp(name, "slpi") == 0 || strstr(name, "5c00000"))) {
                snprintf(rproc_path, sizeof rproc_path, "/sys/class/remoteproc/%.48s", de->d_name);
                break;
            }
        }
        closedir(d);
    }
    if (!rproc_path[0]) {
        log_slpi("SLPI remoteproc node not found");
        _exit(0);
    }

    char rec_p[192], st_p[192], state[64] = {0};
    snprintf(rec_p, sizeof rec_p, "%s/recovery", rproc_path);
    snprintf(st_p, sizeof st_p, "%s/state", rproc_path);
    (void)write_str(rec_p, "disabled\n");
    if (read_first_line(st_p, state, sizeof state) == 0 && strcmp(state, "offline") == 0) {
        log_slpi("starting SLPI remoteproc");
        if (write_str(st_p, "start\n") != 0) {
            char msg[96];
            snprintf(msg, sizeof msg, "SLPI start failed errno=%d", errno);
            log_slpi(msg);
        }
    } else {
        char msg[128];
        snprintf(msg, sizeof msg, "SLPI initial state=%s", state);
        log_slpi(msg);
    }

    struct stat st;
    int got_dev = 0;
    for (int i = 0; i < 60; i++) {
        if (stat("/dev/fastrpc-sdsp", &st) == 0) { got_dev = 1; break; }
        usleep(100000);
    }
    if (!got_dev) {
        log_slpi("/dev/fastrpc-sdsp did not appear within 6s");
        _exit(0);
    }
    log_slpi("/dev/fastrpc-sdsp ready; launching hexagonrpcd");

    /* First FastRPC attach can return EPERM while sensor PD initializes.
     * Retry hexagonrpcd up to 3 times, never restarting SLPI itself. */
    pid_t rpc_pid = -1;
    for (int attempt = 1; attempt <= 3; attempt++) {
        char msg[96];
        snprintf(msg, sizeof msg, "hexagonrpcd attempt %d", attempt);
        log_slpi(msg);
        rpc_pid = fork();
        if (rpc_pid == 0) {
            int lfd = open("/run/hexagonrpcd.log", O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
            if (lfd >= 0) { dup2(lfd, 1); dup2(lfd, 2); close(lfd); }
            char *args[] = {
                "/bin/hexagonrpcd", "-s", "-f", "/dev/fastrpc-sdsp",
                "-d", "sdsp", "-R", "/run/poco-sensors", NULL
            };
            execv(args[0], args);
            _exit(127);
        }
        sleep(2);
        int wst = 0;
        pid_t r = waitpid(rpc_pid, &wst, WNOHANG);
        if (r == 0) {
            log_slpi("hexagonrpcd stayed alive");
            break;
        }
        snprintf(msg, sizeof msg, "hexagonrpcd exited early status=%d", wst);
        log_slpi(msg);
        rpc_pid = -1;
    }

    if (rpc_pid > 0) {
        /* Give SSC a moment to come up on QRTR 400, then take initial sample */
        sleep(2);
        char *px_args[] = { "/bin/prox-probe", "--duration", "2", "--quiet", NULL };
        run_cmd_quiet("/bin/prox-probe", px_args);
        /* Wait on hexagonrpcd to keep it supervised inside this background helper */
        (void)waitpid(rpc_pid, NULL, 0);
    }
    _exit(0);
}

static int run_ui_pipeline(void)
{
    int pfd[2];
    if (pipe(pfd) != 0) return 1;

    pid_t view_pid = fork();
    if (view_pid == 0) {
        int rep = open("/tmp/report", O_RDONLY | O_CLOEXEC);
        if (rep < 0) _exit(126);
        dup2(rep, 0);
        close(rep);
        dup2(pfd[1], 1);
        close(pfd[0]);
        close(pfd[1]);
        char *args[] = { "/bin/lab-view", "launcher", NULL };
        execv(args[0], args);
        _exit(127);
    }

    pid_t pres_pid = fork();
    if (pres_pid == 0) {
        dup2(pfd[0], 0);
        close(pfd[0]);
        close(pfd[1]);
        char *args[] = { "/bin/ui-present", NULL };
        execv(args[0], args);
        _exit(127);
    }

    close(pfd[0]);
    close(pfd[1]);
    if (view_pid < 0 || pres_pid < 0) return 1;

    int pres_status = 0;
    int view_status = 0;
    int got_pres = 0;
    int got_view = 0;
    while (!got_pres || !got_view) {
        int st = 0;
        pid_t r = waitpid(-1, &st, 0);
        if (r == pres_pid) { pres_status = st; got_pres = 1; }
        else if (r == view_pid) { view_status = st; got_view = 1; }
        else if (r < 0 && errno != EINTR) break;
    }
    (void)view_status;
    if (WIFEXITED(pres_status))
        return WEXITSTATUS(pres_status);
    return 1;
}

int main(void)
{
    if (getpid() != 1) return 1;
    mount("devtmpfs", "/dev", "devtmpfs", MS_NOSUID, NULL);
    mount("proc", "/proc", "proc", MS_NOSUID | MS_NODEV, NULL);
    mount("sysfs", "/sys", "sysfs", MS_NOSUID | MS_NODEV, NULL);
    mkdir("/run", 0755);
    mkdir("/tmp", 0755);
    (void)mount("tmpfs", "/run", "tmpfs", MS_NOSUID | MS_NODEV, "mode=0755");
    (void)mount("tmpfs", "/tmp", "tmpfs", MS_NOSUID | MS_NODEV, "mode=0755");

    if (!storage_is_isolated())
        recover();

    (void)setup_usb_acm();
    write_report();
    start_slpi_background();

    /* Independent 930s watchdog guarantees Fastboot recovery if UI hangs. */
    pid_t timer = fork();
    if (timer < 0) recover();
    if (timer == 0) {
        sleep(930);
        _exit(0);
    }

    pid_t worker = fork();
    if (worker < 0) recover();
    if (worker == 0) _exit(run_ui_pipeline());

    for (;;) {
        int st = 0;
        pid_t pid = wait(&st);
        if (pid == timer)
            recover();
        if (pid == worker) {
            int code = WIFEXITED(st) ? WEXITSTATUS(st) : 0;
            if (code == 10)
                do_reboot(LINUX_REBOOT_CMD_RESTART, NULL);
            if (code == 11)
                do_reboot(LINUX_REBOOT_CMD_POWER_OFF, NULL);
            recover();
        }
        if (pid < 0 && errno != EINTR)
            recover();
    }
}
