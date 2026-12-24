// SPDX-License-Identifier: GPL-3.0-only
// Run the actual PID 1 control flow with no mounts, resets or real forks.
#include <assert.h>
#include <setjmp.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
static jmp_buf finish;
static int scenario, forks, slept;
static int fake_fork(void)
{
    forks++;
    if (scenario == 0) return 0;
    if (scenario == 1) return -1;
    return forks + 10;
}
#define main lab_main
#define getpid() 1
#define mount(...) 0
#define open(...) 3
#define dup2(a,b) (b)
#define close(a) ((void)(a))
#define fork() fake_fork()
#define wait(p) (scenario == 2 ? 11 : 12)
#define access(...) (-1)
#ifdef FAJITA_SCREEN_SESSION
#define unlink(path) (slept<=90 ? 0 : -1)
#endif
#define sleep(t) ((void)(slept += (t)))
#define _exit(status) longjmp(finish, 1)
#define syscall(n,a,b,c,d) do { assert((n) == SYS_reboot && (c) == LINUX_REBOOT_CMD_RESTART2 && !strcmp(d,"bootloader")); longjmp(finish, 2); } while (0)
#include "../../common/init/init.c"
#undef main
int drm_inventory(void) { return 1; }
int main(void)
{
    for (scenario = 0; scenario < 4; scenario++) {
        forks = slept = 0;
        int ret = setjmp(finish);
        if (!ret) { lab_main(1, NULL); return 1; }
        assert(ret == (scenario ? 2 : 1));
#ifdef FAJITA_SCREEN_SESSION
        assert(slept == (scenario ? 0 : 125));
#else
        assert(slept == (scenario ? 0 : 35));
#endif
        assert(forks == (scenario < 2 ? 1 : 2));
    }
    puts("PASS 35s watchdog after last heartbeat, fork failure and child exits");
}
