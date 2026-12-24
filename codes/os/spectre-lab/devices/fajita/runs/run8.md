# Adreno 630 firmware-free diagnostic

Build with `make gpu-image`. This image uses the storage-disabled Lab profile
with 12 Mbps ACM. It asks the MSM driver for GPU ID and chip ID through
DRM_IOCTL_MSM_GET_PARAM on card0 and renderD128. It issues no GPU work.
The CPU-written KMS frames provide a separate display control.

## Source trace in the Lab kernel

Paths below are relative to the Fajita mainline checkout.

* arch/arm64/boot/dts/qcom/sdm845.dtsi identifies qcom,adreno-630.2.
  sdm845-oneplus-common.dtsi supplies the shared OnePlus ZAP firmware name
  qcom/sdm845/OnePlus/enchilada/a630_zap.mbn. Both strings are in fajita.dtb.
* Under drivers/gpu/drm/msm/adreno, a6xx_catalog.c revision 630 specifies
  a630_sqe.fw and a630_gmu.bin. adreno_gpu.h assigns them indices 0 and 1.
  adreno_gpu.c adreno_load_fw stops on the first error. adreno_device.c
  returns NULL before microcode load and GPU runtime enable on that error.
* a6xx_gpu.c subsequently checks SQE microcode and invokes ZAP initialization.
  adreno_gpu.c uses the DT firmware name when present. This trial never
  established whether GMU or ZAP would load. Neither was supplied.
* drivers/gpu/drm/msm/msm_drv.c msm_ioctl_get_param returns ENXIO when
  priv->gpu is absent. Existence of a render node alone cannot verify 3D.

## Hardware result

Private gpu.b4E8WiVH used boot image
`aad979d0d081b1016c21b8cd98e023b6a9dac0deacaf1efeaa411f17a47f459d`.
The first SQE request returned ENOENT at 0.969 s. Both nodes identified as
msm and both ID queries returned ENXIO on each node. The zero output fields
are placeholders on error. No hardware acceleration was demonstrated.
The current driver needs firmware unavailable in this Lab image. This test
does not establish whether independent libre implementations exist elsewhere.

Run `python3 -B verify_gpu.py RUN_DIRECTORY` to validate this negative control.

KMS A/B/A/B and restoration passed. The host received 32 snapshots through
record 503 over one link. The original Fastboot device returned on slot B
at 44.53 s. Mutating the captured render node name, errno or SQE file name
in memory caused the verifier to reject each case.
