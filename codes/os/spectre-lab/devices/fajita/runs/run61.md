# Fajita RAM handoff review · #61

13 December 2026. Target the same owner-confirmed OnePlus 6T as [#6](run6.md).
The source is codes/u-boot at f8c04469e8284aa2f1691a30aa3b7dc59fa0b8cd.
Use a git archive so local changes stay untouched. See doc/board/qualcomm/{board,phones}.rst,
configs/qcom_defconfig, arch/arm/mach-snapdragon/board.c, cmd/booti.c and
arch/arm/lib/image.c there. The common Snapdragon ARM64 target supports
SDM845 clocks and pinctrl and an external ABL-provided device tree.
The profile avoids the phone menu, storage scans and USB control in U-Boot.

[Build](uboot-image.sh) with bash from the device folder. The [config](uboot-config.sh)
uses a volatile environment and a single noninteractive command. No UFS,
MMC, block driver, Fastboot, EFI, saveenv or preboot. GENI requires a block
reader in this revision, so omit it and allow operation without a UART.
The bootloader never requests a partition. Storage also stays disabled in
the [Lab DT](lab.dts) and kernel. The source change is limited to the
temporary build's board_late_init and generated payload sizes and CRCs.

## Image contract

Android v1, base 0, page 4096. Header offsets 0x8000 (gzip U-Boot
nodtb plus Lab DTB) and 0x1000000 (Image.gz plus initramfs). ABL controls
actual placement and supplies the DT in x0 including RAM banks and chosen
initrd bounds. These offsets are not absolute physical addresses.
U-Boot is position independent. Its ARM64 header uses offset 0x80000.
The 9,440,581-byte payload ends before offset 0x1c00000.

[Handoff](uboot-chain.inc) requires oneplus,fajita, the exact source
length and a DT no larger than 1 MiB. LMB allocates a 2 MiB aligned
64 MiB free range after relocation, excluding reserved areas. Reject
overlap with the packed source. At base + 0 decompress the 19,532,288-byte
Image (header footprint 0x1320000, offset zero, placement flag set).
At +32 MiB copy the 1,148,353-byte initramfs. At +48 MiB open the ABL
DT into 1 MiB of space with room for boot fixups. These ranges fit
independently. Keep initrd and DT in place. Check both payload CRCs
before setting lab_stage and lab_map and issuing booti. CRC detects
corruption only. The host checks SHA-256 and unpacks both Android sections.

| Candidate build.IE5DFRSR, 9,814,016 bytes | SHA-256 |
|---|---|
| boot.img | e35f4a8378c2d114a582093b03238f579af729681936fed279564295ead2ca80 |
| U-Boot binary | 4b395dddac96455d9082de1dbb6260cc8c4ab410ee6cef1c2e5e44a66a1b76f3 |
| U-Boot config | b126e705022a19c8dd47eff28129c61bb64984eec92ac3691582e68e3b6be51f |
| Linux Image | 9d7ef906407c86924daae91b1d0245d4598acceae78e7252bb4864346142ee19 |
| initramfs | 3efed41b75385d3a3c3323d0421cd5af3006a8193e8effb8267222b4c6691d5d |

## #62 acceptance

Use the [serial-bound launcher](uboot-trial.sh) with a reviewed build
directory name and image digest. Require the previous physical device,
unlocked SDM845 and successful bootable B. Capture on the same USB port.
The Android header carries no stage marker. Require the U-Boot-generated
marker and address triplet, the expected Linux release, Lab model and
storage guard, and the same Fastboot serial and slot twice.
Only PID 1 arms the 35-second bootloader return. A pre-Linux stall needs
supervised manual recovery using both volume keys and Power from off.
Stop if Fastboot fails to return. Android fallback can perform normal OS writes.

## First supervised attempt · #62

Fastboot accepted the first candidate in 0.325 s. The private recorder
(uboot.nALuxOrW) saw Fastboot at 0 s, disconnect at 1.81 s and Qualcomm
05c6:900e at 10.98 s. The owner confirmed Snapdragon CrashDump on screen.
No ACM, stage marker or timed recovery appeared in 100 s. The point of
failure is unknown. No dump access. Do not retry build.IE5DFRSR.

## Reduced candidate · #73

The current build script produces a second profile. The [RAM bank patch](uboot-ddr.patch)
captures the existing local comparison fix against the pinned source.
It sorts by full addresses and treats two empty entries as equal. Original
comparison discarded 24 low bits. This is a plausible issue, unconfirmed
on the device. Follow the reduced-driver approach in phones.rst. Omit
SDM845 clocks, pinctrl, PMIC regulator, RNG and hypervisor SMMU drivers
in U-Boot. The Linux configuration and payload are unchanged.

The revised image in dist/os/spectre-lab/fajita/uboot61/build.8Q0GSImH
passed offline checks. The boot image is 9,752,576
bytes. Config SHA-256 74ced3f4dfcc629a1ff04bb87bdbfc0965ff374bb11dcb6fc24d0eb5173afc52.
U-Boot binary SHA-256 acece8ff51247570bafb1fe7999634339b09c0e426e2c397d4a8c416ae3aec61.
Image SHA-256 927087fc8d55f5170d002c41db4c75a2d170de7c53ea1a642083aee2561868fd.
The [capture verifier](verify_uboot.py) passed a synthetic positive test and
rejected missing markers, an overlapping layout and a CrashDump USB trace.

## Reduced trial and simulated handoff · #73–75

The owner restored Fastboot. The launcher verified the same serial,
unlocked SDM845 and successful bootable slot B. The reduced image was
accepted in 0.325 s. Private record uboot.5qhktaPu shows disconnect at
1.81 s and USB 05c6:900e at 10.53 s. No ACM report or Fastboot return
in 100 seconds. Both tested images require manual recovery. Neither
establishes how far execution got. No dump access or partition commands.

Run `bash uboot-emulate.sh build.8Q0GSImH` for the reduced profile and
`bash uboot-emulate.sh build.8FYQ8EGH` for the new low-memory profile.
The [emulator](uboot-emulate.sh) uses the cached virt79 QEMU, synthetic
ABL memory and chosen properties, an [EL1 entry stub](uboot-el1.S)
and [GDB checks](uboot-entry.gdb). It stops at the first Linux instruction.
Both runs reached U-Boot relocation, do_booti and the expected PC.
The full Image and gzip initramfs matched byte for byte. The final DT
passed check.py including storage guards. Its memory map, stage marker
and initrd bounds matched, and x1–x3 were zero.

| Build | Kernel PC | Initramfs | DT in x0 |
|---|---|---|---|
| 8Q0GSImH | 0x267600000 | 0x269600000 | 0x26a600000 |
| 8FYQ8EGH | 0xcc000000 | 0xce000000 | 0xcf000000 |

The low layout tests an address placement hypothesis. The earlier direct
Linux log shows RAM from 0xc0000000 through 0xf5afffff. The current
[board hook](uboot-chain.inc) requires ABL RAM coverage and checks fixed
DT reservations for [0xc0000000, 0xf0000000) before relocation. It bounds
the monitor at 0xf0000000 and the 64 MiB payload window below 0xd0000000.
The emulator does not model Qualcomm firmware, watchdogs or actual ABL
placement. It cannot determine the physical failure cause.

Candidate build.8FYQ8EGH has unchanged kernel, initramfs and U-Boot config.
The SHA-256 of U-Boot is 8dd273a5faedaa40eae9590ec88c3ec18677849e2b73309dfe74cbb6b2914b0e.
The SHA-256 of boot.img is 1aafc9afe94b6dc38703c45f0e12ccfb588511405440d4db74c99a6286703314.
Await same-device Fastboot recovery for its first supervised test.

## #76 preflight and #77 transport check

After manual recovery the original serial matched. Distinct Fastboot
getvar requests returned intermittent unknown-command and missing-variable
errors. Repeating each request returned the expected values. The combined
status confirmed unlocked SDM845 and successful bootable B. The launcher
stopped before sending the candidate. A serial-bound Fastboot reboot
bootloader request was acknowledged, then the USB port repeatedly showed
18d1:d001 Mobile NixOS oneplus-fajita RNDIS and disconnected. No network
access was attempted. The host cannot establish whether the installed OS
wrote to storage. No partition or slot change commands were issued.

The launcher now requires two complete status sequences before transfer.
Synthetic checks passed for the expected sequence and rejected a different
serial, incorrect slot, failed query and unbootable B. The #76 report check
also rejects a high-memory map for the low-memory image. Wait for stable
physical Fastboot before resuming. Avoid another software reboot as a
transport workaround.

## #77 passed, #76 failed on device

On 13 December 2026 after manual recovery, both serial-bound status
sequences passed on the same unlocked SDM845, successful bootable B.
Fastboot accepted build.8FYQ8EGH in 0.322 s. Private uboot.o5FrDcLV
recorded disconnect at 1.81 s and Qualcomm 05c6:900e at 10.68 s.
No Lab report or return to Fastboot during the 100-second capture.
This leaves the failure location unresolved. Avoid repeating that image.

## #78 early U-Boot diagnostic

Use `bash uboot-image.sh --early`. The [early hook](uboot-early.inc)
runs during board_fdt_blob_setup before relocation, driver model and
the U-Boot command loop. [Packaging](uboot-early.py) puts the unchanged
raw Linux Image 4 MiB after the monitor in the same gzip stream, with
space for alignment and kernel BSS. ABL supplies the normal Lab initramfs.
The hook checks the external board, initrd length and placement, uses
U-Boot booti_setup to select the aligned entry, changes the command line
placeholder from await to uboot and transfers control using the ABL DT.
A successful early test establishes only this pre-relocation path.
It does not establish a working relocated monitor or booti command.

Reviewed build.LurRBloL (9,777,152 bytes). SHA-256 of boot.img is
c9f7b25c052098d2031f7df16b99eb8b9474182116e74fb7b0ae4dc66c62e545.
Run `bash uboot-emulate.sh build.LurRBloL` with optional second argument
`0x80080000`. Both synthetic EL1 placements passed exact Linux and initramfs
comparison, x0 DT, zero x1–x3, disabled storage and the runtime marker.
The [entry checks](uboot-early.gdb) stopped at 0x80400000 and 0x80600000
respectively. The host report verifier rejected the unchanged placeholder
and accepted synthetic valid reports for both paths. No physical result yet.
The 35-second recovery timer still starts only in Lab userspace.

## Verified temporary U-Boot handoff · #78, #62 and #46

13 December 2026. **Two physical passes** on the serial-matched 6T.
Both used build.LurRBloL above. Each run passed two Fastboot status
sequences before transfer. The host received the runtime marker
`lab_stage=uboot-early-f8c04469`, model OnePlus 6T, Linux
`7.4.0-rc4-fajita-lab` and `storage=disabled`. The Android header
contains only `lab_stage=await-early-f8c04469`. U-Boot changed the marker
before entering Linux. The full-speed ACM report came from Lab userspace.

| Private capture under dist/os/spectre-lab/fajita/private | Start UTC | ACM | First report | Fastboot B | Recovery UTC |
|---|---|---|---|---|---|
| uboot.Gv23AA7m | 15:42:50 | 18.05 s | 19.59 s | 56.68 s | 15:43:47 |
| uboot.QtehRNQn | 15:43:53 | 18.05 s | 19.58 s | 56.73 s | 15:44:49 |

Times are relative to recorder startup. Each capture had 32 complete
snapshots with no sequence gaps and final records 0–492. Both reported
an active 1080×2340 DSI mode at 60 Hz. Visual patterns, brightness and
restoration still require #47. Both returned automatically to the original
Fastboot serial and successful bootable slot B. No partition commands,
slot changes or dump reads were used.

Linux ELF build ID `3c7c4f0f34d28ba139aa48467997dae76b3e17d5`.
SHA-256 values for the tested artifacts follow.

| Artifact | SHA-256 |
|---|---|
| Android RAM image | c9f7b25c052098d2031f7df16b99eb8b9474182116e74fb7b0ae4dc66c62e545 |
| Combined uncompressed stage | 997c87d5e24502a594af1706b0764e19ab2fa1f139364a8b6bc3140e53657bb8 |
| U-Boot config | 74ced3f4dfcc629a1ff04bb87bdbfc0965ff374bb11dcb6fc24d0eb5173afc52 |
| U-Boot before packaging | 3d32e2f34efda331220bb3fa55e6562f45855bc9e7500ba3afff3ecb72470573 |
| Linux Image | 9d7ef906407c86924daae91b1d0245d4598acceae78e7252bb4864346142ee19 |
| Lab DTB before ABL fixups | cd82120cec1747a2f2ba5749e126fe52e7165b3ae357d53dc3cfd1942b614844 |
| Lab initramfs | 3efed41b75385d3a3c3323d0421cd5af3006a8193e8effb8267222b4c6691d5d |

From this device directory, `bash uboot-image.sh` now builds the verified
early chain. A clean default rebuild (build.2PWlZsSJ) matched the entire
tested SHA256SUMS manifest. Use `--relocated-experimental` only for offline
investigation of #76. The relocated monitor and interactive shell remain
unverified. Do not retry the three failed images on the phone.
