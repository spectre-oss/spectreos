# Sunfish GMU replacement firmware

## Public SDMMAGPIE GFX3D clock evidence, 2026-12-06

The public, GPL-2.0-only Android kernel checkout from
`https://android.googlesource.com/kernel/msm`, at commit
`c6d66c401d23a399a453b64824bb74945e4708d3`, contains
`drivers/clk/qcom/gpucc-sdmmagpie.c` and
`include/dt-bindings/clock/qcom,gpucc-sdmmagpie.h`. This is a lawful source
for a GPL kernel port; it is not a modem or GPU firmware image. The source
defines `GPU_CC_GX_GFX3D_CLK` as clock ID 17, its RCG source as ID 18,
the source command register at GPUCC offset `0x101c`, and the branch
enable/halt register at `0x1054`. It names a `crc_div` parent, itself a
fixed-factor child of `gpu_cc_pll0_out_even`, for the 180 through 825 MHz
frequency table. The clock driver obtains a `vdd_gfx` regulator and marks
its handoff as skipped to avoid turning the rail on during registration.

The checked-in SM7150 GPUCC driver is the SC7180 fallback. It exposes
neither GPU PLL0, `crc_div`, nor the GFX3D branch; its existing PLL1 is
configured for 360 MHz GMU use. Therefore adding only a `0x1054` branch
to the current driver would leave the parent and voltage sequencing
undefined. A proper host-owned GPU clock path needs the SDMMAGPIE PLL0,
post-divider, RCG, branch and GX voltage/power-domain integration ported
as a unit, with separate SM7150 bindings so SC7180 users keep their current
clock IDs. After host build and static DT validation, test the clock path
with an opt-in kernel while retaining a known-good Android recovery slot;
only then select the firmware-free GMU wrapper. This is a source-derived
implementation route, not a successful phone test or a GMU replacement.

The Pixel was not visible over USB during this source review. No phone
image was booted or flashed for this step.

Further kernel review found a concrete power prerequisite. The existing
`gx_gdsc` in `gpucc-sc7180.c` uses `gdsc_gx_do_nothing_enable`, whose
implementation enables `sc->rsupply` only when the GDSC has a named
regulator supply. This GDSC currently has no `.supply` field and the
SM7150 GPUCC node has no `vdd-gfx-supply` or parent `power-domains` entry.
The checked-in `rpmhpd.c` does expose `RPMHPD_GFX` for SM7150 with resource
name `gfx.lvl`, matching the Sunfish PMIC DTS's S2 comment. The GDSC
registration code would attach both CX and GX to a single GPUCC parent
domain. A one-parent `RPMHPD_GFX` overlay would thus put CX under GFX,
the wrong topology. The opt-in port now selects a separate RPMh parent
for each GDSC: CX to `RPMHPD_CX` and GX to `RPMHPD_GFX`. Before exposing
the GX clock to the GPU, the port must test those votes and check their
voltage/frequency ordering. Otherwise a working PLL and branch could
clock an unpowered GPU. This finding changes the implementation order:
resolve the GFX supply binding and power-domain vote before adding an
active GFX3D clock consumer. The new clock path has not been enabled.

The mainline GPUCC binding now explicitly accepts the existing
`"qcom,sm7150-gpucc", "qcom,sc7180-gpucc"` compatible pair. This corrects
the schema without changing the booting device tree or its clock driver.
`git diff --check` passes. `make dt_binding_check` could not run because
`dt-doc-validate` from Python `dtschema` is absent on this host; schema
validation remains open.

An opt-in `sm7150-google-sunfish-gfx-parent.dtso` now supplies two named
RPMh domains to GPUCC; the installed Sunfish DTS is unchanged. With an out-of-tree
arm64 `defconfig` build, the kernel's DTC compiled both overlay and base
DTB. The base was rebuilt with `DTC_FLAGS=-@` so `fdtoverlay` could resolve
labels. Applying the overlay succeeded. Decompiling both DTBs and diffing
them showed only the intended power properties: GPUCC gained
`power-domains = <0x36 0x00 0x36 0x03>` and
`power-domain-names = "cx", "gfx"`, where `0x36` is the base DTB's
`rpmhpd` phandle, `0x00` is `RPMHPD_CX`, and `0x03` is `RPMHPD_GFX`.
The GPU node gained `power-domains = <0x36 0x03>` as well.
This verifies the overlay's static
effect only. No RPMh vote, power transition, or GPU behavior has been
tested on the phone.
The host build used
`make O=/tmp/sunfish-gfx-overlay-build ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- defconfig`,
then the `qcom/sm7150-google-sunfish-gfx-parent.dtbo` and
`qcom/sm7150-google-sunfish.dtb` targets (the latter with `DTC_FLAGS=-@`).
The overlay is deliberately absent from the default DTB Makefile list.
The opt-in SM7150 descriptor has separate CX and GX GDSC instances, with
parent indices 0 and 1. `gdsc_register()` now supports a per-GDSC parent
index instead of wiring each child to the entire parent list. Both
`gdsc.o` and `gpucc-sc7180.o` cross-compiled for AArch64, and the revised
overlay compiled and applied. There is still no device power-vote evidence.
The GPU's existing OPP table has `opp-level` values, and the checked-in
OPP core calls `dev_pm_domain_set_performance_state()` before raising a
clock frequency. The RPMh GFX domain otherwise powers on at only its
minimum nonzero corner. The opt-in overlay therefore attaches the GPU
device itself to `RPMHPD_GFX`, so its OPP votes can request the necessary
corner before a GFX3D rate increase. This source ordering has not been
measured on the Pixel; the overlay must not be used as evidence that the
rail actually reached the requested level.
The opt-in A618 wrapper resume path now refuses to set an OPP unless the
GPU device is attached to the SM7150 RPMh GFX domain. The driver object
cross-compiles with `W=1`. This guards against enabling a high GFX3D
clock while the GFX parent has only its minimum power-on vote. The test
still needs a direct RPMh vote trace and a recovery check on hardware.
With `CONFIG_SM_GPUCC_7150_GFX=y`, the GPUCC probe now checks that the
node has exactly two power-domain entries named `cx` and `gfx` in that
order, both from the SM7150 RPMh provider with IDs `RPMHPD_CX` and
`RPMHPD_GFX`, before configuring the PLLs. This prevents the opt-in driver from
starting against the normal single/absent-parent DTS. The revised GPUCC
and GDSC objects compile for AArch64, and the GPUCC object passes `W=1`.
The binding now describes the
two-domain SM7150 variant; `dt_binding_check` remains unavailable because
`dtschema` is absent locally.

## Opt-in SM7150 GPUCC clock port, 2026-12-06

The checked-in kernel now has `CONFIG_SM_GPUCC_7150_GFX`, disabled by
default and requiring the existing SC7180 GPUCC driver built in. When
enabled on an SM7150 GPUCC node, that driver registers a separate clock
descriptor retaining IDs 0–7 and adding PLL0, its even post-divider,
the GFX3D RCG and branch at IDs 8–11. The register offsets, divider
table and frequency list follow the public GPL SDMMAGPIE source identified
above. Existing SC7180 nodes retain their descriptor. This prepares a
host-owned clock path but does not attach it to the GPU or select the
GMU wrapper. The optional GFX parent overlay is still separate.

An AArch64 object build of `drivers/clk/qcom/gpucc-sc7180.o` passed with
`CONFIG_SM_GPUCC_7150_GFX=y`, then passed again with that option disabled.
The build used a disposable `/tmp/sunfish-gfx-overlay-build` output tree
and the local `/tmp/sunfish-llvm-tools/usr/bin/bc`; the host's default
PATH has no `bc`. Neither build validates the electrical clock sequence.
The new path still needs a bound GFX parent domain, a tested clock-rate
transition and an on-device power/clock trace before a GPU consumer is
enabled. No phone image was booted or flashed for this change.

A direct comparison of the public downstream `clk-rcg2.c` and this
kernel's implementation exposed a rate-change gap: downstream
`FORCE_ENABLE_RCG` prepares both the old and new parent sources and
asserts `CMD_ROOT_EN` while reconfiguring the GFX3D RCG. The baseline
mainline `clk_rcg2_ops` configures the RCG without that protection.
Mainline `clk_rcg2_shared_ops` does assert `CMD_ROOT_EN` around an active
rate change, but parks the source at initialization and when disabled;
it is not a drop-in equivalent to the downstream flag.

The kernel now has a dedicated `clk_rcg2_force_ops` for the opt-in SM7150
GFX3D source. Its rate-change path acquires the old and new parent clocks,
prepares both, asserts `CMD_ROOT_EN`, configures the RCG, clears the force
bit, and releases the temporary parent references. If the force bit
cannot be cleared, it deliberately leaves those parent clocks enabled
and reports the error rather than disabling a possibly still-forced
source. The dedicated enable/disable operations also set/clear the force
bit. Both the common RCG object and GPUCC object cross-compiled for
AArch64 with the option enabled; the default-disabled GPUCC object also
cross-compiled. This is source and compile evidence only. No fault
injection or on-device rate transition has verified error recovery, and
the CCF's parent-rate ordering still needs review before use on hardware.

