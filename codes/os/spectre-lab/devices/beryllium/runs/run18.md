# Beryllium Lab Run 18 — `spectre-nix` Integration & Production `Image.gz` RAM Boot (#18)

## Scope

Mirrored all 6 verified Beryllium kernel patches and required config updates into `codes/os/spectre-nix/`, verified `spectre-nix` unit tests, compiled the **exact production `pocoConfig` `Image.gz` + Tianma/EBBG DTBs**, and RAM-booted that unmodified production `Image.gz` paired with the **storage-disabled Lab `beryllium.dtb`** and `lab.cpio.gz` on the live Poco F1 (`c2aa50ba`, `usb:1-7.2.1`).

`codes/kernel/` was **not** modified. No phone partitions were flashed or mounted.

## `codes/os/spectre-nix/` Changes

- **Copied 6 standalone patches** from [kernel/patches/](../kernel/patches/) into [codes/os/spectre-nix/devices/poco-f1/kernel-patches/](../../../../spectre-nix/devices/poco-f1/kernel-patches/):
  1. `0001-clk-remove-debug-writeable-clk-debugfs-macro.patch`
  2. `0002-clk-do-not-enable-parent-when-reparenting-unprepared-orphan.patch`
  3. `0003-arm64-dts-qcom-sdm845-order-camcc-after-gcc-camera-ahb.patch`
  4. `0004-arm64-dts-qcom-beryllium-fix-imx363-clock-lane-and-includes.patch`
  5. `0005-slimbus-qcom-ngd-ctrl-defer-registration-to-late-initcall-sync.patch`
  6. `0006-asoc-tas2559-mark-internal-functions-static.patch`
- **Wired idempotent `postPatch`** into `buildPocoF1` in [codes/os/spectre-nix/common/kernel-builder.nix](../../../../spectre-nix/common/kernel-builder.nix) (checks `patch -p1 --dry-run -R` first so future promotion into `codes/kernel` will not break builds; does not use `patches =` or `kernel/patches` strings forbidden by `test_unified_os.py`).
- **Updated [codes/os/spectre-nix/kernel/configs/beryllium.config](../../../../spectre-nix/kernel/configs/beryllium.config):**
  - Added `CONFIG_USB_CONFIGFS_ACM=y` (allows unmodified production `Image.gz` to export `/dev/ttyACM0` for RAM-only Lab testing and optional USB serial console).
  - Added `# CONFIG_CRYPTO_DEV_QCE is not set` (upstream Linux 7.4 marks `CRYPTO_DEV_QCE` `BROKEN`; ARMv8 CE accelerates AES/SHA/GHASH).
- **Unit tests:** `python3 codes/os/spectre-nix/tests/test_unified_os.py` → **7/7 OK** (`nix-instantiate` unavailable on this host without `/nix/store` write access).

## Production Build Artifacts (`kernel/prod-check.sh`)

Script: [kernel/prod-check.sh](../kernel/prod-check.sh) — assembles `pocoConfig` identically to `kernel-builder.nix`, runs `olddefconfig`, verifies 25 critical `=y` symbols (including `SCSI_UFS_QCOM=y` and `USB_CONFIGFS_ACM=y`, `CRYPTO_DEV_QCE` disabled) and `OID_signed_data` DER bytes (`42, 134, 72, 134, 247, 13, 1, 7, 2`), and packs `prod-uboot-boot.img` with storage-disabled `beryllium.dtb` (`check_dtb.py` PASS).

| Artifact (`dist/os/spectre-lab/beryllium/...`) | Size (bytes) | SHA-256 |
| --- | ---: | --- |
| `prod-kernel/arch/arm64/boot/Image.gz` | `16,483,100` (`15.72 MiB`) | `b6145d99c366ad88e86302384f08ad0c97419e71b49c136b9ccf9f194793703b` |
| `prod-kernel/arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-tianma.dtb` | `113,158` | `5044b931e28021f6736f690300dad93b716a96cb457c99099af3183f42f28009` |
| `prod-kernel/arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-ebbg.dtb` | `113,126` | `0cdabe018ca54a64117faca6cea340e95a3a65d96e91eef3361d4cccd179590d` |
| `prod-uboot-boot.img` | `17,866,752` (`17.04 MiB`) | `a081535c38033e18db64d1d0a3aeaae539c47a8c51508182ab10e114f863e069` |

