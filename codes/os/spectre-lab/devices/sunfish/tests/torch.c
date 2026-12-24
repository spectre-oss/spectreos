#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
static char path[]="/tmp/lab-led-XXXXXX";
#define TORCH_FILE path
#include "../init/torch.h"
int main(void)
{
    int fd=mkstemp(path);
    assert(fd>=0);
    for (int stop=0;stop<2;stop++) {
        torch_toggle();
        char buf[2];
        for (int i=0;i<100;i++) {
            if (pread(fd,buf,2,0)==2 && !memcmp(buf,"51",2)) break;
            usleep(10000);
        }
        assert(!memcmp(buf,"51",2));
        if (stop) assert(torch_finish(1));
        else {
            usleep(3200000);
            assert(torch_finish(0));
        }
        assert(!torch_error && pread(fd,buf,2,0)==2 && !memcmp(buf,"0\n",2));
    }
    close(fd);
    unlink(path);
}