That CCF review found a concrete ordering issue and changed the port:
`clk_change_rate()` updates its logical parent before calling
`set_rate_and_parent()`. The protected RCG operation now reads the actual
hardware mux selector to identify the old source, while the callback's
requested frequency identifies the new source. The GFX3D clock also uses
`CLK_OPS_PARENT_ENABLE`, so CCF holds old and new parents across a
reparent operation. Both modified clock objects compile for AArch64.
The same CCF function ignores provider `set_rate()` return values and
recalculates the clock after the callback, so a caller's successful
`clk_set_rate()` result alone cannot prove this hardware transition.
The device test must inspect the clock's readback rate and trace/error
output, including a failed-transition case. The dedicated operation now
logs any transition failure because the CCF caller may report success;
its AArch64 object rebuild passed. No such device test has run yet.

The mainline A6xx wrapper resume path previously ignored the return from
`dev_pm_opp_set_opp()` before powering GX and enabling GPU clocks. It now
stops on an OPP failure and invokes the existing OPP-clear cleanup path.
For the opt-in A618 wrapper path it also checks the core clock's reported
rate against the selected OPP and aborts on mismatch. `a6xx_gpu.o`
cross-compiled for AArch64 with `W=1`. This catches OPP errors and some
swallowed provider failures. `clk_get_rate()` is still a CCF readback,
not an electrical frequency measurement; a matching value alone does
not establish safe hardware sequencing. The physical Pixel test still
needs power-vote and clock trace evidence.

A broader host build linked `drivers/clk/qcom/built-in.a` with the opt-in
clock configuration enabled and linked the complete DRM/MSM driver as
`drivers/gpu/drm/msm/msm.o`. Both targets passed with the AArch64 GNU
toolchain in the disposable `/tmp/sunfish-gfx-overlay-build` tree. This
catches more source integration errors than the individual object builds;
it is not a full kernel, module modpost, DT schema, or phone boot test.

The subsequent full arm64 `Image` build passed with
`CONFIG_SC_GPUCC_7180=y`, `CONFIG_SM_GPUCC_7150_GFX=y`, and
`CONFIG_DRM_MSM=m`. The first link attempt ran out of space on `/tmp`;
the disposable output tree was copied to
`dist/os/build/sunfish-gfx-check`, its `/tmp` copy was removed, and the
link completed there. The 42 MiB Image has SHA-256
`aa0e61e11ba1bb47caca86b65a73cb39431a2a0890c7adff482848abd1c8b839`.
`vmlinux.unstripped` contains `clk_rcg2_force_ops`,
`gpu_cc_sm7150_desc`, and `gpu_cc_gx_gfx3d_clk_src`. DRM/MSM linked as
`msm.o` but was configured as a module, so this is not a built and
installed GPU module. The Image has not been packaged, booted, or
validated on the Pixel; the normal Sunfish DTB still lacks the opt-in
power overlay and GPU clock consumer.

A direct `msm.ko` target reached `modpost` but could not resolve DRM
symbols supplied by other configured modules. The complete `modules`
target was then started to check them together. This broad configuration
enables 1,591 modules and the build was stopped while compiling unrelated
drivers; no module link result is claimed. The next module check should
use a focused Sunfish configuration that retains the required DRM module
dependencies, followed by `modpost` and a physical boot test.

A separate built-in integration build then passed. Its Kconfig has
`CONFIG_DRM=y`, `CONFIG_DRM_MSM=y`, `CONFIG_QCOM_LLCC=y`,
`CONFIG_QCOM_OCMEM=y`, and `CONFIG_SM_GPUCC_7150_GFX=y`; this places
MSM DRM and its required Qualcomm dependencies in the linked arm64
`Image`. The resulting Image at `dist/os/build/sunfish-gfx-builtin-check`
has SHA-256
`22d06f186a05adb56dbd95e0d31a75aaff0f27a05f5d34d9501503741ffc545f`.
The linked `vmlinux.unstripped` contains `a6xx_gpu_init`,
`msm_gpu_init`, `clk_rcg2_force_ops`, and `gpu_cc_sm7150_desc`.
This verifies source and link integration only. The image is not the
normal Sunfish deployment configuration, has not been booted, and does
not resolve GMU/SQE/ZAP firmware or the other proprietary dependencies.
The earlier `sunfish-gfx-check` output was removed after this stronger
built-in build completed, freeing about 2.2 GiB; its hash and test result
remain recorded above.

Driver-consumer review found that adding `core` to the current GPU node
is not an isolated clock test. `msm_gpu_init()` acquires all GPU clocks
with `devm_clk_bulk_get_all()`, and the A6xx bring-up enables that group.
The legacy GMU path does not choose a core clock for OPP handling, while
the GMU-wrapper path does. Therefore a `core` property on the normal GMU
node could make the GFX3D branch active in an unverified legacy startup
sequence. Keep the GPU clock property out of the default and parent-only
overlay until an explicit wrapper or diagnostic path controls ordering.

A separate opt-in overlay now provides that explicit wrapper selection:
`arch/arm64/boot/dts/qcom/sm7150-google-sunfish-gfx-wrapper.dtso`.
It gives GPUCC distinct RPMh CX and GFX parent domains, attaches the GPU
OPP device to RPMh GFX, supplies `GPU_CC_GX_GFX3D_CLK` as the GPU's `core`
clock, and changes the GMU node to `qcom,adreno-gmu-wrapper`. It is not in
the normal DTB Makefile list and must be paired with
`CONFIG_SM_GPUCC_7150_GFX=y`; it is not a firmware replacement by itself.
On 2026-12-06 the overlay compiled to a DTBO with SHA-256
`7edf38bb2f475d67e5f360acb9ee332b298321493a882a8b3e656532a2e6ef25`.
`fdtoverlay` applied it to a Sunfish base DTB rebuilt with `DTC_FLAGS=-@`.
The decompiled merged tree has `clocks = <0x8d 0x0b>` and
`clock-names = "core"` on the GPU; `0x8d` is the GPUCC phandle and `0x0b`
is the new GFX3D branch ID. It also has the GMU-wrapper compatible and
CX/GFX GPUCC parents. This is static DT evidence only. Power-vote order, clock
rate transitions, wrapper startup, SQE/ZAP dependencies and recovery
remain untested on the physical Pixel. Do not select this overlay for a
normal boot based on the static check.
The ten Sunfish GPU OPP frequencies are all present in the opt-in GFX3D
clock frequency table (which has twelve entries). This source consistency
check cannot verify PLL programming, RPMh voltage votes, or the physical
clock rate; those remain device gates.

## Firmware-free GMU wrapper feasibility, 2026-12-06

The mainline Adreno driver has a `qcom,adreno-gmu-wrapper` path that skips
loading `a630_gmu.bin` and manages CX/GX through power domains. It cannot
be selected for Sunfish merely by changing the GMU node's `compatible`.
The current SM7150 node is `qcom,adreno-gmu-618.0`; its GPU node has no
`core` or `core_clk` clock property. With the wrapper path, `adreno_gpu_init()`
expects the host to own that core clock. The SM7150 GPUCC node falls back
to the SC7180 GPUCC driver, whose exported clocks have no GFX3D core clock.
By contrast, the public SM6115 wrapper design provides
`GPU_CC_GX_GFX3D_CLK` as the GPU's `core` clock. This source comparison
identifies a concrete missing host clock-control path for Sunfish. It does
not prove that no firmware-free path exists; a correct SM7150 GX clock and
power sequence would need public register evidence and a bounded device
test. The Sunfish DTS and normal driver selection remain unchanged. No
phone was visible over USB during this check.

## Mainline A618 integration gate, 2026-12-05

The checked-in Linux driver identifies Sunfish by `qcom,sm7150` and A618
chip ID `0x06010800` in `codes/kernel/drivers/gpu/drm/msm/adreno/a6xx_catalog.c`.
It currently requests `a630_gmu.bin` by name. For its legacy GMU path,
`a6xx_gmu_fw_load()` copies a raw image of at most `0x8000` bytes into ITCM.
The existing catalog does not select our independent image, so a phone test
through the mainline loader first needs an explicit opt-in firmware selection.
The temporary Android KGSL probe did not exercise this mainline path.

That opt-in is now implemented in the separate `codes/kernel` checkout:
the GMU node can specify `firmware-name`, and `adreno_load_fw()` requests
that exact file directly. With no property, the catalog selection is
unchanged. The Sunfish DTS deliberately does not set the property yet;
our image does not implement normal graphics startup. `git diff --check`
passes. An arm64 `defconfig` cross-build of
`drivers/gpu/drm/msm/adreno/adreno_gpu.o` passed with
`aarch64-linux-gnu-gcc`. The host lacks `bc`, so the build used a temporary
Python generator in `/tmp` for `include/generated/timeconst.h`; this is an
object compile check, not a full kernel build or binding validation. No
kernel boot test follows from this source change.

