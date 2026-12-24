# Pixel 4a NFC mainline port

## Source and wiring

Stock Android enumerates `st21nfc` at I2C address `0x08` under physical
controller `0x888000`. The GPL-2.0
[Sunfish NFC DTSI](https://android.googlesource.com/kernel/msm/+/refs/tags/android-s-beta-5_r0.4/arch/arm64/boot/dts/google/sm7150-sunfish-nfc.dtsi)
specifies IRQ TLMM 37, reset TLMM 67, power-idle TLMM 94, and clock-request
TLMM 31. Mainline `sm7150.dtsi` names controller `0x888000` as `&i2c2`.
The stock DTSI uses the generic `st,st21nfc` compatible. The exact chip
revision on this phone has not been read from its NCI identity response.
The published
[Sunfish NFC HAL configuration](https://android.googlesource.com/device/google/sunfish/+/refs/heads/android13-release/nfc/libnfc-hal-st.conf)
names `/vendor/firmware/st54j_fw.bin` and `st54j_conf.bin` as firmware
**update** files. Both filenames also appear in the installed Android
`/vendor/firmware` listing. This suggests an ST54J NFC/secure-element
package, but neither a filename nor a configuration entry proves the files
are loaded at every boot. No firmware contents were read or copied. The
boot-time need for these files, and whether a lawful independent replacement
is possible, remains a separate blob-free gate.
The public
[ST NFC HAL update logic](https://android.googlesource.com/platform/hardware/st/nfc/+/refs/heads/main/st21nfc/hal/hal_fd.cc)
compares the chip's firmware and customer versions with the update files
before requesting an update. This supports treating the files as conditional
update inputs, while leaving this phone's actual update decision unverified.

On the installed Android 13 boot checked on 2026-12-05, the
`android.hardware.nfc.INfc/default` HAL process was running, but no
framework `nfc` Binder service or `com.android.nfc` process was listed.
Package Manager logged that `com.android.nfc` had previously been user ID
0 and is now shared UID 1027, without changing its files. The package is
installed and enabled, but this UID warning may explain its missing
framework service; causality is not confirmed. Shell could not send the
protected `BOOT_COMPLETED` broadcast to restart it. No NFC app data was
cleared, and no tag or payment state was accessed. This means even stock
Android tag functionality is unverified in the current installed state.
On a later boot the same day, the framework `nfc` Binder service was
present and `dumpsys nfc` reported `mState=on`. The earlier service absence
was therefore a boot-state observation, not evidence that the installed
Android build lacks the service. No tag transaction has yet been tested.

The GPL-2.0
[stock Android transport driver](https://android.googlesource.com/kernel/msm/+/refs/tags/android-s-beta-5_r0.4/drivers/nfc/st21nfc.c)
exposes raw NCI frames through `/dev/st21nfc`. The upstream
[ST21NFCD raw NCI patch series](https://patchew.org/linux/20261005-fp5-st21nfcd-v5-v5-0-7be15a86c61c@proton.me/)
adds raw NCI handling to Linux `st-nci`; older ST21NFCB/C paths use NDLC
framing. Patches 1–3 of that GPL series were applied to `codes/kernel`;
the Fairphone-specific DTS patch was not. The upstream patch authors and
review history are identified by the linked series; existing GPL source
headers remain in the edited files. The Sunfish DTS node uses `st,st21nfcd` as a
candidate compatible and the published IRQ and reset GPIOs. Reset is
described active-low according to the new driver's logical GPIO handling.
The idle and clock-request GPIOs are recorded above but are not consumed
by this upstream driver. The node omits optional clock and I/O regulator
properties because their mainline phandles have not been verified.

The SpectreOS Sunfish kernel config now selects `NFC_ST_NCI_I2C=m`. A
separate arm64 defconfig also selects it for direct kernel builds.
The SpectreOS Pixel configuration now enables the open NixOS `neard`
service for the Linux NFC stack. Its `DefaultPowered` and `ConstantPoll`
settings are both false, so it leaves the adapter off until a deliberate
test. Nix evaluation confirmed the enabled service and both settings in
the blob-free experiment configuration. This prepares a userspace tag
test; no phone probe, tag read, card emulation or secure-element function
has been validated. The daemon does not replace controller-resident code
or the conditional Android ST54J update files.
The exact kernel edits are saved in [`nfc-mainline-port.patch`](nfc-mainline-port.patch)
against kernel checkout `0e88e0c95`; SHA-256
`a205ab81748f169462a3a676a4a23b332a10df66bd271f8051ef8258480b2a12`.
It includes the GPL driver, binding, Sunfish DTS, and defconfig changes,
while excluding unrelated GPU edits in the same checkout. The SpectreOS
module selection is in `kernel/configs/sm7150-sunfish-base.config` outside
that kernel patch. `git apply --reverse --check` passes against the current
edited kernel tree. A forward application to all ten pristine files from
`0e88e0c95` reproduced the driver, binding and defconfig bytes. The local DTS contains additional board edits.

On 2026-12-05, the I2C probe was hardened to preserve the error from
reset-GPIO acquisition, including `-EPROBE_DEFER`, and to unregister NCI
if IRQ registration fails. The saved patch includes these changes.
On 2026-12-06, the NDLC transmit worker was fixed to free a dequeued frame
when its I2C write fails. The worker previously set `hard_fault` and broke
out of the loop with that frame no longer owned by any queue. The changed
`ndlc.o` compiled for AArch64 in the existing Pixel kernel object tree;
`git apply --reverse --check` passes for the refreshed NFC patch. No phone
NFC test has been performed.
The `st-nci.ko` and `st-nci_i2c.ko` modules also linked in that AArch64
object tree with `LOCALVERSION=''`. Both report the expected
`7.4.0-rc4-sm7150` version string; `st-nci_i2c.ko` advertises the
`st,st21nfcd` OF alias and depends on `st-nci`. This object tree uses GCC
and no LTO, whereas the previously staged full Pixel kernel used LLVM/CFI.
Matching version strings do not establish ABI or CFI compatibility, so
these modules were not copied into the staged phone image or loaded.
The subsequent full LLVM/CFI build supersedes that isolated GCC module
build for host validation; see the final bullet below.
On 2026-12-06, `ndlc_remove()` was also fixed to purge `ack_pending_q`
after work and timers stop. It previously purged receive and send queues
but could retain frames waiting for an NDLC acknowledgement. The refreshed
patch includes both queue-lifetime fixes.

## Validation

- On 2026-12-06, the I2C disable path was guarded against a second
  `disable_irq_nosync()` while the IRQ was already disabled. An unbalanced
  disable depth could otherwise leave IRQ delivery off after one enable.
  The refreshed NFC patch passes `git apply --reverse --check`, and the
  full LLVM/CFI Pixel kernel build passed. All 824 staged file hashes
  verified; the unchanged Image SHA-256 is
  `69afcac8e7cc1177ec0f3ddc1532b19ba29189987d091aca01e3e9691951f1ca`.
  This is offline validation; NFC has not been tested on the phone.

- `drivers/nfc/st-nci/` built as AArch64 objects with the new raw NCI path.
- `qcom/sm7150-google-sunfish.dtb` built and decompiled with `nfc@8`,
  `st,st21nfcd`, IRQ 37 level-high, and reset GPIO 67 active-low.
- The full SpectreOS Pixel 4a kernel build completed as
  `7.4.0-rc4-sm7150` in `dist/os/build/kernel-pixel-4a/out`, producing
  `Image`, `vmlinuz`, the Sunfish DTB, and installed modules. The staged
  config has `CONFIG_CFI=y` and `CONFIG_NFC_ST_NCI_I2C=m`. `modinfo` on
  `st-nci_i2c.ko.zst` lists `of:N*T*Cst,st21nfcd` and matching vermagic;
  `modules.dep` links it to `st-nci`, `nci`, and `nfc`. All 824 entries in
  the generated `SHA256SUMS` verified. The staged DTB decompiles with the
  expected NFC node and GPIO references.
- `git diff --check` passed in the kernel checkout.
- After the I2C probe fix, `st-nci_i2c.ko` rebuilt and all staged modules
  were reinstalled with the AArch64 GNU strip tool. The refreshed tree has
  806 compressed modules; all 824 `SHA256SUMS` entries verified. `modinfo`
  still reports `st,st21nfcd` and matching `7.4.0-rc4-sm7150` vermagic.
  The updated NFC patch passes `git apply --reverse --check` against the
  current kernel checkout. This is build validation only.
- The phone returned to installed Android on slot B after read-only
  investigation; no NFC port was booted on it.
- After adding the common firmware request tracepoint, the full Pixel kernel
  rebuilt with the repository script and matching LLVM 22 tools. The staged
  Image SHA-256 is
  `a2d1e15f7570e0069365a71925b05bead5f178f048621918deff34bec082c864`;
  all 824 `SHA256SUMS` entries verified. The linked kernel contains the
  tracepoint. A new private-stock-DTB RAM probe with `--trace-firmware`
  passed offline AVB verification (SHA-256
  `c36c91bc8958bc878da5eb8d2c9f469969ba99c90d7fd09038c2671a72402cd6`).
  It has not been booted on the phone.
- After the NDLC failed-send fix, `build-kernel.sh pixel-4a 4` completed
  with LLVM 22 and `CONFIG_CFI=y`. The staged `Image` SHA-256 is
  `1e44e78830567369ffb4e56cc888a32db96d1af196393360b85417b24a623689`.
  All 824 `SHA256SUMS` entries verified. The staged `st-nci_i2c.ko.zst`
  advertises `st,st21nfcd`, depends on `st-nci`, and has matching
  `7.4.0-rc4-sm7150` vermagic. This is a build result, not a phone boot,
  NFC controller probe, or tag test.
- After the pending-ACK purge fix, the same LLVM/CFI build completed
  incrementally. The `Image` hash remained
  `1e44e78830567369ffb4e56cc888a32db96d1af196393360b85417b24a623689`;
  the staged `st-nci.ko.zst` SHA-256 is
  `bed86a93ed7972c0e082cab2a4c639a90e4487325c05f1b912b8dd2a30128943`.
  All 824 staged file hashes verified. No phone boot or NFC operation was
  performed.

## Remaining device gates

A RAM-only Android boot v0 probe builder is in
[`nfc/build-ram-probe.py`](nfc/build-ram-probe.py). It packages the staged
mainline `Image` and DTB with a minimal initramfs containing static AArch64
BusyBox and the four uncompressed NFC modules. Its init loads the modules,
reports the I2C binding and NFC adapter through a USB ACM gadget, waits 25
seconds, and requests a reboot. It does not mount or write phone partitions.
The latest offline build produced `/tmp/sunfish-nfc-ram-probe/boot.img`
(64 MiB; SHA-256
`0c698c68a9196254165d51b7421de4fd0edfc14cc22b7c5f09ae0e9dd6b0ade0`).
It uses Android boot-header v2 offsets, legacy LZ4 kernel format, and an
AVB hash footer, following the format of earlier Android-kernel RAM probes.
`avbtool verify_image` passed. The archive contains static BusyBox and the
four NFC modules. On the physical Pixel, `fastboot boot` rejected an initial
header-v0 image as `Invalid Parameter`, then a header-v2 image with modern
LZ4 as `Invalid Parameter`, and finally a legacy-LZ4 image (SHA-256
`846044932beacbb43d1f9817aabadfa2ce642e8466d08e867938ec338bc23389`)
as `Unsupported`. None reached the probe init. No partition was flashed; after
`fastboot reboot`, installed Android on slot B reported boot completion and
the boot animation stopped. An offline check found that the host's temporary
Zig objcopy wrapper produced a mainline ARM64 `Image` of 33,751,552 bytes,
while its header declares 34,340,864 bytes of in-memory image size. A
temporary host wrapper padded the file to the declared size; that probe
still returned `Unsupported` from fastboot. **The shorter file was not
proven defective:** the accepted stock Android `Image` is also shorter than
its header's in-memory size (33,818,640 versus 38,899,712 bytes). The
`build-kernel.sh` sanity check now permits this valid zero-filled tail while
rejecting an image file larger than its declared memory span.
Controls using a previously built 7.4 kernel with the current DTS and with
its original DTS also returned `Unsupported`; that previous 7.4 image is
not established as one that this bootloader ever accepted. The DTS change
therefore cannot be identified as the cause. Earlier successful RAM boot
tests used a patched Android 4.14 kernel. The precise mainline bootloader
gate remains unresolved. After the controls, the installed Android boot on
slot B again completed. USB ACM and the mainline NFC driver remain untested
on the phone.

A later control confirmed that `fastboot boot` itself still works: a saved,
AVB-verified stock Android 13 boot image (SHA-256
`f89505134236fdf703bb11d23347ccd99ae87a769b8ea78ba83344831cde5c34`)
was accepted, and Android finished booting on slot B. Its DTB has Qualcomm
root `qcom,msm-id = <0x16d 0>` and `qcom,board-id = <0 0>` properties absent
from the mainline DTB. Adding those two properties to a temporary mainline
DTB still gave `Unsupported`. A reset-only U-Boot control image, first with
its own DTB and then the stock boot-header DTB, also gave `Unsupported`.
Padding the U-Boot ARM64 payload to its declared image size did not change
that result. These controls narrow the gate to some other boot-image or
payload requirement; they do not prove which one. No U-Boot or mainline code
ran during these rejected tests, and no partition was flashed.

A stock image rebuilt with only one inert root DTB property added was
accepted by `fastboot boot` (SHA-256
`b5bec4eb9cc1f187146053b6ae7fc66300d78615b16315191954fef982569574`).
Its decompiled DTB differs from the original by that property alone. This
shows the bootloader does not require the exact stock DTB bytes, though it
does not identify which properties or structures the mainline DTB may lack.

A single-variable control kept the saved stock Android kernel and DTB but
replaced the stock ramdisk with the probe ramdisk and its `rdinit=/init`
command line. Its AVB-verified 64 MiB image (SHA-256
`0452b3bae486b74356debb03d8913595ffda831951f626541058b8d162e47d72`)
was accepted by `fastboot boot`. The phone later returned to installed
Android on slot B with `sys.boot_completed=1` and boot animation stopped.
No USB ACM report was captured during that short RAM boot, so execution of
the probe init remains unverified. This control does establish that the
bootloader accepts the new ramdisk and command line when paired with its
stock kernel and DTB. It narrows the unsupported combinations to the
replacement kernel and/or replacement DTB, without identifying which one.

The installed Android 4.14 kernel exports `/proc/config.gz`; a read-only
check found `# CONFIG_KEXEC is not set`. A direct RAM handoff from that
installed kernel to the mainline kernel is therefore unavailable. The
published Android 4.14 source has an arm64 `CONFIG_KEXEC` option, and the
stock config satisfies its `PM_SLEEP_SMP` dependency, but enabling and
testing a temporary GPL kernel trampoline remains future work. Such a
trampoline would be a test path, not a blob-free final boot chain.

A later one-variable RAM control found that a standard-LZ4 mainline Image
with ARM64 header `text_offset` changed from 0 to `0x80000` was accepted by
`fastboot boot` when paired with the untouched stock DTB. No USB ACM probe
report was captured, and the phone returned to installed Android on slot B.
This establishes bootloader acceptance of that payload, not execution of
the NFC probe or a working mainline boot. The probe builder now supports
`--lz4-frame --android-text-offset 0x80000` to reproduce this format;
its output is deterministic for fixed inputs. The mainline DTB still fails
the independent stock-kernel control. Detailed image hashes and return
checks are in `GATE-00-RECOVERY.txt`.

The ST21NFCD compatible is a hypothesis until a live NCI identity response
or equivalent public hardware evidence confirms it. A mainline/SpectreOS
boot must show the driver probing and an NFC adapter registering. Then a
known disposable tag must be read, with card emulation and secure-element
paths tested separately. The upstream series reports an unresolved later
poll-start timeout on its Fairphone test phone; Pixel behavior is unknown.
Controller-internal firmware and any startup data dependencies still need
an inventory before claiming blob-free NFC. None of these gates is passed
by an object build or a stock Android NFC service listing.

## I2C frame-length guard (2026-12-06)

The legacy NDLC receive path decoded a 16-bit I2C frame length into an
8-bit variable before checking its 250-byte limit. A malformed length
above 255 could wrap and evade the check. It now retains the 16-bit value
and reads it with `get_unaligned_be16`, so the limit applies to the actual
wire length without relying on aligned access. Sunfish selects the raw
NCI path, so this is a shared-driver correctness fix, not an observed
Sunfish NFC behavior change. The saved port patch was refreshed (SHA-256
`885bd47973d50b7dbb5d4021076fd6f001e1b283fd77e9eace96ed5a5cdfb9b`)
and passed reverse-apply checking against the current kernel tree.

The direct Pixel LLVM/CFI kernel build passed with
`CONFIG_NFC_ST_NCI_I2C=m`. Its staged `st-nci_i2c.ko.zst` SHA-256 is
`5b7231a72cb54a9fe23413d3cfb9a52f6f6efa71f5f746bc77783ce25bfab18b`;
the complete staged SHA256SUMS verification passed. The earlier Nix
rootfs package still contains the previous NFC module and needs a new Nix
generation before this fix can be tested on the phone. No phone reboot
or NFC tag test was performed for this change.

The Nix system and rootfs were later refreshed using that staged kernel.
Read-only extraction of the NFC I2C module from the new rootfs produced
the same SHA-256 as the direct build. The current local package is
`dist/os/build/pixel-4a/runs/run-normal-fwsource-3wiz_acq`; its generation
verifier and initrd firmware audit passed. It still needs a controlled
Pixel boot, NCI identity read, and disposable-tag test before NFC can
be called functional on SpectreOS.

## Neard boot activation (2026-12-06)

The current rootfs has the NFC module and `neard.service`, but the realized
system unit directory has no `multi-user.target.wants/neard.service` link.
The pinned NixOS neard module packages the service without enabling it, so
the daemon would not start on a normal boot. Pixel configuration now sets
`systemd.services.neard.wantedBy = [ "multi-user.target" ]`. Nix evaluation
returns that target. The pinned NixOS unit generator adds the target link
and extends the packaged service instead of replacing its ExecStart.
The focused generated `neard.service` unit derivation built locally; its
`[Install]` section contains `WantedBy=multi-user.target`. The packaged
service still supplies its executable and D-Bus alias. Comparing the old
and new system-unit derivations showed one new input, the neard unit. A
first broad rebuild requested 532 derivations, but inspection of the exact
selected outputs narrowed the missing inputs to three: `lndir` and two
disabled PipeWire/WirePlumber units. The signed public Nix cache restored
`lndir`, and the two local units rebuilt. The new system-unit directory
then built as `/nix/store/4mhm079z6sw2ln6zlb77vk9jy61bb6zx-system-units`.
It contains a link to the packaged `neard.service`, a generated drop-in,
and `multi-user.target.wants/neard.service -> ../neard.service`.

No new rootfs was produced. Toplevel evaluation requested an absent Rust
vendor source and used substantial temporary disk space before it was
stopped. The host had about 6.9 GiB free afterward, while the current
rootfs occupies about 6.0 GiB. Keep the current rootfs available until a
space-safe rebuild is possible. The existing rootfs still lacks the boot
link.
`DefaultPowered=false` and `ConstantPoll=false` remain in the current
configuration. This change still needs a new realized rootfs and physical
Pixel boot before it can count as a service or NFC function pass.

## Immediate interrupt during open (2026-12-12)

In a host mock an interrupt delivered inside enable_irq() reached the
thread before ndlc_open() had marked the controller powered. The handler
discarded the frame. The I2C transport now requests a masked IRQ before
registering the NCI adapter, unmasks after reset and waits for the thread
to finish when disabling it. Removal drains the raw transport before
canceling work. Closing an already inactive raw device skips reset and
IRQ reactivation. The IRQ ordering also affects legacy I2C controllers.
SPI transport code did not change.

The extracted GPL callbacks received the first frame in three successive
simulated opens. Tests covered double close, removal, short transfers,
allocation failure and all 256 raw payload lengths. The Pixel kernel
build passed and all 825 manifest entries verified. Only st-nci.ko.zst
and st-nci_i2c.ko.zst changed from the touch-wake build. The refreshed
port patch passed reverse-apply checking. Its SHA-256 at task 39 was
`a5bf781e66627fb4f2e7cd4825c65ca41f8bbdd8eee26f9786ca00664e179cc9`.
See Tasktree 38 and 39 for host evidence. This build has no new rootfs.
Physical interrupt timing, chip identity, NFC tag reads, the secure
element and the need for firmware updates remain unverified.

### Task 94 — raw NCI recovery

The host mock injected an interrupt during the closing reset. It delivered
one unwanted frame. After a failed write and retry, a queued packet and
the I/O error survived close, blocking the next open. Raw close now masks
the interrupt, synchronizes work and purges the transmit and receive queues
before reset. Raw open clears the previous fault before unmasking.

The sanitized mock recovered on the next valid frame in 32,133 truncated
or invalid cases. It received one immediate frame after reopening with
no stale transmit packet. See continuation/nfc94 for the test scripts,
sanitized.log and patch.log. The mock models queue counts and IRQ ordering.
Physical concurrency, controller firmware, tag reads and secure element
operation remain unverified under task 57. Rebuild any NFC diagnostic
that includes the older st-nci module before hardware testing.
