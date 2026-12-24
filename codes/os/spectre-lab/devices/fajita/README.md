# SpectreOS Lab · OnePlus 6T

Follow the [phone bring-up workflow](../../DEVICE-BRINGUP.md).
Use the [Fajita inventory](INVENTORY.md), [board comparison](BOARD.md) and
[codec tables](CODECS.md) for hardware and firmware dependencies.
Build the task tree, then test in SpectreOS Lab in this order.

**U-Boot and kernel boot → display → USB data export → remaining drivers
and all kernel modules → full SpectreOS boot.**

**Start with the [kernel driver handoff](HANDOFF.md).** Keep the original
device firmware and partitions intact. Firmware replacement and signing
are outside the current project. Run `~/tasktree fajita details` before
selecting work.

Tasktree project `fajita`. The [first RAM boot](runs/run6.md) completed on the
physical OnePlus 6T with serial inventory and same-device Fastboot return.

## Temporary U-Boot baseline

The [early U-Boot chain](runs/run61.md) passed twice on the physical phone.
From this directory run `bash uboot-image.sh` after building the Linux
baseline below. It builds offline. The early path hands off before
relocation. The relocated monitor remains unverified.

For [display through early U-Boot](runs/run47.md) use
`bash uboot-image.sh --display`. The two cards, temporary dimming and
blanking are part of Lab userspace. Verify panel evidence separately
from USB continuity and Fastboot recovery.

## Build the direct Linux baseline from the workspace root

```sh
make -C codes/os/spectre-lab/devices/fajita image
(cd dist/os/spectre-lab/fajita && sha256sum -c SHA256SUMS)
```

This offline target builds Linux, the Lab DTB and an inventory initramfs,
then packs and verifies a temporary Android boot v1 container. It sends
no device commands. The shorter default Lab target checks the DTS against
the working kernel tree only. The image target uses a separate pinned tree.

[kernel.sh](kernel.sh) extracts the local Linux v7.4-rc4 base commit
`a867c0a1f40f635433ebfba772234fd41462c753` under
`dist/os/spectre-lab/fajita/mainline`. Its commit message records upstream
`b6a9fa34ce4187cb69d3c588a4bbffc31ce5db8f`. The source and build directories
are reused on subsequent invocations. Keep local driver changes in reviewed
source patches before sharing a build. [lab_defconfig](lab_defconfig) was
derived from the existing Lab configuration, replacing Pixel support with
SDM845 clocks, pinctrl, interconnect, Samsung S6E3FC2X01 panel and Synaptics
RMI4 support. [lab.dts](lab.dts) includes the OnePlus 6T tree and excludes
UFS, its PHY, SDHC, DSPs, modem, IPA and video codec for this trial.

Use LLVM, a host C compiler, ARM64 GNU cross compiler, Python with libfdt,
cpio, gzip and Android mkbootimg/unpack_bootimg. The host can reuse cached
tools. Set BUSYBOX_ARCHIVE to the original BusyBox 1.37.0 source tarball
if the cached archive is absent. [busybox.sh](busybox.sh) checks its SHA-256
before compiling. The image includes static BusyBox and the shared Lab
PID 1 with [inventory.sh](inventory.sh). It contains no vendor firmware,
login service or module loader. The independent timer requests bootloader
restart after 35 seconds only if the kernel and PID 1 are functioning.

## Boot and recovery

[LineageOS Fajita](https://github.com/LineageOS/android_device_oneplus_fajita/blob/lineage-22.2/BoardConfig.mk)
inherits [SDM845 boot parameters](https://github.com/LineageOS/android_device_oneplus_sdm845-common/blob/lineage-22.2/BoardConfigCommon.mk).
Use a supervised serial-bound temporary boot only. Require a matching
device and verified image, retain a private capture and confirm the same
phone and slot afterward. Never write a partition or change the slot.
[Fastboot recovery from power off](https://wiki.lineageos.org/devices/fajita/)
uses both volume keys and Power. The bootloader reports generic sdm845,
so confirm the physical model separately. A failed reset can start Android.

See [USB and kernel logging trials](runs/run12.md) for the updated RAM image and remaining disconnect investigation.

[USB reconnect verification](runs/run16.md) supersedes the earlier USB recovery settings. Use the normal boot.img for ordinary Lab sessions.

See the [display test](runs/run13.md) for the temporary KMS cards and the subsequent USB regression.

See the [interactive input test](runs/run14.md) for the touch grid and hardware controls.

For interactive logging on the current cable, use `make input-fs-image` (12 Mbps). See [full-speed trials](runs/run14.md#usb-full-speed-variant).

See [thermal, display and suspend trials](runs/run15.md) for the supervised power images.

See the [Adreno 630 diagnostic](runs/run8.md) for MSM parameter results and firmware dependencies.

## Historical GPU work

* [Source review and CPU buffer-sharing test](runs/run20.md)
* [HFI protocol component and CPU test](runs/run24.md)
* [ZAP authorization review](runs/run28.md)

These records preserve earlier findings. Firmware authorization is no
longer a prerequisite for kernel driver work.

For [USB export through early U-Boot](runs/run48.md), use
`bash uboot-image.sh --usb` for sustained capture or
`bash uboot-image.sh --usb-reconnect` for one planned gadget rebind.
