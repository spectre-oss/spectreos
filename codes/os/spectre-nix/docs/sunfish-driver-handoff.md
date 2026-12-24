# Pixel 4a driver handoff

The active Tasktree project is **sunfish**. The first driver workstream is the
display panel and brightness control. The open question is which behavior
needs a driver change on the target device. The checkout already contains a
panel driver, so reproduce and isolate a gap before writing a patch.

## Start the session

From the SpectreOS workspace, use the Tasktree skill and run:

```bash
~/tasktree sunfish resume
~/tasktree sunfish 2 list
~/tasktree sunfish next
```

Start at task **8**, the source and build baseline. Treat tasks 3 and 4 as
notification fixtures. Phase tasks organize the tree. Choose an actionable
leaf whose dependencies are satisfied. If hardware access is unavailable,
record the missing evidence and continue independent source or build work.

For each step, select the task by ID, record the work in its description or
notes, and attach stable paths to logs and results. Add subtasks when a step
needs further investigation. Read the task's latest handoff before editing.
Before changing a task state, account for the configured Sigma notification
to the project owner. Mark a task done only after its result is verified.

## Local starting points

- [Sunfish board device tree](../../../kernel/arch/arm64/boot/dts/qcom/sm7150-google-sunfish.dts).
  The panel node declares `google,ams581vf01-sunfish` with
  `samsung,ams581vf01` as fallback. It also declares the DSI link, supply
  rails and reset GPIO. These are source facts. Confirm the running DTB and
  the actual panel before assuming they describe the device under test.
- [Samsung AMS581VF01 driver](../../../kernel/drivers/gpu/drm/panel/panel-samsung-ams581vf01.c)
  and its [device-tree binding](../../../kernel/Documentation/devicetree/bindings/display/panel/samsung,ams581vf01.yaml).
  The driver already registers a backlight device and sends brightness via
  MIPI DSI DCS. Trace the existing match data, initialization, mode and
  brightness lifecycle before adding support or changing the sequence.
- [Sunfish kernel configuration](../kernel/configs/sm7150-sunfish.config)
  enables the panel driver. The [build guide](../README.md) documents the
  incremental `kernel-host DEVICE=pixel-4a` target and the device
  verification workflow. Read the build inputs before starting a full image.
- [USB SSH access](usb-ssh.md) describes the existing device access path.
  Keep a known-good boot path available. Identify the test device and image
  before any boot test. Flashing or replacing userdata is outside this handoff.

The workspace and kernel submodule already contained local edits, including
the Sunfish DTS. At preparation, the recorded HEADs were `4af0b2d9` for the
workspace and `0e88e0c95` for the kernel. Record the current HEADs **and**
working-tree differences before making a comparison. Preserve existing
changes. A commit ID alone does not identify a build from a dirty tree.

## Implementation and evidence

1. Record the source baseline, effective kernel configuration and DTB
   selection. Check that the selected panel driver and binding agree.
2. Collect a baseline from the running target when available. Record build
   identity, the running DT compatible, connector and mode, panel probe
   messages, and the backlight class device and reported range. Distinguish
   observed brightness changes from values merely read back by software.
3. Isolate the first reproducible failure before changing the driver. Compare
   the source paths for probe, prepare/enable, brightness writes, disable and
   resume against device evidence. Make the smallest supported change and
   document its rationale. If the behavior already works, record the evidence
   and skip the patch.
4. Save the exact build command and artifact identities. Run the relevant
   kernel build and DT validation for any affected DTS or binding. Record
   required checks that could not run. Compare baseline and candidate on
   hardware when available, covering panel enable, mode, brightness and
   restoration after suspend/resume. A passing build alone does not show
   those runtime behaviors work.
5. Link logs and artifacts in Tasktree and leave a handoff stating what
   passed, what remains unverified, and the next concrete action. Select that
   task before ending the session.

This handoff records source inspection only. No driver build, boot, hardware
validation, or flash was performed during preparation.