`a6xx_gmu_set_freq()` currently writes `ACK_OPTION=0`, a performance index,
and bandwidth index `0xff`, then signals the DCVS OOB and reads
`DCVS_RETURN`. It records the new cached frequency before that request and
calls `dev_pm_opp_set_opp()` even if the return value is nonzero. An opt-in
mailbox path must wait for a matching completion, preserve the old cached
frequency on failure, and propagate failure to its caller before treating a
vote as applied. The existing function returns `void`, so that error path
requires a driver API change or an equivalent explicit recovery mechanism.

The SM7150 GPU OPP table includes RPMh regulator levels and the generic
RPMh power-domain driver knows the `gfx.lvl` resource. This identifies a
possible AP-managed vote mechanism; it does **not** show that calling
`dev_pm_opp_set_opp()` alone reproduces all GMU-side ARC and DDR/CNOC votes.
The GPU node has no direct RPMh power-domain attachment in this DTS, while
the GMU node attaches CX/GX GPUCC domains. Before normal graphics testing,
trace the actual mainline OPP/genpd/interconnect operations, implement the
missing hardware-backed votes, and establish recovery from timeout/reset.
No mainline image or normal graphics run with our GMU firmware is validated.

Source trace of an AP-side vote route: the SM7150 descriptor in
`codes/kernel/drivers/pmdomain/qcom/rpmhpd.c` exposes `RPMHPD_GFX`
(`gfx.lvl`) and `RPMHPD_MX` (`mx.lvl`). `rpmhpd_send_corner()` reaches the
RSC through synchronous `rpmh_write()` when a corner increases; direct
`rpmh_write()` is tied to the caller's RSC parent, so the GPU device itself
is not an appropriate raw RPMh client. A future opt-in GMU node could attach
both RPMh domains and call `dev_pm_genpd_set_performance_state()` on those
attached virtual devices, with MX raised before GFX and GFX lowered before
MX. It must translate validated ARC indices to the command database's
physical VLVL values, observe return codes, and coordinate with the existing
CX/GX GPUCC domains. The call path below is compiled but not yet activated.
The API's input is a VLVL value: `rpmhpd_set_performance_state()` scans the
command-database level array for the first level at least as high as the
request, then stores that **index** as the corner sent to RPMh. An attached
domain must also be enabled; otherwise this setter records the corner
without sending an active hardware request. The mainline GMU probe normally
attaches `cx` and `gx` virtual domains on SM7150, with optional `gmu_mx` on
other boards. It now also has an opt-in GFX/MX attachment and runtime-link
path guarded by `spectre,ap-arc-votes`, a named firmware image, and the A618
chip check. It cleans those references on probe failure and removal. The
stock Sunfish device tree does not set that property or include the extra
power domains, so its path is unchanged.

An inactive call path is now compiled into the separate mainline kernel
checkout: `a6xx_gmu_ap_arc_target()` decodes the chosen table's packed
GFX/MX vote, reads MX VLVL values from the command database, and
`a6xx_gmu_apply_ap_arc_vote()` calls
`dev_pm_genpd_set_performance_state()` in dependency order. A failed call
marks the AP vote state faulted and queues GMU recovery before the driver's
cached frequency is advanced. `a6xx_gmu.o` passes an AArch64 object build
with the temporary time-constant generator described above. The checked-in
Sunfish device tree never sets the opt-in flag, so the code cannot currently
execute on that build. Its ordering has a separate mock-tested
reference in `ap-arc-vote.[ch]`; the kernel call path itself has no runtime
or hardware validation. Fault recovery must explicitly re-establish and
verify both AP domain states before clearing the fault flag; no such reset
path is implemented yet.

The opt-in sequence first raises any required MX/GFX levels, then waits for
the GMU DCVS request to succeed, then lowers any surplus GFX/MX levels.
For ordinary transitions it rejects a voltage table that moves opposite
to the requested frequency direction. The initial DCVS vote uses a cached
frequency of zero by design, so the two-phase ordering also handles retained
AP votes that are already above the startup target.
Only after the GMU request, AP votes, and OPP operation succeed does it
advance the cached frequency. Any failure marks the path faulted and queues
recovery without speculative rail rollback. This corrects an earlier
unwired draft that would have lowered voltage before reducing GPU frequency.
The corrected `a6xx_gmu.o` compiles; it remains disabled and has no Pixel
runtime evidence.
The SM7150 GPU's `gfx-mem` interconnect is an AP bandwidth path, but its
OPP table here has no per-OPP bandwidth values; `dev_pm_opp_set_opp()` alone
cannot be claimed to reproduce the GMU's DDR/CNOC TCS votes. An AP backend
needs a separate bandwidth mapping and on-device measurement before use.

The independent DCVS callback now receives `gfx_vlvl` and `mx_vlvl` alongside
the original packed ARC vote. Both the register/OOB and HFI paths derive them
from a performance table that passed the measured command-database checks;
index 5 yields GFX 256 and MX 320, while a skipped frequency vote yields
zero levels. The KGSL and mainline host tests pass with UBSan, and the
endpoint cross-compiles for Cortex-M3. These fields prepare a typed AP vote;
they do not call RPMh or change a physical rail yet.

`ap-arc-vote.[ch]` now orders those typed AP votes across two explicit
hardware callbacks. It raises MX before GFX when needed and lowers GFX
before MX, checks the MX dependency, and refuses later requests after a
failed hardware call because the applied state may be unknown. It never
lowers MX as a speculative rollback after a failed GFX call. Its UBSan host
test covers both transition directions, skipped frequency votes, invalid
dependency values, failure, and fail-stop behavior. The module compiles for
AArch64 and Cortex-M3, but its test callbacks are mocks. It is not yet
connected to Linux's attached RPMh power domains or to the physical Pixel.

The KGSL endpoint host test now connects this AP vote helper to a disposable
backend callback. It accepts the measured 43-word performance table, then
decodes a register/OOB DCVS request for index 5. Mock calls occur in MX 320,
GFX 256 order. A subsequent index-1 request lowers GFX to 64 before MX to
192. An injected MX failure prevents the OOB ACK, faults the vote state, and
blocks a retry. The combined endpoint test passes with UBSan. This exercises
the protocol-to-vote boundary only; mock callbacks perform no RPMh writes,
and the Pixel has not run this independent path.

The opt-in kernel GMU initialization now rejects an OPP table with no active
GMU or GPU frequency, before subtracting one from the GPU level count, and
propagates failure from `a6xx_gmu_pwrlevels_probe()` to the probe cleanup
path. Previously that return value was ignored, allowing initialization to
continue with missing or invalid RPMh vote tables. The changed
`a6xx_gmu.o` compiled against the existing AArch64 build tree; this is a
compile check only, with no on-device startup result.

The frequency and bandwidth table builders now also propagate OPP count and
lookup errors instead of silently returning a truncated table. In particular,
an OPP provider's probe deferral can reach the caller rather than being
mistaken for an empty table. This object change compiles against the same
AArch64 build tree; physical RPMh behavior is still unverified.

RPMh vote-table initialization now stops at the first failing GX, dependency,
CX, or bandwidth builder and returns that exact error. The earlier bitwise
OR of negative error codes could obscure a probe deferral and let later
builders run after a failure. The changed AArch64 GMU object compiles; the
opt-in Pixel power sequence remains untested on hardware.

An earlier Pixel kernel was rebuilt on 2026-12-06 after these GMU error-path
changes. That staged `Image` SHA-256 was
`e3280f3fdd274b97bad9070dac879c6f6739e2c68883c76d7aabfa735d10cdbd`;
all 824 staged file hashes passed. The linked `vmlinux` contains
`a6xx_gmu_init` and `a6xx_gmu_set_freq`. This build used Clang/LLD 22 and
the available LLVM 21 archive/ELF utilities with LTO disabled; the output
passed the build script's ARM64 header and module checks. It is an offline
artifact, not a phone boot or independent GMU firmware validation.

`build-gfx-wrapper-dtb.sh` now reproduces the separate opt-in DTB against
that staged kernel. It first compiles the ordinary Sunfish DTS and requires
byte-for-byte identity with the staged normal DTB. It then compiles a
symbolized base, applies the GFX wrapper overlay, and verifies the resolved
GPU GFX3D clock ID 11, RPMh GFX/CX domain links, and GMU wrapper compatible.
The 2026-12-06 merged artifact is
`dist/os/build/kernel-pixel-4a/experiments/sm7150-google-sunfish-gfx-wrapper.dtb`
with SHA-256
`94d696264a03a94183127f132f8385baafb9116ad098355d72057799abf61b3c`.
The normal staged DTB has no overlay symbols and remains unchanged. This
merged DTB is an experimental artifact only: it has not been booted, and
the SQE, ZAP, GMU power sequence and GPU submission gates remain open.

