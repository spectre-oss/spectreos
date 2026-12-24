# AI Guide: Optimizing SpectreOS Linux Kernels

This guide gives AI coding agents (and human reviewers) a concrete, safety-gated playbook for optimizing mainline Linux kernels (`codes/kernel`, `7.4.0-rc4`) for SpectreOS mobile targets — grounded in live hardware evidence from **Xiaomi Pocophone F1 (`beryllium`, Qualcomm SDM845)** in [codes/os/spectre-lab/devices/beryllium/](../devices/beryllium/).

---

## 1. Non-Negotiable Safety Gates

Every AI agent MUST enforce these gates before building, booting, or modifying a phone kernel:

1. **RAM-only always in Lab:** Only ever boot via `fastboot -s <SERIAL> boot <image>` through [tests/ram-trial.sh](../devices/beryllium/tests/ram-trial.sh). **Never** run `fastboot flash`, `fastboot erase`, or mount/modify internal partitions (`boot`, `system`, `vendor`, `userdata`, `persist`, `modemst*`).
2. **Enforce storage isolation in Lab DTBs:** Every Lab DTB MUST keep `ufshc@1d84000`, `phy@1d87000`, and `mmc@8804000` set to `status = "disabled";` and pass [kernel/check_dtb.py](../devices/beryllium/kernel/check_dtb.py) (which parses `dtc -I dtb -O dts` via brace-balanced `node_block()`, never fragile `awk` regexes).
3. **SDM845 ABL USB quirk:** Xiaomi Poco F1 Fastboot stalls on direct USB 3.x Intel xHCI bulk transfers. Always use a **USB 2.0 hub** (e.g., `usb:1-7.2.1`) and **never** run `fastboot getvar` immediately before `fastboot boot` (triggers ABL `GetVar Variable Not found` desync).
4. **Hardware recovery guard:** Keep the independent **35-second PID 1 watchdog** calling `reboot(LINUX_REBOOT_CMD_RESTART2, "bootloader")` and `panic=12` on the kernel command line. Manual fallback: hold **Volume Down + Power**.
5. **Single-change discipline:** Change **one** subsystem, patch, or Kconfig knob per A/B trial so regressions are unambiguously attributed.
6. **Preserve security hardening:** Never disable `SECURITY_APPARMOR`, `SECURITY_LANDLOCK`, `SECURITY_YAMA`, `RANDOMIZE_BASE`, `CFI`, or `SHADOW_CALL_STACK` to chase synthetic benchmarks.
7. **Keep `codes/kernel/` clean:** Never modify dirty/unrelated working tree files in `codes/kernel/`. Stage device fixes as standalone numbered patches in `codes/os/spectre-lab/devices/<codename>/kernel/patches/` and mirror them to `codes/os/spectre-nix/devices/<device>/kernel-patches/`.
8. **Zero proprietary blobs in kernel Git:** `codes/os/spectre-nix/scripts/verify-kernel.py` enforces zero `.mbn`/`.fw`/`.bin`/`.tlv`/`.img`/`.elf` files committed on top of upstream `base-*`.
9. **Leave the display OFF after every test (burn-in protection):** Always park the handset into the RAM-only display-OFF session (`BERYLLIUM-SCREEN-01`) after each test (`ram-trial.sh` does this automatically via `AUTO_PARK=1` after `RECOVERY_OK`, even when `cap_rc != 0`). Before starting the next Fastboot operation, run `tests/screen-control.py fastboot` (or let `ram-trial.sh` auto-wake it), and verify `screen-control.py status` prints `OFF` when finishing a session.
10. **Disk hygiene (clean up build trees):** Check `df -h` before launching full kernel builds, keep temporary staging directories auto-cleaned inside scripts, and run `make -C codes/os/spectre-lab/devices/beryllium clean-build` after verification to remove gigabytes of archived source trees and `.o`/`.a` build artifacts while preserving verified images, `screen/`, `private/`, and `SHA256SUMS`.

---

## 2. Reproducible A/B/A Hardware Benchmarking Protocol

Because phone SoCs throttle dynamically and ABL USB transfers vary with hub topology, every optimization claim MUST follow an **A/B/A** protocol:

