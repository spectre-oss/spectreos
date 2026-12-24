# Combined Beryllium Lab driver regression via U-Boot FIT (#5–#12)

Date: 2026-12-21
Device: Xiaomi Pocophone F1 (`beryllium`), SKU `M1805E10A` (`GLOBAL`), `hwversion=4.29.0`, `hwlevel=MP`, 6 GB RAM, 64 GB UFS (non-A/B), Tianma Novatek NT36672A panel.
USB topology: Connected through USB hub (`usb:1-7.2.1`).

## Verified combined image

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `uboot-boot.img` (U-Boot + FIT `7.4.0-rc4-beryllium-lab`) | 11,620,352 | `25b401ecd2afcb1e72a2d448e5ce7ba6b9ff6c2d6c2f3571253ee8c514853688` |
| FIT `Image.gz` (`0e88e0c95`, `7.4.0-rc4-beryllium-lab`) | 10,557,239 | `ef1d7bb31d6bf194f1105536b4251cada9636a13d154603e4efa53a7bb312d5e` |
| FIT `lab.cpio.gz` (static ARM64 `/init`) | 288,027 | `ff67f64c6b79a7252a2079f7e016957c556287f75edcf6044ff81d35bf4fb77d` |
| FIT `lab-uboot.dtb` (`uboot_handoff=1`) | 113,304 | `4c9b8b467da85252c3b6cd8827e3ce8e53d4570770dd89fa0c6aec3a16be5934` |

## Two matched physical RAM-only passes

| Trial | Private capture | Boot time | Captured bytes | 64 KiB payload SHA-256 | Recovery |
| --- | --- | ---: | ---: | --- | --- |
| Pass 1 | `dist/os/spectre-lab/beryllium/private/ram.78Qb2UKG/` | `0.369 s` | `182,243` | `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568` | `RECOVERY_OK` (12 s) |
| Pass 2 | `dist/os/spectre-lab/beryllium/private/ram.Z5Yyg7rp/` | `0.362 s` | `182,243` | `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568` | `RECOVERY_OK` (12 s) |

## Subsystem results (zero kernel oops, panics, or BUGs)

1. **U-Boot → Linux FIT & Storage Isolation (#2, #5):**
   - `cmdline=console=tty0 rdinit=/init panic=12 loglevel=5 uboot_handoff=1`
   - `storage_isolated=yes count=0` (UFS, UFS PHY, and SDHC excluded in Kconfig and disabled in DTB).
2. **Platform, LMH CPUFreq, Thermal & Power (#5):**
   - `soc0:SDM845` (`soc_id=321`)
   - `CONFIG_QCOM_LMH=y` resolved `qcom-cpufreq-hw`: `policy0` (`1766400 kHz`), `policy4` (`825600`–`2649600 kHz`), `cooling_device2:cpufreq-cpu0`, `cooling_device3:cpufreq-cpu4`, plus 22 thermal zones.
   - `pmi8998-charger`: `USB`, `Charging`, `5000000 uV`.
   - `qcom-battery` (`BATTERY_PMI8998_FG`): `Battery`, `3760000 uV` / `3759267 uV`, `12%` capacity.
3. **Display & Adreno 630 GPU (#3, #6):**
   - KMS DSI bound (`drm_dsi=0,36,1`, `1080x2246,60Hz,161331kHz`, `drm_active=1`), WLED backlight `2047/4095`, `kms_frame_a_cyan=rc:0`, `kms_frame_b_amber=rc:0`.
   - Adreno 630 3D firmware (`qcom/a630_sqe.fw`) returns `-2 ENOENT` as expected in storage-disabled Lab; hardware 3D remains Stage 4 (`#13`).
4. **Input & Haptics (#7):**
   - `input0:spmi_haptics` bound on `0-03/haptics@c000` (motor kept idle).
   - `input1:pm8941_pwrkey`, `input2:pm8941_resin`, `input3:nt36672a-ts`, `input4:gpio-keys`.
5. **Cameras & Flash (#8):**
   - `media0:Qualcomm Camera Subsystem` (`acb3000.camss`) bound with all 12 `msm_vfe*` video nodes, `msm_csiphy0`–`3`, `msm_csid0`–`2`, and `msm_vfe0`–`2` RDI/PIX subdevs.
   - `v4l-subdev20:imx363 16-0010` (`4 lanes`, `pixel_rate: 508800000`).
   - `v4l-subdev21:ak7375 16-000c` (Sunny AK7374 10-bit focus actuator).
   - `v4l-subdev19:ov7251 17-0060` (`OV7251 revision 7 (1F) detected at address 0x60`).
   - `leds=white:flash:255`, `leds=yellow:flash:255` (PMI8998 rear dual-LED flash).
6. **Multimedia (#9):**
   - `tas2559 5-004c` probed and registered codec; requested `tas2559_uCDSP.bin` (`-2 ENOENT` expected in firmware-free Lab). `adsp_pas` disabled in Lab DTB.
   - `venus_drv` (`qcom-venus`) registered; `video-codec@aa00000` disabled in Lab DTB without `venus.mbn`.
7. **Connectivity (#10):**
   - `ath10k_snoc` bound to `18800000.wifi`.
   - `bluetooth=hci0` bound over UART (`QCA Product ID: 0x0000000a`, `SOC Version: 0x40010214`, `ROM Version: 0x0201`, `Patch Version: 0x0001`); requested `qca/crbtfw21.tlv` (`-2 ENOENT` expected in firmware-free Lab).
   - `mss_pil` and `ipa` disabled in Lab DTB.
8. **Sensors & Fingerprint TEE (#11):**
   - `qcom_scm` detected `qseecom` version `0x1400000`; `tee0` and `teepriv0` registered (read-only registration check; no biometric access). `slpi_pas` disabled in Lab DTB.

## Remaining Stage 4 (Full SpectreOS `#13`) items

Hardware modes requiring device firmware (`a630_sqe.fw`/`a630_zap.mbn` 3D rendering, `venus.mbn` video encode/decode, `adsp.mbn` + `tas2559_uCDSP.bin` physical audio, `crbtfw21.tlv` + `ath10k` WLFW/board data for live BT/Wi-Fi, `slpi.mbn` sensors, `mba.mbn`/`modem.mbn` cellular/GNSS) are intentionally outside storage-disabled RAM Lab and move to Stage 4 (`#13`).
