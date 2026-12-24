# First Fajita RAM boot · Tasktree #6

13 December 2026. **Mainline Linux reached Lab userspace and returned
to the original bootloader on slot B.** The owner confirmed the model
and supervised the trial. No flashing or slot changes were requested.

| Evidence | Observed |
| --- | --- |
| Bootloader | One unlocked SDM845, two 64 MiB boot slots, B successful and bootable before and after |
| Temporary image | 9,289,728 bytes, Android v1, 4096-byte pages, base zero, Image.gz with appended Fajita DTB |
| Boot SHA-256 | `34dafb27c9417cab664020beaeed8740038b10ed3786ac8ef618ce8b4a1174a6` |
| Transfer and boot request | Both accepted in 0.313 s total |
| USB | Lab appeared at +5.57 s, same-serial Fastboot at +44.70 s from recorder start |
| Inventory | One complete 41-line ACM frame, OnePlus 6T, Linux 7.4.0-rc4-fajita-lab |
| Storage | Disabled UFS, UFS PHY and SDHC in the running tree. No unexpected block device in the startup scan |
| Display | DSI connected, active CRTC, 1080 × 2340 at 60 Hz |
| Inputs | Synaptics S3706B, power and volume keys, alert slider and Hall sensor registered |
| Thermal | 23 zones listed, including both GPU zones |

Two intermediate USB disconnects at +21.70 and +31.43 s were followed by
Lab enumeration. Their cause is unknown. The capture contains no filtered
dmesg lines. It establishes serial inventory, not continuous kernel logs.
The 35-second recovery path passed four host simulations. The physical
return timing is consistent with the timer but does not identify its trigger.
A second incremental build produced the same image bytes. Clean rebuild
reproducibility remains untested. Original private evidence is in
`dist/os/spectre-lab/fajita/private/run.Tw0ktQ5n`. The cached Pixel serial
and candidate manifests still pass.

## Remaining tests

Task #7 covers visible output, actual input events and controlled power
transitions. No gesture, visual or suspend result follows from enumeration.
Task #8 concerns the Adreno 630. The pinned kernel's a6xx_catalog.c entry
for 0x06030002 requests a630_sqe.fw and a630_gmu.bin. The shared
sdm845-oneplus-common.dtsi specifies qcom/sdm845/OnePlus/enchilada/a630_zap.mbn.
These are source declarations. No firmware was supplied or inspected and
no hardware-rendered frame or authorized libre ZAP route was established.
