# SpectreOS Lab

Follow the [phone bring-up workflow](DEVICE-BRINGUP.md).
Save the [hardware and firmware inventory](DEVICE-INVENTORY.md) first.
Build the task tree, then test in SpectreOS Lab in this order.

**U-Boot and kernel boot → display → USB data export → remaining drivers
and all kernel modules → full SpectreOS boot.**

**Focus on the libre Linux kernel and its drivers for Fajita.** Preserve
original firmware and partitions. Start with the [Fajita handoff](devices/fajita/HANDOFF.md)
and `~/tasktree fajita details`. The root `HANDOFF.md` and `gpu/` links
point to historical Pixel 4a material.

The active device is the [Xiaomi Pocophone F1](devices/beryllium/README.md), Tasktree
project `beryllium` (see [docs/spectre-lab/poco-f1-kernel.md](../../../docs/spectre-lab/poco-f1-kernel.md)
and the [AI Kernel Optimization Guide](docs/ai-kernel-optimization-guide.md)).

* [devices/beryllium](devices/beryllium/) holds the Poco F1 SDM845 profile. Generated
  files go to `dist/os/spectre-lab/beryllium/` from the workspace root.
* [devices/fajita](devices/fajita/) holds the OnePlus 6T SDM845 profile. Generated
  files go to `dist/os/spectre-lab/fajita/` from the workspace root.
* [common/init](common/init/) contains reusable PID 1, DRM inventory,
  serial transport and control sources. A new board needs its own
  reviewed recovery and USB integration before using them.
* [devices/sunfish](devices/sunfish/README.md) holds the Pixel 4a profile,
  UI, packaging, diagnostics and historical reports. Use
  `make verify-sunfish` for the cached serial and #266 image checks.
  Existing output paths stay fixed so the recorded digests still work.
  Only explicit device targets such as `make -C devices/sunfish kernel`
  rebuild Pixel components.

Root links for the old Sunfish paths preserve Tasktree attachments and
historical scripts. Run legacy scripts from the Lab root via those links.
Use the canonical device directory for Cargo. The [iteration plan](ITERATION.md)
describes the original Sunfish workflow.
