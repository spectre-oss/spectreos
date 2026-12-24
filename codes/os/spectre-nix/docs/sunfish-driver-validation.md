# Pixel 4a driver validation, 2026-12-12

The test phone was running Android 13 build TQ3A.230805.001.S2, kernel
4.14.302, on slot B. The read-only Android check confirmed boot completion.
The later USB-only RAM test ran and Android returned. The [driver handoff](sunfish-driver-handoff.md)
and [firmware plan](../devices/pixel-4a/firmware/BLOB-REPLACEMENT-PLAN.txt)
remain open.

## Display

Android exposed card0-DSI-1 and panel0-backlight. DisplayManager reported
1080 × 2340 at 60 Hz. With the screen on, requests of 32 and 155 yielded
framework values 0.1220 and 0.6063. Automatic mode, setting 20 and screen
off were restored and checked. Android denied direct reads of the DT,
panel logs, DRM modes and raw brightness. Physical luminance and panel
identity are unconfirmed.

The open AMS581VF01 driver matches the Samsung fallback. Its DCS write
temporarily clears the DSI low-power flag. Injected I/O and timeout errors
left that flag cleared. Saving and restoring the original flags fixed the
host test across both starting modes, three levels and three outcomes.
The existing power sequence and 511/1023 default and maximum are unchanged.
The driver lacks a brightness getter, so the kernel's actual_brightness
attribute can return a cached request.

## Hardware follow-up

The [recovery record](../devices/pixel-4a/firmware/GATE-00-RECOVERY.txt)
describes the separate U-Boot USB test. A hang before the software timer
can require the power key. Keep physical recovery available. The runner now
checks the same USB device on both sides of the test. An Android return
alone cannot confirm that Linux ran.

Once a RAM-only SpectreOS boot is verified, confirm the USB interface,
SSH host identity and kernel release. From the repository root, collect
the following snapshot before and after each display test.

```sh
ssh spectre@172.16.42.1 sudo -n python3 - < codes/os/spectre-nix/scripts/probe-sunfish-display.py
```

Check the bound driver, active CRTC, supported modes, backlight range,
and any DCS retries or keep_rails messages. Compare the same baseline
and candidate image inputs with only the display fix changed. Observe
dim and bright levels, restore the original setting, then check blank,
unblank and suspend/resume with an observer present. A separate observer
or light meter is needed for emitted brightness.

## Touchscreen checks

The STMFTS5 system resume path used to issue sleep-in after a reset even
when the input device remained open. The resume-only candidate reuses
the driver's existing scan sequence and balances IRQ and regulator
cleanup after failed restores. Tasktree 30 records seven host cases.

The second candidate also declares GPIO9 as a wake source through the
I2C client. The SM7150 pin controller maps this line to PDC 57. Linux
manages wake IRQ arming. Wake is disabled at probe because this mode
keeps full-rate scanning active. Any controller interrupt may wake the
system. There is no gesture filter or double-tap detection in this path.
Tasktree 31 records simulated wake toggles and DT validation.

For the supervised test, identify the bound `st,stmfts5` client at
address 0x49 and keep its input device open. Check normal touch after two
suspend cycles using the power key to wake. On the wake candidate, record
the client's original `power/wakeup` setting and test with it enabled.
Confirm the wake reason, touch coordinates, unwanted wakes and current
draw. Restore the original setting and verify power-key resume again.
Check the firmware trace after a second boot. No phone result or claim
about controller-resident firmware follows from the host tests.

## Other host checks

- The LC898219 V4L2 driver was missing from Kconfig despite an existing
  Makefile rule and module request. Check physical near/far focus and
  reopen after suspend. LC898123 stabilization remains unselected pending
  source provenance review.
- Simulated DRV2624 bridge tests cover delayed rumble, repeat, cancellation,
  erase, zero gain and the five-second bound. Confirm vibration and stop
  on hardware. The bridge still plays one effect at a time.
- The SM8250 machine driver fix covers three shared MI2S branches. Sunfish
  uses TDM. Audio and the Venus codec fallback still need hardware tests.
  No conclusion about DSP or codec firmware independence follows.

Run the USB recovery, display, rumble and packaging fixtures offline with

```sh
python3 -B -m unittest discover -s codes/os/spectre-nix/tests -p 'test_sunfish*.py' -v
```

Local Tasktree attachments under `dist/os/evidence/sunfish-20261212/`
include dirty-tree records, callback tests, build commands, schema results
and hashes. Only the copy named missing-supply.dtb deliberately omits a
panel supply for a negative schema test. Never boot that fixture.

## Early USB report for a future RAM test

The existing [RAM image builder](../devices/pixel-4a/firmware/nfc/build-ram-probe.py)
accepts `--display-only` for a separate diagnostic. It uses the staged
DTB and a static ARM64 BusyBox, without NFC modules or firmware trace
output. It reports driver bindings, wake policy, connector and backlight
attributes, active modes where available, and counts of DCS failures.
It never opens an input event device, changes brightness or mounts
phone storage. An idle input device is expected during this probe.

The USB ACM product is `Sunfish display probe`. Capture the section from
`SUNFISH_DISPLAY_BEGIN` through `SUNFISH_DISPLAY_END`. The timer requests
a reboot after 35 seconds. Only if that command returns does the same
shell wait five more seconds and request a SysRq reset. A hang in the
reboot command itself can prevent the second request.

Two offline builds produced the same image. The AVB footer uses the
NONE algorithm and checks integrity only. The previous mainline DTB
was rejected by the bootloader, so this image has no verified boot path.
Do not substitute it for the separate U-Boot recovery diagnostic. See
Tasktree 32 for the exact build, BusyBox GPL source hash, archive checks,
and QEMU shell test. The tests covered the collector and shell syntax,
without booting a kernel.

## Offline EFI handoff

The separate USB control in [Gate 00](../devices/pixel-4a/firmware/GATE-00-RECOVERY.txt)
must return to Android under supervision before testing Linux.
Tasktree 35 checked a second wrapper with an embedded EFI zboot kernel,
mainline device tree and diagnostic initramfs. The boot command calls
U-Boot's in-memory EFI loader, then requests reset if control returns.
The loader installs the supplied FDT and initramfs. Its board control
tree and the outer Android bootloader tree are separate inputs.

Two builds matched. Linked offsets and bytes matched the staged kernel,
DTB and independently unpacked diagnostic ramdisk. The first wrapper
(5abfa479) is an offline reference only. The general-purpose Linux kernel
still includes UFS and MMC. Disabling storage in U-Boot alone does not
prevent Linux from probing it. EFI handoff, Linux startup, USB output
and recovery remain unverified.

Tasktree 36 supersedes that offline reference with f42acc16. The builder
uses pylibfdt to check the board and all three storage controllers.
The complete decompiled tree changed only at UFS status. Both MMC
controllers already had disabled status. The regular kernel artifacts
still match their manifest. Python 3.12 and 3.14 set different gzip OS
bytes in the initramfs header. The decompressed archives match exactly,
and repeated builds with the same toolchain match byte for byte.
This describes the packaged DTB. Check the live DTB on first boot.

