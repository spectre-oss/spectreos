// SPDX-License-Identifier: GPL-3.0-only
// Only KMS is mocked. Use the actual gadget tty and host ACM driver.
#include <sys/wait.h>
#define main wake_main
#include "wake-virt.c"
#undef main
#include <sys/ioctl.h>
#include "sim-pull.h"
// Include before test_screen replaces only the display ioctl calls.
#include "screen_switch.h"
#define SCREEN_SWITCH
#define SCREEN_VIRT
#include "test_screen.c"

static void exchange(const char *cmd, const char *expected)
{
    int fd=serial("/dev/ttyACM0");
    CHECK(write(fd,cmd,strlen(cmd))==(ssize_t)strlen(cmd));
    receive(fd,expected);
    close(fd);
    printf("screen-test %s",expected);
}

int main(void)
{
    if (getpid()!=1) return 1;
    setup_acm();
    CHECK(!mount("proc","/proc","proc",0,NULL));
    pull(52,0); pull(24,0); pull(124,0);
    CHECK(!mkdir("/run",0700));
    pid_t pid=fork();
    CHECK(pid>=0);
    if (!pid) {
        original=(struct drm_mode_crtc){.fb_id=77,.mode_valid=1,.crtc_id=42};
        current=original;
        const uint32_t ids[]={78,79};
        _exit(display(ids));
    }
    await("/sys/class/udc/dummy_udc.0/state","configured\n");
    usleep(300000);
    CHECK(access("/run/display-alive",F_OK)!=0);
    exchange("OFF\n","FAJITA-SCREEN OFF\n");
    usleep(350000);
    CHECK(!unlink("/run/display-alive"));
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 1 0 0 0 1 1 1\n");
    pull(126,0); pull(52,1);
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 2 1 0 1 2 1 1\n");
    pull(52,0); pull(24,1);
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 4 2 0 1 3 2 1\n");
    pull(24,0); pull(52,1);
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 2 1 0 1 4 3 1\n");
    pull(52,0);
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 0 1 0 1 5 3 1\n");
    pull(126,1); pull(124,1);
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 1 0 1 2 5 3 2\n");
    pull(124,0);
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 1 0 0 2 5 3 3\n");
    exchange("ON\n","FAJITA-SCREEN ON\n");
    exchange("SWITCH\n","FAJITA-SCREEN UNAVAILABLE\n");
    exchange("STATUS\n","FAJITA-SCREEN ON\n");
    exchange("B\n","FAJITA-SCREEN B\n");
    exchange("OFF\n","FAJITA-SCREEN OFF\n");
    exchange("SHELL\n","FAJITA-SCREEN INVALID\n");
    usleep(1250000);
    CHECK(!unlink("/run/display-alive"));
    exchange("ON\n","FAJITA-SCREEN ON\n");
    put("UDC","\n");
    usleep(600000);
    unlink("/run/display-alive");
    usleep(1250000);
    CHECK(access("/run/display-alive",F_OK)!=0);
    puts("screen-test disconnected, renewal stopped");
    put("UDC","dummy_udc.0");
    for (int i=0;i<150 && access("/dev/ttyACM0",F_OK);i++) usleep(20000);
    await("/sys/class/udc/dummy_udc.0/state","configured\n");
    usleep(300000);
    exchange("STATUS\n","FAJITA-SCREEN OFF\n");
    exchange("SWITCH\n","FAJITA-SCREEN SWITCH 1 0 0 2 5 3 3\n");
    exchange("FASTBOOT\n","FAJITA-SCREEN FASTBOOT\n");
    int status;
    CHECK(waitpid(pid,&status,0)==pid && WIFEXITED(status) && WEXITSTATUS(status)==0);
    puts("screen-test PASS");
    stop();
}
