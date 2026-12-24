# Beryllium Lab Run 22 — 17-Test Lab UI (IR, Bluetooth, Wi-Fi, Proximity, Fingerprint, NFC) (#22)

## Scope

Expanded the interactive **Beryllium `libbhoo` SpectreOS Lab UI** (`BERYLLIUM-UI-01`) from 11 to **17 tests**, adding **IR sensor**, **Bluetooth**, **Wi-Fi**, **Proximity (live SLPI)**, **Fingerprint (QSEECOM + Keymaster + Goodix GPIO)**, and **NFC** with live hardware helpers and honest Stage-4/board-absent reporting.

## Components Added / Updated

- **Kernel & DTB (RAM-only SLPI sensor hub):**
  - Enabled `CONFIG_QCOM_FASTRPC=y` and `CONFIG_QCOM_PD_MAPPER=y` in [kernel/lab_defconfig](../kernel/lab_defconfig) and [kernel/check_config.py](../kernel/check_config.py).
  - Added [kernel/ui-slpi.dts](../kernel/ui-slpi.dts) enabling only `&slpi_pas` while keeping `ufs_mem_hc`, `ufs_mem_phy`, `sdhc_2`, `mss_pil`, `ipa`, `adsp_pas`, `cdsp_pas`, and `venus` **disabled**.
  - Added `--allow-slpi` mode to [kernel/check_dtb.py](../kernel/check_dtb.py); updated [kernel/kernel.sh](../kernel/kernel.sh) and [clean-build.sh](../clean-build.sh) to build and preserve `ui-slpi.dtb` (`113,231` bytes).
- **Static AArch64 `hexagonrpcd`:** [init/build-hexagonrpcd.sh](../init/build-hexagonrpcd.sh) cross-compiles static AArch64 `hexagonrpcd` from `linux-msm/hexagonrpc` (rev `3702396f3ef64a9e56af3aabc4d926f7007dd7ea`, `664,248` bytes).
- **IR helper:** [init/ir-capture.c](../init/ir-capture.c) — live OV7251 `640×480` RAW10 capture + bounded `200 ms` LM3644 IR LED pulse (`pulse_ms`), contrast-stretched grayscale preview blitted `1.5×` (`960×720`) into page `11`.
- **Bluetooth helper:** [init/bt-scan.c](../init/bt-scan.c) — Linux BT MGMT socket (`HCI_CHANNEL_CONTROL`), assigns public BD_ADDR `02:53:50:46:31:01` when WCN3990 starts `HCI_UNCONFIGURED` (`status 0x11`), enables LE + power, runs 5 s dual BR/EDR + LE discovery, lists up to 6 devices.
- **Proximity + ambient light helper:** [init/prox-probe.c](../init/prox-probe.c) — zero-dependency static C client using `AF_QIPCRTR` (`getsockname()` before `bind()` so `sq_node == local_node`) → QMI SSC (`0x0020`/`0x0022`) → protobuf `SscClientRequest`/`SscProximityResponse`/`SscLightResponse` over QRTR service `400`.
- **Fingerprint helper:** [init/fp-probe.c](../init/fp-probe.c) — QSEECOM `/dev/tee0` `impl:5` check, read-only TrustZone `keymaster64` `KM_GET_VERSION` (`0x200`) check, Goodix TLMM GPIO (`3400000.pinctrl`: `PWR=94`, `RST=37`, `IRQ=121`) power/reset/IRQ sequence (always powers down cleanly), and automatic `gfdip` class-1 `DETECT_SENSOR` (`1000`) / `INIT` (`1001`) if optional `gfdip.*` blobs are placed in `dist/os/spectre-lab/beryllium/private/gfdip/`.
- **UI crate (`COUNT = 17`, `HEIGHT = 1720`):** [ui/src/launcher.rs](../ui/src/launcher.rs), [ui/src/main.rs](../ui/src/main.rs) — 6 new icons/tiles and interactive pages (`11..16`); `cargo test --offline --locked` → **3/3 OK**.
- **PID 1 & presenter:** [init/ui-init.c](../init/ui-init.c) (copies `/opt/qcom` to `/run/poco-sensors`, restores vendor mtime `2008-12-31 18:30:00 UTC` on `sensors/config/*`, starts `slpi` remoteproc, launches `hexagonrpcd` with bounded retry, runs initial `fp-probe` + `prox-probe`), [init/ui-present.c](../init/ui-present.c) (interactive IR/BT/Proximity/Fingerprint buttons, ACM commands `TESTIR`/`TESTBT`/`TESTPROX`/`TESTFP`/`SLPILOG`/`REPORT`/`HOME`), [init/ui-image.sh](../init/ui-image.sh) (bundles `crbtfw21.tlv`, `crnv21.bin`, `regulatory.db{,.p7s}`, `slpi.mbn`, `slpir.jsn`, `slpius.jsn`, `fastrpc_shell_2`, `sensors/`, `hexagonrpcd`, `prox-probe`, `fp-probe` with `ui-slpi.dtb`; fixed `pipefail` SIGPIPE on `head -n 1`; auto-cleans `ui-cargo/`).

