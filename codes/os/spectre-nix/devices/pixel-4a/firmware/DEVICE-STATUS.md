# Pixel 4a firmware replacement device gate

## Staged firmware inventory

The checked [staged filename inventory](staged-inventory.json) classifies all
36 files in two older local Sunfish firmware store outputs. Run
`python check-staged-inventory.py /path/to/older/firmware-root` for those
outputs, or add `--current-stage` for the current private extractor. The
current extractor omits the public regulatory pair and the removed
`drv2624.bin` waveform, so its expected count is 33. This is a package
inventory, not proof that
every file executes on this Pixel. No binary contents are copied into the
manifest.

The set includes three GPU executables, five wireless executables, five
wireless data files, five other remote-processor executables, six
remote-processor configuration files, nine fingerprint secure-app segments,
one haptics waveform, and two regulatory database files. The current device
definition filters `drv2624.bin` from the firmware passed into SpectreOS;
the two older store outputs inspected for this inventory still contain it.
The waveform-free controller test below does not establish a complete
SpectreOS haptics test. The regulatory database is data and should not be
counted as executable firmware. The current build obtains it from
`pkgs.wireless-regdb`, outside the private extractor.

The mainline Sunfish device tree explicitly names ADSP, CDSP, modem, IPA,
and GPU ZAP firmware requests. It keeps ADSP manual-boot because of an
observed startup problem. The other staged names need runtime request
evidence before their use or dispensability can be decided. Firmware already
stored in boot partitions, controller ROM, or Android vendor partitions is
outside this 36-file staging inventory and remains in the overall goal.
The read-only [partition-level inventory](BOOT-CHAIN-INVENTORY.md) now records
the connected slot-B phone's boot-chain and subsystem partition names without
reading private state or image bytes. Those dependencies remain unresolved.

## NFC status

