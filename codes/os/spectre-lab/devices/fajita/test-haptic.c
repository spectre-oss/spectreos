// SPDX-License-Identifier: GPL-2.0-only
// Userspace mocks only. No device file or kernel register access.
#include <assert.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
#include <dt-bindings/input/qcom,spmi-haptics.h>
typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
struct device_node { u32 vmax, period, cells[4]; int count, cal, wrong; };
struct work_struct { int queued; };
struct spmi_haptics {
    u32 vmax, base, play_wave_rate, sc_count, target_mv;
    u8 brake_pat[4], wave_shape, play_mode, actuator_type;
    int play_lock;
    struct work_struct work;
};
struct input_dev { struct spmi_haptics *driver; };
struct ff_effect { struct { struct {u16 strong_magnitude, weak_magnitude;} rumble; } u; };
#define input_get_drvdata(d) ((d)->driver)
#define dev_dbg(...) ((void)0)
#define dev_err(...) ((void)0)
#define BIT(n) (1U<<(n))
#define GENMASK(h,l) ((BIT((h)+1)-1)&~(BIT(l)-1))
#define FIELD_PREP(mask,v) (((v)<<__builtin_ctz(mask)) & (mask))
#define max_t(t,a,b) ((t)(a) > (t)(b) ? (t)(a) : (t)(b))
#define clamp_t(t,x,a,b) ((x)<(a)?(a):((x)>(b)?(b):(x)))
#define DIV_ROUND_CLOSEST(x,y) (((x)+(y)/2)/(y))
#define of_property_match_string(n,k,v) ((n)->wrong)
#define of_property_count_u32_elems(n,k) (strstr(k,"brake")?(n)->count:1)
#define of_property_read_u32(n,k,p) (*(p)=strstr(k,"vmax")?(n)->vmax:strstr(k,"cal")?(u32)(n)->cal:(n)->period,0)
#define of_property_read_u32_array(n,k,p,len) (memcpy(p,(n)->cells,sizeof(u32)*(len)),0)
#define atomic_set(p,v) (*(p)=(v))
#define atomic_read(p) (*(p))
#define container_of(p,t,m) ((t*)((char*)(p)-offsetof(t,m)))
#define schedule_work(w) ((w)->queued=1)
#define cancel_work_sync(w) ((w)->queued=0)
#define mutex_lock(p) do { assert(!*(p)); *(p)=1; } while(0)
#define mutex_unlock(p) do { assert(*(p)); *(p)=0; } while(0)
enum {HAP_STOP, HAP_PLAY};
static u8 regs[256];
static int fail, writes, enabled, playing, stop_error;
static int spmi_haptics_write_masked(struct spmi_haptics *h, u32 addr, u8 mask, u8 value)
{
    assert(addr < sizeof(regs));
    writes++;
    if (fail) return -EIO;
    regs[addr]=(regs[addr]&~mask)|(value&mask);
    return 0;
}
static int spmi_haptics_write(struct spmi_haptics *h, u32 addr, u8 *p, int n)
{
    assert(addr+n<=sizeof(regs));
    memcpy(regs+addr,p,n);
    return 0;
}
#define spmi_haptics_module_enable(h,v) (enabled=(v),0)
#define spmi_haptics_write_play_control(h,v) ((v)==HAP_STOP && stop_error ? -EIO : (playing=(v),0))
#define spmi_haptics_set_auto_res(h,v) 0
#include "test.inc"
int main(void)
{
    struct device_node dt={2088,4255,{3,3,3,3},4,32,0};
    struct spmi_haptics h={0};
    struct input_dev input={&h};
    struct ff_effect effect={0};
    assert(!fajita_tuning(&dt,&h));
    assert(!spmi_haptics_write_play_rate(&h,h.play_wave_rate/HAP_RATE_CFG_STEP_US));
    assert(regs[HAP_RATE_CFG1_REG]==0x53 && regs[HAP_RATE_CFG1_REG+1]==3);
    for (unsigned pattern=0;pattern<256;pattern++) {
        for(int i=0;i<4;i++) dt.cells[i]=(pattern>>(2*i))&3;
        assert(!fajita_tuning(&dt,&h));
        assert(!spmi_haptics_write_brake(&h));
        assert(regs[HAP_BRAKE_REG]==pattern);
    }
    for (int n=-1;n<=5;n++) if(n!=4) {
        dt.count=n;
        assert(fajita_tuning(&dt,&h)==-EINVAL);
    }
    dt.count=4;
    for(int i=0;i<4;i++) {
        dt.cells[i]=4;
        assert(fajita_tuning(&dt,&h)==-EINVAL);
        dt.cells[i]=3;
    }
    dt.vmax=3596; assert(fajita_tuning(&dt,&h)==-EINVAL);
    dt.vmax=2088; dt.period=0; assert(fajita_tuning(&dt,&h)==-EINVAL);
    dt.period=4255; dt.cal=0; assert(fajita_tuning(&dt,&h)==-EINVAL);
    dt.cal=32; dt.wrong=1; assert(fajita_tuning(&dt,&h)==-EINVAL);
    u32 prev=0,weak=0;
    for(unsigned i=0;i<=65535;i++) {
        u32 v=fajita_voltage(i,0), w=fajita_voltage(0,i);
        assert(v>=prev && v<=2088 && v%116==0);
        assert(w>=weak && w<=522 && w%116==0);
        assert(fajita_voltage(i,i)==v);
        prev=v; weak=w;
    }
    assert(prev==2088 && fajita_voltage(0,0)==0);
    h.vmax=UINT32_MAX;
    regs[HAP_VMAX_CFG_REG]=0x40;
    assert(!spmi_haptics_write_vmax(&h) && regs[HAP_VMAX_CFG_REG]==36);
    int baseline=writes;
    effect.u.rumble.strong_magnitude=65535;
    assert(!spmi_haptics_play_effect(&input,NULL,&effect));
    assert(writes==baseline && h.work.queued);
    fail=1;
    spmi_haptics_work(&h.work);
    assert(!enabled && !playing && !h.play_lock);
    fail=0; h.sc_count=SC_MAX_COUNT+1;
    spmi_haptics_work(&h.work);
    assert(!enabled && !playing);
    h.sc_count=0;
    spmi_haptics_work(&h.work);
    assert(enabled && playing && h.vmax==2088);
    stop_error=1;
    assert(fajita_stop(&h)==-EIO);
    assert(!enabled && !h.play_lock);
    stop_error=0;
    assert(!fajita_stop(&h));
    assert(!enabled && !playing && !h.work.queued && !h.target_mv);
    puts("PASS Fajita ARM64 mocks, full strong and weak sweeps, all 256 brake bytes, malformed inputs, error and stop paths");
}
