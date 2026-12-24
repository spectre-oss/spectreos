// SPDX-License-Identifier: GPL-3.0-only
// Replay the retained kernel ring on each connection. Never clear it.
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

int main(void)
{
    char record[16384];
    int fd = open("/dev/kmsg", O_RDONLY | O_NONBLOCK);
    if (fd < 0) {
        printf("KMSG_ERROR %d\n", errno);
        return 1;
    }
    puts("KMSG_BEGIN");
    for (size_t total = 0; total < 4 * 1024 * 1024;) {
        ssize_t n = read(fd, record, sizeof(record));
        if (n < 0 && errno == EINTR) continue;
        if (n < 0 && errno == EAGAIN) {
            puts("KMSG_END");
            return fflush(stdout) == EOF;
        }
        if (n <= 0) {
            printf("KMSG_ERROR %d\n", n ? errno : 0);
            return 1;
        }
        if (fwrite(record, 1, n, stdout) != (size_t)n) return 1;
        total += n;
    }
    puts("KMSG_LIMIT");
    return 1;
}
