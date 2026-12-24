# Sunfish GPU startup diagnostics · #250 and #253

2026-12-13. See the [test plan](../gpu-plan.txt) and
[ZAP review](../gpu249.md). No accelerated job demonstrated.

## What was observed

In the previous #246 continuous recording, the kernel added 5000000.gpu
to IOMMU group 0, reported dummy vdd and vddcx regulators, then bound
the GPU at 3.959890 s. At 3.972408 s the direct qcom/a630_sqe.fw
request failed with -2 (ENOENT). At 3.972416 s adreno_request_fw
reported exhausted lookup. The same pair recurred at about 9.30 and
9.46 s. This identifies a failed firmware request before authenticated
GPU startup. It does not identify a calling process or prove every
lookup returned the same error. No live Android RAM was sampled.

## Android and Lab call paths

The [Android MSM source](https://android.googlesource.com/kernel/msm/+/c6d66c401d23a399a453b64824bb74945e4708d3/drivers/gpu/msm/)
is a reference checkout. The installed Android kernel revision is
unverified. In adreno-gpulist.h the A618 entry selects a630_sqe.fw,
a618_gmu.bin and a615_zap. In adreno_a6xx.c, a6xx_microcode_read
requests SQE and calls the enabled GMU firmware loader. The separate
a6xx_microcode_load requests the ZAP subsystem when the MMU is secured
and the handle is absent. arch/arm64/boot/dts/qcom/sdmmagpie-gpu.dtsi
binds qcom,pil-tz-generic with PAS 13. drivers/soc/qcom/subsys-pil-tz.c
implements pil_boot and pil_auth_and_reset handling. These GPL kernel
interfaces do not provide the executable source or signing rights.

[Linux MSM](../../../../../kernel/drivers/gpu/drm/msm/msm_drv.c) at
0e88e0c954f7946bd1a6ddda8c77bd9836a5ea6a with local changes calls
load_gpu from msm_open. adreno_load_gpu returns NULL on firmware failure
before runtime power and hardware initialization. msm_open returns
context_init's result. An open can succeed while a valid MSM_GET_PARAM
returns ENXIO for a missing GPU. The normal SM7150 catalog here selects
a630_gmu.bin, distinct from Android's name. Do not substitute binaries.

The [driver](../../../../../kernel/drivers/gpu/drm/msm/adreno/adreno_gpu.c)
now records each preferred, legacy and helper errno on exhausted initial
lookup. This preserves existing fallback, caching and final ENOENT.
The earlier CPU image does not include this change. A separate ARM64
object compiled against a copy of the Lab build with matching config.
The name-only loader harness checks eleven original cases and a mixed
EACCES, ENOENT, ETIMEDOUT case. No firmware is executed.

## Query-only host build

From the repository root, using native and cross Linux UAPI headers,
GCC and the ARM64 static C library, run the following host checks.

```sh
set -eu
out=$(mktemp -d)
gpu=codes/os/spectre-lab/gpu
cc -Wall -Wextra -Werror -fsanitize=undefined -fno-sanitize-recover=all "$gpu/tests/query.c" -o "$out/test"
"$out/test"
aarch64-linux-gnu-gcc -static -Os -Wall -Wextra -Werror "$gpu/query.c" -o "$out/query"
readelf -h -l "$out/query"
python3 codes/os/spectre-nix/devices/pixel-4a/firmware/gmu/test-adreno-loader.py codes/kernel
```

Seven simulated identity paths passed, including failure and mismatch
at each of three calls. The executable is static AArch64. It requires a
single render node, records monotonic time and errno, checks msm, 618
and 0x06010800 and never submits work. Opening can trigger initialization.
Keep offline until #52 and the probe review pass. Discovery and open
errors have yet to be verified on device. No #250 pass or recovery claim.

## #253 · Neither power path is ready

* Normal A618 is GEN1. a6xx_gmu.c selects legacy HFI. In a6xx_hfi.c
  a6xx_hfi_start_v1 checks INIT, FW_VERSION, PERF_TABLE and BW_TABLE
  in order, then sends TEST without checking its result. The host
  endpoint in [gmu](../../../../spectre-nix/devices/pixel-4a/firmware/gmu/)
  models the matching IDs 0, 1, 4, 3 and 5, sequence-tagged acknowledgments
  and backend errors. The A618 bandwidth builder has one DDR off entry
  and fixed CNOC votes. Linux must still manage workload bandwidth.
  The SoC lists 180–825 MHz OPPs, subject to binning. The model cannot
  prove hardware votes, GMU boot, idle transitions or fault interrupts.
* The wrapper overlay delegates CX/GFX votes to RPMh through GPUCC,
  assigns the GFX domain and core clock to the GPU, and retains the
  interconnect paths. a6xx_pm_resume requests an OPP, takes GMU and
  GX runtime references, verifies the rate around bulk clock enable
  and resumes devfreq. Suspend drains traffic and releases resources.
  The wrapper marks manual SPTPRAC control, but the explicit enable
  and disable in these callbacks are gated on A619 Holi. A618 ownership
  must be established before considering a hardware test. Do not infer
  safe sequencing from two identical DTB builds.
* Both paths still require SQE and ZAP. Keep thermal protection enabled.
  No GPU cooling response, idle return, fault recovery or balanced
  physical votes have been measured. #254 remains gated.

## #251 · T07 and T10 · host assembler

Use the [Mesa 26.1.4 archive](https://archive.mesa3d.org/mesa-26.1.4.tar.xz)
with the [published SHA-256](https://docs.mesa3d.org/relnotes/26.1.4.html).
[build-assembler.sh](build-assembler.sh) verifies the archive, omits
prebuilt .fw files and builds only the assembler target and dependencies
with no Meson downloads. The QRisc assembler in src/freedreno/qrisc
uses MIT terms (SPDX or full permission notices). One Meson path edit is described below.
This is a local tool build, with no redistribution of linked libraries.

Host tools were GCC 16.2.1, Meson 1.12.1, Ninja 1.13.2, Bison 3.8.2,
Flex 2.7.15 and Python 3.14.10 with Mako 1.3.12, MarkupSafe 3.0.3,
packaging 26.2 and PyYAML 6.0.3. The host used the saved #95
environment's Nix Python package directories on PYTHONPATH. From
the workspace root with these dependencies and the archive available,
set MESA_ARCHIVE to its absolute path and run the following.

```bash
set -eu
out=$(mktemp -d)
for build in first second; do
    bash codes/os/spectre-lab/gpu/build-assembler.sh "$MESA_ARCHIVE" "$out/$build"
done
cmp "$out"/{first,second}/build/src/freedreno/qrisc/qrisc-asm
```

The first two builds reproduced all six outputs and both project
arrays, but their host executables differed. The generated encode.h
ordered field evaluation differently. The recipe now fixes the Python
hash seed for build-time generators. Earlier runs remain archived.

The next pair matched encode.h but retained different absolute paths
in the RNN default search directory. The sole upstream modification
removes the temporary source directory from rnn_path in
src/freedreno/meson.build. The install default stays intact. The verifier
uses RNN_PATH pointing to that build's own source registers. No assembly,
firmware or driver semantics were edited for this comparison.

**T07 and T10 PASS** for the last two independent builds on this host.
Both produced identical encode.h and qrisc-asm with executable SHA-256
`6cbd53b48040607f5b1113555b1899706f3c5cc6b5972c00dcaa8c5b47f276a3`.
Both verified the boot, packet, KGSL packet, KGSL lock, KGSL register
list and mainline packet outputs (48, 424, 540, 716, 736, 1004 bytes)
and both embedded project arrays. No device installation or SQE
engine completeness claim. Private evidence is in
dist/os/spectre-lab/gpu-run.HsBR3TvA, attempts asm1 through asm6.

See the [ARM64 GLES build and host controls](gles.md) for #255.

## Separating earlier SMMU faults from the first SQE error

For [trace.py](trace.py), pass the exact serial DTB and a single private
kernel.kmsg from lab-logs using Python with libfdt. The parser emits
only counts, first sequence numbers and times, stream IDs and error
codes. Check the recording's saved SHA256SUMS against the matching
build first. Run tests/trace.py with the same DTB for synthetic controls.

The #246 until-reset capture matched the baseline manifest and had zero
internal sequence gaps. It includes ten context faults starting at
0.426962 s on the apps SMMU (15000000). Four carry SID 0x800 and six
carry 0xc40. Both match display-subsystem@ae00000's SID 0x800 and
mask 0x440. Adreno uses the separate 5040000 SMMU with SID 0.
The compiled GPU specifier has one argument and a trailing zero cell.
The match is consistent with the display stream and does not establish
the underlying cause. Do not ignore new faults on subsequent runs.
Two warning records also precede GPU binding at 3.959890 s. The first
direct SQE error follows at 3.972408 s. All three direct SQE failures
are followed by exhausted lookup in this recording.

References in the local kernel are arch/arm64/boot/dts/qcom/sm7150.dtsi
(GPU, adreno_smmu and mdss), drivers/iommu/arm/arm-smmu/arm-smmu.h
(ARM_SMMU_CBFRSYNRA_SID), and arm-smmu.c (arm_smmu_find_sme).
Only the first fault per category appears in the summary. Retain the
private recording to investigate individual events. Missing events are
inconclusive. In particular, rate limiting can suppress kernel messages.