1. **Preconditions (record in `runs/run<id>.md`):**
   - Same physical handset, USB 2.0 hub path, and ambient setup.
   - Comparable starting battery level and idle die temperature (Beryllium Lab baseline: `~34.4–37.1 °C` across 23 TSENS zones, `pm8998-thermal` `~36.0–36.4 °C`, battery `3.73–3.79 V`).
   - Identical `lab.cpio.gz` and storage-disabled `beryllium.dtb` when comparing kernel images (use `prod-check.sh` to swap only `Image.gz`).
2. **Minimum 3 runs per configuration** (baseline A → candidate B → baseline A) to separate real gains from thermal drift or battery droop. Report the **median**, not the best run.
3. **Structured telemetry captured over CDC-ACM (`BERYLLIUM-LAB-01`):**
   - Boot-to-ACM elapsed time and recovery time (`RECOVERY_OK`).
   - `kernel_tainted` (must stay `0` on baseline Lab boot; investigate any `TAINT_WARN`/`512`).
   - `storage_isolated=yes count=0` and exact 64 KiB payload SHA-256 (`d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568`).
   - `dmesg` timestamps (`PRINTK_TIME=y`), `initcall_debug` durations when tuning boot time, `MemTotal`, thermal samples, CPUFreq policies, and subsystem probe results (`cam-probe`, `fw-probe`, DRM/DPMS/WLED).
4. **Capture retention:** Save every run in `dist/os/spectre-lab/<codename>/private/ram.*` and summarize in `codes/os/spectre-lab/devices/<codename>/runs/run<id>.md` (indexed in `runs/README.md`).

---

## 3. Optimization Playbook by Domain (Grounded in Beryllium Lab)

### 3.1 Boot Time, Probe Ordering & Deferred Probes

- **Symptoms to grep in `acm.log`:** `deferred probe`, `fw_devlink`, `sync_state() pending`, `status stuck at 'off'`, and `initcall` spikes with `initcall_debug`.
- **Real Beryllium examples:**
  - `0003-arm64-dts-qcom-sdm845-order-camcc-after-gcc-camera-ahb.patch`: Added `<&gcc GCC_CAMERA_AHB_CLK>` `"iface"` to `clock_camcc` in `sdm845.dtsi` and deferred in `camcc-sdm845.c`. Eliminated the `titan_top_gdsc status stuck at 'off'` WARN and cleared kernel taint.
  - `0005-slimbus-qcom-ngd-ctrl-defer-registration-to-late-initcall-sync.patch`: Moved `qcom,slim-ngd-ctrl` registration to `late_initcall_sync`, eliminating three `fw_devlink` `0x180` ordering errors before ADSP comes up.
- **Optimization rules:**
  - Fix DT clock/regulator/reset dependencies before increasing `DRIVER_DEFERRED_PROBE_TIMEOUT`.
  - Keep `remoteproc` firmware loading asynchronous; do not block early KMS or USB gadget enumeration waiting for DSPs.
  - Note that `sync_state() pending` lines for disabled Lab nodes (`506a000.gmu`, `1436400.pmu`) are expected in firmware-free Lab runs.

### 3.2 Kernel Footprint, Attack Surface & Build-Host Shims

- **Debug surface:** `0001-clk-remove-debug-writeable-clk-debugfs-macro.patch` removed `#define CLOCK_ALLOW_WRITE_DEBUGFS` from `drivers/clk/clk.c`, preventing unreviewed debugfs clock mutation and reducing taint risk.
- **Compiler hygiene:** `0006-asoc-tas2559-mark-internal-functions-static.patch` marked 13 internal helpers `static`, eliminating compiler warnings and shrinking exported symbol footprint.
- **Size & unused SoC pruning:**
  - When optimizing monolithic `pocoConfig` (`Image.gz`), inspect `scripts/bloat-o-meter vmlinux.old vmlinux` after every config change.
  - Prune non-SDM845 clock/pinctrl/interconnect drivers (as `lab_defconfig` already does) and keep unused filesystems/drivers disabled before tuning compression (`GZIP` vs `ZSTD` vs `LZ4`).
  - Keep **image size well below 64 MiB** (`boot` partition on Beryllium is `0x3FFC000` / 64 MiB; Lab `Image.gz` is `10.32 MiB`, Lab `boot.img` is `~11.0 MiB`, production `pocoConfig` `Image.gz` is `15.72 MiB` / `prod-uboot-boot.img` is `17.04 MiB`, and `uboot-fw-boot.img` with 12 MiB firmware initrd is `~22.6 MiB`).
