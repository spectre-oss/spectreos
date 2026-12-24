# SpectreOS Lab agent handoff · Pixel 4a · 2026-12-12

## Current serial RAM boot · task 141

The latest verified image is `dist/os/spectre-lab/ssh/serial/boot.img`
with SHA-256 `a4bba96f50461c87cbb8477e5091c07c3b3c5c9faa4661d36b0a363e70783932`.
Use the [feature index](devices/sunfish/features.md) and
[Lab evidence](devices/sunfish/lab-evidence.md) with Tasktree.
Only original or verified open-source code is permitted in the Lab kernel.
Use the serial client in the README. Older hashes below are historical.

## Initial serial RAM boot · task 130

Verified on the Pixel 4a with `ssh/serial/boot.img` SHA-256
`f769bb8964f7e713316eaf6604fdda27fa72637bf6843fff6928696cd807854b`.
ACM telemetry opened at +13.2 seconds from monitor start. The second ACM
supported interactive SSH, labctl status, stderr and exit status, a 64 KiB
binary round trip and reconnect after killing the host client. Only lo
was present. Block devices were RAM and zram only. Mounted filesystems
were rootfs, devtmpfs, proc, sysfs, configfs and devpts. Physical cable
removal was not tested. See README for the serial client.

## List and grid candidate · tasks 136 and 137

The touch image with SHA-256
`1e2d68f70b8aa08eed50f91a1e2a46292c3dea52e1ac05b11d54702578ea9da5`
contains the list/grid switch, targeted touch retry and labctl. See README
for authenticated SSH commands. Host dispatch tests simulate both restart
paths. Check Tasktree for physical results. A live reboot ends the session.

## Latest physical test · test launcher

Task 135 verified the two-column grid on 6615f0ae after one manual STMFTS5
reprobe for -110. The owner confirmed scrolling and opening tests. Power
off/on was also recorded on the Power key page. The next touch image
6a6ee98a adds one targeted automatic retry, tested with host fixtures only.
Check the full manifest before any new supervised run. See README for the
ten tiles, boot snapshot limits and controls.

## Earlier physical test · automatic graphical Lab

The supervised touchscreen candidate is `dist/os/spectre-lab/ssh/touch/boot.img`
with SHA-256 `6103a51a86b6e31e4be0ca34ddd79dab2217f19ca6962cd428e6ab6ee50bdd5f`.
Use the README touch profile and recheck all identity, power and recovery
conditions before another boot. The owner confirmed automatic display and
a single-finger trail following the finger and clearing after idle. KMS
requires an explicit commit after updating pixels on this panel. See task
121 for counters and evidence. The 900-second session with a 930-second
guard was left running for the owner. Check recovery before another run.
Multitouch, suspend/resume and GPU acceleration remain unverified.

## Earlier physical run · task 116 complete

The direct image at `dist/os/spectre-lab/ssh/direct/boot.img` passed on hardware.
SHA-256 `6605970861dd74379f5fc4b9d126a27d58586582515750f79013b0f1624f790f`.
Build using the README direct mode. See task 116 notes 12–15. The earlier
heartbeat build ended in an Android watchdog restart. The exact stall is unknown.

The direct build reached Linux ACM at +20 s, NCM and authenticated SSH.
The owner confirmed both console and graphical output. The host rendered
the live inventory and sent 1080×2340 XRGB rows padded to 4352 bytes via
SSH to /dev/fb0. The guest also rendered a separate frame in RAM. The same
phone returned to Fastboot on B. No Android reboot was requested afterward.
Next is task 121 for native DRM presentation. Touch events and acceleration
remain unverified. The console reported missing a630_sqe.fw. No firmware
was added. Keep raw ACM captures private.

## Archived preflight before the first run

Resume **Sunfish task 116** in `/home/spectre/spectreos`. The owner wants
a supervised temporary RAM boot and a real USB SSH session. No QEMU,
flash, partition writes or userdata replacement. Preserve Android and all
local edits. Use FOSS sources and observable behavior only. Never reverse
engineer blobs. Track firmware and licenses separately from driver results.

