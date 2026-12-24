# Xiaomi Pocophone F1 (`beryllium`) hardware and firmware inventory

Follows [DEVICE-BRINGUP.md](../../DEVICE-BRINGUP.md) and [HANDOFF.md](HANDOFF.md).
Temporary RAM images only, storage offline in Lab, preserve Android/SpectreOS partitions and all installed firmware. No reverse engineering.

## Device identity and scope

| Field | Value | Evidence |
|---|---|---|
| Model, codename, SKU and board revision | Xiaomi Pocophone F1, `beryllium`, `hw-revision:20001`, `board_version:4.29.0` | Live Fastboot `getvar all` (`dist/os/spectre-lab/beryllium/private/fastboot-getvar.txt`), `product:beryllium` |
| SoC, RAM and storage variants | Qualcomm SDM845, RAM to confirm via `/proc/meminfo` (6 GB or 8 GB), 64 GB UFS (`variant:SDM UFS`, `userdata:0xD607F7000`, 4096-byte logical/erase blocks, non-A/B) | Live Fastboot `getvar all`; `codes/os/spectre-nix/devices/poco-f1/device.nix` |
| OEM source, upstream commit and Lab revision | Pinned repo Linux `7.4.0-rc4` commit `0e88e0c95` (includes beryllium board/driver stack `017ffbe0b`..`1b6cbfa44` on top of `a867c0a1f40f635433ebfba772234fd41462c753`) | `codes/kernel` (`sdm845-xiaomi-beryllium-common.dtsi`, `sdm845-xiaomi-beryllium-tianma.dts`, `sdm845-xiaomi-beryllium-ebbg.dts`) |
| Lab config, DTB and image hashes | Recorded in `dist/os/spectre-lab/beryllium/SHA256SUMS` per build | [lab_defconfig](lab_defconfig), [lab.dts](lab.dts) |
| Permitted access, recovery procedure and known-good baseline | Supervised RAM-only `fastboot boot`, unlocked (`unlocked:yes`), non-A/B (`boot` partition `0x3FFC000`), independent 35 s watchdog calling `reboot("bootloader")` | Live Fastboot `getvar all`; manual recovery: Volume Down + Power |
| Tasktree project, root task and last review date | `beryllium`, root task `#1`, 2026-12-21 | `~/tasktree beryllium details` |

## Components

