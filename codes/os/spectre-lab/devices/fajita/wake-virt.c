// SPDX-License-Identifier: GPL-2.0-only
// Runs only as PID 1 on a diskless QEMU virt guest with dummy_hcd.
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/reboot.h>
#include <sys/stat.h>
#include <termios.h>
#include <unistd.h>

#define PM "/sys/bus/usb/devices/1-1/power/"
#define STATUS PM "runtime_status"
#define CHECK(x) do { if (!(x)) { printf("wake-fail line=%d %s errno=%d\n",__LINE__,#x,errno); stop(); } } while (0)
static _Noreturn void stop(void)
{
    reboot(RB_POWER_OFF);
    _exit(1);
}

static void put(const char *path, const char *value)
{
    int fd=open(path,O_WRONLY);
    if (fd<0 || write(fd,value,strlen(value))!=(ssize_t)strlen(value)) {
        printf("wake-fail %s %s errno=%d\n",path,value,errno);
        stop();
    }
    close(fd);
}

static void await(const char *path, const char *expected)
{
    char buf[64]={0};
    for (int i=0;i<150;i++) {
        FILE *f=fopen(path,"r");
        if (f) {
            int ok=fgets(buf,sizeof(buf),f) && !strcmp(buf,expected);
            fclose(f);
            if (ok) return;
        }
        usleep(20000);
    }
    printf("wake-fail %s observed %s\n",path,buf);
    stop();
}

static int serial(const char *path)
{
    int fd=open(path,O_RDWR|O_NONBLOCK|O_NOCTTY);
    CHECK(fd>=0);
    struct termios t;
    CHECK(tcgetattr(fd,&t)==0);
    cfmakeraw(&t);
    CHECK(tcsetattr(fd,TCSANOW,&t)==0);
    return fd;
}

static void receive(int fd, const char *expected)
{
    char data[128]={0};
    size_t n=0;
    while (n<strlen(expected)) {
        struct pollfd p={fd,POLLIN,0};
        CHECK(poll(&p,1,2000)==1);
        ssize_t got=read(fd,data+n,sizeof(data)-n);
        CHECK(got>0);
        n+=got;
    }
    CHECK(n==strlen(expected) && !memcmp(data,expected,n));
}

static void setup_acm(void)
{
    setbuf(stdout,NULL);
    CHECK(!mount("devtmpfs","/dev","devtmpfs",0,NULL));
    CHECK(!mount("sysfs","/sys","sysfs",0,NULL));
    CHECK(!mount("configfs","/sys/kernel/config","configfs",0,NULL));
    CHECK(!chdir("/sys/kernel/config/usb_gadget"));
    CHECK(!mkdir("lab",0700) && !chdir("lab"));
    put("idVendor","0x1d6b");
    put("idProduct","0x0104");
    put("max_speed","full-speed");
    CHECK(!mkdir("configs/c.1",0700));
    CHECK(!mkdir("functions/acm.usb0",0700));
    CHECK(!symlink("/sys/kernel/config/usb_gadget/lab/functions/acm.usb0","configs/c.1/acm.usb0"));
    put("UDC","dummy_udc.0");
    await("/sys/bus/usb/devices/1-1/speed","12\n");
    for (int i=0;i<150 && access("/dev/ttyACM0",F_OK);i++) usleep(20000);
}

int main(void)
{
    if (getpid()!=1) return 1;
    setup_acm();
    int host=serial("/dev/ttyACM0"), port=serial("/dev/ttyGS0");
    CHECK(write(port,"before",6)==6);
    receive(host,"before");
    puts("wake-test full speed transfer");
    close(host);
    put(PM "autosuspend_delay_ms","0");
    put(PM "control","auto");
    await(STATUS,"suspended\n");
    puts("wake-test suspended");
    CHECK(write(port,"queued",6)==6);
    usleep(100000);
    await(STATUS,"suspended\n");
    put(PM "control","on");
    await(STATUS,"active\n");
    host=serial("/dev/ttyACM0");
    receive(host,"queued");
    CHECK(write(port,"after",5)==5);
    receive(host,"after");
    puts("wake-test PASS");
    stop();
}
