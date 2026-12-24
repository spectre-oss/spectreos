# Fajita #28 · Authorization for a libre Adreno 630 ZAP

> Archived firmware work. Follow the [current kernel driver scope](../HANDOFF.md).
> Replacement firmware and signing tasks are on hold. Keep the inquiry unsent.

## Decision

At the time of review, no documented owner-controlled way to authorize a self-built GPU
ZAP on a retail OnePlus 6T was found in the sources reviewed. This is a
limit of the evidence. No candidate was submitted, and the device has
neither accepted nor rejected our code. The [earlier GPU trial](run8.md)
stopped at missing SQE firmware, before ZAP authentication.

## What the sources establish

The OnePlus SDM845 Android 11 branch at commit
1f584f0fefc7a67853f95b00880847a0d4302d1c names a630_zap and PAS 13
in its [GPU device tree](https://github.com/OnePlusOSS/android_kernel_oneplus_sdm845/blob/1f584f0fefc7a67853f95b00880847a0d4302d1c/arch/arm64/boot/dts/qcom/sdm845-gpu.dtsi#L14-L20).
The [GPU driver](https://github.com/OnePlusOSS/android_kernel_oneplus_sdm845/blob/1f584f0fefc7a67853f95b00880847a0d4302d1c/drivers/gpu/msm/adreno_a6xx.c#L846-L870)
requests the subsystem on its secure path. The
[Qualcomm peripheral loader](https://github.com/OnePlusOSS/android_kernel_oneplus_sdm845/blob/1f584f0fefc7a67853f95b00880847a0d4302d1c/drivers/soc/qcom/subsys-pil-tz.c#L691)
performs authentication. This is reference source. The installed Android
revision and the phone's trusted keys were not inspected.

Lab Linux revision a867c0a1f40f635433ebfba772234fd41462c753 uses the shared
OnePlus path qcom/sdm845/OnePlus/enchilada/a630_zap.mbn. The board identity
is Fajita. The filename selects an image and establishes no signing rights.

| Lab file under drivers | Source observation |
| --- | --- |
| gpu/drm/msm/adreno/a6xx_gpu.c | GPU_PAS_ID is 13. a6xx_zap_shader_init requests the Adreno loader. |
| gpu/drm/msm/adreno/adreno_gpu.c | zap_shader_load_mdt selects the DT image and calls the MDT loader before qcom_pas_auth_and_reset. |
| soc/qcom/mdt_loader.c | qcom_mdt_load passes firmware metadata to PAS initialization. |
| firmware/qcom/qcom_pas.c | Authentication is delegated to the registered PAS implementation. |
| firmware/qcom/qcom_scm.c | The SCM backend requests authentication from secure firmware and returns its result. |

[Qualcomm's image authentication overview](https://www.qualcomm.com/content/dam/qcomm-martech/dm-assets/documents/secure-boot-and-image-authentication.pdf)
describes hardware-backed trust and manufacturer authorization. It does
not identify this handset's specific policy or certificate chain.
[Android device state](https://source.android.com/docs/security/features/verifiedboot/device-state)
describes OS boot and optional user keys for Verified Boot. It supplies no
evidence that an Android key applies to GPU PAS 13.
[The libre qtestsign tool](https://github.com/msm8916-mainline/qtestsign#readme)
documents a development-device use case. Its test certificates establish
no authority on this handset. No test signature or device change was tried.

## Reproduce the offline check

From the repository root with the archived HFI trial present, run

```sh
dist/os/evidence/sunfish-20261212/venv/bin/python -B \
  codes/os/spectre-lab/devices/fajita/verify_zap.py \
  dist/os/spectre-lab/fajita/private/hfi.KInaqqkV/boot.img
```

The check passed the archived boot image digest, kernel and DTB comparison,
board and storage checks, firmware name, reserved memory reference, config,
linked symbols and comparison of five source files with the pinned Linux
revision. It rejected a changed firmware name and an invalid memory reference
in private DTB copies. No firmware blob, secure-world call or phone access
was needed. This cannot tell us whether any proposed signature would pass.

## What would resolve the blocker

Obtain device-specific documentation for an owner enrollment or delegated
signing process that permits rebuilding and running modified libre images.
A one-off vendor signature could show feasibility but would leave subsequent
changes dependent on that signer. Confirm compatibility and redistribution
terms before scheduling a RAM trial. The [inquiry](zap-inquiry.md) is unsent.
