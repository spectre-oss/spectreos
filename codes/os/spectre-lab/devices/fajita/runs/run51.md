# Adreno 630 firmware visibility · #51 and #90

The [high-speed USB trial](run12.md) also tested the ordinary MSM firmware
lookup on the LMH Lab kernel. In private uboot.odzJbv4X the recorded
image digest matched build.2Bs8D7pi. All manifest entries verified.
The raw kernel matched platform-kernel/arch/arm64/boot/Image, the payload
matched lab.gz, and its cpio listing contained no firmware. FW_LOADER
and DRM_MSM were enabled with CONFIG_EXTRA_FIRMWARE empty.

Record 385 reported ENOENT for qcom/a630_sqe.fw. Record 386 confirmed the
Adreno request failed. The #39 op6t archive index lists three paths for
a630_zap.mbn and none for a630_sqe.fw or a630_gmu.bin. Index entries
are historical names. They establish neither local availability nor
compatibility with the connected phone.

The missing SQE blocks hardware submission and readback. GMU and ZAP
acceptance were not tested. See [the working boundaries](../HANDOFF.md)
and [inventory](../INVENTORY.md). Resume once original compatible firmware
is available to Lab through an authorized path. No extraction, mounting,
firmware replacement or reverse engineering was performed.