- **Host build-tool shim pitfall (critical lesson from Run 17):**
  - Minimal hosts without GNU `bc` need [kernel/bc-shim.py](../devices/beryllium/kernel/bc-shim.py) not only for `kernel/time/timeconst.bc`, **but also** for `lib/build_OID_registry` (`echo "ibase=10; obase=2; <N>" | bc`). A shim that silently drops stdin produces an all-zero `oid_registry_data.c`, breaking `cfg80211` `regulatory.db` X.509/PKCS7 verification with `-65` / `Unknown OID: 1.2.840.113549.1.7.2`.
  - Always assert `42, 134, 72, 134, 247, 13, 1, 7, 2` in `lib/oid_registry_data.c` after any kernel build using a `bc` shim.

### 3.3 CPU Scheduling, Frequency Scaling, LMH & Power (`s2idle`)

- **Verified SDM845 topology (`run15.md`, `run17.md`):**
  - `policy0` (Kryo 385 Silver): `schedutil`, `300000`–`1766400 kHz` (18 OPPs).
  - `policy4` (Kryo 385 Gold): `schedutil`, `825600`–`2649600 kHz` (23 OPPs).
  - Key knobs: `CONFIG_ENERGY_MODEL=y`, `CONFIG_SCHED_CLUSTER=y`, `CONFIG_ARM_QCOM_CPUFREQ_HW=y`, `CONFIG_QCOM_LMH=y`, `CONFIG_INTERCONNECT_QCOM_OSM_L3=y`, `CONFIG_WQ_POWER_EFFICIENT_DEFAULT=y`, `CONFIG_UCLAMP_TASK=y`.
  - **Production default governor note (`run18.md`):** `pocoConfig` currently boots with `scaling_governor=performance` (inherited from `base-aarch64.config`), whereas Lab uses `schedutil`. Benchmark switching `beryllium.config` to `CONFIG_CPU_FREQ_DEFAULT_GOV_SCHEDUTIL=y` via A/B/A before tuning OPPs.
- **Preemption trade-off:**
  - Lab uses `CONFIG_PREEMPT=y` + `CONFIG_HZ_1000=y` for responsive UI/frame pacing and fast IRQ latency.
  - Compare `PREEMPT` vs `PREEMPT_VOLUNTARY` and `HZ_250` vs `HZ_1000` only with measured audio glitching, Wayland frame-time p99, and idle power/wakeups.
- **Suspend-to-idle (`s2idle` / `freeze`):**
  - Baseline verified via RTC wake alarm before USB gadget setup: `s2idle_elapsed_ms=1136–1201`, `wake_delta_s=3`, `wake_arm_rc=0`, `s2idle_rc=0`.
  - Known driver bug to fix upstream: `qcom_labibb_ocp_recovery_worker` logged `WARNING: kernel/irq/manage.c:776 at __enable_irq+0x4c/0x7c` (`Unbalanced enable for IRQ 86`, `kernel_tainted=512`) during `s2idle` resume in `ram.kBucilPC` (`run17.md`). Audit `enable_irq`/`disable_irq_nosync` balance in `drivers/regulator/qcom-labibb-regulator.c` under resume OCP races.

### 3.4 Memory, ZRAM & Reserved Memory

- **Observed baseline:** `MemTotal: 5689532–5689596 kB` (`~5.43 GiB` usable out of 6 GB physical RAM).
- **Verified knobs:**
  - `CONFIG_ZRAM=y`, `CONFIG_ZRAM_BACKEND_ZSTD=y`, `CONFIG_CRYPTO_ZSTD=y` (active `[zstd]` in sysfs).
  - `CONFIG_LRU_GEN=y`, `CONFIG_LRU_GEN_ENABLED=y` (MGLRU).
  - `CONFIG_CMA=y` (`CMA_SIZE_MBYTES=32`).
