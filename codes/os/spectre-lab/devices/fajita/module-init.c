// SPDX-License-Identifier: GPL-2.0-only
// Test-only PID 1 for an isolated ARM64 virt machine.
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/reboot.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static void finish(int ok)
{
    puts(ok ? "module-test PASS" : "module-test FAIL");
    reboot(RB_POWER_OFF);
    _exit(1);
}

static void load(const char *file, int expected)
{
    int fd = open(file, O_RDONLY | O_CLOEXEC);
    if (fd < 0) { perror(file); finish(0); }
    int error = syscall(SYS_finit_module, fd, "", 0) ? errno : 0;
    close(fd);
    printf("module-test %s errno=%d\n", file, error);
    if (error != expected) finish(0);
}

static void registered(const char *driver, const char *owner)
{
    struct stat target, module;
    if (stat(driver, &target) || stat(owner, &module) ||
        target.st_dev != module.st_dev || target.st_ino != module.st_ino) {
        printf("module-test incorrect owner %s %s\n", driver, owner);
        finish(0);
    }
    printf("module-test registered %s\n", owner);
}

int main(int argc, char **argv)
{
    if (getpid() != 1) return 1;
    setbuf(stdout, NULL);
    if (mount("devtmpfs", "/dev", "devtmpfs", 0, NULL) ||
        mount("proc", "/proc", "proc", 0, NULL) ||
        mount("sysfs", "/sys", "sysfs", 0, NULL)) {
        perror("mount");
        finish(0);
    }
    puts("module-test start");
    if (argc == 2 && !strcmp(argv[1], "builtin")) {
        if (!access("/proc/modules", F_OK)) finish(0);
        puts("module-test built-in control");
    } else {
        load("/unsigned.ko", EKEYREJECTED);
        load("/btqca.ko", 0);
        load("/hci_uart.ko", 0);
        load("/nxp-nci.ko", 0);
        load("/nxp-nci_i2c.ko", 0);
        load("/ath10k_snoc.ko", 0);
        load("/snd-aloop.ko", 0);
        registered("/sys/bus/serial/drivers/hci_uart_qca/module", "/sys/module/hci_uart");
        registered("/sys/bus/i2c/drivers/nxp-nci_i2c/module", "/sys/module/nxp_nci_i2c");
        registered("/sys/bus/platform/drivers/ath10k_snoc/module", "/sys/module/ath10k_snoc");
        registered("/sys/bus/platform/drivers/snd_aloop/module", "/sys/module/snd_aloop");
    }
    pid_t pid = fork();
    if (!pid) {
        execl("/audio-loop", "audio-loop", (char *)NULL);
        _exit(127);
    }
    int status;
    finish(pid > 0 && waitpid(pid, &status, 0) == pid && WIFEXITED(status) && !WEXITSTATUS(status));
    return 1;
}
