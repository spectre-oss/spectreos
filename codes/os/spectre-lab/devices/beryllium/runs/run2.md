# Beryllium baseline RAM boot, U-Boot handoff, display, and USB export (#2, #3, #4)

Date: 2026-12-21
Device: Xiaomi Pocophone F1 (`beryllium`), SKU `M1805E10A` (`GLOBAL`), `hwversion=4.29.0`, `hwlevel=MP`, 6 GB RAM (`5,697,080 kB`), 64 GB UFS (non-A/B), Tianma Novatek NT36672A panel (`dsi_tianma_fhd_nt36672a_video_display`).
USB topology: Connected through USB hub (`usb:1-7.2.1`) to avoid Xiaomi SDM845 ABL USB 3.2 xHCI bulk-transfer stalls.

## Verified images

| Image | Bytes | SHA-256 | Private capture |
| --- | ---: | --- | --- |
| Direct Linux `boot.img` (`7.4.0-rc4-beryllium-lab`) | 8,650,752 | `5a84cf07d96138bf31dfecfe0108857be1e9376ee054589c3a07abbc6574346c` | `dist/os/spectre-lab/beryllium/private/ram.8i56byzC/` |
| U-Boot → Linux FIT `uboot-boot.img` | 9,302,016 | `51e91c1c99cac17e1dddc902a5a230e38a3bd52a841753ffc84ec69a5d80b689` | `dist/os/spectre-lab/beryllium/private/ram.jaZQsQC3/` |

## Observed hardware results

1. **Direct RAM boot (#2):** `fastboot boot boot.img` completed in `0.295 s`. Linux `7.4.0-rc4-beryllium-lab aarch64` booted with `storage_isolated=yes count=0` and returned automatically to Fastboot (`RECOVERY_OK`) in `13 s` total.
2. **U-Boot → Linux FIT handoff (#2):** `fastboot boot uboot-boot.img` completed in `0.317 s`. U-Boot verified the SHA-256 FIT and booted Linux with `/chosen/bootargs` carrying `uboot_handoff=1` (`cmdline=console=tty0 rdinit=/init panic=12 loglevel=5 uboot_handoff=1`). Returned automatically to Fastboot (`RECOVERY_OK`) in `13 s` total.
3. **Display & backlight (#3):** KMS bound `/dev/dri/card0` DSI connector (`drm_dsi=0,36,1`, `drm_encoder=35`, `drm_crtc=85`, `1080x2246,60Hz,161331kHz`, `drm_active=1`). WLED backlight read back `2047/4095`. Both distinguishable KMS dumb-buffer frames succeeded (`kms_frame_a_cyan=rc:0`, `kms_frame_b_amber=rc:0`).
4. **USB CDC-ACM export (#4):** Gadget `BERYLLIUM-LAB-01` bound to `a600000.usb` (`acm_setup_rc=0`), enumerated `/dev/ttyACM0`, and transferred `175,229` bytes (direct) and `174,089` bytes (U-Boot) with bit-exact 64 KiB payload SHA-256 `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568` and complete framed `klogctl` output.
5. **Initial peripheral bindings observed:**
   - Inputs: `input0:pm8941_pwrkey`, `input1:pm8941_resin`, `input2:nt36672a-ts`, `input3:gpio-keys`.
   - I2C: `14-0001:nt36672a-ts`, `5-004c:tas2559`, `10-0063:beryllium-ir-diagno`.
   - Thermal: 22 thermal zones (`cpu0`–`cpu7`, `cluster0`/`1`, `gpu-top`/`bottom`, `pm8998`, `wlan`, `modem`, `camera`, `video`, `mem`, `aoss0`/`1`) and 3 cooling devices (`cx`, `ebi`, `devfreq-5000000.gpu`).

## Findings carried into driver tasks

* `qcom-cpufreq-hw 17d43000.cpufreq: CPUFreq HW driver failed to register` → requires `CONFIG_QCOM_LMH=y` (addressed in `#5`).
* `msm_dpu ae01000.display-controller: Direct firmware load for qcom/a630_sqe.fw failed with error -2` → expected in storage-disabled Lab without GPU firmware (`#6`).
* `qcom,slim-ngd qcom,slim-ngd.1: Failed to create device link (0x180)` → SLIMbus supplier ordering (`#9`).