The merged DTB selects `a6xx_gmuwrapper_funcs`. That path does not boot the
independent Cortex-M3 HFI image or call `a6xx_gmu_set_freq()`; it uses
`a6xx_pm_resume()` and the GPU's direct OPP/core-clock path. The opt-in AP
ARC vote logic and the independent HFI image are a separate GMU-core route.
Host tests for those components do not validate the wrapper path. The
wrapper probe cleanup was also corrected: a failed GX domain attachment
now detaches CX, errors after runtime-PM enable disable it, and an early
DMA-configuration error releases the platform-device reference. These are
error-path fixes, not proof of working GPU power transitions.
An earlier Pixel kernel rebuilt after this correction with staged `Image` SHA-256
`853ee5e55a80dd5c4c77ec8d4c629ac6431ee87c786e36e25cb6d9d085268309`;
all 824 staged file hashes verified. The experimental merged DTB was
reproduced from this stage and retained its recorded hash. No Pixel boot
or GPU runtime test followed.

The public PM-domain attach API may also return `NULL` when a device needs
no matching domain. The wrapper now rejects both `NULL` and error pointers
for its required CX and GX domains, returning `-ENODEV` for a missing
attachment. The merged-DTB builder now checks the GMU node's CX/GX links
and names, in addition to the GPU and GPUCC links. The subsequent Pixel
kernel rebuild passed with `Image` SHA-256
`caccbd4d7f5fea9315eb71be8a8d0143de3e35060381d09d7eba85e43eaaf787`;
all 824 staged hashes verified, and the merged DTB retained its hash. The
physical domain attach and power sequence remain untested.

The staged Pixel kernel initially had `CONFIG_SM_GPUCC_7150_GFX` disabled,
and the GPUCC driver's OF match table omitted `qcom,sm7150-gpucc`. The
experimental DTB therefore had no matching clock provider in that build.
Both integration gaps are corrected: the Sunfish kernel config enables the
conditional clock code, and the driver now matches the SM7150 compatible
only when that option is enabled. The ordinary Sunfish DTB still selects
its original clock topology; the wrapper remains a separate opt-in DTB.
The experimental DTB builder now rejects a staged kernel whose config lacks
the required option. The rebuilt staged `Image` has SHA-256
`ec4baad84b93a24370032f30bd082e7c211335b54fea0065ce8a26cc68164fbd`;
its config contains `CONFIG_SM_GPUCC_7150_GFX=y`, all 824 staged file
hashes verify, and the rebuilt experimental DTB keeps SHA-256
`94d696264a03a94183127f132f8385baafb9116ad098355d72057799abf61b3c`.
This verifies the offline pairing only. No Pixel boot or GPU power/clock
transition has been tested with it. The clock framework's reported rate
may be cached and does not by itself prove a physical GFX3D rate change.
The source audit identifies the precise gap: `clk_change_rate()` in this
kernel ignores a provider `.set_rate()` error and `clk_get_rate()` on the
GPU's branch clock returns its cached rate because that branch lacks
`CLK_GET_RATE_NOCACHE`. Even adding that flag to the branch alone would
recalculate from a cached parent rate; it would not prove that PLL0 moved.
Before a device GPU test, instrument the GPUCC PLL0, GFX3D RCG and branch
register readbacks after each requested OPP, and treat any read or rate
mismatch as a failed transition. Keep the experiment's DTB separate until
the physical clock and CX/GX domain sequence has been observed safely.

The forced RCG rate setter now reads back its hardware CFG register after
`clk_rcg2_configure()` and compares the selected source and divider with
the requested frequency-table entry. A read failure or mismatch returns an
error and logs the mismatch. The Pixel kernel rebuilt with staged `Image`
SHA-256 `fd090d3202cccf26a89bd1eb0c7d478d61c2df8c79153b798072b53b83c05d3f`;
all 824 staged hashes verify and the experimental DTB still reproduces.
This checks the RCG configuration only. It does not read PLL0's actual
frequency, verify the branch gate, or make the clock framework propagate
the provider error to `dev_pm_opp_set_opp()`. Those gaps still need work
before a physical GPU test can establish a successful OPP transition.
The experimental DTB builder additionally checks that the linked Pixel
`vmlinux` contains the `qcom,sm7150-gpucc` device match, as well as the
required config option. It passed against the current staged build and
reproduced the same merged DTB hash. This catches the earlier missing
match-table build defect but does not prove that the device will bind or
that the clocks run correctly on the phone.
The RCG `recalc_rate` callback also previously ignored a failed CFG
register read and used an uninitialized value. It now returns zero on read
failure. The Pixel kernel rebuilt with staged `Image` SHA-256
`689697cc7046cf11feaee37eb0ca4c043cffbe5e5d96fe8b48b6c3b492cdc786`;
all 824 staged hashes verify, and the experimental DTB still reproduces.
The A618 wrapper's current `clk_get_rate()` check remains cached and cannot
establish PLL0 or physical branch behavior. A direct PLL/RCG observation
path and on-device power sequencing test are still required.

An experimental SM7150 GPUCC verifier now reads PLL0 L/FRAC, its even
postdivider, the GFX3D RCG CFG and branch register directly. It computes
the output from the parent XO rate and requires the requested OPP within
500 Hz. The A618 GMU-wrapper resume path calls it after setting the OPP
and again after enabling the GPU/GMU clocks; the latter also requires the
branch enable bit. A mismatch fails resume and unwinds the clock and power
references. This check is selected only for the opt-in A618 wrapper path.
The Pixel kernel rebuilt with staged `Image` SHA-256
`1a2dab9446c14b63b4b7769fb337a28b322dc6279de4b84ab1a4f6087909bf5c`;
all 824 staged file hashes verify, the verifier symbol is linked into
`vmlinux`, and the experimental DTB still reproduces. These checks are
offline. The assumed Fabia register semantics, CX/GX power sequencing and
GPU behavior require on-device validation; a PLL register calculation is
not a frequency meter or proof that the GPU actually runs at that rate.

A later source audit found an important integration defect: the ordinary
Sunfish DTB already lists `qcom,sm7150-gpucc` before its SC7180 fallback.
Matching that string in the experimental driver caused the normal DTB to
select the GFX descriptor and fail its required CX/GFX domain check. The
experiment now uses its own `qcom,sm7150-gpucc-gfx-wrapper` compatible in
the overlay, driver match table and binding. The ordinary DTB retains its
original two compatible strings and no GPUCC parent power domains, so it
continues to select the SC7180 descriptor. The experimental merged DTB
uses the new compatible and two parent domains. Both DTBs were decoded and
checked after the rebuild. The direct hardware verifier also moved after
the wrapper's CX/GX runtime-resume calls to avoid an early read while those
domains may be off; the cached `clk_get_rate()` check was removed.
The rebuilt staged `Image` SHA-256 is
`69afcac8e7cc1177ec0f3ddc1532b19ba29189987d091aca01e3e9691951f1ca`;
all 824 staged hashes verify. The separate experimental DTB SHA-256 is
`a38dac49588bc858f36393f007b56ced8a86f42919160351f48bae78e7af2ef5`.
No device boot or GPU power test has followed this correction.
The DTB builder now decodes and checks the ordinary staged DTB too: its
GPUCC must keep the original SM7150/SC7180 compatible pair and have no
GPUCC parent power domains. It also checks the separate merged DTB's
experimental compatible and CX/GFX links. This passed against the current
artifacts and reproduced the experimental hash above. ADB/USB access is
unavailable in the current execution environment (`/dev/bus/usb` is absent
and ADB cannot start its socket), so there was no phone test in this pass.

The mainline HFI initializer also differs from the measured Android KGSL
layout: it publishes three active queues at 4 KiB intervals, with a 168-byte
queue-table size and legacy queue types `0xa00`, `0xa04`, and `0xa05`.

`mainline-hfi-layout.[ch]` now validates that layout and passes its command
and response rings to the same independent endpoint. Its host test covers
empty, deferred, successful, malformed-size, and malformed-type cases. The
same test now sends a five-word INIT and two-word FW_VERSION message through
the real independent endpoint and checks both ACKs, returned version, and
published queue indices. `cc -std=c11 -Wall -Wextra -Werror -O1 -g
-fsanitize=undefined` passes with `mainline-hfi-layout.c`,
`hfi-v1-endpoint.c`, and `test-mainline-hfi-layout.c` linked together.
The private local Clang toolchain also compiled the adapter for
`armv7m-none-eabi`/Cortex-M3 with `-ffreestanding -Wall -Wextra -Werror`.
There is no device result for this layout yet, and it does not implement
the missing physical vote backend.

The checked-in mainline `a618_build_bw_table()` sends a different 160-word
bandwidth packet from the measured Android KGSL packet: one level, one CNOC
resource (`0x5007c`), and the same three DDR resource addresses. The endpoint
now validates this mainline A618 shape separately, including its fixed
off/on CNOC values and off DDR row, while retaining the Android packet shape.
The integrated mainline-layout test sends that packet through the real
endpoint with a mock backend, verifies the typed plan and ACK, then corrupts
the CNOC address and verifies rejection without another backend call.
Both this test and the existing KGSL endpoint regression pass with UBSan;
the modified endpoint also cross-compiles for Cortex-M3. These checks do
not establish what the installed Pixel would send from a mainline boot.

