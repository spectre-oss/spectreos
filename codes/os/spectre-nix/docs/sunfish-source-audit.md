# Sunfish driver source and firmware review

This is an offline inventory for Tasktree 44 on 2026-12-12. The complete
FOSS goal remains open. No firmware contents were used in this review.

## Build evidence

Workspace 4af0b2d9 and kernel 0e88e0c95 both have local changes. Tasktree
44 includes file hashes, last commits, dirty indicators and the manifest
for the task 39 kernel. The manifest contains 825 entries, including 807
compressed modules. Each module has a GPL or dual-license label in its
metadata. Some combined modules have several labels. The panel-simple
and panel-edp modules declare additional rights. A module label does
not verify the provenance of each source file or data table.

The targeted source inventory covers 30 files. It records file-level
SPDX identifiers on 21, including the Sunfish DTS, AMS581VF01, STMFTS,
ST NCI, LC898219, IMX355, IMX363, and both camera YAML files. Six
fingerprint Python files, two wireless address scripts and the haptic
bridge have no file-level identifier. The workspace includes a GPLv3
license text. Confirm authorship, upstream notices and the applicable
terms before adding any license tags. The haptic bridge credits a historical
mamal-haptic helper. Review its terms and the origin of hardware
sequences before release.
The stabilization driver remains unselected.

## What the build selects

The [historical inventory](../devices/pixel-4a/firmware/staged-inventory.json)
lists 36 names. The current private staging check expects 33 after removal
of two regulatory data files and the haptics waveform. Applying the actual
[Nix filter](../devices/pixel-4a/firmware-filter.nix) to those 33 synthetic
paths leaves 27. It excludes IPA firmware and five additional Bluetooth
variants. The 27 consist of nine fingerprint secure app segments, six
remote processor configuration files, four remote processor executables,
three GPU executables, three wireless executables and two wireless data
files. Four names are also selected for private early boot.

The [common package](../devices/pixel-4a/linux-firmware.nix) in installer
mode separately lists five firmware or device-data files and four notice
files. Public download availability gives no evidence that corresponding
source is available. The [experiment](../devices/pixel-4a/device.nix)
selects an empty device firmware package and keeps wireless-regdb.
The built kernel has CONFIG_EXTRA_FIRMWARE empty. These checks cover named
selectors only. They do not measure installed partitions, the complete
Nix closure, controller ROMs or runtime loads.

