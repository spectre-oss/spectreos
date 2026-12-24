# Beryllium Lab Run 20 — Automatic Display-OFF Park Image & Post-Test Parking (#20)

## Scope

Implemented a dedicated RAM-only **display-OFF parking session** (`BERYLLIUM-SCREEN-01`) for the **Xiaomi Pocophone F1 (`beryllium`, `c2aa50ba`, `usb:1-7.2.1`)** to prevent pixel burn-in / image retention after every test, while remaining remotely controllable to reboot back into Fastboot on demand.

No phone partitions were flashed or mounted. Storage (`ufs_mem_hc`, `ufs_mem_phy`, `sdhc_2`) remains disabled in `beryllium.dtb` and verified absent at runtime.

## Components Added / Updated

- **Static ARM64 PID 1:** [init/screen-init.c](../init/screen-init.c)
  - Holds `/dev/dri/card0` open as DRM master (prevents `lastclose()`/fbcon from re-enabling the panel).
  - Writes `0` to `/sys/class/backlight/backlight/brightness`, turns off `white:status`/`white:flash`/`yellow:flash`, blanks `fb0`, and disables the DSI CRTC (`DRM_IOCTL_MODE_SETCRTC` with `fb_id=0, mode_valid=0`).
  - Verifies OFF via `DRM_IOCTL_MODE_GETCRTC` (`!mode_valid && !fb_id`), atomic `ACTIVE == 0`, and `actual_brightness == 0`.
  - Exposes strict ASCII line commands over USB CDC-ACM (`BERYLLIUM-SCREEN-01`): `OFF`, `STATUS`, `FASTBOOT` (no shell, no network, no arbitrary execution).
  - Independent watchdog: 45 s initial grace before first `OFF` handshake; 35 s stale-heartbeat timeout after USB disconnect so the phone always recovers to Fastboot if unplugged or the host shuts down.
- **Image builder:** [init/screen-image.sh](../init/screen-image.sh) (`make -C codes/os/spectre-lab/devices/beryllium screen-image`)
  - Output: `dist/os/spectre-lab/beryllium/screen/screen-boot.img` (`11,223,040` bytes, `sha256=0db96482b0b91dce56849510c93a362be65acb745f738a4c6b969f1f54b26436`).
- **Host controller:** [tests/screen-control.py](../tests/screen-control.py) (`status`, `off`, `fastboot`, `park`, `state`), with udev `PermissionError` retry and `os.access(R_OK|W_OK)` check.
- **Auto-wake & auto-park integration:** [tests/ram-trial.sh](../tests/ram-trial.sh)
  - Automatically wakes `BERYLLIUM-SCREEN-01` → Fastboot before running a trial if the phone is parked.
  - After confirming `RECOVERY_OK serial=$serial`, automatically re-parks into `screen-boot.img` (`AUTO_PARK=1` default) **even when the trial capture failed**, preserving `cap_rc`.
- **Makefile targets:** `screen-image`, `park`, `fastboot` in [Makefile](../Makefile).
- **Host unit tests:** [tests/test_screen_control.py](../tests/test_screen_control.py) — **7/7 OK**.

## Live Hardware Verification (`c2aa50ba`, `usb:1-7.2.1`)

| Test | Command / Action | Observed Result | Status |
| --- | --- | --- | --- |
| Live Test 1: Park from Fastboot | `screen-control.py park && status && state` | Sent `10960 KB` (`0.277s`), booted (`0.072s`), `PARK_OK display=OFF serial=BERYLLIUM-SCREEN-01`, `status=OFF`, `state=parked` | PASS |
| Live Test 2: Watchdog persistence (> 45 s) | Wait `50 s` → `screen-control.py status && state` | `OFF`, `parked` (USB heartbeat kept display-OFF session alive past 45 s initial grace & 35 s stale timeout) | PASS |
| Live Test 3: Full cycle from parked state | `bash tests/ram-trial.sh` (`ram.2VtDLTUm`) | Auto-woke `FASTBOOT_READY serial=c2aa50ba` → booted Lab `boot.img` (`11276 KB`, `0.286s`) → `CAPTURE_OK bytes=180771`, `kernel_tainted=0`, `storage_isolated=yes count=0`, IMX363 3/3 + AK7375 `511` + OV7251 3/3, exact 64 KiB SHA-256 `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568` → `RECOVERY_OK serial=c2aa50ba` → auto-parked `PARK_OK display=OFF serial=BERYLLIUM-SCREEN-01` → final `status=OFF` | PASS |

## Current Phone State

Phone is left parked in **`BERYLLIUM-SCREEN-01`** with display **OFF** (`status=OFF`, `state=parked`). Run `make -C codes/os/spectre-lab/devices/beryllium fastboot` (or simply run `tests/ram-trial.sh`, which wakes automatically) before the next Fastboot operation.
