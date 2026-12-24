# OnePlus 6T (fajita) hardware inventory

Reviewed 2026-12-13 for Tasktree **fajita #1 → #38**. This is a source inventory and a reconciliation of existing experiments. A test result applies only to its recorded path. A blank specification or absent driver is an open question about support.

- [Board and kernel tables](BOARD.md) list all 283 compatible or firmware-bearing DT nodes and the selected Kconfig symbols from both Linux builds.
- [Codec tables](CODECS.md) give the individual limits, profiles, formats, directions, routes and recording presets. See the engine mapping below before interpreting them.
- [Handoff](HANDOFF.md) governs testing. Temporary RAM images only, storage offline, preserve Android and all installed firmware. No reverse engineering. For recovery use the timed Fastboot return and confirm the same handset and slot. If absent, stop and use supervised manual recovery as in [the baseline](runs/run6.md).

## Evidence and identity

| Key | Evidence and limits |
|---|---|
| OEM | [OnePlus 6T specifications](https://www.oneplus.com/ae/6t/specs) describe the product family. Owner confirmed 6T. Fastboot SDM845 alone cannot distinguish it from a 6. Slot B observed. Exact regional SKU, SIM provisioning, production board revision and panel lot unknown (#46). No matching production Android kernel config established. |
| SOC | [Qualcomm SDM845](https://www.qualcomm.com/processors/application-processors/products/sdm845) describes silicon capabilities. X20 supersedes the X24 claim in historical notes. |
| REF | Ignored `context/linux-on-phone/op6t/CATALOG.md` (#39). All 48 reference checksums verified. See `reference/op6t/docs/` (01, 02, 04–06), README and `phone-info/` for deviceinfo, modules-initfs, kernel arguments, rules, bootrr expectations and package manifests. Bootrr checks across boards are expectations only. Archive indexes locate deferred files without importing the archives. |
| MEM | OEM lists LPDDR4X 6/8 GB and dual-lane UFS 2.1 128/256 GB. Historical 8 GB Samsung and 128 GB KLUDG4U1EA-B0C1, 4096-byte sectors remain leads. Private Lab snapshot 032 reports 7688756/8331904 KiB usable/total, consistent with the 8 GiB class. Neither RAM supplier nor UFS capacity confirmed. |
| DT | [Kernel build](kernel.sh) pins `a867c0a1f40f635433ebfba772234fd41462c753`, Linux 7.4.0-rc4-fajita-lab. Under `arch/arm64/boot/dts/qcom` follow `sdm845-oneplus-fajita.dts` through OnePlus common, SDM845 and PMIC includes. Board ID cells 8, 0, 18801, 41 describe the target. [Lab overrides](lab.dts) and [config seed](lab_defconfig) define the experiment. |
| CFG | REF `reference/0.1.12/fajita/*-kernel/kernel/build.config` (Lumire Linux 7.1-rc1, SHA-256 `aab07584ee6e12e9814d8b9ada5c4fa267b85feebee3f63b9c312f10cef4dd79`). Both Linux profiles use built-ins without loadable modules. Older 6.16.7 notes describe another build. |
| AND | [Fajita device](https://github.com/LineageOS/android_device_oneplus_fajita/tree/63e45b838bb6707012f0eb8e39876c72552e3da2) and [SDM845 common](https://github.com/LineageOS/android_device_oneplus_sdm845-common/tree/ed71e26a59ddca84832c6b0a9c2e2079198fcd2a) provide build declarations and candidate parts. These public snapshots cannot identify the installed OS or firmware. |

Baseline SHA-256 from `dist/os/spectre-lab/fajita`. Each experimental variant has its own report.

| File | SHA-256 |
|---|---|
| kernel/.config | 2d633cc39c368717e7eeee286a99fcd45e3a8dbf33abf7387cfb96a1e968fb07 |
| fajita.dtb (Lab) | cd82120cec1747a2f2ba5749e126fe52e7165b3ae357d53dc3cfd1942b614844 |
| boot.img | ce0ee990f187c714aa6dd27b1129dc7c16ab62fa4eb2d85b8cd31caa209ebd2f |

## Component map

IDs group companion parts. Use the DT compatible or unit address in [BOARD.md](BOARD.md) for exact paths and effective state. Driver names and CONFIG suffixes identify candidates. Unless a report is linked, operation remains untested. FW identifiers refer to the dependency table.

| ID | Hardware and connection | Driver or prerequisite | Evidence and next check |
|---|---|---|---|
| B | Qualcomm boot chain, Fastboot, A/B, PSCI | arm64, device tree, initramfs, FW-P | [Direct kernel and recovery](runs/run6.md) passed. [Temporary early U-Boot handoff](runs/run61.md) passed twice in #78. Regional SKU remains unknown. |
| P | Kryo 385, four efficiency and four performance cores up to 2.8 GHz, LPDDR4X | CPUFreq, OPP, RPMh, interconnect, FW-P | SOC, MEM, eight CPUs online. #49 check frequency, idle and cluster transitions. |
| I | GICv3, timers, SMMU-500 and GPU SMMU, GCC, TLMM, GENI QUP, DMA, reset, clocks and rails | ARM_SMMU, SDM_GCC_845, PINCTRL_SDM845, INTERCONNECT_QCOM_SDM845 | DT. #49 map clients to domains, dependencies and probe errors including crypto, RNG and watchdog. |
| S | UFS host 1d84000, QMP PHY 1d87000, SDHC2 | SCSI, SCSI_UFS_QCOM, PHY_QCOM_QMP_UFS | MEM, DT. Storage isolated. No supported removable slot or eMMC target established. [#50 isolation passed](runs/run50.md). Current SKU unconfirmed. |
| D | DPU, DSI0 (four RGB888 lanes per Samsung panel driver), Samsung S6E3FC2X01 AMS641RW 6.41-inch AMOLED, integrated brightness, no separate bridge identified, DSI1 and DP disabled | DRM_MSM, SDM_DISPCC_845, DRM_PANEL_SAMSUNG_S6E3FC2X01 | [1080×2340 at 60 Hz](runs/run13.md), [blank and restore](runs/run15.md). [#47](runs/run47.md) confirmed visible output, brightness, blanking and restore after early U-Boot. |
| U | USB-C USB 2.0, DWC3 a600000, QUSB2 PHY, PMIC role switch | USB_DWC3, PHY_QCOM_QUSB2, TYPEC_QCOM_PMIC, configfs ACM | [Intermittent connection](runs/run12.md), [full-speed captures](runs/run14.md), [reconnect](runs/run16.md). [#48 full-speed export passed](runs/run48.md). #12 remains open for L2 and high speed. Host, OTG and charging negotiation unverified. |
| G | Adreno 630, GMU, GPUCC, GPU SMMU | DRM_MSM, SDM_GPUCC_845, FW-G/Z | [SQE missing](runs/run8.md). [CPU PRIME](runs/run20.md) and [host/CPU HFI](runs/run24.md) do not demonstrate 3D. #51 check binding and render evidence. |
| T | Synaptics S3706B RMI4 I²C12 0x20, PON, GPIO volume keys, alert slider and Hall | RMI4_I2C, gpio-keys, PMIC PON, FW-T | [22 contacts and keys](runs/run14.md). #14 verify silent transition and Hall switch separately. |
| F | Optical in-display fingerprint, Goodix 9508 or Silead GSL7000 candidates | AND goodix.fod.sdm845.so, panel illumination, trusted services unknown | [#58 platform drivers](runs/run58.md). Fitted part and trusted service unconfirmed. |
| H | SLPI sensor hub, accelerometer and gyro (BMI160 or LSM6DS3C leads), compass (AK991x), proximity and RGB ambient light (STK36xx) | QCOM_Q6V5_PAS, FastRPC, FW-S | AND sensor JSON and REF registry alternatives. #57 resolve fitted parts, orientation, each channel and wake behavior. No barometer confirmed. |
| H2 | Vibration motor and PMI8998 LRA haptics | REF qcom_spmi_haptics, power and actuator tuning | [#98 driver linked](runs/run100.md). No motor activation. Resolve board limits and brake encoding. |
| C1 | Main rear Sony IMX519 16 MP, PDAF, OIS/EIS, CCI0 0x1a | CSI-2, sensor driver, regulators, FW-C | [ID 0519 verified](runs/run109.md). #111 C-PHY receiver support outstanding. Focus and stabilization untested. |
| C2 | Secondary rear IMX376K 20 MP, PDAF, CCI1 0x10 | CSI-2 and camera clocks | [ID 0376 verified](runs/run108.md), K suffix from board reference. [Four 648-pixel bars in binned RAW10](runs/run112.md). Eight bars unresolved. Pairing untested. |
| C3 | Front IMX371 16 MP, EIS, CCI0 0x10 | CSI-2 and camera clocks | [ID 0371 verified](runs/run107.md). [Internal colour bars verified at 4656 x 3456](runs/run112.md). Scene orientation untested. |
| C4 | LC898217XC at 0x72/0x74 and SA3103 at 0x0d are leads. PMI8998 white/yellow flash d300 | CCI0/1, SPMI flash LED | DT comments do not assign verified lens functions. #52 resolve each actuator, flash channel and calibration. |
| C5 | Spectra 280 ISP, CSIPHY, CSID, VFE, image processing and CDSP | VIDEO_QCOM_CAMSS, SDM_CAMCC_845, FW-C/D | [D-PHY graph verified](runs/run110.md) in the optional media profile. [RAW10 via CSID0 and VFE0 RDI0](runs/run112.md). ISP processing untested. |
| V | Venus AR50 aa00000, HFI 4xx | VIDEO_QCOM_VENUS, SDM_VIDEOCC_845, FW-V | DT disabled and MEDIA_SUPPORT off. #53 enumerate actual V4L2 sessions by direction. |
| A | Hexagon 685 DSP family, ADSP, LPASS, APR, ASM, ADM, AFE, SLIMbus NGD, SoundWire | QCOM_Q6V5_PAS, SND_SOC_SDM845, FW-A | ADSP disabled. [Audio profile](runs/run114.md) registered three drivers and passed six virtual PCM modes. [NGD ordering fixed](runs/run115.md). Physical card deferred at MultiMedia1. |
| A1 | WCD9340 codec, earpiece, mic biases and AMIC1–5 logical routes, headphone paths | SLIMbus codec 1,0, WCD934x, FW-A | DT. No onboard 3.5 mm jack inferred from routes. #54 establish physical mic count, ADC/DAC and USB audio. |
| A2 | Loudspeaker, TFA9894 I²C4 0x34 | Amplifier driver, FW-T | DT removes unsupported speaker DAI. #54 identify safe routing and calibration prerequisites. |
| W | WCN3990 Wi-Fi SNOC 18800000, dual-band 2×2 802.11a/b/g/n/ac | ATH10K_SNOC, QMI, FW-W/M | OEM, DT. WLAN off. #55 resolve board data and association prerequisites. |
| R | WCN3990 Bluetooth 5 UART6 | BT_HCIUART_QCA, BT_QCA, FW-B | OEM, DT. BT off. #55 check controller revision and negotiated profiles. |
| M | X20 LTE, MSS 4080000, IPA 1e40000, SIM interfaces, cellular voice and data | QCOM_Q6V5_MSS, QCOM_IPA, QRTR, FW-M/I/A | OEM dual nano-SIM model, SOC. Both engines disabled. #56 resolve regional bands, SIM count and service dependencies. |
| L | GPS, GLONASS, BeiDou, Galileo | Modem location services candidate, FW-M | OEM. #56 identify GNSS transport and supported constellations. |
| N | NXP PN553 I²C3 0x28, secure element unknown | NFC_NXP_NCI_I2C, FW-N | [#96 cold registration passed](runs/run58.md). RF operation untested. |
| E | PM8998, PMI8998 and PM8005 SPMI, RPMh regulators, ADC, RRADC, 3700 mAh design, SMB2 charger and TI bq27411 I²C10 0x55 | MFD_SPMI_PMIC, BATTERY_BQ27XXX_I2C, CHARGER_QCOM_SMB2 off | DT compatible takes precedence over bq27441 node label. #49 check gauge and charger interfaces independently. |
| E2 | TSENS c263000/c265000, thermal zones, CPU cooling, PMIC RTC, alarm and wake sources | Thermal framework, RTC, suspend, FW-P | [Power reports](runs/run15.md). #49 repeat idle and wake, map cooling and thermal sensors. |

## Firmware dependencies

For every row, installed partition, version, availability on this individual phone and compatibility are **unknown**. No partition was inspected. The mountless RAM baseline supplies no vendor payloads. Only FW-G SQE has an observed missing-file result. Other loads and authentication outcomes are untested. PAS denotes a Qualcomm secure peripheral authentication call in kernel source. An ID identifies the caller's target, with no implication about which signing keys this handset accepts.

DT prefix **Q** = `qcom/sdm845/OnePlus/enchilada/` under the Linux firmware search path, including the shared OnePlus 6 name on Fajita. REF `phone-info/firmware-oneplus-sdm845/firmware.files` instead places the nine MBN basenames under `/lib/firmware/qcom/sdm845/oneplus6/`. It also names seven service descriptors there. These layouts and Android split files are distinct packaging evidence. Never assume they are interchangeable.

| FW | Consumer and task | Requested name, loader and authentication | Other evidence and unresolved dependency |
|---|---|---|---|
| P | B/P/I/E #46/#49 | Boot ROM, bootloader, secure monitor, PSCI, RPMh/AOP and platform services precede Linux. No replacement image requested here. | Direct Linux boot establishes service availability only for tested operations. Installed revisions, trust chain and controller-internal firmware unknown. |
| G | G #51 | MSM Adreno SQE `qcom/a630_sqe.fw` and GMU `qcom/a630_gmu.bin`. No direct PAS call established for these two requests. | AND vendor/firmware basenames. SQE ENOENT, MSM 3D queries ENXIO. GMU and ZAP results unknown. |
| Z | G #51 | Q + `a630_zap.mbn`, MSM secure shader MDT and PAS 13 | AND vendor/firmware/a630_zap with .mdt, .b00–02 and .elf. [Authorization record](runs/run28.md). No rejection observed. |
| V | V #53 | Q + `venus.mbn`, Venus MDT secure path PAS 9 | Requires video clocks, power, reserved memory, IOMMU and HFI startup. Disabled before load. |
| A | A/A1/A2/M #54/#56 | Q + `adsp.mbn`, Q6V5 PAS 1 | adspr.jsn and adspua.jsn, GLINK/APR, service topology, calibration and optional DSP libraries. Voice also depends on modem services. |
| D | C5 #52 | Q + `cdsp.mbn`, Q6V5 PAS 18 | cdspr.jsn and FastRPC. No requirement established for plain CSI capture. |
| S | H #57 | Q + `slpi.mbn`, Q6V5 PAS 12 | slpir.jsn, slpius.jsn, FastRPC, registry and calibration. REF sensor.files includes many alternatives. |
| M | M/L/W #56/#55 | Q + `mba.mbn` then `modem.mbn`, qcom_q6v5_mss self-authentication and MBA image validation | modemr.jsn, modemuw.jsn, QRTR/QMI and radio configuration. GNSS payload split unknown. |
| I | M #56 | Q + `ipa_fws.mbn`, GSI loader self, IPA MDT and PAS 15 | AND vendor/firmware/ipa_fws .mdt, .b00–04, .elf. Data path also depends on modem readiness. |
| W | W #55 | ath10k SNOC, QMI, `ath10k/WCN3990/hw1.0/board-2.bin` candidate, DT calibration variant oneplus_sdm845 | REF wlanmdsp.mbn is a package lead. Resolve modem-side provisioning and board match. Independent signature path unverified. |
| B | R #55 | btqca ROM-dependent `qca/crbtfw%02x.tlv` and DT NVM `qca/OnePlus/enchilada/crnv21.bin` | REF /lib/firmware/postmarketos/qca/crbtfw21.tlv and /lib/firmware/qca/oneplus6/crnv21.bin. ROM 0x0201 and suffix 21 confirmed in [Lab](runs/run119.md). Patch absent, NVM untested. |
| C | C1–C5 #52 | AND vendor/firmware/CAMERA_ICP.elf | Vendor image-processing lead. No equivalent mandatory CAMSS request established. Sensor OTP, tuning, OIS and authentication unknown. |
| T | T/A2 #14/#54 | AND vendor/etc/firmware/tp/fw_synaptics_18801.img and vendor/etc/firmware/tfa98xx.cnt | REF /lib/firmware/postmarketos/tfa98xx.cnt. Touch worked without providing an update. Amplifier container loader, calibration and checks unverified. |
| N | N/F/H2/S #58/#57/#50 | No specific host-loaded image confirmed for PN553, fingerprint, actuator or UFS in this profile. | Goodix HAL is software evidence only. Controller-resident code, secure services, file names and authentication remain unknown. |

Kernel evidence under `drivers/` includes `remoteproc/qcom_q6v5_{pas,mss}.c`, `gpu/drm/msm/adreno/`, `media/platform/qcom/venus/firmware.c`, `net/ipa/ipa_main.c`, `net/wireless/ath/ath10k/` and `bluetooth/btqca.c`. See [board firmware properties](BOARD.md). REF `sensor.files` also lists ADSP/CDSP support files under `/usr/share/qcom/sdm845/OnePlus/oneplus6/dsp/`. A service descriptor, board file, calibration file or codec library is not itself evidence of a separate authenticated boot.

## Codec capabilities and dependencies

**No hardware media encode or decode has passed in Lab.** [CODECS.md](CODECS.md) is the mode-level part of this inventory. Each entry inherits the engine, task, dependency and evidence class below. Unspecified profiles, levels, bit depths, pixel layouts, rates, channel counts and performance are unknown. Container support cannot establish a codec or acceleration.

### Video and still images

Linux `drivers/media/platform/qcom/venus/core.c` selects SDM845 v2, AR50 and HFI 4xx. `hfi_platform_v4.c` supplies the non-lite capability array. `venc.c` and `vdec.c` restrict V4L2 memory-to-memory formats further. All eight V modes below require FW-V and enumeration in #63 under #53. Decode tests #64–#68 and encode tests #69–#71 follow table order. #72 covers still images. Dimensions and macroblocks per frame/second, bitrate and FPS must all hold at once. The HFI maxima cannot be combined into a single guaranteed mode.

| Direction | Codec | Static profile and level summary | Raw data and restrictions |
|---|---|---|---|
| Decode | AVC/H.264 | Baseline, Main, High and constrained variants up to 5.2 | 8-bit candidate |
| Decode | HEVC/H.265 | Main and Main10, level 6 | 8/10-bit candidates |
| Decode | VP8 | Main, version limits in table | 8-bit candidate |
| Decode | VP9 | P0 and P2 10-bit, driver value 200 retained | 8/10-bit candidates |
| Decode | MPEG-2 | Simple and Main, H14 | 8-bit candidate, smaller size limits |
| Encode | AVC/H.264 | Baseline, Main, High and constrained variants per table | NV12 8-bit input |
| Encode | HEVC/H.265 | Main and Main10 listed by HFI | NV12 input only in this encoder table. 10-bit input unestablished. |
| Encode | VP8 | Main, versions in table | NV12 8-bit input |

Decoder capture candidates are NV12 and QC08C (8-bit), P010 and QC10C (10-bit). Individual HFI OUTPUT/OUTPUT2 and UBWC combinations are in the appendix. Generic Linux tables also mention MPEG-4 Part 2, H.263, Xvid and VC-1. These are absent from this HFI set. FW-V uses the DT override over the fallback `qcom/venus-5.2/venus.mbn`.

| Evidence, task and dependency | Direction | Declared scope |
|---|---|---|
| AND vendor OMX, #53, V/FW-V candidate | Encode | AVC, VP8, HEVC. See [vendor declarations](https://github.com/LineageOS/android_device_oneplus_sdm845-common/blob/ed71e26a59ddca84832c6b0a9c2e2079198fcd2a/configs/media_codecs_vendor.xml) for limits. |
| AND vendor OMX, #53, V/FW-V candidate | Decode | AVC, MPEG-2, VP8, VP9, HEVC. Separate secure entries for all except VP8 require an unverified protected path. |
| AND Codec2 software, #53, CPU | Encode | H.263, AVC, HEVC, MPEG-4, VP8, VP9, disabled APV entry. |
| AND Codec2 software, #53, CPU | Decode | MPEG-4, H.263, AVC, HEVC, VP8, VP9, conditional AV1 and disabled APV. |
| AND profile and library leads, #53 | Decode | WMV declaration and ADSP VC1Dec libraries (FW-A candidate). No established Linux route. |
| OEM rear, C1/C2, #52/#53 | Record | 4K and 1080p at 30/60 fps, 720p30, slow motion 1080p240 and 720p480. Exact sensor, capture versus encoded cadence, bitrate and codec association unresolved. |
| OEM front, C3, #52/#53 | Record | 1080p30 and 720p30. MP4 product output. C5 and FW-C relevance to each camera path unknown. |
| AND profiles, #52/#53 | Record | 153 presets across logical IDs 0–5, including time-lapse and high-speed entries. Six IDs do not imply six sensors. H.264, H.263, m4v and HEVC capability records, MP4 and 3GP output, editor/export settings in appendix. |
| OEM, #53 | Playback | HEVC and WMV listed alongside MKV, MOV, MP4, AVI, TS, 3GP, FLV and WebM. Hardware mapping unknown. |
| OEM, #52/#53/#72 | Image output | JPEG, PNG and RAW photography. [Still-image classification](runs/run72.md): RAW10 RDI0 capture via CAMSS (`run112.md`, C-PHY `#111` open); JPEG HW encode (`CAM_CC_JPEG_CLK` / downstream `cam_jpeg` `jpeg_enc_hw` v4.2.0) has no upstream Linux v7.4-rc4 driver (software CPU only); PNG/WebP software CPU only; HEIF/HEIC has no native kernel API and SDM845 Venus HFI v4 excludes `HFI_RATE_CONTROL_CQ` (single-frame HEVC via `#70` blocked on `#63`). |
| OEM, #53/#72 | Image decode | JPEG, PNG, BMP and GIF. [Still-image classification](runs/run72.md): no hardware JPEG, PNG, BMP, GIF or WebP decoder exists in upstream Linux v7.4-rc4 or the downstream `cam_jpeg` index (software CPU only); HEIF/HEIC single-frame HEVC decode via Venus (`#65`) is blocked on `#63` and requires userspace container demuxing. |

### Audio, Bluetooth and voice

| Engine, task and firmware | Direction | Modes and evidence |
|---|---|---|
| A/A1 #54 FW-A | Capture | Linux Q6ASM PCM S16_LE/S24_LE, 1–4 channels, 8–48 kHz bounds. Physical ADC routing unknown. |
| A/A1/A2 #54 FW-A/T | Playback | Q6ASM PCM S16_LE/S24_LE, 1–8 channels, 8–192 kHz bounds. No guarantee of all rate/channel combinations. |
| A #54 FW-A | Decode | Linux ALSA compress advertises MP3, FLAC, WMA, ALAC and APE in `sound/soc/qcom/qdsp6/q6asm-dai.c`. |
| A #54 FW-A | Encode | No matching compressed capture path established in Q6ASM. REF EtsiEaacPlusEncAndCmnModule is an eAAC+ package lead. |
| A #54 FW-A | Decode | REF libraries for WMA Standard/Pro, APE, ALAC, FLAC, HE-AAC, AMR-WB+ and Vorbis. AND also lists ADPCM and μ-law decoder libraries of unknown execution placement. |
| AND audio policy #54 FW-A candidate | Playback | Compressed offload lists MP3, FLAC, ALAC, APE, AAC LC/HE v1/v2 including ADTS, DTS/DTS-HD, WMA/Pro. DSD passthrough is transport. See port rates, masks, flags and routes in appendix. |
| AND recording caps #54 | Encode | AAC, HE-AAC, AAC-ELD, AMR-WB, AMR-NB and LPCM. Rates, channels and bitrates in profiles. Hardware assignment unknown. |
| AND software #54 CPU | Encode | AAC, AMR-NB, AMR-WB, FLAC and Opus. |
| AND software #54 CPU | Decode | MP3, AMR-NB/WB, AAC, G.711 A-law/μ-law, Vorbis, Opus, raw PCM and FLAC. |
| OEM #54 | Playback | MP3, AAC/AAC+, WMA, AMR-NB/WB, FLAC and APE plus WAV, Ogg, MIDI, M4A and IMY file support. |
| OEM #54 | Record | WAV, AAC and AMR. No offload commitment. |
| R #55 FW-B/A | A2DP transmit encode | OEM aptX and aptX HD. AND vendor.prop offload list SBC, aptX, aptX TWS, aptX HD, AAC and LDAC. AND aptX and REF LDAC modules are supporting leads. |
| R #55 FW-B/A | Receive decode | A2DP sink roles and codecs unknown. SCO uplink and downlink voice negotiation also unknown. |
| M/A #56 FW-M/A | Voice encode | Modem and DSP service dependency. AMR file support does not establish a negotiated CS or IMS speech mode. |
| M/A #56 FW-M/A | Voice decode | Downlink codec set and actual routing unknown. Verify separately from uplink. |

## Ordered checks and coverage

1. **#46** passed via #78 with two distinct U-Boot and Lab markers and timed Fastboot returns. See [the build and recovery evidence](runs/run61.md). The relocated path failed in #76.
2. **#47 → #48** display, host recovery and [full-speed export](runs/run48.md) passed. Keep the 4415 ms alarm wake as the regression reference for [#49](runs/run49.md).
3. **#49–#58 and #14** own the component gaps above. For each codec mode, first confirm prerequisites, then enumerate the API. Decode a known fixture to checked frames or PCM. For encode, independently decode the output and check format, duration and content. Record the actual engine, queue completion, disabled-engine control, errors, timing and recovery. Software fallback cannot satisfy a hardware check.
4. **#59 → #60** require combined Lab kernel and module regression before full SpectreOS. No existing direct-boot result closes these stages.

## Reproducing the appendices

Work from the repository root with the ignored REF snapshot and existing Lab build. Use the Python interpreter with pylibfdt selected by the device Makefile. Public text inputs in `dist/os/spectre-lab/fajita/inventory/` are fingerprinted in CODECS.md. From the AND revisions above use device.mk and proprietary-files.txt (save the latter as fajita-files.txt) from Fajita. From common use common.mk, proprietary-files.txt, the three .prop files, audio/audio_policy_configuration.xml and the three media XMLs under configs/. From [frameworks/av](https://github.com/LineageOS/android_frameworks_av/tree/4c3f6b246607b0fa0eb189abccb9b22472b9ee6a/media/libstagefright/data) use media_codecs_google_c2.xml and its audio and video includes. Flatten filenames. XML includes outside this set remain references. These snapshots describe possibilities only. Performance updates are separate from base registrations.

```sh
W=dist/os/spectre-lab/fajita
K=$W/mainline
Q=$K/arch/arm64/boot/dts/qcom
cpp -P -nostdinc -undef -D__DTS__ -x assembler-with-cpp \
  -I"$Q" -I"$K/scripts/dtc/include-prefixes" "$Q/sdm845-oneplus-fajita.dts" |
  "$W/kernel/scripts/dtc/dtc" -q -I dts -O dtb -o "$W/inventory/board.dtb"
python3 -B codes/os/spectre-lab/devices/fajita/inventory.py
```

Use `fajita.dtb` for the pinned Lab comparison. The separate `lab.dtb` already contains overrides and comes from a different source tree. Historical input files, logs and archives remain outside Git.

See [WCN3990 transport and board matching](runs/run55.md) and [ADSP lookup audit](runs/run116.md).

[Modem, SIM, GNSS, IPA and WLFW evidence](runs/run123.md) includes the tested service boundary and archived board-file location.
