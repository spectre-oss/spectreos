// SPDX-License-Identifier: GPL-2.0-only
#include <assert.h>
#include <errno.h>
#include <stdio.h>
struct usb_gadget { unsigned wakeup_armed:1; };
struct usb_composite_dev { struct usb_gadget *gadget; };
struct usb_configuration { struct usb_composite_dev *cdev; };
struct usb_function { struct usb_configuration *config; int func_suspended; };
struct gserial { struct usb_function func; };
static int functions, devices, result;
static int usb_func_wakeup(struct usb_function *f)
{
    assert(f->func_suspended);
    functions++;
    return result;
}
static int usb_gadget_wakeup(struct usb_gadget *g)
{
    assert(g->wakeup_armed);
    devices++;
    return result;
}
static int deferred;
#define pr_info_once(message) ((void)(deferred=1))
#include "wake.inc"
int main(void)
{
    struct usb_gadget g={0};
    struct usb_composite_dev dev={&g};
    struct usb_configuration config={&dev};
    struct gserial serial={{&config,0}};
    for (int i=0;i<8;i++) {
        devices=functions=deferred=0;
        result=(i&4)?-ESHUTDOWN:0;
        serial.func.func_suspended=!!(i&2);
        g.wakeup_armed=i&1;
        assert(gserial_wakeup_host(&serial)==((i&3)?result:-EINVAL));
        assert(functions==!!(i&2) && devices==((i&3)==1));
        assert(deferred==((i&3)==0));
    }
    puts("PASS eight function/device wake routes and error propagation");
}
