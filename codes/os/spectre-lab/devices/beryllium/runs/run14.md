# Beryllium boot warning & taint fixes (#14)

Date: 2026-12-21
Device: Xiaomi Pocophone F1 (`beryllium`), SKU `M1805E10A` (`GLOBAL`), `hwversion=4.29.0`, 6 GB RAM, Tianma Novatek NT36672A panel.
Image: `dist/os/spectre-lab/beryllium/uboot-boot.img` (`11,870,208` bytes, `sha256=5c7e8c5023c18a34e4f2d5e01572711db411134c675d05d72d015b4c25ebfef4`).
Private capture: `dist/os/spectre-lab/beryllium/private/ram.5Btw3yK8/` (`172,471` bytes, `RECOVERY_OK` in `17 s`, `storage_isolated=yes count=0`, payload SHA-256 `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568`).

## Patches verified on live hardware (`codes/os/spectre-lab/devices/beryllium/kernel/patches/`)

| Patch | Warning/defect fixed | Live verification (`ram.5Btw3yK8`) |
| --- | --- | --- |
| `0001-clk-remove-debug-writeable-clk-debugfs-macro.patch` | Leftover `#define CLOCK_ALLOW_WRITE_DEBUGFS` security banner in `drivers/clk/clk.c` | Banner completely gone |
| `0002-clk-do-not-enable-parent-when-reparenting-unprepared-orphan.patch` | `DSI PLL(0) lock failed`, `clk_core_disable`/`clk_core_unprepare` WARN traces & kernel taint | Zero DSI PLL errors, zero clk WARNs, `kernel_tainted=0` |
| `0003-arm64-dts-qcom-sdm845-order-camcc-after-gcc-camera-ahb.patch` | `titan_top_gdsc status stuck at 'off'` WARN trace & kernel taint | Zero `titan_top_gdsc` WARN, `kernel_tainted=0` |
| `0004-arm64-dts-qcom-beryllium-fix-imx363-clock-lane-and-includes.patch` | `duplicated lane 1 in clock-lanes, using defaults` & duplicate `q6afe.h`/`q6asm.h` includes | Zero `duplicated lane` warnings |
| `0005-slimbus-qcom-ngd-ctrl-defer-registration-to-late-initcall-sync.patch` | Three `qcom,slim-ngd` `fw_devlink` `0x180` device-link errors | Zero `slim-ngd` link errors |
| `0006-asoc-tas2559-mark-internal-functions-static.patch` | 13 `-Wmissing-prototypes` warnings in `sound/soc/codecs/tas2559.c` | Zero `tas2559.c` compiler warnings |

## Remaining expected messages (firmware-free Lab)

* `tas2559_uCDSP.bin`, `qca/crbtfw21.tlv`, `regulatory.db`, `qcom/a630_sqe.fw` return `-2 ENOENT` (tested with firmware in `#17`).
* `CRYPTO_DEV_QCE` is upstream-marked `BROKEN` (`depends on BROKEN && ARCH_QCOM` due to TrustZone races) and excluded from `lab_defconfig`.
* `kernel_tainted=0` confirmed across the entire boot, `s2idle`, DPMS cycle, and USB export.
