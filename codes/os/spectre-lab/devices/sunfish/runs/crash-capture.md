# Sunfish crash capture · 2026-12-13

Tasktree #246. Temporary serial Lab boot on the unlocked Pixel 4a,
slot B. No forced panic or persistent phone writes. Serial image SHA-256
`a4bba96f50461c87cbb8477e5091c07c3b3c5c9faa4661d36b0a363e70783932`.
For commands see [the recorder instructions](README.md#capture-kernel-errors-on-the-host-task-246).

## Before and after reset

* Live Linux reported ramoops as the pstore backend, a 1 MiB console,
  256 KiB records, 10 KiB kmsg dump budget and 10 s panic timeout.
  Panic restart destination and actual panic retention remain unknown.
* The first read-only pstore mount had no records. A harmless unique
  marker written to /dev/kmsg was visible in the running ring.
  An authenticated Fastboot request returned the same phone at +60 s.
  After the same RAM image booted again, the read-only pstore mount had
  no records. The marker was absent. This tests warm console retention
  only. It does not establish which stage lost the record or whether a
  panic dump would survive. Track earlier-than-USB evidence under #248.
* The six-second authenticated host capture saved 605 records with no
  internal sequence gaps. Two warnings, zero Oops or panic signatures.
  Files had mode 0600 under a 0700 directory. Status reconnected after
  the timed capture. The longer follow-up uses the same boot.
* Host fixtures cover a synthetic panic line, a sequence gap, unexpected
  disconnect, refusal to overwrite, timeout and delayed enumeration.
  Original logs and a private copy of vmlinux, System.map, .config and
  vmlinuz.efi remain with run.uzLdpLkM. The EFI kernel is byte-identical
  to the staged serial kernel. The stack symbols below exist in System.map.

## Display clock warning · #247

Around 0.505 s, dsi_pll_10nm_vco_prepare reported a PLL lock failure.
The clock framework subsequently warned that dsi0_phy_pll_out_dsiclk
was already disabled and already unprepared. The observed stack includes
dsi_phy_driver_probe, clk_core_reparent_orphans_nolock,
__clk_set_parent_after and clk_core_disable or clk_core_unprepare.
The UI later reached active KMS with working touch. These warnings
do not establish a kernel panic.

The [SM7150 display clock provider](../../../../kernel/drivers/clk/qcom/dispcc-sm7150.c)
sets CLK_OPS_PARENT_ENABLE for the pixel clock sources. The
[clock framework](../../../../kernel/drivers/clk/clk.c) calls
clk_core_prepare_enable during __clk_set_parent_before without testing
its return, then releases the reference in __clk_set_parent_after.
The [PHY prepare function](../../../../kernel/drivers/gpu/drm/msm/dsi/phy/dsi_phy_10nm.c)
can return a lock error. This suggests an unbalanced release after failed
prepare. Confirm the parent, return value and reference counts at runtime
before changing shared clock code. Check PLL power and rate readiness
separately. Keep the warning enabled and compare cold boot, KMS scanout,
display off and wake, and recovery on any candidate fix.

## Physical disconnect check

The owner manually returned the phone to Fastboot during the longer
recording. The host retained 619 records with zero internal sequence gaps,
the same two warnings and no Oops or panic signatures. The independent
monitor matched the original unlocked Sunfish on slot B at +348 s.
This verifies retention of received messages across a real disconnect.
It does not verify the 15-minute timer (#122), pre-USB recovery or
delivery of the final lines during an actual kernel panic.