Tasktree 68 separately checked all 1,428 members of the
[offline system](sunfish-driver-validation.md#offline-system-verification)
closure using the project's firmware path rules. The two firmware trees
contained the wireless regulatory database and signature, with two valid
links and zero unresolved links. Tasktree 69 verified the corresponding
ext4 generation. These checks cover files at the audited paths. Embedded
data, hardware initialization before Linux, and the origin of code
already running on controllers still require separate evidence.

## Remaining checks

- Preserve the [firmware gates](../devices/pixel-4a/firmware/BLOB-REPLACEMENT-PLAN.txt)
  for early boot, secure services, modem, GNSS, Wi-Fi, Bluetooth, DSPs,
  GPU, camera, touch, NFC, fingerprint and haptics. Keep the hardware
  observations and firmware request trace separate from this inventory.
- Reconcile actual requests with the 36 names and any additional paths.
  Keep traces private until filenames and device identifiers are reviewed.
  A filtered or missing file alone does not demonstrate a replacement.
- Audit corresponding source, attributions and build inputs for the
  complete release. The evidence here cannot establish legal clearance
  or a working firmware-free phone.

## Local attribution checks

All nine untagged files first appear in local history at
`5ab1e389e7bb22e17cbb5a42f9c8b9f641701d46`. The top-level license
file at that commit matches the current one. The older shell helper is outside
workspace Git history at
`context/pixel-4a/codes/mamal/deploy/mamal-haptic`. Its header references
factory waveform loading. No license tag or local Git history was established
for that helper. It was neither executed nor included in the diagnostic.
The current Python bridge uses real-time playback. Tasktree 46 records
hashes for both text files after the hardware identity change.

Tasktree 45 records hashes for three text sources from the local AOSP
reference collection. Its index identifies the Sunfish 4.14 Android 13
QPR3 branch. The Texas Instruments DRV2624 driver and header carry
GPL-2.0-or-later notices. The Linux Foundation Sunfish haptics DTSI
carries a GPL-2.0-only notice. All eleven register addresses in the bridge
match the header. The DTSI confirms I2C address 0x5a, TLMM line 11,
clamp 161 and waveform shape 1. Applying the public driver's integer
calculations to the board frequencies of 172 Hz and 155 Hz yields drive
time 24 and open-loop period 262, matching the bridge. This supports
those parameters independently. It leaves the full sequence's source
history and attribution unresolved. No third-party terms were changed.

## Task 99 — fingerprint provenance

The GPLv2 [public board source](../../../../context/pixel-4a/docs/device-info/sources/aosp/sm7150-sunfish-fingerprint.dtsi)
and [Fingerprint Cards platform driver](../../../../context/pixel-4a/docs/device-info/sources/aosp/fpc1020_platform_tee.c)
describe reset and interrupt handling. Both GPIOs agree with the built
Sunfish DTB. Neither source establishes a Linux SPI endpoint for sensor
commands. The FPC1020 family name does not establish an exact SKU.
The [libfprint device list](https://fprint.freedesktop.org/supported-devices.html)
had no FPC1020 entry at review. No compatible public matching backend
was established. GPIO events alone cannot authenticate a user.

The separate GPL-2.0-only kernel lab bridge at
`codes/kernel/drivers/firmware/qcom/sunfish_fpc.c` uses SCM and a
reserved QSEE memory region. The driver requires a signed trusted
application for fingerprint operations. Its manifest request and eight
segments match the names in staged-inventory.json. Neither a source
release for that application nor an authorized replacement signing path
was established. Storage, Keymaster and the trusted application must be
accounted for separately from the kernel transport.

The six device Python files trace to workspace import 5ab1e389 and
lack file-level SPDX identifiers. The source comments in rpmb.py and
storage.py cite proprietary library internals. That history leaves
independent provenance and distribution terms unresolved. No vendor
binary was inspected. Preserve the existing files for attribution review
and base any replacement on documented public interfaces.

The blob-free experiment now omits the helper directory, CLI, storage
unit and fingerprint service. Both firmware-enabled configurations
retain their original selections. The kernel lab bridge remains built
in. These packaging checks do not prove that the entire kernel or
operating system has cleared a source and licensing audit.

## Task 102 — integrated source and firmware ledger

This update applies to the task 100 build. The task 44 figures above
remain the historical baseline. The new evidence directory is
`dist/os/evidence/sunfish-20261212/continuation/ledger102`. Run
`bash dist/os/evidence/sunfish-20261212/continuation/ledger102/run.sh`
from this checkout with the local evidence store available. Compare the
output with `repeat.log`. The script refreshes the three TSV inventories.

### Build and notices

The kernel manifest SHA-256 is
`9bc88121249ca5181db4c96b921892c3bd737be581f2615573aea6baa313c190`.
The Nix system beginning `bvvqb8db` points via kernel-modules to
`s92673h6`. All 807 compressed modules, vmlinuz and the Sunfish DTB
match the host outputs byte for byte. The full identities are in
`match.log`. The sibling files build100.sh, drv100.sh, system100.sh,
package100.sh and check100.sh record build and verification commands.
The separate RAM probe has its own probe100.sha256 and disables UFS.

The new source-labels.tsv covers the original 30 files and 55 more,
including the current kernel and U-Boot edits, Sunfish-specific sources
and selected subsystem drivers. Twelve original records changed.
Use the recorded source hashes and local change flags alongside the
repository revisions. This list excludes deleted files and does not
archive a complete build tree.

Of 85 files, 72 contain an SPDX identifier in the first 2 KiB. The 13
without one include the nine helpers discussed above, kernel defconfig,
the two Sunfish misc lab module Makefiles and U-Boot cmd/Kconfig.
Preserve existing notices and check file history and applicable project
terms before redistribution. The six fingerprint scripts are excluded
from the experiment. The built-in FPC lab bridge, built-in memshare and
modular Sunfish diagnostic driver remain within the kernel audit scope.
The ABL template also has a headerless include under review.

### What the firmware evidence establishes

The 36 historical name classifications, private filter result and 807
module metadata records match task 44 exactly. Fifteen loadable modules
declare firmware. No firmware entries appeared in modules.builtin.modinfo.
Only regulatory.db and regulatory.db.p7s match historical names across
those declarations. All five explicit firmware-name values in the
enabled DT hierarchy are absent from those declarations. They are
ipa_fws.mbn, adsp.mbn, cdsp.mbn, modem.mbn and a615_zap.mbn under
qcom/sm7150/google/sunfish. See match.log for the node paths.

The kernel has an empty EXTRA_FIRMWARE setting. The task 100 check
covered 1,424 closure members and found the regulatory database and
signature with two validated links in conventional firmware trees.
This leaves dynamic requests, embedded data and prior initialization
open. Task 53 needs a live request trace with results, driver binding
and remote processor state. Track names outside the historical set too.

| Area | Verified offline or in source | Outstanding evidence for task 65 |
| --- | --- | --- |
| Display, touch, haptics, keys | Panel recovery, touch cancellation, real-time haptic playback logic and IRQ key selection tested in tasks 91, 92 and 100. | Actual light output, suspend restoration, touch, vibration and key events. Bridge attribution remains open. |
| Cameras and NFC | Tasks 88, 93 and 94 cover link selection, locking, focus restoration and raw transport recovery in software. | Both live streams, focus, tag and secure element tests. Record controller dependencies separately. |
| GPU | Task 95 tested public SQE and GMU work in isolation. | Hardware execution, power management and authenticated ZAP replacement. The optional wrapper remains experimental. |
| Wireless | Task 96 traced board selection, firmware APIs and ROM fallback. Regulatory data verification passed in a guest. | Board calibration, Wi-Fi service, Bluetooth ROM or patch operation and corresponding source. |
| Audio and video | Task 97 checked host routes and loader paths. Venus is disabled. | ADSP services and authenticated DSP images, actual PCM, codec operation and optional voice firmware. |
| Cellular and location | Task 98 verified public host interfaces and service mappings. | Modem and IPA authentication, live data and GNSS. Keep writable rmtfs outside evidence-only boots. |
| Fingerprint | Task 99 isolated legacy helpers. | Independently sourced matching, storage and secure services. No verified signed application replacement. |
| Early boot and sensors | The source-built ABL-facing DT and host memory parser tests are reproducible. Thermal mappings passed. | Prior RAM initialization, controller code, signing authority, physical reset, thermal readings and sensor ownership. |

See the [driver tests](sunfish-driver-validation.md) and the
[24-family partition review](../devices/pixel-4a/firmware/BOOT-CHAIN-INVENTORY.md).
Task 103 should repeat the package comparison on the chosen integration
build. Task 65 still requires the complete source and hardware audit.