- **Tuning tips:**
  - Benchmark `zstd` vs `lz4` on ZRAM under real app-switching memory pressure (`zstd` gives higher compression ratio; `lz4` lowers CPU cost on low-battery/thermal limits).
  - Never shrink Device Tree `reserved-memory` regions (`adsp_mem`, `cdsp_mem`, `venus_mem`, `rmtfs_mem`, `tz_mem`) without checking the exact ELF segment sizes of stock firmware (`adsp.mbn` is `13.5 MB`, `cdsp.mbn` is `2.8 MB`).

### 3.5 Display, DSI PLL, Backlight & GPU

- **Verified baseline:** Tianma Novatek NT36672A `1080x2246@60Hz` (`161331 kHz` pixel clock), WLED `0..4095` (`512→2047→3500→2047` exact readback `rc=0`), DPMS off/on (`active=0` / `1`).
- **DSI PLL orphan reparenting fix:** `0002-clk-do-not-enable-parent-when-reparenting-unprepared-orphan.patch` fixed `clk_core_reparent_orphans_nolock()` to call `clk_reparent()` directly when `!orphan->prepare_count`. Never revert this — removing it reintroduces DSI PLL lock failures, clock WARNs, and kernel taint.
- **LAB/IBB over-current observation:** `qcom-lab-ibb-regulator` logged `Over-Current interrupt fired!` during DPMS blank/unblank cycles (`run15.md`, `run17.md`). Account for panel sequencing/delay when optimizing wake-from-blank latency.
- **Adreno 630 3D:** Requires `a630_sqe.fw` and `a630_gmu.bin` (supplied by `pkgs.linux-firmware` in `spectre-nix`, absent from the minimal Lab host `/lib/firmware/qcom/`). Keep KMS modesetting working independently of 3D firmware.

### 3.6 Thermal Management

- **23 thermal zones active** (`QCOM_TSENS`, `QCOM_SPMI_TEMP_ALARM`, `QCOM_SPMI_ADC_TM5`, `QCOM_LMH`). Idle readings: `gpu-top-thermal: 34.4 °C`, `gpu-bottom-thermal: 35.1–35.8 °C`, `cpu0-thermal: 36.4–36.7 °C`, `cpu4-thermal: 36.1 °C`, `cpu7-thermal: 35.1 °C`, `pm8998-thermal: 36.0–36.4 °C`.
- Always check `thermal_zone_count=23` and `THERMAL_GOV_POWER_ALLOCATOR` / `CPU_THERMAL` / `DEVFREQ_THERMAL` after modifying PMIC, TSENS, or LMH configs. Do not raise trip points to chase short benchmarks.

### 3.7 Storage, Crypto & RNG

- **UFS 2.1 (`pocoConfig` only — always disabled in Lab):** Verify `CONFIG_SCSI_UFSHCD_QCOM=y` and `CONFIG_FS_ENCRYPTION=y` remain built-in for production boot.
- **Crypto acceleration:**
  - `CONFIG_CRYPTO_DEV_QCE` is marked `BROKEN` on `ARCH_QCOM` in upstream Linux `7.4` — keep `# CONFIG_CRYPTO_DEV_QCE is not set` in both Lab and `beryllium.config`.
  - Rely on ARMv8 Crypto Extensions (`crypto_ce=10`: AES/GHASH/SHA1/SHA256/SHA512 CE).
- **Hardware RNG (`qcom_rng 793000.rng`):** Bound in `run15.md`–`run17.md`, reports `TRNG support not detected` under TrustZone policy (`/dev/hwrng` returns `-1`), while `random: crng init done` completes via kernel entropy. Do not block early boot waiting on `/dev/hwrng`.

### 3.8 Toolchain: GCC Monolithic vs Clang + ThinLTO + CFI Modular