The host test now runs the mainline A618 HFI v1 order through the real
endpoint: INIT, FW_VERSION, PERF_TABLE, BW_VOTE_TBL, and TEST. It uses the
measured Android performance packet as a valid 43-word example, a packet
constructed from the checked-in mainline A618 bandwidth builder, and mock
vote callbacks. All five commands advance the queue and produce the expected
ACK. This proves protocol compatibility for those test packets, not that
the mainline driver's eventual Pixel performance values will match, nor
that the callbacks can vote on physical hardware.

For an opt-in independent image, the mainline driver now writes a small
handoff into the physically mapped GMU DTCM before core reset: core address
`0x40100` receives the HFI IOVA, `0x40104` its word count (4096), and
`0x40108` the `SHF1` marker. It rejects a HFI IOVA above 32 bits or a region
other than 16 KiB. This extends the DTCM address mapping already confirmed
by the physical RAM-only probe; the installed Sunfish device tree never
enables these writes. `a6xx_gmu.o` still passes an AArch64 object compile.

`mainline-entry.S` is a new independent **diagnostic** Cortex-M3 image for
that handoff. It checks the marker and size, serves up to five mainline HFI
requests through the validated endpoint, and records its result at core
`0x40110`. `build-kgsl-probe.py --layout mainline` produced a 2,744-byte raw
ITCM image; the default KGSL image was also rebuilt after the builder change
(2,732 bytes). The mainline image SHA-256 is
`02eab7403f79bc252c1b77d485d957937ab1c7b151cc31d8eeae93cf924f800f`.
The mainline image has
no real vote backend, no GMU firmware-init register handshake, and no normal
graphics path. The current environment lacks Python Unicorn and cannot
download it, so the linked mainline image has not run in that emulator.
The C-level mainline HFI startup test covers its protocol code.

On 2026-12-05, the linked mainline diagnostic image was tested on the
physical Pixel 4a through a RAM-only `fastboot boot` of a temporary Android
KGSL kernel. The temporary host integration is preserved as
`android-mainline-hfi-ram-probe.patch`; its generated header is reproduced
with `build-kgsl-probe.py --layout mainline`. The boot image passed
`avbtool verify_image` before use (SHA-256
`cfe5881b9adbf484b952e0335d3e628c3831f5e2fa507ec8a9c4e9580aff1178`).
The filtered kernel log reported:

```text
[    2.933491] platform 506a000.qcom,gmu: sunfish-gmu-mainline: result=80000201 cmd_read=7 rsp_write=7 matched=1
```

Android then reported `sys.boot_completed=1`, `surfaceflinger=running`, and
`bootanim=stopped`. This proves that the independent Cortex-M3 diagnostic
read a three-queue HFI table and replied to the synthetic INIT and
FW_VERSION commands on the physical GMU, followed by recovery to stock GPU
firmware. It does **not** establish a real mainline boot, sustained GPU
operation on independent firmware, DCVS service, or removal of the stock
firmware from the boot path. No installed boot partition was flashed.

The earlier emulator limitation still applies to emulator coverage of the
linked image.

This directory contains new MIT-licensed host-independent pieces of the Pixel
4a A618 GMU replacement. It does not contain Google or Qualcomm firmware.

`kgsl-hfi-layout.c` validates and adapts the legacy four-ring shared-memory
layout created by the public Android KGSL driver. This differs from the
three-ring, page-aligned layout used by mainline Linux: KGSL uses a 54-word
table rounded to 56 words, then four consecutive 1024-word rings. On A618 its
queue types are command `0x0a00`, message `0x0a04`, debug `0x2805`, and a
disabled dispatch queue `0x1401`. The adapter also checks KGSL's fixed
variable-message and watermark/request fields; it leaves the mutable drop
counter alone. A tampered message-size field fails the host test.

`hfi-v1-endpoint.c` connects that layout to a bounded protocol endpoint. It
acknowledges validated INIT and FW_VERSION requests, including ring wrap. It
also parses the fixed 43-word performance table, 160-word bandwidth table,
two-word TEST request, and four-word runtime DCVS vote. Without a hardware
backend, these requests stay pending and receive no success acknowledgment.
The live Sunfish device tree enables `qcom,gpu-quirk-hfi-use-reg`, so its
observed runtime DCVS requests use GMU control registers and an out-of-band
request, rather than this HFI runtime command. The HFI tables are still
sent at startup.
The adapter does not implement power, clock, bus, or GPU command execution.
Passing these host tests is not evidence that graphics works and is not a
blob-free completion claim.

On 2026-12-06 the HFI v1 endpoint was tightened to reject a FW_VERSION
request whose major version is not 1, because its reply advertises major
version 1. The rejected request leaves both queue indices unchanged and
publishes no reply. A UBSan host test and the linked Cortex-M3 image test
in Unicorn passed; the diagnostic image rebuilt from source to 2,748 bytes
with SHA-256
`3e0b0e4308f36f1f6c94c97ce0c31e7a033d94db4e14ba04210d74bfe43c4296`.
This verifies protocol rejection in the lab only. No hardware backend or
new physical GMU test follows from it.

The endpoint now has a hardware-backend interface for PERF_TABLE, BW_VOTE_TBL
and TEST. It validates the packet and checks response space before calling a
backend; it publishes a success ACK only when that backend returns success.
With no backend installed, those commands stay pending. Host tests use a mock
backend to verify rejection before side effects, failure without an ACK, and
successful ACK publication. The actual Cortex-M3 entry still installs no
backend, so this interface alone cannot apply physical votes.

The endpoint also handles the four-word HFI `GX_BW_PERF_VOTE` runtime command.
It requires the blocking ACK form and a valid nonzero GPU frequency index or
a bounded bandwidth index. It selects a typed ARC vote and DDR row from the
previously accepted tables, then calls `apply_dcvs` and acknowledges only on
backend success. A new INIT invalidates both stored tables so a stale vote
cannot cross HFI sessions. The host test covers missing tables, missing
callback, invalid indices, backend failure, frequency index 5's measured
`gfx.lvl=5`/`mx.lvl=3` vote, a bounded bandwidth-only selection, and restart
invalidation. The Cortex-M3 image still has no hardware callback. This is
protocol and selection logic, not an on-device replacement vote backend.

The Pixel-specific validator also rejects nonzero unused performance entries,
nonzero unused CNOC/DDR command addresses, unused slots within vote rows, and
nonzero DDR rows after the declared bandwidth level count. The GPL KGSL
`drivers/gpu/msm/kgsl_hfi.h` structure places CNOC addresses at word 6, its
two data rows at word 12, DDR addresses at word 24, and DDR data rows at word
32. An earlier local validator mistakenly began DDR rows at word 40; this was
corrected before any backend or device vote test. The captured packet fixture,
altered-slot host tests with UBSan, and a Cortex-M3 cross-compile pass. Real
hardware vote programming remains unimplemented and unverified.

After validation, BW_VOTE_TBL is decoded into a bounded
`sunfish_hfi_bw_plan`: two CNOC resource addresses with two data rows, three
DDR resource addresses with up to 16 data rows, and both completion masks.
The bandwidth callback receives that typed plan instead of raw HFI words.
The fixture test verifies the first, second and final measured DDR rows and
both CNOC rows. The endpoint still waits for the callback to report actual
application before it publishes a success reply; the Cortex entry has no
hardware callback yet.

PERF_TABLE likewise becomes a bounded `sunfish_hfi_perf_plan` with 8 measured
GPU and 2 GMU operating points on this Pixel; the typed callback receives
vote/frequency pairs. The GPL KGSL `kgsl_gmu.c` builds each raw ARC vote from
primary and dependent rail indices in the low two bytes and a voltage level
in the upper halfword. Its source names the three command-database resources
`gfx.lvl`, `cx.lvl`, and `mx.lvl`. The GMU's actual RPMh programming sequence
remains to be verified before an independent backend can safely apply votes.

An existing read-only Pixel command-database dump resolves those resources at
`0x30050`, `0x30000`, and `0x30010`, respectively. Its little-endian 16-bit
VLVL lists are `gfx: 0,16,64,128,192,256,320,384,416`,
`cx: 0,16,64,128,192,256,384`, and `mx: 0,16,192,320,384`. The PERF_TABLE
decoder now checks each active vote's primary index, dependent index, VLVL,
and first adequate dependent level against those measured lists. The captured
packet passes; an altered primary index fails. This establishes that the
packet's ARC votes agree with the phone's command database. The database
addresses are RPMh resource identifiers, not GMU MMIO addresses, and neither
the dump nor this check establishes the GMU's hardware write sequence.

The GPL AP driver `adreno_a6xx_gmu.c` programs RSC/PDC sleep and wake
sequencers before starting HFI. It also writes fixed PDC TCS commands for
those power transitions. That setup is distinct from the GMU firmware's live
performance and bandwidth votes. An independent backend must still apply the
decoded vote plans and verify completion without assuming the AP's sequencer
setup already did so.