For the Linux diagnostic only, start the following on the host from
the SpectreOS workspace before an approved, supervised boot. Replace
the example port with the phone's USB topology name from sysfs.

```sh
python3 codes/os/spectre-nix/scripts/capture-sunfish-display.py 1-3.2
```

The reader accepts the original port and its USB companion when sysfs
confirms a reciprocal pairing on the same root hub socket. It waits
up to 60 seconds for the expected port, VID, PID,
product and diagnostic serial. It opens the matching ACM node read-only,
sets raw mode to avoid echo and rejects incomplete, oversized or malformed
frames. It prints one report to stdout. Exit status zero means capture
succeeded. A report can contain no bound panel or backlight. Inspect the
values and record separate visual observations and recovery evidence.

Tasktree 41 supersedes the f42acc16 diagnostic. Static BusyBox rejected
the old tail shorthand. Both collectors now use the explicit line count
option. The corrected EFI diagnostic SHA-256 is
`99705b28790c283cc76f6c1e53e1fae1b0791a9441acb29e0a14bf5d6aeb6f96`.
The actual ARM64 BusyBox applets ran under QEMU against simulated sysfs
and debugfs, and the host reader accepted their report. Those fixture
values are synthetic. The uname output belongs to the test environment.
The first supervised test remains the independent USB-only control.

## Current diagnostic selection (Tasktree 43)

Use **707258c7** only for the first supervised USB recovery control.
The later offline Linux candidate supersedes 99705b28. Its SHA-256 is
`884a796111a9e4fe36291f78238967c8b599ca228a7d7bbc9fc8a834e18958a9`.
The two diagnostics use different boot commands. The recovery runner
accepts only the first one.

The Linux collector retries USB controller binding up to ten times,
one second apart, with the reset timer already running. It reports the
running board compatible and UFS and MMC status properties. Missing
status is inconclusive. The actual ARM64 applets and host receiver passed
with fixtures, including an unavailable property. Only the packaged DTB
has been checked for the storage change. The enabled nodes, four panel
supply references and built-in driver selections are in Tasktree 42.
The separate NFC image still has no verified boot path.

## Haptic controller selection (Tasktree 46)

The bridge identifies the Sunfish board, GENI adapter at 0xa8c000 and
TLMM at 0x3500000 by the live OF links. It checks each open device's
major and minor against sysfs, including explicit path overrides.
An absent or ambiguous controller fails before GPIO assertion. The
existing service retries on failure. Short I2C register writes now fail.
Fixture tests cover renumbering, an occupied adapter, a mismatched
descriptor, a wrong chip ID and cleanup. The sysfs layout, physical
vibration, stop timing and service retry still need a mainline boot.
The older rootfs predates this change. Tasktree 69 verified it in a
separate offline image.

## Package and recovery checks

The [source audit](sunfish-source-audit.md) separates firmware-package
selection from module license declarations. Tasktree 47 evaluated the
full Nix system in an isolated store with blobFreeExperiment enabled.
The dependency check covered 10,626 graph members and 6,306 derivation
names. It found no forbidden or missing names under its rules. The
imported haptic source matched the updated script and neard was wanted
by multi-user.target. Tasktree 48 built the kernel package, verified the
store path and compared the kernel, DTB and all 807 modules to the host
build. This was not a new root filesystem build.

The [recovery runner](../scripts/run-pixel4a-uboot-ram-probe.sh) now
takes --preflight-only for Android checks. The attached phone passed
that mode. Ten mock scenarios cover preflight, transfer gating and
return. Tasktree 28 subsequently ran the supervised path on the phone.

## Offline system verification

The local application snapshot failed to compile in libbhoo at calls to
`clip_rect`, `push_rect` and `push_outline`. Tasktree 68 used applications
and libraries from workspace commit `4af0b2d9` with the current kernel,
services and haptic bridge. This leaves the local edits intact. The test
result applies to that combination only.

Tasktree 69 verified the kernel, initrd, system and ext4 image in a
separate Nix store. The generation checker passed the boot file and
cfg80211 checks. Read-only inspection found both neard and the haptic
service in multi-user.target.wants. The haptic script and the st-nci,
st-nci_i2c and lc898219 modules matched their checked inputs byte for
byte. All 39 Sunfish host tests passed.

Evidence lives under `dist/os/evidence/sunfish-20261212/continuation/`.
See `check68.log`, `stage69.log`, `files69.log` and
`generation69/SHA256SUMS`. This image assumes the older userdata layout.
Keep it offline. Tasktree 70 later fixed the native GLES build and
verified all seven changed ARM64 app packages in a separate Nix system.
The task 69 ext4 image still uses the committed app snapshot.

## Supervised USB boot (Tasktree 28)

Fastboot accepted the 707258c7 USB-only control. The host observed the
expected ACM device, product and lab serial. The same phone returned to
Android build TQ3A.230805.001.S2 on slot B with boot completed and the
animation stopped. Android reported `watchdog`. This trial does not
establish that the planned reset executed. The Linux diagnostic is a
separate test under task 51. See the three observer28 logs in the
continuation evidence directory.

## Linux trials and recovery

Fastboot accepted three temporary images. Each returned to the original
Android device, build and slot B with boot completed. Android reported
`watchdog` after each trial. The actual reset path remains unknown.

| Task | Image SHA-256 prefix | Observation |
| --- | --- | --- |
| 51 | 884a7961 | No display ACM report during the 60-second window |
| 73 | 7000e4b4 | No pre-command or return marker and no Linux report |
| 74 | a7214b4c | No markers or report with the EFI kernel in the Android RAM payload |

The last trial reduced U-Boot from 13.27 MB to 1.83 MB. The Linux kernel,
storage-disabled DTB and initramfs matched the earlier diagnostic.
The host verified the new range and SHA-256 checks with valid, out-of-range,
corrupt and wrong-size payloads. Whether the phone reached those checks
remains unknown. Missing USB evidence cannot establish a panel defect.
See `live51.log`, `live73.log`, `live74.log` and `return74.log` under the continuation evidence directory.

The boot runners use `--before-boot` for preflight. The ordinary recovery check remains separate. All 42 host tests and 64 simulated runner cases passed.

## PM6150 learned capacity (Tasktree 76)

The mainline QGauge callback read two bytes into a four-byte result
and multiplied the entire integer by 1,000. A host test using the
actual callback and a simulated SDAM read reproduced an incorrect
`charge_full` value when the caller reused a result. For 3,080 mAh
and a previous value of 65,536, the old callback returned 68,616,000
µAh. It now returns 3,080,000 µAh. The change reads a little-endian
16-bit quantity into a local variable and requires a complete read.

Fourteen of 22 cases failed before the patch, including two simulated
short reads. All passed afterward. The Sunfish kernel zero-initializes
stack variables, so the reused-value case does not establish a failure
in a fresh sysfs read. The driver reports charge capacity separately
from percentage, health and charging control.

The incremental kernel build changed only `qcom_qg.ko.zst` among 825
manifest entries. The separate offline Nix system uses the task 70 app
snapshot and the new module. Following its kernel-modules link confirmed
the exact module hash. The earlier ext4 image and RAM tests predate the
change. See `qg76.patch`, `qg76.py`, `compare76.log` and `check76.log`
under the continuation evidence directory. Hardware validation is open.

