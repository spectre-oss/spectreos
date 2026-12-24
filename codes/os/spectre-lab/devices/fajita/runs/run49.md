# Platform resources · #49

Regenerate [resources.tsv](resources.tsv) with pylibfdt from this directory
using `python3 -B platform_inventory.py "$W/fajita.dtb" > resources.tsv`
where W is the repository's dist/os/spectre-lab/fajita directory.
Indices are zero-based. Arguments are provider-specific cells. Both enabled
flags include ancestor status. A DT reference alone cannot prove probe success.

| Resource | References | Consumer enabled |
|---|---:|---:|
| Clocks | 273 | 102 |
| Power domains | 86 | 38 |
| IOMMUs | 43 | 18 |
| Supplies | 67 | 63 |
| Interconnect endpoints | 302 | 92 |
| CPU frequency domains | 8 | 8 |

The panel uses LDO14, panel-vci-3v3 and panel-vddi-poc. The GPU references
the SMMU at 5040000. UFS at 1d84000 remains disabled. The two groups of
four CPUs use domains 0 and 1 of 17d43000. All three passing [USB runs](run48.md)
logged CPUFreq HW registration failure. GCC reported pending synchronization
with that controller. See the #85 resolution below.

## Power comparison

The [direct suspend capture](run15.md) passed revalidation with 4415 ms
in suspend and 32 snapshots. CPU0 read 32.8 then 32.1 °C. In the
[early U-Boot display test](run47.md) CPU0 read 34.8 then 33.8 °C
across blank and restore. GPU and memory readings were present in both.
These are independent samples under different loads. The USB baseline
logged menu idle, PSCI OSI topology and step_wise and power_allocator
registration. Thermal control and alarm wake through
early U-Boot still require a dedicated RAM run before enabling more clients.

## #85 resolved in the Lab platform profile

SDM845 routes the CPUFreq interrupts through lmh_cluster0 and lmh_cluster1
in sdm845.dtsi. qcom_cpufreq_hw_lmh_init propagates unresolved IRQ provider
errors. The failed baseline omitted QCOM_LMH. The exact errno was not logged.
Run `bash platform-kernel.sh` then `bash uboot-image.sh --usb-platform`.
The build checks that CONFIG_QCOM_LMH=y is the only config change.
Use this profile for platform work. The original USB baseline stays separate.

Build build.Czy0f8rz, boot.img SHA-256
`56f3b152a3d1ac5e109700ccd7a0fc8751faa911aaef49b10f06488e557c752a`
passed both EL1 offsets and storage checks. Private RAM run uboot.dnHKqnrF
passed verify_platform.py and verify_export.py with 39 pairs through record
608 and original Fastboot B at 56.98 s. The registration and OPP errors cleared.
Three samples six seconds apart reported qcom-cpufreq-hw on CPUs 0–3
at 1766400 kHz and 4–7 at 2649600 kHz. Both stayed at their policy maxima.
All eight state1 residency counters advanced. Each sample had 23 temperature
readings. Frequency transitions, thermal mitigation and suspend wake on
this kernel remain unverified. No governor or thermal settings were forced.

## Faster U-Boot iteration · #86

The previous clean #85 build took 12.851 s. Seeding the early U-Boot object
cache took 13.816 s and reuse took 3.555 s. All three images matched.
With the changed #87 payload the warm build took 5.737 s and the clean
build took 17.661 s. All eight manifest entries matched. These are local
wall times for individual builds. The physical recovery cycle still takes
about a minute. Prepare the next offline test while capturing the current run.

[uboot-image.sh](uboot-image.sh) keys the seed on revision, build scripts,
patch, includes and cross compiler version. On reuse it verifies the copied
files, regenerates the payload header and runs make again. Use
`CLEAN=1 bash uboot-image.sh --usb-platform` for an independent rebuild,
especially after host tool changes. Keep the two EL1 simulations and
device identity checks. The relocated experiment never uses this cache.

## Controlled scaling · #87

The current --usb-platform profile extends #85. [platform-sample.sh](platform-sample.sh)
lowers one policy maximum to its minimum for one second, restores the old
maximum and repeats on the other cluster. It leaves schedutil and all
thermal settings alone. The older #85 profile sampled frequencies passively.

Build build.HtytlUAr, SHA-256
`a459f85f46701ee50608e816fe6c9b05bbe3545eb18398e7f55696f5e6bcf161`,
passed both EL1 simulations. Run uboot.7WGGymCA passed
`python3 -B verify_platform.py RUN_DIRECTORY --scaling` and verify_export.py
with 39 pairs, records 0–642 and original Fastboot B at 56.89 s.

| Policy | Before → limited → restored in kHz | Transition counter | Cooling state / max |
|---|---|---|---|
| 0 | 1766400 → 300000 → 1766400 | 42 → 43 → 57 | 0 / 17 |
| 4 | 2649600 → 825600 → 2649600 | 52 → 53 → 61 | 0 / 23 |

All eight CPU thermal zones reported enabled with step_wise. This checks
control registration and policy response. No overtemperature event was induced.

## Suspend-to-idle through early U-Boot · #88

`bash uboot-image.sh --sleep` uses the #15 sleep binary and frames with
the LMH kernel. Build build.E7xb0wE0, SHA-256
`43636ae3cde4d864d9fd867d9db9a5697c734f41e42e7680943cc574a1a11858`,
passed both EL1 checks. Private uboot.TWJGpMuq passed verify_uboot.py and
`verify_link.py --suspend RUN_DIRECTORY`. The alarm fired after 4602 ms
of suspend versus 4415 ms in #15. CPU0 read 34.1 → 35.4 → 33.8 °C
before blank, at blank and after wake. GPU top and bottom ended at
33.8 and 33.5 °C. Memory stayed at 33.9 °C. KMS reported FB86 restored.
Two full-speed connections delivered 32 cumulative snapshots through
record 509. Original Fastboot B returned at 61.21 s. This verifies
suspend-to-idle and software display state. Deep sleep was not tested.

## Ramdisk-only edits and disk pressure · #93

[uboot-ramdisk.sh](uboot-ramdisk.sh) is sourced on every build. Changes
there generate a new payload header without invalidating the entire object
cache. Initially warm builds still copied 371 MB to disk each, taking
24.066 s under heavy I/O pressure compared with 26.381 s cold.
When /tmp is tmpfs with over 1 GiB free, warm builds now copy the verified
objects to private scratch space there. Only .config, u-boot and
u-boot-nodtb.bin are retained under the run's src directory (4.2 MB).
Set DISK_BUILD=1 for the complete on-disk tree or CLEAN=1 to bypass reuse.

A fresh observation build took 26.477 s. Warm high-speed and observation
builds took 10.029 s and 7.500 s respectively. Both manifests matched the
corresponding full builds. The reduced build.ncsdDz8B passed both EL1
checks. Timings vary with disk contention.