## Physical GMU RSC TCS readout, 2026-12-05

The opt-in GPL KGSL [audit patch](android-gmu-tcs-audit.patch) reads each
GMU-owned RSC TCS bank after the first HFI startup and after the default DCVS
request. It performs no register writes and logs only status, enable mask,
and the first eight command address/data pairs per bank. The register
positions follow the RSC **v1** layout: command address is seven words past
status, data is eight words past status, and each command occupies five
words. A first readout mistakenly used the v2 offsets; its shifted output
exposed the mistake, and the final patch and capture use v1. The source
compiled against the matching Android kernel, the RAM boot image passed AVB
hash verification, and Fastboot booted it without flashing a partition.

The final image SHA-256 is
`152d8666391d1b3e580a15cf6ea63d1ad0ca1ba60fbb2527db26ac7fb3bec8df`.
The filtered [device log](tcs-startup-snapshot.log) contains 72 lines and no
SIM or subscriber data. At both sample points, banks 0 and 2 had DDR resource
addresses `0x50000`, `0x5003c`, `0x5000c`; banks 1 and 3 had CNOC resource
addresses `0x50034`, `0x5007c`. Bank 3 had enable mask `0xc0`: slots 6 and 7
targeted `gfx.lvl` (`0x30050`) and `mx.lvl` (`0x30010`), each with data `2`.
Bank 1 had the same ARC addresses in those slots with zero data and zero
enable mask. The two snapshots were unchanged. Android reported boot complete
with the animation stopped before the phone was rebooted to its installed
image.

This establishes the on-device RSC bank layout and observed startup command
contents. It does not show the firmware's write order, command completion
handshake, later frequency transitions, or a functioning replacement vote
backend. Those remain required before the independent GMU image can own GPU
startup.

## Physical DCVS vote transitions, 2026-12-05

The opt-in GPL KGSL [DCVS audit patch](android-gmu-dcvs-tcs-audit.patch),
applied after the earlier TCS audit patch, reads bank 3 immediately before and
after at most 24 `gmu_dcvs_set()` requests. It adds no vote-register writes.
The patched kernel compiled against the matching Android 4.14 tree. A 64 MiB
temporary RAM boot image with SHA-256
`ba45a29101c3c93ba021342a430c37c48e8aa012c24407719ce3460c44bbe276`
passed AVB verification and booted through Fastboot without flashing.

The [filtered device log](dcvs-tcs-transitions.log) contains 14 requests and
no SIM or subscriber data. Normal Android Settings animations produced these
observed post-request bank 3 command values:

| DCVS frequency index | `gfx.lvl` data | `mx.lvl` data |
| ---: | ---: | ---: |
| 1 | 2 | 2 |
| 2 | 2 | 2 |
| 3 | 3 | 2 |
| 4 | 4 | 2 |
| 5 | 5 | 3 |
| 6 | 6 | 3 |

The command addresses stayed `0x30050` and `0x30010`, and the bank enable
mask stayed `0xc0`. Every captured call returned zero. `bw` was the invalid
index `255` in all 14 requests, so this test says nothing about DDR/CNOC
runtime bandwidth changes. The samples show values before and after the
blocking AP call; they do not reveal internal GMU write order, RPMh completion
timing, or how the firmware handles concurrent requests. After the capture,
the phone rebooted to installed Android on slot B, reported boot complete and
animation stopped, and the stock ADB shell had no `su` command.

A second RAM-only readout added the public `A6XX_GMU_GX_VOTE_IDX` and
`A6XX_GMU_MX_VOTE_IDX` registers to the same bounded samples. Its image
SHA-256 was
`ff6d7888af563c199f7ae331ffebdf9d1282ca04c060421cba1f69d914867ba5`;
the image passed AVB verification and Fastboot booted it without flashing.
Across all 15 [filtered requests](dcvs-vote-index-readout.log), the two
registers stayed `2/2` before and after the call, while bank 3's live
`gfx.lvl` data changed from 2 through 6 and `mx.lvl` changed between 2 and
3. This shows those two registers do not mirror runtime register-path DCVS votes on
this path. The GPL drivers write them during boot or slumber transitions;
they are not an evidenced shortcut for a runtime replacement backend.
The audit only read registers and recorded no SIM or subscriber data. The
phone returned to installed Android on slot B afterward.

The public KGSL `gmu_core_scales_bandwidth()` implementation routes GMU
bandwidth scaling only for A640 and A680. A618 is absent from that branch;
`kgsl_bus_scale_request()` selects a Linux MSM bus client only when one is
registered. This explains why these A618 DCVS requests carry the invalid
bandwidth index. The physical Pixel uses the separate `qcom,gpubw` devfreq
governor path, measured below. The GMU may still use its startup bandwidth
table for internal power transitions; this capture does not rule that out.

The live GPU device-tree node contains `qcom,gpu-quirk-hfi-use-reg`. In the
matching public KGSL source, `gmu_dcvs_set()` selects `GMU_DCVS_NOHFI` for
this quirk. The AP driver writes `DCVS_ACK_OPTION`, `DCVS_PERF_SETTING`, and
`DCVS_BW_SETTING`, sets the DCVS out-of-band request, reads `DCVS_RETURN`,
then clears the request. The measured TCS transitions therefore exercise
that register path. An independent GMU still needs to accept and complete
this path; the host-tested HFI runtime handler does not cover it.

`sunfish_gmu_dcvs_register_request()` now decodes that AP register payload
after a DCVS OOB notification. It checks the nonblocking ACK option, the
`CLKSET_OPTION_ATLEAST` field, both copies of the bandwidth index, reserved
bits, index bounds, and accepted startup-table state before invoking the
typed vote callback. Host tests use the captured performance-table fixture
and reject malformed fields, stale table state, and backend failure. The
freestanding Cortex-M3 image links with this parser. This is still only a
request decoder: the firmware entry has no OOB interrupt dispatch, hardware
vote callback, `DCVS_RETURN` write, or completion handshake. It has not
been exercised as replacement firmware on the phone.

The public A618/A615-family KGSL OOB encoding sets host-to-GMU bit 23 for
`oob_dcvs` and polls GMU-to-host bit 31 before reading `DCVS_RETURN`. The
new `sunfish_gmu_dcvs_oob_request()` recognizes that pending bit and yields
the success ACK bit only after the typed vote callback succeeds. Host tests
cover absent OOB, valid request, malformed register fields, and backend
failure. The function only returns an ACK bit to a future hardware layer;
it neither reads nor writes GMU interrupt registers. The current diagnostic
entry disables interrupts and parks after its HFI probe, so it does not yet
service physical OOB requests.

A later RAM-only Android kernel audit read the AP-visible DCVS registers
around the first 24 requests without adding writes. The temporary image
SHA-256 was
`7719bbae114234c854cafad4a84e61befe8dded200a527b9d39d9af1ecad5731`;
its AVB footer verified before `fastboot boot`. The [filtered readout](dcvs-register-readout.log)
contains 18 requests at indices 1, 3, 4, 5, 6, and 7. Every readback has
`ACK_OPTION=0`, `PERF_SETTING=0x30000000|index`, `BW_SETTING=0x000ff0ff`,
`DCVS_RETURN=0`, and driver return zero. The [capture checker](check-dcvs-register-readout.py)
validates those fields and the observed index variety. This establishes the
AP-visible payload and successful result for these cases; it does not expose
the GMU's internal interrupt ordering or the physical vote write sequence.
Only filtered GPU lines were saved, with no SIM or subscriber information.
The phone rebooted from the RAM image to installed Android on slot B,
reported boot complete, and stopped its boot animation. The stock ADB shell
had no `su` command. The reproducible GPL
[audit patch](android-gmu-dcvs-register-audit.patch) applies after the
existing temporary KGSL GMU probe patch and logs at most 24 calls.

A separate one-shot GMU-core probe tested the Cortex-M3 address translation
for those four AP-visible DTCM words. The public A6xx register map places
`DCVS_ACK_OPTION` through `DCVS_RETURN` at word offsets `0x1cbfc`–`0x1cbff`,
inside the DTCM window beginning at `0x1c400`; the existing core probe uses
core address `0x40000` for that DTCM base. The inferred core addresses were
therefore `0x41ff0`–`0x41ffc`. The AP wrote four distinct markers while the
GMU core was held in reset. Our [40-byte original Cortex-M3 probe](dcvs-dtcm-map-probe.S)
copied the four words to a saved mailbox, after which the AP restored the
original words and loaded stock firmware. A verified RAM-only boot image
with SHA-256
`1434181d7037c774a06e5f5094a99b5b7d9f8ff17c37421468e5c13f63179f87`
reported [all four markers matched](dcvs-dtcm-map-probe.log) in one poll.
The [GPL kernel patch](android-gmu-dcvs-dtcm-map-probe.patch) and
[assembly build script](build-dcvs-dtcm-map-probe.py) reproduce the test.
The result proves this Pixel's GMU core can read the DCVS register payload
at those addresses. It does not show how the core receives the OOB interrupt
or writes the GMU-to-host ACK, and it did not run replacement power votes.
Only the marker line was saved; no SIM or subscriber data was collected.