*(For reference, the trimmed Lab `Image.gz` is `10,817,798` bytes / `10.32 MiB`; `prod-uboot-boot.img` remains far under the 64 MiB `boot` partition ceiling.)*

## Live Hardware RAM Boot

1. **Diagnostic run (`ram.aGM9wXvk`):** `prod-uboot-boot.img` booted immediately and enumerated `/dev/ttyACM0`, then hit a transient udev race (`PermissionError: [Errno 13]` opening `/dev/ttyACM0` milliseconds before udev assigned `root:plugdev`). The independent **35-second PID 1 watchdog** automatically returned `c2aa50ba` to Fastboot (`RECOVERY_OK serial=c2aa50ba`). Fixed in [tests/capture.py](../tests/capture.py) by checking `os.access(R_OK|W_OK)` and retrying `PermissionError` up to 5 s.
2. **Pass run (`ram.FAuUsMZa`):** **19 s**, `CAPTURE_OK bytes=182208`, payload SHA-256 `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568`, `RECOVERY_OK serial=c2aa50ba`.

| Check | Result |
| --- | --- |
| Kernel & taint | `uname=Linux 7.4.0-rc4 aarch64`, **`kernel_tainted=0`**, zero `WARNING`/`BUG`/`Oops` |
| Storage isolation | `storage_isolated=yes count=0` |
| Display / WLED / DPMS | `1080x2246@60Hz` (`161331 kHz`), cyan/amber `rc:0`, WLED `512→2047→3500→2047 rc=0`, DPMS `off=0`/`on=1` |
| CPUFreq / LMH | `policy0`: `300000`–`1766400 kHz` (18 OPPs); `policy4`: `825600`–`2649600 kHz` (23 OPPs); `23` thermal zones (`34.8–36.7 °C`) |
| Memory / ZRAM / Crypto / TEE | `MemTotal: 5669320 kB`, `zram_dev=1 zram_alg=[zstd]`, `crypto_ce=10 crypto_qce=0 crypto_zstd=1`, `tee0`/`teepriv0` (`impl:5`) |
| RTC + `s2idle` | `wake_arm_rc=0`, `s2idle_rc=0`, `s2idle_elapsed_ms=1222`, `wake_delta_s=3` |
| Rear IMX363 camera | **3/3 distinct non-zero RAW10 frames** (`1920x1080`, `2,592,000` B each, `mean=16–18`) |
| Focus AK7374/7375 | `0..1023`, `mid:511 set_rc:0 get_rc:0 readback:511` |
| Front OV7251 IR camera | **3/3 distinct non-zero RAW10 frames** (`640x480`, `384,000` B each, `mean=15–19`) |
| X.509 / `cfg80211` | `Loaded X.509 cert 'sforshee: 00b28ddf47aef9cea7'` & `'wens: 61c038651aabdcf94bd0ac7ff06c7248db18c600'` (`regulatory.db` `-2` expected in firmware-free Lab) |
| Input / Power / LEDs | `spmi_haptics ff=1`, `pm8941_pwrkey`/`resin`, `nt36672a-ts 1079x2245`, `gpio-keys`, `pmi8998-charger` (`5.0V`), `qcom-battery` (`3.72V`, `11%`), `white:flash`/`yellow:flash`/`white:status` |

## Optimization Notes Observed

- **Default CPUFreq governor:** Production `pocoConfig` boots with `scaling_governor=performance` (from `base-aarch64.config`), whereas Lab boots with `schedutil`. Worth evaluating switching `beryllium.config` to `CONFIG_CPU_FREQ_DEFAULT_GOV_SCHEDUTIL=y` via A/B/A testing (documented in [ai-kernel-optimization-guide.md](../../../docs/ai-kernel-optimization-guide.md)).
- **`qcom-lab-ibb-regulator`:** Logged `Over-Current interrupt fired!` during DPMS transitions (`t=3.323s`, `t=6.042s`), with no WARN/taint in this run.
- **`qcom_rng`:** Bound but TrustZone reports TRNG unavailable (`/dev/hwrng` read returns `-1`), consistent with `run15.md`–`run17.md`.
- **Stage-4 note:** Flashing and full Stage-4 userspace boot remain operator-controlled outside the RAM-only Lab scope.
