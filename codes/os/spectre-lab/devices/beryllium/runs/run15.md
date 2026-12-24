# Active platform, display/DPMS/WLED, CPUFreq/LMH, RTC s2idle, IIO, input, and TEE verification (#15)

Date: 2026-12-21
Private capture: `dist/os/spectre-lab/beryllium/private/ram.5Btw3yK8/` (`uboot_handoff=1`, `kernel_tainted=0`, `storage_isolated=yes count=0`, `RECOVERY_OK` in `17 s`).

## Verified active subsystem results

| Subsystem | Observed result |
| --- | --- |
| Display / KMS / DPMS | `1080×2246@60Hz`, `kms_frame_a_cyan=rc:0`, `dpms_off_rc=0 dpms_off_active=0`, `kms_frame_b_amber=rc:0`, `dpms_on_rc=0 dpms_on_active=1` |
| WLED Backlight Ramp | `512:512 rc=0` → `2047:2047 rc=0` → `3500:3500 rc=0` → `2047:2047 rc=0` |
| Notification LED (`LEDS_QCOM_LPG`) | `white:status:511` registered alongside `white:flash:255` and `yellow:flash:255` |
| CPUFreq / LMH | `policy0`: `schedutil`, `300000`–`1766400 kHz` (18 OPPs); `policy4`: `schedutil`, `825600`–`2649600 kHz` (23 OPPs) |
| Thermal (`QCOM_TSENS` + PM8998) | 23 thermal zones reading live temps (~`34.8–36.7 °C` idle) |
| RTC + `s2idle` (`freeze`) | `rtc0` `since_epoch=249613911`, `wake_arm_rc=0`, `s2idle_rc=0`, `s2idle_elapsed_ms=1136`, `wake_delta_s=3` |
| Power / Battery | `pmi8998-charger` (`USB`, `Charging`, `5.0V`); `qcom-battery` (`3.79V`, `12%`) |
| IIO PMIC ADCs | `iio:device0` (`pmic@0:adc@3100`, `in_temp_die_temp_input=36012`); `iio:device1` (`pmi8998-rradc`, temp/resistance raw reads ok) |
| Crypto / ZRAM / Watchdog | `crypto_ce=10`, `crypto_zstd=1`, `zram_dev=1` with `[zstd]`, `/dev/watchdog0` present (`QCOM_WDT`); `qcom_rng 793000.rng` bound (reported `TRNG support not detected` in TrustZone config, so `/dev/hwrng` read returned `-1`) |
| Input & Haptics caps | `event0:spmi_haptics ff=1`, `event1:pm8941_pwrkey key=1`, `event2:pm8941_resin key=1`, `event3:nt36672a-ts key=1 abs=1 mt_max=1079x2245`, `event4:gpio-keys key=1` |
| QSEECOM TEE | `tee0` / `teepriv0`, `TEE_IOC_VERSION`: `impl:5 impl_caps:0x0 gen_caps:0x0` |
| Note observed | `qcom-lab-ibb-regulator` logged Over-Current IRQ during DPMS blank/unblank cycle; worth tracking when optimizing panel power-down sequencing |
