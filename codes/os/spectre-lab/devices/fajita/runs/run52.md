# Camera and Venus preflight · #52, #92 and #63

The [USB observation build](run12.md) checked media prerequisites in the
same RAM boot without opening camera devices or reading phone storage.
In uboot.KmYSOF8p records 445–449 showed CAMSS disabled, CCI okay,
Venus disabled and zero entries in video4linux and media. These are early
samples. The actual LMH config excludes MEDIA_SUPPORT and I2C_QCOM_CCI.
An enabled CCI node alone cannot probe sensors.

## Camera paths

Pinned sdm845-oneplus-common.dtsi lines 449–461 contain comments only.
The [board tree](../BOARD.md) and [inventory](../INVENTORY.md) distinguish
these leads from working endpoints. The pinned media drivers and bindings
lack matching sensor models. CAMSS itself has an SDM845 match.

| Candidate | Bus and address | Historical route from 05-camera-setup.md |
|---|---|---|
| IMX371 front | CCI0 0x10 | CSIPHY2, further links selected on demand |
| IMX376K rear secondary | CCI1 0x10 | IMX376 → CSIPHY1 → CSID0 → VFE0 RDI0. Verify K variant |
| IMX519 rear main | CCI0 0x1a | No validated route. Old report also names IMX363 |

LC898217XC at CCI0 0x72 and CCI1 0x74, SA3103 at CCI1 0x0d and the
PMI8998 flash channels have no verified per-module assignment in this test.
No lens, flash or stream was activated. Require a checked frame per sensor.

## Retrieve source selectively

The local context/linux-on-phone/op6t/op6t.index.jsonl.gz lists these
op6t.zip entries under `op6t/spectreos/apps/linux/`. CRC32 values identify
archive entries for comparison only. The files are not in the reference copy.

| Relative path | Bytes | CRC32 |
|---|---:|---|
| drivers/media/i2c/imx371.c | 39113 | 0a44dbf9 |
| drivers/media/i2c/imx376.c | 42069 | 733457c4 |
| drivers/media/i2c/imx519.c | 54285 | 3af54603 |
| drivers/media/i2c/lc898217xc.c | 6163 | 90b32196 |
| arch/arm64/boot/dts/qcom/sdm845-oneplus-common.dtsi | 29633 | 785dc4e5 |
| arch/arm64/boot/dts/qcom/sdm845-oneplus-fajita.dts | 2427 | 4432d1b1 |

Compare the alternative `op6t/spectreos/pkgbuilds/linux/linux-sdm845/src/linux/drivers/media/i2c/imx376.c`
(42180 bytes, 5eb14a5b) before selecting a revision. Review licenses,
provenance, endpoints, clocks and rails before porting from ignored context.
The index alone cannot establish differences in behavior.

## Venus

The board requests `qcom/sdm845/OnePlus/enchilada/venus.mbn`. The #39
list instead names `qcom/sdm845/oneplus6/venus.mbn`. No firmware is in
the tested cpio or built into the kernel. No firmware request or rejection
is inferred for the disabled Venus node. No V4L2 queues were available.
All eight [HFI directions](../CODECS.md) remain unverified. These cover
H.264, HEVC and VP8 in both directions plus VP9 and MPEG-2 decode.
Require an authorized original firmware path, an isolated media-enabled
kernel and successful queue enumeration before hardware stream tests.

## Fajita downstream routing

The pinned [Fajita camera nodes](https://github.com/LineageOS/android_kernel_oneplus_sdm845/blob/228c16bfcd256a546e3fde375215f6072135588f/arch/arm64/boot/dts/qcom/fajita.dtsi#L2012-L2165) give a more
specific routing map. Rear 0 uses CCI0, CSIPHY0, actuator 0, OIS 0 and
rear EEPROM 0. Rear 1 uses CCI1, CSIPHY1, actuator 1 and rear EEPROM 1.
Both reference the rear flash. Front 0 uses CCI0, CSIPHY2 and front
EEPROM 0. The slot numbers do not independently establish sensor models,
lane wiring for a port or successful streaming. See [source provenance](run58.md).

[Driver integration](run100.md) and [CCI probe ordering](run101.md)
now pass registration in RAM. The downloaded IMX376 source matches
the pkgbuilds entry. Physical endpoints remain disabled.