| ID | Subsystem and function | Part and revision | Bus or DT node | Driver and Kconfig | Dependencies | Board vs Lab status | Evidence | Task ID |
|---|---|---|---|---|---|---|---|---|
| HW-01 | Platform, CPU, clocks, RPMh, IOMMU, thermal, PMICs | SDM845 Kryo 385, PM8998, PMI8998 | `soc@0`, `gcc`, `rpmhcc`, `tsens`, `spmi_bus` | `SDM_GCC_845`, `QCOM_RPMH`, `QCOM_TSENS`, `QCOM_LMH`, `POWER_RESET_QCOM_PON`, `ARM_SMMU_QCOM` | Bootloader/PSCI/RPMh | Verified (`policy0`/`policy4`, 23 TSENS, RTC `s2idle`) | [run15.md](runs/run15.md), [run18.md](runs/run18.md) | #5, #15 |
| HW-02 | Storage & wired I/O (UFS, SDHC, USB3 DWC3) | Samsung/Hynix 64 GB UFS 2.1, microSD (`sdhc_2`), USB-C DWC3 (`usb@a600000`) | `ufs@1d84000`, `mmc@8804000`, `usb@a600000` | `USB_DWC3_QCOM`, `PHY_QCOM_QUSB2`, `USB_CONFIGFS_ACM` (UFS/SDHC disabled in Lab; `SCSI_UFS_QCOM=y` in `pocoConfig`) | `vdda-phy`, `vdda-pll`, `snps,usb2-gadget-lpm-disable` | Storage isolated in Lab; USB CDC-ACM verified | [run2.md](runs/run2.md), [run18.md](runs/run18.md) | #4, #18 |
| HW-03 | Display & backlight | Tianma Novatek NT36672A 1080×2246 LCD (EBBG FT8719 DTB also built), PMI8998 WLED + LAB/IBB | `mdss_dsi0/panel@0`, `pmi8998_wled`, `lab`, `ibb` | `DRM_MSM_DPU`, `DRM_PANEL_NOVATEK_NT36672A`, `DRM_PANEL_EBBG_FT8719`, `BACKLIGHT_QCOM_WLED`, `REGULATOR_QCOM_LABIBB` | Patch `0002` DSI PLL orphan fix, `7aee7bfbc` LABIBB OCP | Verified (`1080x2246@60Hz`, DPMS off/on, WLED `512..3500`) | [run14.md](runs/run14.md), [run15.md](runs/run15.md), [run18.md](runs/run18.md) | #3, #14, #15 |
| HW-04 | GPU | Adreno 630 | `gpu@5000000`, `gmu@506a000` | `DRM_MSM` | `FW-01` (`a630_sqe.fw`, `a630_gmu.bin`, `a630_zap.mbn`) | KMS verified; 3D FW absent on host (`pkgs.linux-firmware` in NixOS) | [run15.md](runs/run15.md), [run17.md](runs/run17.md) | #6, #17 |
| HW-05 | Input (touch, buttons, haptics) | Novatek NT36672A touch (`i2c14@0x01`), Volume Up (`gpio-keys`), Power/Vol-Down (`pm8941-pwrkey`), PMI8998 haptics | `i2c14/touchscreen@1`, `gpio-keys`, `pon@800` | `TOUCHSCREEN_NOVATEK_NVT_TS`, `KEYBOARD_GPIO`, `INPUT_PM8941_PWRKEY`, `INPUT_QCOM_SPMI_HAPTICS` | `vreg_l14a_1p8`, `lab`, `display_panel` | Verified (`nt36672a-ts 1079x2245`, `spmi_haptics ff=1`, keys) | [run15.md](runs/run15.md), [run18.md](runs/run18.md) | #7, #15 |
| HW-06 | Imaging (rear IMX363, AK7374/BU64748 VCM, OV7251 IR, flash) | Sony IMX363 main, Sunny AK7374 10-bit focus, OV7251 IR + LM3644 IR LED, PMI8998 dual-LED flash | `camss@acb3000`, `cci`, `pmi8998_flash` | `VIDEO_QCOM_CAMSS`, `VIDEO_IMX363`, `VIDEO_AK7375`, `VIDEO_OV7251`, `LEDS_QCOM_FLASH` | Patches `0003` (`camcc`/`gcc`) + `0004` (`imx363` lane) | Verified live RAW10 (IMX363 3/3, OV7251 3/3, AK7375 `511`) | [run16.md](runs/run16.md), [run18.md](runs/run18.md) | #8, #16, #18 |
| HW-07 | Multimedia (Venus video codec, Audio/ADSP/TAS2559) | Venus v2 AR50 HFI v4 (`video-codec@aa00000`), Q6ASM/ADSP (`adsp_pas`), TI TAS2559 speaker amp, WCD934x | `video-codec@aa00000`, `sound`, `adsp_pas` | `VIDEO_QCOM_VENUS`, `SDM_VIDEOCC_845`, `SDM_LPASSCC_845`, `SND_SOC_TAS2559`, `SND_SOC_WCD934X`, `SND_SOC_QDSP6_Q6VOICE_DAI`, `GPIO_WCD934X`, `SOUNDWIRE_QCOM` | Patches `0005` (`slim-ngd`) + `0006` (`tas2559`), `FW-02`/`FW-03` | Verified in `fw-trial` (Venus enc/dec + ALSA `card 0 [F1]` + `tas2559` FW) | [run17.md](runs/run17.md) | #9, #17 |
| HW-08 | Connectivity (WCN3990 Wi-Fi/BT, Modem/GNSS/IPA) | Qualcomm WCN3990 (`ath10k_snoc`, `hci_qca`), X20 LTE modem (`mss_pil`), IPA (`ipa@1e40000`) | `wifi@18800000`, `uart6/bluetooth`, `mss_pil`, `ipa` | `ATH10K_SNOC`, `BT_QCA`, `QCOM_Q6V5_MSS`, `QCOM_IPA` | `FW-04` (`crbtfw21.tlv`, `crnv21.bin`, `regulatory.db`), `bc-shim.py` OID fix | BT `hci0` + X.509 `sforshee`/`wens` verified; `mss_pil`/`ipa` disabled in Lab | [run17.md](runs/run17.md), [run18.md](runs/run18.md) | #10, #17 |
| HW-09 | Sensors & Fingerprint | SLPI sensor hub (`slpi_pas`), rear fingerprint sensor (FPC/Goodix via QSEECOM TEE) | `slpi_pas`, QSEECOM TEE | `QCOM_Q6V5_PAS`, `QCOM_QSEECOM`, `TEE_QSEECOM` | `FW-06` (`slpi.mbn`), `4db23de75`, `5413b303f` | `tee0`/`teepriv0` (`impl:5`) verified; `cdsp:running`; `slpi` disabled in Lab | [run15.md](runs/run15.md), [run17.md](runs/run17.md) | #11, #17 |

