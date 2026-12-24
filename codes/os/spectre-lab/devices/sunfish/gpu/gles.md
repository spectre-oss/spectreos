# Sunfish offscreen GLES probe · #255 / T14 · 2026-12-13

This is a host build and negative-control test. Keep the executable off
the phone until prerequisites #52, #249, #252, #254, the candidate audit
and the bounded first-job review are satisfied. Opening a render node
can initialize the GPU. Running lab-gpu submits draws. No boot image is
created by these commands.

## Build inputs

[build-gles.sh](build-gles.sh) expects three archives under the short names
below and checks their full SHA-256 values before extraction.

| File | Source and build | Terms reviewed |
| --- | --- | --- |
| mesa.tar.xz | [Mesa 26.1.4](https://archive.mesa3d.org/mesa-26.1.4.tar.xz), [upstream digest](https://docs.mesa3d.org/relnotes/26.1.4.html). Meson builds only Freedreno for MSM, EGL, GBM and GLES with no LLVM or Vulkan. | Mostly MIT and related permissive notices, see docs/license.rst and individual files. |
| libdrm.tar.xz | [libdrm 2.4.134](https://dri.freedesktop.org/libdrm/libdrm-2.4.134.tar.xz). Meson builds generic DRM. Mesa supplies its own Freedreno winsys. | MIT-style permission in xf86drm.c, retain per-file and UAPI notices. |
| zlib.tar.gz | [zlib 1.3.2](https://www.zlib.net/fossils/zlib-1.3.2.tar.gz). Cross configure and make. | zlib license in zlib.h. |

libdrm and zlib digests came from the saved Nix fixed-output derivations.
No Mesa source patch is needed. The first build with zlib disabled failed
at freedreno_rd_output.h. The final recipe builds zlib before Mesa.
Local probe sources use GPL-3.0-only.

The Arch target packages are aarch64-linux-gnu-binutils 2.47-1 (GPL),
gcc 16.2.0-1 (GPL, runtime exceptions where applicable), glibc 2.44-1
(LGPL/GPL), linux-api-headers 7.0-1 (Linux UAPI terms). The installed
sysroot is /usr/aarch64-linux-gnu. Cross tools and sysroot were used
as installed. Their per-file SHA-256 list is toolchain.sha256, digest
`e375c7a6a6525ed28d6eb906381956d4bc12723a7787f8abaa5a93e4ea9f3393`.
Independent rebuilds of the toolchain and runtime libraries from their
packaging recipes and a full transitive license review remain open.
The build uses the same host Python modules as [#251](README.md),
Meson 1.12.1, Ninja 1.13.2 and pkgconf 3.0.11.

From the workspace root, set ARCHIVES to the directory containing the
three archives and use a fresh destination.

```bash
set -eu
gpu=codes/os/spectre-lab/gpu
out=$(mktemp -d)
bash "$gpu/tests/host.sh"
bash "$gpu/build-gles.sh" "$ARCHIVES" "$out/build"
python3 "$gpu/audit-runtime.py" "$out/build/root" dist/os/spectre-lab/ssh/serial/lab.cpio.gz
```

The last command checks ELF64 little-endian AArch64, interpreter, embedded
search paths, DT_NEEDED closure and exact archive contents. Exit 2 identifies
missing files. This is a necessary check only. Dynamic loading, individual symbol
resolution, source provenance and actual driver selection still
require separate verification. The staging tree is not an initramfs.

## What the tests measure

[query.c](query.c) requires exactly one render node and records the open,
DRM version and MSM GPU and chip IDs separately. [frames.c](frames.c)
uses that descriptor for GBM. Mesa 26.1.4 maps ID 618 to FD618 and
reports freedreno as its vendor. The probe requires that exact pair.
It uses a surfaceless ES 3 context, single-sample RGBA8 renderbuffer,
no blending or dithering, and bottom-left origin with 1024-byte stride.
For each draw, the client waits up to two seconds on a GL fence, then
reads back into a sentinel-filled buffer. This timeout only bounds the
requested GL wait. It cannot guarantee that other driver calls return.

On this host the missing path and simulated EACCES cases stopped before
DRM queries. Identity fixtures stopped on individual ioctl errors and
mismatches. Unknown identities, softpipe, swrast and llvmpipe were
rejected. The host test separately exercised the actual shaders on
llvmpipe. All 25 pixels per patch matched in each frame.

| Center | First frame RGBA | Second frame RGBA |
| --- | --- | --- |
| (128,96) | ff0000ff | 00ff00ff |
| (8,8) | 000000ff | 0000ffff |

Changing the corner of the interior patch to 7fff00ff failed, as did
restoring an exterior pixel to 000000ff on the second frame. A short
stride failed before indexing. UBSan reported no errors. Host software
results cannot establish an MSM submit, GPU fence, hardware rendering,
KMS presentation, thermal behavior, resume or recovery.

## Runtime gap

The staged AArch64 dependency set resolves 32 distinct library version
requirements. This checks named versions against providers, without
establishing every symbol or runtime behavior. Mesa's src/gbm/main/backend.c
selects a DRI backend dynamically, so the audit includes dri_gbm.so
as an additional root beyond the client's DT_NEEDED list.

The serial initramfs with SHA-256
`2ffe1cd40e53d065a300936245ddeb84420470e7aebd1cd5062c63989e84bdb2`
lacks all 13 files checked. These are the required paths for the reviewed
layout, pending a separate source-only candidate.

* /bin/lab-gpu
* /lib/ld-linux-aarch64.so.1, libc.so.6, libm.so.6, libstdc++.so.6 and libgcc_s.so.1 under /lib
* /usr/lib/gbm/dri_gbm.so
* libEGL.so.1, libGLESv2.so.2, libgbm.so.1, libgallium-26.1.4.so, libdrm.so.2 and libz.so.1 under /usr/lib

Run `python3 "$gpu/tests/runtime.py" "$out/build/root" dist/os/spectre-lab/ssh/serial/lab.cpio.gz`
to check expected exclusion and four negative controls on an x86-64 host.
The test rejects a missing GBM plugin, a host executable, an embedded
search path and a wrong interpreter. It only creates temporary host files.

## Reproduction record

The first two ARM builds agreed on the probe but differed on five
Mesa objects. Generated IR3 encoder and register headers differed in
ordering. Meson also passed the absolute temporary dependency directory
to the linker as a build-time runpath. The installed ELF lacked that
runpath but changing the directory still affected the linked files.

The recipe fixes PYTHONHASHSEED and SOURCE_DATE_EPOCH, removes -L
flags from temporary copies of the zlib and libdrm pkg-config metadata
and supplies the same directory through explicit cross linker arguments.
The original installed metadata and upstream sources are unchanged.

In the private directory dist/os/spectre-lab/gpu255.6iA3WLK8, repeat1
and repeat2 compiled independently with deterministic generator settings.
Editing the live script interrupted both after Mesa installation. The
first library trees are retained in prior-root. Reconfiguring Meson
with the corrected linker arguments, relinking and compiling the
clients separately yielded identical client and installed library
bytes across the two directories.

* lab-gpu SHA-256 `2210d3fc335faf867b37894f75442656e2c9f2709ecc6f83ce0df547b1e9b3bf`
* libgallium-26.1.4.so SHA-256 `7db1135b1c7c32ccf16cd447d2b041d0a31fdbb7d52712064c6584978edb5715`
* repeat1-audit.log and repeat2-audit.log SHA-256 `6bd34826a0d79ab7385180b7f38b6e2cf39086e80dc04f331951e7827d651cec`

The logs include each checked library digest and its required shared objects.
Reproducibility here is scoped to the pinned host inputs. The build host
had no Python lxml, so Mesa's optional XML schema checks were skipped.

An additional clean build in final/ ran the complete frozen recipe
without interruption. Its probe, installed usr/lib tree and runtime
audit output matched repeat1 byte for byte. All five runtime controls
and host GLES tests passed again. **T14 has host validation only.**
The serial baseline cannot execute this client. No ARM executable
was run and no hardware or firmware acceptance is inferred.

## Expanded readback check (#264)

The original two patches missed a stale red pixel at (128,192) on
frame 1. The updated client checks 64,384 of 65,536 RGBA pixels per
frame, including both patches. It uses window coordinates and an
integer triangle test independent of the shader. It excludes 1,152
pixels near the edges to avoid relying on rasterization tie rules.
The center samples still appear in the report.

The UBSan host run under software GL accepted both real shader outputs
and rejected a stale tip, an unread final pixel and inverted row order.
Restoring row order passed. Two client builds against the existing
final and repeat1 library trees produced identical ARM64 executables,
SHA-256 `6eac1d47d62a97a0e350421b401a0a3d2cf52328ed866f1813068c2aeef3a792`.
The original #255 outputs remain separate. The new trees are under
dist/os/spectre-lab/gpu264.btsDTIaR. Run the host command above and
`python3 codes/os/spectre-lab/gpu/tests/runtime.py dist/os/spectre-lab/gpu264.btsDTIaR/final dist/os/spectre-lab/ssh/serial/lab.cpio.gz`.
The runtime controls passed, including expected exclusion from the
serial image. No device run or physical presentation is claimed.
