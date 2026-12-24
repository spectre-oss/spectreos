# A630 firmware work · Fajita #24

> Archived firmware work. Follow the [current kernel driver scope](../HANDOFF.md).
> Replacement firmware and signing tasks are on hold. Keep the inquiry unsent.

The [source search](run20.md) is on hold. The
[Qualcomm SDM845 product description](https://www.qualcomm.com/processors/application-processors/products/sdm845)
and [Qualcomm Linux GMU host interface](https://github.com/qualcomm-linux/kgsl/blob/gfx-kernel.le.0.0/adreno_a6xx_gmu.h)
did not provide a complete firmware implementation or an authorization
procedure for a custom OnePlus ZAP image. No vendor firmware was used.

## Original protocol component

[firmware/hfi.c](firmware/hfi.c) implements the firmware side of the
legacy host firmware interface startup exchange on private ring snapshots.
The pinned Linux tree is a867c0a1f40f635433ebfba772234fd41462c753 under
dist/os/spectre-lab/fajita/mainline. See drivers/gpu/drm/msm/adreno
a6xx_gmu.c for legacy selection, a6xx_hfi.c for a6xx_hfi_start_v1 and
a6xx_build_bw_table, and a6xx_hfi.h for message layout. The [fixture
generator](firmware/fixture.py) checks source hashes and extracts the
Linux SDM845 bandwidth writer and message definitions for independent tests.
The debug buffer and performance inputs are synthetic.

The component checks initialization, version, performance and bandwidth
tables, and test requests in order. It retains performance data, checks
the fixed bandwidth table and tags replies with the request sequence.
No received addresses are dereferenced and no votes are applied. The
acknowledgments describe parsing only. The version reply and strict
validation rules are implementation choices awaiting hardware validation.

## Tests

From this directory use `make hfi-image` for the offline image or run
`bash hfi-image.sh` against an existing verified base. Run the optional
emulator with Unicorn 2.1.4 and LLVM 22 on the host.

```sh
out=$(realpath ../../../../../dist/os/spectre-lab/fajita/hfi)
PYTHONPATH="$out/emu" python3 -B firmware/emulate.py "$out"
python3 -B verify_hfi.py "$out/../private/hfi.KInaqqkV"
```

* Host AddressSanitizer and UndefinedBehaviorSanitizer passed. Leak detection
  was disabled because the traced runner rejected it. The test uses static
  buffers. The first run exposed a wrong frequency index in a test assertion,
  corrected before building the phone image.
* Two Cortex-M3 compilations matched, with no external symbols. SHA-256
  c72ad586d5b59aded6aad94c9a7f9c7ea27e167bb4d247583d6fe23945ba4bdd.
  The emulator linked that object into a test harness with RAM only.
  The normal run passed. Changing a bandwidth address in a private copy
  of the fixture caused the emulator test to fail.
* Two boot image builds matched SHA-256
  c744e83e4d392dd65b9622c34c534d05b08e44b5dda61f244e4898b42e45353a.
  Private trial hfi.KInaqqkV ran the ARM64 CPU build in a storage-disabled
  RAM boot. It tested 512 synthetic cold and 512 warm exchanges across all
  ring offsets, totaling 5,120 accepted commands. All 159 single-word
  bandwidth mutations were rejected. Additional tests cover incomplete
  messages, malformed headers, invalid indices, order and backpressure.
  The host received 32 snapshots through record 493 on one USB link.
  The original Fastboot device returned on slot B at 44.69 seconds.
  The verifier rejected duplicate, mislabeled, incomplete and wrong-baseline
  captures in memory.

## Remaining requirements

This is a relocatable component without a GMU entry point. The phone ran
only the CPU test. SQE still returned ENOENT. There is no claim of actual
GMU execution, power management, ZAP acceptance or accelerated rendering.
Before a GPU trial, establish documented GMU boot, shared-memory transport,
interrupt and power ownership, a complete SQE implementation and a supported
authorization route for a compatible ZAP image. The emulator test memory
layout is arbitrary and must never be treated as a device layout.
