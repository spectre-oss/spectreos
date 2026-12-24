# Portable Linux driver lab

Follow the [phone bring-up workflow](DEVICE-BRINGUP.md).
Save the [hardware and firmware inventory](DEVICE-INVENTORY.md) first.
Build the task tree, then test in SpectreOS Lab in this order.

**U-Boot and kernel boot → display → USB data export → remaining drivers
and all kernel modules → full SpectreOS boot.**

> Historical Pixel 4a workflow. For OnePlus 6T kernel and driver work,
> start with the [Fajita handoff](devices/fajita/HANDOFF.md).

Tasktree 125 tracks the proposed workflow. Sunfish is the first device.
The existing touch image is the working fallback. It still includes Dropbear
and NCM. Its ACM monitor reads inventory and counters only.

## Iteration order

| Priority | Task | Change | Measure until |
|---|---|---|---|
| 1 | 126 | Incremental kernel, DTB or module build | Verified output ready |
| 2 | 127 | Temporary kernel replacement | New release and build ID reported over USB |
| 3 | 128 | UI replacement on a running phone | New UI version, visible frame and touch response |
| 4 | 129 | UI edit on host | Updated frame on phone, with stage timings |

Sunfish tasks 115 and 117 recorded 312.695 s for a clean kernel after host
preparation, 2.066 s unchanged, 11.335 s for a panel object and relink,
and 6.741 s for a changed-kernel repack in a separate run. Recheck on the
current image with the same compiler, configuration and job count. Time
transfer, reboot and enumeration separately. Keep repeated samples and report
the median. Never compare a no-change build to a real edit.

Keep a persistent kernel output directory per phone, profile and toolchain.
Build only the requested target and dependencies. Keep a small bring-up
profile and a broader driver profile. Cache by inputs including config,
source version, toolchain, device tree and generated headers. A changed
built-in driver needs a new kernel. A compatible leaf module may be tested
from RAM when safe. A kernel ABI or configuration change invalidates the
matching module set.

Sunfish uses a separate EFI payload with length and SHA-256 metadata linked
into U-Boot. Rebuild that binding on every kernel change. Reuse unchanged
initramfs and UI bytes. Verify all embedded inputs before publishing a
candidate. Retain the previous verified image and manifest together.
Validate the device, slot, power setup and recovery path before each
supervised RAM boot. No flashing, persistent mounts or userdata replacement.

## USB and guest design

Task 130 keeps the existing static PID 1, recovery timer and BusyBox.
Mount devtmpfs, proc, sysfs and configfs. Add one small ACM service for
inventory, counters, test results and file transfer. No systemd, network
address, SSH daemon or general remote shell is required in this profile.
Keep the SSH image available separately for diagnostics.

The same host process must own the serial stream. Use versioned frames,
request IDs, bounded lengths, deadlines, acknowledgements and hashes.
Keep control messages separate from binary data. Reject wrong board, ABI,
version or digest. A digest checks integrity, not sender identity. Pin a
trusted signing public key in the guest and verify signed manifests for
executable updates. Keep signing keys outside the device archive.
Use fixed RAM destinations. Stage and verify before activation. Stop the
old presenter cleanly, restore the display, launch the new presenter and
require a first-frame acknowledgement. Roll back on timeout or crash.
Test truncated files, cable removal, wrong targets and a failed renderer.
Keep PID 1 and recovery independent of the UI.

The host account had read and write access to ttyACM0 through plugdev
during the Sunfish run. Resolve the actual port from topology and device
identity every time. The current Fastboot wrapper invokes sudo. Check
normal-user access to the actual bootloader independently. A new host may
need one-time device permissions. Avoid global USB permission changes.

## Driver coverage and handoff

For tasks 131 and 132 start with physical hardware and device tree nodes,
then reconcile Kconfig, modules.builtin, modules.order, built artifacts,
driver links and live tests. The initial minimal output had 442 entries in
modules.builtin, 409 settings equal to m and zero built .ko files. These
are different counts. A disabled subsystem must remain in the coverage
list. Build the matching modules and dependency metadata for each profile.
Record kernel and module hashes, release, module ABI, dependency results,
binding, functional evidence, recovery and outstanding gaps per device.
Track firmware requests, availability, provenance and licenses separately.
Keep essential display, power, USB and recovery paths intact. Test unsafe
unload cases via a separate supervised RAM boot. Record storage tests that
require writes as blocked under the current no-write scope.

For task 133 use a shared runner with per-device profiles under
`devices/<codename>/` and generated bundles under
`dist/os/spectre-lab/archive/<codename>/<build-id>/`. Include profile,
config fragments, build instructions, test definitions, verified hashes,
redacted evidence, attribution and unresolved items. Exclude private keys,
raw logs and identifiers. Verify the archive before moving any active
device files. Start each subsequent phone with separate build outputs,
hardware IDs, USB policy, screen geometry and recovery instructions.
Do not assume another phone supports the Sunfish boot chain.
