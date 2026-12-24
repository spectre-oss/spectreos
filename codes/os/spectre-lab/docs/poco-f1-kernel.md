# How We Get and Build the Poco F1 (`beryllium`) Kernel in SpectreOS Lab

This guide explains where the libre/mainline Linux kernel for the **Xiaomi Pocophone F1 (`beryllium`, Qualcomm SDM845)** comes from, what patches sit on top of upstream Linux, and how [devices/beryllium/](../devices/beryllium/) builds, verifies, and RAM-boots it without modifying any phone partition.

---

## 1. Where the Kernel Source Comes From

The kernel lives in the monorepo at [codes/kernel/](../../../kernel/) with two Git remotes:

| Remote | URL | Role |
| --- | --- | --- |
| `upstream` | `https://github.com/torvalds/linux.git` | Upstream mainline Linux (`v7.4-rc4`, pinned base `a867c0a1f40f635433ebfba772234fd41462c753`) |
| `origin` | `https://github.com/spectre-oss/spectre-kernel.git` | SpectreOS mainline kernel fork carrying reviewed SDM845/Beryllium and SM7150/Sunfish board and driver commits |

### Pinned Beryllium Commit Stack (`a867c0a1f..0e88e0c95`)

The Lab build script ([kernel/kernel.sh](../devices/beryllium/kernel/kernel.sh)) exports a clean, reproducible archive directly from the local `codes/kernel` Git object store at commit `0e88e0c95` (`7.4.0-rc4-beryllium-lab`) into `dist/os/spectre-lab/beryllium/mainline` (never mutating `codes/kernel/`).

Key Poco F1 (`beryllium`) commits on top of upstream `v7.4-rc4`:

| Commit | Purpose |
| --- | --- |
| `17a50281f` | `rpmsg: qcom_glink`: SDM845 channel wakeup + dead-DSP TX abort |
| `04611eadb` | `media: i2c: imx363`: unified Sony IMX363 rear camera driver |
| `7a10a9b4c` | `ASoC: qdsp6`: unified Q6Voice, AFE/TDM, ADM/ASM, and Q6Core topologies |
| `017ffbe0b` | `arm64: dts: qcom: sdm845`: Xiaomi Pocophone F1 (`beryllium`) and PMI8998 board support |
| `039c2b33f` | `sdm845/beryllium`: PMI8998 FG/haptics, TAS2559, BU64748, Tianma/EBBG panels, DSI, clocks |
| `c1a5af7d8` | `sdm845/beryllium`: Sunny AK7374 10-bit focus actuator |
| `7aee7bfbc` | `regulator: qcom-labibb`: defer OCP IRQ until `rdev` is assigned (required for Poco F1 LCD rails) |
| `4db23de75` | `remoteproc: qcom_q6v5_pas`: defer beryllium SLPI boot until userspace listener |
| `5413b303f` | `tee: qseecom`: expose Qualcomm QSEE trusted applications via TEE subsystem |
| `1b6cbfa44` | `sdm845/beryllium`: OV7251 IR camera strobe and LM3644 IR LED driver |

---

## 2. How We Configure and Isolate the Lab Kernel

SpectreOS Lab enforces **strict storage and firmware isolation** for RAM-only bring-up so the phone's existing partitions (`boot`, `system`, `vendor`, `userdata`, `persist`, `modemst*`) and original firmware remain untouched:

1. **Kernel configuration ([kernel/lab_defconfig](../devices/beryllium/kernel/lab_defconfig)):**
   - Built reproducibly via `KCONFIG_ALLCONFIG=lab_defconfig alldefconfig` and cross-checked against an independent `recheck/.config` (`cmp`).
   - Validated by [kernel/check_config.py](../devices/beryllium/kernel/check_config.py):
     - **Required (`=y`):** SDM845 clocks/pinctrl/interconnect, RPMh, `REGULATOR_QCOM_LABIBB`, `DRM_MSM_DPU`/`DSI`, `DRM_PANEL_NOVATEK_NT36672A`, `BACKLIGHT_QCOM_WLED`, `TOUCHSCREEN_NOVATEK_NVT_TS`, `USB_DWC3_QCOM`, `USB_CONFIGFS_ACM`.
     - **Explicitly excluded:** `SCSI`, `SCSI_UFSHCD`, `MMC`, `PHY_QCOM_QMP_UFS`, `USB_STORAGE`, `MODULES`, `EXTRA_FIRMWARE=""`.
2. **Lab Device Tree overlay ([kernel/lab.dts](../devices/beryllium/kernel/lab.dts)):**
   - Includes `sdm845-xiaomi-beryllium-tianma.dts`.
   - Explicitly disables internal storage (`&ufs_mem_hc`, `&ufs_mem_phy`, `&sdhc_2`) and unverified remoteproc/video engines (`&adsp_pas`, `&cdsp_pas`, `&mss_pil`, `&slpi_pas`, `&ipa`, `&venus`).
   - Adds `snps,usb2-gadget-lpm-disable` on `&usb_1_dwc3` for reliable USB 2.0 CDC-ACM diagnostics.
   - Compiled with the freshly built kernel `dtc` and verified by [kernel/check_dtb.py](../devices/beryllium/kernel/check_dtb.py).

---

## 3. How We Build the RAM-Only `boot.img` Offline

From the repository root:

```sh
make -C codes/os/spectre-lab/devices/beryllium image
(cd dist/os/spectre-lab/beryllium && sha256sum -c SHA256SUMS)
```

What each step does:

