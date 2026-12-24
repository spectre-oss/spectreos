# Pixel 4a Lab evidence, 2026-12-12

Tasktree project `sunfish`, audit #141. All hardware observations here are from supervised RAM boots. They cover individual functions only. Integrated acceptance is #65.

## Kernel source rule

SpectreLab accepts only original project code or open-source code with verifiable source and compatible terms. This includes built-ins, loadable modules, generated code, embedded payloads and device trees. Record origin, revision, license, local edits and build inputs before including code. Omit opaque or unresolved inputs. Use documented interfaces and observed behavior only. Never reverse engineer blobs. Record unavailable features as blocked when they require nonfree code. Track pre-existing boot ROM, firmware, calibration and signing dependencies separately. A license label or a successful bind cannot establish that the full stack is libre.

## Current baseline

* Serial image SHA-256 `a4bba96f50461c87cbb8477e5091c07c3b3c5c9faa4661d36b0a363e70783932`, 64 MiB. Verified its manifest and matched the staged config against the build output. Linux 7.4.0-rc4-sunfish-lab+. No change to Android or slot B requested.
* [77 bound bus driver paths](bound-drivers.txt) observed over the authenticated serial shell. Collected unique /sys/bus/*/drivers/* directories having at least one device symlink with a driver backlink. This excludes unbound drivers, subsystems without such links and unloaded modules. Adreno and fingerprint bindings do not prove rendering or authentication.
* 442 modules.builtin entries, 409 modular config settings, zero .ko outputs in the minimal build. These counts measure different things. CONFIG_EXTRA_FIRMWARE and CONFIG_INITRAMFS_SOURCE are empty. No .ko or firmware path found in the serial initramfs. An embedded-code and source audit remains open under #65. Only ram and zram block devices and loopback networking were visible. Keep UFS disabled.
* #136 list, grid, item selection, return and retained scroll exercised across runs. The latest grid returned to index 10 at scroll 1194. #140 guided trace reported 706 moves and 232 frames on 3bcbf27d. Host tests exercise Start, guides and exit. #138 Volume Down wrapped. Volume Up lacked physical events in Lab and reportedly also failed in Fastboot. Cause unknown.
* #137 authenticated status and same-device Fastboot return verified. Normal restart dispatch passed host tests only. [#124](run124.md) verified same-device Android startup via Fastboot. #122 needs timed return and #123 needs restoration evidence.
* #130 f769bb89 opened telemetry at +13.2 s. Interactive PTY, separate stderr, exit 37, 64 KiB binary round trip and reconnect after client termination passed. The serial shell still uses SSH authentication. Physical cable recovery and an SSH-free option remain unverified. #128 live UI replacement remains open.
* 4dd677fe separated blocking USB telemetry from the UI. With no telemetry reader the worker waited while the input loop polled. Owner confirmed touch, tap for sleep and wake, medium hold to select and long hold for menu. Two toggles, five contacts and no display errors. Supersedes the gesture mapping in #139. Menu shutdown untested.
* a4bba96f Torch test 11. Owner confirmed rear light and three-second stop. LED brightness returned to zero. Built-in leds-qcom-flash observed. No camera strobe or camera stream result inferred. Recorded 16 contacts and 16 lifts. Single-touch works. Multitouch and suspend remain open.
* Host checks repeated for this audit with -Wall -Wextra -Werror on tests/present.c, tests/labctl.c and tests/torch.c. All passed, including mocked early stop and timeout. tests/actions.py and tests/retry-touch.py passed.

See the [source review](../../../spectre-nix/docs/sunfish-source-audit.md) and [iteration plan](../../ITERATION.md). Historical full-profile module evidence does not apply to this minimal kernel.

## Source spot checks

[Seven driver source records](driver-sources.tsv) pair built-in and config evidence with current checkout hashes. Kernel HEAD 0e88e0c954f7946bd1a6ddda8c77bd9836a5ea6a has local edits. These hashes identify inspected files only. Reproduce the build and audit dependencies before claiming a complete match to the running binary. Volume Up shares the GPIO keys driver and remains unverified.
