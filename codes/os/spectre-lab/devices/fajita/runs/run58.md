# NFC and fingerprint interfaces · #58

## NFC registration · #96

The pinned sdm845-oneplus-common.dtsi assigns the controller to I²C3
at 0x28 with TLMM 63 rising-edge interrupt, enable GPIO 12 and firmware
GPIO 62. The [compiled DT](../BOARD.md) retains both nxp,pn553 and
nxp,nxp-nci-i2c at /soc@0/geniqup@8c0000/i2c@88c000/nfc@28.
The latter matches drivers/nfc/nxp-nci/i2c.c in the pinned kernel.

The I²C driver requests both outputs low. nxp_nci_probe in core.c calls
set_mode(COLD) and registers the NCI device. This path does not require
a firmware download, chip ID read or RF scan. Registration establishes
the kernel binding only. The physical response, chip revision, antenna,
secure element and card protocols remain untested.

Build from the verified [LMH baseline](run49.md) with
`bash platform-kernel.sh --nfc` followed by
`NFC_COLD=1 PERIPHERALS=1 bash uboot-image.sh --usb`.
The kernel build took 18.648 s and image packaging took 3.605 s.
The only added config values are NFC, NFC_NCI, NFC_NXP_NCI and
NFC_NXP_NCI_I2C. Storage exclusions, empty embedded firmware and
full-speed logging remain in place. Both EL1 offsets and the ARM64
BusyBox fixture passed for build.MbvVRgCD, SHA-256
`e9e54bd606b74d3eb37263d49a765cc3c5864dc440c37276f280d2dd10f343ab`.

Physical run uboot.yN7gZuzv registered exactly one nfc0 device. The
parent's DT compatible list, driver in uevent and I²C client identity at
0x28 matched at 7.19 and 13.21 s. The [baseline](run94.md) had none.
Run `python3 -B verify_peripherals.py RUN_DIRECTORY --nfc`. This checked
39 USB export pairs through record 531, one 12 Mbps link and return to
the original Fastboot B at 56.96 s. The verifier rejected the baseline,
wrong address, missing driver and wrong compatible negative controls.

## Fingerprint evidence · #97

The [Fajita files list](https://github.com/LineageOS/android_device_oneplus_fajita/blob/63e45b838bb6707012f0eb8e39876c72552e3da2/proprietary-files.txt)
in the #38 cache names goodix.fod.sdm845.so. The corresponding device.mk
selects android.hardware.biometrics.fingerprint@2.3-service.oneplus.
The common package lists QSEECom services. Those declarations do not
establish a specific trusted application, protocol, transport or chip ID.
The old #39 documents 02 and 03 distinguish an optical under-display
reader on Fajita from the rear capacitive reader on the OnePlus 6.

The ignored op6t.zip index lists gf_spi.c (CRC32 d6b9ecf3), platform.c
(35292cd3) and netlink.c (8d3f4a77) under
`op6t/files/android_kernel_oneplus_sdm845/drivers/input/fingerprint/goodix/`.
The shared tree also lists FPC1020 code. Filenames cannot determine
the bus or the installed part.

### Board-specific resolution

The [production overlay](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/arch/arm64/boot/dts/qcom/fajita-mp-v2.1-spec-overlay.dts#L25-L26)
includes [Fajita's detector and candidate devices](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/arch/arm64/boot/dts/qcom/fajita.dtsi#L101-L145).
The [detector](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/drivers/oneplus/drivers/input/fingerprint/fingerprint_detect/fingerprint_detect.c#L162-L171)
selects the Fajita project. Its [model selection](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/drivers/oneplus/drivers/input/fingerprint/fingerprint_detect/fingerprint_detect.c#L282-L292)
names Goodix 9508 or Silead GSL7000. The Goodix [header](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/drivers/oneplus/drivers/input/fingerprint/goodix/gf_spi.h#L116-L117)
selects the platform bus and [registration code](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/drivers/oneplus/drivers/input/fingerprint/goodix/gf_spi.c#L1088-L1092)
uses platform_driver_register. [Silead](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/drivers/oneplus/drivers/input/fingerprint/silead/silead_fp_platform.c#L1490-L1532)
also registers a platform driver. The SPI filename is misleading.
The physical secure-side transport is not established by this binding.

The Goodix source describes a TEE driver. The exact trusted service
contract and fitted variant remain unknown. No direct GPIO test,
fingerprint probe, trusted service invocation or biometric access was
performed. Require documented variant and service support before enabling
any fingerprint client. Cached public sources in inventory/fp58 under
the Fajita build directory matched Git blob IDs in the pinned tree.
