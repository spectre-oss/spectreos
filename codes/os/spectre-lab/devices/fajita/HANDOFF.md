# Fajita handoff · OnePlus 6T · SDM845

Between tests, use [the screen-off RAM session](runs/run140.md) on the connected 6T.

See [USB progress and replay timings](runs/run131.md) for RAM trials.

Follow the [phone bring-up workflow](../../DEVICE-BRINGUP.md).
Use the [Fajita inventory](INVENTORY.md), [board comparison](BOARD.md) and
[codec tables](CODECS.md) for hardware and firmware dependencies.
Build the task tree, then test in SpectreOS Lab in this order.

**U-Boot and kernel boot → display → USB data export → remaining drivers
and all kernel modules → full SpectreOS boot.**

## Next session

Run `~/tasktree fajita details`. Use `~/tasktree fajita resume` for a short check-in.
The [temporary U-Boot handoff](runs/run61.md#verified-temporary-u-boot-handoff--78-62-and-46)
passed twice on the 6T. Keep the early path from #78 as the baseline.
The relocated #76 image entered CrashDump. Do not repeat that build.
[Display through early U-Boot](runs/run47.md) passed #47. The host verified
the original phone on slot B under #80. [USB export](runs/run48.md) passed
at 12 Mbps including planned reconnect. #12 remains open for unplanned
loss and high speed. [Storage isolation](runs/run50.md) passed offline.
[Platform checks](runs/run49.md) passed #49 through early U-Boot. Two [instrumented 480 Mbps trials](runs/run12.md) passed #89. Keep 12 Mbps as the default until #12 is resolved. See [camera and codec prerequisites](runs/run52.md) and [passive peripheral samples](runs/run94.md).
Keep the [direct boot](runs/run6.md) as a separate reference. See #38 for
inventory and #39 for provenance. Full SpectreOS follows combined Lab testing.

## Current scope · 13 December 2026

Develop and test the libre Linux kernel and its drivers in SpectreOS Lab.
Preserve the device's original firmware, bootloader, TrustZone, Android
installation and partitions. The owner wants driver compatibility with
existing firmware. Firmware replacement and signing are outside this scope.

See the [Fajita build and recovery guide](README.md).
Existing task #12 tracks [USB stability](runs/run14.md)
and [suspend recovery](runs/run15.md). #14 still needs physical confirmation
of the transition to silent and Hall sensor events.

## Working boundaries

* Work on kernel sources, configuration, device tree, driver patches and
  diagnostics. Use published sources and documented interfaces. No reverse
  engineering. Changes to the generated kernel tree need a source patch
  to survive a clean build.
* Keep trials supervised, temporary and RAM-only. Preserve the existing
  storage exclusions and recovery checks. Never flash or change slots.
  The current Lab has no access to the phone's internal firmware files.
  Read-only access is a possible future design and has not been tested or
  authorized here. Do not mount partitions, extract files or bundle vendor
  payloads as part of routine driver work.
* Treat #20 and its firmware tasks as historical unless the owner explicitly
  reopens that scope. Do not develop replacement SQE, GMU or ZAP firmware,
  pursue signing, or send the archived inquiry.

## How to interpret the GPU tests

The [MSM diagnostic](runs/run8.md) verified display output through KMS. The
storage-disabled image contains no GPU firmware. Its request for
`qcom/a630_sqe.fw` returned ENOENT and the two MSM 3D queries returned ENXIO.
Record that as a missing runtime dependency. It establishes neither a defect
in the kernel driver nor a ZAP signature rejection. Compatibility with the
original firmware remains untested.

The [PRIME test](runs/run20.md) verified CPU-written pixels. The [HFI test](runs/run24.md)
ran on the phone CPU and in a host emulator. Hardware 3D remains unverified.
Keep those results separate from future hardware-rendering evidence.

## Driver integration follow-up

[NFC cold registration](runs/run58.md) passed. Fajita's fingerprint candidates
use platform drivers in the downstream source. No biometric testing.
[Camera and haptics integration](runs/run100.md) reached two CCI adapters and
five registrations. The [Titan probe ordering fix](runs/run101.md) passed two RAM boots. Validate wiring before enabling
camera endpoints. Keep the motor disabled. The [isolated haptics fixes](runs/run128.md) passed ARM64 mocks only.

The [front](runs/run107.md), [auxiliary](runs/run108.md) and [main](runs/run109.md)
identity probes passed separately. The [D-PHY graph](runs/run110.md) passed
with explicit PHY and PLL supplies. Keep IMX519 separate until #111
resolves C-PHY support. For #112 see the [internal pattern test](runs/run112.md).
The Lab camera drivers require verified internal bars before streaming.
Never infer scene capture or focus support from synthetic frames.

[Audio profile](runs/run114.md) uses the LMH kernel with the reviewed
audio.config additions. Build and verify separately from the other
profiles. Six virtual ALSA modes passed. Physical playback and mic
capture require further work on the ADSP and SLIMbus dependencies.

[SLIMbus ordering](runs/run115.md) cleared four proxy link errors in the
isolated NGD build. Keep the #114 control for comparisons. Use
verify_ngd.py with the baseline and ordered trial directories. Physical
audio remains deferred with ADSP disabled.

The [combined wireless, NFC and audio preflight](runs/run127.md) is ready for a RAM trial. The physical regression remains open.
