#!/usr/bin/env python3
"""Read-only Android/fastboot recovery gate for the Pixel 4a."""

import argparse
import subprocess
import sys


def command(*args):
    try:
        result = subprocess.run(args, text=True, capture_output=True, timeout=10)
    except subprocess.TimeoutExpired:
        raise RuntimeError(f"{args[0]} timed out") from None
    if result.returncode:
        raise RuntimeError(f"{args[0]} returned {result.returncode}")
    return result.stdout.strip()


def listed_devices(output):
    devices = []
    for line in output.splitlines():
        fields = line.split()
        if len(fields) >= 2 and fields[1] in {"device", "fastboot"}:
            devices.append(fields[0])
    return devices


def adb_entries(output):
    entries = []
    for line in output.splitlines():
        fields = line.split()
        if len(fields) >= 2 and fields[0] != "List":
            entries.append((fields[0], fields[1]))
    return entries


def adb_property(serial, name):
    return command("adb", "-s", serial, "shell", "getprop", name).strip()


def check_power(serial):
    for supply in ("battery", "bms"):
        health = command("adb", "-s", serial, "shell", "cat",
                         f"/sys/class/power_supply/{supply}/health")
        if health != "Good":
            print(f"Boot stopped. {supply} health is not confirmed good.")
            return False
    status = command("adb", "-s", serial, "shell", "dumpsys", "battery")
    values = [line.strip() for line in status.splitlines()
              if line.strip().startswith("health:")]
    if "UPDATES STOPPED" in status or values != ["health: 2"]:
        print("Boot stopped. Android battery health is unavailable or abnormal.")
        return False
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--expected-slot", default="_b", choices=("_a", "_b"))
    parser.add_argument("--expected-serial", help="Require the original ADB device")
    parser.add_argument("--before-boot", action="store_true",
                        help="also require live, healthy Android, battery and BMS reports")
    args = parser.parse_args()

    adb_output = command("adb", "devices")
    entries = adb_entries(adb_output)
    if len(entries) != 1 or entries[0][1] != "device":
        fastboot_devices = listed_devices(command("fastboot", "devices"))
        if fastboot_devices:
            print("Pixel recovery unproven: a device is in fastboot mode.")
        elif "unauthorized" in adb_output:
            print("Pixel recovery unproven: authorize USB debugging on the phone.")
        else:
            print("Pixel recovery unproven: exactly one authorized ADB device is required.")
        return 2

    serial = entries[0][0]
    if args.expected_serial is not None and serial != args.expected_serial:
        print("Pixel recovery unproven: the connected ADB device changed.")
        return 2
    device = adb_property(serial, "ro.product.device")
    slot = adb_property(serial, "ro.boot.slot_suffix")
    completed = adb_property(serial, "sys.boot_completed")
    animation = adb_property(serial, "init.svc.bootanim")
    if device != "sunfish":
        print("Pixel recovery unproven: connected ADB device is not sunfish.")
        return 2
    print(f"device=sunfish slot={slot or 'unknown'} boot_completed={completed or 'unknown'} "
          f"bootanim={animation or 'unknown'}")
    if slot != args.expected_slot or completed != "1" or animation != "stopped":
        print("Pixel recovery unproven: Android baseline does not meet Gate 00.")
        return 2
    if args.before_boot and not check_power(serial):
        return 2
    print("Pixel recovery baseline confirmed read-only. No partition was changed.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        sys.exit(f"Pixel recovery unproven: {error}")
