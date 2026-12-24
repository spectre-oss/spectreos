# Fajita USB logging · Tasktree #12

Three supervised, serial-bound RAM boots on 13 December 2026 used the
same mainline kernel and device tree as [#6](run6.md). All three returned
to the original Fastboot serial on slot B. Times are seconds from recorder
start. No partition writes or slot changes were requested.

| Private run | USB result | Fastboot return |
| --- | --- | --- |
| run.FDB4nJzB | No Lab enumeration observed | 44.67 |
| run.FI3jv9NC | Lab at 5.72, two snapshots through record 450, disappeared at 13.86 | 44.69 |
| run.U12pvkmL | Lab at 11.13, 28 snapshots through record 492, disappeared at 40.61 | 44.37 |

The first two images had identical SHA-256
`8e44be3769305c79a7ac241995bc523dc5e2d873a4a2c5447412d311f382b403`.
The last image, `384272b78a7ae45c8f43b75c93a0481938f1752dc8c47bcd7d2ae3ea7db20b15`,
added USB state samples, earlier reporting and up to two gadget rebinds
after five consecutive detached, powered or default samples. All 35
samples showed active runtime PM. One was detached, five addressed,
then 29 configured. No rebind fired. The host initially saw errno 13
opening ACM, then succeeded. That transient permission failure does not
explain the missing enumeration or physical port disappearance.

The old reader kept a stale descriptor across USB loss. The new reader
closes it, discards partial frames and rediscovers the matching gadget.
The read-only /dev/kmsg helper replays the retained ring each second.
All 28 complete snapshots had identical overlapping records, starting
at sequence 0, with no gaps through 492. Messages after the last sample
and any dropped data outside those bounds are unknown. Raw kernel logs
may contain device identifiers and remain private under
dist/os/spectre-lab/fajita/private. Never publish raw captures.

In the last trial, direct lookup of qcom/a630_sqe.fw failed at 0.914 s
and 3.316 s with ENOENT. The firmware-free image did not reach a verified
GPU submission. The display still reported an active CRTC. No evidence
ties the firmware error to the USB interruptions.

Run `python3 -B test_frames.py` here for framing and sequence checks.
Run `python3 test_usb.py QEMU BUSYBOX` with the ARM64 emulator and the
built BusyBox for mock USB state tests. Neither proves physical reconnect.
The remaining investigation needs host USB event logs synchronized
with device state across an actual disconnect.

## Early U-Boot high-speed export · #89

13 December 2026. Build `bash uboot-image.sh --usb-high` uses the LMH
kernel and the same digest fixture as [#48](run48.md). Both simulated
addresses passed for build.2Bs8D7pi, SHA-256
`346c2706dc02f87c0ce7ef779af6f2e16a7b57c1e8b4f32d2c93e5df3e48893b`.
Run `python3 -B verify_export.py --high-speed RUN_DIRECTORY`.
The speed is negotiated link speed, not measured application throughput.

| Private run | Configured links at 480 Mbps | Matched pairs | Fastboot B | Result |
|---|---:|---:|---:|---|
| uboot.odzJbv4X | 3 | 40 | 56.88 s | Failed stability |
| uboot.uAeL4GHS | 1 | 41 | 56.87 s | Passed through record 485 |

The first run detached at 39.474 and 48.477 seconds and was configured
again at 40.371 and 48.837. Host runtime was active, control on, overcurrent
count zero. Device retry stayed zero around the first loss. DWC3 emitted
149 remote wakeup errors, versus zero in the clean repeat. The mainline
u_serial.c write path attempts a wake on a suspended port. DWC3 rejects
that request when remote wake is unconfigured. These messages can be a
consequence of the interruption. The triggering event remains unresolved.
Keep full speed as the routine export profile. Compare host disconnect
timing to gadget suspend and reset events before changing PHY settings.
Use [#51](run51.md) for the concurrent firmware result.

## Instrumented repeat · #91 and #89

The first observation run uboot.wG7QHrhI returned to Fastboot after
21.96 s without a report. ARM64 BusyBox reproduced a shell arithmetic
syntax error in the original counter. [The test](test_observe.py)
now executes the repaired [observation script](observe.sh) on packaged
BusyBox using isolated sysfs fixtures before packaging.

Build `bash uboot-image.sh --usb-high-observe` produced build.oZdoSc7k
with SHA-256 `8bc12846c6cc3585cac46a59ebb10a19229dc26475830108e8ebba6c28acd37f`.
Both EL1 offsets passed. Two trials of this same image passed
`python3 -B verify_export.py --high-speed RUN_DIRECTORY`.

| Run | Negotiated Mbps | Links | Verified pairs | Last record | Fastboot B |
|---|---:|---:|---:|---:|---:|
| uboot.KmYSOF8p | 480 | 1 | 39 | 493 | 56.75 s |
| uboot.CRR1BKUz | 480 | 1 | 41 | 493 | 56.99 s |

Both enabled composite_suspend and composite_resume debug messages.
Record 451 in both logs showed an initial gadget suspend. Neither showed
a later suspend or resume within the captured interval. Both connections
remained configured until recovery. The earlier spontaneous detach did
not recur, so its cause remains open under #12. Instrumentation may affect
timing. Retain the original failed trace. These observations also support
the [media preflight](run52.md).
