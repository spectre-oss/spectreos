# Pixel 4a partition-level firmware inventory

## Read-only evidence, 2026-12-05

The owner's Pixel 4a was running installed Android 13 on slot B. Authorized
ADB returned `device`; `getprop ro.boot.slot_suffix` returned `_b`. A
read-only `ls -l /dev/block/by-name` listed the partition names below. No
partition contents, device identifiers, SIM data, modem state, or subscriber
information were read or copied for this inventory. A partition name alone
does not prove that its contents execute, are proprietary, or can be replaced.

| Area | Observed partition names | Replacement status |
| --- | --- | --- |
| Early boot and platform control | `xbl_a/b`, `xbl_config_a/b`, `abl_a/b`, `aop_a/b`, `devcfg_a/b`, `qupfw_a/b`, `tz_a/b`, `hyp_a/b` | No independently built, signed, on-device replacements verified. |
| Secure-world support | `cmnlib_a/b`, `cmnlib64_a/b`, `keymaster_a/b`, `uefisecapp_a/b` | No independently built replacements verified. |
| Other image-labelled slots | `imagefv_a/b`, `msadp_a/b`, `apdp_a/b` | Contents and execution role not established by this listing. |
| Kernel and verified boot | `boot_a/b`, `dtbo_a/b`, `vbmeta_a/b`, `vbmeta_system_a/b` | Temporary RAM-only boot probes do not replace the installed boot chain. |
| Modem image | `modem_a/b` | LTE lab code is not an on-device modem image; loader/signing and radio-off heartbeat remain unresolved. |
| Dynamic OS partition | `super` | Contains Android system/vendor payloads; the separate 36-file staged firmware inventory does not cover this whole partition. |
| Shared configuration | `cdt`, `cdt_backup`, `ddr` | Names observed; content and replacement need separate analysis. |

The saved Android 13 factory package's Apache-2.0 `flash-base.sh` calls
`fastboot flash bootloader` with a composite bootloader image, reboots the
bootloader, then calls `fastboot flash radio` with a composite radio image.
This establishes the factory update interface for those two packages, not
which constituent partitions are executed or whether independently built
images would pass Pixel hardware authentication. Neither command was run
for this inventory.

The separate ABL-facing SDMMAGPIE device tree is now built from pinned GPL
kernel source and matches the saved stock DTB byte-for-byte. The source-built
DTB reproduces a U-Boot RAM image whose Android v2 wrapper fastboot
accepted. See `SOURCE-BUILT-ABL-DTB.txt`. This resolves that boot image
input's provenance; U-Boot execution, the installed `abl_a/b` images, and
the earlier signed stages remain unverified or open.

The current SpectreOS EFI/UMS package now stages `BOOTAA64.EFI` from the
ARM64 systemd package in its own pinned Nix system closure. The EFI file
is PE32+ for ARM64, 172,544 bytes, SHA-256
`6a4f6c0b547588d67a6e6dd8c24af7fe9a92427cb1af91c7d3d100f7023891c8`.
The flash assembler uses that staged file for the blob-free experiment
and public packages and refuses those modes when it is absent. This
removes the previous dependency on extracting the EFI loader from a local
phone backup for those packages. At this stage the GPT/userdata header
still came from an audited packaging input; the independent GPT work
below removes that dependency. The earlier firmware stages and Pixel
bootloader acceptance remain open. The new EFI file has not been
executed on the phone.

An offline `flash-pixel4a.sh --prepare-only` run then assembled the
current package into an Android sparse userdata image without contacting
the phone. The assembler verified partition geometry and sparse chunk
bounds; the 6,024,229,908-byte sparse file had SHA-256
`96227957b93e717279b27326f4b9f50bc5982c8400e6e079784458d98f696ca2`
and skipped 102.9 GiB of untouched userdata address space. Read-only
extraction of the nested ESP from that sparse file yielded the same
SHA-256 hashes as the staged Nix EFI loader, kernel, initrd, and DTB.
The temporary sparse image and ESP extraction were removed after the
check to restore host space; the verified rootfs and boot package remain.
This verifies assembly consistency, not Pixel bootloader acceptance or
an installed boot.

