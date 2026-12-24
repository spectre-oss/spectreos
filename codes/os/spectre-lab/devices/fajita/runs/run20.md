# Fajita #20 · Libre Adreno 630 investigation

> Archived firmware work. Follow the [current kernel driver scope](../HANDOFF.md).
> Replacement firmware and signing tasks are on hold. Keep the inquiry unsent.

## Source review, 13 December 2026

No qualifying firmware set was located in the published sources checked.
Task #20 was subsequently put on hold. See [the kernel trace](run8.md) for the first failure.

* [Mesa Freedreno](https://docs.mesa3d.org/drivers/freedreno.html) supports
  Adreno 6xx in userspace. That driver cannot supply the missing firmware
  needed before the Lab kernel exposes MSM 3D.
* The [linux-firmware manifest](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/refs/heads/main/WHENCE)
  lists a630_sqe.fw, a630_gmu.bin and a generic SDM845 a630_zap.mbn.
  The [tagged manifest](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/refs/tags/20250211/WHENCE)
  describes binary distribution. [Qualcomm terms, section 1.2](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/refs/tags/20250211/LICENSE.qcom)
  restrict redistribution to binary form. No corresponding buildable
  source for these executables was identified.
* The Fajita DTB specifies a OnePlus-specific ZAP path. The generic SDM845
  filename does not establish compatibility. The [OnePlus firmware package](https://pkgs.nura.eco/contents?arch=aarch64&branch=main&name=firmware-oneplus-sdm845&repo=postmarketos)
  lists an image, without establishing libre source or a reproducible build.
  The Lab driver calls qcom_pas_auth_and_reset after MDT loading. No evidence
  here establishes whether this phone would accept a source-built image.
* Searches for independent A630 SQE, GMU and ZAP implementations and the
  workspace review yielded no complete project meeting the no-RE constraint.
  No vendor GPU payload was downloaded, analyzed or booted for this trial.

To resume, verify source, modification and distribution rights, documented
builds and a supported device authorization path for the required executables.
Then verify GPU identity, submit two distinct hardware-rendered frames with
software fallback excluded, compare pixels and present via KMS. Do not count
the CPU control below toward that result.

## #23 · Physical buffer control

Build with `make prime-image`. The storage-disabled RAM image used the same
SpectreOS Lab kernel. Private trial prime.PWILSyIN, SHA-256
`eb0b5439ac10f62e260980ac475251ff9fe73f6632a68bd462daaf4e6a78fda8`.
A second build matched. The #8 image retained its original hash.

The new helper allocates two MSM GEM objects on renderD128, writes host-drawn
cards using CPU mappings and exports DMA-BUF descriptors. It imports them on
card0 and compares each visible row through a separate mapping before KMS.
Both 1080 × 2340 images matched, 5,054,400 pixels total. This checks buffer
contents before presentation. It does not sample the panel or run GPU jobs.
KMS readback alternated FB88/89 twice and confirmed restoration. Both MSM
ID queries on each node returned ENXIO after SQE lookup failed.

The host captured 32 snapshots through record 510 on one USB link. The
original Fastboot identity returned on slot B at 44.49 seconds. Run
`python3 -B verify_prime.py RUN_DIRECTORY` on private evidence. In-memory
changes to the pixel count, frame label, errno and framebuffer ID were each
rejected. This verifier expects 3D to be unavailable.