## Built Image

- `dist/os/spectre-lab/beryllium/ui/ui-boot.img`: **`18,644,992` bytes** (`17.78 MiB`), `sha256=48621c7835ee2d634c9e77f95a4cef4da0f424b768b2553799845605ef1f80e3`.
- All 8 bundled AArch64 binaries verified static (`init`, `ui-present`, `ir-capture`, `bt-scan`, `prox-probe`, `fp-probe`, `hexagonrpcd`, `lab-view`).

## Live Results (`c2aa50ba`, `usb:1-7.2.1`)

- **Boot & isolation:** `UI_LIVE_OK serial=BERYLLIUM-UI-01`, `7.4.0-rc4-beryllium-lab`, `display=kms input=nt36672a-ts key=1 off=0 crtc=1 bl=2047 errors=0`, `ufshc@1d84000=disabled`, `phy@1d87000=disabled`, `mmc@8804000=disabled`.
- **SLPI & Proximity (`TESTPROX`):**
  - `rproc remoteproc0 name=slpi state=running`, `fastrpc-sdsp=present`, `prox_slpi=running (QRTR 400 9:13)`
  - Initial background `REPORT`: `prox_state=FAR`, `prox_raw=7 (acc 3)`, `prox_lux=0.0 lux`
  - **`TESTPROX`: `BERYLLIUM-UI PROX PROX_OK state=FAR raw=4 acc=3 events=1 near=0 far=1 lux=0.0`**
  - *Note:* first run hit `PROX_ERR bind errno=22` because `qrtr_bind()` requires `sq_node == local_node`; fixed by calling `getsockname()` before `bind()` in [init/prox-probe.c](../init/prox-probe.c).
- **Fingerprint (`TESTFP`):**
  - `fp_tee=impl:5 caps:0x0/0x0 (ok)`, `fp_km=keymaster64 v3 (ok)`, `fp_gpio=PWR94/RST37 ok IRQ121=0`, `fp_sensor=Needs gfdip.mdt (modem offline)`
  - **`TESTFP`: `BERYLLIUM-UI FP FP_TEE_OK impl=5 km=v3 gpio=ok irq=0 gfdip=no_blob`**
  - Full Goodix `88×108` + OTP check automatically activates if signed `gfdip.*` blobs are placed in `dist/os/spectre-lab/beryllium/private/gfdip/` (Lab keeps the internal `modem` partition offline).
- **Bluetooth (`TESTBT`, verified on first boot of this round):**
  - **`TESTBT`: `BERYLLIUM-UI BT BT_OK found=16 addr=02:53:50:46:31:01`** (`HCI_UNCONFIGURED` fix verified live with 16 discovered nearby devices!).
- **IR (`TESTIR`, verified on first boot of this round):**
  - **`TESTIR`: `BERYLLIUM-UI IR IR_OK w=640 h=480 nz=307200 min=6 max=255 mean=69 pulse=1 pulse_rc=0`** (OV7251 + bounded 200 ms LM3644 IR pulse).
- **Wi-Fi / NFC (`REPORT`):** `wifi_drv=18800000.wifi bound`, `wifi_regdb=regulatory.db present`, `wifi_iface=none (needs Stage-4 mss_pil)`, `nfc_status=Not present on Poco F1`.
- **Clean exit state:** Returned to `HOME` (`BERYLLIUM-UI HOME`) with 120 s idle auto-blank burn-in protection active.
- **Disk hygiene:** `26G` free on `/` (`95%` used); `dist/os/spectre-lab/beryllium/` kept compact (`kernel/` `45M`, `ui/` `26M`, `fw-trial/` `23M`, `tools/` `616K`, `ui-cargo/` auto-removed).
