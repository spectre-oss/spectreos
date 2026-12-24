// SPDX-License-Identifier: GPL-3.0-only
// Only installed in the disposable Lab initramfs.
#include <linux/reboot.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

static int command(const char *action, int (*restart)(unsigned, const char *))
{
    if (!strcmp(action, "fastboot"))
        return restart(LINUX_REBOOT_CMD_RESTART2, "bootloader");
    if (!strcmp(action, "reboot"))
        return restart(LINUX_REBOOT_CMD_RESTART, NULL);
    if (!strcmp(action, "poweroff"))
        return restart(LINUX_REBOOT_CMD_POWER_OFF, NULL);
    if (!strcmp(action, "status")) {
        FILE *f = fopen("/run/touch", "r");
        if (!f) {
            perror("Lab presenter status");
            return 1;
        }
        char line[256];
        int ok = fgets(line, sizeof line, f) != NULL;
        fclose(f);
        if (ok) fputs(line, stdout);
        return !ok;
    }
    fputs("usage: labctl status | fastboot | reboot | poweroff\n", stderr);
    return 2;
}

#ifndef LABCTL_TEST
static int restart_lab(unsigned op, const char *target)
{
    char init[64];
    ssize_t n = readlink("/proc/1/exe", init, sizeof init - 1);
    if (n < 0) return 1;
    init[n] = 0;
    if (strcmp(init, "/init") || access("/bin/start-ssh", X_OK)) {
        fputs("Outside the Lab RAM session\n", stderr);
        return 1;
    }
    puts(op == LINUX_REBOOT_CMD_POWER_OFF ? "Powering off" : target ? "Restarting into Fastboot" : "Restarting normally");
    fflush(stdout);
    syscall(SYS_reboot, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2, op, target);
    perror("reboot");
    return 1;
}

int main(int argc, char **argv)
{
    return command(argc == 2 ? argv[1] : "", restart_lab);
}
#endif
