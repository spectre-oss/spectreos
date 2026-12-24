#define LABCTL_TEST
#include "../init/labctl.c"
#include <assert.h>

static int calls;
static int simulate(unsigned op, const char *target)
{
    if (!calls) {
        assert(op == LINUX_REBOOT_CMD_RESTART2);
        assert(target && !strcmp(target, "bootloader"));
    } else {
        assert(op == (calls==1 ? LINUX_REBOOT_CMD_RESTART : LINUX_REBOOT_CMD_POWER_OFF));
        assert(!target);
    }
    calls++;
    return 0;
}

int main(void)
{
    assert(command("fastboot", simulate) == 0);
    assert(command("reboot", simulate) == 0);
    assert(command("reboot unexpected", simulate) == 2);
    assert(command("", simulate) == 2);
    assert(command("poweroff", simulate) == 0);
    assert(calls == 3);
    puts("Mocked Fastboot, normal restart and invalid commands passed");
}
