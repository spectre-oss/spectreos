# Still-image and JPEG acceleration paths (#72)

Task 72 resolves still-image encoding and decoding APIs and hardware
dependencies for Fajita (OnePlus 6T, SDM845) against the pinned Lab
Linux v7.4-rc4 base (`a867c0a1f40f635433ebfba772234fd41462c753`) and
indexed downstream references (`context/linux-on-phone/op6t/op6t.index.jsonl.gz`).
No new physical hardware claim is added here.

## Upstream kernel and DT findings

Checked at commit `a867c0a1f40f635433ebfba772234fd41462c753`:

* `drivers/media/platform/qcom/` contains only `camss`, `iris` (no SDM845
  match) and `venus`. There is no upstream Qualcomm JPEG encoder or
  decoder driver.
* `arch/arm64/boot/dts/qcom/sdm845.dtsi`, `sdm845-oneplus-common.dtsi`
  and `sdm845-oneplus-fajita.dts` define only `venus: video-codec@aa00000`
  (`qcom,sdm845-venus-v2`) and `camss: camss@acb3000` (`qcom,sdm845-camss`).
  No JPEG, ICP, IPE or BPS DT nodes exist in the upstream tree.
* `drivers/clk/qcom/camcc-sdm845.c` and
  `include/dt-bindings/clock/qcom,camcc-sdm845.h` define
  `CAM_CC_JPEG_CLK` (62) and `CAM_CC_JPEG_CLK_SRC` (63), showing a
  camera-subsystem JPEG clock domain on SDM845 silicon without an
  upstream consumer driver.
* `drivers/media/platform/qcom/venus/vdec.c` and `venc.c` expose no
  `V4L2_PIX_FMT_JPEG` format. Although `venc.c` contains
  `HFI_PROPERTY_CONFIG_HEIC_FRAME_QUALITY` (`0x2006014`) gated on
  `HFI_RATE_CONTROL_CQ` (`0x1000008`), `venc_ctrls.c` caps
  `V4L2_CID_MPEG_VIDEO_BITRATE_MODE` at `V4L2_MPEG_VIDEO_BITRATE_MODE_CBR`
  (1, below `V4L2_MPEG_VIDEO_BITRATE_MODE_CQ` = 2) and SDM845 AR50 HFI v4
  in `hfi_platform_v4.c` declares `RATE_CONTROL_MODES` `0x1000001`–`0x1000005`
  (`HFI_RATE_CONTROL_OFF` through `HFI_RATE_CONTROL_CBR_CFR`), excluding
  `HFI_RATE_CONTROL_CQ`. Venus therefore provides elementary HEVC
  encode/decode only (still blocked on `FW-V` / #63), not a standalone
  HEIF/HEIC still-image or constant-quality API.
* `drivers/media/platform/qcom/camss/` captures raw Bayer and YUV frames
  via V4L2/Media Controller; it provides no JPEG or compressed still-image
  output and no Spectra 280 ICP/IPE/BPS ISP pipeline.

## Downstream index comparison

In `context/linux-on-phone/op6t/op6t.index.jsonl.gz`,
`op6t/files/android_kernel_oneplus_sdm845/drivers/media/platform/msm/camera/cam_jpeg/`
lists `jpeg_enc_hw` (`cam_jpeg_enc_hw_info_ver_4_2_0.h`) and
`jpeg_dma_hw` alongside `Documentation/devicetree/bindings/media/video/msm-cam-jpeg.txt`,
with no `jpeg_dec_hw` directory. Android `media_profiles` (`CODECS.md`)
declares `ImageEncoding` quality presets (95, 80, 70) and `ImageDecoding`
`memCap=20000000`, which are framework settings and do not identify a
mainline hardware engine.

## Format classification

| Format | Direction | Hardware engine / upstream API | Dependencies | Status |
| --- | --- | --- | --- | --- |
| JPEG | Encode | Silicon has camera JPEG clock (`CAM_CC_JPEG_CLK`) and downstream `cam_jpeg` `jpeg_enc_hw` v4.2.0; no upstream Linux driver or DT node in v7.4-rc4 | Unresolved upstream driver; software CPU encoding (`libjpeg` / GStreamer `jpegenc`) requires no firmware | Unresolved hardware path; software CPU only in Lab |
| JPEG | Decode | None in upstream Linux v7.4-rc4 or downstream `cam_jpeg` index | CPU software decoder (`libjpeg` / Skia / etc.) | Software CPU only; no hardware decoder established |
| RAW | Capture | `VIDEO_QCOM_CAMSS` (`qcom,sdm845-camss`), V4L2 capture + Media Controller | Sensor drivers (`#52`), `SDM_CAMCC_845`, no firmware required for RDI RAW capture | Hardware RAW10 RDI0 capture verified for D-PHY sensors (`run112.md`); IMX519 C-PHY pending (`#111`); ISP/DNG processing is software/userspace |
| PNG | Encode | None in upstream Linux v7.4-rc4 or SDM845 media engines | CPU software encoder | Software CPU only |
| PNG | Decode | None in upstream Linux v7.4-rc4 or SDM845 media engines | CPU software decoder | Software CPU only |
| BMP | Decode | None in upstream Linux v7.4-rc4 or SDM845 media engines | CPU software decoder | Software CPU only |
| GIF | Decode | None in upstream Linux v7.4-rc4 or SDM845 media engines | CPU software decoder | Software CPU only |
| WebP | Encode / Decode | None in upstream Linux v7.4-rc4 (`venus` exposes VP8/VP9 video M2M only, no still WebP container API) | CPU software codec | Software CPU only |
| HEIF / HEIC | Encode | No native HEIF/HEIC container API; `venus` HEVC V4L2 M2M encoder (`#70`) could encode single HEVC frames, but `HFI_RATE_CONTROL_CQ` / `HEIC_FRAME_QUALITY` is excluded on SDM845 HFI v4 | `FW-V` (`#63`) + `#70` for HEVC frame encode, plus userspace ISOBMFF/HEIF muxing | Unverified hardware HEVC assist (blocked on `#63`); software CPU fallback |
| HEIF / HEIC | Decode | No native HEIF/HEIC container API; `venus` HEVC V4L2 M2M decoder (`#65`) could decode single HEVC frames | `FW-V` (`#63`) + `#65` for HEVC frame decode, plus userspace ISOBMFF/HEIF demuxing | Unverified hardware HEVC assist (blocked on `#63`); software CPU fallback |

## Verification commands

```sh
git -C codes/kernel ls-tree --name-only a867c0a1f40f635433ebfba772234fd41462c753 drivers/media/platform/qcom/
git -C codes/kernel grep -in 'jpeg' a867c0a1f40f635433ebfba772234fd41462c753 -- arch/arm64/boot/dts/qcom/sdm845* drivers/media/platform/qcom/ drivers/clk/qcom/camcc-sdm845.c
git -C codes/kernel grep -n 'HFI_RATE_CONTROL_' a867c0a1f40f635433ebfba772234fd41462c753 -- drivers/media/platform/qcom/venus/hfi_helper.h
```
