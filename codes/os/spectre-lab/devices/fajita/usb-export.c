// SPDX-License-Identifier: GPL-3.0-only
// Size the immutable RAM files before transmission. Keep the 35 s PID 1 timer.
#include <stdio.h>
#include <sys/stat.h>
#include <unistd.h>

int main(int argc, char **argv)
{
    struct stat st;
    if (argc == 1)
        return usleep(800000) != 0;
    if (argc != 2 || stat(argv[1], &st) || !S_ISREG(st.st_mode))
        return 1;
    printf("%lld\n", (long long)st.st_size);
    return 0;
}
