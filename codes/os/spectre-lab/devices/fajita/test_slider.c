// SPDX-License-Identifier: GPL-3.0-only
#define SLIDER_TRACE
#define INPUT_LAB
#define main lab_main
#include "display.c"
#undef main
#include <assert.h>
static int parse(char *data)
{
    FILE *f=fmemopen(data,strlen(data),"r");
    assert(f);
    unsigned long counts[4];
    int result=slider_counts(f,counts);
    if (!result) assert(counts[0]==3 && counts[1]==7 && counts[2]==11 && counts[3]==15);
    fclose(f);
    return result;
}
int main(void)
{
#define TABLE " CPU0 CPU1\n 2: 1 2 msmgpio 126 Edge  Silent\n" \
              "3: 3 4 msmgpio 52 Edge  Vibrate\n4: 5 6 msmgpio 24 Edge  Ring\n"
#define HALL "5: 7 8 msmgpio 124 Edge  Hall Effect Sensor\n"
    assert(!parse(TABLE HALL));
    assert(parse(TABLE));
    assert(parse(TABLE HALL HALL));
    assert(parse(TABLE "5: 1 msmgpio 124 Edge  Hall Effect Sensor\n"));
    assert(parse(TABLE "5: 1 2 msmgpio 124 Edge  Hall Effect Sensor:wakeup\n"));
    return 0;
}