## First checks

Read the local Tasktree skill and the latest notes before editing.
Run these commands from the workspace root.

```bash
~/tasktree sunfish resume
~/tasktree sunfish 116 list
~/tasktree sunfish next
sha256sum -c dist/os/spectre-lab/ssh/minimal/SHA256SUMS
git status --short
git -C codes/kernel status --short
```

Tasktree has 85 of 120 tasks done. Use task IDs, record findings, attach
evidence and leave the next task selected. State changes notify the owner.
Leave fixtures 3 and 4 alone. Check the verified owner's Sigma conversation
for new messages and /stop_it before acting. Stop on /stop_it. Ask questions
and reply there. Verify the account and sender before sharing anything.
Do not post keys, serial numbers or raw private logs. Keep chat updates short.

## Temporary RAM boot

Confirm the preflight and recovery path before
booting. The phone was last seen in bootloader Fastboot as an unlocked
`sunfish` on slot B. Recheck the device and slot at test time.

The intended boot sequence is Fastboot → U-Boot → Linux EFI kernel →
Lab initramfs. U-Boot checks the kernel digest before handing off to Linux.
Lab starts the USB serial and network interfaces, then launches Dropbear
for SSH. Capture each stage separately so a missing SSH connection can be
traced to the boot stage, USB enumeration, network setup or authentication.

Task 28 demonstrated a different U-Boot heartbeat and Android recovery.
**Lab has never been booted on this phone.** No Linux USB enumeration, SSH
login, visible output, touch or GPU acceleration has been verified on hardware.

## Exact candidate

Use `dist/os/spectre-lab/ssh/minimal/boot.img`. SHA-256 was rechecked during handoff.

```text
f6dd2bc1a6e7efabfdd6dedc3d34ca232b1bba3903491e9f83ce528e515c1021
```

This supersedes 97dcb375. The non-SSH minimal image and normal ext4 builds
are separate. The normal system can resize storage and run writable rmtfs.
Avoid using it for this test. The older supervised launcher pins a different
image. Review it for identity and recovery checks only.

Workspace HEAD 4af0b2d9 and kernel HEAD 0e88e0c95 have local changes.
Preserve untracked Lab files. See [build instructions](README.md),
[validation history](../spectre-nix/docs/sunfish-driver-validation.md)
and `dist/os/spectre-lab/baseline.txt`. A rebuild may change the digest.
Keep the verified artifact and manifest together before rebuilding.
The client private key stays locally under `dist/os/spectre-lab/ssh/client/`.

## Supervised test after clearance

1. Confirm the observer, original phone, slot, known recovery path, current
   USB topology and exact image digest. Use only a serial-bound temporary
   Fastboot boot. Do not reuse the previous port 2-5 without checking.
2. Arrange host NCM address 172.16.42.2/30 with no gateway. The guest uses
   172.16.42.1 port 2222. Host cdc_acm and cdc_ncm were loaded. Actual
   interface creation and address configuration are still untested.
3. From the workspace run `python3 codes/os/spectre-lab/scripts/connect.py PORT NEW_REPORT`
   during enumeration. Use a fresh private report path. This must be the
   only ACM reader. It checks the route and uses the ephemeral host key
   received over the trusted cable. It does not configure the host address.
4. Verify the running release, board, storage-disabled report, DSI mode,
   backlight and input binding. Record USB timing and SSH login separately.
   Static glibc account lookup has linker warnings. Lab requests bootloader
   return after the 240-second window, with a second 270-second PID 1 timer.
   A kernel hang can prevent both. Confirm actual same-phone recovery.
5. The included lab-view renders a CPU buffer only. The preview under
   `dist/os/spectre-lab/cpu119/preview.png` used synthetic input. Task 121
   for DRM presentation was deferred at the owner's request. Do not treat
   the preview as a display test. Keep task 116 selected for the physical run.
