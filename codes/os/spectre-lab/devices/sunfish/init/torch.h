// SPDX-License-Identifier: GPL-3.0-only
// Sunfish continuous LED brightness only. Never arm the camera strobe.
#include <sys/wait.h>
#ifndef TORCH_FILE
#define TORCH_FILE "/sys/class/leds/white:flash/brightness"
#endif
static pid_t torch_pid;
static int torch_pipe=-1, torch_error;

static int torch_write(const char *level)
{
    int fd=open(TORCH_FILE,O_WRONLY|O_CLOEXEC);
    if (fd<0) return -1;
    ssize_t n=write(fd,level,strlen(level));
    close(fd);
    return n==(ssize_t)strlen(level)?0:-1;
}

static int torch_finish(int block)
{
    if (!torch_pid) return 0;
    if (block) { close(torch_pipe); torch_pipe=-1; }
    int status;
    pid_t result;
    do result=waitpid(torch_pid,&status,block?0:WNOHANG);
    while (result<0 && errno==EINTR);
    if (!result) return 0;
    if (torch_pipe>=0) close(torch_pipe);
    torch_pipe=-1;
    torch_pid=0;
    torch_error=result<0 || !WIFEXITED(status) || WEXITSTATUS(status);
    if (torch_error) (void)torch_write("0\n");
    return 1;
}

static void torch_toggle(void)
{
    if (torch_finish(1)) return;
    int p[2];
    torch_error=1;
    if (pipe(p)) return;
    pid_t pid=fork();
    if (!pid) {
        close(p[1]);
        // A timeout, explicit stop or presenter exit all turn the LED off.
        struct pollfd cancel={.fd=p[0],.events=POLLIN};
        int failed=torch_write("51\n");
        if (!failed) poll(&cancel,1,3000);
        if (torch_write("0\n")) failed=1;
        _exit(!!failed);
    }
    close(p[0]);
    if (pid<0) { close(p[1]); return; }
    torch_pipe=p[1];
    torch_pid=pid;
    torch_error=0;
}
