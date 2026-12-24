# Fajita USB stability · Tasktree #12 and #16

13 December 2026. Four consecutive supervised RAM trials on the same
6T, cable and port passed. All returned to the original Fastboot serial
on slot B. No partition write or slot change was requested.

## Changes retained

* [lab.dts](lab.dts) disables USB 2 gadget link power management on the
  Fajita DWC3 controller. Host speed stayed at 480 Mbps. This setting
  is local to Lab. It may affect idle power, which was not measured.
* [lab_defconfig](lab_defconfig) disables the optional serial console
  while retaining ACM. In the pinned Linux source, gserial_alloc_line
  initializes a console on line zero and gs_console_disconnect can
  dequeue its request. Two earlier disconnects showed an ep1in dequeue
  error. It disappeared after removing the unused console.
* [inventory.sh](inventory.sh) uses the bound controller's soft_connect
  interface. Seven incomplete samples including addressed state can
  trigger recovery, capped at two attempts. Configured and suspended
  connections are excluded. The normal image never requests a test
  disconnect. The test image requests exactly one after five configured
  samples and waits two seconds before reconnecting.
* [capture.py](capture.py) tracks USB device number as well as identity.
  [port_watch.py](port_watch.py) polls the direct host port every 25 ms.
  [verify_link.py](verify_link.py) checks complete inventory, sequence
  continuity and overlap, device uptime, link count, ACM reopening,
  markers across snapshots, endpoint errors and Fastboot return.
  The launcher checks the original phone serial and slot separately.

## Measurements

| Private run | Trial | Snapshots | Kernel sequence | Host disconnect to configured | Return |
| --- | --- | ---: | --- | --- | --- |
| tjNNKpzS | normal | 33 | 0–492 | uninterrupted | 44.66 s |
| i5pp8Plx | controlled | 29 | 0–492 | 2.370 s | 44.71 s |
| 874mtUgz | normal | 33 | 0–492 | uninterrupted | 44.72 s |
| gn9qokaH | controlled | 30 | 0–493 | 2.345 s | 44.47 s |

All four final logs show zero automatic retries. The reconnect times
include the deliberate two-second delay. Replayed records match through
the last complete snapshot. No claim is made about events after it.
The host watcher log for 874mtUgz stops early. The separate recorder
logged the return and a fresh Fastboot query verified the serial and slot.

Before this change, host and device could stay in the addressed or
default state without completing enumeration. Limiting speed to 12 Mbps
did not prevent this. Run I0sLosz2 returned without any inventory with
the new console setting alone. The following four clean trials support
the LPM workaround on this setup. They do not prove a unique electrical
or protocol cause, long-duration stability or behavior on other hosts.

## Reproduction

Run `make reconnect-image` here for both offline images and the host
and ARM64 BusyBox fixtures when the emulator is available. The final
incremental rebuild matched the deployed files byte for byte.

* Normal boot.img SHA-256 `ce0ee990f187c714aa6dd27b1129dc7c16ab62fa4eb2d85b8cd31caa209ebd2f`
* Diagnostic reconnect.img SHA-256 `00ff20affbd8f3c8d2b41f0a2c5484bed57a56f3b4984ffee748b08541db43a3`

Evidence lives under dist/os/spectre-lab/fajita/private/run.ID.
Use `python3 -B verify_link.py RUN_DIRECTORY` and add `--reconnect`
for controlled trials. Keep kernel logs and identifiers private.