## Charger reporting (Tasktree 77 and 78)

The Sunfish PM6150 charger uses the PM8150B fallback, which selects
SMB5 in the local driver. The [Sunfish register definitions](https://android.googlesource.com/kernel/msm/+/c6d66c401d23a399a453b64824bb74945e4708d3/drivers/power/supply/qcom/smb5-reg.h)
and [charger implementation](https://android.googlesource.com/kernel/msm/+/c6d66c401d23a399a453b64824bb74945e4708d3/drivers/power/supply/qcom/smb5-lib.c)
are GPL-2.0-only source references. The [public Linux SMB5 patch](https://lists.openwall.net/linux-kernel/2026/08/11/2722)
also identifies status register 2 for both generations. The existing
mainline helper masked the register address and read temperature register
7 on SMB5. It now tests the value from register 2, using bit 1 on SMB5
and bit 5 on SMB2. SMB5 temperature flags still use register 7.

With USB simulated online, SMB5 inhibit (0) now reports full and pause
(6) reports not charging. The SMB2 mapping is unchanged. The change
covers the base charge phase and raw fault flag. Android has additional
policy checks. No voltage or current limits or programming sequences
were changed.

The host harness compiled the actual driver callbacks with simulated
register reads. Before the fix each generation missed 128 of 256
overvoltage flag combinations. The separate phase test found 64 of
512 SMB5 cases incorrect. Both generations now pass all status byte,
phase, fault precedence, read error and temperature cases tested.
Only `qcom_smbx.ko.zst` changed in the 825-entry comparison against
task 76. The offline Nix system contains both corrected power modules.
See `references77.sha256`, `smb78.py`, `after78.log`, `compare78.log`
and `check78.log` in the continuation evidence directory. No test used
the phone.

## Offline boot and USB diagnostics, tasks 79 and 80

QEMU ARM64 virt ran the staged Image directly and the exact task 74
vmlinuz through the workspace U-Boot qemu_arm64 target using bootefi.
Both used the original task 74 compressed initramfs. Both reached
/init, emitted one complete report at about 16 seconds and restarted
at about 36 seconds. The reports identify linux,dummy-virt. The VM
had no attached storage, network or physical USB passthrough.

A separate test initramfs added Linux dummy_hcd, the existing cdc-acm
module and a guest reader. The uninstrumented rebuild matched the
original decompressed cpio exactly. Only the gzip OS header byte differed.
The gadget enumerated as 18d1:4ee7 with product Sunfish display probe
and serial displayprobe. A first reader in canonical mode translated
line endings twice. With raw mode as used by the host tool, ttyACM0
delivered 213 bytes. The production receive function accepted the bytes
and the decoded report matched the kernel log. Restart occurred at 35.94 s.

Evidence lives under continuation/virt79. See inputs.sha256, usb.sha256,
test.sh, module.sh, usb.py, read.c, check.py, direct.log, efi.log, usb.log,
verified.log and tests.log. Run the following from the workspace with
the evidence directory and build outputs present.

```sh
V=dist/os/evidence/sunfish-20261212/continuation/virt79
sha256sum -c "$V/inputs.sha256" -c "$V/usb.sha256"
python3 -B "$V/check.py" direct efi usb
```

This covers the generic EFI, init and gadget paths. The Pixel bootloader
handoff, Qualcomm USB controller and PHY, DSI, touch and backlight remain
unverified. Zero panel errors in a guest without a panel say nothing about
the physical display.

## Return to Fastboot after a display probe (tasks 81 and 82)

Task 74 used BusyBox reboot -f after 35 seconds. The task 81 wrapper
adds --return-bootloader for the display probe. The builder checks
the kernel's built-in PON and SPMI support and the Sunfish PON
mode-bootloader value. The small AArch64 helper requests Linux
RESTART2 with the command bootloader. If the syscall fails, the old
reset fallback remains. An earlier watchdog, U-Boot error or missing
PMIC handler can still lead to Android.

The rebuilt 639fde0b image reproduced exactly. The Linux kernel and
both DTBs were unchanged. QEMU ran the new initramfs with the staged
Image, delivered a valid report and logged the bootloader command at
36.75 seconds. This verifies the kernel request only. The actual
bootloader destination depends on Pixel hardware and firmware.

The task 81 runner accepts the same unlocked Sunfish on slot B in
Fastboot and preserves the report reader's exit status. Android return
is a separate failure. The runner issues no follow-up reboot. All 20
mock scenarios and 44 Sunfish tests passed. Evidence under continuation
includes probe81.sh, probe81.sha256, probe81-verify.sh, verify81.log,
virt79/boot81.log, run81.sh, mock82.log and tests82.log.

Keep the timed diagnostic temporary. A persistent SpectreOS install
needs a boot image with a real userspace and no diagnostic reset timer.
Verify the USB stage markers, Linux frame
and Fastboot return on the phone before relying on this path.

## ARM64 sunfish_ram command test (task 83)

The QEMU board build used byte-identical sunfish_ram.c and sunfish_data.S
and the task 81 compressed kernel, hash metadata and initramfs. Test-only
Kconfig changes allowed the command on virt. A simulated previous-stage
FDT at 0x47000000 described the kernel at 0x48000000. The Linux DT was
generated by QEMU with firmware present and included google,sunfish as a
second compatible string to exercise the command's board check. This
string is synthetic. The test did not exercise the Pixel's ABL, DRAM map,
USB hardware, physical display or Fastboot implementation.

The initial DT dump without firmware advertised a missing PL061 device.
The guest panicked in amba_read_periphid. Using the matching firmware
configuration fixed the emulator setup. With one kernel bit flipped,
the command returned before EFI boot. With the original kernel the
receiver accepted one complete report and Linux requested bootloader
restart at 35.984 seconds. See continuation/virt83/verified-run.sh,
check.py, retry-good.log, retry-bad.log, verified.log and hashes.

## Compressed module registration (task 84)

A diskless ARM64 virt guest ran the task 78 Image. The 65 compressed
modules matched the task 78 Nix kernel package byte for byte. The guest
used finit_module with MODULE_INIT_COMPRESSED_FILE and checked each
module's live state. It observed 26 driver registrations including the
PM6150 gauge and charger, NFC transport, camera sensors, focus actuator,
CAMSS, audio codecs, Bluetooth, ath10k and CDC ACM. It then removed the
modules in reverse dependency order and verified the sysfs entries
disappeared. Both cycles passed and kernel taint remained zero.

See continuation/mod84/{modules,guest.log,verified.log}. From the
workspace, run bash on mod84/run.sh and Python on mod84/verify.py with
the saved task 78 build and task 79 emulator available. The minimal
guest omitted regulatory.db. Task 85 tested that dependency separately.
Module registration on virt does not exercise Pixel hardware probes,
firmware execution, streaming or suspend. Task 52 still requires the
actual device.

## USB capture diagnostics (task 86)

Replaying five synthetic histories against the task 81 host reader gave
the same final absence error for an empty socket, incomplete descriptors,
an unrelated product using the same USB IDs, a recognized display gadget
without ACM, and a denied serial open. The updated reader reports link
changes on the original port and verified companion. It distinguishes
missing device nodes and permission failures while continuing to retry.
Only the exact display identity can open a serial endpoint. The reader
emits fixed labels without copying device strings into the log.

All 48 host tests passed, including a simulated marker, disconnect and
valid report on the companion port using a pseudoterminal. The earlier
guest reports still pass. See continuation/usb86/before.log, after.log,
tests.log and recheck.log. Past timeouts do not reveal which history
occurred. Use the updated reader with the task 81 runner on the next
eligible physical trial and save stderr alongside the report.

## Rear camera link selection and probe cleanup (tasks 87 and 88)

The compiled Sunfish DTB declares four CSI-2 lanes for each sensor,
636 MHz for IMX363 and 360 MHz for IMX355. Both camera endpoints
link back to their respective receiver ports. The rear driver computed
an endpoint frequency bitmap but still offered the 1920×1080 mode
mapped to 321 MHz. A four-lane ARM64 test reproduced that selection
with only 636 MHz allowed.

The rear driver now keeps the modes allowed by the endpoint per sensor.
Frame size enumeration, initial and nearest formats, link frequency
menu and initial pixel rate use that selection. On the current Sunfish
DTB a 1920×1080 request negotiates 4032×3024 at 636 MHz. A board
declaring both frequencies still gets both modes. No sensor timings,
register tables or board properties were changed. Native 1080p on this
board needs evidence of support for its link rate or a validated mode
at the existing link rate.

The ARM64 guest exercised the real V4L2 control and format callbacks
with a simulated unpowered client. The two lane counts, three nonempty
frequency masks and two resolution requests produced 16 failed
assertions before the fix and zero after. A separate probe harness
injected reset GPIO errors after allocating an endpoint frequency list.
Deferred probe, missing GPIO and busy GPIO each leaked the allocation.
All three now free it once and return the original errno. The invalid
lane control case still returns EINVAL and frees the allocation once.

See continuation/camera87/{test.inc,run.sh,verify.py,before.log,final.log}
and continuation/camera88/{mock.inc,test.inc,run.sh,before.log,after.log,
combined.patch}. The harnesses substitute test entry points in temporary
modules. Use the normal kernel module for deployment. Neither simulation
checks physical sensor identification, CSI-2 streaming, focus or OIS.
Task 56 remains open.

The combined task 88 kernel build changed only imx363.ko.zst among
825 artifacts compared with task 78. Its SHA-256 is
527321a30d6099f8315b4eafc99e2fd6088d6b400f4942a44f5c07654825689f.
The local Nix system contains the matching module. The 1,428-member
closure audit reported zero unreviewed firmware paths. Repeating the
task 84 registration test on this generation passed twice. See
continuation/compare78to88.log, check88.log and
camera88/module-check/verified.log.

## Panel reset and regulator recovery (task 91)

The ARM64 guest ran the panel callbacks with simulated reset and
regulator operations and a virtual DSI host. The Linux backlight core
and DCS brightness encoder were real. The host checked high byte first,
high-speed transfer and flag restoration across 0 through 1023. A request
for 1024 failed before transmission. An injected error at 513 preserved
the cached request. Ten blank, unprepare, prepare and unblank cycles
sent zero while blanked and restored 513. These checks passed before
and after the patch.

With skip_reset enabled, unprepare asserted reset and prepare never
released it. The driver now skips the pulse but still releases reset
and waits for settling. When regulator_bulk_disable failed and rolled
back, prepare took another enable reference. The driver now retains
the existing reference and retries release at shutdown or removal.
This assumes a successful rollback by the regulator core. A second
regulator failure during rollback and physical rail state remain
untested. The existing keep_rails fallback can still report prepare
success after three failed DCS attempts. Check the kernel log before
concluding the panel initialized.

The simulated error cases went from five failed assertions to zero.
The kernel comparison against task 88 changed only Image and vmlinuz
among 825 files. The offline Nix system passed the 1,428-member closure
audit. See continuation/panel91/{run.sh,mock.inc,test.inc,before.log,
after.log,panel.patch}, compare91.log and check91.log. Physical display,
brightness and resume checks remain open under task 13.

## Touch and haptic cancellation (task 92)

The ARM64 test registered a virtual ten-slot input device and exercised
the STMFTS suspend callback with simulated power and wake policy. The
input core retained 1,000 active slots over 100 suspend cases without
a subsequent touch frame. An empty DROP_UNUSED frame under the driver
mutex now clears them all. The expanded host harness checked 100 cycles
per scenario with interrupted resume and alternating wake policy.
Regulator and IRQ enable counts balanced. The I2C core owns IRQ wake
arming. Physical wake delivery remains unverified.

A simulated 500 ms interruption caused a delayed 20 ms pulse to start
late and a repeat to remain scheduled. The haptic bridge now waits on
an absolute CLOCK_BOOTTIME timer alongside uinput and discards expired
pulses. It processes queued cancellations before the timer. This does
not wake the phone or guarantee a physical stop while userspace is
frozen. Verify actual motor behavior under task 54. The full Nix system
uses Python 3.14 and the kernel has CONFIG_TIMERFD enabled.

All 52 host tests passed, including timer readiness with a real pipe.
Only Image and vmlinuz changed in the 825-entry kernel comparison.
The Nix closure contains the revised haptic script. The cc9d18b09 RAM
diagnostic contains the revised kernel and no haptic daemon. Its full
hash is recorded in probe92.sha256. See continuation/input92 for
the guest and host harnesses and logs, plus compare92.log, check92.log
and verify92.log. Hardware tests remain open.

### Task 93 — IMX363 locking and LC898219 restore

Use continuation/camera93/run.sh after for future format tests. The older
camera87 harness took the sensor lock around enumeration and would now
deadlock. In the single-threaded ARM64 guest, instrumentation at the
format helper found 26 calls without the mutex across open, media bus
code and frame size queries. Scoped guards protect the flip controls.
The rerun found zero unlocked calls and all 12 lane and frequency cases
passed. The camera88 probe regression also passed. This checks lock
state in the test thread, with no concurrent stress or real sensor.

The host lens harness exercised 1,024 positions with native and fallback
transfers and failures at each step. An aligned restore used to send the
target twice, allowing the second transfer to fail after success. The
driver now returns after the existing settling delay. Duplicate steps
fell from 128 to zero. A failed intermediate park still attempts zero,
and a failed final park or restore reports EIO. Physical movement and
image capture remain open under task 56. The separate LC898123F40 OIS
node has a source file and Makefile entry but no selected driver in
this build. Its initialization and firmware needs remain unverified.

See continuation/camera93 for before and after logs, lens.py, changes.patch
and module-check/verified.log. Only imx363 and lc898219 changed in the
825-file comparison in compare93.log. The 1,428-entry closure passed
check93.sh and the guest loaded and removed 65 modules twice with zero
taint. All 52 Sunfish host tests passed.

### Task 95 — Adreno 618 startup

The task 88 and 94 kernels both enable DRM_MSM, MDT, PAS and SM7150
GFX clock support. Both normal DTBs select the full GMU and carry the
same ZAP path. Neither config embeds extra firmware. Both 1,428-member
closures expose only regulatory data under the two conventional firmware
trees. This check excludes bootloader state and other partitions.

The GPL-2.0-only Linux sources in drivers/gpu/drm/msm/adreno select
the qcom,sm7150 entry in a6xx_catalog.c for chip 0x06010800. Run
`python3 codes/os/spectre-nix/devices/pixel-4a/firmware/gmu/test-adreno-loader.py codes/kernel`
to compile the actual lookup functions in adreno_gpu.c with name-only
stubs. Eleven cases passed. The first successful location determines
later lookups unless a board explicitly names its GMU image.

| Component | Startup evidence | Remaining work |
| --- | --- | --- |
| SQE | First lookup tries qcom/a630_sqe.fw, the bare name, then the prefixed helper path. An empty fixture stops here with ENOENT on both DT variants. | The MIT SQE register-list lock model passed 10,000 writer rounds. QRisc assembler unavailable for a fresh probe rebuild. Packet probes still lack a complete engine. |
| GMU | Standard DT selects a630_gmu.bin after SQE. The separately built GFX wrapper skips this lookup. | The MIT mainline HFI layout and endpoint test passed with UBSan. Clock, voltage, power transitions and hardware operation remain unverified. Keep the wrapper opt-in. |
| ZAP | Both variants retain qcom/sm7150/google/sunfish/a615_zap.mbn and memory@98f95000. The DT name overrides the catalog. The loader calls qcom_mdt_load and qcom_pas_auth_and_reset. | No verified public Sunfish source, license or accepted signing path. Missing file ENOENT differs from the ENODEV path in a6xx_gpu.c. An image for another device cannot establish acceptance. |

The pinned linux-firmware [WHENCE](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/e2c1b151087b2983249e106868877bd19761b976/WHENCE)
lists SQE and GMU under [LICENSE.qcom](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/e2c1b151087b2983249e106868877bd19761b976/LICENSE.qcom)
and the Qualcomm notice. The license restricts redistribution to binary
form. Both stay excluded from the FOSS candidate. The index has no
a615_zap.mbn entry. Only the index and license were fetched and checked
against linux-firmware.nix. No vendor firmware was used in the tests.

Run `bash dist/os/evidence/sunfish-20261212/continuation/gpu95/run.sh`
from the workspace with the saved builds and metadata. See result.log
for dirty-tree source hashes, DTB hashes and host results. Task 58 needs
a live firmware request trace and renderer identity with a completed GPU
submission. Panel scanout or software rendering alone cannot prove this.

### Task 96 — WCN3990 wireless startup

The task 94 DTB enables wifi@18800000 and the Bluetooth child of
serial@88c000. Both module aliases match. The Wi-Fi node sets
`qcom,ath10k-calibration-variant = "google_sunfish"`. The UART has
a 3,200,000 baud limit and keep-power. Neither child overrides firmware
names. Five wireless modules matched their realized Nix copies. The
conventional firmware trees contain only regulatory data.

| Input | Linux selection | What the phone must establish |
| --- | --- | --- |
| Wi-Fi board data | At QMI MSA ready, ath10k/qmi.c uses the live board and chip IDs. Under ath10k/WCN3990/hw1.0, core.c searches board-2.bin for `bus=snoc,qmi-board-id=<hex>,qmi-chip-id=<hex>,variant=google_sunfish`, then drops the variant, then the chip ID. API 1 tries board-snoc-<device>.bin then board.bin. | Record the actual board key and matched entry. A generic fallback alone cannot establish calibration suitability. |
| Wi-Fi firmware and calibration | The core tries optional ath10k/pre-cal-snoc-<device>.bin and cal-snoc-<device>.bin, then firmware-6.bin down to firmware-2.bin in the hardware directory. Failure of all firmware APIs stops probe. | Establish QMI service availability, board transfer, firmware-ready indication and the selected API. The staged Sunfish wlanmdsp.mbn is a separate executable candidate. No direct request for it was found in the SNOC driver or Wi-Fi DT node. |
| Bluetooth patch and NVM | With no override, btqca.c derives the crbtfw suffix from ROM bits 11–8 and 3–0. After the patch, it requests crnv with the same suffix and an extra u for SoC ID 0x40014320. A missing crnv21u.bin does not fall back to crnv21.bin. | Log each request and result. The previous Android 21 observations do not identify the mainline path. If patch lookup fails first, NVM may never be requested. |
| Controller ROM | hci_qca.c handles ENOENT and EAGAIN from setup by setting QCA_ROM_FW and continuing with in-band sleep disabled. Other errors enter the power-off and retry path. | Determine whether ROM mode is usable. Check reconnect and suspend independently. A registered HCI device alone cannot confirm patched operation or open controller code. |
| Regulatory data | Task 94 guest accepted the plain and compressed signed database, rejected missing data and a damaged signature, then recovered. All task 85 test file hashes matched. | Check live regulatory state separately from radio operation. |

The pinned [WHENCE index](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/e2c1b151087b2983249e106868877bd19761b976/WHENCE)
lists generic WCN3990 board data, firmware-5 and wlanmdsp plus the
21 and 32 Bluetooth pairs and crnv32u. It lacks crnv21u. The
[Qualcomm Atheros terms](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/e2c1b151087b2983249e106868877bd19761b976/LICENSE.QualcommAtheros_ath10k)
restrict redistribution to unmodified binaries for specified hardware.
The Bluetooth entries also reference qca/NOTICE.txt. Metadata matched
linux-firmware.nix pins. No vendor firmware or board data was examined.

Run `python3 codes/os/spectre-nix/devices/pixel-4a/firmware/test-wireless-selection.py codes/kernel`
to exercise extracted driver branches with synthetic IDs. In the saved
evidence directory, continuation/wireless96/run.sh repeats the guest test
and check.py uses the evidence Python environment for DTB and package
checks. See check.log and guest.log. Task 59 remains open for both radios.

### Task 97 — audio and video dependencies

The task 88, 94 and 97 builds have identical DTBs, module aliases and
modprobe blacklists. Eight media and IPA modules in each realized system
matched their build outputs. The PAS loader is built in. The empty
modular alias results for ADSP and CDSP in routes.log are expected.

| Route | Selection and remaining dependencies |
| --- | --- |
| TDM playback | Q6AFE port 40 through Q6ADM to left and right CS35L41 amplifiers at 0x40 and 0x41. The machine and amplifier modules remain blacklisted after earlier boot stalls. Speaker protection selects WM ADSP profile 9, spk-prot. Trace any .wmfw and coefficient requests before testing output. |
| TDM capture | Q6AFE port 57 through Q6ADM to I²C RT5514 at 0x57. The SPI and I²C modules share the OF alias. DSP voice wake can request rt5514_dsp_fw1.bin and fw2 or the RT5514P set 1 through 4. The control path alone does not establish a requirement for ordinary PCM capture. |
| DSPs | Both TDM routes depend on APR services and Q6AFE clocks under the manually started ADSP. CDSP is configured for automatic startup. Their PAS names end in adsp.mbn and cdsp.mbn under qcom/sm7150/google/sunfish. Neither file is supplied by the checked FOSS system. |
| IPA | The sc7180 fallback matches ipa, which remains blacklisted after earlier reset reports. The node names ipa_fws.mbn. No startup or audio dependency was established. |
| Venus | Disabled in the DTB. No firmware override. The driver default is qcom/venus-5.4/venus.mbn. The staged Sunfish name differs and no replacement was validated. |

The SM7150 Venus table now requests the DT names vcodec1_core,
vcodec1_bus and vcodec1 for the MVS1 coprocessor. All seven clock and
four domain names match. The single codec count and power sequence stay
unchanged. No DT or blacklist was changed.

The card shares one pin state between playback and capture. The driver
now releases the pins on the last close and unwinds clock and pin state
on failed startup. It propagates clock lookup errors while preserving
the optional clock path. The mock exercises both close orders, failed
second streams, format and clock failures, and secondary MI2S cleanup.
The expanded test went from 26 failed assertions to zero. It simulates
clock and codec calls and cannot establish actual rates or DSP behavior.

Only snd-soc-sm8250 and venus-core changed among 825 verified kernel
artifacts. The ARM64 guest cycled 65 modules twice with zero taint.
All 52 host tests passed. Evidence is under continuation/media97 in
test.py, before.log, after.log, routes.py, routes.log and module-check.
See build97.sh, compare97.log and check97.log in continuation. Task 60
still needs hardware evidence for concurrent streams, suspend, DSP
requests and actual video processing.

### Task 98 — modem, data and GNSS

The task 97 DTB enables the SM7150 modem and IPA. Neither requested
image is present in the two conventional firmware trees. The kernel
config has QRTR, GLINK over SMEM, QMI helpers, RMTFS memory, PD mapper
and the Q6 PAS loader built in. RMNET and IPA are modules. The generic
GNSS class is modular without a configured serial or USB GNSS driver.

| Stage | Verified path and remaining dependency |
| --- | --- |
| Modem | drivers/remoteproc/qcom_q6v5_pas.c selects mpss_resource_init with automatic boot off, PAS ID 4 and the DT override qcom/sm7150/google/sunfish/modem.mbn. The loader calls qcom_mdt_pas_load and qcom_pas_prepare_and_auth_reset. No publishable candidate or verified authorized signing path was identified. The modem partition image is a separate open item. |
| Storage and startup | The DT client ID 1 matches /dev/qcom_rmtfs_mem1. Both rmtfs and tqftpserv are wanted by multi-user.target. Device arrival can also start rmtfs. The [pinned rmtfs source](https://github.com/andersson/rmtfs/blob/695d0668ffa6e2a4bf6e676f3c58a444a5d67690/rmtfs.c#L479-L507) shows that the packaged -P -s selects raw EFS storage and remote processor synchronization without the read-only flag. Preserve the existing normal configuration. Keep this service masked during temporary evidence-only boots to avoid EFS writes. A RAM boot alone does not isolate storage. |
| Control | The kernel provides the QRTR registry. ModemManager has a systemd D-Bus alias, Qualcomm SoC plugin and IPA port rule. Its build and libqmi both enable QRTR. This proves neither a responding modem nor SIM, call or messaging functions. |
| Data | The sc7180 fallback matches IPA. With neither modem-init nor qcom,gsi-loader set, ipa_main.c selects host loading when PAS is available and otherwise defers. The DT requests qcom/sm7150/google/sunfish/ipa_fws.mbn and the driver authenticates it through PAS. Preserve the IPA boot blacklist from task 97. RMNET availability alone cannot establish packet service. |
| Location | drivers/soc/qcom/qcom_pd_mapper.c maps gps/gps_service to msm/modem/root_pd instance 180 for google,sunfish. The WLAN domain is separate. This static mapping does not prove a live QMI LOC or PDS service, a working receiver or a fix. |

Linux QRTR sockets, PD mapper and Q6 PAS carry GPL-2.0-only identifiers.
The registry offers GPL-2.0 or BSD-3-Clause and IPA carries GPL-2.0.
Mobile NixOS overlay metadata lists BSD-3-Clause for rmtfs and QRTR
9dc7a885. The tqftpserv override uses linux-msm revision 408ca1ed
and QRTR 5923eea9, also packaged as BSD-3-Clause. Nixpkgs lists
GPL-2.0-or-later for ModemManager 1.24.2 and libqmi tools, and
LGPL-2.0-or-later for libqmi 1.38.0 and libqrtr-glib 1.2.2.
These package declarations do not grant rights to the modem or IPA images.

The standalone [QRTR snapshot](../scripts/sunfish-qrtr-services.c)
asks the local registry once and reports only remote WDS, DMS, NAS,
WMS, PDS, VOICE and LOC presence. It sends no QMI commands and logs
no addresses, subscriber values or coordinates. Unseen means absent
from that snapshot. Advertisements can originate from any remote node.
A timeout or malformed response fails the check. The tool is separate
from the OS image. Build with
`aarch64-linux-gnu-gcc -static -O2 -Wall -Werror codes/os/spectre-nix/scripts/sunfish-qrtr-services.c -o snapshot`.

See continuation/cellular98 for check.py, check.log, record.c, record.log,
run.sh and guest.log. The diskless ARM64 guest returned seven unseen
services and passed three synthetic discovery, echo and removal cycles.
Use qrtr.c only in that guest. Task 61 needs a live registry snapshot,
remote processor state, authenticated startup evidence, RF-off restart
and separate functional checks with test equipment. Record only outcomes
for registration, data, SMS, voice and GNSS. No physical modem, partition,
subscriber or location access occurred.

### Task 99 — fingerprint service boundary

The normal DTB has a root platform node for the FPC lab, reset GPIO 91,
IRQ GPIO 90 and a 20 MiB no-map reservation at 0x9e400000. It exposes
no fingerprint SPI child. The task 97 kernel probe registers a control
interface and storage listener without loading the signed application.
See [source review](sunfish-source-audit.md#task-99--fingerprint-provenance).

The prior blob-free system still started both lab units when their device
conditions were satisfied. The new Nix selection excludes the two units,
the client and the helper directory from the experiment. Both audits
reject the prior build and accept task 99. The derivation check found
three earlier lab packages and the realized check found four entries
including the source directory. The closure dropped from 1,428 to 1,424
members with identical kernel and firmware inputs. Both other modes
were evaluated with placeholder paths and no vendor images. All 54
Sunfish tests passed.

See continuation/fpc99/{verify.py,verify.log,modes.sh,modes.json,
compare.sh,compare.log,tests.log} and continuation/check99.log.
Task 62 can check platform binding and absence of lab autostart without
reading control, storage, key or biometric data. Recognition and rear
sensor gestures remain unavailable in this experiment.

### Task 100 — keys, sensors and thermal zones

The Sunfish DT now requests the built-in interrupt-driven gpio-keys
driver explicitly. The previous polled compatible had no enabled polled
driver. Linux still matched the platform name gpio-keys, explaining
earlier successful presses. In QEMU, renaming the original node to
board-keys lost input. The corrected subtree delivered two KEY_VOLUMEUP
press/release pairs under each name with a simulated IRQ GPIO bank.
This test substitutes the GPIO controller and omits board pinctrl.

The DT retains PM6150L GPIO2, active low, with 15 ms debounce for
Volume Up (115). PM6150 PON handles Volume Down (114) and Power (116).
The gpio-keys schema and negative control passed. Of 825 compared files
only the Sunfish DTB changed. The Nix package matched and 54 tests passed.
The UFS-disabled RAM diagnostic reproduced byte for byte. Its launcher
was tested with simulated transports only.

The built tree has 25 TSENS channels across two banks and two SPMI
temperature alarms covering 27 thermal zones. Both ADC5 providers are
enabled and both ADC-TM5 nodes are disabled. The documented LSM6DSR,
LIS2MDL, TCS3701 and BMP380 lack named board nodes. Available I2C/SPI
matches for the first two and a sensor process domain entry do not
establish bus ownership or a working sensor service.

After task 52, task 64 should identify input devices by name and driver,
verify each key down/up on cold boot and resume, read thermal zones and
enumerate IIO and sensor services. Physical behavior remains unverified.
Evidence lives in continuation/keys100/ and continuation/{compare100.log,
check100.log,probe100.sha256,verify100.log,mock100.log}.

## Task 103 — integrated candidate

The incremental host rebuild used the existing object tree, ten jobs
and a separate integrated103-build output. Nix used the local store,
the src70 application snapshot and disabled substitution. The build
reused the task 100 system at bvvqb8db. All 825 manifest entries matched
task 100, including the 807 modules. Relative to task 88, Image, vmlinuz,
the DTB and five modules changed (imx363, lc898219, venus-core, st-nci
and snd-soc-sm8250). The effective config stayed identical.

Evidence is under `dist/os/evidence/sunfish-20261212/continuation`.
From there run `sha256sum -c integration103/SHA256SUMS` to verify the
64 recorded inputs and results. The source-before and source-after
logs bracket the repeated guest checks. They include workspace, kernel
and U-Boot revisions, Git status, diff hashes and selected untracked
source hashes. The kernel diff hash also matches build103.log.
The build was incremental. A clean-room reproduction remains open.

| Check | Result |
| --- | --- |
| Host and ARM64 | 54 host tests passed. A QEMU guest loaded 65 compressed modules and removed them in reverse order twice, with 26 driver registrations per round and zero taint. This minimal guest lacked regulatory.db. |
| Keys | The separate mock GPIO guest reproduced the task 88 renamed-node failure. The integrated DT delivered two press/release pairs with either name. Its test module taints only this separate guest. |
| DT | Normal and diagnostic trees passed targeted panel, STMFTS, ST NCI, IMX355 and gpio-keys checks. The schema compiler skipped the unrelated rohm,bu64748 binding with an invalid ID. IMX363 and LC898219 lack dedicated bindings here. |
| Nix | The audited graph had 10,622 members. All 1,424 closure paths passed the existing firmware path checks. The packaged modules, kernel and DTB matched host outputs. See the [source review](sunfish-source-audit.md) for limits. |
| Recovery | Two diagnostic builds reproduced task 100 byte for byte. All 21 simulated launcher cases passed. No physical return to Fastboot was tested. |

The full system includes writable rmtfs with -P -s. Keep it separate
from the task 51 diagnostic. The latter is `probe103-control/boot.img`
with SHA-256 `bb0b594bee5da146d3eaa90ee1f0b3de301133ad9ff817627571f1a6d5bc0df8`.
The unpacked boot payload matches the linked kernel descriptor,
diagnostic DT and initrd. Its 24-entry archive excludes rmtfs, udev and
systemd. All three injected startup path controls were rejected. UFS
and both MMC controllers are disabled. The init script mounts only
virtual filesystems. This does not establish what earlier stages do.

No phone boot, flash or userdata operation was performed for this task.
Tasks 51, 52 and 104 still need supervised physical evidence. The
diagnostic tests neither the full userspace nor actual panel output,
brightness, resume, device binding or the live firmware request set.

## Task 105 — integrated USB networking

The task 103 initrd selects NCM as its only gadget function. The
enabled Qualcomm DWC3 controller uses OTG with peripheral default.
The driver, configfs and NCM function are built in. The first stage
looks for an ext4 root labeled NIXOS_SYSTEM. Automatic formatting and
resizing are off. The normal system can still write data, including
through rmtfs. Keep it separate from the RAM diagnostic.

Two isolated ARM64 tests used the integrated kernel, a guest-only
dummy_hcd module, the packaged cdc_ether and cdc_ncm modules and
no external network or disk. Across two USB bind/unbind cycles the
first guest verified 24 Ethernet frames in both directions at 60, 512
and 1514 bytes. An earlier harness exited PID 1 after a send on a
down interface. The passing test raises the interfaces before binding
the sockets and sets the outgoing interface explicitly.

The second guest started the packaged dnsmasq executable with its
actual configuration before usb0 was ready. It moved the host side
into a separate network namespace. A BusyBox client received an
address in the documented range on both connections, with a /24
mask and no advertised router or DNS server. All four pings to
172.16.42.1 returned. The guest used a test init script and omitted
D-Bus integration. It did not run the real service manager, firewall,
SSH login or physical USB controller.

The usb0 address unit binds to the net device and NetworkManager
leaves it unmanaged. Generated firewall rules allow TCP 22 and UDP 67
on usb0. sshd disables root login and PasswordAuthentication. It enables
keyboard-interactive authentication and PAM. No claim of key-only
authentication or verified access follows from those settings.

The initrd gadget task matches the checkout source byte for byte.
It reads the first entry in /sys/class/udc during activation.
In a host mruby test of the gadget code with simulated directory
entries and file writes, an empty list led to a zero-byte write.
A populated list wrote the expected controller name. Physical timing
is unknown. Recheck late registration separately from DHCP behavior.

See continuation/usb105/{run.sh,guest.log,dhcp.sh,dhcp.log,check.py,
check.log,udc.sh,udc.log} and continuation/verify105.py.

The separate generation105 root filesystem has SHA-256
`bdd4ab2fe578bee14c21ef4c1e4a306e23cb4c88fbd6ff25c943c8d863ad6c2c`.
Nix verified the four output paths and the generation verifier checked
the boot files and cfg80211. Read-only ext4 inspection confirmed 16
unit links present and matched 13 unit or configuration files, the
haptic bridge and eight modules against their source or build outputs.
See continuation/generation105/SHA256SUMS, stage105.log, verify105.log
and files105.log. Task 106 tracks delayed controller registration.

## Task 106 — wait for a late USB controller

The original stage-1 gadget code selected the first entry in
`/sys/class/udc`. With delayed registration the first lookup returned
nil and the task completed without binding. The Pixel 4a now loads a
[device-specific scheduler check](../devices/pixel-4a/sunfish-usb-stage1.rb)
when stage-1 USB is enabled. After mount dependencies complete it yields
to other tasks until a controller appears. The two-second monotonic
timeout stays below the scheduler's three-second warning. After timeout
it logs a warning and lets boot proceed without USB. It does not retry
after that point. The shared Mobile NixOS tree is unchanged.

Run `ruby codes/os/spectre-nix/tests/sunfish-usb-stage1.rb early` and
repeat with `late` from the workspace. Both source load orders passed
ready, delayed, deadline and absent cases. The original task failed the
delayed case. All 54 existing Python tests also passed.

The isolated ARM64 guest used the task 103 kernel and task 106 initrd
with a test-only archive appended. It ran the packaged gadget sources
via the ARM64 loader against real configfs and dummy_hcd. It supplied
mounts and simulated the scheduler loop. The guest used no phone, disk
or external network. The ready and delayed cases took 0.04 and 0.88
seconds in these runs. Each transferred 24 frames over two connections.
The absent case completed in 2.03 seconds without creating a gadget.
This test does not exercise a complete boot or physical controller.

The rebuilt initrd SHA-256 is
`892fbeb0a4290a76404b613a01a3de9c939eab28e72a7bf591a05c4aac62a44f`.
The audit verified three firmware links with zero unresolved entries.
Only the system and initrd paths changed across the 1,424-member
closure. The new system starts with `64qz9xrx`. The task 105 ext4
image remains paired with its original system. Do not mix generations.

The generic autoResize flag is off, but stage1-nested-root.nix
separately calls e2fsck and resize2fs when its nested-label and size
conditions match. The normal initrd and writable rmtfs service remain
unsuitable for evidence-only boots. The task 103 RAM diagnostic stays
separate and unchanged. Evidence is under continuation/usb106/ including
baseline.log, guest.py, run.sh and verify.log, plus check106.log and
system-check106.log in the parent directory.

## Task 107 — separate RAM module diagnostic

The embedded control builder accepts an optional `--check-cdc-acm`
argument with the pinned SHA-256 of the host kernel's SHA256SUMS.
Use the exact build in continuation/probe107.sh. The new image under
`continuation/probe107-control/boot.img` reproduced SHA-256
`24169d32be92f052190500ea820cd93b63bef1d828e9d31979e30e2d99f48b58`.
The original display-only image and its initrd stayed identical.
Both images retain the same storage-disabled Linux DT. The separate
probe uses a BusyBox build with sha256sum and one module. Its archive
excludes rmtfs and the nested-root setup.

The host checks vmlinuz, config, DTB and compressed cdc-acm against
the pinned manifest. It verifies the module architecture, name,
dependencies and release. The report labels the kernel and compressed
module hashes as staged. U-Boot checks the supplied kernel payload.
Linux compares uname and the unpacked module hash before insmod and
checks the live state and USB driver link. This tests module loading
and host driver registration. The display serial gadget is built in.

In an ARM64 guest with a test-only dummy controller and reader, the
first report arrived before raw mode and contained doubled newlines.
The corrected probe runs the check before the existing five-second
settling delay. The capture script decoded a complete frame. Wrong
release and corrupted-module guests skipped insmod. All three guests
requested bootloader restart. The 57 host tests, four staged-input
rejections and 21 simulated launcher cases passed.

After task 51 and supervised recovery, task 52 can use the separate
run107.sh launcher. Check the captured frame alone with
`python3 module107/check-phone.py REPORT` from the continuation
directory. The verifier rejects the guest frame and checks board
identity, reported storage state and build hashes. A synthetic positive
and six negative controls passed. Check the physical device, actual
Fastboot return and cold boot separately. No phone was contacted here.
See module107/verify.log, reject.log, report.txt and test-phone.log,
plus verify107.log and mock107.log.

## Task 108 — early firmware request results

The storage-disabled RAM probe accepts `--trace-results` with the RAM
kernel and bootloader return enabled. U-Boot adds
`trace_buf_size=64K trace_event=firmware_request:result` to the EFI
command line. The helper samples tracefs after the display check.
It exports up to 48 results as inventory categories and integer status
codes. Unknown names become `unlisted`. Keep raw tracefs data private.
A category cannot identify a particular file or establish its license.

Check fw_event, fw_active, fw_skipped, fw_truncated and fw_loss before
using a result. Unknown loss counts, dropped records and partial reports
limit interpretation. An empty trace covers only the observed interval.
Remote processor states are snapshots. The diagnostic never starts a
processor to trigger requests.

The repeated probe108-control/boot.img SHA-256 was
`2c5fb2254a3086ac7ce2cd194926c8dcb86828a2819b33104d46f155c5c9ba29`.
The previous two images remained unchanged. All 62 host tests and 21
simulated launcher cases passed. Four direct Linux QEMU boots used
test-only initrds and the host USB frame reader. Three synthetic requests
returned 0, -2 and -2. Separate controls reported empty and unavailable.
With 5,000 requests the receiver saw 48 results, loss and truncation,
and an incomplete report. See continuation/trace108/verify.log and the
four .report files. These tests supplied kernel arguments directly.
EFI argument delivery, actual Sunfish requests, remote processors and
hardware recovery remain unverified. Keep run108.sh separate from
the display and module baselines for tasks 51 and 52.

## EFI trace activation and haptic gain (tasks 109 and 110)

The ARM64 QEMU U-Boot harness ran the unchanged sunfish_ram command
with the task 108 kernel, metadata and initrd on a virtual board.
One corrupted kernel bit caused rejection before EFI. The intact
payload passed both trace arguments through EFI. Linux registered
cdc_acm, reported enabled tracing with no events or loss, and requested
bootloader restart. See continuation/virt109/verified.log.

The Linux uinput driver forwards FF_GAIN to the bridge. The Linux
memoryless implementation in drivers/input/ff-memless.c applies gain
to playing effects. In two simulated bridge tests, setting half gain
5 ms after play left active and delayed pulses at 45 instead of 33.
The bridge now retains the original magnitudes and recomputes output
for active and pending pulses. An active pulse changes only the RTP
register and keeps its stop deadline. Expired pulses get no extra
write. Zero gain still cancels playback.

All 65 host tests passed. The 8vl91d90 Nix system contains the exact
updated script and enables the service. The 1,424-member closure audit
found no unreviewed paths under its rules. See continuation/gain110
for before.log, tests.log and check.log. This system has no matching
new ext4 image yet. Hardware timing, vibration and recovery remain open.

## ARM64 force feedback through evdev (task 111)

The QEMU harness selected the Python interpreter and bridge from
the task 110 service's ExecStart. A test initrd ran the bridge with a
logging motor in place of Drv2624. A separately compiled ARM64 client
opened the virtual input node and exercised the task 103 kernel's
evdev and uinput interfaces. It confirmed four effect slots, upload,
active gain 45 to 33, cancellation before delayed start, two pulses
at 33, explicit erase and cleanup on client close. A SIGTERM stopped
the bridge and its input device disappeared. A second guest repeated
that cycle twice including a fresh registration. See
continuation/input111/verified.log, second.log and restart.log.

The harness starts the process directly. It does not exercise systemd
restart policy, the physical bus, actuator timing or owner perception.
The first harness lacked a kill applet. The successful runs used a
small guest-only SIGTERM helper.
