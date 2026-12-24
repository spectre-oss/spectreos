# Passive peripheral inventory · #94 and #95

Build with `PERIPHERALS=1 bash uboot-image.sh --usb`. This uses the
LMH profile, full-speed USB and the ordinary storage exclusions.
[The sampler](peripherals.sh) reads sysfs names and counts only.
The ARM64 fixture checks name handling, input deduplication and missing
classes. Both simulated boot offsets passed for build.cpTwC0e8 with SHA-256
`b96c87171f0529aba087d4a993879e8c9082a23fe59c0c4c2a67f8228645981d`.
The cached build took 3.677 seconds.

## Driver registrations

Private run uboot.b8QcyLkg recorded matching inventories at 7.180 s and
13.192 s of kernel time. The counts describe this Lab profile only.

| Task | Observed | Remaining evidence |
|---|---|---|
| #54 | No sound class. SLIMbus devices directory empty. SOUND off, ADSP disabled. | Probe WCD9340 and amplifier routes with approved firmware and calibration. |
| #55 | No ieee80211 or Bluetooth class. WLAN and BT off. | Verify WCN3990 board data and UART controller initialization. |
| #56 | No WWAN, GNSS or QRTR device directory. Remoteproc class empty. IPA off. | Modem remained offline. No SIM or location access. |
| #57 | Five inputs and two IIO devices. | Confirm physical sensor identities, orientation and events. |
| #58 | NFC class absent, NFC disabled. | PN553 is a DT lead. No fingerprint node was opened or biometric data collected. |
| #52 and #63 | No video4linux or media class at either sample. | See [camera and codec preflight](run52.md). |

## Sensor channels and haptics

The five inputs were pm8941_pwrkey, Synaptics S3706B, Alert slider,
Hall effect sensor and Volume keys. The board maps Hall to GPIO 124
active low, EV_SW / SW_LID, wakeup-source. Registration cannot prove
a physical switch transition. The two IIO names mapped to PMIC ADC
at 3100 and pmi8998-rradc. Neither identifies a motion sensor.

The #39 sensor.files registry names BMI160, LSM6DS3C and LSM6DSM
for inertial sensing, AK0991x and MMC variants for magnetic sensing,
and STK36xx plus other optical alternatives. SLPI is disabled in Lab.
The registry is insufficient to identify fitted parts. No sensor-hub
firmware was loaded. The slider's Vibrate label describes a sound profile.

The ignored op6t.zip index lists
`op6t/spectreos/apps/linux/drivers/input/misc/qcom-spmi-haptics.c`
(25047 bytes, CRC32 5f686cc2). Review that source, its license, matching
DT binding and actuator calibration before any motor test. The pinned
profile has no active matching haptic node.

`python3 -B verify_peripherals.py RUN_DIRECTORY` verified both samples
and 39 export pairs over one 12 Mbps connection, records 0–527. Original
Fastboot B returned at 56.99 s. The verifier also rejected a missing
completion marker, duplicate class and incorrect input count.
QRTR is built in. Directory absence does not establish protocol absence.

## Haptics board evidence

The pinned [Fajita board node](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/arch/arm64/boot/dts/qcom/fajita.dtsi#L1105-L1118) enables
PMI8998 haptics with buffered sine playback and LRA resonance settings.
This narrows H2 to a documented PMIC path. No matching Lab node was
enabled, no tuning was copied and no motor test was performed.