The blob-free and public fastboot packaging path now generates its own
deterministic 4 KiB-sector GPT. It uses the same documented starts and
sizes (ESP 2048/122880 sectors, rootfs 124928/28604406 sectors), standard
EFI and Linux partition types, and independently chosen disk/partition
GUIDs. The older backup-header path remains available only to legacy
private packages. An offline prepare-only run with its backup-input path
set to a nonexistent directory succeeded, proving this path did not read
the saved phone header. Its 6,024,229,908-byte sparse result had SHA-256
`482f38de15add07bc3a26655f71375c0a3cccd07c14d60c6d3b5df8387a66011`.
The GPT primary and backup recovered from that sparse file passed
`sfdisk --verify` and matched a separately generated reference byte for
byte (primary SHA-256
`ba43959a53ffda035ebb99b32200d5352f91f21eb71b3ac5a5ec1ea6a1fcaeb5`,
backup SHA-256
`c8714c179c7cc4366bfefe2de84601ff307b31b270e69631c0ad42dddbd26f94`).
The temporary sparse result was removed after verification. A public
package without the blob-free experiment marker is now rejected before
assembly. This removes the device-specific GPT header from this package
path; physical boot and recovery remain untested.

The fastboot assembler now runs `verify-pixel4a-gpt.py` after `sfdisk
--verify`. For the independent path it checks sector size, first/last
usable LBA, disk GUID, both partition GUIDs, partition types, names,
starts and lengths. A fresh test GPT passed both modes, while a test
record with the ESP type changed to Linux filesystem was rejected in
independent mode. This guards the properties required for EFI discovery
before a future phone flash; it is still an offline check.

The listing also contains device and modem state partitions including
`modemst1`, `modemst2`, `fsg`, `fsc`, `persist`, `keystore`, `secdata`, and
`userdata`. They may contain private or calibrated state. This inventory
records only their names and does not treat them as redistributable firmware.
Controller ROM and the SoC's first-stage boot ROM are not represented by
ordinary partition names and remain outside this check.

## Consequence for the goal

The [staged Linux firmware inventory](staged-inventory.json) is only one
layer. A publishable, independently developed kernel with no staged firmware
blobs would still boot through the partition-level images above unless an
independent boot path is established and validated. Full phone functionality
also depends on modem, DSP, GPU, wireless, camera, and secure-world paths.
The current evidence does not establish that the Pixel accepts independent
images for those partitions. Keep this as an open dependency, and continue
using lawful public source and read-only or disposable-state testing. Do not
publish copied partition images or private device state as replacement code.

## Serial engine dependencies (2026-12-12)

Tasktree 63 checked both current Linux DTBs with libfdt. Neither
`geniqup@8c0000` nor `geniqup@ac0000` has a firmware-name property.
Their enabled children include NFC I2C at 0x888000, touch I2C at
0xa84000 and haptics I2C at 0xa8c000. The kernel's
`drivers/i2c/busses/i2c-qcom-geni.c` reads the existing protocol.
It accepts I2C, rejects an incompatible protocol and tries
`geni_load_se_firmware()` for an invalid protocol. The helper in
`drivers/soc/qcom/qcom-geni-se.c` returns -EINVAL for a missing
wrapper firmware-name before it calls request_firmware(). The SPI
master path also uses this helper for invalid protocol.

Consequently, a quiet Linux request trace cannot establish how the
serial engines were initialized. Check driver binding and probe errors
alongside the trace, especially after cold startup. A working adapter
would show that a suitable configuration was available. It would leave
the origin and licensing of that configuration open. The partition
name qupfw alone cannot identify its loader or prove execution.

The built-in qcom_aoss.c driver exchanges messages with AOSS. Its
source cannot establish the provenance of the remote endpoint. Both
temporary U-Boot wrappers retain the previously verified 461d4310
ABL-facing device tree. The staged systemd EFI file still matches
6a4f6c0b. These are checks on local artifacts. Android reports an
unlocked bootloader, which does not establish that the earlier boot
stages accept independent replacements. Gate 12 remains open.

## Early RAM handoff experiment (Tasktree 63)