A separate one-shot OOB experiment used our
[Cortex-M3 pending-interrupt sampler](oob-nvic-probe.S), derived from the
standard ARM NVIC register interface, while the AP wrote the public A615/A618
DCVS request bit 23. The [filtered device line](oob-nvic-probe.log) shows
`HOST2GMU_INTR_RAW_INFO` changing from `0` to `0x00800000`; after the AP's
usual bit-31 clear write it read `0x80800000`. None of the eight sampled
NVIC pending words gained a bit. The GMU core did run the sampler and
reported its ready marker. This negative result only applies to the
temporary pre-stock-firmware initialization state; it does not prove that
normal firmware lacks an interrupt route. The interrupt-enable bank and
the GMU-side controller mapping still need to be established. The AP did
not poll for an ACK or apply a vote. The verified RAM-only image SHA-256 was
`04ee805a1b0a944a3fce438c41993a73425221ecfd9272da3bd381fec9725eda`.
The [GPL probe patch](android-gmu-oob-nvic-probe.patch) and
[assembly build script](build-oob-nvic-probe.py) reproduce the test. The
filtered log contains no subscriber data.

A follow-up [routing audit](android-gmu-oob-route-audit.patch) read the four
AP-visible interrupt-enable banks and four routed-info banks during the same
pre-stock-firmware probe. Its verified RAM-only image SHA-256 was
`8ae9f7eb7821bfc30e0c8b707996ba35bb7d2bad4d67ebeb358823140a80e397`.
The [filtered capture](oob-route-enable-readout.log) shows every enable bank
at zero, raw request bit 23 set after the AP write, and all routed-info and
Cortex-M3 pending words unchanged at zero. This is consistent with the
request being masked in this diagnostic state. It does not establish how
stock GMU firmware enables the interrupt, or which NVIC line it would use.
An initial version of that follow-up added a write to the public
`HOST2GMU_INTR_CLR` register after core reset; that RAM boot returned to
installed Android before a diagnostic log could be collected. The cause was
not established. The successful capture removed that extra clear write and
retained only the earlier AP request and additional register reads. The
filtered log contains no SIM or subscriber data.

A stock-firmware DCVS audit, using only extra register reads around existing
successful AP requests, resolved the missing enable-bank state. The
[filtered stock readout](stock-oob-enable-readout.log) has three frequency-1
requests with enable banks `0x00000001`, `0x000000fe`, `0x00ff0000`, and
`0xff000000`, routed-info banks zero by the time the AP read them, and return
zero. The third bank includes DCVS request bit 23; the fourth includes bit
31. These values differ from the all-zero pre-stock diagnostic state and are
consistent with firmware configuring the OOB route before normal operation.
They do not yet identify the GMU-side NVIC line or a complete acknowledgment
sequence. The [GPL audit patch](android-gmu-stock-oob-route-audit.patch) logs
at most 24 calls and adds no control writes. Its verified RAM-only image
SHA-256 was
`97c84cadc687a04b8af4250b0b24eccda80574a4c5b7b08dcfc207681c30bd08`.
Only filtered GPU lines were saved, with no subscriber data; the phone was
rebooted to installed Android afterward.

A subsequent test image temporarily wrote the four measured stock enable
masks while the diagnostic Cortex-M3 sampler ran, with code to restore their
prior values before stock firmware. Its verified RAM-only boot image SHA-256
was `ff048255e30bb56b3cdcf6b99dd275f47d39dd29fffa61d5be8e94f6d3c826b2`.
The phone returned to installed Android before the diagnostic log could be
read, and the stock shell exposed no preserved crash record. The cause and
NVIC result are unknown. The [experimental patch](android-gmu-oob-enable-test.patch)
is retained only as an audit artifact; the image packer no longer exposes
its command-line option. Do not treat this as evidence that the masks route
the interrupt. Further direct enable-bank writes are suspended until the
early return is explained. The installed Android boot was confirmed afterward.

## Independent DCVS DTCM mailbox transport

The confirmed AP/Core DTCM mapping also permits a custom control transport
for an open kernel and independent GMU firmware. The original MIT
[mailbox protocol](dcvs-mailbox.h) reserves core `0x40180` (AP word offset
`0x1c460`) while the independent firmware owns DTCM. The AP writes the
measured DCVS register payload and publishes a nonzero request sequence last;
the GMU validates it against accepted performance/bandwidth tables, records
the result, and publishes the matching response sequence last. An invalid
request or failed backend produces an explicit error result, so the AP can
fail without waiting for a missing OOB ACK. The
[service implementation](dcvs-mailbox.c) uses acquire/release operations on
the sequence words. [Host tests](test-dcvs-mailbox.c) cover a valid
frequency-5 request, duplicate suppression, an out-of-range index, backend
failure, and bad magic. UBSan host execution and a freestanding Cortex-M3
compile pass.

This is a new protocol for a future open AP driver; stock KGSL does not use
it. A one-shot physical transport exchange has now run, but no live vote
backend has run and the full GMU power/clock/graphics work remains. It is an
alternative to the unverified OOB interrupt path, not a claim that the phone
now runs without the proprietary GMU firmware.

For that physical exchange, a temporary GPL
[kernel probe patch](android-gmu-dcvs-mailbox-probe.patch) saved eight DTCM
words, loaded the original [392-byte Cortex-M3 probe](dcvs-mailbox-probe.c)
and [entry](dcvs-mailbox-entry.S), sent two sequence-numbered requests,
restored DTCM, and reloaded stock firmware. The probe used a mock callback
that checked the measured frequency-5 ARC vote but wrote no vote registers.
The verified RAM-only image SHA-256 was
`2a86901c4f8a322b89e2e72f9cb3648ea006118914d1cbf5504d3e50733951a9`.
The [filtered device result](dcvs-mailbox-physical.log) reports sequence
`1/2`, result `2/3` (success/invalid request), one AP poll each, and
`matched=1`. The [image builder](build-dcvs-mailbox-probe.py) reproduces
the independent Cortex image. This proves AP-to-core request and response
through the new mailbox on this phone; it does not prove a frequency change,
normal graphics, or replacement firmware boot. The filtered line contains
no SIM or subscriber data, and the phone returned to its installed Android
boot after the test.

The matching original MIT [AP transport helper](dcvs-ap-mailbox.c) now
initializes the mailbox while the independent core is stopped, publishes the
request sequence last, polls for a matching response with a caller-supplied
bound, and distinguishes success, core error, and timeout. A timeout marks
the channel unusable until reset so a late reply cannot be mistaken for a
subsequent request. The [end-to-end host test](test-dcvs-ap-mailbox.c) runs
the AP helper against the GMU service and covers success, malformed index,
mock backend failure, timeout, and refusal to reuse a timed-out channel.
UBSan host execution and a standalone compile pass. Callers must serialize
requests and provide ordered MMIO access and barriers. This helper is not
yet wired into the mainline or Android kernel on the phone; the physical
exchange above used the temporary GPL probe's equivalent fixed sequence.

## Physical AP GPU bandwidth path, 2026-12-05

The opt-in GPL KGSL [bus audit patch](android-gpu-bus-path-audit.patch) logs
the first 32 `kgsl_bus_scale_request()` calls with only bus level, selected
route, legacy client presence, and return code. The matching Android kernel
built, and a RAM-only boot image with SHA-256
`fd16500d73f45af25929e5fc8d0bce02288f26fa2a980cbd072a7808e16d9984`
passed AVB verification and Fastboot booted it without flashing.

All 32 [filtered calls](ap-bus-path.log) reported `gmu=0`, `client=0`, and
`ret=0`; requested bus levels included 0, 3, 4 and 7. A zero return here is
not proof that this function applied a vote: with both branches absent it did
no scaling operation. On the same boot, `bus_split` read 1, the
`soc:qcom,gpubw` devfreq node reported governor `bw_vbif`, and its
[transition statistics](gpubw-transitions.log) recorded 36 changes, including
nonzero bandwidth levels, during normal UI use. The matching GPL device tree
binds the GPU to that `qcom,gpubw` node. These observations identify the AP
devfreq governor as the active runtime bandwidth path on this Android build.
They do not prove which specific RPMh commands the governor issued or whether
the GMU uses its bandwidth table in other states. Both filtered logs contain
only GPU counters, levels and register-independent route flags, with no SIM
or subscriber data. The phone returned to installed Android on slot B,
reported boot complete, and the stock shell had no `su` command.

In the GPL Android source, `bw_vbif` passes its instantaneous and average
bandwidth values to `devfreq_devbw`, which uses an MSM bus client; the RPMh
fabric driver can then submit batched TCS commands. This is the generic
software route, not a capture of this phone's exact bus commands. The
mainline Sunfish GPU node already declares a `gfx-mem` interconnect path, and
the mainline GMU code can build bandwidth votes from OPP and BCM data. Those
open kernel paths still need a working independent GMU and physical validation
on SpectreOS. The RPMh/AOP processor's own firmware is a separate dependency.

