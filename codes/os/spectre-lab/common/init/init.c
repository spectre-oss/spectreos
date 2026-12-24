// SPDX-License-Identifier: GPL-3.0-only
#include <errno.h>
#include <fcntl.h>
#include <linux/reboot.h>
#include <stdio.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

int drm_inventory(void);

static void recover(void)
{
    syscall(SYS_reboot, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2,
            LINUX_REBOOT_CMD_RESTART2, "bootloader");
    perror("reboot");
    for (;;) pause();
}

int main(int argc, char **argv)
{
    if (argc == 2 && !strcmp(argv[1], "drm")) return drm_inventory();
    if (getpid() != 1) return 1;
    if (mount("devtmpfs", "/dev", "devtmpfs", MS_NOSUID, NULL) ||
        mount("proc", "/proc", "proc", MS_NOSUID | MS_NODEV, NULL) ||
        mount("sysfs", "/sys", "sysfs", MS_NOSUID | MS_NODEV, NULL)) {
        perror("mount");
        recover();
    }
    int fd = open("/dev/console", O_RDWR);
    if (fd < 0) recover();
    for (int i = 0; i < 3; i++)
        if (dup2(fd, i) < 0) recover();
    if (fd > 2) close(fd);
    puts("SPECTRE_LAB_INIT");
    fflush(stdout);
    // Bound a stalled inventory even when USB never enumerates.
    pid_t timer = fork();
    if (timer < 0) recover();
    if (timer == 0) {
#ifdef FAJITA_SCREEN_SESSION
        // Only the USB-connected display loop renews this RAM-only lease.
        for (int remaining = 35; remaining; ) {
            sleep(1);
            remaining = unlink("/run/display-alive") == 0 ? 35 : remaining - 1;
        }
#else
        sleep(access("/bin/present", X_OK) == 0 ? 930 :
              access("/bin/start-ssh", X_OK) == 0 ? 270 : 35);
#endif
        _exit(0);
    }
    pid_t child = fork();
    if (child == 0) {
        execl("/bin/sh", "sh", "/lab", (char *)NULL);
        perror("exec");
        _exit(127);
    }
    if (child < 0) recover();
    for (;;) {
        pid_t pid = wait(NULL);
        if (pid == timer || pid == child || (pid < 0 && errno != EINTR)) recover();
    }
}
