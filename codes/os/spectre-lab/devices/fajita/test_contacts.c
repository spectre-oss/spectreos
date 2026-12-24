// SPDX-License-Identifier: GPL-2.0-only
#include <assert.h>
#include <errno.h>
#include <linux/input.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define BIT(n) (1U << (n))
#define DEVICE_ATTR_RO(name) int unused_##name __attribute__((unused))
#define sysfs_emit(buf,fmt,x) snprintf(buf,16,fmt,x)
struct gpio_keys_button { int type,code,value; };
struct gpio_button_data { int *gpiod; struct gpio_keys_button *button; };
struct pdata { int nbuttons; };
struct input { const char *name; };
struct gpio_keys_drvdata {
    struct pdata *pdata;
    struct input *input;
    struct gpio_button_data data[3];
};
struct device { struct gpio_keys_drvdata *d; };
struct device_attribute { int unused; };
#define dev_get_drvdata(dev) ((dev)->d)
#define gpiod_get_value_cansleep(desc) (*(desc))
#include "slider-contacts.inc"
int main(void)
{
    struct gpio_keys_button keys[3];
    struct pdata p={3};
    struct input in={"Alert slider"};
    struct gpio_keys_drvdata d={.pdata=&p,.input=&in};
    struct device dev={&d};
    int state[3];
    char buf[16];
    for (int i=0;i<3;i++) {
        keys[i]=(struct gpio_keys_button){EV_ABS,ABS_SND_PROFILE,2-i};
        d.data[i]=(struct gpio_button_data){state+2-i,keys+i};
    }
    for (int mask=0;mask<8;mask++) {
        for (int i=0;i<3;i++) state[i]=(mask>>i)&1;
        assert(lab_contacts_show(&dev,NULL,buf)==2);
        assert(buf[0]=='0'+mask && buf[1]=='\n');
    }
    state[0]=-EIO;
    assert(lab_contacts_show(&dev,NULL,buf)==-EIO);
    keys[2].value=1;
    assert(lab_contacts_show(&dev,NULL,buf)==-EINVAL);
    keys[2].value=-1;
    assert(lab_contacts_show(&dev,NULL,buf)==-EINVAL);
    in.name="Volume keys";
    assert(lab_contacts_show(&dev,NULL,buf)==-ENODEV);
    puts("PASS eight contact masks, reverse DT order, errors and unrelated keys");
}
