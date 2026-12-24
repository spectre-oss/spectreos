# Beryllium Lab Run 17 — Opt-In Firmware-Assisted RAM Trial (#17)

## Scope

Opt-in RAM-only firmware compatibility verification on the connected **Xiaomi Pocophone F1 (`beryllium`, `c2aa50ba`, `usb:1-7.2.1`)** using `uboot-fw-boot.img`. Internal storage (`ufs_mem_hc`, `ufs_mem_phy`, `sdhc_2`) and cellular/SLPI (`mss_pil`, `ipa`, `slpi_pas`) remained **disabled** in `fw-lab.dtb`. No phone partitions were flashed or mounted.

- **Image builder:** [init/fw-trial-image.sh](../init/fw-trial-image.sh)
- **DTB overlay:** [kernel/fw-lab.dts](../kernel/fw-lab.dts) (enables `venus`, `adsp_pas`, `cdsp_pas`)
- **Probe helper:** [init/fw-probe.c](../init/fw-probe.c) (bounded 6 s readiness loop for Venus + ALSA)
- **Firmware archive verified:** `codes/os/spectre-nix/devices/poco-f1/firmware/beryllium.tar.gz` (`SHA256SUMS` OK) plus host `/lib/firmware/` (`crbtfw21.tlv`, `crnv21.bin`, `ath10k/WCN3990/hw1.0/firmware-5.bin`, `regulatory.db{,.p7s}`).

## Diagnostic Trial (`ram.WSBl2hWi`) — Bugs Caught

- **Image:** `dist/os/spectre-lab/beryllium/fw-trial/uboot-fw-boot.img` (`23,658,496` bytes, `sha256=efc492e64a1a384d89d16dd85e32098a61e95c74692239316901d4660227de08`)
- **Result:** `RECOVERY_OK serial=c2aa50ba`, `kernel_tainted=0`, `storage_isolated=yes count=0`, `adsp:running`, `cdsp:running`, `tas2559` firmware loaded (`96514` bytes), `wcd934x-slim 0x108.1`, BT `hci0` QCA setup completed.
- **3 Lab bugs exposed and fixed:**
  1. **Zeroed ASN.1 OID registry (`bc-shim.py`):** `lib/build_OID_registry` calls `echo "ibase=10; obase=2; <N>" | bc`. The original [kernel/bc-shim.py](../kernel/bc-shim.py) only handled `timeconst.bc`, so Perl backticks received empty output and encoded all OIDs as zeros — causing `Problem loading in-kernel X.509 certificate (-65)` and `PKCS7: Unknown OID: [6] 1.2.840.113549.1.7.2`. **Fix:** added base-conversion evaluation (`ibase`/`obase` 2–36) to `bc-shim.py` and verified `OID_signed_data` DER bytes (`42, 134, 72, 134, 247, 13, 1, 7, 2`).
  2. **Missing Venus/Audio Kconfig in Lab (`lab_defconfig`):** `# CONFIG_SDM_VIDEOCC_845 is not set` and `# CONFIG_SDM_LPASSCC_845 is not set`, plus missing `CONFIG_SND_SOC_QDSP6_Q6VOICE_DAI`, `CONFIG_GPIO_WCD934X`, `CONFIG_SOUNDWIRE_QCOM` (all 5 were already `=y` in `spectre-nix` `pocoConfig`). **Fix:** enabled in [kernel/lab_defconfig](../kernel/lab_defconfig) and enforced in [kernel/check_config.py](../kernel/check_config.py).
  3. **Fixed sleep race (`fw-probe.c`):** replaced blind `sleep(2)` with a bounded 6 s poll (250 ms steps) waiting for `qcom-venus` and `/proc/asound/cards`.

## Fixed Verification Run (`ram.kBucilPC`) — PASS

- **Image:** `dist/os/spectre-lab/beryllium/fw-trial/uboot-fw-boot.img` (`23,670,784` bytes, `sha256=e163b626af94e6c2de5364092d358c6bb74361d8276140e3372a281713b33519`)
- **Capture:** `dist/os/spectre-lab/beryllium/private/ram.kBucilPC/` (`180,878` bytes, payload SHA-256 `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568`)
- **Safety & recovery:** `storage_isolated=yes count=0`, `RECOVERY_OK serial=c2aa50ba` (17 s).

| Subsystem | Observed Evidence | Status |
| --- | --- | --- |
| Remoteproc (`adsp`, `cdsp`) | `remoteproc0:adsp:running`, `remoteproc1:cdsp:running` | PASS |
| Venus V4L2 M2M (`aa00000.video-codec`) | `fw_venus_count=2`, `venus_drv=aa00000.video-codec`; `/dev/video12` encoder (`NV12` → `H264,VP80,HEVC`), `/dev/video13` decoder (`H264,VP80,VP90,HEVC,MPG2` → `NV12,Q08C`) | PASS |
| Audio (`sdm845` + `WCD934x` + `TAS2559`) | `0 [F1 ]: sdm845 - Xiaomi Poco F1`; PCM `00-00..00-03` (`MultiMedia1..4` playback+capture), `00-04` (`VoiceMMode1` playback+capture); `event5:Xiaomi Poco F1 Headset Jack key=1`; `tas2559_uCDSP.bin` loaded (`96514` bytes, `E10`, `TI SmartAmp`); `wcd934x-slim 0x108.1` | PASS |
| Bluetooth (`hci0`, WCN3990) | `QCA Downloading qca/crbtfw21.tlv` → `crnv21.bin` → `QCA setup on UART is completed` | PASS |
| `cfg80211` / X.509 / `regulatory.db` | `Loaded X.509 cert 'sforshee: 00b28ddf47aef9cea7'` and `'wens: 61c038651aabdcf94bd0ac7ff06c7248db18c600'`; zero `-65` / `PKCS7: Unknown OID` errors | PASS |
| Display / CPUFreq / Input / RTC | `1080x2246@60Hz`, WLED `512→2047→3500→2047 rc=0`, DPMS `off=0`/`on=1`, `policy0`+`policy4` `schedutil`, `nt36672a-ts 1079x2245`, `s2idle_elapsed_ms=1199` | PASS |

## Known Limitations & Observations

- **Adreno 630 3D firmware absent on host:** `/lib/firmware/qcom/a630_sqe.fw` and `a630_gmu.bin` are not installed on this host (SpectreOS NixOS supplies them via `pkgs.linux-firmware`), so `adreno_request_fw` logged `error -2` as expected. 3D GPU firmware load remains unverified on this host.
- **Taint `512` (`TAINT_WARN`) on `s2idle` resume:** `qcom_labibb_ocp_recovery_worker` logged `WARNING: kernel/irq/manage.c:776 at __enable_irq+0x4c/0x7c` (`Unbalanced enable for IRQ 86`) during `s2idle` resume (`t=3.716648`, before `PM: suspend exit`), followed by `Over-Current interrupt fired!` during DPMS (`t=5.958923`). This is a pre-existing `qcom-labibb-regulator.c` IRQ enable/disable imbalance under suspend/resume OCP transients and should be fixed in a follow-up patch.
- **Minor audio DT warnings (non-blocking):** `wcd934x-slim` logged `missing qcom,mbhc-buttons-vthreshold-microvolt entry` (falls back to 500 mV default), and `qcom-soundwire` logged `din-ports (2) mismatch with controller (6)`.
- **Untested here by safety boundary:** `modem.mbn` (`mss_pil`), `ipa`, and `slpi.mbn` (`slpi_pas`) remain disabled in `fw-lab.dtb`.