`python check-dcvs-transition-fixture.py` compares each physical post-request
bank value with the primary and dependent ARC indices in the separately
captured HFI performance table. All 14 requests at six distinct frequency
indices match. This ties the driver's table entry to the GMU's observed
post-request bank contents; it still does not identify the firmware's internal
register write sequence or prove an independent backend can reproduce it.

The linked freestanding Cortex-M3 image was rebuilt after this change.
Explicitly filling every decoded row avoids a compiler-generated memory-clear
runtime helper that the tiny firmware image does not link. The host test with
UBSan and the linked image build both pass; no new on-device GPU test has run.

Run the bounded layout test with:

```sh
cc -std=c11 -Wall -Wextra -Werror -O2 test-kgsl-hfi-layout.c -o /tmp/test-kgsl-hfi-layout
/tmp/test-kgsl-hfi-layout
cc -std=c11 -Wall -Wextra -Werror -O2 test-kgsl-hfi-endpoint.c -o /tmp/test-kgsl-hfi-endpoint
/tmp/test-kgsl-hfi-endpoint
```

Both translation units also cross-compile freestanding for the GMU core:

```sh
zig cc -target thumb-freestanding-eabi -mcpu=cortex_m3 -std=c11 -Os \
  -ffreestanding -fno-unwind-tables -fno-asynchronous-unwind-tables \
  -Wall -Wextra -Werror -c kgsl-hfi-layout.c -o /tmp/kgsl-hfi-layout.o
zig cc -target thumb-freestanding-eabi -mcpu=cortex_m3 -std=c11 -Os \
  -ffreestanding -fno-unwind-tables -fno-asynchronous-unwind-tables \
  -Wall -Wextra -Werror -c hfi-v1-endpoint.c -o /tmp/hfi-v1-endpoint.o
```

The initial December 5, 2026 build produced ARM EABI5 objects with 364 and
330 bytes of text respectively, and zero data/BSS; subsequent validation
checks run against the current source. Host tests and `git diff --check` passed.
Host-level ADB now reaches the Pixel, but this revision has not been installed
or claimed as tested on the phone.

`python build-kgsl-probe.py /tmp/sunfish-kgsl-probe.bin` now links the
adapter, endpoint, and Cortex-M3 reset entry into a word-aligned, bounded
RAM-only ITCM payload. The entry reads the host-supplied IOVA from DTCM
`0x40100`, services at most two requests, and publishes a completion status
at `0x40104`. It never enables RF or writes a flash partition.
Passing a `.h` output path emits a `u32` array for the GPL KGSL probe;
the generated header is a build artifact and is not committed.

The Android driver enters `a6xx_gmu_fw_start()` after `hfi_init()` has built
the descriptors but before KGSL queues the real INIT request. The isolated
[RAM probe patch](android-gmu-kgsl-ram-probe.patch) uses `gmu->hfi_mem`, places
bounded synthetic INIT/version requests into those Android descriptors, and
restores the entire shared region, mailbox, and DTCM stack before returning
to the existing firmware path. It is gated by both `sunfish_gmu_heartbeat=1`
and `sunfish_gmu_kgsl_probe=1`. Generate its include file with
`python build-kgsl-probe.py KERNEL/drivers/gpu/msm/sunfish_kgsl_hfi_probe.h`.
The GPL Android object compiled with the matching kernel's saved flags and
generated headers using `compile-kernel-probe.py`. A later test must keep the
endpoint alive while KGSL sends its real startup sequence.

The linked-image Unicorn regression (`test-kgsl-image.py`) now passes against
the four-ring table: the Cortex-M3 image acknowledges synthetic INIT and
FW_VERSION requests, advances both indices, and publishes `0x80000202`.
The first diagnostic status encoding overlapped both result fields and
incorrectly appeared to report a malformed request; the entry now records the
first result in bits 0–7 and the second in bits 8–15. The same test confirms
that a corrupted debug queue type stops the linked image without advancing
command or response indices. It also checks that an unsupported GPU START
request remains pending and receives no success reply. The emulator does not
validate the hardware mailbox, interrupts, or real startup timing.

## Physical four-ring exchange, 2026-12-05

The isolated patched Android 4.14 kernel built an ARM64 `Image` with SHA-256
`dbed79411e07053c81c76f295aafc400da218ba8f7050a7dc333f5321e5e201f`.
The stock-style 64 MiB RAM boot image has SHA-256
`2a5831c653a3d28d4935dfd43e352567508c1608ad1f7790a333877a47b64e8c`.
`avbtool verify_image` passed, and the compressed kernel fit below the
advertised ramdisk offset. Fastboot accepted `boot` for this image; no
partition was flashed. The temporary kernel logged:

```text
sunfish-gmu-kgsl: result=80000202 cmd_read=7 rsp_write=7 matched=1
```

Both synthetic requests were answered through the Android-created four-ring
table. Android subsequently reported `sys.boot_completed=1`, boot animation
stopped, and SurfaceFlinger reported Adreno 618 OpenGL ES 3.2. The probe
restored the shared region, DTCM stack and mailbox before the stock firmware
path resumed. This proves a bounded HFI memory exchange on the physical GMU,
not graphics operation on replacement firmware. Doorbell interrupts, power
and bandwidth commands, real KGSL startup, SQE, ZAP, and the other phone
firmware dependencies remain open.

After the test, a normal reboot returned the phone to its installed Android
13 build on slot B. ADB reported `sys.boot_completed=1` and boot animation
`stopped`. The temporary image was not retained across that reboot.

## Stock HFI startup metadata, 2026-12-05

The bounded GPL KGSL [audit patch](android-gmu-hfi-audit.patch) logs command
ID, word count, sequence and the first two public protocol fields for at most
16 sends. It does not record SIM or subscriber data. The corrected RAM image
(SHA-256 `163f5ccd98e1f1c3677850ff9f17049dd591d394f47b647bac10fd9bb2e20c24`)
passed AVB verification and booted temporarily. The module parameter was
confirmed enabled under `msm_kgsl_core`.

The first startup sent these HFI v1 commands in order:

| ID | Meaning | Words | Measured fields |
| --- | --- | ---: | --- |
| 0 | INIT | 5 | segment 0, debug IOVA `0x60200000` |
| 1 | FW_VERSION | 2 | supported version `0x10080000` |
| 4 | PERF_TABLE | 43 | 8 GPU levels, 2 GMU levels |
| 3 | BW_VOTE_TBL | 160 | 12 bandwidth levels, 2 CNOC commands |
| 5 | TEST | 2 | zero data word |

Two subsequent wake cycles each repeated IDs `0, 4, 3, 5` with the same
lengths and level counts; neither repeated FW_VERSION. Android completed boot
and SurfaceFlinger reported the Adreno 618 renderer. This is evidence of the
driver's real command sequence while stock firmware executes. It is not
evidence that our firmware applies performance or bandwidth votes. The
current independent endpoint only acknowledges IDs 0 and 1. It now validates
the measured table lengths and level bounds in host and Cortex-M3 emulator
tests; the physical result above predates this parser extension. Hardware
backed votes, TEST semantics and real interrupt-driven queue service remain
implementation work.

A normal reboot after the audit restored the installed Android 13 build; ADB
again reported `sys.boot_completed=1` and boot animation `stopped`.

## Measured vote tables and decoder gate

A later one-shot audit captured the first performance and bandwidth packets
as numeric HFI words. The RAM image SHA-256 was
`45d1fd96dc1f562a2bbf614eeeb70f3faf95de67c9a5b3489804281c1f307810`.
It passed AVB verification, booted without flashing, and Android finished
booting with the Adreno 618 renderer. A normal reboot then restored the
installed Android boot, which again reported completion. The
[complete numeric fixture](pixel-hfi-vote-fixture.h) contains 43 performance
words and 160 bandwidth words; it contains no vendor firmware or subscriber
information.

The GPU levels are 0, 180, 267, 355, 430, 565, 650 and 700 MHz. The GMU
levels are 0 and 200 MHz. CNOC uses resource IDs `0x50034` and `0x5007c`;
DDR uses `0x50000`, `0x5003c`, and `0x5000c`, with 12 vote rows. These IDs
are RPMh resources, not Cortex-M3 MMIO addresses. The independent decoder
now accepts the measured packet lengths, counts, wait masks and resource IDs,
and rejects an altered resource ID. Host, UBSan, and linked Cortex-M3 emulator
tests pass against the captured packets. It still returns `BACKEND_MISSING`
without consuming the commands or sending a success ACK. The new mock-backed
ACK tests and table decoder changes were made after the physical vote capture;
they have host and emulator evidence, not a fresh on-device result. A safe
RPMh/clock backend and real power sequencing remain necessary before these
tables can be acted upon on the Pixel.
