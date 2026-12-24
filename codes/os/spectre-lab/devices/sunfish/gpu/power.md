# Sunfish #253 · Power ownership and startup failure

13 December 2026. **Neither path is ready for hardware.** See the
[route comparison](README.md) and [ZAP dependency](../gpu249.md).
The Linux base is 0e88e0c954f7946bd1a6ddda8c77bd9836a5ea6a with local
changes. All tests below ran offline.

## Normal GMU

The A618 SM7150 entry is GEN1 without the IFPC quirk. Linux selects
legacy HFI with ACTIVE idle level. After the graphics rail request,
a6xx_gmu_fw_start checks a6xx_sptprac_enable before starting HFI.
The latter previously logged a failed power-status poll and returned
success. The [driver](../../../../../kernel/drivers/gpu/drm/msm/adreno/a6xx_gmu.c)
now returns the poll result. A timeout reaches the existing resume
error path before HFI initialization. That path disables the GMU IRQ,
stops RPMh activity, disables clocks and releases runtime references.
Full rollback of hardware state and bandwidth votes remains unproven.

The helper is shared with other legacy GPUs. Callers that check its
result now see a timeout. No poll limit, register value, regulator or
thermal setting changed. The host fixture exercises the actual helper
and the startup function tail with simulated reads and calls. It does
not measure real elapsed time or exercise the full resume cleanup path.

From the workspace root run
`python3 codes/os/spectre-lab/gpu/tests/power.py codes/kernel/drivers/gpu/drm/msm/adreno/a6xx_gmu.c`.
The original failed on the first missing acknowledgment. The fix passed
ready, missing, partial, earlier rail error, firmware-managed idle and
nonlegacy cases under UBSan. Both simulated timeouts prevented HFI start.
A separate Lab-config ARM64 build compiled a6xx_gmu.o and adreno_gpu.o.
The serial boot image is unchanged.

## Experimental wrapper

In the [published Android kernel](https://android.googlesource.com/kernel/msm/+/c6d66c401d23a399a453b64824bb74945e4708d3/drivers/gpu/msm/)
adreno.h includes A618 in the A615 family and marks that family as
having the SPTPRAC power domain. adreno_a6xx_gmu.c gates the power-on
operation on an enabled GMU and that capability. The Android path
therefore provides no validated GMU-free sequence. Linux's explicit
wrapper resume/suspend SPTPRAC calls target A619 Holi. Extending that
condition to A618 without verifying ownership and rollback is unsupported.
The new return value alone cannot make this path viable.

## Thermal evidence

The serial DTB and separate #103 wrapper DTB both map gpuss0-thermal and
gpuss1-thermal passive trips to the GPU phandle. Both have 95000 m°C
passive and 110000 m°C critical trips with 2000 m°C hysteresis.
CONFIG_DEVFREQ_THERMAL is enabled. msm_gpu_devfreq.c attempts cooling
registration but can continue without it on registration error. Check
actual registration and cooling response independently before load.
Do not infer physical protection from the maps alone.

Private evidence in dist/os/spectre-lab/gmu253.K73GIKPp includes the
original function source, regression logs, object hashes, configuration,
thermal comparison and input hashes. No physical fault was induced.
No viable route was established for #254. The normal route still needs
a source-built GMU backend. Both routes require SQE and board-accepted ZAP.

## Runtime resume errors (#263)

The normal GMU resume path now checks both runtime PM requests before
setting clock rates. Linux pm_runtime_resume_and_get balances its own
failed request. A failed GX request therefore drops only the successful
GMU reference. Later clock failures retain the existing GX and GMU
cleanup order. The optional GX and A8xx skip conditions are unchanged.

Run from the workspace root with
`python3 codes/os/spectre-lab/gpu/tests/resume.py codes/kernel/drivers/gpu/drm/msm/adreno/a6xx_gmu.c`.
The original failed the first injected error. Seven UBSan cases passed
after the change, covering both failures, clock failure, normal and
already-active devices, missing GX and A8xx. The test extracts the
acquisition and cleanup code and simulates device references and clocks.
The ARM64 object built with LLVM and the unchanged #253 configuration.
Physical power transitions and firmware startup remain unverified.