The [generic Qualcomm U-Boot guide](https://docs.u-boot.org/en/latest/board/qualcomm/board.html)
describes ABL supplying a memory layout. It covers other boards.
The [Android device-state specification](https://source.android.com/docs/security/features/verifiedboot/device-state)
describes the unlocked policy for OS signatures. Neither establishes
independent early boot on this Sunfish.

Both task 34 and task 43 link save_boot_params, get_prev_bl_fdt_addr
and board_fdt_blob_setup at U-Boot f8c04469 with local changes.
The ARM entry code saves x0. The Snapdragon board code first checks the
embedded device tree (SHA-256 prefix f0fe3534), then consults the prior
stage's tree if the memory range is unusable. Both the embedded Sunfish
tree and the unmodified public SDMMAGPIE template have zero RAM size.

The host test compiled the board's actual memory parser, comparator
and DT selection logic with its libfdt. Missing external data and the
unchanged template each reached the no-valid-memory panic. Adding a
synthetic bank to an in-memory external copy allowed the parser to use
that bank while retaining the embedded tree for devices. The test
substitutes the register read, panic and PSCI calls. It establishes a
dependency before the USB command runs. It cannot establish the phone's
x0, actual memory map, reset behavior or cause of a previous hang.
Never use synthetic RAM values in a device image.

Reproduce from the workspace with
`python3 dist/os/evidence/sunfish-20261212/continuation/handoff63.py`.

## Replacement boundaries for the task 100 build (Tasktree 101)

This table groups observed names by investigation area. It implies no
execution order. For every installed stage below, the exact signature
policy, accepted keys, buildable replacement and redistribution license
remain unknown unless specified. Source licenses refer only to the named
local code. No installed partition contents were inspected.

| Area and labels | Source and initialization evidence | Remaining acceptance question |
| --- | --- | --- |
| Initial hardware entry, `xbl`, `xbl_config`, `cdt`, `cdt_backup`, `ddr` | No verified public Sunfish cold-start implementation here. U-Boot needs a populated memory map. The producer and training sequence remain unknown. | No independent early image or configuration authentication demonstrated. |
| `abl` | The SDMMAGPIE input is GPLv2 source with one headerless include under review in SOURCE-BUILT-ABL-DTB.txt. Snapdragon U-Boot board.c is GPL-2.0+ and consumes prior state. | Fastboot accepted an earlier temporary wrapper. Neither installed ABL replacement nor task 100 execution follows from this. |
| `aop`, `devcfg` | Linux qcom_aoss.c, rpmh.c and cmd-db.c are GPL-2.0 clients. cmd-db maps reserved memory and checks its magic. Producer, remote power initialization and devcfg role are unverified. | No controller or configuration signing path demonstrated. |
| `qupfw` | GPL-2.0 qcom-geni-se.c supports loading. Neither built tree names wrapper firmware. Check protocol availability at cold startup. | Loader identity and authentication remain open. |
| `tz`, `hyp` | GPL-2.0-only qcom_scm.c provides Linux calls. Both trees specify SMC for PSCI. Service provider and virtualization initialization remain unknown. | No demonstrated independent secure runtime or hypervisor installation. |
| `cmnlib`, `cmnlib64`, `keymaster`, `uefisecapp` | No verified source for these installed components. Callers, initialization and necessity for this path are unknown. | No verified way to authorize replacements. |
| `imagefv`, `msadp`, `apdp` | No verified source or evidence of execution. | Even the applicability of image verification is unknown. |
| `boot`, `dtbo`, `vbmeta`, `vbmeta_system` | The RAM diagnostic packages U-Boot, Linux and a source-built DT. It leaves installed overlays and verification metadata untouched. | Unlocked OS policy does not prove acceptance of a persistent package or of earlier stages. |
| `modem`, `super` | Separate radio and OS scope. Task 98 covers host interfaces. The RAM diagnostic disables UFS and supplies no replacement radio or dynamic partition. | Installed payload licenses and device acceptance remain outside this test. |

The task 100 U-Boot host parser again rejected absent and empty memory
maps and accepted a synthetic range only in the host test. The watchdog
configuration requests 30 seconds at 32 kHz. Linux includes qcom-wdt
(GPL-2.0-only) and boot watchdog handling. After 35 seconds the initrd
requests bootloader restart, tries forced reboot on command failure and
can reach SysRq after five more seconds if control returns. A hang before
the timer starts or inside a reset call can prevent that sequence.
Actual watchdog servicing and reset destination require observation.

Reproduction scripts and matching logs are under
`dist/os/evidence/sunfish-20261212/continuation/` as `handoff101.py`,
`geni101.py` and `watchdog101.py`. Run from the workspace with the
evidence directory's venv Python. Gate 12 remains open.
