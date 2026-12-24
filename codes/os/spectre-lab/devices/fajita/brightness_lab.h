// SPDX-License-Identifier: GPL-3.0-only
#include <glob.h>

static int read_level(const char *path)
{
    FILE *f=fopen(path,"r");
    int n;
    if (!f) return -1;
    int ok=fscanf(f,"%d",&n);
    fclose(f);
    return ok==1 ? n : -1;
}

static int set_level(const char *path, int value)
{
    char buf[16];
    int len=snprintf(buf,sizeof(buf),"%d\n",value);
    int fd=open(path,O_WRONLY|O_CLOEXEC);
    if (fd<0) return -1;
    int ok=write(fd,buf,len)==len;
    close(fd);
    return ok ? read_level(path) : -1;
}

static int brightness_trial(int *saved)
{
    glob_t paths={0};
    int failed=1;
    if (!glob("/sys/class/backlight/*/brightness",0,NULL,&paths) && paths.gl_pathc==1) {
        const char *path=paths.gl_pathv[0];
        *saved=read_level(path);
        if (*saved>=8 && *saved<=1023) {
            int dim=set_level(path,*saved/4);
            printf("panel-dim original=%d read=%d\n",*saved,dim);
            sleep(3);
            int restored=set_level(path,*saved);
            printf("panel-bright read=%d\n",restored);
            failed=dim!=*saved/4 || restored!=*saved;
        }
    }
    globfree(&paths);
    return failed;
}

static int brightness_final(int saved)
{
    glob_t paths={0};
    int actual=-1;
    if (!glob("/sys/class/backlight/*/brightness",0,NULL,&paths) && paths.gl_pathc==1) {
        actual=read_level(paths.gl_pathv[0]);
        if (saved>=8 && saved<=1023 && actual!=saved)
            actual=set_level(paths.gl_pathv[0],saved);
    }
    globfree(&paths);
    printf("panel-final read=%d\n",actual);
    return saved<8 || actual!=saved;
}
