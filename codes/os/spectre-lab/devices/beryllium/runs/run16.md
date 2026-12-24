# Live RAW10 camera streaming and focus verification (#16)

Date: 2026-12-21
Device: Xiaomi Pocophone F1 (`beryllium`), SKU `M1805E10A` (`GLOBAL`), Tianma NT36672A panel.
Private capture: `dist/os/spectre-lab/beryllium/private/ram.LbPygPRd/` (`uboot_handoff=1`, `kernel_tainted=0`, `storage_isolated=yes count=0`, `RECOVERY_OK` in `18 s`, payload SHA-256 `d8975cb865ed0da800e243a6287437ace89e844b635b49b604c88be4739ac568`).

## Helper & media graph

* Static ARM64 helper: [init/cam-probe.c](../../init/cam-probe.c) (`/bin/cam-probe`, 34 media entities on `/dev/media0`, auto-discovers links and native sensor modes).

## Observed hardware results

### 1. Rear Sony IMX363 (`imx363 16-0010` → `msm_csiphy0` → `msm_csid0` → `msm_vfe0_rdi0` → `msm_vfe0_video0`)
* Advertised modes (`0x3007`, `MEDIA_BUS_FMT_SBGGR10_1X10`): `4032x3024`, `1920x1080`.
* Links enabled: `l0:0(0->0) l1:0(1->0) l2:0(1->0) l3:0(1->0)`.
* Streamed 3 live frames (`1920x1080`, `2,592,000` bytes each):
  - Frame 0: `nz=2,461,851`, `min=0`, `max=253`, `mean=19`, `hash=0xe56d044b`
  - Frame 1: `nz=2,442,923`, `min=0`, `max=252`, `mean=18`, `hash=0xf9e9a59c`
  - Frame 2: `nz=2,442,884`, `min=0`, `max=253`, `mean=18`, `hash=0x9089700b`
* **Result: PASS (`3/3` distinct non-zero RAW10 frames)**

### 2. Sunny AK7374/7375 Focus Actuator (`ak7375 16-000c`)
* `V4L2_CID_FOCUS_ABSOLUTE`: `min=0`, `max=1023`, `init=0`, set `mid=511` (`set_rc=0`), readback `511` (`get_rc=0`), restored `0`.
* **Result: PASS**

### 3. Front OmniVision OV7251 IR Camera (`ov7251 17-0060` → `msm_csiphy1` → `msm_csid1` → `msm_vfe1_rdi0` → `msm_vfe1_video0`)
* Advertised mode (`0x200a`, `MEDIA_BUS_FMT_Y10_1X10`): `640x480`.
* Links enabled: `l0:0(0->0) l1:0(1->0) l2:0(1->0) l3:0(1->0)`.
* Streamed 3 live frames (`640x480`, `384,000` bytes each):
  - Frame 0: `nz=378,965`, `min=0`, `max=255`, `mean=19`, `hash=0x780236b7`
  - Frame 1: `nz=377,228`, `min=0`, `max=246`, `mean=15`, `hash=0x96bf5181`
  - Frame 2: `nz=375,029`, `min=0`, `max=234`, `mean=15`, `hash=0x070f0b3f`
* **Result: PASS (`3/3` distinct non-zero RAW10 IR frames)**
* Note: `10-0063:beryllium-ir-diagno` (`leds-lm3644-ir`) is bound on I2C bus 10; IR LED strobe was intentionally kept off during passive capture.