- **Poco F1 (`beryllium`):** Currently builds **monolithic GCC** (`aarch64-linux-gnu-`, `isModular = false`, `Image.gz`), avoiding initrd module-loading races on non-A/B SDM845 boot images.
- **Pixel 4a (`sunfish`):** Uses **Clang/LLD 22 + `CONFIG_CFI=y` + modular `.ko`** (`vmlinuz.efi`).
- **Host toolchain caveat:** If a host's `/usr/lib/llvm22/bin` lacks `llvm-readelf`/`llvm-nm`/`llvm-objcopy`, use `CROSS_COMPILE=aarch64-linux-gnu-` in Lab rather than partial `LLVM=1` flags.
- **When migrating Beryllium to Clang + ThinLTO + CFI:** Validate in Lab via `prod-check.sh` + `ram-trial.sh` first, verifying `CONFIG_CC_IS_CLANG=y`, `CONFIG_CFI=y`, image size `< 64 MiB`, camera RAW10 streaming, Venus V4L2 M2M, and zero `TAINT_WARN` before touching production Nix config.

---

## 4. Promotion Pipeline (`spectre-lab` → `spectre-nix` → `codes/kernel`)

1. **Prototype & measure in Lab (`codes/os/spectre-lab/devices/<codename>/`):**
   - Put standalone patch in `kernel/patches/NNNN-*.patch` (or config tweak in `kernel/lab_defconfig`).
   - Run `kernel/kernel.sh`, `init/initramfs.sh`, `init/image.sh`, and `tests/ram-trial.sh`.
   - Record evidence in `runs/run<id>.md` and update `runs/README.md`.
2. **Mirror to `spectre-nix` (`codes/os/spectre-nix/`):**
   - Copy verified patches to `devices/poco-f1/kernel-patches/` (applied idempotently by `postPatch` in `common/kernel-builder.nix` so future upstreaming never breaks builds).
   - Update `kernel/configs/beryllium.config` (keeping `CONFIG_USB_CONFIGFS_ACM=y` so production `Image.gz` remains Lab-testable).
   - Verify with `python3 codes/os/spectre-nix/tests/test_unified_os.py` (must stay 7/7 OK; note that `test_unified_os.py` forbids `patches =` and `kernel/patches` in `common/kernel-builder.nix`).
3. **Verify exact production `Image.gz` on real hardware (RAM-only):**
   - Run `bash codes/os/spectre-lab/devices/beryllium/kernel/prod-check.sh` (compiles `pocoConfig` identically to `kernel-builder.nix`, checks critical symbols + `OID_signed_data`, packs `prod-uboot-boot.img` with storage-disabled `beryllium.dtb`).
   - Boot via `bash codes/os/spectre-lab/devices/beryllium/tests/ram-trial.sh dist/os/spectre-lab/beryllium/prod-uboot-boot.img`.
4. **Promote into `codes/kernel/` (only when `codes/kernel` is clean):**
   - Apply patches with `git -C codes/kernel am codes/os/spectre-nix/devices/poco-f1/kernel-patches/*.patch`.
   - Run `python3 codes/os/spectre-nix/scripts/verify-kernel.py` to confirm zero proprietary blobs and intact `base-*` marker tag.
   - Update the pinned `rev` in `kernel/kernel.sh` after merging.

---

## 5. AI Agent Anti-Patterns & Red Flags

Stop and re-evaluate immediately if you catch yourself doing any of these:

- Running `fastboot flash` or disabling `check_dtb.py` storage checks in a Lab script.
- Treating a green offline compile or unit test as proof of hardware parity (e.g., `bc-shim.py` compiled cleanly while silently zeroing every ASN.1 OID!).
- Calling `fastboot getvar` right before `fastboot boot` on Xiaomi SDM845 ABL.
- Opening `/dev/ttyACM*` without checking `os.access(R_OK|W_OK)` / retrying `PermissionError` (udev race observed in `ram.aGM9wXvk`, fixed in [tests/capture.py](../devices/beryllium/tests/capture.py)).
- Using fixed `sleep()` instead of bounded readiness polling (e.g., `fw-probe.c` missed Venus/ALSA until switched to polling).
- Disabling `REGULATOR_QCOM_LABIBB`, `WDT`, `CFI`, `AppArmor`, or `Landlock` to silence a warning instead of fixing the root cause.
- Adding `patches =` or `kernel/patches` directly into `codes/os/spectre-nix/common/kernel-builder.nix` (breaks `test_unified_os.py`).
- Committing dirty unrelated files in `codes/kernel/` or mixing two optimizations in one benchmark run.
- Marking optimization work complete without checking `kernel_tainted`, `storage_isolated=yes count=0`, `RECOVERY_OK`, and documenting remaining limitations.