## Firmware dependencies

| ID | Consumer ID | Loader and requested file | Original location and version | Authentication evidence | Device availability | Lab visibility | Load and runtime result | Source and task |
|---|---|---|---|---|---|---|---|---|
| FW-01 | HW-04 | `msm` / `qcom/a630_sqe.fw`, `qcom/a630_gmu.bin`, `qcom/sdm845/Xiaomi/beryllium/a630_zap.mbn` | Stock MIUI / `spectre-nix/devices/poco-f1/firmware/beryllium.tar.gz` | ZAP authenticated by TrustZone | On device / repo archive | Absent in storage-disabled Lab | Untested in Lab | `sdm845-xiaomi-beryllium-common.dtsi`, #6 |
| FW-02 | HW-07 | `qcom-venus` / `qcom/sdm845/Xiaomi/beryllium/venus.mbn` | Stock MIUI / `beryllium.tar.gz` | PAS/TrustZone | On device / repo archive | Disabled in baseline Lab | Untested in Lab | `sdm845-xiaomi-beryllium-common.dtsi`, #9 |
| FW-03 | HW-07 | `qcom_q6v5_pas` / `qcom/sdm845/Xiaomi/beryllium/adsp.mbn`, `tas2559_uCDSP.bin` | Stock MIUI / `beryllium.tar.gz` | PAS/TrustZone | On device / repo archive | Disabled in baseline Lab | Untested in Lab | `sdm845-xiaomi-beryllium-common.dtsi`, #9 |
| FW-04 | HW-08 | `hci_qca` / `qca/crbtfw21.tlv`, `qca/crnv21.bin`; `ath10k_snoc` / `ath10k/WCN3990/hw1.0/*`, `regulatory.db` | Stock MIUI / `linux-firmware` / `beryllium.tar.gz` | Signed regulatory.db; WCN3990 ROM | On device / repo archive | Absent in baseline Lab | Untested in Lab | `device.nix`, #10 |
| FW-05 | HW-08 | `qcom_q6v5_mss` / `mba.mbn`, `modem.mbn`; `ipa` / `ipa_fws.mbn` | Stock MIUI / `beryllium.tar.gz` | MBA / PAS | On device / repo archive | Disabled in baseline Lab | Untested in Lab | `sdm845-xiaomi-beryllium-common.dtsi`, #10 |
| FW-06 | HW-09 | `qcom_q6v5_pas` / `qcom/sdm845/Xiaomi/beryllium/slpi.mbn`, `cdsp.mbn` | Stock MIUI / `beryllium.tar.gz` | PAS/TrustZone | On device / repo archive | Disabled in baseline Lab | Untested in Lab | `sdm845-xiaomi-beryllium-common.dtsi`, #11 |

## Ordered milestones

| Milestone | Task and prerequisites | Tested build and evidence | Status |
|---|---|---|---|
| Direct RAM boot + U-Boot → test kernel → Lab initramfs → recovery | #2 (baseline + U-Boot handoff) | [run2.md](runs/run2.md), [run12.md](runs/run12.md) | Done |
| Visible display and restoration | #3 (depends on #2) | [run2.md](runs/run2.md) (`1080x2246@60Hz`, cyan/amber, WLED `2047/4095`) | Done |
| USB log and payload export to host | #4 (depends on #3) | [run2.md](runs/run2.md) (64 KiB SHA-256 + `klogctl`) | Done |
| Remaining hardware functions | #5–#11 (depend on #4) | [run12.md](runs/run12.md) (all drivers bound in RAM; firmware-gated runtime deferred to #13) | Done (Lab scope) |
| Combined Lab kernel and all required modules | #12 (depends on #5–#11) | [run12.md](runs/run12.md) (2× U-Boot FIT passes, `RECOVERY_OK`) | Done |
| Boot warnings/taints, active hardware, RAW10 camera, fw-trial, prod `Image.gz` RAM boot | #14–#18 | [run14.md](runs/run14.md)–[run18.md](runs/run18.md) (`kernel_tainted=0` on prod & Lab, IMX363/OV7251/AK7375, Venus enc/dec, ALSA, BT, X.509) | Done |
| AI Guide for SpectreOS Kernel Optimization | #19 | [docs/ai-kernel-optimization-guide.md](../../docs/ai-kernel-optimization-guide.md) | Done |
| Full SpectreOS boot and regression tests | #13 (depends on #12) | Production `Image.gz` RAM-verified; flashing/Stage-4 userspace boot operator-controlled | Pending (Stage 4) |
