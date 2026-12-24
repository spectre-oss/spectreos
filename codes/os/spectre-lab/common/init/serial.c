// SPDX-License-Identifier: GPL-3.0-only
// Dedicated second CDC ACM channel. No shell is started before Dropbear auth.
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>

static int serve(void)
{
    int fd=open("/dev/ttyGS1",O_RDWR|O_NOCTTY);
    struct termios t;
    if (fd<0 || tcgetattr(fd,&t)) return 1;
    cfmakeraw(&t);
    t.c_cflag|=CLOCAL|CREAD;
    if (tcsetattr(fd,TCSANOW,&t)) return 1;
    char line[32];
    size_t n=0;
    for (;;) {
        char c;
        if (read(fd,&c,1)!=1) return 1;
        if (c!='\n') {
            if (n<sizeof line) line[n++]=c;
            continue;
        }
        if (n==7 && !memcmp(line,"LABSSH1",7)) break;
        if (n==8 && !memcmp(line,"LABINFO1",8)) {
            int report=open("/tmp/report",O_RDONLY);
            if (report>=0) {
                char buf[16384];
                ssize_t size=read(report,buf,sizeof buf);
                close(report);
                for (ssize_t off=0;off<size;) {
                    ssize_t sent=write(fd,buf+off,size-off);
                    if (sent<=0) return 1;
                    off+=sent;
                }
            }
        }
        n=0;
    }
    if (dup2(fd,STDIN_FILENO)<0) return 1;
    if (fd!=STDIN_FILENO) close(fd);
    execl("/bin/dropbear","dropbear","-i","-E","-s","-r","/run/hostkey",
          "-K","5","-I","300",(char *)NULL);
    return 1;
}

int main(void)
{
    // Each session owns its tty. Reopen after disconnect or logout.
    for (;;) {
        pid_t child=fork();
        if (!child) _exit(serve());
        if (child>0) {
            int status;
            while (waitpid(child,&status,0)<0 && errno==EINTR) {}
        }
        usleep(100000);
    }
}
