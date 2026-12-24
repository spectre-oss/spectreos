# Beryllium handoff · Xiaomi Pocophone F1 · SDM845

Follow the [phone bring-up workflow](../../DEVICE-BRINGUP.md) and [INVENTORY.md](INVENTORY.md).
Run `~/tasktree beryllium details` at session start.

## Working boundaries

* Focus on the libre/mainline Linux kernel (`codes/kernel`, `7.4.0-rc4`), device tree, U-Boot handoff, and drivers for Poco F1 (`beryllium`).
* Keep all Lab trials supervised, temporary, and **RAM-only** (`fastboot boot`). Never flash partitions or modify `userdata`/`system`/`vendor`/`boot`.
* Keep internal storage (`ufs_mem_hc`, `ufs_mem_phy`, `sdhc_2`) disabled in Lab DTB and excluded in Kconfig.
* Keep private identifiers and raw captures in `dist/os/spectre-lab/beryllium/private/`.

## Current status · 2026-12-21

* Connected physical Poco F1 verified on Fastboot via USB hub (`usb:1-7.2.1`, `product:beryllium`, SKU `M1805E10A` GLOBAL, `hwversion:4.29.0`, 6 GB RAM, 64 GB UFS, non-A/B, Tianma Novatek NT36672A panel).
* **Milestones `#2`–`#12` and `#14`–`#18` passed in Lab** ([run2.md](runs/run2.md), [run12.md](runs/run12.md), [run14.md](runs/run14.md), [run15.md](runs/run15.md), [run16.md](runs/run16.md), [run17.md](runs/run17.md), [run18.md](runs/run18.md)):
  - Direct Linux RAM boot (`boot.img`) and U-Boot → Linux FIT handoff (`uboot-boot.img`, `uboot_handoff=1`, `RECOVERY_OK`, `storage_isolated=yes count=0`).
  - **6 surgical kernel patches** (`kernel/patches/0001..0006*.patch`, mirrored in `codes/os/spectre-nix/devices/poco-f1/kernel-patches/`) eliminating `CLOCK_ALLOW_WRITE_DEBUGFS`, DSI PLL orphan reparenting WARN/taint, `camcc`/`gcc` ordering WARN/taint, `imx363` clock-lane DT issue, `slim-ngd` `fw_devlink` ordering errors, and `tas2559` warnings (`kernel_tainted=0`).
  - **Active hardware verification ([run15.md](runs/run15.md)):** Display `1080x2246@60Hz` cyan/amber, DPMS off/on, WLED `512→2047→3500→2047`, LEDs, `QCOM_LMH` CPUFreq (`policy0`/`policy4`), 23 thermal zones, RTC `s2idle` (`1136–1222 ms`), power/IIO, `zram [zstd]`, `crypto_ce=10`, `watchdog0`, input caps, `tee0`/`teepriv0` (`qseecom 0x1400000`).
  - **Live RAW10 camera streaming ([run16.md](runs/run16.md)):** IMX363 `1920x1080` 3/3 frames, AK7374/7375 focus `511` readback, OV7251 IR `640x480` 3/3 frames.
  - **Opt-in firmware-assisted RAM trial ([run17.md](runs/run17.md)):** `adsp:running`, `cdsp:running`, Venus V4L2 M2M (`/dev/video12` encoder + `/dev/video13` decoder), ALSA card `0 [F1]` (`MultiMedia1..4`, `VoiceMMode1`), `tas2559_uCDSP.bin` (`96514` B), `wcd934x-slim 0x108.1`, BT `hci0` QCA setup, `cfg80211` X.509 `sforshee`/`wens` loaded cleanly (fixed `bc-shim.py` base conversion + missing Lab Venus/audio Kconfig).
  - **`spectre-nix` integration & exact production `Image.gz` RAM boot ([run18.md](runs/run18.md)):** `kernel/prod-check.sh` compiled `pocoConfig` `Image.gz` (`15.72 MiB`) + Tianma/EBBG DTBs and booted `prod-uboot-boot.img` (`17.04 MiB`) cleanly on live hardware (`uname=Linux 7.4.0-rc4 aarch64`, `kernel_tainted=0`, `storage_isolated=yes count=0`, IMX363/OV7251/AK7375 pass, X.509 certs loaded, `RECOVERY_OK`).
  - **AI optimization guide (`#19`):** [docs/ai-kernel-optimization-guide.md](../../docs/ai-kernel-optimization-guide.md).
  - **Automatic display-OFF parking (`#20`, [run20.md](runs/run20.md)):** After every test, `tests/ram-trial.sh` automatically boots `dist/os/spectre-lab/beryllium/screen/screen-boot.img` (`BERYLLIUM-SCREEN-01`) with CRTC disabled, backlight `0`, and LEDs off to prevent pixel burn-in. Use `make -C codes/os/spectre-lab/devices/beryllium fastboot` (or `tests/screen-control.py fastboot`) to return to Fastboot on demand, or run `ram-trial.sh` directly (auto-wakes & auto-re-parks).
  - **Interactive Lab UI (`#21`, `#22`, [run21.md](runs/run21.md), [run22.md](runs/run22.md)):** Native `1080×2246` `libbhoo` UI (`ui/`, `init/ui-init.c`, `init/ui-present.c`, `ui-boot.img` `17.78 MiB`, serial `BERYLLIUM-UI-01`) expanded to **17 tests** with live-verified IR (`IR_OK`), Bluetooth (`BT_OK found=16`), SLPI Proximity/light via `CONFIG_QCOM_FASTRPC` + `CONFIG_QCOM_PD_MAPPER` + static `hexagonrpcd` + direct QRTR-400 SSC client (`PROX_OK state=FAR raw=4 acc=3 lux=0.0`), QSEECOM + TrustZone `keymaster64 v3` + Goodix TLMM GPIO (`FP_TEE_OK`, automatic `gfdip` probe when optional blobs are supplied), Wi-Fi status, NFC board-absent check, 120 s idle auto-blank, and seamless wake/park handoff (`make -C codes/os/spectre-lab/devices/beryllium ui`).
* **Remaining outside RAM-only Lab scope:**
  - Adreno 630 3D firmware (`a630_sqe.fw`, `a630_gmu.bin`) absent on host (provided by `pkgs.linux-firmware` in NixOS).
  - Full Goodix `gfdip` sensor geometry/OTP/enrollment requires signed `gfdip.*` blobs from the phone's `modem` partition (kept offline in RAM-only Lab; optional host drop-in at `dist/os/spectre-lab/beryllium/private/gfdip/`).
  - Pre-existing `qcom_labibb_ocp_recovery_worker` IRQ 86 WARN on `s2idle` resume observed in `run17.md` (`ram.kBucilPC`).
  - `qcom_rng` reports TRNG unsupported under TrustZone policy (`/dev/hwrng` returns `-1`).
  - Stage 4 (`#13`): operator-controlled flashing / full SpectreOS userspace boot (`modem.mbn`/`ipa` + firmware-backed 3D GPU).
