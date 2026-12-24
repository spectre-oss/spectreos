# Display through early U-Boot · Fajita #47

13 December 2026. **Physical display pass.** The owner saw A dim and
brighten, the screen go dark, and B appear. Linux KMS and brightness
readbacks independently matched that sequence. The test exercises the
panel from Lab after [the early U-Boot handoff](run61.md). It does not
exercise U-Boot's own video driver or the relocated command interpreter.

## Build and evidence

Use `bash uboot-image.sh --display` in this directory with the existing
Lab kernel. This reuses the [power trial](run15.md) cards, adds a
[temporary brightness check](brightness_lab.h) and keeps the 35-second
Lab timer running. No suspend request. The payload launches only after
the Fajita identity and storage checks. The panel driver exposes a
0–1023 brightness scale. The test requests a quarter of the starting
value for three seconds and restores the original value. These values
are driver settings, not measured luminance.

Build `build.PoaWYSmd` passed the host KMS mocks, kernel and DT checks,
initramfs comparison, Android section unpack and QEMU EL1 entry checks
at both tested load offsets. Linux Image and DTB match #78. SHA-256 values
for this variant follow.

| Artifact | SHA-256 |
|---|---|
| RAM image | d1c3fb2655374a895dba824e18a09c651f35913f15c996361bb67bb853894f14 |
| U-Boot before packaging | 75b322c56dc413e16726712dc77998e4ecbcd8a8cd9ed30e29e1dd80744d2a2f |
| Lab initramfs | a7b8e95a89e5422aaf97ed4ff8d4c1e67a546f2c78cae9ddefd37729f995b6e1 |

Private capture `uboot.zyMxMn2E` began at 16:02:30 UTC. Two read-only
preflight sequences matched the previous serial, unlocked SDM845 and
successful bootable B. The 10,502,144-byte temporary boot was accepted
in 0.341 s. The report contained `lab_stage=uboot-early-f8c04469`,
OnePlus 6T, Linux 7.4.0-rc4-fajita-lab, storage disabled and an active
1080×2340 60 Hz DSI mode at 172942 kHz. KMS retained the existing mode.

| Kernel time | Recorded observation |
|---|---|
| 1.445 s | Frame A on FB89, original FB86 |
| 5.447 s | Brightness 512 → 128 |
| 8.448 s | Brightness restored to 512 |
| 11.692 s | CRTC disabled and blank read back |
| 15.696 s | Four-second alarm fired |
| 15.833 s | CRTC enabled with frame B on FB88 |
| 22.838 s | Original FB86, position and mode restored, brightness 512 |

Run `python3 -B verify_uboot_display.py RUN_DIRECTORY` for the
[display evidence check](verify_uboot_display.py). All 26 cumulative
snapshots agreed through record 1020 with no sequence gaps.

## Recovery and USB follow-up

The owner confirmed Fastboot on screen after the test. USB continuity
failed. Four ACM enumerations, a transient permission error and 516
DWC3 remote wakeup configuration errors appeared. The last disconnect
was at recorder time 52.97 s. The 100-second capture did not see
Fastboot return. Track transport separately in #48. No partition write,
slot switch, firmware update or software reboot workaround was requested.

[Follow-up #80](run48.md) matched the original serial and verified
successful bootable B after manual reconnection. The original observation
window still lacks a continuous return trace.