The installed Android 13 build advertises NFC features and has a running
`android.hardware.nfc.INfc/default` HAL. On the 2026-12-05 check its
framework `nfc` Binder service and app process were absent, while Package
Manager logged a `com.android.nfc` UID mismatch. A stock Android tag read
has therefore not been established. On a subsequent boot that day, the
framework `nfc` Binder service was present and `dumpsys nfc` reported
`mState=on`; this confirms the earlier service absence was specific to that
boot, but still does not establish a tag read. The
mainline Sunfish DTS originally had only a commented `st21nfc nfc@8` marker
on I2C2. A candidate `st,st21nfcd` node and GPL raw NCI driver path have
now been added and compiled in the full SpectreOS Pixel 4a kernel build, but
have not been booted on this Pixel.
Read-only sysfs inspection of the stock Android boot identified an I2C
device at `/sys/bus/i2c/devices/0-0008`, bound to the `st21nfc` driver. Its
OF node resolves to `/soc/i2c@0x888000/st21nfc@08` and names `irq-gpios`,
`reset-gpios`, `pidle-gpios`, and `clkreq-gpios`. Android denied the ADB shell
permission to read their values. The published GPL-2.0
[Sunfish NFC DTSI](https://android.googlesource.com/kernel/msm/+/refs/tags/android-s-beta-5_r0.4/arch/arm64/boot/dts/google/sm7150-sunfish-nfc.dtsi)
identifies compatible `st,st21nfc`, IRQ GPIO 37, reset GPIO 67, idle GPIO 94,
and clock-request GPIO 31, with I2C address `0x08`. Its `qupv3_se2_i2c`
controller has the physical address `0x888000`, which is mainline `&i2c2`.
These are published source facts, not a readout of the active overlay on this
specific phone. The original mainline ST NFC drivers matched ST21NFCA/B/C,
not the stock `st,st21nfc` string. The applied ST21NFCD raw NCI patches add
the `st,st21nfcd` match, but the exact controller revision and protocol
compatibility on this Pixel remain unverified. See [the NFC port record](NFC-PORT.md).

The published GPL-2.0
[Android Sunfish `st21nfc` driver](https://android.googlesource.com/kernel/msm/+/refs/tags/android-s-beta-5_r0.4/drivers/nfc/st21nfc.c)
matches `st,st21nfc` and exposes a raw NCI transport through a character
device. Its source mentions an ST21NFCD-specific recovery operation, but
that alone does not prove the silicon revision in this phone. A replacement
must establish the revision and support the controller's NCI startup, tag
operations, and any required secure-element path with publishable code.
The published Sunfish NFC HAL configuration names `st54j_fw.bin` and
`st54j_conf.bin` as firmware update files, and both filenames are present in
the installed Android `/vendor/firmware` listing. Whether Android loads
them on every boot is unverified. They are outside the 36-file SpectreOS
staging inventory and remain potential blob-free NFC dependencies; no file
contents were read or copied. See [the NFC port record](NFC-PORT.md).

The available Android 13 boot image's 416 KiB DTB decompiles and contains
`/soc/i2c@0x888000`, but no `st21nfc@08` node. The live NFC node is therefore
supplied outside that base DTB, likely by a device-tree overlay; the exact
source still needs confirmation. No proprietary DTB contents were copied
into this repository.

The Pixel bootloader rejected a read-only `fastboot fetch dtbo_b` request
because it does not support `fetch`. A previously verified RAM-only Android
boot supplied a root shell, but SELinux denied reads of both the live NFC
properties and `/dev/block/by-name/dtbo_b`. A temporary permissive-mode
request was also denied, leaving SELinux enforcing throughout. The phone
was rebooted to installed slot B afterward. These access checks did not
identify GPIO numbers or copy DTBO bytes.
No SpectreOS NFC controller detection, firmware-free operation, tag read,
card emulation, or secure-element path has been validated. NFC therefore
remains an open hardware function in the replacement goal. No NFC tag or
subscriber identifiers were collected for this check.

## Bluetooth variant observed on stock Android

The connected Pixel's Android Bluetooth patch-loader log opened
`/vendor/firmware/crbtfw21.tlv` and `/vendor/firmware/crnv21.bin`, then
reported firmware download success. The [filtered lines](bluetooth-stock-loader.log)
contain no SIM or subscriber information. The loader tried a `crnv21.b00`
alternate first, found none, and used the `.bin` file. No `01` or `32`
variant appeared in the filtered current-boot log. This is direct evidence
for this phone's stock Android boot, not a SpectreOS Bluetooth test.

The Pixel-specific Nix firmware recipe now includes only the observed `21`
Bluetooth pair. The installer-supplied path filters `01` and `32` variants
from older staged payload trees, as well as `drv2624.bin`. This reduces
packaged proprietary payloads but does not replace the required `21`
Bluetooth firmware. Booting SpectreOS and verifying controller discovery,
pairing and data transfer remain required before this packaging change can be
considered validated on the target system.

The actual Nix [filter](../firmware-filter.nix) was evaluated against all 36
manifest paths with the local Nix store rooted under `/tmp`. It retained 30
paths, including exactly `crbtfw21.tlv` and `crnv21.bin` under `qca/`, and
excluded the haptics waveform. Both edited Nix expressions parsed. This
checks package selection, not the resulting boot image or Bluetooth runtime.

Read-only inspection on 2026-12-05 found the connected Pixel 4a running stock
Android 13 on slot B. ADB was authorized. The bootloader reported unlocked
(`ro.boot.flash.locked=0`, verified boot state `orange`). The ADB shell had no
`su` command, and GPU sysfs files were permission denied to that shell.

The stock `/vendor/firmware` directory listed `a618_gmu.bin`, `a630_gmu.bin`,
`a630_sqe.fw`, and A615 ZAP segments, along with CDSP segments. Directory
presence does not establish which GMU binary was loaded. The SpectreOS Nix
recipe currently stages `a630_gmu.bin`, `a630_sqe.fw`, `a615_zap.mbn`, and
`cdsp.mbn`; its separate firmware package also contains wireless and Bluetooth
payloads. These are still runtime dependencies, not replacements.

The GMU and SQE source under this directory is diagnostic replacement work.
The linked GMU image passes host and Cortex-M3 emulator checks and a bounded
RAM-only physical test on the Pixel. The Android-created four-ring HFI table
answered synthetic INIT and FW_VERSION requests, then the stock firmware path
resumed and Android completed boot. A real graphics test additionally needs
the full GMU protocol, complete SQE packet handling, ZAP path, and the rest of
GPU initialization.

A second RAM-only physical test on 2026-12-05 used the independent GMU image
with the mainline-style three-queue HFI layout. The diagnostic reported
`result=80000201 cmd_read=7 rsp_write=7 matched=1`; Android subsequently
reported boot complete. This confirms a small synthetic mainline-style HFI
exchange on the physical GMU, not a mainline Linux boot or a replacement for
the stock graphics firmware. See [the GMU test details](gmu/README.md).

The original SQE boot and bounded packet probes now have reproducibly
assembled images in `sqe/`. Mesa's QRisc emulator exercises them. A temporary
RAM-only kernel test also executed the arithmetic boot probe on the physical
Pixel's SQE and read its expected register marker `$04=0x37d9`, `$05=3`,
`$06=0` through the public CP status interface. The probe bytes were restored
before normal startup; Android completed boot, and the 60-second watchdog
returned the phone to installed Android on slot B. The
[filtered result](sqe/physical-boot-probe.log) contains no subscriber data.
The scratch packet probe has not run on the phone and uses an emulator-only
address. A separate KGSL-shaped dispatcher accepts the measured Android
11-word init packet and one- or two-word NOPs in the host emulator; valid,
malformed, and duplicate-init cases pass. It has no GPU memory-write handler and has not
run on the phone. No full SQE replacement has booted graphics.

The phone was then rebooted out of the RAM image. Its installed Android 13
build on slot B reported boot complete and boot animation stopped.

A later RAM boot traced stock HFI command metadata: the Pixel sent INIT,
FW_VERSION, PERF_TABLE, BW_VOTE_TBL and TEST in that order. The performance
table declared 8 GPU and 2 GMU levels; the bandwidth table declared 12
levels and 2 CNOC commands. The trace did not expose subscriber information.
The phone was rebooted from that RAM image and its installed Android boot
completed normally.

A separate one-shot audit measured the first GPU performance and bandwidth
packets. The independent decoder now accepts that captured shape and rejects
an altered RPMh resource ID in host and Cortex-M3 tests. It does not apply
votes or run graphics on replacement firmware. The phone returned to its
installed Android boot after this test.

An earlier read-only command-database dump from the same Pixel also contains
the `gfx.lvl`, `cx.lvl`, and `mx.lvl` ARC resource addresses and 16-bit VLVL
tables. The independent performance decoder checks captured votes against
those measured rail tables. Host tests and the linked Cortex-M3 build pass;
the actual RPMh programming sequence and on-device replacement remain open.

A later bounded RAM-only kernel audit read the GMU RSC TCS banks. The
eight-command capture found the measured DDR and CNOC resource addresses and
enabled ARC commands for `gfx.lvl` and `mx.lvl` in bank 3. The audit was
read-only, and [the filtered result](gmu/tcs-startup-snapshot.log) contains no
SIM or subscriber data. It establishes startup register contents, not write
order or a replacement vote backend. After the temporary test the phone
returned to its installed Android on slot B: `sys.boot_completed=1`, boot
animation stopped, and the stock ADB shell again had no `su` command.

A further bounded RAM-only DCVS audit sampled bank 3 before and after real
GPU frequency requests during Android UI animations. Its
[filtered log](gmu/dcvs-tcs-transitions.log) shows `gfx.lvl` values 2–6 and
`mx.lvl` values 2–3 as frequency requests changed, with the bank enable mask
remaining `0xc0`. All 14 readouts match the ARC indices in the separately
captured HFI performance table. No bandwidth request was captured. This narrows the
independent GMU vote backend's expected results but does not implement its
write sequence or completion handshake. The phone again returned to its
installed Android on slot B and boot completed.
The GPL KGSL bus path sends GMU bandwidth requests only on A640/A680. A
separate temporary Pixel boot found `gmu=0` and no legacy MSM bus client for
all 32 sampled bus requests, while the `qcom,gpubw` devfreq governor recorded
36 bandwidth transitions during UI use. The matching device tree binds that
governor to the GPU. See the [bus-path evidence](gmu/ap-bus-path.log) and
[devfreq counters](gmu/gpubw-transitions.log). Exact RPMh commands and GMU
bandwidth-table use in other power states remain unknown. The phone returned
to its installed Android boot after the audit.

The independent GMU endpoint now parses the runtime HFI DCVS command and
selects ARC votes from accepted table state. Host success/failure tests and
the linked Cortex-M3 image pass. No hardware callback applies those votes,
and the new command has not run on the phone as replacement firmware. The
live Sunfish GPU device tree enables `qcom,gpu-quirk-hfi-use-reg`; matching
KGSL uses GMU control registers plus a DCVS out-of-band request for the
observed runtime frequency changes. The full register path remains
unimplemented in the independent GMU code. The startup HFI performance table remains
relevant as the source of the frequency indices.
An independent bounded decoder for the register payload now passes host
success/failure tests and links into the Cortex-M3 image. OOB dispatch,
physical vote application, return-register completion, and an on-device
replacement test remain open.
The public A618 OOB transport uses request bit 23 and polls reply bit 31.
The independent code now recognizes the request and gates its proposed reply
on backend success in host tests. It has no live GMU interrupt dispatch or
MMIO writes, so this is not an on-device DCVS replacement.
A further bounded physical readout of the actual AP-visible DCVS registers
confirmed the packed frequency request at six indices, the skipped bandwidth
index, and zero return status in 18 calls. See the [filtered register log](gmu/dcvs-register-readout.log)
and [audit patch](gmu/android-gmu-dcvs-register-audit.patch). The temporary
image used RAM-only Fastboot boot; installed Android on slot B booted after
the test. This verifies the request encoding, not an independent GMU vote.
A one-shot original Cortex-M3 probe subsequently read four AP-written markers
at core addresses `0x41ff0`–`0x41ffc`, confirming the GMU-side DTCM view of
the DCVS payload registers on the physical Pixel. The
[filtered result](gmu/dcvs-dtcm-map-probe.log) matched all four markers.
The temporary kernel restored those words and reloaded stock firmware; no
replacement vote or OOB acknowledgment was attempted.
A subsequent one-shot OOB probe observed the AP raw request bit 23 set, but
the Cortex-M3 NVIC pending words did not change in that temporary startup
state. The [filtered result](gmu/oob-nvic-probe.log) limits this to a negative
pre-stock-firmware routing test; the interrupt-enable setup is not yet known.
A follow-up physical readout found all four host-to-GMU interrupt-enable
banks zero in that pre-stock-firmware state. The AP raw request bit set, while
the routed-info and Cortex-M3 pending words stayed zero. See the
[filtered enable-bank capture](gmu/oob-route-enable-readout.log). Stock
firmware's enable sequence remains to be observed; no replacement OOB
handler or vote backend was exercised.
The next RAM-only readout sampled the same enable banks during three
successful stock-firmware DCVS requests. They were `0x1`, `0xfe`,
`0x00ff0000`, and `0xff000000`, rather than the pre-stock zeros. The
[filtered stock readout](gmu/stock-oob-enable-readout.log) establishes the
AP-visible masks but not the Cortex-M3 NVIC line or replacement handling.
A RAM-only attempt to install those masks during the diagnostic sampler
returned to installed Android before a log could be collected. The result
is inconclusive, and that packer option has been removed. The independent
path still needs a verified request and acknowledgment mechanism.
An independent DTCM mailbox protocol now offers a driver-side alternative:
the AP publishes a bounded DCVS payload with a sequence, and the GMU records
a sequence-matched success or error. Its host tests and freestanding
Cortex-M3 compile pass. The stock driver does not use it, and no real
hardware vote backend exists.
The independent Cortex-M3 mailbox code then completed a one-shot RAM-only
physical exchange on the Pixel: a valid frequency-5 request returned success,
and an invalid frequency-8 request returned an explicit error. The
[filtered device line](gmu/dcvs-mailbox-physical.log) reports `matched=1`.
The test callback did not apply a hardware vote; stock firmware resumed
after the probe. A production AP driver and real vote backend remain open.
An AP-side mailbox helper now passes a host end-to-end test against the GMU
service, including timeout handling that blocks reuse until reset. It is not
integrated into the phone kernel; a real vote backend is still absent.
Another read-only physical DCVS audit found that the public GMU `GX_VOTE_IDX`
and `MX_VOTE_IDX` registers stayed at `2/2` while live TCS votes changed.
The [filtered capture](gmu/dcvs-vote-index-readout.log) rules out treating
those boot-control registers as observed runtime vote outputs. The correct
runtime write and completion sequence remains open.

No SIM identifiers, subscriber information, or phone number were collected.

## Haptics: waveform-free controller test

The physical Pixel also ran a temporary Android boot with the stock DRV2624
module blacklisted. A replacement module built from the GPL driver with its
external waveform loader removed bound at I²C address `2-005a`. The local
playback record reports the controller GO register at `0x0` before a short
real-time pulse, `0x1` during it, and `0x0` after it. The module had no firmware
loader imports, and the audit recorded no request for `drv2624.bin` during this
test. The temporary boot image was not flashed. Detailed build and test
evidence is in `sunfish-blob-audit.md` and `private/rtp-android.P4jM8D/` in
the local `sunfish-modem-research` tree.

This verifies controller-level playback without the external waveform file.
It does not verify perceived vibration or the SpectreOS GPIO, I²C, uinput and
force-feedback service path. Those need an on-device SpectreOS test before
the haptics dependency can be called complete. The controller's resident
firmware is also outside this test.

The SpectreOS service now retries if `/dev/i2c-9` is absent during early boot.
Its former `ConditionPathExists` made systemd skip the unit instead of applying
`Restart=on-failure`. This integration change has passed a diff check, but has
not been booted on the phone. The local Nix parser could not create `/nix/store`
in this workspace, so a Nix evaluation is still needed before deployment.

The current staged Pixel kernel config in
`dist/os/build/kernel-pixel-4a/out/config` has `CONFIG_INPUT_UINPUT=y`,
`CONFIG_I2C_CHARDEV=y`, and `CONFIG_GPIO_CDEV=y`, matching the daemon's three
kernel interfaces. All 824 files in that stage passed `sha256sum -c SHA256SUMS`
on 2026-12-06. A separate GPU diagnostic build has uinput disabled; it is not
the staged Pixel kernel. The daemon passed Python syntax compilation. These
checks do not replace a SpectreOS vibration test on the phone.

## Touchscreen update payload

The local firmware staging script does not copy `ftm5_fw.ftb`, and the Pixel
4a Nix firmware list does not name it. A prior temporary Android boot denied
that exact update-file request and still reached boot complete with the FTM5
input node registered. This supports keeping the update payload absent from
SpectreOS. It does not replace the touchscreen controller's resident firmware
or prove a physical touch gesture on the current SpectreOS build.

On 2026-12-06, the GPL `stmfts` driver was tightened to reject short I2C
responses during FTM5 probe and status readback. A positive short read had
previously been treated as a successful probe; the status sysfs method also
returned a positive byte count without formatting the status buffer.
The full LLVM/CFI Pixel kernel rebuilt with `CONFIG_TOUCHSCREEN_STMFTS=y`;
its staged `Image` SHA-256 is
`4872e00b8381276ed4d5361387316b940b6fdcefdd8028faa0b1a87c1d2211a3`.
All 824 staged file hashes verified. No phone boot, touch gesture, suspend
resume, or controller-resident firmware check was performed for this build.