1. **`kernel/kernel.sh`:**
   - Archives commit `0e88e0c95` from `codes/kernel` into `dist/os/spectre-lab/beryllium/mainline`.
   - Installs [kernel/bc-shim.py](../devices/beryllium/kernel/bc-shim.py) into `dist/os/spectre-lab/beryllium/tools/bc` so `kernel/time/timeconst.bc` generates `include/generated/timeconst.h` even on minimal hosts without GNU `bc`.
   - Compiles `Image.gz` and `scripts/dtc/dtc` using `ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu-`.
   - Compiles and validates `beryllium.dtb`.
2. **`init/initramfs.sh`:**
   - Compiles a self-contained static ARM64 `/init` from [init/lab-init.c](../devices/beryllium/init/lab-init.c) and [common/init/drm.c](../common/init/drm.c) using `aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s` (no external BusyBox binary required).
   - Verifies static AArch64 ELF headers (`readelf`) and packs a reproducible `lab.cpio.gz`.
   - At runtime, `/init` spawns an independent **35-second watchdog** that calls `reboot(LINUX_REBOOT_CMD_RESTART2, "bootloader")`, sets up USB CDC-ACM (`BERYLLIUM-LAB-01`), renders distinguishable KMS test frames (cyan / amber), reads back DRM/backlight/input/thermal/storage-isolation state, streams a deterministic 64 KiB payload + full `klogctl` kernel log over `/dev/ttyGS0`, and cleanly reboots back into Fastboot.
3. **`init/image.sh`:**
   - Concatenates `Image.gz` + `beryllium.dtb` (`Image.gz-dtb`).
   - Packs an Android boot v0 image (`--header_version 0 --base 0 --pagesize 4096 --second_offset 0x00f00000`) with `mkbootimg`, verifies size `< 64 MiB`, unpacks with `unpack_bootimg` to byte-compare kernel and ramdisk, and writes `SHA256SUMS`.

---

## 4. Supervised RAM-Only Boot and Recovery

```sh
bash codes/os/spectre-lab/devices/beryllium/tests/ram-trial.sh
```

- Verifies `SHA256SUMS` and checks that **only** the recorded Poco F1 serial (`dist/os/spectre-lab/beryllium/private/serial`) is connected in Fastboot.
- Uses **`fastboot boot`** (RAM-only — **never** `fastboot flash`).
- Captures `/dev/ttyACM*` (`BERYLLIUM-LAB-01`) with [tests/capture.py](../devices/beryllium/tests/capture.py), verifies framing, `storage_isolated=yes count=0`, and the 64 KiB payload SHA-256 digest, then waits for the same Fastboot serial to return.
- **Manual recovery** (if Xiaomi ABL stalls on a USB transfer and shows *"Press any key to shutdown"*): hold **Volume Down + Power** to re-enter Fastboot. A USB 2.0 port/hub is recommended for Xiaomi SDM845 ABL Fastboot stability.
- **Automatic display-OFF parking ([run20.md](../devices/beryllium/runs/run20.md)):** After every `ram-trial.sh` run (and after `RECOVERY_OK`), the handset automatically boots the RAM-only display-OFF session (`BERYLLIUM-SCREEN-01`, `screen-boot.img`) to prevent pixel burn-in. Check status with `python3 -B codes/os/spectre-lab/devices/beryllium/tests/screen-control.py status`, park manually with `make -C codes/os/spectre-lab/devices/beryllium park`, or return to Fastboot with `make -C codes/os/spectre-lab/devices/beryllium fastboot`. `ram-trial.sh` wakes from parked state automatically.

---

## 5. Lab Patches, Firmware Trial & Production Integration

Six standalone patches live in [devices/beryllium/kernel/patches/](../devices/beryllium/kernel/patches/) and are mirrored to [codes/os/spectre-nix/devices/poco-f1/kernel-patches/](../../../spectre-nix/devices/poco-f1/kernel-patches/) (applied idempotently via `postPatch` in `codes/os/spectre-nix/common/kernel-builder.nix`):

1. `0001-clk-remove-debug-writeable-clk-debugfs-macro.patch`
2. `0002-clk-do-not-enable-parent-when-reparenting-unprepared-orphan.patch`
3. `0003-arm64-dts-qcom-sdm845-order-camcc-after-gcc-camera-ahb.patch`
4. `0004-arm64-dts-qcom-beryllium-fix-imx363-clock-lane-and-includes.patch`
5. `0005-slimbus-qcom-ngd-ctrl-defer-registration-to-late-initcall-sync.patch`
6. `0006-asoc-tas2559-mark-internal-functions-static.patch`

- **Opt-in firmware-assisted RAM trial ([run17.md](../devices/beryllium/runs/run17.md)):**
  ```sh
  bash codes/os/spectre-lab/devices/beryllium/init/fw-trial-image.sh
  bash codes/os/spectre-lab/devices/beryllium/tests/ram-trial.sh dist/os/spectre-lab/beryllium/fw-trial/uboot-fw-boot.img
  ```
- **Exact production `pocoConfig` build & RAM boot ([run18.md](../devices/beryllium/runs/run18.md)):**
  ```sh
  bash codes/os/spectre-lab/devices/beryllium/kernel/prod-check.sh
  bash codes/os/spectre-lab/devices/beryllium/tests/ram-trial.sh dist/os/spectre-lab/beryllium/prod-uboot-boot.img
  ```
- **Promoting patches into `codes/kernel` (only when `codes/kernel` is clean):**
  ```sh
  git -C codes/kernel am codes/os/spectre-nix/devices/poco-f1/kernel-patches/*.patch
  python3 codes/os/spectre-nix/scripts/verify-kernel.py
  ```
- For ongoing tuning, benchmarking, and safety rules, see the **[AI Guide: Optimizing SpectreOS Linux Kernels](ai-kernel-optimization-guide.md)**.
