#!/usr/bin/env python3
"""Read-only hardware sampling on a single attached Sunfish serial Lab."""
import hashlib
import json
import re
from pathlib import Path
import subprocess
import time

CLIENT = Path(__file__).with_name("lab-serial")
SAMPLE = r"""
set -e
echo uptime $(cat /proc/uptime)
echo rtc $(cat /sys/class/rtc/rtc0/since_epoch)
grep '^cpu[0-9]' /proc/stat
for p in /sys/devices/system/cpu/cpufreq/policy*; do
    echo freq ${p##*/} $(cat "$p/scaling_cur_freq")
    echo transitions ${p##*/} $(cat "$p/stats/total_trans")
    while read -r khz ticks; do
        echo residency ${p##*/} "$khz" "$ticks"
    done < "$p/stats/time_in_state"
done
for c in /sys/devices/system/cpu/cpu[0-9]; do
    echo idle ${c##*/} $(cat "$c/cpuidle/state0/usage")
done
for z in /sys/class/thermal/thermal_zone*; do
    echo temp ${z##*/} $(cat "$z/type") $(cat "$z/temp")
done
for z in /sys/class/thermal/cooling_device*; do
    echo cooling $(cat "$z/type") $(cat "$z/cur_state")
done
"""
INFO = r"""
set -e
echo kernel $(uname -r)
echo online $(cat /sys/devices/system/cpu/online)
echo topology $(cat /sys/devices/system/cpu/cpu*/topology/core_id)
echo inputs $(cat /sys/class/input/input*/name)
echo usb $(cat /sys/class/udc/*/current_speed) $(cat /sys/class/udc/*/maximum_speed)
echo network $(ls /sys/class/net)
echo iio $(ls /sys/bus/iio/devices)
echo power $(cat /sys/class/power_supply/*/type)
echo blocks $(ls /sys/block)
echo rng_driver $(grep '^DRIVER=' /sys/bus/platform/drivers/qcom_rng/*.rng/uevent)
echo ff $(cat /sys/class/input/input*/capabilities/ff)
echo rng $(cat /sys/class/misc/hw_random/rng_current)
echo memory $(grep '^MemTotal:' /proc/meminfo)
for d in /sys/class/remoteproc/*; do echo $(cat "$d/name") $(cat "$d/state"); done
for p in /sys/devices/system/cpu/cpufreq/policy*; do
    echo ${p##*/} $(cat "$p/scaling_driver" "$p/scaling_governor" "$p/related_cpus")
done
"""

def run(cmd, data=None):
    return subprocess.run([CLIENT, cmd], input=data, capture_output=True,
                          timeout=25, check=True).stdout.decode().strip()

def sample():
    values = {}
    for line in run(SAMPLE).splitlines():
        key, *fields = line.split()
        if key.startswith("cpu"):
            # user, nice, system, IRQ, soft IRQ, steal. Exclude idle and iowait.
            values[key] = sum(int(fields[i]) for i in (0, 1, 2, 5, 6, 7))
        elif key in ("freq", "temp", "cooling", "transitions", "residency", "idle"):
            values.setdefault(key, {})[" ".join(fields[:-1])] = int(fields[-1])
        else:
            values[key] = float(fields[0])
    return values

def main():
    if run("cat /sys/firmware/devicetree/base/model").rstrip("\0") != "Google Pixel 4a":
        raise SystemExit("Expected Pixel 4a")
    info = dict(line.split(" ", 1) if " " in line else (line, "")
                for line in run(INFO).splitlines())
    blocks = info.get("blocks", "").split()
    if "sunfish-lab" not in info.get("kernel", "") or not blocks or not all(
            re.fullmatch(r"z?ram[0-9]+", x) for x in blocks):
        raise SystemExit("Expected isolated Sunfish Lab")
    result = {"inventory": info}
    if info["rng"] == "qcom_hwrng":
        # No random values or hashes leave the guest.
        result["rng_reads"] = run('for n in 1 2 3 4; do read -n 1 -t 1 x </dev/hwrng || exit 1; unset x; done; echo OK')
    first = sample()
    time.sleep(2)
    idle = sample()
    # Anonymous shell buffers only. No tmp file or block device.
    pattern = (b"A55A0123456789abcdef" * 53000)[:1048576]
    digest = run("""IFS= read -r line && printf '%s' "$line" | sha256sum""",
                 pattern + b"\n").split()[0]
    result["ram_1MiB_match"] = digest == hashlib.sha256(pattern).hexdigest()
    # Render offscreen without touching the active KMS framebuffer.
    run("set -e; for n in 1 2 3; do lab-view launcher </tmp/report >/dev/null; done")
    after = sample()
    time.sleep(2)
    last = sample()
    result["samples"] = [first, idle, after, last]
    result["rtc_elapsed"] = last["rtc"] - first["rtc"]
    result["uptime_elapsed"] = round(last["uptime"] - first["uptime"], 2)
    result["active_tick_delta"] = {k:last[k]-v for k,v in first.items() if k.startswith("cpu")}
    for key in ("idle", "transitions", "residency"):
        result[key + "_delta"] = {k:last[key][k]-v for k,v in first[key].items()}
    print(json.dumps(result, indent=2, sort_keys=True))

if __name__ == "__main__":
    main()
