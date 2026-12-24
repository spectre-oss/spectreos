// SPDX-License-Identifier: GPL-3.0-only
static void pull(int pin, int active)
{
    char path[160];
    snprintf(path,sizeof(path),"/sys/bus/platform/devices/switch-simulator/gpiochip0/sim_gpio%d/pull",pin);
    int fd=open(path,O_WRONLY);
    CHECK(fd>=0);
    const char *s=active?"pull-down":"pull-up";
    CHECK(write(fd,s,strlen(s))==(ssize_t)strlen(s));
    close(fd);
    usleep(50000);
}

